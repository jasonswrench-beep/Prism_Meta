//! An analysis in words and tables, in APA style. The screen, the CSV files and the Word report all use these, so a number
//! can't differ between them.

use serde::Serialize;

use crate::analysis::{Analysis, Interval};
use crate::effect::Scale;
use crate::model::Method;
use crate::moderators::Group;
use crate::plots::{heterogeneity_text, test_text};
use crate::project::parse_number;
use crate::robust::{Bias, Tested, Without};
use crate::text::{num, p_cell, p_words, short};
use crate::Result;

/// A table ready to show. Headings can hold `*italics*`. The first column is words and the rest are numbers.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Table {
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub note: String,
}

pub fn method_name(m: Method) -> &'static str {
    match m {
        Method::Fe => "inverse variance",
        Method::Reml => "restricted maximum likelihood",
        Method::Ml => "maximum likelihood",
        Method::Dl => "DerSimonian-Laird",
        Method::Pm => "Paule-Mandel",
        Method::He => "Hedges",
        Method::Sj => "Sidik-Jonkman",
    }
}

fn level(a: &Analysis) -> String {
    short(100.0 * a.settings.level)
}

fn range(i: Interval, decimals: usize, bare: bool) -> String {
    format!("[{}, {}]", num(i.lower, decimals, bare), num(i.upper, decimals, bare))
}

fn model_note(a: &Analysis) -> String {
    let mut s = match a.settings.method {
        Method::Fe => "Fixed-effect model with inverse-variance weights.".to_string(),
        m => format!("Random-effects model. The between-study variance (τ²) was estimated by the {} method.", method_name(m)),
    };
    if a.settings.knapp_hartung {
        s += " The test and intervals use the Knapp-Hartung adjustment.";
    }
    if let Some(r) = a.reported_name {
        s += &format!(" Effect sizes were combined as {} and are reported as {}.", scale_words(a.settings.scale), lower(r, true));
    }
    s
}

fn scale_words(s: Scale) -> &'static str {
    match s {
        Scale::HedgesG => "Hedges' *g*",
        Scale::CohenD => "Cohen's *d*",
        Scale::MeanDifference => "mean differences",
        Scale::FisherZ => "Fisher's *z*",
        Scale::LogOddsRatio => "log odds ratios",
        Scale::LogRiskRatio => "log risk ratios",
        Scale::RiskDifference => "risk differences",
        Scale::LogitProportion => "log odds",
        Scale::Proportion => "proportions",
        Scale::Mean => "means",
        Scale::Given => "effect sizes",
    }
}

fn lower(name: &str, plural: bool) -> String {
    format!("{}{}", name.to_lowercase(), if plural { "s" } else { "" })
}

/// The heading of the estimate's column.
fn symbol(s: Scale) -> String {
    match s {
        Scale::HedgesG | Scale::CohenD | Scale::FisherZ | Scale::MeanDifference => format!("*{}*", s.symbol()),
        _ => s.symbol().to_string(),
    }
}

