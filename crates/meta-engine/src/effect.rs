//! Effect sizes and their sampling variances, worked out from what each study reports.
//!
//! A study's row can hold different statistics (means and SDs in one, only t in another). The first route in the list for
//! its scale whose statistics are all there is used, and the result says which it was. Definitions follow metafor's
//! `escalc`, which the results are checked against.

use prismqda_stats::dist::{ln_gamma, t_quantile};
use serde::{Deserialize, Serialize};

use crate::project::{parse_number, Measure, Row};

/// The scale the studies are combined on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Scale {
    /// Hedges' g: the standardized mean difference with the small-sample correction.
    HedgesG,
    /// Cohen's d, without the correction.
    CohenD,
    MeanDifference,
    /// Correlations, combined as Fisher's z.
    FisherZ,
    LogOddsRatio,
    LogRiskRatio,
    RiskDifference,
    /// A proportion, combined as its log odds.
    LogitProportion,
    Proportion,
    Mean,
    /// The effect size as given.
    Given,
}

impl Scale {
    /// The scales a kind of project can use, the usual one first.
    pub fn of(measure: Measure) -> &'static [Scale] {
        match measure {
            Measure::Correlation => &[Scale::FisherZ],
            Measure::MeanDifference => &[Scale::HedgesG, Scale::CohenD, Scale::MeanDifference],
            Measure::TwoByTwo => &[Scale::LogOddsRatio, Scale::LogRiskRatio, Scale::RiskDifference],
            Measure::Proportion => &[Scale::LogitProportion, Scale::Proportion],
            Measure::Mean => &[Scale::Mean],
            Measure::Computed => &[Scale::Given],
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Scale::HedgesG => "Hedges' g",
            Scale::CohenD => "Cohen's d",
            Scale::MeanDifference => "Mean difference",
            Scale::FisherZ => "Fisher's z",
            Scale::LogOddsRatio => "Log odds ratio",
            Scale::LogRiskRatio => "Log risk ratio",
            Scale::RiskDifference => "Risk difference",
            Scale::LogitProportion => "Log odds",
            Scale::Proportion => "Proportion",
            Scale::Mean => "Mean",
            Scale::Given => "Effect size",
        }
    }

    /// The name of the scale results are reported on, when it isn't the one they are combined on.
    pub fn reported_name(self) -> Option<&'static str> {
        match self {
            Scale::FisherZ => Some("Correlation"),
            Scale::LogOddsRatio => Some("Odds ratio"),
            Scale::LogRiskRatio => Some("Risk ratio"),
            Scale::LogitProportion => Some("Proportion"),
            _ => None,
        }
    }

    /// A value on the reported scale.
    pub fn reported(self, x: f64) -> f64 {
        match self {
            Scale::FisherZ => x.tanh(),
            Scale::LogOddsRatio | Scale::LogRiskRatio => x.exp(),
            Scale::LogitProportion => 1.0 / (1.0 + (-x).exp()),
            _ => x,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Effect {
    /// The effect size and its sampling variance, on the scale the studies are combined on.
    pub y: f64,
    pub v: f64,
    /// What it was worked out from, such as "t and group sizes".
    pub from: &'static str,
    /// The formula used, in plain text.
    pub formula: &'static str,
    /// Something the person should know about this one, such as an adjustment for a zero cell.
    pub note: Option<&'static str>,
}

/// Why a row has no effect size.
#[derive(Debug, Clone, PartialEq)]
pub enum Missing {
    /// No statistics have been entered.
    Empty,
    /// What is missing or wrong, as a sentence.
    Problem(String),
}

/// One way to work out an effect size: the statistics it needs, and the sum itself.
struct Route {
    needs: &'static [&'static str],
    from: &'static str,
    formula: &'static str,
    run: fn(&Values) -> Result<(f64, f64), String>,
}

/// The numbers a route asked for, by column id.
struct Values<'a> {
    row: &'a Row,
}

