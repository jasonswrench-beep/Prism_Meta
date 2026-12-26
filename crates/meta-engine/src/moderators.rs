//! Why the studies differ: subgroups with a test of the differences between them, and meta-regression.

use std::collections::BTreeSet;

use prismqda_stats::dist::{chisq_sf, f_sf, norm_quantile, norm_two_sided, t_quantile, t_two_sided};
use serde::Serialize;

use crate::analysis::{Interval, Settings};
use crate::linalg::{invert, Mat};
use crate::model::{fit, Fit, Method};

/// A moderator's value for every effect size used.
pub enum Codes {
    Number(Vec<f64>),
    Text(Vec<String>),
}

pub struct Moderator {
    /// The study table's column.
    pub id: String,
    pub name: String,
    pub codes: Codes,
}

/// A test that several coefficients, or the differences between groups, are all zero: F when `df2` is set, otherwise χ².
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Test {
    pub statistic: f64,
    pub df: f64,
    pub df2: Option<f64>,
    pub p: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub name: String,
    pub k: usize,
    pub summary: Interval,
    pub reported: Interval,
    pub se: f64,
    pub p: f64,
    /// How much the group's own effect sizes differ. A group with one effect size has none.
    pub q: Option<Test>,
    /// τ² and I², when each group has its own.
    pub tau2: Option<f64>,
    pub i2: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Subgroups {
    pub column: String,
    pub name: String,
    pub groups: Vec<Group>,
    /// Which group each effect size is in, in the order of the analysis's studies.
    pub of: Vec<usize>,
    pub between: Test,
    /// The τ² the groups share, in a random-effects model that gives them one.
    pub shared_tau2: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Coefficient {
    pub name: String,
    pub b: Interval,
    pub se: f64,
    pub statistic: f64,
    pub p: f64,
}

/// One moderator's test, over all its coefficients.
#[derive(Debug, Clone, Serialize)]
pub struct Term {
    pub name: String,
    /// The group the others are compared with, for a moderator in words.
    pub reference: Option<String>,
    pub test: Test,
}

/// The regression line over one number moderator, with the other moderators held at their averages.
#[derive(Debug, Clone, Serialize)]
pub struct Line {
    pub column: String,
    pub name: String,
    pub x: Vec<f64>,
    center: f64,
    spread: f64,
    at_center: f64,
    slope: f64,
    /// The variances of `at_center` and `slope`, and their covariance.
    v: [f64; 3],
    critical: f64,
}

impl Line {
    /// The expected effect at a value of the moderator, with its confidence interval.
    pub fn at(&self, x: f64) -> Interval {
        let d = (x - self.center) / self.spread;
        let estimate = self.at_center + self.slope * d;
        let half = self.critical * (self.v[0] + 2.0 * d * self.v[2] + d * d * self.v[1]).max(0.0).sqrt();
        Interval { estimate, lower: estimate - half, upper: estimate + half }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Regression {
    pub coefficients: Vec<Coefficient>,
    /// Degrees of freedom of the coefficients' t tests, with the Knapp-Hartung adjustment.
    pub t_df: Option<f64>,
    pub omnibus: Test,
    pub terms: Vec<Term>,
    /// Heterogeneity the moderators leave unexplained.
    pub residual: Test,
    pub tau2: Option<f64>,
    pub i2: f64,
    /// The share of τ² the moderators account for, in percent.
    pub r2: Option<f64>,
    pub lines: Vec<Line>,
}

/// The test and interval that go with the settings: z, or t with the Knapp-Hartung adjustment.
struct Rule {
    df: Option<f64>,
    critical: f64,
}

impl Rule {
    fn new(settings: &Settings, df: f64) -> Rule {
        let tail = 1.0 - (1.0 - settings.level) / 2.0;
        match settings.knapp_hartung {
            true => Rule { df: Some(df), critical: t_quantile(tail, df) },
            false => Rule { df: None, critical: norm_quantile(tail) },
        }
    }

    fn p(&self, statistic: f64) -> f64 {
        self.df.map_or_else(|| norm_two_sided(statistic), |d| t_two_sided(statistic, d))
    }

    fn around(&self, estimate: f64, se: f64) -> Interval {
        Interval { estimate, lower: estimate - self.critical * se, upper: estimate + self.critical * se }
    }

    /// Whether the coefficients at `which` are all zero.
    fn wald(&self, f: &Fit, which: std::ops::Range<usize>) -> Option<Test> {
        let b = &f.beta[which.clone()];
        let v: Mat = f.vb[which.clone()].iter().map(|r| r[which.clone()].to_vec()).collect();
        let inverse = invert(&v)?;
        let m = b.len() as f64;
        let chi: f64 = (0..b.len()).map(|i| (0..b.len()).map(|j| b[i] * inverse[i][j] * b[j]).sum::<f64>()).sum();
        let test = match self.df {
            Some(d) => Test { statistic: chi / m, df: m, df2: Some(d), p: f_sf(chi / m, m, d) },
            None => chi_square(chi, m),
        };
        test.p.is_finite().then_some(test)
    }
}

fn chi_square(q: f64, df: f64) -> Test {
    Test { statistic: q, df, df2: None, p: chisq_sf(q, df) }
}

/// The groups in alphabetical order, and which one each effect size is in.
fn levels(codes: &[String]) -> (Vec<String>, Vec<usize>) {
    let names: Vec<String> = codes.iter().cloned().collect::<BTreeSet<_>>().into_iter().collect();
    let of = codes.iter().map(|c| names.binary_search(c).expect("every code is a level")).collect();
    (names, of)
}

const EXACT: &str = "The effect sizes agree so exactly that the Knapp-Hartung adjustment can't be used with these moderators.";

/// Each group's own summary, and whether the groups differ. An error is a reason to show, not a failure of the analysis.
pub fn subgroups(y: &[f64], v: &[f64], settings: &Settings, m: &Moderator) -> Result<Subgroups, String> {
    let Codes::Text(codes) = &m.codes else { return Err(format!("{} holds numbers. Use it in a meta-regression instead.", m.name)) };
    let (names, of) = levels(codes);
    let g = names.len();
    if g < 2 {
        return Err(format!("Every effect size has the same value for {}, so there are no subgroups to compare.", m.name));
    }
    let random = settings.method != Method::Fe;
    let separate = random && settings.separate_tau2;
    let reported = |i: Interval| Interval { estimate: settings.scale.reported(i.estimate), lower: settings.scale.reported(i.lower), upper: settings.scale.reported(i.upper) };
    let mut groups = Vec::new();
    let member = |j: usize| -> (Vec<f64>, Vec<f64>) { (0..y.len()).filter(|i| of[*i] == j).map(|i| (y[i], v[i])).unzip() };
    let own_q = |ys: &[f64], vs: &[f64]| fit(ys, vs, &vec![vec![1.0]; ys.len()], Method::Fe, false).map(|f| chi_square(f.qe, f.df));

    let (between, shared_tau2) = if separate {
        for (j, name) in names.iter().enumerate() {
            let (ys, vs) = member(j);
            let k = ys.len();
            // One effect size is its own summary, and says nothing about τ².
            let (estimate, se, rule, tau2, i2) = if k == 1 {
                (ys[0], vs[0].sqrt(), Rule::new(&Settings { knapp_hartung: false, ..settings.clone() }, 0.0), None, None)
            } else {
                let f = fit(&ys, &vs, &vec![vec![1.0]; k], settings.method, settings.knapp_hartung).ok_or("The subgroup models couldn't be fitted.")?;
                (f.beta[0], f.vb[0][0].sqrt(), Rule::new(settings, f.df), Some(f.tau2), Some(f.i2))
            };
            if se <= 0.0 {
                return Err(EXACT.into());
            }
            let summary = rule.around(estimate, se);
            groups.push(Group { name: name.clone(), k, summary, reported: reported(summary), se, p: rule.p(estimate / se), q: own_q(&ys, &vs), tau2, i2 });
        }
        let (est, var): (Vec<f64>, Vec<f64>) = groups.iter().map(|x| (x.summary.estimate, x.se * x.se)).unzip();
        (own_q(&est, &var).ok_or(EXACT)?, None)
    } else {
        if y.len() <= g {
            return Err(format!("{} has nearly as many groups as there are effect sizes, so they can't be compared.", m.name));
        }
        let cells: Mat = of.iter().map(|o| (0..g).map(|j| f64::from(*o == j)).collect()).collect();
        let f = fit(y, v, &cells, settings.method, settings.knapp_hartung).ok_or("The subgroup model couldn't be fitted.")?;
        let rule = Rule::new(settings, f.df);
        for (j, name) in names.iter().enumerate() {
            let (ys, vs) = member(j);
            let (estimate, se) = (f.beta[j], f.vb[j][j].sqrt());
            if se <= 0.0 {
                return Err(EXACT.into());
            }
            let summary = rule.around(estimate, se);
            groups.push(Group { name: name.clone(), k: ys.len(), summary, reported: reported(summary), se, p: rule.p(estimate / se), q: own_q(&ys, &vs), tau2: None, i2: None });
        }
        let against_first: Mat = of.iter().map(|o| (0..g).map(|j| f64::from(j == 0 || *o == j)).collect()).collect();
        let f = fit(y, v, &against_first, settings.method, settings.knapp_hartung).ok_or("The subgroup model couldn't be fitted.")?;
        (rule.wald(&f, 1..g).ok_or(EXACT)?, random.then_some(f.tau2))
    };
    Ok(Subgroups { column: m.id.clone(), name: m.name.clone(), groups, of, between, shared_tau2 })
}

/// A regression of the effect sizes on moderators. `null_tau2` is τ² without them.
pub fn regression(y: &[f64], v: &[f64], settings: &Settings, moderators: &[Moderator], null_tau2: f64) -> Result<Regression, String> {
    let k = y.len();
    let mut names = vec!["Intercept".to_string()];
    let mut columns: Vec<Vec<f64>> = Vec::new();
    // Each moderator's coefficients, counted from 1 after the intercept.
    let mut spans = Vec::new();
    for m in moderators {
        let first = columns.len() + 1;
        let mut reference = None;
        match &m.codes {
            Codes::Number(x) => {
                if x.iter().all(|a| *a == x[0]) {
                    return Err(format!("Every effect size has the same value for {}, so it can't explain any differences.", m.name));
                }
                names.push(m.name.clone());
                columns.push(x.clone());
            }
            Codes::Text(codes) => {
                let (groups, of) = levels(codes);
                if groups.len() < 2 {
                    return Err(format!("Every effect size has the same value for {}, so it can't explain any differences.", m.name));
                }
                for (j, g) in groups.iter().enumerate().skip(1) {
                    names.push(format!("{}: {g}", m.name));
                    columns.push(of.iter().map(|o| f64::from(*o == j)).collect());
                }
                reference = Some(groups[0].clone());
            }
        }
        spans.push((m, first..columns.len() + 1, reference));
    }
    let p = columns.len() + 1;
    if k <= p {
        return Err(format!("The meta-regression has {p} coefficients, so it needs more than {p} effect sizes. This analysis has {k}."));
    }
    // Moderators such as years are far from 0 and close together. Fitting them centered and scaled keeps full precision.
    let center: Vec<f64> = columns.iter().map(|c| c.iter().sum::<f64>() / k as f64).collect();
    let spread: Vec<f64> = columns.iter().zip(&center).map(|(c, m)| (c.iter().map(|x| (x - m).powi(2)).sum::<f64>() / k as f64).sqrt()).collect();
    let x: Mat = (0..k).map(|i| std::iter::once(1.0).chain((0..p - 1).map(|j| (columns[j][i] - center[j]) / spread[j])).collect()).collect();
    let f = fit(y, v, &x, settings.method, settings.knapp_hartung).ok_or("The meta-regression couldn't be fitted, because the moderators overlap completely. Take one of them out.")?;
    let rule = Rule::new(settings, f.df);

    // Back to the moderators' own units: each coefficient is a weighted sum of the fitted ones.
    let own: Mat = (0..p)
        .map(|a| (0..p).map(|b| if a == 0 { if b == 0 { 1.0 } else { -center[b - 1] / spread[b - 1] } } else if a == b { 1.0 / spread[a - 1] } else { 0.0 }).collect())
        .collect();
    let mut coefficients = Vec::new();
    for (name, w) in names.into_iter().zip(&own) {
        let b: f64 = w.iter().zip(&f.beta).map(|(w, b)| w * b).sum();
        let se = (0..p).map(|i| (0..p).map(|j| w[i] * f.vb[i][j] * w[j]).sum::<f64>()).sum::<f64>().max(0.0).sqrt();
        if se <= 0.0 {
            return Err(EXACT.into());
        }
        coefficients.push(Coefficient { name, b: rule.around(b, se), se, statistic: b / se, p: rule.p(b / se) });
    }
    let random = settings.method != Method::Fe;
    let mut terms = Vec::new();
    let mut lines = Vec::new();
    for (m, span, reference) in spans {
        let j = span.start;
        terms.push(Term { name: m.name.clone(), reference, test: rule.wald(&f, span).ok_or(EXACT)? });
        if let Codes::Number(x) = &m.codes {
            lines.push(Line { column: m.id.clone(), name: m.name.clone(), x: x.clone(), center: center[j - 1], spread: spread[j - 1], at_center: f.beta[0], slope: f.beta[j], v: [f.vb[0][0], f.vb[j][j], f.vb[0][j]], critical: rule.critical });
        }
    }
    Ok(Regression {
        coefficients,
        t_df: rule.df,
        omnibus: rule.wald(&f, 1..p).ok_or(EXACT)?,
        terms,
        residual: chi_square(f.qe, f.df),
        tau2: random.then_some(f.tau2),
        i2: f.i2,
        r2: (random && null_tau2 > 0.0).then(|| (100.0 * (null_tau2 - f.tau2) / null_tau2).max(0.0)),
        lines,
    })
}

#[cfg(test)]
mod tests {
    use crate::analysis::{analyze, Settings};
    use crate::effect::Scale;
    use crate::model::Method;
    use crate::plots::{bubble, forest, BubbleLook, ForestLook};
    use crate::project::{Kind, Measure, Project};
    use crate::tables;

    /// Six studies coded by country (mod1), year (mod2) and a second copy of the year (mod3).
    fn project() -> Project {
        let mut p = Project::new("T", Measure::Correlation);
        for (m, kind) in [("Coun*try", Kind::Text), ("Year", Kind::Number), ("Again", Kind::Number)] {
            p.add_moderator(m, kind).unwrap();
        }
        let rows = [(".3", "50", "US", "2001"), (".5", "160", "UK", "2010"), ("-.1", "40", "US", "2004"), (".45", "90", "UK", "2015"), (".2", "75", "US", "1999"), (".38", "66", "UK", "2020")];
        for (i, (r, n, c, y)) in rows.iter().enumerate() {
            for (col, t) in [("study", &["A", "B", "C", "D", "E", "F"][i]), ("r", r), ("n", n), ("mod1", c), ("mod2", y), ("mod3", y)] {
                p.set_cell(i as u64 + 1, col, t).unwrap();
            }
        }
        p
    }

    fn settings(subgroup: Option<&str>, moderators: &[&str]) -> Settings {
        Settings { subgroup: subgroup.map(String::from), moderators: moderators.iter().map(|m| m.to_string()).collect(), ..Settings::new(Scale::FisherZ) }
    }

    #[test]
    fn subgroups_show_in_the_table_paragraph_and_forest_plot() {
        let a = analyze(&project(), &settings(Some("mod1"), &["mod2"])).unwrap();
        let t = tables::subgroups(&a).unwrap();
        assert_eq!(t.rows.iter().map(|r| (r[0].as_str(), r[1].as_str())).collect::<Vec<_>>(), [("UK", "3"), ("US", "3")]);
        let p = tables::paragraph(&a);
        assert!(p.contains("between subgroups by Country") && p.contains("In a meta-regression, Year was") && p.contains("*b* = "), "{p}");
        let svg = forest(&a, &ForestLook::default()).svg;
        // Each study sits under its group's heading, before the group's summary.
        let at = |t: &str| svg.find(&format!(">{t}</text>")).unwrap_or_else(|| panic!("{t}"));
        assert!(at("UK") < at("B") && at("F") < at("Summary of UK") && at("Summary of UK") < at("US") && at("E") < at("Summary of US"));
        assert!(!forest(&a, &ForestLook { subgroups: false, ..Default::default() }).svg.contains("Summary of"));
        let b = bubble(&a, &BubbleLook::default()).unwrap();
        assert!(b.svg.matches("<circle").count() == 6 && !b.svg.contains("NaN"));
        crate::render::png(&b.svg).unwrap();
    }

    #[test]
    fn a_study_without_a_code_is_left_out_with_the_reason() {
        let mut p = project();
        p.set_cell(1, "mod1", "").unwrap();
        p.set_cell(2, "mod2", "unknown").unwrap();
        let a = analyze(&p, &settings(Some("mod1"), &["mod2"])).unwrap();
        assert_eq!(a.skipped.iter().map(|s| s.why.as_str()).collect::<Vec<_>>(), ["It has no value for Coun*try.", "Its value for Year isn't a number."]);
        assert_eq!(a.studies.len(), 4);
    }

    #[test]
    fn moderators_that_cannot_be_used_leave_the_summary_standing() {
        let mut p = project();
        let why = |p: &Project, s: &Settings| {
            let a = analyze(p, s).unwrap();
            assert!(a.subgroups.is_none() || a.regression.is_none());
            a.warnings.join(" ")
        };
        assert!(why(&p, &settings(None, &["mod2", "mod3"])).contains("overlap completely"));
        assert!(why(&p, &settings(Some("mod2"), &[])).contains("holds numbers"));
        for row in 1..=6 {
            p.set_cell(row, "mod1", "US").unwrap();
            p.set_cell(row, "outcome", &format!("o{row}")).unwrap();
        }
        assert!(why(&p, &settings(Some("mod1"), &["mod1"])).contains("same value"));
        assert!(why(&p, &settings(Some("outcome"), &["outcome"])).contains("more than 6"));
        assert!(analyze(&p, &settings(Some("study"), &[])).is_err());
        // One effect size in each group has no spread to share out, which only a fixed-effect or separate model allows.
        let each = Settings { separate_tau2: true, ..settings(Some("outcome"), &[]) };
        assert!(analyze(&p, &each).unwrap().subgroups.unwrap().groups.iter().all(|g| g.k == 1 && g.tau2.is_none()));
    }

    #[test]
    fn a_deleted_moderator_leaves_the_analyses() {
        let mut p = project();
        let id = p.add_analysis("");
        p.analyses[0].settings = Settings { method: Method::Dl, ..settings(Some("mod1"), &["mod1", "mod2"]) };
        p.delete_moderator("mod1").unwrap();
        let s = &p.analysis(id).unwrap().settings;
        assert_eq!((s.subgroup.as_deref(), s.moderators.as_slice()), (None, &["mod2".to_string()][..]));
    }
}