/// The summary effect and how much the studies differ.
pub fn summary(a: &Analysis) -> Table {
    let bare = a.settings.scale.bare();
    let l = level(a);
    let mut rows: Vec<Vec<String>> = Vec::new();
    let mut add = |name: String, value: String, interval: String| rows.push(vec![name, value, interval]);
    add("Effect sizes (*k*)".into(), a.studies.len().to_string(), String::new());
    let which = if a.settings.scale == Scale::Given { String::new() } else { format!(" ({})", symbol(a.settings.scale)) };
    add(format!("Summary effect{which}"), num(a.reported.estimate, 2, bare), range(a.reported, 2, bare));
    let se = if a.reported_name.is_some() { format!("Standard error ({})", scale_words(a.settings.scale)) } else { "Standard error".into() };
    add(se, num(a.se, 3, false), String::new());
    let test = a.statistic_df.map_or("*z*".to_string(), |d| format!("*t*({})", short(d)));
    if a.settings.scale.has_null() {
        add(test, num(a.statistic, 2, false), String::new());
        add("*p*".into(), p_cell(a.p), String::new());
    }
    if let Some(p) = a.reported_prediction {
        add("Prediction interval".into(), String::new(), range(p, 2, bare));
    }
    let h = &a.heterogeneity;
    add(format!("*Q*({})", short(h.df)), num(h.q, 2, false), String::new());
    add("*p* for *Q*".into(), p_cell(h.p), String::new());
    match &h.random {
        Some(r) => {
            for (name, i, d) in [("τ²", r.tau2, 3), ("τ", r.tau, 3), ("*I*² (%)", r.i2, 1), ("*H*²", r.h2, 2)] {
                add(name.into(), num(i.estimate, d, false), range(i, d, false));
            }
        }
        None => {
            add("*I*² (%)".into(), num(h.i2, 1, false), String::new());
            add("*H*²".into(), num(h.h2, 2, false), String::new());
        }
    }
    Table { title: format!("Summary of the Meta-Analysis of {}", title_words(a.settings.scale)), columns: vec!["Statistic".into(), "Estimate".into(), format!("{l}% interval")], rows, note: model_note(a) }
}

fn title_words(s: Scale) -> &'static str {
    match s {
        Scale::HedgesG | Scale::CohenD => "Standardized Mean Differences",
        Scale::MeanDifference => "Mean Differences",
        Scale::FisherZ => "Correlations",
        Scale::LogOddsRatio => "Odds Ratios",
        Scale::LogRiskRatio => "Risk Ratios",
        Scale::RiskDifference => "Risk Differences",
        Scale::LogitProportion | Scale::Proportion => "Proportions",
        Scale::Mean => "Means",
        Scale::Given => "Effect Sizes",
    }
}

fn test_symbol(a: &Analysis) -> &'static str {
    if a.settings.knapp_hartung { "*t*" } else { "*z*" }
}

/// The person's own words inside text with italics marks.
fn own(s: &str) -> String {
    s.replace('*', "")
}

fn reported(s: Scale, i: Interval) -> Interval {
    Interval { estimate: s.reported(i.estimate), lower: s.reported(i.lower), upper: s.reported(i.upper) }
}

/// Each subgroup's summary, with the test of the differences between them in the note.
pub fn subgroups(a: &Analysis) -> Result<Table> {
    let g = a.subgroups.as_ref().ok_or("This analysis has no subgroups.")?;
    let s = a.settings.scale;
    let separate = g.groups.iter().any(|x| x.tau2.is_some());
    let mut columns = vec!["Subgroup".to_string(), "*k*".into(), symbol(s), format!("{}% CI", level(a)), "*Q*".into(), "*p* for *Q*".into()];
    if separate {
        columns.extend(["τ²".into(), "*I*² (%)".into()]);
    }
    let row = |x: &Group| {
        let own = |v: Option<f64>, d| v.map(|v| num(v, d, false)).unwrap_or_default();
        let mut r = vec![x.name.clone(), x.k.to_string(), num(x.reported.estimate, 2, s.bare()), range(x.reported, 2, s.bare()), own(x.q.map(|q| q.statistic), 2), x.q.map(|q| p_cell(q.p)).unwrap_or_default()];
        if separate {
            r.extend([own(x.tau2, 3), own(x.i2, 1)]);
        }
        r
    };
    let mut note = format!("Test of the differences between subgroups: {}.", test_text(&g.between));
    note += &match g.shared_tau2 {
        Some(t) => format!(" The subgroups share one between-study variance, τ² = {}.", num(t, 3, false)),
        None if separate => " Each subgroup has its own between-study variance.".into(),
        None => String::new(),
    };
    note += " *Q* tests how much the effect sizes differ within a subgroup. CI = confidence interval.";
    Ok(Table { title: format!("Subgroup Analysis by {}", g.name), columns, rows: g.groups.iter().map(row).collect(), note })
}

/// Enough decimals to show two digits of a coefficient's standard error.
fn decimals(se: f64) -> usize {
    (1.0 - se.log10().floor()).clamp(2.0, 6.0) as usize
}

