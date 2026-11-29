#!/usr/bin/env Rscript
# Sampling validator for forge-e2e: Forge's own draws, read by R
#
# Reads the draws `forge simulate --draws` writes and reports, for each
# uncertain input, how far its draws are from the distribution it names,
# with R's own distribution functions (pnorm, punif, pbeta, plnorm); for
# each correlated pair, the draws' rank and linear correlations; and for the
# output, the mean, standard deviation and percentiles R works out from the
# output's draws. The runner (src/sampling.rs) holds the thresholds.
#
# Usage:
#   JSON API mode: Rscript sampling_validator.R --json '<params>'
#
# JSON params format:
#   {
#     "draws": "/path/to/draws.csv",
#     "inputs": [
#       {"name": "inputs.a", "distribution": "normal", "mean": 100, "sd": 10},
#       {"name": "inputs.d", "distribution": "discrete",
#        "values": [1, 2], "probs": [0.4, 0.6]}
#     ],
#     "correlations": [{"variables": ["inputs.a", "inputs.b"]}],
#     "output": "result.total[as_is]"
#   }
#
# Distributions and their parameters, as Forge's MC. functions take them:
#   normal (mean, sd), uniform (min, max), triangular (min, mode, max),
#   pert (min, mode, max; Beta shapes 1 + 4 (mode - min) / range and
#   1 + 4 (max - mode) / range), lognormal (mean, sd of the lognormal
#   itself), discrete (values, probs).

suppressPackageStartupMessages({
  library(jsonlite)
})

VERSION <- "1.0.0"
VALIDATOR_NAME <- "sampling_validator.R"

# Triangular cumulative distribution, in closed form
ptriangular <- function(x, min, mode, max) {
  range <- max - min
  ifelse(
    x <= min, 0,
    ifelse(
      x >= max, 1,
      ifelse(
        x <= mode,
        (x - min)^2 / (range * (mode - min)),
        1 - (max - x)^2 / (range * (max - mode))
      )
    )
  )
}

# The cumulative distribution function an input names
cdf_of <- function(input) {
  switch(
    input$distribution,
    normal = function(x) pnorm(x, input$mean, input$sd),
    uniform = function(x) punif(x, input$min, input$max),
    triangular = function(x) ptriangular(x, input$min, input$mode, input$max),
    pert = function(x) {
      range <- input$max - input$min
      a <- 1 + 4 * (input$mode - input$min) / range
      b <- 1 + 4 * (input$max - input$mode) / range
      pbeta((x - input$min) / range, a, b)
    },
    lognormal = function(x) {
      sdlog <- sqrt(log1p(input$sd^2 / input$mean^2))
      meanlog <- log(input$mean) - sdlog^2 / 2
      plnorm(x, meanlog, sdlog)
    },
    stop(paste("Unknown distribution:", input$distribution))
  )
}

# How an input's draws sit against its distribution.
#   p_value: the Kolmogorov-Smirnov test's, or for a discrete input the
#     chi-squared test's of its counts.
#   strata: for a continuous input, the largest distance, in strata of 1/n,
#     between the i-th smallest draw's cumulative probability and the middle
#     of the i-th stratum, (i - 1/2) / n. A Latin hypercube puts one draw in
#     each stratum, so it is at most 1/2. For a discrete input, the largest
#     distance between the count of draws at or below each value, in the
#     values' written order (Forge's), and n times its cumulative
#     probability: a Latin hypercube's are within 1. (A middle value's own
#     count, the difference of two of them, can be off by up to 2.)
#   off_support: draws that are not among a discrete input's values, or a
#     continuous input's draws outside its distribution's support.
#   with_output: the rank correlation (Spearman's, ties at their mean rank)
#     of the input's draws with the output's, which Forge's drivers report.
input_report <- function(input, x, y) {
  n <- length(x)
  with_output <- cor(x, y, method = "spearman")
  if (input$distribution == "discrete") {
    values <- input$values
    probs <- input$probs
    counts <- vapply(values, function(v) sum(x == v), numeric(1))
    test <- suppressWarnings(chisq.test(counts, p = probs))
    return(list(
      name = input$name,
      n = n,
      p_value = test$p.value,
      strata = max(abs(cumsum(counts) - n * cumsum(probs))),
      off_support = n - sum(counts),
      with_output = with_output
    ))
  }
  cdf <- cdf_of(input)
  u <- cdf(sort(x))
  test <- suppressWarnings(ks.test(x, cdf))
  list(
    name = input$name,
    n = n,
    p_value = test$p.value,
    strata = max(abs(u * n - (seq_len(n) - 0.5))),
    off_support = sum(u <= 0 | u >= 1),
    with_output = with_output
  )
}

run_json_mode <- function(params_json) {
  tryCatch({
    params <- fromJSON(params_json, simplifyVector = FALSE)
    draws <- read.csv(params$draws, check.names = FALSE)
    wanted <- c(
      vapply(params$inputs, function(i) i$name, character(1)),
      params$output
    )
    missing <- setdiff(wanted, names(draws))
    if (length(missing) > 0) {
      stop(paste("The draws have no column", paste(missing, collapse = ", ")))
    }

    y <- draws[[params$output]]
    inputs <- lapply(params$inputs, function(input) {
      input$values <- unlist(input$values)
      input$probs <- unlist(input$probs)
      input_report(input, draws[[input$name]], y)
    })

    correlations <- lapply(params$correlations, function(pair) {
      a <- draws[[pair$variables[[1]]]]
      b <- draws[[pair$variables[[2]]]]
      list(
        variables = pair$variables,
        spearman = cor(a, b, method = "spearman"),
        pearson = cor(a, b, method = "pearson")
      )
    })

    n <- length(y)
    probs <- c(5, 10, 25, 50, 75, 90, 95)
    quantiles <- quantile(y, probs / 100, type = 7, names = FALSE)
    output <- list(
      n = n,
      mean = mean(y),
      # The population standard deviation, as Forge's statistics have it
      std_dev = sqrt(sum((y - mean(y))^2) / n),
      min = min(y),
      max = max(y),
      percentiles = setNames(as.list(quantiles), paste0("p", probs)),
      scale = max(abs(y))
    )

    result <- list(
      validator = VALIDATOR_NAME,
      version = VERSION,
      success = TRUE,
      results = list(
        runs = nrow(draws),
        inputs = inputs,
        correlations = correlations,
        output = output
      )
    )
    cat(toJSON(result, auto_unbox = TRUE, digits = I(17)))
  }, error = function(e) {
    result <- list(
      validator = VALIDATOR_NAME,
      version = VERSION,
      success = FALSE,
      results = NULL,
      error = conditionMessage(e)
    )
    cat(toJSON(result, auto_unbox = TRUE))
    quit(status = 1)
  })
}

args <- commandArgs(trailingOnly = TRUE)

if (length(args) >= 2 && args[1] == "--json") {
  run_json_mode(args[2])
} else {
  cat("Usage: Rscript sampling_validator.R --json '<params>'\n")
  quit(status = 1)
}
