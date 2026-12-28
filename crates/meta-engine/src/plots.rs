//! Forest and funnel plots as SVG. The look is PrismStatistics' (crates/prism-engine/src/chart.rs): white ground, black
//! axes and text, no grid lines. The same SVG is shown in the window, exported, and placed in reports.

use std::fmt::Write as _;

use serde::{Deserialize, Serialize};

use crate::analysis::{Analysis, Interval};
use crate::effect::Scale;
use crate::model::Method;
use crate::moderators::{Group, Test};
use crate::robust::trim_fill;
use crate::text::{num, p_words, runs, short, xml};
use crate::Result;

const FONT: &str = "Arial, Helvetica, 'Liberation Sans', sans-serif";
const PLOT: f64 = 320.0;
const ROW: f64 = 22.0;
const MARGIN: f64 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Order {
    /// As in the study table.
    #[default]
    Entered,
    Name,
    Effect,
    Weight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Style {
    /// Greys, as journals print.
    #[default]
    Grey,
    Color,
}

impl Style {
    fn mark(self) -> &'static str {
        match self {
            Style::Grey => "#4D4D4D",
            Style::Color => "#3D7BF2",
        }
    }

    fn summary(self) -> &'static str {
        match self {
            Style::Grey => "#000000",
            Style::Color => "#6555C4",
        }
    }
}

/// How a forest plot is drawn. Every part has a usual value, so older files stay readable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ForestLook {
    pub order: Order,
    pub reverse: bool,
    pub style: Style,
    pub outcomes: bool,
    pub weights: bool,
    pub values: bool,
    pub prediction: bool,
    pub heterogeneity: bool,
    /// Puts each subgroup under its own heading with its own summary, when the analysis has subgroups.
    pub subgroups: bool,
    pub decimals: usize,
    /// The axis title; empty for the usual one.
    pub axis: String,
    /// What effects on each side of no effect mean, such as "Favors control".
    pub left: String,
    pub right: String,
    /// The ends of the axis, on the reported scale.
    pub min: Option<f64>,
    pub max: Option<f64>,
}