pub fn regression(a: &Analysis) -> Result<Table> {
    let r = a.regression.as_ref().ok_or("This analysis has no meta-regression.")?;
    let columns = ["Term".to_string(), "*b*".into(), "*SE*".into(), format!("{}% CI", level(a)), test_symbol(a).into(), "*p*".into()].to_vec();
    let rows = r
        .coefficients
        .iter()
        .map(|c| {
            let d = decimals(c.se);
            vec![c.name.clone(), num(c.b.estimate, d, false), num(c.se, d, false), range(c.b, d, false), num(c.statistic, 2, false), p_cell(c.p)]
        })
        .collect();
    let mut note = format!("Coefficients are for {}. Test of all moderators: {}.", scale_words(a.settings.scale), test_text(&r.omnibus));
    if r.terms.len() > 1 {
        note += &format!(" Each moderator: {}.", r.terms.iter().map(|t| format!("{}, {}", own(&t.name), test_text(&t.test))).collect::<Vec<_>>().join("; "));
    }
    for (name, reference) in r.terms.iter().filter_map(|t| t.reference.as_ref().map(|x| (&t.name, x))) {
        note += &format!(" {} is compared with {}.", own(name), own(reference));
    }
    if let Some(d) = r.t_df {
        note += &format!(" The *t* tests have {} degrees of freedom.", short(d));
    }
    note += &format!(" Heterogeneity left unexplained: {}, *I*² = {}%", test_text(&r.residual), num(r.i2, 1, false));
    if let Some(t) = r.tau2 {
        note += &format!(", τ² = {}", num(t, 3, false));
    }
    note += ".";
    if let Some(r2) = r.r2 {
        note += &format!(" The moderators account for *R*² = {}% of the between-study variance.", num(r2, 1, false));
    }
    note += " CI = confidence interval.";
    Ok(Table { title: format!("Meta-Regression of {}", title_words(a.settings.scale)), columns, rows, note })
}

pub fn bias(a: &Analysis, b: &Bias) -> Table {
    let s = a.settings.scale;
    let null = s.has_null();
    let k = a.studies.len();
    let mut rows = Vec::new();
    let mut add = |name: &str, value: String, interval: String, t: Option<Tested>| {
        rows.push(vec![name.to_string(), value, interval, t.map(|t| num(t.t, 2, false)).unwrap_or_default(), t.map(|t| p_cell(t.p)).unwrap_or_default()]);
    };
    if let Some(e) = b.egger {
        add("Egger's regression test, slope", num(e.b.estimate, 2, false), range(e.b, 2, false), Some(e));
    }
    for (name, t) in [("PET, effect at a standard error of 0", b.pet), ("PEESE, effect at a variance of 0", b.peese)] {
        if let Some(t) = t {
            let i = reported(s, t.b);
            add(name, num(i.estimate, 2, s.bare()), range(i, 2, s.bare()), null.then_some(t));
        }
    }
    if let Some(t) = &b.trim_fill {
        let i = reported(s, t.summary);
        add("Trim and fill, effect sizes added", if t.added > 0 { format!("{} ({})", t.added, t.side) } else { "0".into() }, String::new(), None);
        add("Trim and fill, summary with them", num(i.estimate, 2, s.bare()), range(i, 2, s.bare()), None);
    }
    if let Some(n) = b.fail_safe {
        add("Fail-safe N (not recommended)", num(n, 0, false), String::new(), None);
    }
    if let Some((tau, p)) = b.rank {
        rows.insert(usize::from(b.egger.is_some()), vec!["Rank correlation test, Kendall's τ".into(), num(tau, 2, true), String::new(), String::new(), p_cell(p)]);
    }
    let mut note = String::new();
    if let Some(e) = b.egger {
        note += &format!("The *t* tests have {} degrees of freedom. ", short(e.df));
    }
    note += "A small *p* value for Egger's test or the rank correlation test says that small studies report different effects from large ones. Publication bias is one cause. Real differences between studies and chance are others, and a large *p* value doesn't rule bias out.";
    if null && b.pet.is_some() {
        note += " PET and PEESE estimate the effect after allowing for that pattern. The usual rule is to read PEESE when PET's *p* is below .10, and PET otherwise.";
    }
    if k < 10 {
        note += &format!(" With {k} effect sizes, these methods can show very little: they are best kept for 10 or more.");
    }
    if matches!(s, Scale::HedgesG | Scale::CohenD | Scale::LogOddsRatio | Scale::LogRiskRatio | Scale::LogitProportion | Scale::Proportion | Scale::RiskDifference) {
        note += " For this kind of effect size, the standard error depends partly on the effect itself, which can make these tests find a pattern without any bias.";
    }
    if let (Some(own), Some(fixed)) = (&b.trim_fill, &b.trim_fill_fixed) {
        note += " Trim and fill looked for missing effect sizes with the random-effects model.";
        if (own.added, own.side) != (fixed.added, fixed.side) {
            let i = reported(s, fixed.summary);
            let (n, with) = if fixed.added > 0 { (format!("{} ({})", fixed.added, fixed.side), "with them") } else { ("none".into(), "then") };
            note += &format!(" Some programs use a fixed-effect model for that step. It adds {n} here, and the summary {with} is {}, {}% CI {}.", num(i.estimate, 2, s.bare()), level(a), range(i, 2, s.bare()));
        }
    }
    if b.fail_safe.is_some() {
        note += " Fail-safe *N* is shown because readers may ask for it. It isn't recommended: it rests on *p* values alone, and assumes that unpublished studies average no effect.";
    }
    note += " CI = confidence interval.";
    let columns = ["Method".to_string(), "Estimate".into(), format!("{}% CI", level(a)), "*t*".into(), "*p*".into()].to_vec();
    Table { title: "Tests and Adjustments for Publication Bias".into(), columns, rows, note }
}