impl Values<'_> {
    /// A number a route needs. Routes run only after their numbers have been checked.
    fn get(&self, id: &str) -> f64 {
        self.row.cells.get(id).and_then(|t| parse_number(t)).unwrap_or(f64::NAN)
    }

    /// The sign from the direction column. F and p have none of their own.
    fn sign(&self) -> f64 {
        self.row.cells.get("direction").and_then(|t| direction(t)).unwrap_or(f64::NAN)
    }
}

fn direction(text: &str) -> Option<f64> {
    match text.trim().to_lowercase().as_str() {
        "+" | "+1" | "1" | "positive" => Some(1.0),
        "-" | "−" | "-1" | "−1" | "negative" => Some(-1.0),
        _ => None,
    }
}

/// The exact small-sample correction for a standardized mean difference with `m` degrees of freedom.
fn correction(m: f64) -> f64 {
    (ln_gamma(m / 2.0) - ln_gamma((m - 1.0) / 2.0)).exp() / (m / 2.0).sqrt()
}

/// A two-tailed p value's t, without a sign.
fn t_from_p(p: f64, df: f64) -> f64 {
    -t_quantile(p / 2.0, df)
}

fn standardized(d: f64, n1: f64, n2: f64, correct: bool) -> (f64, f64) {
    let y = if correct { correction(n1 + n2 - 2.0) * d } else { d };
    (y, 1.0 / n1 + 1.0 / n2 + y * y / (2.0 * (n1 + n2)))
}

fn from_t(v: &Values, t: f64) -> f64 {
    t * (1.0 / v.get("n1") + 1.0 / v.get("n2")).sqrt()
}

fn groups_df(v: &Values) -> f64 {
    v.get("n1") + v.get("n2") - 2.0
}

fn pooled(v: &Values) -> f64 {
    let (n1, n2) = (v.get("n1"), v.get("n2"));
    let sp = (((n1 - 1.0) * v.get("sd1").powi(2) + (n2 - 1.0) * v.get("sd2").powi(2)) / (n1 + n2 - 2.0)).sqrt();
    (v.get("mean1") - v.get("mean2")) / sp
}

/// The five ways to a standardized difference between two groups, and the one for a single group measured twice.
macro_rules! smd_routes {
    ($correct:literal, $name:literal, $j:literal) => {
        &[
            Route {
                needs: &["mean1", "sd1", "n1", "mean2", "sd2", "n2"],
                from: "means, SDs and group sizes",
                formula: concat!($name, " = ", $j, "(M1 − M2) / SDpooled"),
                run: |v| Ok(standardized(pooled(v), v.get("n1"), v.get("n2"), $correct)),
            },
            Route { needs: &["d", "n1", "n2"], from: "Cohen's d and group sizes", formula: concat!($name, " = ", $j, "d"), run: |v| Ok(standardized(v.get("d"), v.get("n1"), v.get("n2"), $correct)) },
            Route {
                needs: &["t", "n1", "n2"],
                from: "t and group sizes",
                formula: concat!($name, " = ", $j, "t √(1/n1 + 1/n2)"),
                run: |v| Ok(standardized(from_t(v, v.get("t")), v.get("n1"), v.get("n2"), $correct)),
            },
            Route {
                needs: &["f", "direction", "n1", "n2"],
                from: "F for two groups, its direction and group sizes",
                formula: concat!($name, " = ±", $j, "√F √(1/n1 + 1/n2)"),
                run: |v| Ok(standardized(from_t(v, v.sign() * v.get("f").sqrt()), v.get("n1"), v.get("n2"), $correct)),
            },
            Route {
                needs: &["p", "direction", "n1", "n2"],
                from: "p, its direction and group sizes",
                formula: concat!($name, " = ±", $j, "t √(1/n1 + 1/n2), with t from p on n1 + n2 − 2 df"),
                run: |v| Ok(standardized(from_t(v, v.sign() * t_from_p(v.get("p"), groups_df(v))), v.get("n1"), v.get("n2"), $correct)),
            },
            Route {
                needs: &["mean_pre", "sd_pre", "mean_post", "n_pairs", "r_pairs"],
                from: "one group's means before and after",
                formula: concat!($name, " = ", $j, "(Mafter − Mbefore) / SDbefore"),
                run: |v| {
                    let n = v.get("n_pairs");
                    let d = (v.get("mean_post") - v.get("mean_pre")) / v.get("sd_pre");
                    let y = if $correct { correction(n - 1.0) * d } else { d };
                    Ok((y, 2.0 * (1.0 - v.get("r_pairs")) / n + y * y / (2.0 * n)))
                },
            },
        ]
    };
}