impl Default for ForestLook {
    fn default() -> Self {
        ForestLook {
            order: Order::Entered,
            reverse: false,
            style: Style::Grey,
            outcomes: false,
            weights: true,
            values: true,
            prediction: true,
            heterogeneity: true,
            subgroups: true,
            decimals: 2,
            axis: String::new(),
            left: String::new(),
            right: String::new(),
            min: None,
            max: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct FunnelLook {
    pub style: Style,
    /// Shades where a study's own p value would be below .10, .05 and .01.
    pub contours: bool,
    /// Adds trim and fill's effect sizes as open circles.
    pub filled: bool,
    /// The axis title; empty for the usual one.
    pub axis: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BubbleLook {
    pub style: Style,
    /// The number moderator along the bottom; the first one in the meta-regression when not set.
    pub moderator: Option<String>,
    /// The confidence band around the line.
    pub band: bool,
    /// The axis titles; empty for the usual ones.
    pub across: String,
    pub up: String,
}

impl Default for BubbleLook {
    fn default() -> Self {
        BubbleLook { style: Style::Grey, moderator: None, band: true, across: String::new(), up: String::new() }
    }
}

/// A plot with a description for people who can't see it.
#[derive(Debug, Clone, Serialize)]
pub struct Plot {
    pub svg: String,
    pub alt: String,
}

/// A row of a forest plot, with its study or subgroup.
enum Line {
    Heading(usize),
    Study(usize),
    Summary(usize),
}

#[derive(Clone, Copy)]
struct Axis {
    d0: f64,
    d1: f64,
    p0: f64,
    p1: f64,
}

impl Axis {
    fn at(self, v: f64) -> f64 {
        self.p0 + (v - self.d0) / (self.d1 - self.d0) * (self.p1 - self.p0)
    }
}

/// Round values covering [lo, hi]: steps of 1, 2, 2.5 or 5 times a power of ten, about `n` of them.
fn ticks(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    let (lo, hi) = if hi - lo > 1e-12 { (lo, hi) } else { (lo - 1.0, hi + 1.0) };
    marks(lo, hi, round_step(lo, hi, n))
}

/// The same for values that are all whole numbers, such as years: no mark falls between two of them.
fn whole_ticks(lo: f64, hi: f64, n: usize) -> Vec<f64> {
    let (lo, hi) = if hi - lo > 1e-12 { (lo, hi) } else { (lo - 1.0, hi + 1.0) };
    let step = round_step(lo, hi, n);
    // Of the round steps, those under 1 and 2.5 aren't whole.
    marks(lo, hi, if step < 1.0 { 1.0 } else if step == 2.5 { 5.0 } else { step })
}

fn marks(lo: f64, hi: f64, step: f64) -> Vec<f64> {
    let (first, last) = ((lo / step + 1e-9).floor(), (hi / step - 1e-9).ceil());
    (0..=(last - first) as usize).map(|k| (first + k as f64) * step).map(|v| if v.abs() < step * 1e-9 { 0.0 } else { v }).collect()
}

fn round_step(lo: f64, hi: f64, n: usize) -> f64 {
    let raw = (hi - lo) / n as f64;
    let mag = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 2.5, 5.0, 10.0].iter().map(|m| m * mag).find(|s| *s >= raw * (1.0 - 1e-9)).unwrap_or(10.0 * mag)
}

/// The logs of round ratios (0.1, 0.2, 0.5, 1, 2, 5, 10...) covering [lo, hi].
fn ratio_ticks(lo: f64, hi: f64) -> Vec<f64> {
    let all: Vec<f64> = (-12..=12).flat_map(|e| [1.0, 2.0, 5.0].map(|m: f64| (m * 10f64.powi(e)).ln())).collect();
    let first = all.iter().rposition(|v| *v <= lo + 1e-9).unwrap_or(0);
    let last = all.iter().position(|v| *v >= hi - 1e-9).unwrap_or(all.len() - 1).max(first + 1).min(all.len() - 1);
    let t = &all[first.min(last - 1)..=last];
    if t.len() <= 7 {
        return t.to_vec();
    }
    // A long run keeps the powers of ten only, so labels don't collide; the ends are widened to match.
    let tens = |v: f64| v / std::f64::consts::LN_10;
    let (a, b) = (tens(t[0]).floor() as i64, tens(t[t.len() - 1] - 1e-9).ceil() as i64);
    let by = ((b - a) as usize).div_ceil(6).max(1);
    (a..=b).step_by(by).chain((b - a) .checked_rem(by as i64).filter(|r| *r != 0).map(|_| b)).map(|e| e as f64 * std::f64::consts::LN_10).collect()
}

fn tick_text(v: f64, step: f64, bare: bool) -> String {
    if v == 0.0 && bare {
        return "0".into();
    }
    let st = format!("{:.6}", step.abs());
    num(v, st.trim_end_matches('0').split('.').nth(1).map_or(0, str::len), bare)
}

fn ratio_text(v: f64) -> String {
    let r = v.exp();
    if r > 999.0 || r < 0.000_9 {
        return format!("{r:.0e}");
    }
    format!("{r:.3}").trim_end_matches('0').trim_end_matches('.').to_string()
}

/// About how wide text is at 13 pixels, erring wide.
fn width(t: &str) -> f64 {
    t.chars()
        .map(|c| match c {
            'i' | 'j' | 'l' | 'I' | 't' | 'f' | 'r' | ',' | '.' | ':' | ' ' | '(' | ')' | '[' | ']' | '\'' => 4.6,
            'm' | 'w' | 'M' | 'W' | '%' => 11.8,
            c if c.is_uppercase() => 9.4,
            // Characters such as Chinese and Japanese are as wide as they are high.
            c if c as u32 >= 0x2E80 => 13.5,
            _ => 7.4,
        })
        .sum()
}

/// Text cut to fit, ending in an ellipsis.
fn fit(t: &str, room: f64) -> String {
    if width(t) <= room {
        return t.to_string();
    }
    let mut s = String::new();
    for c in t.chars() {
        if width(&s) + 24.0 > room {
            break;
        }
        s.push(c);
    }
    format!("{}…", s.trim_end())
}

/// Text with `*italics*` as SVG spans.
fn spans(t: &str) -> String {
    runs(t).iter().map(|(t, i)| if *i { format!("<tspan font-style=\"italic\">{}</tspan>", xml(t)) } else { xml(t) }).collect()
}

fn open(w: f64, h: f64, alt: &str) -> String {
    let alt = xml(alt);
    format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 {w:.0} {h:.0}\" width=\"{w:.0}\" height=\"{h:.0}\" role=\"img\" aria-label=\"{alt}\" font-family=\"{FONT}\" font-size=\"13\" fill=\"#000\"><rect width=\"{w:.0}\" height=\"{h:.0}\" fill=\"#fff\"/>")
}

pub fn model_name(m: Method) -> &'static str {
    if m == Method::Fe { "Fixed-effect model" } else { "Random-effects model" }
}

/// An estimate and its interval as text: "0.42 [0.10, 0.74]".
pub fn estimate_text(i: Interval, decimals: usize, bare: bool) -> String {
    let n = |v| num(v, decimals, bare);
    format!("{} [{}, {}]", n(i.estimate), n(i.lower), n(i.upper))
}

pub fn forest(a: &Analysis, look: &ForestLook) -> Plot {
    let scale = a.settings.scale;
    let bare = scale.bare();
    let ratio = scale.is_ratio();
    let decimals = look.decimals.min(4);
    // Ratios are drawn on a log axis; everything else where it is reported.
    let place = |x: f64| if ratio { x } else { scale.reported(x) };
    let shown = |i: Interval| Interval { estimate: scale.reported(i.estimate), lower: scale.reported(i.lower), upper: scale.reported(i.upper) };
    let level = short(100.0 * a.settings.level);

    let groups = a.subgroups.as_ref().filter(|_| look.subgroups);
    let mut studies: Vec<_> = a.studies.iter().collect();
    match look.order {
        Order::Entered => {}
        Order::Name => studies.sort_by_key(|s| s.label.to_lowercase()),
        Order::Effect => studies.sort_by(|x, y| x.effect.y.total_cmp(&y.effect.y)),
        Order::Weight => studies.sort_by(|x, y| y.weight.total_cmp(&x.weight)),
    }
    if look.reverse {
        studies.reverse();
    }
    let group_of = |s: &crate::analysis::Study| groups.and_then(|g| a.studies.iter().position(|x| x.row == s.row).map(|i| g.of[i]));
    // The sort keeps the chosen order inside each group.
    studies.sort_by_key(|s| group_of(s));
    let mut lines = Vec::new();
    for (i, s) in studies.iter().enumerate() {
        let g = group_of(s);
        if let Some(g) = g.filter(|_| i == 0 || group_of(studies[i - 1]) != g) {
            lines.push(Line::Heading(g));
        }
        lines.push(Line::Study(i));
        if let Some(g) = g.filter(|_| studies.get(i + 1).is_none_or(|n| group_of(n) != g)) {
            lines.push(Line::Summary(g));
        }
    }
    let name = |s: &crate::analysis::Study| match &s.outcome {
        Some(o) if look.outcomes => format!("{}: {o}", s.label),
        _ => s.label.clone(),
    };
    let interval = |s: &crate::analysis::Study| Interval { estimate: s.effect.y, lower: s.lower, upper: s.upper };
    let prediction = a.heterogeneity.random.as_ref().map(|r| r.prediction).filter(|_| look.prediction);

    // Columns: labels, plot, weights, values.
    let model = model_name(a.settings.method);
    let predicted = format!("{level}% prediction interval");
    let labels: Vec<String> = studies.iter().map(|s| name(s)).collect();
    let all_groups = || groups.iter().flat_map(|g| &g.groups);
    let of_group = |g: &Group| format!("Summary of {}", g.name);
    let label_w = labels.iter().map(|l| width(l)).chain(all_groups().map(|g| width(&of_group(g)))).chain([width(model) * 1.08, if prediction.is_some() { width(&predicted) } else { 0.0 }]).fold(0.0, f64::max).min(300.0) + 18.0;
    let values_title = format!("{} [{level}% CI]", scale.symbol());
    let texts: Vec<String> = studies.iter().map(|s| estimate_text(shown(interval(s)), decimals, bare)).collect();
    let summary_text = estimate_text(a.reported, decimals, bare);
    let predicted_text = prediction.map(|p| format!("[{}, {}]", num(scale.reported(p.lower), decimals, bare), num(scale.reported(p.upper), decimals, bare)));
    let weight_w = if look.weights { 66.0 } else { 0.0 };
    let value_w = if look.values { texts.iter().cloned().chain(all_groups().map(|g| estimate_text(g.reported, decimals, bare))).chain([summary_text.clone(), values_title.clone()]).map(|t| width(&t) * 1.08).fold(0.0, f64::max) + 16.0 } else { 0.0 };
    let x0 = MARGIN + label_w;
    let (x1, w) = (x0 + PLOT, x0 + PLOT + 12.0 + weight_w + value_w + MARGIN);

    // The axis covers every interval, unless the person set its ends. Extreme intervals then end in an arrow.
    let null = scale.has_null().then_some(0.0);
    let all = studies.iter().flat_map(|s| [s.lower, s.upper]).chain([a.summary.lower, a.summary.upper]).chain(all_groups().flat_map(|g| [g.summary.lower, g.summary.upper])).chain(prediction.iter().flat_map(|p| [p.lower, p.upper])).map(place).chain(null);
    let (mut lo, mut hi) = all.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(v), h.max(v)));
    let own = |v: Option<f64>| v.map(|v| if ratio { v.ln() } else { v }).filter(|v| v.is_finite());
    let (min, max) = (own(look.min), own(look.max));
    (lo, hi) = (min.unwrap_or(lo), max.unwrap_or(hi));
    if hi - lo < 1e-9 {
        hi = lo + 1.0;
    }
    let mut marks = if ratio { ratio_ticks(lo, hi) } else { ticks(lo, hi, 5) };
    let step = if marks.len() > 1 { marks[1] - marks[0] } else { 1.0 };
    // Ends the person chose are kept exactly, with only the marks that fall between them.
    let ax = Axis { d0: min.unwrap_or(marks[0]), d1: max.unwrap_or(marks[marks.len() - 1]), p0: x0, p1: x1 };
    marks.retain(|m| *m >= ax.d0 - 1e-9 && *m <= ax.d1 + 1e-9);

    let top = MARGIN + 26.0;
    let extra = 1 + usize::from(prediction.is_some());
    let base = top + ROW * (lines.len() + extra) as f64 + 10.0;
    let sides = !look.left.trim().is_empty() || !look.right.trim().is_empty();
    let after = base + 42.0 + if sides { 18.0 } else { 0.0 };
    let height = after + if look.heterogeneity { 32.0 } else { 10.0 } + if groups.is_some() { 18.0 } else { 0.0 };
    let axis_title = if look.axis.trim().is_empty() { scale.reported_title() } else { look.axis.trim() };
    let mut alt = format!("Forest plot of {} effect sizes ({}). {model}: {summary_text}.", studies.len(), axis_title);
    if let Some(p) = &predicted_text {
        let _ = write!(alt, " {predicted}: {p}.");
    }

    if let Some(g) = groups {
        let each: Vec<String> = g.groups.iter().map(|g| format!("{}, {}", g.name, estimate_text(g.reported, decimals, bare))).collect();
        let _ = write!(alt, " Subgroups by {}: {}.", g.name, each.join("; "));
    }

    let mut o = open(w, height, &alt);
    let (weight_x, value_x) = (x1 + 12.0 + weight_w, w - MARGIN);
    let _ = write!(o, "<g font-weight=\"bold\"><text x=\"{MARGIN}\" y=\"{:.1}\">Study</text>", MARGIN + 12.0);
    if look.weights {
        let _ = write!(o, "<text x=\"{weight_x:.1}\" y=\"{:.1}\" text-anchor=\"end\">Weight</text>", MARGIN + 12.0);
    }
    if look.values {
        let _ = write!(o, "<text x=\"{value_x:.1}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>", MARGIN + 12.0, xml(&values_title));
    }
    let _ = write!(o, "</g><g stroke=\"#000\"><line x1=\"{MARGIN}\" y1=\"{y:.1}\" x2=\"{:.1}\" y2=\"{y:.1}\"/><line x1=\"{x0:.1}\" y1=\"{base:.1}\" x2=\"{x1:.1}\" y2=\"{base:.1}\"/>", w - MARGIN, y = top - 6.0);
    if let Some(n) = null.filter(|n| *n >= ax.d0 && *n <= ax.d1) {
        let _ = write!(o, "<line x1=\"{x:.2}\" y1=\"{:.1}\" x2=\"{x:.2}\" y2=\"{base:.1}\"/>", top - 6.0, x = ax.at(n));
    }
    for m in &marks {
        let _ = write!(o, "<line x1=\"{x:.2}\" y1=\"{base:.1}\" x2=\"{x:.2}\" y2=\"{:.1}\"/>", base + 5.0, x = ax.at(*m));
    }
    o.push_str("</g>");
    for m in &marks {
        let t = if ratio { ratio_text(*m) } else { tick_text(*m, step, bare) };
        let _ = write!(o, "<text x=\"{:.2}\" y=\"{:.1}\" text-anchor=\"middle\">{t}</text>", ax.at(*m), base + 19.0);
    }
    if sides {
        // Each side's meaning sits beside the line of no effect, or at the ends when there is none.
        let mid = null.map_or((x0 + x1) / 2.0, |n| ax.at(n.clamp(ax.d0, ax.d1)));
        let _ = write!(o, "<text x=\"{:.1}\" y=\"{y:.1}\" text-anchor=\"end\">{}</text><text x=\"{:.1}\" y=\"{y:.1}\">{}</text>", mid - 8.0, xml(look.left.trim()), mid + 8.0, xml(look.right.trim()), y = base + 37.0);
    }
    let _ = write!(o, "<text x=\"{:.1}\" y=\"{:.1}\" text-anchor=\"middle\">{}</text>", (x0 + x1) / 2.0, after - 5.0, xml(axis_title));

    let line = |o: &mut String, i: Interval, y: f64, color: &str, thick: f64| {
        let (l, h) = (place(i.lower), place(i.upper));
        if h < ax.d0 || l > ax.d1 {
            // Wholly outside the axis: an arrow at the edge says which way.
            let (x, d) = if h < ax.d0 { (x0, 6.0) } else { (x1, -6.0) };
            let _ = write!(o, "<path d=\"M{:.2} {:.1}L{x:.2} {y:.1}L{:.2} {:.1}\" fill=\"none\" stroke=\"{color}\"/>", x + d, y - 4.0, x + d, y + 4.0);
            return;
        }
        let (a, b) = (ax.at(l.max(ax.d0)), ax.at(h.min(ax.d1)));
        let _ = write!(o, "<line x1=\"{a:.2}\" y1=\"{y:.1}\" x2=\"{b:.2}\" y2=\"{y:.1}\" stroke=\"{color}\" stroke-width=\"{thick}\"/>");
        for (cut, x, d) in [(l < ax.d0 - 1e-9, a, 6.0), (h > ax.d1 + 1e-9, b, -6.0)] {
            if cut {
                let _ = write!(o, "<path d=\"M{:.2} {:.1}L{x:.2} {y:.1}L{:.2} {:.1}\" fill=\"none\" stroke=\"{color}\"/>", x + d, y - 4.0, x + d, y + 4.0);
            }
        }
    };
    let row_y = |i: usize| top + ROW * (i as f64 + 0.5);
    let most = studies.iter().map(|s| s.weight).fold(1e-12, f64::max);
    let diamond = |o: &mut String, name: &str, i: Interval, text: &str, y: f64, open: bool| {
        let _ = write!(o, "<g font-weight=\"bold\"><text x=\"{MARGIN}\" y=\"{:.1}\">{}</text>", y + 4.5, xml(&fit(name, label_w - 14.0)));
        if look.values {
            let _ = write!(o, "<text x=\"{value_x:.1}\" y=\"{:.1}\" text-anchor=\"end\">{text}</text>", y + 4.5);
        }
        o.push_str("</g>");
        let (l, m, h) = (place(i.lower), place(i.estimate), place(i.upper));
        let color = look.style.summary();
        if h < ax.d0 || l > ax.d1 {
            line(o, i, y, color, 2.0);
        } else {
            let c = |v: f64| ax.at(v.clamp(ax.d0, ax.d1));
            let fill = if open { "#fff" } else { color };
            let _ = write!(o, "<polygon points=\"{:.2},{y:.1} {:.2},{:.1} {:.2},{y:.1} {:.2},{:.1}\" fill=\"{fill}\" stroke=\"{color}\"/>", c(l), c(m), y - 7.0, c(h), c(m), y + 7.0);
        }
    };
    for (row, l) in lines.iter().enumerate() {
        let y = row_y(row);
        let i = match (l, groups) {
            (Line::Study(i), _) => *i,
            (Line::Heading(g), Some(all)) => {
                let _ = write!(o, "<text x=\"{MARGIN}\" y=\"{:.1}\" font-weight=\"bold\">{}</text>", y + 4.5, xml(&fit(&all.groups[*g].name, label_w - 14.0)));
                continue;
            }
            (Line::Summary(g), Some(all)) => {
                let g = &all.groups[*g];
                diamond(&mut o, &of_group(g), g.summary, &estimate_text(g.reported, decimals, bare), y, true);
                continue;
            }
            _ => continue,
        };
        let s = studies[i];
        let _ = write!(o, "<text x=\"{MARGIN}\" y=\"{:.1}\">{}</text>", y + 4.5, xml(&fit(&labels[i], label_w - 14.0)));
        line(&mut o, interval(s), y, "#000", 1.0);
        let at = place(s.effect.y);
        if at >= ax.d0 && at <= ax.d1 {
            let side = 4.0 + 9.0 * (s.weight / most).sqrt();
            let _ = write!(o, "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{side:.2}\" height=\"{side:.2}\" fill=\"{}\"/>", ax.at(at) - side / 2.0, y - side / 2.0, look.style.mark());
        }
        if look.weights {
            let _ = write!(o, "<text x=\"{weight_x:.1}\" y=\"{:.1}\" text-anchor=\"end\">{:.1}%</text>", y + 4.5, s.weight);
        }
        if look.values {
            let _ = write!(o, "<text x=\"{value_x:.1}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>", y + 4.5, texts[i]);
        }
    }
    let y = row_y(lines.len()) + 4.0;
    diamond(&mut o, model, a.summary, &summary_text, y, false);
    if let (Some(p), Some(t)) = (prediction, &predicted_text) {
        let y = y + ROW;
        let _ = write!(o, "<text x=\"{MARGIN}\" y=\"{:.1}\">{predicted}</text>", y + 4.5);
        line(&mut o, p, y, look.style.summary(), 3.0);
        if look.values {
            let _ = write!(o, "<text x=\"{value_x:.1}\" y=\"{:.1}\" text-anchor=\"end\">{t}</text>", y + 4.5);
        }
    }
    if look.heterogeneity {
        let _ = write!(o, "<text x=\"{MARGIN}\" y=\"{:.1}\" font-size=\"12\">{}</text>", height - if groups.is_some() { 28.0 } else { 10.0 }, spans(&format!("Heterogeneity: {}", heterogeneity_text(a))));
    }
    if let Some(g) = groups {
        let _ = write!(o, "<text x=\"{MARGIN}\" y=\"{:.1}\" font-size=\"12\">{}</text>", height - 10.0, spans(&format!("Differences between subgroups: {}", test_text(&g.between))));
    }
    o.push_str("</svg>");
    Plot { svg: o, alt }
}

