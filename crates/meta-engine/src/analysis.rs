//! A meta-analysis of a project's rows: which were used, the summary effect and how much the studies differ.

use std::collections::BTreeMap;

use prismqda_stats::dist::{chisq_sf, norm_quantile, norm_two_sided, t_quantile, t_two_sided};
use serde::{Deserialize, Serialize};

use crate::effect::{effect, Effect, Missing, Scale};
use crate::linalg::Mat;
use crate::model::{fit, tau2_ci, Method};
use crate::moderators::{regression, subgroups, Codes, Moderator, Regression, Subgroups};
use crate::project::{parse_number, Column, Kind, Project, Role, Row};
use crate::Result;

/// Everything that decides an analysis, so that saving it is enough to run it again.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub scale: Scale,
    #[serde(default)]
    pub method: Method,
    /// The Knapp-Hartung adjustment: a t test and interval that allow for the uncertainty in τ².
    #[serde(default)]
    pub knapp_hartung: bool,
    #[serde(default = "level")]
    pub level: f64,
    /// Only rows with this outcome, when set.
    #[serde(default)]
    pub outcome: Option<String>,
    /// Rows the person left out of this analysis.
    #[serde(default)]
    pub left_out: Vec<u64>,
    /// The column whose values make the subgroups.
    #[serde(default)]
    pub subgroup: Option<String>,
    /// Gives each subgroup its own τ² instead of one they share.
    #[serde(default)]
    pub separate_tau2: bool,
    /// The columns in the meta-regression.
    #[serde(default)]
    pub moderators: Vec<String>,
}

impl Settings {
    pub fn new(scale: Scale) -> Settings {
        Settings { scale, method: Method::default(), knapp_hartung: false, level: level(), outcome: None, left_out: vec![], subgroup: None, separate_tau2: false, moderators: vec![] }
    }
}

fn level() -> f64 {
    0.95
}

