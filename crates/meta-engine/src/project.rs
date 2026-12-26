//! A project: one table of effect sizes, a row for each effect.
//!
//! Cells keep the text exactly as it was entered (`.45` stays `.45`), so every number can be traced to its source. The
//! engine reads numbers from that text when it needs them.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::analysis::Settings;
use crate::effect::Scale;
use crate::exchange::Citation;
use crate::plots::{BubbleLook, ForestLook, FunnelLook};
use crate::Result;

/// What each row's statistics are, which decides the project's starting columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Measure {
    /// A correlation and its sample size.
    Correlation,
    /// Two groups' means, standard deviations and sizes, for a standardized or raw mean difference.
    MeanDifference,
    /// Two groups' events and totals, for an odds ratio, risk ratio or risk difference.
    TwoByTwo,
    /// One group's events and total.
    Proportion,
    /// One group's mean, standard deviation and size.
    Mean,
    /// An effect size already worked out, with its standard error.
    Computed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Text,
    Number,
}

/// What a column is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Which study and which outcome the row is about.
    Label,
    /// A number the effect size is worked out from.
    Statistic,
    /// A coded study characteristic.
    Moderator,
    /// Where the numbers came from, and notes.
    Record,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Column {
    pub id: String,
    pub name: String,
    pub kind: Kind,
    pub role: Role,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Row {
    pub id: u64,
    /// Column id to the text entered. An empty cell isn't stored.
    #[serde(default)]
    pub cells: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Project {
    pub title: String,
    pub measure: Measure,
    pub columns: Vec<Column>,
    pub rows: Vec<Row>,
    #[serde(default)]
    pub analyses: Vec<SavedAnalysis>,
    /// The report, piece by piece.
    #[serde(default)]
    pub report: Vec<Piece>,
    /// What the studies imported from Prism Reference Manager cite.
    #[serde(default)]
    pub citations: Vec<Citation>,
}

/// An analysis's settings and how its plots look. Its results are worked out again each time, so they always fit the
/// study table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SavedAnalysis {
    pub id: u32,
    pub name: String,
    pub settings: Settings,
    #[serde(default)]
    pub forest: ForestLook,
    #[serde(default)]
    pub funnel: FunnelLook,
    #[serde(default)]
    pub bubble: BubbleLook,
}

/// A piece of the report: the person's own words, or part of an analysis.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Piece {
    Words { piece: Words, text: String },
    Part { piece: Part, analysis: u32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Words {
    Heading,
    Text,
}

/// Something an analysis shows, which can be saved to a file or put in the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Part {
    Paragraph,
    Summary,
    Studies,
    Forest,
    Funnel,
    Subgroups,
    Regression,
    Bubble,
    Bias,
    LeaveOneOut,
    Influence,
}

impl Piece {
    pub fn analysis(&self) -> Option<u32> {
        match self {
            Piece::Words { .. } => None,
            Piece::Part { analysis, .. } => Some(*analysis),
        }
    }
}

fn column(id: &str, name: &str, kind: Kind, role: Role) -> Column {
    Column { id: id.into(), name: name.into(), kind, role }
}

/// A statistic a study can report: its column's id and name.
pub type Statistic = (&'static str, &'static str);

fn statistic(s: &Statistic) -> Column {
    column(s.0, s.1, if s.0 == "direction" { Kind::Text } else { Kind::Number }, Role::Statistic)
}

impl Measure {
    /// The statistics a project of this kind can have: first the usual ones, then those that can be added for studies
    /// that report something else.
    pub fn statistics(self) -> &'static [Statistic] {
        match self {
            Measure::Correlation => &[
                ("r", "r"),
                ("n", "N"),
                ("t", "t"),
                ("p", "p (two-tailed)"),
                ("b", "b"),
                ("se_b", "SE of b"),
                ("predictors", "Predictors in the model"),
                ("direction", "Direction (+ or −)"),
            ],
            Measure::MeanDifference => &[
                ("mean1", "Mean 1"),
                ("sd1", "SD 1"),
                ("n1", "n 1"),
                ("mean2", "Mean 2"),
                ("sd2", "SD 2"),
                ("n2", "n 2"),
                ("d", "Cohen's d"),
                ("t", "t"),
                ("f", "F (two groups)"),
                ("p", "p (two-tailed)"),
                ("direction", "Direction (+ or −)"),
                ("mean_pre", "Mean before"),
                ("sd_pre", "SD before"),
                ("mean_post", "Mean after"),
                ("n_pairs", "n (before and after)"),
                ("r_pairs", "r (before with after)"),
            ],
            Measure::TwoByTwo => &[("events1", "Events 1"), ("n1", "Total 1"), ("events2", "Events 2"), ("n2", "Total 2"), ("prop1", "Proportion 1"), ("prop2", "Proportion 2")],
            Measure::Proportion => &[("events", "Events"), ("n", "Total"), ("prop", "Proportion")],
            Measure::Mean => &[("mean", "Mean"), ("sd", "SD"), ("n", "n")],
            Measure::Computed => &[("effect", "Effect size"), ("se", "Standard error")],
        }
    }

    /// How many of its statistics a new project starts with.
    fn usual(self) -> usize {
        match self {
            Measure::Correlation | Measure::Proportion | Measure::Computed => 2,
            Measure::Mean => 3,
            Measure::TwoByTwo => 4,
            Measure::MeanDifference => 6,
        }
    }
}

