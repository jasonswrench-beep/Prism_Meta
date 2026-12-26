//! Subgroups, meta-regression, publication bias methods and leave-one-out against R's metafor (reference/more.json, made
//! by reference/make_more.R).
//!
//! `cargo test -p meta-engine --test moderators_and_bias -- --nocapture` prints the largest difference for each analysis.

use meta_engine::analysis::{analyze, Interval, Settings};
use meta_engine::effect::Scale;
use meta_engine::moderators::Test;
use meta_engine::project::{Kind, Measure, Project};
use meta_engine::robust::{bias, without_each, Tested, Without};
use serde_json::{json, Value};

const SIX: f64 = 0.5e-6;
const FIVE: f64 = 0.5e-5;

/// Compares every value metafor gave with the one of the same name here.
#[derive(Default)]
struct Compare {
    wrong: Vec<String>,
    compared: usize,
    worst: f64,
}

impl Compare {
    fn all(&mut self, place: &str, want: &Value, got: &Value) {
        for (what, want) in want.as_object().unwrap() {
            // metafor gives no value where there is nothing to work one out from.
            let Some(want) = want.as_f64() else { continue };
            self.one(&format!("{place}, {what}"), want, got[what].as_f64().unwrap_or(f64::NAN));
        }
    }

    fn one(&mut self, what: &str, want: f64, got: f64) {
        let spread = ["tau2", "i2", "r2", "q", "residual"].iter().any(|s| what.ends_with(&format!(", {s}")));
        let off = (got - want).abs();
        self.compared += 1;
        self.worst = self.worst.max(off);
        if off.is_nan() || off >= if spread { FIVE } else { SIX } {
            self.wrong.push(format!("{what}: {got}, metafor {want}"));
        }
    }
}

fn interval(prefix: &str, i: Interval, se: f64, p: f64) -> Value {
    json!({ prefix: i.estimate, format!("{prefix}_se"): se, format!("{prefix}_lower"): i.lower, format!("{prefix}_upper"): i.upper, format!("{prefix}_p"): p })
}

fn with(mut a: Value, b: Value) -> Value {
    a.as_object_mut().unwrap().extend(b.as_object().unwrap().clone());
    a
}

fn test(prefix: &str, t: Test) -> Value {
    json!({ prefix: t.statistic, format!("{prefix}_df"): t.df, format!("{prefix}_p"): t.p })
}