/// The summary without each effect size in turn.
pub fn leave_one_out(a: &Analysis, w: &[Without]) -> Table {
    let s = a.settings.scale;
    let (null, random) = (s.has_null(), a.settings.method != Method::Fe);
    let mut columns = vec!["Left out".to_string(), symbol(s), format!("{}% CI", level(a))];
    columns.extend(null.then(|| "*p*".to_string()));
    columns.extend(random.then(|| "τ²".to_string()));
    columns.push("*I*² (%)".into());
    let row = |estimate: Interval, p: f64, tau2: f64, i2: f64, name: &str| {
        let mut r = vec![name.to_string(), num(estimate.estimate, 2, s.bare()), range(estimate, 2, s.bare())];
        r.extend(null.then(|| p_cell(p)));
        r.extend(random.then(|| num(tau2, 3, false)));
        r.push(num(i2, 1, false));
        r
    };
    let h = &a.heterogeneity;
    let mut rows = vec![row(a.reported, a.p, h.random.as_ref().map_or(0.0, |r| r.tau2.estimate), h.i2, "None")];
    rows.extend(w.iter().map(|w| row(w.reported, w.p, w.tau2, w.i2, &w.label)));
    Table { title: "Summary Effect With Each Effect Size Left Out".into(), columns, rows, note: "Each row is the summary of the other effect sizes. CI = confidence interval.".into() }
}

/// How much each effect size matters, and which stand out.
pub fn influence(w: &[Without]) -> Table {
    let columns = ["Study", "Residual", "DFFITS", "Cook's *D*", "Covariance ratio", "Hat value", "Flag"].map(String::from).to_vec();
    let flag = |w: &Without| match (w.outlier, w.influential) {
        (true, true) => "Outlier, influential",
        (true, false) => "Outlier",
        (false, true) => "Influential",
        _ => "",
    };
    let rows = w.iter().map(|w| [w.label.clone()].into_iter().chain([w.residual, w.dffits, w.cook, w.cov_ratio, w.hat].map(|v| num(v, 2, false))).chain([flag(w).to_string()]).collect()).collect();
    let note = "Residual = distance from the summary of the other effect sizes, in standard errors. An outlier's residual is beyond ±1.96, which about 1 in 20 pass by chance. An influential effect size changes the summary noticeably when it is left out. Check both kinds for mistakes, but neither is by itself a reason to leave a study out.";
    Table { title: "Influence of Each Effect Size".into(), columns, rows, note: note.into() }
}