/// An estimate with its interval, on the scale the studies were combined on.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Interval {
    pub estimate: f64,
    pub lower: f64,
    pub upper: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Study {
    pub row: u64,
    pub label: String,
    pub outcome: Option<String>,
    #[serde(flatten)]
    pub effect: Effect,
    pub lower: f64,
    pub upper: f64,
    /// The study's share of the summary, in percent.
    pub weight: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Skipped {
    pub row: u64,
    pub label: String,
    pub why: String,
    /// The person's own choice, rather than a problem with the row.
    pub by_choice: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Heterogeneity {
    pub q: f64,
    pub df: f64,
    pub p: f64,
    /// The bounds are missing for a fixed-effect model. I² is in percent.
    pub i2: f64,
    pub h2: f64,
    /// Random effects only.
    pub random: Option<RandomPart>,
}

#[derive(Debug, Clone, Serialize)]
pub struct RandomPart {
    pub tau2: Interval,
    pub tau: Interval,
    pub i2: Interval,
    pub h2: Interval,
    /// Where the true effect of a new, similar study would be expected to fall.
    pub prediction: Interval,
}

#[derive(Debug, Clone, Serialize)]
pub struct Analysis {
    pub settings: Settings,
    pub scale_name: &'static str,
    /// The scale to report on when it differs, such as the correlation for Fisher's z.
    pub reported_name: Option<&'static str>,
    pub summary: Interval,
    pub reported: Interval,
    pub reported_prediction: Option<Interval>,
    pub se: f64,
    /// z, or t with the Knapp-Hartung adjustment.
    pub statistic: f64,
    pub statistic_df: Option<f64>,
    pub p: f64,
    pub heterogeneity: Heterogeneity,
    pub subgroups: Option<Subgroups>,
    pub regression: Option<Regression>,
    pub studies: Vec<Study>,
    pub skipped: Vec<Skipped>,
    /// What the person should know before relying on the result.
    pub warnings: Vec<String>,
}

pub fn label(project: &Project, row: u64) -> String {
    let i = project.rows.iter().position(|r| r.id == row);
    let named = i.and_then(|i| project.rows[i].cells.get("study").cloned());
    named.unwrap_or_else(|| format!("Row {}", i.map_or(0, |i| i + 1)))
}

pub fn analyze(project: &Project, settings: &Settings) -> Result<Analysis> {
    let scale = settings.scale;
    if !Scale::of(project.measure).contains(&scale) {
        return Err(format!("{} can't be worked out from the statistics in this project.", scale.name()));
    }
    if !(0.5..1.0).contains(&settings.level) {
        return Err("The confidence level must be at least 50% and less than 100%.".into());
    }
    let random = settings.method != Method::Fe;
    if settings.knapp_hartung && !random {
        return Err("The Knapp-Hartung adjustment is for random-effects models.".into());
    }
    let by = settings.subgroup.iter().chain(&settings.moderators).map(|id| column(project, id)).collect::<Result<Vec<_>>>()?;
    let (mut used, mut skipped) = (Vec::new(), Vec::new());
    for r in &project.rows {
        let mut skip = |why: String, by_choice| skipped.push(Skipped { row: r.id, label: label(project, r.id), why, by_choice });
        if settings.outcome.as_ref().is_some_and(|o| r.cells.get("outcome") != Some(o)) {
            continue;
        }
        if settings.left_out.contains(&r.id) && !r.cells.is_empty() {
            skip("You left this one out.".into(), true);
            continue;
        }
        match effect(r, project.measure, scale) {
            // Every part of an analysis uses the same effect sizes, so one without a code is in none of them.
            Ok(e) => match by.iter().find_map(|c| missing_code(r, c)) {
                Some(why) => skip(why, false),
                None => used.push((r, e)),
            },
            Err(Missing::Empty) => {
                // A row with only a study name is a study waiting for its numbers; an empty row is nothing.
                if r.cells.contains_key("study") {
                    skip("No statistics have been entered.".into(), false);
                }
            }
            Err(Missing::Problem(why)) => skip(why, false),
        }
    }
    let k = used.len();
    if k < 2 {
        let first = skipped.iter().find(|s| !s.by_choice).map(|s| format!(" {} isn't used: {}", s.label, s.why)).unwrap_or_default();
        return Err(format!("A meta-analysis needs at least 2 usable effect sizes. This one has {k}.{first}"));
    }
    let y: Vec<f64> = used.iter().map(|(_, e)| e.y).collect();
    let v: Vec<f64> = used.iter().map(|(_, e)| e.v).collect();
    let x: Mat = vec![vec![1.0]; k];
    let f = fit(&y, &v, &x, settings.method, settings.knapp_hartung).ok_or("The model couldn't be fitted to these effect sizes.")?;

    let tail = 1.0 - (1.0 - settings.level) / 2.0;
    let z = norm_quantile(tail);
    let crit = if settings.knapp_hartung { t_quantile(tail, f.df) } else { z };
    let (estimate, se) = (f.beta[0], f.vb[0][0].sqrt());
    let around = |half: f64| Interval { estimate, lower: estimate - half, upper: estimate + half };
    let summary = around(crit * se);
    // With Knapp-Hartung, studies that agree exactly give a standard error of 0.
    let statistic = estimate / se;
    let p = if settings.knapp_hartung { t_two_sided(statistic, f.df) } else { norm_two_sided(statistic) };
    if !(statistic.is_finite() && p.is_finite()) {
        return Err("The effect sizes agree so exactly that the Knapp-Hartung adjustment can't be used. Turn it off.".into());
    }

    let part = random.then(|| {
        let (lo, hi) = tau2_ci(&y, &v, &x, settings.level);
        let i2 = |t: f64| 100.0 * t / (f.vt + t);
        let h2 = |t: f64| (f.vt + t) / f.vt;
        let along = |g: &dyn Fn(f64) -> f64| Interval { estimate: g(f.tau2), lower: g(lo), upper: g(hi) };
        RandomPart { tau2: along(&|t| t), tau: along(&f64::sqrt), i2: along(&i2), h2: along(&h2), prediction: around(crit * (se * se + f.tau2).sqrt()) }
    });
    let codes = |id: &String| -> Result<Moderator> {
        let c = column(project, id)?;
        let texts = || used.iter().map(|(r, _)| r.cells.get(id).cloned().unwrap_or_default());
        let codes = match c.kind {
            Kind::Number => Codes::Number(texts().filter_map(|t| parse_number(&t)).collect()),
            Kind::Text => Codes::Text(texts().collect()),
        };
        Ok(Moderator { id: id.clone(), name: c.name.clone(), codes })
    };
    // Moderators that can't be used leave the rest of the analysis as it is, with the reason beside it.
    let mut problems = Vec::new();
    let subgroups = settings.subgroup.as_ref().map(codes).transpose()?.and_then(|m| subgroups(&y, &v, settings, &m).map_err(|e| problems.push(e)).ok());
    let moderators = settings.moderators.iter().map(codes).collect::<Result<Vec<_>>>()?;
    let regression = if moderators.is_empty() { None } else { regression(&y, &v, settings, &moderators, f.tau2).map_err(|e| problems.push(e)).ok() };

    let report = |i: Interval| Interval { estimate: scale.reported(i.estimate), lower: scale.reported(i.lower), upper: scale.reported(i.upper) };

    let sum_w: f64 = f.w.iter().sum();
    let studies: Vec<Study> = used
        .into_iter()
        .zip(&f.w)
        .map(|((r, e), w)| {
            let half = z * e.v.sqrt();
            Study { row: r.id, label: label(project, r.id), outcome: r.cells.get("outcome").cloned(), lower: e.y - half, upper: e.y + half, effect: e, weight: 100.0 * w / sum_w }
        })
        .collect();
    Ok(Analysis {
        settings: settings.clone(),
        scale_name: scale.name(),
        reported_name: scale.reported_name(),
        summary,
        reported: report(summary),
        reported_prediction: part.as_ref().map(|r| report(r.prediction)),
        se,
        statistic,
        statistic_df: settings.knapp_hartung.then_some(f.df),
        p,
        heterogeneity: Heterogeneity { q: f.qe, df: f.df, p: chisq_sf(f.qe, f.df), i2: f.i2, h2: f.h2, random: part },
        warnings: warnings(&studies).into_iter().chain(problems).collect(),
        subgroups,
        regression,
        studies,
        skipped,
    })
}

/// A column effect sizes can be grouped or compared by.
fn column<'a>(project: &'a Project, id: &str) -> Result<&'a Column> {
    let c = project.columns.iter().find(|c| c.id == id && (c.role == Role::Moderator || (c.role == Role::Label && c.id != "study")));
    c.ok_or_else(|| "A moderator in this analysis is no longer in the study table.".into())
}

