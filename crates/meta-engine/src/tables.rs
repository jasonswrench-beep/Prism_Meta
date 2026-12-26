//! An analysis in words and tables, in APA style. The screen, the CSV files and the Word report all use these, so a number
//! can't differ between them.

use serde::Serialize;

use crate::analysis::{Analysis, Interval};
use crate::effect::Scale;
use crate::model::Method;
use crate::plots::heterogeneity_text;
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
    add(format!("Summary effect ({})", symbol(a.settings.scale)), num(a.reported.estimate, 2, bare), range(a.reported, 2, bare));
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
    let own = |s: &str| s.replace('*', "");
    let only = a.settings.outcome.as_ref().map(|o| format!(" Only effect sizes for the outcome \"{}\" were used.", own(o))).unwrap_or_default();
    let names = |by_choice: bool| a.skipped.iter().filter(|s| s.by_choice == by_choice).map(|s| own(&s.label)).collect::<Vec<_>>();
    let list = |what: &str, n: Vec<String>| if n.is_empty() { String::new() } else { format!(" {what}: {}.", n.join("; ")) };
    format!(
        "{}{only} Intervals are {}%. Effect sizes used: {}.{}{} Prism Meta {}.",
        model_note(a),
        level(a),
        a.studies.len(),
        list("Left out by choice", names(true)),
        list("Not usable", names(false)),
        env!("CARGO_PKG_VERSION")
    )
}

fn write_csv(rows: Vec<Vec<String>>) -> Result<Vec<u8>> {
    // The mark at the start tells Excel the file is UTF-8.
    let mut w = csv::WriterBuilder::new().flexible(true).from_writer("\u{FEFF}".as_bytes().to_vec());
    for r in rows {
        w.write_record(&r).map_err(|e| e.to_string())?;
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
}
