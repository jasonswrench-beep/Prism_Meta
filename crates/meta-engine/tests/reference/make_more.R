# Reference values for tests/moderators_and_bias.rs, from R's metafor. Run from this folder: Rscript make_more.R
#
# The studies are made up here, from a fixed seed. None of metafor's own data or code is used: only its results are
# written, to more.json.
suppressMessages(library(metafor))
set.seed(20261227)
tight <- list(threshold = 1e-13, maxiter = 10000, tol = 1e-13)
num <- function(x) ifelse(is.finite(x), sprintf("%.17g", x), "null")
arr <- function(x) paste0("[", paste(x, collapse = ", "), "]")
obj <- function(l) paste0("{", paste0('"', names(l), '": ', unlist(l), collapse = ", "), "}")
vals <- function(...) { x <- c(...); obj(as.list(setNames(num(x), names(x)))) }
bool <- function(x) arr(tolower(as.logical(x)))
out <- c()
model <- function(m, knha, ...) suppressWarnings(rma(..., method = m, test = if (knha) "knha" else "z", control = tight))
test <- function(stat, df, p, prefix) setNames(c(stat, df, p), paste0(prefix, c("", "_df", "_p")))
ci <- function(prefix, b, se, lo, hi, p) setNames(c(b, se, lo, hi, p), paste0(prefix, c("", "_se", "_lower", "_upper", "_p")))

# One set of studies under one group of settings: everything metafor says about it.
add <- function(name, d, method = "REML", knha = FALSE, separate = FALSE, subgroup = NULL, moderators = NULL, side = NULL) {
  y <- d$effect; v <- d$se^2
  r <- model(method, knha, y, v)
  parts <- list(name = sprintf('"%s"', name), method = sprintf('"%s"', tolower(method)), knapp_hartung = tolower(knha), separate_tau2 = tolower(separate),
                subgroup = if (is.null(subgroup)) "null" else sprintf('"%s"', subgroup), moderators = arr(sprintf('"%s"', moderators)),
                rows = arr(apply(d, 1, function(x) paste0("{", paste0('"', names(d), '": "', trimws(x), '"', collapse = ", "), "}"))))
  if (!is.null(subgroup)) {
    g <- factor(d[[subgroup]])
    if (separate) {
      fits <- lapply(levels(g), function(l) model(method, knha && sum(g == l) > 1, y[g == l], v[g == l]))
      est <- sapply(fits, function(f) f$beta[1]); se <- sapply(fits, function(f) f$se)
      b <- rma(est, sei = se, mods = ~ factor(seq_along(est)), method = "FE")
      groups <- lapply(fits, function(f) vals(ci("b", f$beta[1], f$se, f$ci.lb, f$ci.ub, f$pval), if (f$k > 1) c(tau2 = f$tau2, i2 = f$I2, q = f$QE, q_p = f$QEp)))
      parts$between <- vals(q = b$QM, p = b$QMp)
    } else {
      cells <- model(method, knha, y, v, mods = ~ g - 1, data = data.frame(g)); b <- model(method, knha, y, v, mods = ~ g, data = data.frame(g))
      groups <- lapply(seq_along(levels(g)), function(j) {
        own <- if (sum(g == levels(g)[j]) > 1) rma(y[g == levels(g)[j]], v[g == levels(g)[j]], method = "FE")
        vals(ci("b", cells$beta[j], cells$se[j], cells$ci.lb[j], cells$ci.ub[j], cells$pval[j]), if (!is.null(own)) c(q = own$QE, q_p = own$QEp))
      })
      parts$between <- vals(q = b$QM, p = b$QMp, if (method != "FE") c(tau2 = b$tau2))
    }
    parts$groups <- arr(unlist(groups))
  }
  if (!is.null(moderators)) {
    f <- model(method, knha, y, v, mods = as.formula(paste("~", paste(moderators, collapse = " + "))), data = d)
    parts$coefficients <- arr(sapply(seq_along(f$beta), function(j) vals(ci("b", f$beta[j], f$se[j], f$ci.lb[j], f$ci.ub[j], f$pval[j]), statistic = f$zval[j])))
    parts$model <- vals(test(f$QM, f$QMdf[1], f$QMp, "omnibus"), residual = f$QE, residual_p = f$QEp, i2 = f$I2, if (method != "FE") c(tau2 = f$tau2, r2 = f$R2))
    which <- attr(model.matrix(as.formula(paste("~", paste(moderators, collapse = " + "))), d), "assign")
    parts$terms <- arr(sapply(seq_along(moderators), function(j) { a <- anova(f, btt = which(which == j)); vals(test(a$QM, a$QMdf[1], a$QMp, "t")) }))
    one <- moderators[sapply(moderators, function(m) is.numeric(d[[m]]))][1]
    if (!is.na(one)) {
      # The line at three values of the first number, with everything else at its average.
      X <- model.matrix(f)[, -1, drop = FALSE]; at <- range(d[[one]]); at <- c(at[1], mean(at), at[2])
      new <- matrix(colMeans(X), 3, ncol(X), byrow = TRUE); new[, colnames(X) == one] <- at
      pr <- predict(f, newmods = new)
      parts$line <- arr(sapply(1:3, function(i) vals(x = at[i], estimate = pr$pred[i], lower = pr$ci.lb[i], upper = pr$ci.ub[i])))
    }
  }
  if (is.null(subgroup) && is.null(moderators)) {
    e <- regtest(y, v, model = "lm"); pet <- summary(lm(y ~ sqrt(v), weights = 1 / v)); peese <- lm(y ~ v, weights = 1 / v); s <- summary(peese)$coefficients
    k <- suppressWarnings(ranktest(y, v)); t <- trimfill(r)
    # The same with a fixed-effect model to find the missing ones, and the analysis's own settings for the summary.
    u <- trimfill(model("FE", FALSE, y, v)); z <- model(method, knha, as.numeric(u$yi), u$vi)
    # trimfill's own last step uses a looser tolerance and leaves out the Knapp-Hartung adjustment, so the filled data are
    # fitted again with this analysis's settings.
    w <- model(method, knha, as.numeric(t$yi), t$vi)
    parts$bias <- vals(egger_t = e$zval, egger_p = e$pval, pet = e$est, pet_lower = e$ci.lb, pet_upper = e$ci.ub, pet_p = pet$coefficients[1, 4],
                       peese = s[1, 1], peese_lower = confint(peese)[1, 1], peese_upper = confint(peese)[1, 2], peese_p = s[1, 4],
                       rank = as.numeric(k$tau), rank_p = k$pval, added = t$k0, added_se = t$se.k0, filled = w$beta[1], filled_se = w$se, filled_lower = w$ci.lb, filled_upper = w$ci.ub,
                       filled_tau2 = w$tau2, fixed_added = u$k0, fixed_filled = z$beta[1], fixed_lower = z$ci.lb, fixed_upper = z$ci.ub, fail_safe = fsn(y, v)$fsnum)
    parts$side <- sprintf('"%s"', t$side)
    l <- leave1out(r); i <- influence(r); n <- i$inf
    parts$without <- obj(lapply(list(b = l$estimate, se = l$se, lower = l$ci.lb, upper = l$ci.ub, p = l$pval, q = l$Q, tau2 = if (is.null(l$tau2)) 0 * y else l$tau2, i2 = l$I2,
                                     residual = n$rstudent, dffits = n$dffits, cook = n$cook.d, cov_ratio = n$cov.r, hat = n$hat, dfbeta = i$dfbs$intrcpt), function(x) arr(num(x))))
    parts$influential <- bool(i$is.infl)
  }
  out <<- c(out, paste0("  ", obj(parts)))
}

