//! Hand-off files (`.pmetax`): how another program, such as PrismStatistics, opens Prism Meta with data already in it.
//!
//! The other program writes the file and starts `prism-meta <file>`. Prism Meta makes a new, unsaved project from it and
//! never changes the file. Described in docs/file-formats.md.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::files::check_header;
use crate::project::{Kind, Measure, Project};
use crate::Result;

const SPARE_ROWS: usize = 10;

#[derive(Deserialize)]
struct Handoff {
    /// The program that made the file, as people know it.
    from: String,
    title: String,
    measure: Measure,
    #[serde(default)]
    moderators: Vec<Moderator>,
    rows: Vec<BTreeMap<String, Cell>>,
}

#[derive(Deserialize)]
struct Moderator {
    /// The key its codes have in each row.
    key: String,
    name: String,
    kind: Kind,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Cell {
    Text(String),
    Number(serde_json::Number),
    Empty(()),
}

/// The new project, and the name of the program it came from.
pub fn from_bytes(bytes: &[u8]) -> Result<(Project, String)> {
    check_header(bytes, "prism-meta-handoff", 2, "Prism Meta hand-off file")?;
    let h: Handoff = serde_json::from_slice(bytes).map_err(|e| format!("The hand-off file can't be read: {e}"))?;
    let mut p = Project::new(&h.title, h.measure);
    // Row keys are column ids for the standard columns, and the file's own keys for its moderators.
    let mut ids: BTreeMap<String, String> = p.columns.iter().map(|c| (c.id.clone(), c.id.clone())).collect();
    for m in &h.moderators {
        let before: Vec<String> = p.columns.iter().map(|c| c.id.clone()).collect();
        p.add_moderator(&m.name, m.kind)?;
        let id = p.columns.iter().map(|c| c.id.clone()).find(|id| !before.contains(id)).expect("a column was just added");
        if ids.insert(m.key.clone(), id).is_some() {
            return Err(format!("The hand-off file uses the key {} twice.", m.key));
        }
    }
    // A statistic that a new project doesn't start with gets its column when a row uses it.
    for (id, _) in p.more_statistics() {
        if h.rows.iter().any(|r| r.contains_key(id)) {
            p.add_statistic(id)?;
            if ids.insert(id.into(), id.into()).is_some() {
                return Err(format!("The hand-off file uses the key {id} twice."));
            }
        }
    }
    p.rows.clear();
    // Empty rows below them, as in a new project, so that a study can be typed at once.
    p.add_rows(h.rows.len() + SPARE_ROWS);
    for (i, cells) in h.rows.iter().enumerate() {
        let row = p.rows[i].id;
        for (key, cell) in cells {
            let col = ids.get(key).ok_or_else(|| format!("The hand-off file has values for {key}, which isn't one of its columns."))?;
            match cell {
                Cell::Text(t) => p.set_cell(row, col, t)?,
                Cell::Number(n) => p.set_cell(row, col, &n.to_string())?,
                Cell::Empty(()) => {}
            }
        }
    }
    Ok((p, h.from))
}

pub fn open(path: &Path) -> Result<(Project, String)> {
    from_bytes(&std::fs::read(path).map_err(|e| format!("The hand-off file couldn't be read: {e}"))?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_documented_example_opens() {
        let (p, from) = from_bytes(include_bytes!("../../../docs/examples/handoff.pmetax")).unwrap();
        assert_eq!(from, "PrismStatistics");
        assert_eq!(p.rows.len(), 4 + SPARE_ROWS);
        assert!(p.rows[4..].iter().all(|r| r.cells.is_empty()));
        // The last study reports t, which gets a column of its own.
        assert_eq!(p.rows[3].cells["t"], "3.1");
        assert_eq!(p.rows[0].cells["r"], "0.42");
        assert_eq!(p.rows[1].cells["mod1"], "Survey");
        assert!(!p.rows[2].cells.contains_key("mod1"));
        p.check().unwrap();
    }

    #[test]
    fn values_without_a_column_are_reported_not_dropped() {
        let bad = br#"{"format":"prism-meta-handoff","version":1,"from":"X","title":"T","measure":"correlation","rows":[{"rr":0.4}]}"#;
        assert!(from_bytes(bad).unwrap_err().contains("rr"));
    }
}