/// A number as people type it in a table: `.45`, `-0.3`, `1,204`, or with the true minus sign.
pub fn parse_number(text: &str) -> Option<f64> {
    let t = text.trim().replace('\u{2212}', "-");
    let t = if t.contains(',') { without_thousands(&t)? } else { t };
    // Rust also reads "inf" and "nan", which are never data here.
    if !t.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | '-' | '+' | 'e' | 'E')) {
        return None;
    }
    t.parse::<f64>().ok().filter(|x| x.is_finite())
}

/// Drops commas only where they group thousands, so a decimal comma (`0,45`) is refused instead of read as 45.
fn without_thousands(t: &str) -> Option<String> {
    let (whole, rest) = match t.find('.') {
        Some(i) => t.split_at(i),
        None => (t, ""),
    };
    let digits = whole.trim_start_matches(['-', '+']);
    let mut groups = digits.split(',');
    let first = groups.next()?;
    let ok = (1..=3).contains(&first.len()) && first != "0" && groups.all(|g| g.len() == 3) && !rest.contains(',');
    ok.then(|| t.replace(',', ""))
}

impl Project {
    pub fn new(title: &str, measure: Measure) -> Project {
        let mut columns = vec![column("study", "Study", Kind::Text, Role::Label), column("outcome", "Outcome", Kind::Text, Role::Label), column("group", "Group", Kind::Text, Role::Label)];
        columns.extend(measure.statistics().iter().take(measure.usual()).map(statistic));
        columns.push(column("source", "Page or table", Kind::Text, Role::Record));
        columns.push(column("notes", "Notes", Kind::Text, Role::Record));
        let mut p = Project { title: title.trim().to_string(), measure, columns, rows: vec![], analyses: vec![], report: vec![], citations: vec![] };
        p.add_rows(10);
        p
    }

    pub fn add_rows(&mut self, count: usize) {
        let next = self.rows.iter().map(|r| r.id).max().unwrap_or(0) + 1;
        self.rows.extend((0..count as u64).map(|i| Row { id: next + i, cells: BTreeMap::new() }));
    }

    pub fn delete_rows(&mut self, ids: &[u64]) {
        self.rows.retain(|r| !ids.contains(&r.id));
        // A later row can get the same number, and must not be left out for it.
        for a in &mut self.analyses {
            a.settings.left_out.retain(|r| !ids.contains(r));
        }
    }

    pub fn set_cell(&mut self, row: u64, col: &str, text: &str) -> Result<()> {
        if !self.columns.iter().any(|c| c.id == col) {
            return Err("That column is no longer in the table.".into());
        }
        let row = self.rows.iter_mut().find(|r| r.id == row).ok_or("That row is no longer in the table.")?;
        let text = text.trim();
        let before = if text.is_empty() { row.cells.remove(col) } else { row.cells.insert(col.into(), text.into()) };
        if let (true, Some(before)) = (col == "study" && !text.is_empty(), before) {
            self.follow_name(&before, text);
        }
        Ok(())
    }

    /// Keeps a study's citation when its name is corrected in its last row.
    fn follow_name(&mut self, before: &str, now: &str) {
        let is = |a: &str, b: &str| a.to_lowercase() == b.to_lowercase();
        if self.citations.iter().any(|c| is(&c.study, now)) || self.rows.iter().any(|r| r.cells.get("study").is_some_and(|s| is(s, before))) {
            return;
        }
        if let Some(c) = self.citations.iter_mut().find(|c| is(&c.study, before) && c.fits(now)) {
            c.study = now.into();
        }
    }

    /// Adds a moderator column, before the source and notes columns.
    pub fn add_moderator(&mut self, name: &str, kind: Kind) -> Result<()> {
        let name = name.trim();
        if name.is_empty() {
            return Err("Give the moderator a name.".into());
        }
        if self.columns.iter().any(|c| c.name.eq_ignore_ascii_case(name)) {
            return Err(format!("There is already a column named {name}."));
        }
        let id = (1..).map(|i| format!("mod{i}")).find(|id| !self.columns.iter().any(|c| &c.id == id)).expect("ids don't run out");
        let at = self.columns.iter().position(|c| c.role == Role::Record).unwrap_or(self.columns.len());
        self.columns.insert(at, column(&id, name, kind, Role::Moderator));
        Ok(())
    }

