#!/usr/bin/env Rscript
# Value of information validator for forge-e2e (ADR-083)
#
# Reads the draws `forge simulate --draws` writes and works out again, in R:
#   - the EVPI, with voi::evpi;
#   - each input's value by cross-fitted groups, Forge's method written again
#     here, with its standard error over the draws and the splits;
#   - each input's value by voi::evppi(method = "gam"), an outside method.
#
# Usage:
#   JSON API mode: Rscript value_of_information_validator.R --json '<params>'
#
# JSON params format:
#   {
#     "draws": "/path/to/draws.csv",   # the CSV of forge simulate --draws
#     "objective": "season.profit",    # its options' columns are objective[option]
#     "minimize": false,
#     "options": ["open", "closed"],   # in the file's order
#     "inputs": ["stall.weather"]      # the inputs to value
#   }

suppressPackageStartupMessages({
  library(jsonlite)
  library(voi)
})

VERSION <- "1.0.0"
VALIDATOR_NAME <- "value_of_information_validator.R"

# The number of blocks, and the most values an input may take to be grouped
# by value instead (ADR-083, question 1)
GROUPS <- 20

# The number of ways each group is split into halves (ADR-083, the addendum
# on the standard error)
SPLITS <- 8

# The draws in groups by x: by value, in the values' order, when x takes at
# most GROUPS values; otherwise GROUPS blocks of consecutive ranks, block b
# (from 0) holding the ranks floor(bN/20) to floor((b+1)N/20) - 1, ties in
# the draws' order. In a group, the draws are in the order the rule gives.
groups_of <- function(x) {
  n <- length(x)
  values <- sort(unique(x))
  if (length(values) <= GROUPS) {
    # By the value itself, not its text, which keeps 15 digits
    groups <- split(seq_len(n), match(x, values))
    return(list(groups = unname(groups), grouped_by = "value"))
  }
  sizes <- diff(floor((0:GROUPS) * n / GROUPS))
  groups <- split(order(x), rep(seq_len(GROUPS), sizes))
  list(groups = unname(groups), grouped_by = "rank")
}

# The halves of a group in split s (from 0): its draws in pairs, in their
# order, each pair giving one draw to each half. In split 0 the first of each
# pair goes to the first half; split s swaps pair j (from 0) when j and s
# have an odd number of bits in common. A last draw with no pair goes where
# its pair's first would.
halves <- function(g, s) {
  position <- seq_along(g) - 1
  pair <- position %/% 2
  common <- vapply(pair, function(j) sum(as.integer(intToBits(bitwAnd(j, s)))), 0)
  in_second <- (position %% 2 == 1) != (common %% 2 == 1)
  list(first = g[!in_second], second = g[in_second])
}

# Each draw's gain in split s: in each group, the option best on one half is
# scored on the other half and the other way round, against the best choice;
# a group of one draw keeps the best choice. nb is higher-is-better.
gains_in <- function(groups, nb, best, s) {
  gains <- numeric(nrow(nb))
  for (g in groups) {
    if (length(g) < 2) next
    h <- halves(g, s)
    on_first <- which.max(colMeans(nb[h$first, , drop = FALSE]))
    on_second <- which.max(colMeans(nb[h$second, , drop = FALSE]))
    gains[h$second] <- nb[h$second, on_first] - nb[h$second, best]
    gains[h$first] <- nb[h$first, on_second] - nb[h$first, best]
  }
  gains
}

# Forge's estimate, split 0's, and its standard error: the draws' spread with
# the estimate's standard deviation over the SPLITS splits beside it
cross_fitted <- function(x, nb) {
  best <- which.max(colMeans(nb))
  grouped <- groups_of(x)
  gains <- gains_in(grouped$groups, nb, best, 0)
  over_splits <- c(mean(gains), vapply(
    seq_len(SPLITS - 1),
    function(s) mean(gains_in(grouped$groups, nb, best, s)),
    0
  ))
  list(
    estimate = mean(gains),
    standard_error = sqrt(var(gains) / length(gains) + var(over_splits)),
    grouped_by = grouped$grouped_by,
    groups = length(grouped$groups)
  )
}

# voi's regression estimate. An input of a few values is a factor in the
# regression: a smoother of a few values is not defined.
gam_value <- function(nb, draws, input, grouped_by) {
  x <- draws[[input]]
  inputs <- data.frame(x = if (grouped_by == "value") match(x, sort(unique(x))) else x)
  formula <- if (grouped_by == "value") "factor(x)" else NULL
  args <- list(outputs = nb, inputs = inputs, pars = "x", method = "gam")
  if (!is.null(formula)) args$gam_formula <- formula
  do.call(voi::evppi, args)$evppi
}

run_json_mode <- function(params_json) {
  tryCatch({
    params <- fromJSON(params_json)
    draws <- read.csv(params$draws, check.names = FALSE)
    columns <- paste0(params$objective, "[", params$options, "]")
    missing <- setdiff(c(columns, params$inputs), names(draws))
    if (length(missing) > 0) {
      stop(paste("The draws have no column", paste(missing, collapse = ", ")))
    }
    sign <- if (isTRUE(params$minimize)) -1 else 1
    nb <- as.data.frame(lapply(draws[columns], function(u) sign * u))
    names(nb) <- params$options
    matrix_nb <- as.matrix(nb)

    inputs <- lapply(params$inputs, function(input) {
      fitted <- cross_fitted(draws[[input]], matrix_nb)
      fitted$input <- input
      fitted$gam <- gam_value(nb, draws, input, fitted$grouped_by)
      fitted
    })

    result <- list(
      validator = VALIDATOR_NAME,
      version = VERSION,
      success = TRUE,
      results = list(
        runs = nrow(draws),
        evpi = voi::evpi(nb),
        scale = max(abs(matrix_nb)),
        inputs = inputs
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
  cat("Usage: Rscript value_of_information_validator.R --json '<params>'\n")
  quit(status = 1)
}