#[test]
fn moderators_and_bias_agree_with_metafor() {
    let file: Value = serde_json::from_str(include_str!("reference/more.json")).unwrap();
    let (mut wrong, mut compared) = (Vec::new(), 0);
    let analyses = file["analyses"].as_array().unwrap();
    for a in analyses {
        let name = a["name"].as_str().unwrap();
        let mut p = Project::new(name, Measure::Computed);
        p.add_rows(20);
        let rows = a["rows"].as_array().unwrap();
        for (m, kind) in [("country", Kind::Text), ("design", Kind::Text), ("year", Kind::Number), ("age", Kind::Number)] {
            p.add_moderator(m, kind).unwrap();
        }
        let id = |m: &str| p.columns.iter().find(|c| c.name == m).unwrap().id.clone();
        let subgroup = a["subgroup"].as_str().map(id);
        let moderators = a["moderators"].as_array().unwrap().iter().filter_map(Value::as_str).filter(|m| !m.is_empty()).map(id).collect();
        for (i, r) in rows.iter().enumerate() {
            for (m, text) in r.as_object().unwrap() {
                let col = p.columns.iter().find(|c| c.name == *m).map_or(m.clone(), |c| c.id.clone());
                p.set_cell(i as u64 + 1, &col, text.as_str().unwrap()).unwrap();
            }
        }
        let method = serde_json::from_value(a["method"].clone()).unwrap();
        let settings = Settings { method, knapp_hartung: a["knapp_hartung"] == true, separate_tau2: a["separate_tau2"] == true, subgroup, moderators, ..Settings::new(Scale::Given) };
        let got = analyze(&p, &settings).unwrap();
        assert_eq!(got.studies.len(), rows.len(), "{name}");
        assert!(got.warnings.is_empty(), "{name}: {:?}", got.warnings);
        let mut c = Compare::default();

        if let Some(groups) = a["groups"].as_array() {
            let s = got.subgroups.as_ref().unwrap();
            assert_eq!(s.groups.len(), groups.len());
            for (want, g) in groups.iter().zip(&s.groups) {
                let ours = json!({ "tau2": g.tau2, "i2": g.i2, "q": g.q.map(|q| q.statistic), "q_p": g.q.map(|q| q.p) });
                c.all(&format!("{name}, {}", g.name), want, &with(interval("b", g.summary, g.se, g.p), ours));
            }
            c.all(&format!("{name}, between"), &a["between"], &json!({ "q": s.between.statistic, "p": s.between.p, "tau2": s.shared_tau2 }));
        }
        if let Some(coefficients) = a["coefficients"].as_array() {
            let r = got.regression.as_ref().unwrap();
            assert_eq!(r.coefficients.len(), coefficients.len());
            for (want, b) in coefficients.iter().zip(&r.coefficients) {
                c.all(&format!("{name}, {}", b.name), want, &with(interval("b", b.b, b.se, b.p), json!({ "statistic": b.statistic })));
            }
            let ours = json!({ "residual": r.residual.statistic, "residual_p": r.residual.p, "i2": r.i2, "tau2": r.tau2, "r2": r.r2 });
            c.all(name, &a["model"], &with(test("omnibus", r.omnibus), ours));
            for (want, t) in a["terms"].as_array().unwrap().iter().zip(&r.terms) {
                c.all(&format!("{name}, {}", t.name), want, &test("t", t.test));
            }
            for want in a["line"].as_array().into_iter().flatten() {
                let x = want["x"].as_f64().unwrap();
                let i = r.lines[0].at(x);
                c.all(&format!("{name}, line at {x}"), want, &json!({ "x": x, "estimate": i.estimate, "lower": i.lower, "upper": i.upper }));
            }
        }
        if a["bias"].is_object() {
            let b = bias(&got).unwrap();
            let (egger, pet, peese, t, rank) = (b.egger.unwrap(), b.pet.unwrap(), b.peese.unwrap(), b.trim_fill.unwrap(), b.rank.unwrap());
            let fixed = b.trim_fill_fixed.unwrap_or_else(|| t.clone());
            let tested = |name: &str, t: Tested| interval(name, t.b, t.se, t.p);
            let ours = json!({ "egger_t": egger.t, "egger_p": egger.p, "rank": rank.0, "rank_p": rank.1, "added": t.added, "added_se": t.added_se, "filled_tau2": t.tau2, "fixed_added": fixed.added, "fixed_filled": fixed.summary.estimate, "fixed_lower": fixed.summary.lower, "fixed_upper": fixed.summary.upper, "fail_safe": b.fail_safe });
            c.all(name, &a["bias"], &[tested("pet", pet), tested("peese", peese), interval("filled", t.summary, t.se, 0.0)].into_iter().fold(ours, with));
            assert_eq!(a["side"], t.side, "{name}");
            let left_out = without_each(&got).unwrap();
            for (what, of) in a["without"].as_object().unwrap() {
                let ours = |w: &Without| match what.as_str() {
                    "b" => w.summary.estimate,
                    "se" => w.se,
                    "lower" => w.summary.lower,
                    "upper" => w.summary.upper,
                    "p" => w.p,
                    "q" => w.q,
                    "tau2" => w.tau2,
                    "i2" => w.i2,
                    "residual" => w.residual,
                    "dffits" => w.dffits,
                    "cook" => w.cook,
                    "cov_ratio" => w.cov_ratio,
                    "hat" => w.hat,
                    "dfbeta" => w.dfbeta,
                    other => panic!("{other}"),
                };
                for (w, want) in left_out.iter().zip(of.as_array().unwrap()) {
                    c.one(&format!("{name}, without {}, {what}", w.row), want.as_f64().unwrap(), ours(w));
                }
            }
            let flags: Vec<bool> = left_out.iter().map(|w| w.influential).collect();
            assert_eq!(json!(flags), a["influential"], "{name}");
        }
        println!("{name} | {} | {:.0e}", rows.len(), c.worst);
        wrong.extend(c.wrong);
        compared += c.compared;
    }
    assert!(wrong.is_empty(), "{} of {compared} values differ:\n{}", wrong.len(), wrong.join("\n"));
    println!("{compared} values in {} analyses", analyses.len());
}
