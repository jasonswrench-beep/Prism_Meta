//! The converter among effect sizes: Cohen's d, r, the odds ratio and Hedges' g.
//!
//! The steps between d, r and the log odds ratio are the usual ones (Borenstein, Hedges, Higgins and Rothstein, 2009,
//! chapter 7). They are approximations that assume the outcome is continuous and roughly normal underneath.

use prismqda_stats::dist::ln_gamma;
use serde::{Deserialize, Serialize};

use crate::Result;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Size {
    D,
    G,
    R,
    OddsRatio,
    /// The t of a comparison of two groups, which can only be converted from.
    T,
    /// The F of a comparison of two groups. It has no sign, so the result is given as positive.
    F,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Input {
    pub from: Size,
    pub value: f64,
    /// The group sizes, when known. Without them the groups are taken to be equal, and g can't be worked out.
    #[serde(default)]
    pub n1: Option<f64>,
    #[serde(default)]
    pub n2: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Output {
    pub to: Size,
    pub value: f64,
    pub formula: &'static str,
}

pub fn convert(input: &Input) -> Result<Vec<Output>> {
    let x = input.value;
    let sizes = match (input.n1, input.n2) {
        (None, None) => None,
        (Some(a), Some(b)) if a >= 1.0 && b >= 1.0 && a + b >= 4.0 => Some((a, b)),
        _ => return Err("Give both group sizes, adding up to at least 4, or neither.".into()),
    };
    // a = (n1 + n2)² / (n1 n2), which is 4 for equal groups.
    let a = sizes.map_or(4.0, |(n1, n2)| (n1 + n2) * (n1 + n2) / (n1 * n2));
    let j = sizes.map(|(n1, n2)| {
        let m = n1 + n2 - 2.0;
        (ln_gamma(m / 2.0) - ln_gamma((m - 1.0) / 2.0)).exp() / (m / 2.0).sqrt()
    });
    let per_d = std::f64::consts::PI / 3f64.sqrt();
    let d = match input.from {
        _ if !x.is_finite() => return Err("Enter a number to convert.".into()),
        Size::D => x,
        Size::G => x / j.ok_or("Converting from Hedges' g needs both group sizes.")?,
        Size::R if x.abs() < 1.0 => x * a.sqrt() / (1.0 - x * x).sqrt(),
        Size::R => return Err("r must be between −1 and 1.".into()),
        Size::OddsRatio if x > 0.0 => x.ln() / per_d,
        Size::F if x < 0.0 => return Err("F can't be negative.".into()),
        Size::T | Size::F => {
            let (n1, n2) = sizes.ok_or("Converting from t or F needs both group sizes.")?;
            (if input.from == Size::F { x.sqrt() } else { x }) * (1.0 / n1 + 1.0 / n2).sqrt()
        }
        Size::OddsRatio => return Err("An odds ratio must be more than 0.".into()),
    };
    let mut out = vec![Output {
        to: Size::D,
        value: d,
        formula: match input.from {
            Size::R => "d = r √a / √(1 − r²), with a = (n1 + n2)² / (n1 n2), or 4 for equal groups",
            Size::OddsRatio => "d = ln(OR) √3 / π",
            Size::T => "d = t √(1/n1 + 1/n2)",
            Size::F => "d = √F √(1/n1 + 1/n2). F has no direction, so give d the sign of the difference yourself",
            _ => "d = g / J",
        },
    }];
    if let Some(j) = j {
        out.push(Output { to: Size::G, value: j * d, formula: "g = J d, where J corrects for small samples" });
    }
    out.push(Output { to: Size::R, value: d / (d * d + a).sqrt(), formula: "r = d / √(d² + a), with a = (n1 + n2)² / (n1 n2), or 4 for equal groups" });
    out.push(Output { to: Size::OddsRatio, value: (d * per_d).exp(), formula: "OR = exp(d π / √3)" });
    out.retain(|o| o.to != input.from);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn to(input: &Input, size: Size) -> f64 {
        convert(input).unwrap().iter().find(|o| o.to == size).unwrap().value
    }

    #[test]
    fn known_values() {
        let d = Input { from: Size::D, value: 0.5, n1: None, n2: None };
        // From R: .5 / √4.25, and exp(.5 π / √3).
        assert!((to(&d, Size::R) - 0.242_535_625_036_333).abs() < 1e-12);
        assert!((to(&d, Size::OddsRatio) - 2.476_632_271_096_4).abs() < 1e-12);
        assert_eq!(convert(&d).unwrap().len(), 2);
    }

    #[test]
    fn t_and_f_agree() {
        let from = |from, value| to(&Input { from, value, n1: Some(20.0), n2: Some(25.0) }, Size::D);
        assert!((from(Size::T, 2.5) - from(Size::F, 6.25)).abs() < 1e-14);
        assert!((from(Size::T, 2.5) - 0.75).abs() < 1e-12);
        assert!(convert(&Input { from: Size::T, value: 2.0, n1: None, n2: None }).is_err());
    }

    #[test]
    fn there_and_back() {
        let n = (Some(12.0), Some(30.0));
        for from in [Size::D, Size::G, Size::R, Size::OddsRatio] {
            let start = Input { from, value: 0.37, n1: n.0, n2: n.1 };
            for o in convert(&start).unwrap() {
                let back = Input { from: o.to, value: o.value, n1: n.0, n2: n.1 };
                assert!((to(&back, from) - 0.37).abs() < 1e-12, "{from:?} {:?}", o.to);
            }
        }
    }

    #[test]
    fn refusals() {
        for (from, value, n1, n2) in [(Size::R, 1.0, None, None), (Size::OddsRatio, 0.0, None, None), (Size::G, 0.2, None, None), (Size::D, 0.2, Some(10.0), None), (Size::D, f64::NAN, None, None)] {
            assert!(convert(&Input { from, value, n1, n2 }).is_err(), "{from:?}");
        }
    }
}