/// Fisher's z of the correlation behind a regression coefficient's t, with `m` predictors in the model.
fn partial_z(t: f64, n: f64, m: f64) -> Result<(f64, f64), String> {
    if n - m - 2.0 <= 0.0 {
        return Err("N is too small for that many predictors.".into());
    }
    let r = t / (t * t + n - m - 1.0).sqrt();
    Ok((r.atanh(), 1.0 / (n - m - 2.0)))
}

const Z_ROUTES: &[Route] = &[
    Route { needs: &["r", "n"], from: "r and N", formula: "z = atanh(r)", run: |v| Ok((v.get("r").atanh(), 1.0 / (v.get("n") - 3.0))) },
    Route {
        needs: &["b", "se_b", "predictors", "n"],
        from: "a regression coefficient and its standard error",
        formula: "z = atanh(r), with t = b / SE and r = t / √(t² + N − predictors − 1)",
        run: |v| partial_z(v.get("b") / v.get("se_b"), v.get("n"), v.get("predictors")),
    },
    Route {
        needs: &["t", "predictors", "n"],
        from: "a regression coefficient's t",
        formula: "z = atanh(r), with r = t / √(t² + N − predictors − 1)",
        run: |v| partial_z(v.get("t"), v.get("n"), v.get("predictors")),
    },
    Route { needs: &["t", "n"], from: "t and N", formula: "z = atanh(r), with r = t / √(t² + N − 2)", run: |v| partial_z(v.get("t"), v.get("n"), 1.0) },
    Route {
        needs: &["p", "direction", "n"],
        from: "p, its direction and N",
        formula: "z = atanh(r), with r = ±t / √(t² + N − 2) and t from p on N − 2 df",
        run: |v| partial_z(v.sign() * t_from_p(v.get("p"), v.get("n") - 2.0), v.get("n"), 1.0),
    },
];

/// The cells of a 2 by 2 table, with ½ added to every cell of a study that has an empty one.
struct Table {
    a: f64,
    b: f64,
    c: f64,
    d: f64,
}

fn table(e1: f64, n1: f64, e2: f64, n2: f64) -> Table {
    let t = Table { a: e1, b: n1 - e1, c: e2, d: n2 - e2 };
    let h = if [t.a, t.b, t.c, t.d].contains(&0.0) { 0.5 } else { 0.0 };
    Table { a: t.a + h, b: t.b + h, c: t.c + h, d: t.d + h }
}

fn odds_ratio(t: Table) -> (f64, f64) {
    ((t.a * t.d / (t.b * t.c)).ln(), 1.0 / t.a + 1.0 / t.b + 1.0 / t.c + 1.0 / t.d)
}

fn risk_ratio(t: Table) -> (f64, f64) {
    let (n1, n2) = (t.a + t.b, t.c + t.d);
    ((t.a / n1 / (t.c / n2)).ln(), 1.0 / t.a - 1.0 / n1 + 1.0 / t.c - 1.0 / n2)
}

fn risk_difference(t: Table) -> (f64, f64) {
    let (n1, n2) = (t.a + t.b, t.c + t.d);
    let (p1, p2) = (t.a / n1, t.c / n2);
    (p1 - p2, p1 * (1.0 - p1) / n1 + p2 * (1.0 - p2) / n2)
}