/// Each study's effect size, interval and weight.
pub fn studies(a: &Analysis) -> Table {
    let s = a.settings.scale;
    let outcomes = a.studies.iter().any(|x| x.outcome.is_some());
    let mut columns = vec!["Study".to_string()];
    if outcomes {
        columns.push("Outcome".into());
    }
    columns.extend([symbol(s), format!("{}% CI", level(a)), "Weight (%)".into()]);
    let rows = a
        .studies
        .iter()
        .map(|x| {
            let i = Interval { estimate: s.reported(x.effect.y), lower: s.reported(x.lower), upper: s.reported(x.upper) };
            let mut r = vec![x.label.clone()];
            if outcomes {
                r.push(x.outcome.clone().unwrap_or_default());
            }
            r.extend([num(i.estimate, 2, s.bare()), range(i, 2, s.bare()), num(x.weight, 1, false)]);
            r
        })
        .collect();
    Table { title: "Effect Sizes in the Meta-Analysis".into(), columns, rows, note: "CI = confidence interval.".into() }
}

/// A results paragraph to copy, with `*italics*`.
pub fn paragraph(a: &Analysis) -> String {
    let s = a.settings.scale;
    let bare = s.bare();
    let l = level(a);
    let k = a.studies.len();
    let model = if a.settings.method == Method::Fe { "fixed-effect".to_string() } else { format!("random-effects ({} estimator)", method_name(a.settings.method)) };
    let adjusted = if a.settings.knapp_hartung { " with the Knapp-Hartung adjustment" } else { "" };
    let names: std::collections::BTreeSet<String> = a.studies.iter().map(|x| x.label.to_lowercase()).collect();
    let from = if names.len() < k { format!(" from {} {}", names.len(), if names.len() == 1 { "study" } else { "studies" }) } else { String::new() };
    let mut t = format!("A {model} meta-analysis{adjusted} of *k* = {k} effect sizes{from} gave a summary {} of {}, {l}% CI {}", one(s), num(a.reported.estimate, 2, bare), range(a.reported, 2, bare));
    if s.has_null() {
        let test = a.statistic_df.map_or(format!("*z* = {}", num(a.statistic, 2, false)), |d| format!("*t*({}) = {}", short(d), num(a.statistic, 2, false)));
        t += &format!(", {test}, {}", p_words(a.p));
    }
    t += ". ";
    let h = &a.heterogeneity;
    // A test that isn't significant doesn't show that the studies agree, and with few studies it rarely is.
    t += if h.p < 0.05 { "The effect sizes varied more than sampling error alone would explain, " } else { "The test for heterogeneity was not significant, " };
    t += &heterogeneity_text(a);
    t += ". ";
    if let Some(p) = a.reported_prediction {
        t += &format!("The {l}% prediction interval, the range expected for the true effect in a similar new study, was {}. ", range(p, 2, bare));
    }
    if let Some(g) = &a.subgroups {
        let each: Vec<String> = g.groups.iter().map(|x| format!("{} for {} (*k* = {}, {l}% CI {})", num(x.reported.estimate, 2, bare), own(&x.name), x.k, range(x.reported, 2, bare))).collect();
        let differ = if g.between.p < 0.05 { "differed" } else { "did not differ significantly" };
        t += &format!("The summary {} {differ} between subgroups by {}, {}: {}. ", one(s), own(&g.name), test_text(&g.between), each.join("; "));
    }
    if let Some(r) = &a.regression {
        let names: Vec<String> = r.terms.iter().map(|x| own(&x.name)).collect();
        let list = match names.as_slice() {
            [all @ .., last] if !all.is_empty() => format!("{} and {last}", all.join(", ")),
            _ => names.join(""),
        };
        let related = if r.omnibus.p < 0.05 { "was related to the effect sizes" } else { "was not significantly related to the effect sizes" };
        let together = if names.len() > 1 { "the combination of " } else { "" };
        t += &format!("In a meta-regression, {together}{list} {related}, {}", test_text(&r.omnibus));
        if let [only] = r.coefficients[1..].iter().collect::<Vec<_>>().as_slice() {
            let d = decimals(only.se);
            t += &format!(", *b* = {}, {l}% CI {}", num(only.b.estimate, d, false), range(only.b, d, false));
        }
        if let Some(r2) = r.r2 {
            t += &format!(", *R*² = {}%", num(r2, 1, false));
        }
        t += ". ";
    }
    t.trim_end().to_string()
}

