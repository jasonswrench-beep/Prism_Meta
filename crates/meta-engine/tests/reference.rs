//! Every result against R's metafor (reference/reference.json, made by reference/make_reference.R): effect sizes, their
//! variances and weights, the summary, its interval and test, heterogeneity and its intervals, and prediction intervals.
//!
//! `cargo test -p meta-engine --test reference -- --nocapture` prints the largest difference for each analysis.

use meta_engine::analysis::{analyze, Settings};
use meta_engine::project::Project;
use serde_json::{json, Value};

/// The specification's limits: six decimal places, and five for heterogeneity.
const SIX: f64 = 0.5e-6;
const FIVE: f64 = 0.5e-5;

#[test]
fn every_result_agrees_with_metafor() {
    let file: Value = serde_json::from_str(include_str!("reference/reference.json")).unwrap();
    let analyses = file["analyses"].as_array().unwrap();
    assert!(analyses.len() >= 20);
    let (mut wrong, mut compared) = (Vec::new(), 0);
    for a in analyses {
        let name = a["name"].as_str().unwrap();
        let mut p = Project::new(name, serde_json::from_value(a["measure"].clone()).unwrap());
        while let Some((id, _)) = p.more_statistics().first() {
            p.add_statistic(id).unwrap();
        }
        let rows = a["rows"].as_array().unwrap();
        p.add_rows(rows.len());
        for (i, r) in rows.iter().enumerate() {
            for (col, text) in r.as_object().unwrap() {
                p.set_cell(i as u64 + 1, col, text.as_str().unwrap()).unwrap();
            }
        }
        let settings: Settings = serde_json::from_value(a.clone()).unwrap();
        let got = analyze(&p, &settings).unwrap();
        assert!(got.skipped.is_empty(), "{name}: {:?}", got.skipped);
        let mut worst = (0.0f64, String::new());
        let mut check = |what: String, got: f64, want: &Value, limit: f64| {
            let off = (got - want.as_f64().unwrap()).abs();
            compared += 1;
            if off.is_nan() || off >= limit {
                wrong.push(format!("{name}, {what}: {got}, metafor {want}"));
            }
            if off > worst.0 {
                worst = (off, what);
            }
        };
        assert_eq!(got.studies.len(), rows.len());
        for (i, s) in got.studies.iter().enumerate() {
            check(format!("y {}", i + 1), s.effect.y, &a["y"][i], SIX);
            check(format!("v {}", i + 1), s.effect.v, &a["v"][i], SIX);
            check(format!("weight {}", i + 1), s.weight, &a["weights"][i], SIX);
        }
        let h = &got.heterogeneity;
        let mut ours = json!({
            "estimate": got.summary.estimate, "se": got.se, "lower": got.summary.lower, "upper": got.summary.upper,
            "statistic": got.statistic, "p": got.p, "q": h.q, "q_p": h.p, "i2": h.i2, "h2": h.h2,
        });
        if let Some(r) = &h.random {
            let more = json!({
                "prediction_lower": r.prediction.lower, "prediction_upper": r.prediction.upper, "tau2": r.tau2.estimate,
                "tau2_lower": r.tau2.lower, "tau2_upper": r.tau2.upper, "tau_lower": r.tau.lower, "tau_upper": r.tau.upper,
                "i2_lower": r.i2.lower, "i2_upper": r.i2.upper, "h2_lower": r.h2.lower, "h2_upper": r.h2.upper,
            });
            ours.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        }
        let expected = a["expected"].as_object().unwrap();
        assert_eq!(expected.len(), ours.as_object().unwrap().len(), "{name}");
        for (what, want) in expected {
            let about_spread = ["q", "i2", "h2", "tau"].iter().any(|s| what.starts_with(s));
            check(what.clone(), ours[what].as_f64().unwrap(), want, if about_spread { FIVE } else { SIX });
        }
        println!("{name} | {} | {:.0e} | {}", rows.len(), worst.0, worst.1);
    }
    assert!(wrong.is_empty(), "{} of {compared} values differ:\n{}", wrong.len(), wrong.join("\n"));
    println!("{compared} values in {} analyses", analyses.len());
}