macro_rules! table_routes {
    ($f:expr, $formula:literal) => {
        &[
            Route {
                needs: &["events1", "n1", "events2", "n2"],
                from: "events and totals",
                formula: $formula,
                run: |v| Ok($f(table(v.get("events1"), v.get("n1"), v.get("events2"), v.get("n2")))),
            },
            Route {
                needs: &["prop1", "n1", "prop2", "n2"],
                from: "proportions and totals",
                formula: $formula,
                run: |v| Ok($f(table(v.get("prop1") * v.get("n1"), v.get("n1"), v.get("prop2") * v.get("n2"), v.get("n2")))),
            },
        ]
    };
}

/// One group's events and the rest, with ½ added to both when either is empty.
fn single(e: f64, n: f64) -> (f64, f64) {
    if e == 0.0 || e == n {
        (e + 0.5, n - e + 0.5)
    } else {
        (e, n - e)
    }
}

fn logit((a, b): (f64, f64)) -> (f64, f64) {
    ((a / b).ln(), 1.0 / a + 1.0 / b)
}

fn proportion((a, b): (f64, f64)) -> (f64, f64) {
    let p = a / (a + b);
    (p, p * (1.0 - p) / (a + b))
}

macro_rules! single_routes {
    ($f:expr, $formula:literal) => {
        &[
            Route { needs: &["events", "n"], from: "events and total", formula: $formula, run: |v| Ok($f(single(v.get("events"), v.get("n")))) },
            Route { needs: &["prop", "n"], from: "proportion and total", formula: $formula, run: |v| Ok($f(single(v.get("prop") * v.get("n"), v.get("n")))) },
        ]
    };
}

fn routes(scale: Scale) -> &'static [Route] {
    match scale {
        Scale::HedgesG => smd_routes!(true, "g", "J "),
        Scale::CohenD => smd_routes!(false, "d", ""),
        Scale::MeanDifference => &[Route {
            needs: &["mean1", "sd1", "n1", "mean2", "sd2", "n2"],
            from: "means, SDs and group sizes",
            formula: "MD = M1 − M2",
            run: |v| Ok((v.get("mean1") - v.get("mean2"), v.get("sd1").powi(2) / v.get("n1") + v.get("sd2").powi(2) / v.get("n2"))),
        }],
        Scale::FisherZ => Z_ROUTES,
        Scale::LogOddsRatio => table_routes!(odds_ratio, "log OR = ln(odds 1 / odds 2)"),
        Scale::LogRiskRatio => table_routes!(risk_ratio, "log RR = ln(risk 1 / risk 2)"),
        Scale::RiskDifference => table_routes!(risk_difference, "RD = risk 1 − risk 2"),
        Scale::LogitProportion => single_routes!(logit, "log odds = ln(events / non-events)"),
        Scale::Proportion => single_routes!(proportion, "p = events / total"),
        Scale::Mean => &[Route { needs: &["mean", "sd", "n"], from: "mean, SD and n", formula: "M, with variance SD² / n", run: |v| Ok((v.get("mean"), v.get("sd").powi(2) / v.get("n"))) }],
        Scale::Given => &[Route { needs: &["effect", "se"], from: "the effect size given", formula: "As given, with variance SE²", run: |v| Ok((v.get("effect"), v.get("se").powi(2))) }],
    }
}

/// What is wrong with one statistic on its own, if anything.
fn check(id: &str, row: &Row) -> Option<&'static str> {
    if id == "direction" {
        return direction(&row.cells[id]).is_none().then_some("must be + or −");
    }
    let Some(x) = parse_number(&row.cells[id]) else { return Some("can't be read as a number") };
    let ok = match id {
        "n" | "n1" | "n2" | "n_pairs" | "predictors" => (x >= 1.0, "must be 1 or more"),
        "sd" | "sd1" | "sd2" | "sd_pre" | "se" | "se_b" => (x > 0.0, "must be more than 0"),
        "events" | "events1" | "events2" | "f" => (x >= 0.0, "can't be negative"),
        "r" | "r_pairs" => (x.abs() < 1.0, "must be between −1 and 1"),
        "prop" | "prop1" | "prop2" => ((0.0..=1.0).contains(&x), "must be from 0 to 1"),
        "p" => (x > 0.0 && x <= 1.0, "must be more than 0 and at most 1"),
        _ => (true, ""),
    };
    (!ok.0).then_some(ok.1)
}