fn one(s: Scale) -> String {
    match s {
        Scale::HedgesG => "Hedges' *g*".into(),
        Scale::CohenD => "Cohen's *d*".into(),
        _ => lower(s.reported_title(), false),
    }
}

/// How the analysis was set up, in one line, so that it can be repeated.
pub fn settings_line(a: &Analysis) -> String {
    // Asterisks in the person's own words would be read as italics marks.
    let only = a.settings.outcome.as_ref().map(|o| format!(" Only effect sizes for the outcome \"{}\" were used.", own(o))).unwrap_or_default();
    let names = |by_choice: bool| a.skipped.iter().filter(|s| s.by_choice == by_choice).map(|s| own(&s.label)).collect::<Vec<_>>();
    let list = |what: &str, n: Vec<String>| if n.is_empty() { String::new() } else { format!(" {what}: {}.", n.join("; ")) };
    let mut by = String::new();
    if let Some(g) = &a.subgroups {
        let spread = if g.shared_tau2.is_some() { ", which share one τ²" } else if a.settings.separate_tau2 { ", each with its own τ²" } else { "" };
        by += &format!(" Subgroups by {}{spread}.", own(&g.name));
    }
    if let Some(r) = &a.regression {
        by += &format!(" Meta-regression on {}.", r.terms.iter().map(|t| own(&t.name)).collect::<Vec<_>>().join(", "));
    }
    format!(
        "{}{only}{by} Intervals are {}%. Effect sizes used: {}.{}{} Prism Meta {}.",
        model_note(a),
        level(a),
        a.studies.len(),
        list("Left out by choice", names(true)),
        list("Not usable", names(false)),
        env!("CARGO_PKG_VERSION")
    )
}

/// A cell as a spreadsheet can safely open it. One that starts like a formula and isn't a number, such as a study name in a
/// file from someone else, gets an apostrophe in front, so that it stays text.
fn as_text(cell: &str) -> String {
    if cell.starts_with(['=', '+', '-', '@', '\t', '\r']) && parse_number(cell).is_none() {
        format!("'{cell}")
    } else {
        cell.to_string()
    }
}

fn write_csv(rows: Vec<Vec<String>>) -> Result<Vec<u8>> {
    // The mark at the start tells Excel the file is UTF-8.
    let mut w = csv::WriterBuilder::new().flexible(true).from_writer("\u{FEFF}".as_bytes().to_vec());
    for r in rows {
        w.write_record(r.iter().map(|c| as_text(c))).map_err(|e| e.to_string())?;
    }
    w.into_inner().map_err(|e| e.to_string())
}

/// A table as CSV, as it is shown.
pub fn csv(t: &Table) -> Result<Vec<u8>> {
    let plain = |s: &String| s.replace('*', "");
    let mut rows = vec![t.columns.iter().map(plain).collect()];
    // Only the summary's own row names carry italics marks; study names are left exactly as typed.
    let named = t.columns[0] == "Statistic";
    rows.extend(t.rows.iter().map(|r| r.iter().enumerate().map(|(i, c)| if i == 0 && named { plain(c) } else { c.clone() }).collect()));
    write_csv(rows)
}