k <- 24
d <- data.frame(se = round(sqrt(1 / sample(25:260, k)), 3), country = sample(c("Chile", "Kenya", "Norway"), k, TRUE), design = sample(c("Experiment", "Survey"), k, TRUE), year = sample(1995:2024, k), age = round(runif(k, 18, 60), 1))
d$effect <- round(.2 + .25 * (d$country == "Kenya") + .012 * (d$year - 2010) + rnorm(k, 0, sqrt(.02 + d$se^2)), 3)
for (m in c("FE", "REML", "ML", "DL", "PM", "HE", "SJ")) {
  add(paste("Subgroups,", m), d, m, subgroup = "country")
  add(paste("Regression on year,", m), d, m, moderators = "year")
}
for (m in c("REML", "DL", "PM")) add(paste("Subgroups with their own spread,", m), d, m, separate = TRUE, subgroup = "country")
add("Subgroups with their own spread, Knapp-Hartung", d, knha = TRUE, separate = TRUE, subgroup = "country")
add("Subgroups, Knapp-Hartung", d, knha = TRUE, subgroup = "country")
one <- d; one$country[one$country == "Chile"][-1] <- "Kenya"
add("A subgroup with one effect size", one, separate = TRUE, subgroup = "country")
add("A subgroup with one effect size, shared spread", one, subgroup = "country")
add("Regression on year, Knapp-Hartung", d, knha = TRUE, moderators = "year")
for (m in c("FE", "REML", "PM")) add(paste("Regression on four moderators,", m), d, m, moderators = c("year", "country", "design", "age"))
add("Regression on four moderators, Knapp-Hartung", d, knha = TRUE, moderators = c("year", "country", "design", "age"))
add("Regression on words only", d, moderators = c("country", "design"))
for (m in c("FE", "REML", "ML", "DL", "PM", "HE", "SJ")) add(paste("Bias and influence,", m), d, m)
add("Bias and influence, Knapp-Hartung", d, knha = TRUE)
# Small studies with large effects, on each side, and one study far from the rest.
b <- data.frame(se = round(runif(15, .05, .4), 3)); b$effect <- round(.1 + 1.6 * b$se + rnorm(15, 0, b$se / 2), 3)
add("Missing on the left", b); b$effect <- -b$effect; add("Missing on the right", b); add("Missing on the right, Knapp-Hartung", b, "DL", knha = TRUE)
far <- d[1:9, c("se", "effect")]; far$effect[4] <- 2.1; add("One study far from the rest", far); add("Few studies", d[1:4, c("se", "effect")])

writeLines(c("{", sprintf('  "made_with": "%s, metafor %s",', R.version.string, packageVersion("metafor")), '  "analyses": [', paste(out, collapse = ",\n"), "  ]", "}"), "more.json")
cat(length(out), "analyses\n")