/// "*Q*(2) = 6.10, *p* = .047", or an *F* with the Knapp-Hartung adjustment.
pub fn test_text(t: &Test) -> String {
    let n = num(t.statistic, 2, false);
    match t.df2 {
        Some(d) => format!("*F*({}, {}) = {n}, {}", short(t.df), short(d), p_words(t.p)),
        None => format!("*Q*({}) = {n}, {}", short(t.df), p_words(t.p)),
    }
}

/// "*Q*(9) = 23.10, *p* = .006, *I*² = 61.0%, τ² = 0.03".
pub fn heterogeneity_text(a: &Analysis) -> String {
    let h = &a.heterogeneity;
    let mut s = format!("*Q*({}) = {}, {}, *I*² = {}%", short(h.df), num(h.q, 2, false), p_words(h.p), num(h.i2, 1, false));
    if let Some(r) = &h.random {
        let _ = write!(s, ", τ² = {}", num(r.tau2.estimate, 3, false));
    }
    s
}

pub fn funnel(a: &Analysis, look: &FunnelLook) -> Plot {
    const W: f64 = 640.0;
    const H: f64 = 440.0;
    let scale = a.settings.scale;
    let ratio = scale.is_ratio();
    let contours = look.contours && scale.has_null();
    let points: Vec<(f64, f64)> = a.studies.iter().map(|s| (s.effect.y, s.effect.v.sqrt())).collect();
    let center = a.summary.estimate;
    let (y, v): (Vec<f64>, Vec<f64>) = a.studies.iter().map(|s| (s.effect.y, s.effect.v)).unzip();
    let added = if look.filled && y.len() > 2 { trim_fill(&y, &v, &a.settings, a.settings.method) } else { None };
    let open_points: Vec<(f64, f64)> = added.iter().flat_map(|t| &t.filled).map(|(e, v)| (*e, v.sqrt())).collect();
    let most = points.iter().map(|p| p.1).fold(0.0, f64::max);
    let ys = ticks(0.0, most * 1.02, 5);
    let ymax = ys[ys.len() - 1];
    let z = 1.959_963_984_540_054;
    let reach = points.iter().chain(&open_points).map(|p| p.0).chain([center - z * ymax, center + z * ymax]).chain(contours.then_some(0.0));
    let (lo, hi) = reach.fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(v), h.max(v)));
    let xs = if ratio { ratio_ticks(lo, hi) } else { ticks(lo, hi, 6) };
    let foot = if contours { 92.0 } else { 62.0 };
    let x = Axis { d0: xs[0], d1: xs[xs.len() - 1], p0: 74.0, p1: W - 20.0 };
    let y = Axis { d0: 0.0, d1: ymax, p0: 16.0, p1: H - foot };
    let title = if look.axis.trim().is_empty() { scale.funnel_title() } else { look.axis.trim() };
    let mut alt = format!(
        "{} of {} effect sizes ({title}) against their standard errors, centered on the summary estimate of {}. {} fall outside the 95% limits.",
        if contours { "Contour-enhanced funnel plot" } else { "Funnel plot" },
        points.len(),
        num(scale.reported(center), 2, scale.bare()),
        points.iter().filter(|(e, s)| (e - center).abs() > z * s).count()
    );
    if let Some(t) = &added {
        let _ = write!(alt, " Trim and fill added {} on the {}.", t.added, t.side);
    }
    let mut o = open(W, H, &alt);
    let (left, right, up, down) = (x.p0, x.p1, y.p0, y.p1);
    if contours {
        // From the outside in: p below .01, then .05, then .10, then not significant.
        let shades = match look.style {
            Style::Grey => ["#FFFFFF", "#E3E3E3", "#CFCFCF", "#B8B8B8"],
            Style::Color => ["#FFFFFF", "#EDEAFB", "#D9D1FB", "#C1B5F2"],
        };
        let _ = write!(o, "<rect x=\"{left}\" y=\"{up}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"{}\"/>", right - left, down - up, shades[0]);
        for (z, fill) in [(2.575_829_303_548_901, shades[1]), (z, shades[2]), (1.644_853_626_951_472_2, shades[3])] {
            // The band's edge meets the side of the plot before the bottom when it is wide.
            let side = |s: f64| {
                let edge = if s < 0.0 { x.d0 } else { x.d1 };
                let se = (edge / (s * z)).min(ymax);
                if se < ymax { format!("{:.2},{:.2} {:.2},{down:.2}", x.at(edge), y.at(se), x.at(edge)) } else { format!("{:.2},{down:.2}", x.at(s * z * ymax)) }
            };
            let right_side = side(1.0);
            let back: Vec<String> = side(-1.0).split(' ').rev().map(str::to_string).collect();
            let _ = write!(o, "<polygon points=\"{:.2},{up:.2} {right_side} {}\" fill=\"{fill}\"/>", x.at(0.0), back.join(" "));
        }
        let mut at = left;
        for (fill, words) in [(shades[3], "p ≥ .10"), (shades[2], ".05 ≤ p < .10"), (shades[1], ".01 ≤ p < .05"), (shades[0], "p < .01")] {
            let _ = write!(o, "<rect x=\"{at:.1}\" y=\"{:.1}\" width=\"14\" height=\"14\" fill=\"{fill}\" stroke=\"#000\" stroke-width=\"0.75\"/><text x=\"{:.1}\" y=\"{:.1}\">{}</text>", H - 24.0, at + 20.0, H - 12.5, spans(&italic_p(words)));
            at += 138.0;
        }
    }
    let _ = write!(o, "<g stroke=\"#000\"><line x1=\"{left}\" y1=\"{up}\" x2=\"{left}\" y2=\"{down}\"/><line x1=\"{left}\" y1=\"{down}\" x2=\"{right}\" y2=\"{down}\"/>");
    for v in &xs {
        let _ = write!(o, "<line x1=\"{p:.2}\" y1=\"{down}\" x2=\"{p:.2}\" y2=\"{}\"/>", down + 5.0, p = x.at(*v));
    }
    for v in &ys {
        let _ = write!(o, "<line x1=\"{}\" y1=\"{p:.2}\" x2=\"{left}\" y2=\"{p:.2}\"/>", left - 5.0, p = y.at(*v));
    }
    o.push_str("</g>");
    let (sx, sy) = (xs[1] - xs[0], ys[1] - ys[0]);
    for v in &xs {
        let t = if ratio { ratio_text(*v) } else { tick_text(*v, sx, false) };
        let _ = write!(o, "<text x=\"{:.2}\" y=\"{}\" text-anchor=\"middle\">{t}</text>", x.at(*v), down + 19.0);
    }
    for v in &ys {
        let _ = write!(o, "<text x=\"{}\" y=\"{:.2}\" text-anchor=\"end\">{}</text>", left - 9.0, y.at(*v) + 4.5, tick_text(*v, sy, false));
    }
    let _ = write!(o, "<text x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">{}</text>", (left + right) / 2.0, down + 42.0, xml(title));
    let _ = write!(o, "<text transform=\"translate(18 {:.1}) rotate(-90)\" text-anchor=\"middle\">Standard error</text>", (up + down) / 2.0);
    let c = look.style.summary();
    let _ = write!(
        o,
        "<g fill=\"none\" stroke=\"{c}\"><line x1=\"{m:.2}\" y1=\"{up}\" x2=\"{m:.2}\" y2=\"{down}\"/><polyline stroke-dasharray=\"5 4\" points=\"{:.2},{down} {m:.2},{up} {:.2},{down}\"/></g>",
        x.at(center - z * ymax),
        x.at(center + z * ymax),
        m = x.at(center)
    );
    for (e, s) in &points {
        let _ = write!(o, "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"4.5\" fill=\"{}\" stroke=\"#fff\" stroke-width=\"0.75\"/>", x.at(*e), y.at(*s), look.style.mark());
    }
    for (e, s) in &open_points {
        let _ = write!(o, "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"4.5\" fill=\"#fff\" stroke=\"{}\" stroke-width=\"1.25\"/>", x.at(*e), y.at(*s), look.style.mark());
    }
    o.push_str("</svg>");
    Plot { svg: o, alt }
}

