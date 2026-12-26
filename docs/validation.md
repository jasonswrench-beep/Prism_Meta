# Validation

Prism Meta's results are compared with R's metafor. The last comparison covered 83 analyses and 6,999 values, made with
R 4.3.3 and metafor 4.4.0. The largest difference was 1e-9.

| Result | Must agree to |
|---|---|
| Effect sizes, variances, weights, the summary, its standard error, interval, test and prediction interval | 6 decimal places |
| Subgroups, regression coefficients, bias tests, leave-one-out and influence measures | 6 decimal places |
| Q, τ², τ, I², H², R² and their intervals | 5 decimal places |

## How to repeat it

```bash
cargo test -p meta-engine --test reference -- --nocapture                        # compare
cargo test -p meta-engine --test moderators_and_bias -- --nocapture              # compare moderators and bias
cd crates/meta-engine/tests/reference && Rscript make_reference.R                # make the reference values again
Rscript make_more.R                                                              # and those for moderators and bias
```

The studies are made up, from a fixed seed. None of metafor's code or data is in this repository, only its results.

## Settings that match metafor's

- Effect sizes: `ZCOR`, `ZPCOR`, `SMD`, `SMCR`, `MD`, `OR`, `RR`, `RD`, `PLO`, `PR` and `MN` in `escalc`. Cohen's d is `SMD` with
  `correct = FALSE`.
- Models: `rma` with `test = "z"`, or `"knha"` for the Knapp-Hartung adjustment.
- Heterogeneity intervals: `confint`, with its upper search limit raised so that small sets of studies get an interval.
- Subgroups that share one τ²: `rma` with the groups as a moderator. With their own τ²: `rma` for each group, and a
  fixed-effect `rma` of the group estimates for the test between them.
- Meta-regression: `rma` with `mods`, and `anova` for each moderator.
- Egger's test and PET: `regtest` with `model = "lm"`. PEESE: R's `lm`, weighted by precision, on the variance.
- Rank correlation: `ranktest`. From 50 effect sizes on, Prism Meta uses the normal approximation instead of the exact
  *p* value.
- Trim and fill: `trimfill` for the number and side. The summary with the added effect sizes is `rma` on the filled data
  with the analysis's own settings, because `trimfill`'s last step leaves out the Knapp-Hartung adjustment.
  The version with a fixed-effect model to find them is `trimfill` of an `rma` with `method = "FE"`.
- Fail-safe N: `fsn`. Leave-one-out and influence: `leave1out` and `influence`, with its default limits for flags.

## Published results

Five data sets were also taken through the app, from importing the file to saving the report, and compared with the
results printed in Harrer, Cuijpers, Furukawa, and Ebert's *Doing Meta-Analysis With R: A Hands-On Guide* (2021, Chapman &
Hall/CRC). "Agree" means to the decimals the app shows. The data stay with
the book and aren't copied here.

| Data | Compared | Result |
|---|---|---|
| 29 correlations of health with well-being | Summary, interval, test, Q, τ² and its interval | All agree |
| 9 studies' means and standard deviations | Hedges' g, interval, *p*, τ² | All agree |
| 18 standardized mean differences | Summary, prediction interval, τ², two subgroup analyses, two meta-regressions, Egger's test, trim and fill, the summary without three studies | All agree, except as below |
| 18 studies' events, as risk ratios | Summary, interval, test, Q, τ² and its interval | All agree |
| 36 effect sizes with two moderators | Two meta-regressions: coefficients, tests, τ², R² | All agree |

The book differs in three places, each a choice of method:

- **I²** is worked out from Q there, and from τ² here and in metafor (62.6% and 64.6% for the 18 mean differences).
- **Trim and fill** looks for missing effect sizes with a fixed-effect model there, and with the analysis's own model here
  and in metafor (8 and 0 found for the same data). When the two disagree, the table's note gives both.
- **Subgroups that share one τ²**, with the Knapp-Hartung adjustment: the book adjusts each group's interval by itself and
  tests the difference with chi-square. Here one adjustment covers the whole model and the test is an *F* test, as in
  metafor and in the book's own meta-regression on that moderator.

## Not compared with metafor

- The converter among d, g, r and odds ratios. Its tests check it against values worked out in R from the published
  formulas, and by converting there and back.

## Analyses

