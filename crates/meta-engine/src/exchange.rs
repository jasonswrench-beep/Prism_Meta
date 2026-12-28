//! Studies from Prism Reference Manager, read from its exchange file ("Exchange file for Prism research tools").
//!
//! The file is JSON whose `manifest.format` is `prism-family-exchange`; docs/exchange-format.md in Prism Reference
//! Manager describes it. Each source the person picks becomes a study, and the project keeps what the study cites, with
//! the source's id in its library, so that a later import recognizes it. Nothing is sent back.

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::project::Project;
use crate::Result;

/// What a study in the table cites.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Citation {
    /// The study's name, as in the table's Study column. Every row with that name is linked.
    pub study: String,
    /// The library the source is in, and the source's id there.
    pub library: String,
    pub id: String,
    #[serde(default)]
    pub citekey: String,
    /// The source's bibliographic data as CSL JSON, without its abstract.
    pub csl: Map<String, Value>,
}

#[derive(Deserialize)]
struct File {
    manifest: Manifest,
    #[serde(default)]
    sources: Vec<Source>,
}

#[derive(Deserialize)]
struct Manifest {
    format: String,
    version: String,
    #[serde(default)]
    producer: String,
    #[serde(default)]
    library_id: String,
    #[serde(default)]
    project: Named,
}

#[derive(Default, Deserialize)]
struct Named {
    #[serde(default)]
    title: String,
}

#[derive(Deserialize)]
struct Source {
    id: String,
    #[serde(default)]
    citekey: String,
    /// `included`, `candidate` or `undecided`; empty when the file doesn't say.
    #[serde(default)]
    inclusion: String,
    csl: Map<String, Value>,
}

/// How a source stands to the study table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Standing {
    /// Not in the table: it gets a row.
    New,
    /// A study with this name is in the table without a citation: it gets linked.
    SameName,
    /// Already linked: its citation is brought up to date.
    Linked,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Found {
    pub citation: Citation,
    pub inclusion: String,
    pub standing: Standing,
    /// The citation in plain words.
    pub about: String,
}

/// An exchange file, matched with the project it would be added to.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Exchange {
    /// The title of the project it was exported from.
    pub title: String,
    pub sources: Vec<Found>,
}

fn text<'a>(csl: &'a Map<String, Value>, key: &str) -> &'a str {
    csl.get(key).and_then(Value::as_str).unwrap_or("").trim()
}

/// The authors' family names, or a group's whole name.
fn authors(csl: &Map<String, Value>) -> Vec<String> {
    let name = |a: &Value| {
        let part = |k: &str| a.get(k).and_then(Value::as_str).unwrap_or("").trim();
        let family = format!("{} {}", part("non-dropping-particle"), part("family"));
        let names = [family.trim(), part("literal"), part("given")];
        names.iter().find(|n| !n.is_empty()).map(|n| n.to_string())
    };
    csl.get("author").and_then(Value::as_array).map(|a| a.iter().filter_map(name).collect()).unwrap_or_default()
}

/// The year of publication. CSL allows it as a number or as text.
fn year(csl: &Map<String, Value>) -> Option<String> {
    match csl.get("issued")?.get("date-parts")?.get(0)?.get(0)? {
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()),
        _ => None,
    }
}

/// Who and when, as in a forest plot: `Hernandez & Li (2021)`. `letter` tells apart works that would share a name.
fn name(csl: &Map<String, Value>, letter: Option<char>) -> String {
    let who = match authors(csl).as_slice() {
        [] => {
            let t = text(csl, "title");
            let short: Vec<&str> = t.split_whitespace().take(5).collect();
            let more = if t.split_whitespace().count() > 5 { "…" } else { "" };
            if short.is_empty() { "Untitled source".to_string() } else { short.join(" ") + more }
        }
        [a] => a.clone(),
        [a, b] => format!("{a} & {b}"),
        [a, ..] => format!("{a} et al."),
    };
    let letter = letter.map(String::from).unwrap_or_default();
    match year(csl) {
        Some(y) => format!("{who} ({y}{letter})"),
        None if letter.is_empty() => format!("{who} (n.d.)"),
        None => format!("{who} (n.d.-{letter})"),
    }
}

