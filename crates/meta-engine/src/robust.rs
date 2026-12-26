//! How far a summary can be trusted: signs of publication bias, and how much it rests on any one study. All of it is about
//! the overall summary, without moderators.

use prismqda_stats::correlation::kendall;
use prismqda_stats::dist::{chisq_cdf, norm_quantile, norm_two_sided, t_quantile, t_two_sided};
use serde::Serialize;

use crate::analysis::{Analysis, Interval, Settings};
use crate::linalg::Mat;
use crate::model::{fit, Method};

/// An estimate with its t test.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Tested {
    pub b: Interval,
    pub se: f64,
    pub t: f64,
    pub df: f64,
    pub p: f64,
}

/// Studies that would make the funnel even, and the summary with them added.
#[derive(Debug, Clone, Serialize)]
pub struct TrimFill {
    pub added: usize,
    pub added_se: f64,
    pub side: &'static str,
    /// The added effect sizes and their variances.
    pub filled: Vec<(f64, f64)>,
    pub summary: Interval,
    pub se: f64,
    pub tau2: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Bias {
    /// The slope over the standard error (Egger's test), and the effect expected at a standard error of 0 (PET). Missing
    /// when every study has the same standard error.
    pub egger: Option<Tested>,
    pub pet: Option<Tested>,
    /// The effect expected at a variance of 0.
    pub peese: Option<Tested>,
    /// Kendall's τ between the effect sizes and their variances, and its p value.
    pub rank: Option<(f64, f64)>,
    pub trim_fill: Option<TrimFill>,
    /// The same, but with a fixed-effect model to find the missing effect sizes. Only for a random-effects analysis.
    pub trim_fill_fixed: Option<TrimFill>,
    /// Rosenthal's fail-safe N, where no effect has a meaning.
    pub fail_safe: Option<f64>,
}

fn data(a: &Analysis) -> (Vec<f64>, Vec<f64>) {
    a.studies.iter().map(|s| (s.effect.y, s.effect.v)).unzip()
}

fn ones(k: usize) -> Mat {
    vec![vec![1.0]; k]
}

pub fn bias(a: &Analysis) -> Result<Bias, String> {
    let (y, v) = data(a);
    if y.len() < 3 {
        return Err("These methods need at least 3 effect sizes.".into());
    }
    let se: Vec<f64> = v.iter().map(|x| x.sqrt()).collect();
    let small = |x: &[f64]| small_study(&y, &v, x, a.settings.level);
    let (pet, egger) = small(&se).unzip();
    Ok(Bias { egger, pet, peese: small(&v).map(|r| r.0), rank: rank(&y, &v), trim_fill: trim_fill(&y, &v, &a.settings, a.settings.method),
        trim_fill_fixed: if a.settings.method == Method::Fe { None } else { trim_fill(&y, &v, &a.settings, Method::Fe) },
        fail_safe: a.settings.scale.has_null().then(|| fail_safe(&y, &se)) })
}

/// A regression of the effect sizes on `x`, weighted by precision, with the spread estimated: the intercept and slope.
fn small_study(y: &[f64], v: &[f64], x: &[f64], level: f64) -> Option<(Tested, Tested)> {
    // Fixed-effect weights with the Knapp-Hartung factor are weighted least squares.
    let f = fit(y, v, &x.iter().map(|x| vec![1.0, *x]).collect(), Method::Fe, true)?;
    let critical = t_quantile(1.0 - (1.0 - level) / 2.0, f.df);
    let test = |i: usize| {
        let (b, se) = (f.beta[i], f.vb[i][i].sqrt());
        Tested { b: Interval { estimate: b, lower: b - critical * se, upper: b + critical * se }, se, t: b / se, df: f.df, p: t_two_sided(b / se, f.df) }
    };
    let (zero, slope) = (test(0), test(1));
    (zero.p.is_finite() && slope.p.is_finite()).then_some((zero, slope))
}

/// Begg and Mazumdar's rank correlation test.
fn rank(y: &[f64], v: &[f64]) -> Option<(f64, f64)> {
    let total: f64 = v.iter().map(|v| 1.0 / v).sum();
    let mean = y.iter().zip(v).map(|(y, v)| y / v).sum::<f64>() / total;
    let standardized: Vec<f64> = y.iter().zip(v).map(|(y, v)| (y - mean) / (v - 1.0 / total).sqrt()).collect();
    kendall(&standardized, v, 0.95).map(|k| (k.r, k.p))
}

/// Rosenthal's: how many studies averaging no effect would bring the one-tailed combined p value up to .05.
fn fail_safe(y: &[f64], se: &[f64]) -> f64 {
    let z: f64 = y.iter().zip(se).map(|(y, s)| y / s).sum();
    ((z / norm_quantile(0.95)).powi(2) - y.len() as f64).max(0.0).ceil()
}

/// Duval and Tweedie's (2000, Biometrics, 56, 455-463) trim and fill with the L0 estimator, from PrismStatistics (crates/prism-engine/src/analysis/meta.rs).
/// `finding` is the model that finds the missing effect sizes. The summary with them always uses the analysis's own.
pub fn trim_fill(y: &[f64], v: &[f64], settings: &Settings, finding: Method) -> Option<TrimFill> {
    let k = y.len();
    // The side: where the regression on the standard error says studies are missing.
    let right = fit(y, v, &v.iter().map(|v| vec![1.0, v.sqrt()]).collect(), finding, false)?.beta[1] < 0.0;
    let sign = if right { -1.0 } else { 1.0 };
    let mut order: Vec<usize> = (0..k).collect();
    order.sort_by(|&a, &b| (sign * y[a]).total_cmp(&(sign * y[b])));
    let ys: Vec<f64> = order.iter().map(|&i| sign * y[i]).collect();
    let vs: Vec<f64> = order.iter().map(|&i| v[i]).collect();
    let n = k as f64;
    let (mut added, mut added_se, mut center) = (0, 0.0, 0.0);
    let mut last = usize::MAX;
    let mut rounds = 0;
    while added != last {
        last = added;
        rounds += 1;
        if rounds > 100 {
            return None;
        }
        center = fit(&ys[..k - added], &vs[..k - added], &ones(k - added), finding, false)?.beta[0];
        let off: Vec<f64> = ys.iter().map(|y| y - center).collect();
        let mut by_size: Vec<usize> = (0..k).collect();
        by_size.sort_by(|&a, &b| off[a].abs().total_cmp(&off[b].abs()).then(a.cmp(&b)));
        let above: f64 = by_size.iter().enumerate().filter(|(_, i)| off[**i] > 0.0).map(|(r, _)| (r + 1) as f64).sum();
        let l0 = (4.0 * above - n * (n + 1.0)) / (2.0 * n - 1.0);
        let var = (n * (n + 1.0) * (2.0 * n + 1.0) + 10.0 * l0.powi(3) + 27.0 * l0 * l0 + 17.0 * l0 - 18.0 * n * l0 * l0 - 18.0 * n * l0 + 6.0 * n * n * l0) / 24.0;
        added_se = 4.0 * var.max(0.0).sqrt() / (2.0 * n - 1.0);
        added = (l0.round().max(0.0) as usize).min(k - 2);
    }
    // The most extreme studies, mirrored about the summary of the others.
    let filled: Vec<(f64, f64)> = (k - added..k).map(|i| (sign * (2.0 * center - ys[i]), vs[i])).collect();
    let all = |own: &[f64], new: fn(&(f64, f64)) -> f64| own.iter().copied().chain(filled.iter().map(new)).collect::<Vec<f64>>();
    let f = fit(&all(y, |p| p.0), &all(v, |p| p.1), &ones(k + added), settings.method, settings.knapp_hartung)?;
    let tail = 1.0 - (1.0 - settings.level) / 2.0;
    let se = f.vb[0][0].sqrt();
    let half = se * if settings.knapp_hartung { t_quantile(tail, f.df) } else { norm_quantile(tail) };
    let b = f.beta[0];
    Some(TrimFill { added, added_se, side: if right { "right" } else { "left" }, filled, summary: Interval { estimate: b, lower: b - half, upper: b + half }, se, tau2: f.tau2 })
}

/// The analysis without one effect size, and how much that one matters.
#[derive(Debug, Clone, Serialize)]
pub struct Without {
    pub row: u64,
    pub label: String,
    pub summary: Interval,
    pub reported: Interval,
    pub se: f64,
    pub p: f64,
    pub q: f64,
    pub tau2: f64,
    pub i2: f64,
    /// How far the effect size is from the summary of the others, in standard errors.
    pub residual: f64,
    pub dffits: f64,
    pub cook: f64,
    pub cov_ratio: f64,
    pub hat: f64,
    pub dfbeta: f64,
    pub outlier: bool,
    pub influential: bool,
}

pub fn without_each(a: &Analysis) -> Result<Vec<Without>, String> {
    let (y, v) = data(a);
    let k = y.len();
    if k < 3 {
        return Err("Leaving out one effect size at a time needs at least 3.".into());
    }
    let s = &a.settings;
    let failed = "The model couldn't be fitted without one of the effect sizes.";
    let full = fit(&y, &v, &ones(k), s.method, s.knapp_hartung).ok_or(failed)?;
    let total: f64 = full.w.iter().sum();
    let tail = 1.0 - (1.0 - s.level) / 2.0;
    let mut out = Vec::new();
    for (i, study) in a.studies.iter().enumerate() {
        let rest = |x: &[f64]| x.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, x)| *x).collect::<Vec<f64>>();
        let f = fit(&rest(&y), &rest(&v), &ones(k - 1), s.method, s.knapp_hartung).ok_or(failed)?;
        let (b, var) = (f.beta[0], f.vb[0][0]);
        let se = var.sqrt();
        let (critical, p) = if s.knapp_hartung { (t_quantile(tail, f.df), t_two_sided(b / se, f.df)) } else { (norm_quantile(tail), norm_two_sided(b / se)) };
        let summary = Interval { estimate: b, lower: b - critical * se, upper: b + critical * se };
        let shift = full.beta[0] - b;
        let hat = full.w[i] / total;
        let residual = (y[i] - b) / (f.s2 * (v[i] + f.tau2) + var).sqrt();
        let dffits = shift / (f.s2 * hat * (v[i] + f.tau2)).sqrt();
        let cook = shift * shift / full.vb[0][0];
        let dfbeta = shift / (f.s2 / v.iter().map(|v| 1.0 / (v + f.tau2)).sum::<f64>()).sqrt();
        let n = k as f64;
        out.push(Without {
            row: study.row,
            label: study.label.clone(),
            summary,
            reported: Interval { estimate: s.scale.reported(b), lower: s.scale.reported(summary.lower), upper: s.scale.reported(summary.upper) },
            se,
            p,
            q: f.qe,
            tau2: f.tau2,
            i2: f.i2,
            residual,
            dffits,
            cook,
            cov_ratio: var / full.vb[0][0],
            hat,
            dfbeta,
            outlier: residual.abs() > 1.959_963_984_540_054,
            influential: dffits.abs() > 3.0 * (1.0 / (n - 1.0)).sqrt() || chisq_cdf(cook, 1.0) > 0.5 || hat > 3.0 / n || dfbeta.abs() > 1.0,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::analyze;
    use crate::effect::Scale;
    use crate::plots::{funnel, FunnelLook};
    use crate::project::{Measure, Project};
    use crate::tables;

    fn analysis(scale: Scale, rows: &[(&str, &str)]) -> Analysis {
        let (measure, cols) = if scale == Scale::Given { (Measure::Computed, ["effect", "se"]) } else { (Measure::Proportion, ["events", "n"]) };
        let mut p = Project::new("T", measure);
        for (i, (a, b)) in rows.iter().enumerate() {
            p.set_cell(i as u64 + 1, cols[0], a).unwrap();
            p.set_cell(i as u64 + 1, cols[1], b).unwrap();
        }
        analyze(&p, &Settings::new(scale)).unwrap()
    }

    #[test]
    fn methods_that_cannot_run_are_left_out() {
        let two = analysis(Scale::Given, &[(".1", ".1"), (".4", ".2")]);
        assert!(bias(&two).is_err() && without_each(&two).is_err());
        // Equal standard errors leave no slope to test.
        let same = analysis(Scale::Given, &[(".1", ".1"), (".4", ".1"), (".3", ".1")]);
        let b = bias(&same).unwrap();
        assert!(b.egger.is_none() && b.pet.is_none() && b.rank.is_none());
        let t = tables::bias(&same, &b);
        assert!(!t.rows.iter().any(|r| r[0].contains("Egger")) && t.note.contains("With 3 effect sizes"));
        // No proportion means no effect, so nothing is tested against one.
        let one = analysis(Scale::LogitProportion, &[("5", "50"), ("9", "40"), ("30", "200"), ("12", "31")]);
        let b = bias(&one).unwrap();
        assert!(b.fail_safe.is_none() && b.pet.is_some());
        assert!(tables::bias(&one, &b).rows.iter().filter(|r| r[0].starts_with("PET")).all(|r| r[4].is_empty()));
        assert!(!tables::leave_one_out(&one, &without_each(&one).unwrap()).columns.contains(&"*p*".to_string()));
    }

    #[test]
    fn a_study_far_from_the_rest_is_flagged_and_filled_ones_are_drawn_open() {
        let a = analysis(Scale::Given, &[(".1", ".1"), (".15", ".12"), (".12", ".09"), (".08", ".11"), (".14", ".1"), ("1.9", ".3")]);
        let t = tables::influence(&without_each(&a).unwrap());
        assert!(t.rows[5][6].contains("Outlier") && t.rows[0][6].is_empty(), "{:?}", t.rows);
        // Small studies with large effects, and none with small ones.
        let a = analysis(Scale::Given, &[(".1", ".05"), (".12", ".06"), (".2", ".1"), (".35", ".15"), (".5", ".2"), (".62", ".25"), (".8", ".3")]);
        let added = bias(&a).unwrap().trim_fill.unwrap().added;
        let open = |filled| funnel(&a, &FunnelLook { filled, ..Default::default() }).svg.matches("r=\"4.5\" fill=\"#fff\"").count();
        assert!(added > 0);
        assert_eq!((open(false), open(true)), (0, added));
    }
}