/// The effect sizes against a number moderator, sized by weight, with the regression line.
pub fn bubble(a: &Analysis, look: &BubbleLook) -> Result<Plot> {
    const W: f64 = 640.0;
    const H: f64 = 440.0;
    let none = "A bubble plot needs a moderator in numbers in the meta-regression.";
    let r = a.regression.as_ref().ok_or(none)?;
    let m = look.moderator.as_ref().and_then(|id| r.lines.iter().find(|l| l.column == *id)).or(r.lines.first()).ok_or(none)?;
    let scale = a.settings.scale;
    let ratio = scale.is_ratio();
    let place = |v: f64| if ratio { v } else { scale.reported(v) };
    let (first, last) = m.x.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(*v), h.max(*v)));
    let xs = if m.x.iter().all(|v| v.fract() == 0.0) { whole_ticks(first, last, 6) } else { ticks(first, last, 6) };
    let line: Vec<(f64, Interval)> = (0..=60).map(|i| first + (last - first) * f64::from(i) / 60.0).map(|x| (x, m.at(x))).collect();
    let shown = |i: &Interval| if look.band { [i.lower, i.upper] } else { [i.estimate; 2] };
    let (lo, hi) = a.studies.iter().map(|s| s.effect.y).chain(line.iter().flat_map(|(_, i)| shown(i))).map(place).fold((f64::INFINITY, f64::NEG_INFINITY), |(l, h), v| (l.min(v), h.max(v)));
    let ys = if ratio { ratio_ticks(lo, hi) } else { ticks(lo, hi, 5) };
    let x = Axis { d0: xs[0], d1: xs[xs.len() - 1], p0: 74.0, p1: W - 20.0 };
    let y = Axis { d0: ys[0], d1: ys[ys.len() - 1], p0: H - 62.0, p1: 16.0 };
    let title = |own: &str, usual: &str| if own.trim().is_empty() { usual.to_string() } else { own.trim().to_string() };
    let (across, up) = (title(&look.across, &m.name), title(&look.up, scale.reported_title()));
    let ends = [&line[0], &line[60]].map(|(x, i)| format!("{} at {}", num(scale.reported(i.estimate), 2, scale.bare()), short(*x)));
    let alt = format!("Bubble plot of {} effect sizes ({up}) against {across}. The regression line runs from {} to {}.", a.studies.len(), ends[0], ends[1]);
    let mut o = open(W, H, &alt);
    let (left, right, down, top) = (x.p0, x.p1, y.p0, y.p1);
    let path = |pick: fn(&Interval) -> f64, back: bool| {
        let points = line.iter().map(|(v, i)| format!("{:.2},{:.2}", x.at(*v), y.at(place(pick(i)))));
        if back { points.rev().collect::<Vec<_>>().join(" ") } else { points.collect::<Vec<_>>().join(" ") }
    };
    if look.band {
        let fill = if look.style == Style::Grey { "#E3E3E3" } else { "#EDEAFB" };
        let _ = write!(o, "<polygon points=\"{} {}\" fill=\"{fill}\"/>", path(|i| i.lower, false), path(|i| i.upper, true));
    }
    let _ = write!(o, "<g stroke=\"#000\"><line x1=\"{left}\" y1=\"{top}\" x2=\"{left}\" y2=\"{down}\"/><line x1=\"{left}\" y1=\"{down}\" x2=\"{right}\" y2=\"{down}\"/>");
    for v in &xs {
        let _ = write!(o, "<line x1=\"{p:.2}\" y1=\"{down}\" x2=\"{p:.2}\" y2=\"{}\"/>", down + 5.0, p = x.at(*v));
    }
    for v in &ys {
        let _ = write!(o, "<line x1=\"{}\" y1=\"{p:.2}\" x2=\"{left}\" y2=\"{p:.2}\"/>", left - 5.0, p = y.at(*v));
    }
    o.push_str("</g>");
    for v in &xs {
        let _ = write!(o, "<text x=\"{:.2}\" y=\"{}\" text-anchor=\"middle\">{}</text>", x.at(*v), down + 19.0, tick_text(*v, xs[1] - xs[0], false));
    }
    for v in &ys {
        let t = if ratio { ratio_text(*v) } else { tick_text(*v, ys[1] - ys[0], scale.bare()) };
        let _ = write!(o, "<text x=\"{}\" y=\"{:.2}\" text-anchor=\"end\">{t}</text>", left - 9.0, y.at(*v) + 4.5);
    }
    let _ = write!(o, "<text x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">{}</text>", (left + right) / 2.0, down + 42.0, xml(&across));
    let _ = write!(o, "<text transform=\"translate(18 {:.1}) rotate(-90)\" text-anchor=\"middle\">{}</text>", (top + down) / 2.0, xml(&up));
    let most = a.studies.iter().map(|s| s.weight).fold(1e-12, f64::max);
    // The largest first, so that a small bubble is never hidden behind a large one.
    let mut order: Vec<usize> = (0..a.studies.len()).collect();
    order.sort_by(|i, j| a.studies[*j].weight.total_cmp(&a.studies[*i].weight));
    for i in order {
        let s = &a.studies[i];
        let _ = write!(o, "<circle cx=\"{:.2}\" cy=\"{:.2}\" r=\"{:.2}\" fill=\"{c}\" fill-opacity=\"0.45\" stroke=\"{c}\"/>", x.at(m.x[i]), y.at(place(s.effect.y)), 3.0 + 10.0 * (s.weight / most).sqrt(), c = look.style.mark());
    }
    let _ = write!(o, "<polyline points=\"{}\" fill=\"none\" stroke=\"{}\" stroke-width=\"2\"/></svg>", path(|i| i.estimate, false), look.style.summary());
    Ok(Plot { svg: o, alt })
}

