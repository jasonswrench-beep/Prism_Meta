# Validation

Prism Meta's results are compared with R's metafor. The last comparison covered 43 analyses and 2,247 values, made with
R 4.3.3 and metafor 4.4.0. The largest difference was 1e-10.

| Result | Must agree to |
|---|---|
| Effect sizes, variances, weights, the summary, its standard error, interval, test and prediction interval | 6 decimal places |
| Q, τ², τ, I², H² and their intervals | 5 decimal places |

## How to repeat it

```bash
cargo test -p meta-engine --test reference -- --nocapture                        # compare
cd crates/meta-engine/tests/reference && Rscript make_reference.R                # make the reference values again
```

The studies are made up, from a fixed seed. None of metafor's code or data is in this repository, only its results.

## Settings that match metafor's

- Effect sizes: `ZCOR`, `ZPCOR`, `SMD`, `SMCR`, `MD`, `OR`, `RR`, `RD`, `PLO`, `PR` and `MN` in `escalc`. Cohen's d is `SMD` with
  `correct = FALSE`.
- Models: `rma` with `test = "z"`, or `"knha"` for the Knapp-Hartung adjustment.
- Heterogeneity intervals: `confint`, with its upper search limit raised so that small sets of studies get an interval.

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
