# Reference values for tests/reference.rs, from R's metafor. Run from this folder: Rscript make_reference.R
#
# The studies are made up here, from a fixed seed, and rounded as a paper would report them. None of metafor's own data
# or code is used: only its results are written, to reference.json.
suppressMessages(library(metafor))
set.seed(20261226)
tight <- list(threshold = 1e-13, maxiter = 10000, tol = 1e-13)
out <- list()

num <- function(x) ifelse(is.na(x), "null", sprintf("%.17g", x))
obj <- function(names, values) paste0("{", paste0('"', names, '": ', values, collapse = ", "), "}")

# `data` holds the cells to enter, NA where a study doesn't report one. `es` is escalc's effect sizes for the same rows.
add <- function(name, measure, scale, data, es, method = "REML", knha = FALSE, level = 95) {
  res <- rma(es$yi, es$vi, method = method, test = if (knha) "knha" else "z", level = level, control = tight)
  rows <- apply(data, 1, function(r) { keep <- !is.na(r); obj(names(data)[keep], paste0('"', trimws(r[keep]), '"')) })
  v <- c(estimate = res$beta[1], se = res$se, lower = res$ci.lb, upper = res$ci.ub, statistic = res$zval, p = res$pval,
         q = res$QE, q_p = res$QEp, i2 = res$I2, h2 = res$H2)
  if (method != "FE") {
    pr <- predict(res, level = level)
    # metafor looks for the upper bound up to a limit that small sets of studies can pass, so the limit is raised.
    cf <- confint(res, level = level, control = list(tol = 1e-13, tau2.max = 1e6))$random
    v <- c(v, tau2 = res$tau2, prediction_lower = pr$pi.lb, prediction_upper = pr$pi.ub,
           tau2_lower = cf[1, 2], tau2_upper = cf[1, 3], tau_lower = cf[2, 2], tau_upper = cf[2, 3],
           i2_lower = cf[3, 2], i2_upper = cf[3, 3], h2_lower = cf[4, 2], h2_upper = cf[4, 3])
  }
  arr <- function(x) paste0("[", paste(num(x), collapse = ", "), "]")
  out[[length(out) + 1]] <<- paste0("  ", obj(
    c("name", "measure", "scale", "method", "knapp_hartung", "level", "rows", "y", "v", "weights", "expected"),
    c(sprintf('"%s"', c(name, measure, scale, tolower(method))), tolower(knha), level / 100, paste0("[", paste(rows, collapse = ", "), "]"),
      arr(es$yi), arr(es$vi), arr(weights(res)), obj(names(v), num(v)))))
}
stack <- function(...) { l <- list(...); data.frame(yi = unlist(lapply(l, function(e) as.numeric(e$yi))), vi = unlist(lapply(l, function(e) as.numeric(e$vi)))) }
methods <- c("FE", "REML", "ML", "DL", "PM", "HE", "SJ")

# Correlations.
k <- 14
n <- sample(35:320, k)
r <- round(tanh(rnorm(k, atanh(.32), sqrt(.03 + 1 / (n - 3)))), 2)
cor <- data.frame(r = r, n = n)
z <- escalc("ZCOR", ri = r, ni = n, data = cor)
for (m in methods) add(paste("Correlations,", m), "correlation", "fisher_z", cor, z, m)
for (m in c("REML", "DL", "PM", "SJ")) add(paste("Correlations, Knapp-Hartung,", m), "correlation", "fisher_z", cor, z, m, knha = TRUE)
add("Correlations, 90% intervals", "correlation", "fisher_z", cor, z, level = 90)
add("Correlations, 99% intervals, Knapp-Hartung", "correlation", "fisher_z", cor, z, level = 99, knha = TRUE)