/// Every effect size at full precision, for use in another program.
pub fn effects_csv(a: &Analysis) -> Result<Vec<u8>> {
    let mut rows = vec![["study", "outcome", "effect", "variance", "standard_error", "ci_lower", "ci_upper", "weight_percent", "scale", "worked_out_from"].map(String::from).to_vec()];
    for s in &a.studies {
        let e = &s.effect;
        let n = |v: f64| v.to_string();
        rows.push(vec![s.label.clone(), s.outcome.clone().unwrap_or_default(), n(e.y), n(e.v), n(e.v.sqrt()), n(s.lower), n(s.upper), n(s.weight), a.scale_name.into(), e.from.into()]);
    }
    write_csv(rows)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{analyze, Settings};
    use crate::project::{Measure, Project};

    fn analysis(knapp_hartung: bool, method: Method) -> Analysis {
        let mut p = Project::new("T", Measure::Correlation);
        for (i, (s, r, n)) in [("A, *b*", ".3", "50"), ("B", ".5", "160"), ("C", "-.1", "40")].iter().enumerate() {
            for (c, t) in [("study", s), ("r", r), ("n", n)] {
                p.set_cell(i as u64 + 1, c, t).unwrap();
            }
        }
        analyze(&p, &Settings { knapp_hartung, method, ..Settings::new(Scale::FisherZ) }).unwrap()
    }

    #[test]
    fn the_paragraph_and_tables_follow_the_settings() {
        let a = analysis(false, Method::Reml);
        let p = paragraph(&a);
        assert!(p.contains("summary correlation of .") && p.contains("*z* = ") && p.contains("prediction interval"), "{p}");
        let p = paragraph(&analysis(true, Method::Dl));
        assert!(p.contains("*t*(2) = ") && p.contains("DerSimonian-Laird") && p.contains("Knapp-Hartung"), "{p}");
        let fixed = analysis(false, Method::Fe);
        assert!(!paragraph(&fixed).contains("τ²"));
        assert!(!summary(&fixed).rows.iter().any(|r| r[0].contains("Prediction")));
    }

    #[test]
    fn files_keep_study_names_as_typed() {
        let a = analysis(false, Method::Reml);
        let t = String::from_utf8(csv(&studies(&a)).unwrap()).unwrap();
        assert!(t.starts_with("\u{FEFF}Study,r,95% CI,Weight (%)\n\"A, *b*\",.30,"), "{t}");
        let s = String::from_utf8(csv(&summary(&a)).unwrap()).unwrap();
        assert!(s.contains("Q(2),") && !s.contains('*'), "{s}");
        assert!(String::from_utf8(effects_csv(&a).unwrap()).unwrap().contains(&a.studies[0].effect.v.to_string()));
    }

    #[test]
    fn names_that_look_like_formulas_stay_text_in_csv_files() {
        for (cell, written) in [("=1+1", "'=1+1"), ("+A1", "'+A1"), ("-A1", "'-A1"), ("@SUM(A1)", "'@SUM(A1)"), ("\t=1", "'\t=1"), ("-0.3", "-0.3"), ("-1e-7", "-1e-7"), ("−.18", "−.18"), ("A=B", "A=B"), ("", "")] {
            assert_eq!(as_text(cell), written);
        }
        let mut p = Project::new("T", Measure::Correlation);
        for (row, study, r) in [(1, "=HYPERLINK(\"http://a.example\",\"A\")", "-.3"), (2, "B", "-.1")] {
            for (c, t) in [("study", study), ("outcome", "@x"), ("r", r), ("n", "50")] {
                p.set_cell(row, c, t).unwrap();
            }
        }
        let a = analyze(&p, &Settings::new(Scale::FisherZ)).unwrap();
        for file in [csv(&studies(&a)).unwrap(), effects_csv(&a).unwrap()] {
            let t = String::from_utf8(file).unwrap();
            assert!(t.contains("\"'=HYPERLINK(") && !t.contains("\"=") && t.contains(",'@x,"), "{t}");
        }
        assert!(String::from_utf8(effects_csv(&a).unwrap()).unwrap().contains(&format!(",{},", a.studies[0].effect.y)));
    }
}