fn missing_code(r: &Row, c: &Column) -> Option<String> {
    match r.cells.get(&c.id) {
        None => Some(format!("It has no value for {}.", c.name)),
        Some(t) if c.kind == Kind::Number && parse_number(t).is_none() => Some(format!("Its value for {} isn't a number.", c.name)),
        Some(_) => None,
    }
}

fn warnings(studies: &[Study]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for s in studies {
        *seen.entry(s.label.trim().to_lowercase()).or_default() += 1;
    }
    let repeated = seen.values().filter(|n| **n > 1).count();
    if repeated > 0 {
        let who = if repeated == 1 { "1 study has".to_string() } else { format!("{repeated} studies have") };
        out.push(format!("{who} more than one effect size. This model treats every effect size as independent, so the interval may be too narrow. Consider keeping one effect size for each study."));
    }
    if studies.iter().any(|s| s.effect.note.is_some_and(|n| n.contains("partial correlation"))) && !studies.iter().all(|s| s.effect.note.is_some_and(|n| n.contains("partial correlation"))) {
        out.push("Some effect sizes are partial correlations and others are plain correlations. They don't measure the same thing.".into());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Measure;

    fn project(rows: &[(&str, &str, &str)]) -> Project {
        let mut p = Project::new("T", Measure::Correlation);
        for (i, (s, r, n)) in rows.iter().enumerate() {
            for (col, text) in [("study", s), ("r", r), ("n", n)] {
                p.set_cell(i as u64 + 1, col, text).unwrap();
            }
        }
        p
    }

    fn settings(method: Method, knapp_hartung: bool) -> Settings {
        Settings { method, knapp_hartung, ..Settings::new(Scale::FisherZ) }
    }

    #[test]
    fn rows_left_out_are_listed_with_the_reason() {
        let a = analyze(&project(&[("A", ".3", "50"), ("B", ".5", "60"), ("C", ".5", ""), ("D", "", ""), ("a ", ".2", "40")]), &settings(Method::Reml, false)).unwrap();
        assert_eq!(a.studies.len(), 3);
        assert_eq!(a.skipped.iter().map(|s| s.why.as_str()).collect::<Vec<_>>(), ["Still needs N.", "No statistics have been entered."]);
        assert!(a.warnings[0].starts_with("1 study has more than one"));
        assert!((a.studies.iter().map(|s| s.weight).sum::<f64>() - 100.0).abs() < 1e-9);
        assert_eq!(a.reported.estimate, a.summary.estimate.tanh());
    }

    #[test]
    fn an_analysis_can_use_one_outcome_and_leave_rows_out() {
        let mut p = project(&[("A", ".3", "50"), ("B", ".5", "60"), ("C", ".5", "70"), ("D", ".1", "90")]);
        for (row, o) in [(1, "x"), (2, "x"), (3, "y"), (4, "x")] {
            p.set_cell(row, "outcome", o).unwrap();
        }
        let a = analyze(&p, &Settings { outcome: Some("x".into()), left_out: vec![2], ..Settings::new(Scale::FisherZ) }).unwrap();
        assert_eq!(a.studies.iter().map(|s| s.label.as_str()).collect::<Vec<_>>(), ["A", "D"]);
        assert!(a.skipped.len() == 1 && a.skipped[0].by_choice);
    }

    #[test]
    fn impossible_requests_are_explained() {
        let two = project(&[("A", ".3", "50"), ("B", ".3", "50")]);
        assert!(analyze(&project(&[("A", ".3", "50")]), &settings(Method::Reml, false)).unwrap_err().contains("at least 2"));
        assert!(analyze(&two, &settings(Method::Fe, true)).unwrap_err().contains("random-effects"));
        assert!(analyze(&two, &settings(Method::Reml, true)).unwrap_err().contains("agree so exactly"));
        assert!(analyze(&two, &Settings { scale: Scale::HedgesG, ..settings(Method::Reml, false) }).is_err());
        // Studies that agree exactly are fine for every estimator without the adjustment.
        for m in [Method::Fe, Method::Reml, Method::Ml, Method::Dl, Method::Pm, Method::He, Method::Sj] {
            let a = analyze(&two, &settings(m, false)).unwrap();
            assert!(a.p.is_finite() && a.heterogeneity.i2 == 0.0, "{m:?} {a:?}");
        }
    }
}