impl Citation {
    /// The authors, year, title and where it appeared, for the person to recognize the work by. It isn't a reference in
    /// any style: Prism Reference Manager makes those.
    pub fn about(&self) -> String {
        let c = &self.csl;
        let year = year(c).unwrap_or_default();
        let parts = [authors(c).join(", "), year, text(c, "title").into(), text(c, "container-title").into(), text(c, "DOI").into()];
        let mut line = String::new();
        for part in parts.iter().filter(|p| !p.is_empty()) {
            if !line.is_empty() {
                // A title that ends a sentence itself ("at work?") gets no full stop after it.
                line.push_str(if line.trim_end_matches(['"', '”', '\'', '’']).ends_with(['.', '?', '!', '…']) { " " } else { ". " });
            }
            line.push_str(part);
        }
        line
    }

    /// Whether a new name for a study still names this work, so that a corrected spelling keeps the link and another
    /// study typed or pasted over it doesn't take it.
    pub(crate) fn fits(&self, study: &str) -> bool {
        let study = study.to_lowercase();
        let has = |t: Option<String>| t.is_some_and(|t| study.contains(&t.to_lowercase()));
        has(authors(&self.csl).into_iter().next()) && has(year(&self.csl))
    }
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Reads an exchange file, told by its contents and not its name, and finds its sources in the table.
pub fn from_bytes(p: &Project, bytes: &[u8]) -> Result<Exchange> {
    const WRONG: &str = "This isn't an exchange file from Prism Reference Manager. In that program, open Notes and choose “Exchange file for Prism research tools”.";
    #[derive(Deserialize)]
    struct Head {
        manifest: Manifest,
    }
    let head: Head = serde_json::from_slice(bytes).map_err(|_| WRONG)?;
    if head.manifest.format != "prism-family-exchange" {
        return Err(WRONG.into());
    }
    if head.manifest.version.split('.').next() != Some("1") {
        let from = if head.manifest.producer.is_empty() { "a newer program" } else { &head.manifest.producer };
        return Err(format!("This exchange file has version {} and was made by {from}. This Prism Meta reads version 1. Update Prism Meta to import it.", head.manifest.version));
    }
    let File { manifest, sources } = serde_json::from_slice(bytes).map_err(|e| format!("The exchange file is damaged and can't be read: {e}"))?;
    let library = manifest.library_id;
    let mut ids = HashSet::new();
    let sources: Vec<Source> = sources.into_iter().filter(|s| ids.insert(s.id.clone())).collect();

    // Letters follow the titles' order, over the whole file, so a study's name doesn't depend on which others are picked.
    let mut alike: BTreeMap<String, Vec<(String, &str)>> = BTreeMap::new();
    for s in &sources {
        alike.entry(name(&s.csl, None).to_lowercase()).or_default().push((text(&s.csl, "title").to_lowercase(), &s.id));
    }
    alike.values_mut().for_each(|v| v.sort());

    let in_table: HashSet<String> = p.rows.iter().filter_map(|r| r.cells.get("study")).map(|s| s.to_lowercase()).collect();
    let linked = |s: &Source| p.citations.iter().find(|c| c.library == library && c.id == s.id && in_table.contains(&c.study.to_lowercase()));
    let mut taken: HashSet<String> = p.citations.iter().map(|c| c.study.to_lowercase()).collect();
    let mut found = Vec::new();
    for s in &sources {
        let (study, standing) = if let Some(c) = linked(s) {
            (c.study.clone(), Standing::Linked)
        } else {
            let plain = name(&s.csl, None);
            let group = &alike[&plain.to_lowercase()];
            let mut study = plain;
            let mut letters = 'a'..='z';
            if group.len() > 1 {
                let at = group.iter().position(|(_, id)| *id == s.id).unwrap_or(0);
                study = name(&s.csl, letters.nth(at));
            }
            while taken.contains(&study.to_lowercase()) {
                // Past z, the source's id tells it apart.
                study = letters.next().map_or_else(|| format!("{} {}", name(&s.csl, None), s.id), |l| name(&s.csl, Some(l)));
            }
            let standing = if in_table.contains(&study.to_lowercase()) { Standing::SameName } else { Standing::New };
            (study, standing)
        };
        taken.insert(study.to_lowercase());
        let mut csl = s.csl.clone();
        csl.remove("abstract");
        let citation = Citation { study, library: library.clone(), id: s.id.clone(), citekey: s.citekey.clone(), csl };
        found.push(Found { about: citation.about(), citation, inclusion: s.inclusion.clone(), standing });
    }
    Ok(Exchange { title: manifest.project.title, sources: found })
}

pub fn open(p: &Project, path: &Path) -> Result<Exchange> {
    from_bytes(p, &std::fs::read(path).map_err(|e| format!("The exchange file couldn't be read: {e}"))?)
}

/// Links the chosen sources to the table, with a row below the last filled one for each that isn't in it yet.
pub fn add(p: &mut Project, x: &Exchange, ids: &[String]) -> Result<()> {
    let chosen: Vec<&Found> = x.sources.iter().filter(|f| ids.contains(&f.citation.id)).collect();
    if chosen.is_empty() {
        return Err("Choose at least one study to import.".into());
    }
    let new: Vec<&&Found> = chosen.iter().filter(|f| f.standing == Standing::New).collect();
    let start = p.rows.iter().rposition(|r| !r.cells.is_empty()).map_or(0, |i| i + 1);
    p.add_rows((start + new.len()).saturating_sub(p.rows.len()));
    for (i, f) in new.iter().enumerate() {
        let row = p.rows[start + i].id;
        p.set_cell(row, "study", &f.citation.study)?;
    }
    for f in chosen {
        let c = &f.citation;
        p.citations.retain(|o| !(same(&o.study, &c.study) || o.library == c.library && o.id == c.id));
        p.citations.push(c.clone());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Measure;
    use serde_json::json;

    fn source(id: &str, title: &str, authors: &[&str], year: Value) -> Value {
        let authors: Vec<Value> = authors.iter().map(|a| json!({ "family": a, "given": "X" })).collect();
        json!({ "id": id, "citekey": id, "inclusion": "included", "csl": { "id": id, "type": "article-journal", "title": title, "author": authors, "abstract": "Long.", "issued": { "date-parts": [[year]] } } })
    }

    fn file(sources: Vec<Value>) -> Vec<u8> {
        json!({ "manifest": { "format": "prism-family-exchange", "version": "1.1", "producer": "Prism Reference Manager", "library_id": "L", "project": { "id": "P", "title": "Buses" }, "later": 1 }, "sources": sources, "excerpts": [] }).to_string().into_bytes()
    }

    fn studies(p: &Project) -> Vec<&str> {
        p.rows.iter().filter_map(|r| r.cells.get("study")).map(String::as_str).collect()
    }

    fn all(x: &Exchange) -> Vec<String> {
        x.sources.iter().map(|f| f.citation.id.clone()).collect()
    }

    #[test]
    fn studies_are_named_by_authors_and_year() {
        let p = Project::new("T", Measure::Correlation);
        let mut no_author = source("5", "What the riders of late buses say", &[], json!(2020));
        no_author["csl"]["issued"] = json!({ "raw": "in press" });
        let mut group = source("6", "Survey", &[], json!("2022"));
        group["csl"]["author"] = json!([{ "literal": "Transit Authority" }]);
        let mut particle = source("7", "P", &["Berg"], json!(2001));
        particle["csl"]["author"][0]["non-dropping-particle"] = json!("van den");
        let x = from_bytes(&p, &file(vec![source("1", "Waiting", &["Okafor"], json!(2019)), source("2", "B", &["Hernandez", "Li"], json!(2021)), source("3", "C", &["A", "B", "C"], json!(1999)), no_author, group, particle])).unwrap();
        let names: Vec<&str> = x.sources.iter().map(|f| f.citation.study.as_str()).collect();
        assert_eq!(names, ["Okafor (2019)", "Hernandez & Li (2021)", "A et al. (1999)", "What the riders of late… (n.d.)", "Transit Authority (2022)", "van den Berg (2001)"]);
        assert_eq!((x.title.as_str(), x.sources[0].about.as_str()), ("Buses", "Okafor. 2019. Waiting"));
        assert!(!x.sources[0].citation.csl.contains_key("abstract"));
    }

    #[test]
    fn a_title_that_ends_a_sentence_gets_no_second_full_stop() {
        let about = |title: &str| {
            let mut s = source("1", title, &["Okafor"], json!(2019));
            s["csl"]["container-title"] = json!("Journal");
            from_bytes(&Project::new("T", Measure::Correlation), &file(vec![s])).unwrap().sources[0].about.clone()
        };
        assert_eq!(about("Who waits at work?"), "Okafor. 2019. Who waits at work? Journal");
        assert_eq!(about("“Who waits?”"), "Okafor. 2019. “Who waits?” Journal");
        assert_eq!(about("Waiting"), "Okafor. 2019. Waiting. Journal");
    }

    #[test]
    fn works_that_would_share_a_name_get_letters() {
        let mut p = Project::new("T", Measure::Correlation);
        let bytes = file(vec![source("1", "Zebra", &["Li"], json!(2020)), source("2", "Apple", &["Li"], json!(2020))]);
        let x = from_bytes(&p, &bytes).unwrap();
        assert_eq!((x.sources[0].citation.study.as_str(), x.sources[1].citation.study.as_str()), ("Li (2020b)", "Li (2020a)"));
        add(&mut p, &x, &["1".into()]).unwrap();
        // Another file's work by the same people in that year doesn't take a linked study's name.
        let other = from_bytes(&p, &file(vec![source("8", "Aa", &["Li"], json!(2020)), source("9", "Bb", &["Li"], json!(2020))])).unwrap();
        assert_eq!((other.sources[0].citation.study.as_str(), other.sources[1].citation.study.as_str()), ("Li (2020a)", "Li (2020c)"));
    }

    #[test]
    fn importing_again_adds_only_what_is_missing() {
        let mut p = Project::new("T", Measure::Correlation);
        p.set_cell(1, "study", "okafor (2019)").unwrap();
        let two = vec![source("1", "Waiting", &["Okafor"], json!(2019)), source("2", "B", &["Hernandez", "Li"], json!(2021))];
        let x = from_bytes(&p, &file(two.clone())).unwrap();
        assert_eq!((x.sources[0].standing, x.sources[1].standing), (Standing::SameName, Standing::New));
        add(&mut p, &x, &all(&x)).unwrap();
        assert_eq!(studies(&p), ["okafor (2019)", "Hernandez & Li (2021)"]);
        assert_eq!((p.rows.len(), p.citations.len()), (10, 2));
        p.check().unwrap();

        // A corrected name keeps its link, and the source's newer details replace the older ones.
        p.set_cell(2, "study", "Hernandez, 2021").unwrap();
        let mut newer = two;
        newer[1]["csl"]["title"] = json!("Bus reliability");
        let x = from_bytes(&p, &file(newer)).unwrap();
        assert_eq!((x.sources[1].standing, x.sources[1].citation.study.as_str()), (Standing::Linked, "Hernandez, 2021"));
        add(&mut p, &x, &all(&x)).unwrap();
        assert_eq!((studies(&p).len(), p.citations.len(), p.citations[1].csl["title"].as_str()), (2, 2, Some("Bus reliability")));

        // Another study in its place doesn't take the link, and the source can then be added again.
        p.set_cell(2, "study", "Novak (2018)").unwrap();
        let x = from_bytes(&p, &file(vec![source("2", "B", &["Hernandez", "Li"], json!(2021))])).unwrap();
        assert_eq!(x.sources[0].standing, Standing::New);
        add(&mut p, &x, &all(&x)).unwrap();
        assert_eq!((studies(&p), p.citations.len()), (vec!["okafor (2019)", "Novak (2018)", "Hernandez & Li (2021)"], 2));
        assert!(add(&mut p, &x, &[]).is_err());
    }

    #[test]
    fn other_files_and_newer_versions_are_refused() {
        let p = Project::new("T", Measure::Correlation);
        for b in [&b"{}"[..], b"[1]", br#"{"manifest":{"format":"x","version":"1.0"}}"#] {
            assert!(from_bytes(&p, b).unwrap_err().contains("isn't an exchange file"));
        }
        let e = from_bytes(&p, br#"{"manifest":{"format":"prism-family-exchange","version":"2.0","producer":"Prism Reference Manager"},"sources":5}"#).unwrap_err();
        assert!(e.contains("2.0") && e.contains("Prism Reference Manager"), "{e}");
    }
}
