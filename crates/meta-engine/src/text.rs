//! Numbers as APA style writes them, and text with italics.

/// A number with a true minus sign. `bare` leaves out the zero before the decimal point, for values that can't pass 1.
pub fn num(v: f64, decimals: usize, bare: bool) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    let s = format!("{:.decimals$}", v.abs());
    let zero = s.chars().all(|c| c == '0' || c == '.');
    let s = if bare { s.strip_prefix('0').filter(|r| r.starts_with('.')).map(str::to_string).unwrap_or(s) } else { s };
    if v < 0.0 && !zero {
        format!("−{s}")
    } else {
        s
    }
}

/// A p value in a table: three decimals, or "< .001".
pub fn p_cell(p: f64) -> String {
    if p < 0.001 {
        "< .001".into()
    } else {
        num(p, 3, true)
    }
}

/// A p value in a sentence: "*p* = .012" or "*p* < .001".
pub fn p_words(p: f64) -> String {
    if p < 0.001 {
        "*p* < .001".into()
    } else {
        format!("*p* = {}", num(p, 3, true))
    }
}

/// Degrees of freedom, or a confidence level in percent: whole when it is whole.
pub fn short(v: f64) -> String {
    let s = format!("{v:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// Splits text marked with `*italics*` into pieces and whether each is italic. An asterisk without a partner stays.
pub fn runs(text: &str) -> Vec<(&str, bool)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(a) = rest.find('*') {
        let Some(b) = rest[a + 1..].find('*').filter(|b| *b > 0) else { break };
        out.push((&rest[..a], false));
        out.push((&rest[a + 1..a + 1 + b], true));
        rest = &rest[a + b + 2..];
    }
    out.push((rest, false));
    out.retain(|(t, _)| !t.is_empty());
    out
}

pub fn xml(s: &str) -> String {
    // Control characters can't be written in XML at all.
    let s: String = s.chars().filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).collect();
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_follow_apa_style() {
        assert_eq!(num(-0.456, 2, true), "−.46");
        assert_eq!(num(-0.001, 2, false), "0.00");
        assert_eq!(num(1.0, 2, true), "1.00");
        assert_eq!((p_cell(0.0004), p_words(0.0312)), ("< .001".into(), "*p* = .031".into()));
        assert_eq!((short(95.0), short(97.5)), ("95".into(), "97.5".into()));
    }

    #[test]
    fn italics_are_split_out() {
        assert_eq!(runs("*k* = 5, 2 * 3"), [("k", true), (" = 5, 2 * 3", false)]);
        assert_eq!(xml("a\u{1}<b>"), "a&lt;b&gt;");
    }
}
