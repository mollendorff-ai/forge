#!/usr/bin/env Rscript
# Scenarios, variance and break-even validator for forge-e2e
# Validates forge scenarios, forge variance and forge break-even against R.
#
# Usage: Rscript commands_validator.R --json '<params>'
#
# JSON params:
#   {"command": "scenarios", "scenarios": [{"name": "a", "probability": 0.5,
#      "values": {"price": 10}}], "values": {"price": 8, "units": 100},
#      "r_expr": "price * units"}
#   {"command": "variance", "budget": {"sales": 1000}, "actual": {"sales": 1100},
#      "threshold": 10}
#   {"command": "break_even", "values": {"price": 8, "units": 100}, "vary": "price",
#      "r_expr": "price * units - 600", "intervals": [[0, 100]]}
#
# The answers are R's: sum(p * x) for the probability-weighted mean, (a - b) / |b|
# for a variance, and uniroot() for a break-even.

suppressPackageStartupMessages({
  library(jsonlite)
})

VERSION <- "1.0.0"
VALIDATOR_NAME <- "commands_validator.R"

# The output of the model `r_expr` with `values` as its variables.
evaluate <- function(r_expr, values) {
  eval(parse(text = r_expr), envir = list2env(values))
}

scenarios_results <- function(params) {
  outputs <- list()
  weighted <- 0
  positive <- 0
  lows <- Inf
  highs <- -Inf
  for (s in params$scenarios) {
    values <- params$values
    for (n in names(s$values)) values[[n]] <- s$values[[n]]
    x <- evaluate(params$r_expr, values)
    outputs[[s$name]] <- x
    weighted <- weighted + s$probability * x
    positive <- positive + s$probability * (x > 0)
    lows <- min(lows, x)
    highs <- max(highs, x)
  }
  list(
    outputs = outputs,
    expected = weighted,
    probability_positive = positive,
    low = lows,
    high = highs
  )
}

variance_results <- function(params) {
  rows <- list()
  alerts <- 0
  for (n in names(params$budget)) {
    budget <- params$budget[[n]]
    actual <- params$actual[[n]]
    pct <- (actual - budget) / abs(budget) * 100
    exceeds <- abs(pct) >= params$threshold
    alerts <- alerts + exceeds
    rows[[n]] <- list(
      variance = actual - budget,
      variance_pct = pct,
      exceeds_threshold = exceeds
    )
  }
  list(rows = rows, alert_count = alerts)
}

break_even_results <- function(params) {
  f <- function(x) {
    values <- params$values
    values[[params$vary]] <- x
    evaluate(params$r_expr, values)
  }
  roots <- c()
  for (interval in params$intervals) {
    lower <- interval[[1]]
    upper <- interval[[2]]
    roots <- c(roots, uniroot(f, c(lower, upper), tol = 1e-12)$root)
  }
  list(roots = as.list(roots))
}

run_json_mode <- function(params_json) {
  tryCatch({
    params <- fromJSON(params_json, simplifyVector = FALSE)
    results <- switch(
      params$command,
      scenarios = scenarios_results(params),
      variance = variance_results(params),
      break_even = break_even_results(params),
      stop(paste("Unknown command:", params$command))
    )
    result <- list(
      validator = VALIDATOR_NAME,
      version = VERSION,
      success = TRUE,
      results = results
    )
    cat(toJSON(result, auto_unbox = TRUE, digits = NA))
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
  cat("Usage: Rscript commands_validator.R --json '<params>'\n")
}
