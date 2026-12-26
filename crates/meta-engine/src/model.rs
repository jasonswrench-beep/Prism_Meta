//! The fixed-effect and random-effects models, from PrismStatistics (crates/prism-engine/src/analysis/meta.rs), where they
//! are also checked against R's metafor. A fix here belongs there too.
//!
//! `x` is the design matrix: a column of ones for a summary estimate, with moderators beside it for meta-regression.

use prismqda_stats::dist::chisq_quantile;
use serde::{Deserialize, Serialize};

use crate::linalg::{cholesky, invert, Mat};

/// The estimator of the between-study variance τ², or the fixed-effect model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Method {
    /// Fixed effect.
    Fe,
    #[default]
    Reml,
    Ml,
    /// DerSimonian-Laird.
    Dl,
    /// Paule-Mandel.
    Pm,
    /// Hedges.
    He,
    /// Sidik-Jonkman.
    Sj,
}

/// A fitted model.
#[derive(Clone)]
pub struct Fit {
    pub beta: Vec<f64>,
    pub vb: Mat,
    pub tau2: f64,
    pub tau2_se: f64,
    /// The weights used: 1/(v + τ²).
    pub w: Vec<f64>,
    /// Cochran's Q with fixed-effect weights, and its df.
    pub qe: f64,
    pub df: f64,
    pub i2: f64,
    pub h2: f64,
    /// The typical within-study variance (for I² and H²).
    pub vt: f64,
    /// The Knapp-Hartung factor s² (1 without it).
    pub s2: f64,
    pub ll: f64,
}

/// Weighted least squares: (β, (X'WX)⁻¹, Σ w r²).
fn wls(y: &[f64], w: &[f64], x: &Mat) -> Option<(Vec<f64>, Mat, f64)> {
    let (k, p) = (y.len(), x[0].len());
    let mut xtwx = vec![vec![0.0; p]; p];
    let mut xtwy = vec![0.0; p];
    for i in 0..k {
        for a in 0..p {
            xtwy[a] += x[i][a] * w[i] * y[i];
            for b in 0..p {
                xtwx[a][b] += x[i][a] * w[i] * x[i][b];
            }
        }
    }
    let inv = invert(&xtwx)?;
    let beta: Vec<f64> = (0..p).map(|a| (0..p).map(|b| inv[a][b] * xtwy[b]).sum()).collect();
    let rss = (0..k).map(|i| w[i] * (y[i] - (0..p).map(|a| x[i][a] * beta[a]).sum::<f64>()).powi(2)).sum();
    Some((beta, inv, rss))
}

/// P = W − W X (X'WX)⁻¹ X' W.
fn p_matrix(w: &[f64], x: &Mat, inv: &Mat) -> Mat {
    let (k, p) = (w.len(), x[0].len());
    (0..k)
        .map(|i| {
            (0..k)
                .map(|j| {
                    let h: f64 = (0..p).map(|a| (0..p).map(|b| x[i][a] * inv[a][b] * x[j][b]).sum::<f64>()).sum();
                    (if i == j { w[i] } else { 0.0 }) - w[i] * h * w[j]
                })
                .collect()
        })
        .collect()
}

fn trace(m: &Mat) -> f64 {
    (0..m.len()).map(|i| m[i][i]).sum()
}

/// The generalized Q statistic at τ²: Σ w (y − ŷ)² with w = 1/(v + τ²).
fn q_gen(y: &[f64], v: &[f64], x: &Mat, tau2: f64) -> Option<f64> {
    let w: Vec<f64> = v.iter().map(|vi| 1.0 / (vi + tau2)).collect();
    wls(y, &w, x).map(|r| r.2)
}

/// The τ² at which a decreasing function of τ² crosses zero, by bracketing and bisection.
fn root(f: impl Fn(f64) -> f64) -> f64 {
    if f(0.0) <= 0.0 {
        return 0.0;
    }
    let mut hi = 1.0;
    let mut n = 0;
    while f(hi) > 0.0 && n < 200 {
        hi *= 2.0;
        n += 1;
    }
    let mut lo = 0.0;
    for _ in 0..300 {
        let mid = 0.5 * (lo + hi);
        if f(mid) > 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
        if hi - lo <= 1e-15 * hi.max(1e-300) {
            break;
        }
    }
    0.5 * (lo + hi)
}