fn name_of(measure: Measure, id: &str) -> &'static str {
    measure.statistics().iter().find(|(i, _)| *i == id).map_or("A statistic", |(_, n)| n)
}

/// "A", "A and B", or "A, B and C".
fn list(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => one.to_string(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

/// A row's effect size on a scale.
pub fn effect(row: &Row, measure: Measure, scale: Scale) -> Result<Effect, Missing> {
    if !measure.statistics().iter().any(|(id, _)| row.cells.contains_key(*id)) {
        return Err(Missing::Empty);
    }
    let problem = |s: String| Err(Missing::Problem(s));
    let absent = |r: &Route| -> Vec<&str> { r.needs.iter().filter(|id| !row.cells.contains_key(**id)).map(|id| name_of(measure, id)).collect() };
    let wrong = |r: &Route| r.needs.iter().filter(|id| row.cells.contains_key(**id)).find_map(|id| check(id, row).map(|why| format!("{} {why}.", name_of(measure, id))));
    let Some(route) = routes(scale).iter().find(|r| absent(r).is_empty()) else {
        // Name what the nearest route still needs: the one with most of its own statistics (sizes are shared by several),
        // then the one with the fewest gaps.
        let begun = |r: &Route| r.needs.iter().filter(|id| !matches!(**id, "n" | "n1" | "n2") && row.cells.contains_key(**id)).count();
        let nearest = routes(scale).iter().min_by_key(|r| (std::cmp::Reverse(begun(r)), absent(r).len())).expect("every scale has a route");
        // What was entered for it comes first: a word where a number belongs is the thing to correct.
        return problem(wrong(nearest).unwrap_or_else(|| format!("Still needs {}.", list(&absent(nearest)))));
    };
    if let Some(why) = wrong(route) {
        return problem(why);
    }
    let v = Values { row };
    for (e, n) in [("events1", "n1"), ("events2", "n2"), ("events", "n")] {
        if route.needs.contains(&e) && v.get(e) > v.get(n) {
            return problem(format!("{} is more than {}.", name_of(measure, e), name_of(measure, n)));
        }
    }
    if route.needs.contains(&"n1") && matches!(scale, Scale::HedgesG | Scale::CohenD) && groups_df(&v) < 2.0 {
        return problem("The groups are too small: n 1 and n 2 must add up to at least 4.".into());
    }
    if route.needs.contains(&"n_pairs") && v.get("n_pairs") < 3.0 {
        return problem("n (before and after) must be at least 3.".into());
    }
    if scale == Scale::FisherZ && v.get("n") <= 3.0 {
        return problem("N must be more than 3.".into());
    }
    let (y, var) = (route.run)(&v).map_err(Missing::Problem)?;
    if !(y.is_finite() && var.is_finite() && var > 0.0) {
        return problem("These numbers don't give a usable effect size.".into());
    }
    Ok(Effect { y, v: var, from: route.from, formula: route.formula, note: note(route, &v) })
}

fn note(route: &Route, v: &Values) -> Option<&'static str> {
    let has = |id: &'static str| route.needs.contains(&id);
    let count = |e: &'static str, p: &'static str, n: &'static str| if has(p) { v.get(p) * v.get(n) } else { v.get(e) };
    let edge = |e: f64, n: f64| e == 0.0 || e == n;
    if has("n2") && (has("events1") || has("prop1")) {
        let any = edge(count("events1", "prop1", "n1"), v.get("n1")) || edge(count("events2", "prop2", "n2"), v.get("n2"));
        return any.then_some("½ was added to each cell, because one is empty.");
    }
    if has("events") || has("prop") {
        return edge(count("events", "prop", "n"), v.get("n")).then_some("½ was added to events and non-events, because one is 0.");
    }
    if has("predictors") && v.get("predictors") > 1.0 {
        return Some("This is a partial correlation, because the model had other predictors. It isn't the same as a plain correlation.");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(cells: &[(&str, &str)]) -> Row {
        Row { id: 1, cells: cells.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect() }
    }

    fn why(cells: &[(&str, &str)], m: Measure, s: Scale) -> String {
        match effect(&row(cells), m, s) {
            Err(Missing::Problem(p)) => p,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn every_route_uses_statistics_the_project_can_have() {
        for m in [Measure::Correlation, Measure::MeanDifference, Measure::TwoByTwo, Measure::Proportion, Measure::Mean, Measure::Computed] {
            for s in Scale::of(m) {
                for id in routes(*s).iter().flat_map(|r| r.needs) {
                    assert!(m.statistics().iter().any(|(i, _)| i == id), "{m:?} {id}");
                }
            }
        }
    }

    #[test]
    fn what_is_missing_or_wrong_is_named() {
        use Measure::*;
        assert_eq!(effect(&row(&[("study", "A")]), Correlation, Scale::FisherZ), Err(Missing::Empty));
        assert_eq!(why(&[("r", ".4")], Correlation, Scale::FisherZ), "Still needs N.");
        assert_eq!(why(&[("n", "40")], Correlation, Scale::FisherZ), "Still needs r.");
        assert_eq!(why(&[("mean1", "4"), ("sd1", "1"), ("n1", "20"), ("mean2", "3")], MeanDifference, Scale::HedgesG), "Still needs SD 2 and n 2.");
        assert_eq!(why(&[("mean1", "4"), ("n1", "20"), ("n2", "20")], MeanDifference, Scale::HedgesG), "Still needs SD 1, Mean 2 and SD 2.");
        // F has no sign, so its direction is asked for and never assumed.
        assert_eq!(why(&[("f", "4"), ("n1", "20"), ("n2", "20")], MeanDifference, Scale::HedgesG), "Still needs Direction (+ or −).");
        assert_eq!(why(&[("r", "1.2"), ("n", "40")], Correlation, Scale::FisherZ), "r must be between −1 and 1.");
        assert_eq!(why(&[("r", "x"), ("n", "40")], Correlation, Scale::FisherZ), "r can't be read as a number.");
        // A mistake in what is there is named before what is still missing.
        assert_eq!(why(&[("r", "abc")], Correlation, Scale::FisherZ), "r can't be read as a number.");
        assert_eq!(why(&[("mean1", "4"), ("sd1", "0")], MeanDifference, Scale::HedgesG), "SD 1 must be more than 0.");
        assert_eq!(why(&[("r", ".5"), ("n", "3")], Correlation, Scale::FisherZ), "N must be more than 3.");
        assert_eq!(why(&[("events1", "9"), ("n1", "8"), ("events2", "1"), ("n2", "8")], TwoByTwo, Scale::LogOddsRatio), "Events 1 is more than Total 1.");
    }

    #[test]
    fn the_same_result_reported_different_ways_agrees() {
        let g = |cells| effect(&row(cells), Measure::MeanDifference, Scale::HedgesG).unwrap();
        let t = g(&[("t", "-2.5"), ("n1", "20"), ("n2", "25")]);
        let f = g(&[("f", "6.25"), ("direction", "−"), ("n1", "20"), ("n2", "25")]);
        assert!((t.y - f.y).abs() < 1e-14 && (t.v - f.v).abs() < 1e-14 && t.y < 0.0);
        // Means win over t when a study gives both.
        assert!(g(&[("mean1", "2"), ("sd1", "1"), ("n1", "9"), ("mean2", "1"), ("sd2", "1"), ("n2", "9"), ("t", "-9")]).y > 0.0);
    }
}