/// A legend entry with its p in italics.
fn italic_p(words: &str) -> String {
    words.replace('p', "*p*")
}

impl Scale {
    /// Ratios are drawn on a log axis.
    pub fn is_ratio(self) -> bool {
        matches!(self, Scale::LogOddsRatio | Scale::LogRiskRatio)
    }

    /// Whether 0 on the combined scale means no effect. A single proportion or mean has no such value.
    pub fn has_null(self) -> bool {
        !matches!(self, Scale::LogitProportion | Scale::Proportion | Scale::Mean)
    }

    /// Reported values that can't pass 1, written without the zero before the point.
    pub fn bare(self) -> bool {
        matches!(self, Scale::FisherZ | Scale::LogitProportion | Scale::Proportion | Scale::RiskDifference)
    }

    /// The short name in table and plot headings.
    pub fn symbol(self) -> &'static str {
        match self {
            Scale::HedgesG => "g",
            Scale::CohenD => "d",
            Scale::MeanDifference => "MD",
            Scale::FisherZ => "r",
            Scale::LogOddsRatio => "OR",
            Scale::LogRiskRatio => "RR",
            Scale::RiskDifference => "RD",
            Scale::LogitProportion | Scale::Proportion => "Proportion",
            Scale::Mean => "Mean",
            Scale::Given => "Effect",
        }
    }

    pub fn reported_title(self) -> &'static str {
        self.reported_name().unwrap_or(self.name())
    }

    /// Funnel plots are drawn on the scale the studies are combined on, where the limits are straight lines.
    fn funnel_title(self) -> &'static str {
        if self.is_ratio() { self.reported_title() } else { self.name() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::analysis::{analyze, Settings};
    use crate::project::{Measure, Project};

    fn analysis(measure: Measure, scale: Scale, cols: [&str; 4], rows: &[[&str; 4]]) -> Analysis {
        let mut p = Project::new("T", measure);
        for (i, r) in rows.iter().enumerate() {
            for (c, t) in cols.iter().zip(r) {
                p.set_cell(i as u64 + 1, c, t).unwrap();
            }
        }
        analyze(&p, &Settings::new(scale)).unwrap()
    }

    fn correlations() -> Analysis {
        analysis(Measure::Correlation, Scale::FisherZ, ["study", "r", "n", "outcome"], &[["B <1>", ".3", "50", "x"], ["A", ".5", "160", "y"], ["C", "-.1", "40", "x"]])
    }

    #[test]
    fn axes_have_round_marks_that_cover_the_values() {
        assert_eq!(ticks(-0.31, 0.78, 5), [-0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0]);
        assert_eq!(ticks(2006.0, 2020.0, 6), [2005.0, 2007.5, 2010.0, 2012.5, 2015.0, 2017.5, 2020.0]);
        assert_eq!(whole_ticks(2006.0, 2020.0, 6), [2005.0, 2010.0, 2015.0, 2020.0]);
        assert_eq!(whole_ticks(2018.0, 2020.0, 6), [2018.0, 2019.0, 2020.0]);
        let r: Vec<String> = ratio_ticks(0.3f64.ln(), 4f64.ln()).iter().map(|v| ratio_text(*v)).collect();
        assert_eq!(r, ["0.2", "0.5", "1", "2", "5"]);
        for (lo, hi) in [(-9.0, 9.0), (0.0, 0.0), (0.1, 0.11), (-40.0, 40.0), (30.0, 31.0), (-31.0, -30.0)] {
            for t in [ticks(lo, hi, 5), ratio_ticks(lo, hi)] {
                assert!(t.len() >= 2 && t.len() <= 9 && t.windows(2).all(|w| w[0] < w[1]), "{lo} {hi} {t:?}");
            }
        }
        let wide = ratio_ticks(-9.0, 9.0);
        assert!(wide[0] <= -9.0 && wide[wide.len() - 1] >= 9.0, "{wide:?}");
    }

    #[test]
    fn a_forest_plot_shows_what_was_asked_for() {
        let a = correlations();
        let p = forest(&a, &ForestLook::default());
        assert!(p.svg.contains("B &lt;1&gt;") && p.svg.contains("r [95% CI]") && p.svg.contains("prediction interval") && p.svg.contains("Weight"));
        assert!(p.svg.contains(".30 [.02, .53]"), "{}", p.svg);
        let look = ForestLook { order: Order::Name, weights: false, prediction: false, outcomes: true, left: "Lower".into(), min: Some(-0.2), max: Some(0.4), ..Default::default() };
        let p = forest(&a, &look).svg;
        assert!(!p.contains("Weight") && !p.contains("prediction") && p.contains("Lower"));
        assert!(p.find("A: y").unwrap() < p.find("B &lt;1&gt;: x").unwrap());
        // Intervals that pass the chosen ends are cut with an arrow, inside the axis.
        assert!(p.contains("<path"));
        assert!(!p.contains("NaN") && !p.contains("inf"));
    }

    #[test]
    fn plots_of_ratios_and_proportions_draw() {
        let or = analysis(Measure::TwoByTwo, Scale::LogOddsRatio, ["events1", "n1", "events2", "n2"], &[["5", "50", "12", "50"], ["0", "20", "3", "25"], ["9", "80", "10", "75"]]);
        let pr = analysis(Measure::Proportion, Scale::LogitProportion, ["study", "events", "n", "notes"], &[["A", "5", "50", ""], ["B", "0", "20", ""]]);
        for a in [&or, &pr, &correlations()] {
            for style in [Style::Grey, Style::Color] {
                for svg in [forest(a, &ForestLook { style, ..Default::default() }).svg, funnel(a, &FunnelLook { style, contours: true, filled: true, axis: String::new() }).svg] {
                    assert!(!svg.contains("NaN") && !svg.contains("inf"), "{svg}");
                    crate::render::png(&svg).unwrap();
                }
            }
        }
        assert!(funnel(&or, &FunnelLook { contours: true, ..Default::default() }).svg.contains("polygon"));
        // A proportion has no value that means no effect, so there is nothing to test against.
        assert!(!funnel(&pr, &FunnelLook { contours: true, ..Default::default() }).svg.contains("polygon"));
    }
}