/// Fits the model.
pub fn fit(y: &[f64], v: &[f64], x: &Mat, method: Method, knha: bool) -> Option<Fit> {
    let k = y.len();
    let p = x[0].len();
    if k <= p {
        return None;
    }
    let kp = (k - p) as f64;
    let w0: Vec<f64> = v.iter().map(|vi| 1.0 / vi).collect();
    let (_, inv0, qe) = wls(y, &w0, x)?;
    let p0 = p_matrix(&w0, x, &inv0);
    let tr_p0 = trace(&p0);
    let tau2 = match method {
        Method::Fe => 0.0,
        Method::Dl => ((qe - kp) / tr_p0).max(0.0),
        Method::He => {
            let ones = vec![1.0; k];
            let (_, inv, rss) = wls(y, &ones, x)?;
            let pm = p_matrix(&ones, x, &inv);
            let tr_pv: f64 = (0..k).map(|i| pm[i][i] * v[i]).sum();
            ((rss - tr_pv) / kp).max(0.0)
        }
        Method::Sj => {
            let mean = y.iter().sum::<f64>() / k as f64;
            let t0 = y.iter().map(|yi| (yi - mean).powi(2)).sum::<f64>() / k as f64;
            t0 * q_gen(y, v, x, t0)? / kp
        }
        Method::Pm => root(|t| q_gen(y, v, x, t).unwrap_or(f64::NAN) - kp),
        Method::Ml | Method::Reml => {
            // Fisher scoring from the DerSimonian-Laird value, to full precision.
            let mut t = ((qe - kp) / tr_p0).max(0.0);
            for _ in 0..2000 {
                let w: Vec<f64> = v.iter().map(|vi| 1.0 / (vi + t)).collect();
                let (beta, inv, _) = wls(y, &w, x)?;
                let r: Vec<f64> = (0..k).map(|i| y[i] - (0..p).map(|a| x[i][a] * beta[a]).sum::<f64>()).collect();
                let (score, info) = if method == Method::Ml {
                    (-0.5 * w.iter().sum::<f64>() + 0.5 * (0..k).map(|i| w[i] * w[i] * r[i] * r[i]).sum::<f64>(), 0.5 * w.iter().map(|x| x * x).sum::<f64>())
                } else {
                    let pm = p_matrix(&w, x, &inv);
                    let py: Vec<f64> = (0..k).map(|i| w[i] * r[i]).collect();
                    (-0.5 * trace(&pm) + 0.5 * py.iter().map(|z| z * z).sum::<f64>(), 0.5 * pm.iter().flatten().map(|z| z * z).sum::<f64>())
                };
                let next = (t + score / info).max(0.0);
                let done = (next - t).abs() <= 1e-14 * t.max(1e-10);
                t = next;
                if done {
                    break;
                }
            }
            t
        }
    };
    let w: Vec<f64> = v.iter().map(|vi| 1.0 / (vi + tau2)).collect();
    let (beta, inv, rss) = wls(y, &w, x)?;
    let pm = p_matrix(&w, x, &inv);
    let s2 = if knha { rss / kp } else { 1.0 };
    let vb: Mat = inv.iter().map(|r| r.iter().map(|z| z * s2).collect()).collect();
    let sum_pp: f64 = pm.iter().flatten().map(|z| z * z).sum();
    let tau2_se = match method {
        Method::Fe => f64::NAN,
        Method::Ml => (2.0 / w.iter().map(|z| z * z).sum::<f64>()).sqrt(),
        Method::Reml => (2.0 / sum_pp).sqrt(),
        Method::Dl => {
            let s0: f64 = p0.iter().flatten().map(|z| z * z).sum();
            (1.0 / (tr_p0 * tr_p0) * (2.0 * kp + 4.0 * tau2 * tr_p0 + 2.0 * tau2 * tau2 * s0)).sqrt()
        }
        Method::Pm => (2.0 * (k * k) as f64 / kp / w.iter().sum::<f64>().powi(2)).sqrt(),
        Method::He | Method::Sj => f64::NAN,
    };
    let vt = kp / tr_p0;
    let (i2, h2) = if method == Method::Fe { ((100.0 * (qe - kp) / qe).max(0.0), qe / kp) } else { (100.0 * tau2 / (vt + tau2), (vt + tau2) / vt) };
    let ln2pi = std::f64::consts::TAU.ln();
    let sum_log: f64 = v.iter().map(|vi| (vi + tau2).ln()).sum();
    let ll = if method == Method::Reml {
        let xtx: Mat = (0..p).map(|a| (0..p).map(|b| (0..k).map(|i| x[i][a] * x[i][b]).sum()).collect()).collect();
        let xtwx = invert(&inv)?;
        -0.5 * kp * ln2pi + 0.5 * log_det(&xtx)? - 0.5 * sum_log - 0.5 * log_det(&xtwx)? - 0.5 * rss
    } else {
        -0.5 * k as f64 * ln2pi - 0.5 * sum_log - 0.5 * rss
    };
    Some(Fit { beta, vb, tau2, tau2_se, w, qe, df: kp, i2, h2, vt, s2, ll })
}

fn log_det(m: &Mat) -> Option<f64> {
    let l = cholesky(m)?;
    Some(2.0 * (0..l.len()).map(|i| l[i][i].ln()).sum::<f64>())
}

/// Q-profile bounds for τ² (lower, upper).
pub fn tau2_ci(y: &[f64], v: &[f64], x: &Mat, level: f64) -> (f64, f64) {
    let df = (y.len() - x[0].len()) as f64;
    let a = 1.0 - level;
    let (hi_q, lo_q) = (chisq_quantile(1.0 - a / 2.0, df), chisq_quantile(a / 2.0, df));
    let lower = root(|t| q_gen(y, v, x, t).unwrap_or(f64::NAN) - hi_q);
    let upper = root(|t| q_gen(y, v, x, t).unwrap_or(f64::NAN) - lo_q);
    (lower, upper)
}