# Correlations reported as r, t, p and regression coefficients.
mix <- data.frame(r = c(.28, .41, NA, NA, NA, NA, NA, NA), n = c(88, 140, 63, 97, 120, 75, 210, 150), t = c(NA, NA, 2.31, -1.12, NA, NA, NA, 3.4),
                  p = c(NA, NA, NA, NA, .013, .24, NA, NA), direction = c(NA, NA, NA, NA, "+", "-", NA, NA), b = c(NA, NA, NA, NA, NA, NA, .52, NA),
                  se_b = c(NA, NA, NA, NA, NA, NA, .19, NA), predictors = c(NA, NA, NA, NA, NA, NA, 4, 3))
zm <- stack(escalc("ZCOR", ri = c(.28, .41), ni = c(88, 140)), escalc("ZCOR", ti = c(2.31, -1.12), ni = c(63, 97)),
            escalc("ZCOR", pi = c(.013, -.24), ni = c(120, 75)), escalc("ZPCOR", ti = c(.52 / .19, 3.4), ni = c(210, 150), mi = c(4, 3)))
add("Correlations from r, t, p and regression", "correlation", "fisher_z", mix, zm)

# Mean differences.
k <- 11
n1 <- sample(12:90, k); n2 <- sample(12:90, k)
d <- rnorm(k, .45, .3)
sd1 <- round(runif(k, 3, 9), 2); sd2 <- round(sd1 * runif(k, .8, 1.25), 2); mean2 <- round(rnorm(k, 40, 5), 2)
md <- data.frame(mean1 = round(mean2 + d * sd1 + rnorm(k, 0, 1), 2), sd1, n1, mean2, sd2, n2)
g <- escalc("SMD", m1i = mean1, sd1i = sd1, n1i = n1, m2i = mean2, sd2i = sd2, n2i = n2, data = md)
raw <- escalc("MD", m1i = mean1, sd1i = sd1, n1i = n1, m2i = mean2, sd2i = sd2, n2i = n2, data = md)
for (m in methods) add(paste("Hedges' g,", m), "mean_difference", "hedges_g", md, g, m)
add("Hedges' g, Knapp-Hartung", "mean_difference", "hedges_g", md, g, knha = TRUE)
add("Cohen's d", "mean_difference", "cohen_d", md, escalc("SMD", m1i = mean1, sd1i = sd1, n1i = n1, m2i = mean2, sd2i = sd2, n2i = n2, data = md, correct = FALSE))
for (m in c("REML", "DL", "HE")) add(paste("Raw mean differences,", m), "mean_difference", "mean_difference", md, raw, m)

# Mean differences reported as means, d, t, F, p and before-and-after scores.
na <- rep(NA, 8)
mm <- data.frame(mean1 = na, sd1 = na, n1 = c(24, 31, 40, 18, 55, 27, NA, NA), mean2 = na, sd2 = na, n2 = c(26, 29, 44, 21, 48, 30, NA, NA),
                 d = na, t = na, f = na, p = na, direction = na, mean_pre = na, sd_pre = na, mean_post = na, n_pairs = na, r_pairs = na)
mm[1, c("mean1", "sd1", "mean2", "sd2")] <- c(5.1, 1.2, 4.6, 1.4)
mm$d[2] <- .37; mm$t[3] <- -1.45; mm$f[4] <- 5.9; mm$direction[4] <- "+"; mm$p[5] <- .041; mm$direction[5] <- "+"; mm$p[6] <- .52; mm$direction[6] <- "-"
mm[7, c("mean_pre", "sd_pre", "mean_post", "n_pairs", "r_pairs")] <- c(20.5, 4.1, 23, 33, .55)
mm[8, c("mean_pre", "sd_pre", "mean_post", "n_pairs", "r_pairs")] <- c(18.2, 3.6, 18.9, 52, .71)
for (c in list(TRUE, FALSE)) {
  e <- stack(escalc("SMD", m1i = 5.1, sd1i = 1.2, n1i = 24, m2i = 4.6, sd2i = 1.4, n2i = 26, correct = c), escalc("SMD", di = .37, n1i = 31, n2i = 29, correct = c),
             escalc("SMD", ti = c(-1.45, sqrt(5.9)), n1i = c(40, 18), n2i = c(44, 21), correct = c), escalc("SMD", pi = c(.041, -.52), n1i = c(55, 27), n2i = c(48, 30), correct = c),
             escalc("SMCR", m1i = c(23, 18.9), m2i = c(20.5, 18.2), sd1i = c(4.1, 3.6), ni = c(33, 52), ri = c(.55, .71), correct = c))
  add(if (c) "Hedges' g from six kinds of report" else "Cohen's d from six kinds of report", "mean_difference", if (c) "hedges_g" else "cohen_d", mm, e)
}