    /// Adds an analysis with the usual settings, and returns its id.
    pub fn add_analysis(&mut self, name: &str) -> u32 {
        let id = self.analyses.iter().map(|a| a.id).max().unwrap_or(0) + 1;
        let name = if name.trim().is_empty() { format!("Analysis {id}") } else { name.trim().to_string() };
        self.analyses.push(SavedAnalysis { id, name, settings: Settings::new(Scale::of(self.measure)[0]), forest: Default::default(), funnel: Default::default(), bubble: Default::default() });
        id
    }

    /// Removes an analysis and its parts of the report.
    pub fn delete_analysis(&mut self, id: u32) {
        self.analyses.retain(|a| a.id != id);
        self.report.retain(|p| p.analysis() != Some(id));
    }

    pub fn analysis(&self, id: u32) -> Result<&SavedAnalysis> {
        self.analyses.iter().find(|a| a.id == id).ok_or("That analysis is no longer in the project.".into())
    }

    /// The statistics this project could still add a column for.
    pub fn more_statistics(&self) -> Vec<Statistic> {
        self.measure.statistics().iter().filter(|(id, _)| !self.columns.iter().any(|c| c.id == *id)).copied().collect()
    }

    /// Adds a column for another statistic, after the statistics already there.
    pub fn add_statistic(&mut self, id: &str) -> Result<()> {
        let more = self.more_statistics();
        let s = more.iter().find(|(i, _)| *i == id).ok_or("That statistic is already in the table, or doesn't belong to this kind of project.")?;
        let at = self.columns.iter().rposition(|c| c.role == Role::Statistic).map_or(self.columns.len(), |i| i + 1);
        self.columns.insert(at, statistic(s));
        Ok(())
    }

    /// Removes a moderator and its codes. The other columns belong to every project.
    pub fn delete_moderator(&mut self, id: &str) -> Result<()> {
        let at = self.columns.iter().position(|c| c.id == id && c.role == Role::Moderator).ok_or("Only moderator columns can be removed.")?;
        self.columns.remove(at);
        for r in &mut self.rows {
            r.cells.remove(id);
        }
        // A later moderator can get the same id, and must not take this one's place.
        for a in &mut self.analyses {
            a.settings.subgroup.take_if(|s| s == id);
            a.settings.moderators.retain(|m| m != id);
            a.bubble.moderator.take_if(|m| m == id);
        }
        Ok(())
    }

    /// Checks what a file can get wrong, so nothing later has to.
    pub fn check(&self) -> Result<()> {
        let mut cols = std::collections::HashSet::new();
        let mut rows = std::collections::HashSet::new();
        if !self.columns.iter().all(|c| cols.insert(c.id.as_str())) || !self.rows.iter().all(|r| rows.insert(r.id)) {
            return Err("The file is damaged: two rows or two columns share one id.".into());
        }
        if self.rows.iter().any(|r| r.id >= u64::from(u32::MAX) || r.cells.keys().any(|k| !cols.contains(k.as_str()))) {
            return Err("The file is damaged: some values don't belong to any row or column.".into());
        }
        let mut ids = std::collections::HashSet::new();
        if !self.analyses.iter().all(|a| a.id < u32::MAX && ids.insert(a.id)) || self.report.iter().any(|p| p.analysis().is_some_and(|a| !ids.contains(&a))) {
            return Err("The file is damaged: its analyses don't fit together.".into());
        }
        let mut studies = std::collections::HashSet::new();
        if !self.citations.iter().all(|c| studies.insert(c.study.to_lowercase())) {
            return Err("The file is damaged: a study has two citations.".into());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_are_read_as_people_type_them() {
        for (t, x) in [(".45", 0.45), (" -0.3 ", -0.3), ("\u{2212}.12", -0.12), ("1,204", 1204.0), ("12,345.5", 12345.5), ("1e3", 1000.0)] {
            assert_eq!(parse_number(t), Some(x), "{t}");
        }
        for t in ["", "abc", "0,45", ",45", "1,2", "1,20,4", "inf", "nan", "1.2.3", "45*", "1.5,000"] {
            assert_eq!(parse_number(t), None, "{t}");
        }
    }

    #[test]
    fn moderators_come_and_go_with_their_codes() {
        let mut p = Project::new("T", Measure::Correlation);
        p.add_moderator("Country", Kind::Text).unwrap();
        assert!(p.add_moderator("country", Kind::Text).is_err());
        assert!(p.add_moderator(" ", Kind::Text).is_err());
        let names: Vec<_> = p.columns.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["Study", "Outcome", "Group", "r", "N", "Country", "Page or table", "Notes"]);
        p.set_cell(1, "mod1", "US").unwrap();
        p.delete_moderator("mod1").unwrap();
        assert!(p.rows[0].cells.is_empty());
        assert!(p.delete_moderator("r").is_err());
    }

    #[test]
    fn row_ids_are_not_reused_while_later_rows_exist() {
        let mut p = Project::new("T", Measure::Computed);
        p.delete_rows(&[3]);
        p.add_rows(1);
        assert_eq!(p.rows.last().unwrap().id, 11);
        assert!(p.set_cell(3, "se", "1").is_err());
        p.check().unwrap();
    }
}