| Analysis | Effect sizes | Largest difference |
|---|---|---|
| Correlations, FE | 14 | 4e-14 |
| Correlations, REML | 14 | 2e-11 |
| Correlations, ML | 14 | 2e-11 |
| Correlations, DL | 14 | 2e-11 |
| Correlations, PM | 14 | 2e-11 |
| Correlations, HE | 14 | 2e-11 |
| Correlations, SJ | 14 | 2e-11 |
| Correlations, Knapp-Hartung, REML | 14 | 2e-11 |
| Correlations, Knapp-Hartung, DL | 14 | 2e-11 |
| Correlations, Knapp-Hartung, PM | 14 | 2e-11 |
| Correlations, Knapp-Hartung, SJ | 14 | 2e-11 |
| Correlations, 90% intervals | 14 | 1e-13 |
| Correlations, 99% intervals, Knapp-Hartung | 14 | 2e-13 |
| Correlations from r, t, p and regression | 8 | 9e-13 |
| Hedges' g, FE | 11 | 3e-13 |
| Hedges' g, REML | 11 | 9e-13 |
| Hedges' g, ML | 11 | 9e-13 |
| Hedges' g, DL | 11 | 9e-13 |
| Hedges' g, PM | 11 | 9e-13 |
| Hedges' g, HE | 11 | 9e-13 |
| Hedges' g, SJ | 11 | 9e-13 |
| Hedges' g, Knapp-Hartung | 11 | 9e-13 |
| Cohen's d | 11 | 1e-13 |
| Raw mean differences, REML | 11 | 1e-14 |
| Raw mean differences, DL | 11 | 1e-14 |
| Raw mean differences, HE | 11 | 1e-14 |
| Hedges' g from six kinds of report | 8 | 4e-12 |
| Cohen's d from six kinds of report | 8 | 1e-11 |
| Odds ratios, FE | 12 | 1e-14 |
| Odds ratios, REML | 12 | 2e-12 |
| Odds ratios, PM | 12 | 2e-13 |
| Risk ratios, REML | 12 | 9e-13 |
| Risk ratios, ML | 12 | 8e-12 |
| Risk differences, REML | 12 | 1e-10 |
| Risk differences, DL | 12 | 1e-10 |
| Odds ratios from proportions | 4 | 1e-14 |
| Proportions as log odds | 6 | 2e-12 |
| Proportions | 6 | 9e-12 |
| Means | 5 | 2e-12 |
| Studies that agree | 5 | 4e-15 |
| Studies that differ a great deal | 6 | 9e-13 |
| Three studies, Knapp-Hartung | 3 | 4e-12 |
| Two studies | 2 | 2e-12 |
| Subgroups, FE | 24 | 2e-15 |
| Regression on year, FE | 24 | 5e-11 |
| Subgroups, REML | 24 | 4e-13 |
| Regression on year, REML | 24 | 5e-11 |
| Subgroups, ML | 24 | 4e-13 |
| Regression on year, ML | 24 | 4e-11 |
| Subgroups, DL | 24 | 5e-15 |
| Regression on year, DL | 24 | 2e-10 |
| Subgroups, PM | 24 | 2e-15 |
| Regression on year, PM | 24 | 4e-11 |
| Subgroups, HE | 24 | 1e-14 |
| Regression on year, HE | 24 | 5e-11 |
| Subgroups, SJ | 24 | 2e-15 |
| Regression on year, SJ | 24 | 4e-11 |
| Subgroups with their own spread, REML | 24 | 7e-10 |
| Subgroups with their own spread, DL | 24 | 3e-14 |
| Subgroups with their own spread, PM | 24 | 1e-13 |
| Subgroups with their own spread, Knapp-Hartung | 24 | 7e-10 |
| Subgroups, Knapp-Hartung | 24 | 1e-14 |
| A subgroup with one effect size | 24 | 2e-12 |
| A subgroup with one effect size, shared spread | 24 | 1e-13 |
| Regression on year, Knapp-Hartung | 24 | 5e-11 |
| Regression on four moderators, FE | 24 | 2e-11 |
| Regression on four moderators, REML | 24 | 8e-11 |
| Regression on four moderators, PM | 24 | 4e-11 |
| Regression on four moderators, Knapp-Hartung | 24 | 8e-11 |
| Regression on words only | 24 | 3e-12 |
| Bias and influence, FE | 24 | 1e-13 |
| Bias and influence, REML | 24 | 4e-12 |
| Bias and influence, ML | 24 | 2e-12 |
| Bias and influence, DL | 24 | 1e-13 |
| Bias and influence, PM | 24 | 8e-12 |
| Bias and influence, HE | 24 | 1e-13 |
| Bias and influence, SJ | 24 | 1e-13 |
| Bias and influence, Knapp-Hartung | 24 | 4e-12 |
| Missing on the left | 15 | 1e-9 |
| Missing on the right | 15 | 1e-9 |
| Missing on the right, Knapp-Hartung | 15 | 9e-14 |
| One study far from the rest | 9 | 5e-11 |
| Few studies | 4 | 4e-12 |