# Two by two tables, with an empty cell in two studies and no events at all in one.
k <- 12
t1 <- sample(20:200, k); t2 <- sample(20:200, k)
tab <- data.frame(events1 = rbinom(k, t1, .12), n1 = t1, events2 = rbinom(k, t2, .2), n2 = t2)
tab$events1[3] <- 0; tab$events2[8] <- 0; tab$events1[10] <- 0; tab$events2[10] <- 0
es <- function(m, d) escalc(m, ai = events1, n1i = n1, ci = events2, n2i = n2, data = d)
for (m in c("FE", "REML", "PM")) add(paste("Odds ratios,", m), "two_by_two", "log_odds_ratio", tab, es("OR", tab), m)
for (m in c("REML", "ML")) add(paste("Risk ratios,", m), "two_by_two", "log_risk_ratio", tab, es("RR", tab), m, knha = m == "REML")
for (m in c("REML", "DL")) add(paste("Risk differences,", m), "two_by_two", "risk_difference", tab, es("RD", tab), m)
pr <- data.frame(prop1 = c(.25, .1, .3, .42), n1 = c(40, 50, 60, 50), prop2 = c(.4, .22, .35, .5), n2 = c(45, 50, 80, 64))
add("Odds ratios from proportions", "two_by_two", "log_odds_ratio", pr, escalc("OR", ai = prop1 * n1, n1i = n1, ci = prop2 * n2, n2i = n2, data = pr))

# One group.
one <- data.frame(events = c(12, 0, 33, 25, 8, 41), n = c(60, 25, 90, 25, 44, 130))
add("Proportions as log odds", "proportion", "logit_proportion", one, escalc("PLO", xi = events, ni = n, data = one))
add("Proportions", "proportion", "proportion", one, escalc("PR", xi = events, ni = n, data = one), "DL")
mn <- data.frame(mean = c(3.4, 3.9, 3.1, 4.2, 3.6), sd = c(.8, 1.1, .9, 1.3, .7), n = c(45, 80, 38, 66, 120))
add("Means", "mean", "mean", mn, escalc("MN", mi = mean, sdi = sd, ni = n, data = mn), knha = TRUE)

# Effect sizes as given: studies that agree, that differ a great deal, and only two or three of them.
given <- function(name, yi, se, ...) add(name, "computed", "given", data.frame(effect = yi, se = se), data.frame(yi = yi, vi = se^2), ...)
given("Studies that agree", c(.21, .19, .24, .2, .22), c(.1, .12, .09, .15, .11))
given("Studies that differ a great deal", c(-1.2, .4, 2.9, .1, 1.8, -2.2), c(.1, .12, .09, .15, .11, .2), "PM")
given("Three studies, Knapp-Hartung", c(.12, .55, .31), c(.11, .14, .2), knha = TRUE)
given("Two studies", c(.1, .7), c(.15, .18), "DL")

writeLines(c("{", sprintf('  "made_with": "%s, metafor %s",', R.version.string, packageVersion("metafor")), '  "analyses": [', paste(unlist(out), collapse = ",\n"), "  ]", "}"), "reference.json")
cat(length(out), "analyses\n")
