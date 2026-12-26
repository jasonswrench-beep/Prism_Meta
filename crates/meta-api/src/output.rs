//! What an analysis shows: its results on the screen, its files, and the report made of its parts.

use std::path::Path;

use meta_engine::analysis::{analyze, Analysis};
use meta_engine::docx::{self, Part};
use meta_engine::plots::{forest, funnel, Plot};
use meta_engine::project::{Piece, Project, SavedAnalysis};
use meta_engine::tables::{self, Table};
use meta_engine::{render, Result};
use serde::Deserialize;
use serde_json::{json, Value};

/// A part of an analysis that can be saved to a file.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    Forest,
    Funnel,
    Summary,
    Studies,
    /// Every effect size at full precision.
    Effects,
}

fn run(p: &Project, id: u32) -> Result<(&SavedAnalysis, Analysis)> {
    let saved = p.analysis(id)?;
    Ok((saved, analyze(p, &saved.settings)?))
}

pub fn results(p: &Project, id: u32) -> Result<Value> {
    let (saved, a) = run(p, id)?;
    Ok(json!({
        "forest": forest(&a, &saved.forest),
        "funnel": funnel(&a, &saved.funnel),
        "summary": tables::summary(&a),
        "studies": tables::studies(&a),
        "paragraph": tables::paragraph(&a),
        "setup": tables::settings_line(&a),
        "has_null": saved.settings.scale.has_null(),
        "analysis": a,
    }))
}

fn extension(path: &Path) -> String {
    path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default()
}

fn write(path: &Path, bytes: &[u8]) -> Result<()> {
    std::fs::write(path, bytes).map_err(|e| format!("The file couldn't be saved: {e}"))
}

fn plot_file(plot: &Plot, ext: &str) -> Result<Vec<u8>> {
    match ext {
        "svg" => Ok(plot.svg.clone().into_bytes()),
        "png" => render::png(&plot.svg),
        "pdf" => render::pdf(&plot.svg),
        _ => Err("Plots can be saved as .png, .svg or .pdf.".into()),
    }
}

fn table_file(t: Table, ext: &str) -> Result<Vec<u8>> {
    match ext {
        "csv" => tables::csv(&t),
        "docx" => docx::document("", &[Part::Table(t)]),
        _ => Err("Tables can be saved as .docx or .csv.".into()),
    }
}

pub fn export(p: &Project, id: u32, what: What, path: &Path) -> Result<()> {
    let (saved, a) = run(p, id)?;
    let ext = extension(path);
    let bytes = match what {
        What::Forest => plot_file(&forest(&a, &saved.forest), &ext)?,
        What::Funnel => plot_file(&funnel(&a, &saved.funnel), &ext)?,
        What::Summary => table_file(tables::summary(&a), &ext)?,
        What::Studies => table_file(tables::studies(&a), &ext)?,
        What::Effects if ext == "csv" => tables::effects_csv(&a)?,
        What::Effects => return Err("Effect sizes can be saved as .csv.".into()),
    };
    write(path, &bytes)
}

fn part(p: &Project, piece: &Piece) -> Result<Part> {
    Ok(match piece {
        Piece::Heading { text } => Part::Heading(text.clone()),
        Piece::Text { text } => Part::Text(text.clone()),
        Piece::Paragraph { analysis } => Part::Text(tables::paragraph(&run(p, *analysis)?.1)),
        Piece::Summary { analysis } => Part::Table(tables::summary(&run(p, *analysis)?.1)),
        Piece::Studies { analysis } => Part::Table(tables::studies(&run(p, *analysis)?.1)),
        Piece::Forest { analysis } => {
            let (s, a) = run(p, *analysis)?;
            Part::Figure(forest(&a, &s.forest), format!("Forest Plot: {}", s.name))
        }
        Piece::Funnel { analysis } => {
            let (s, a) = run(p, *analysis)?;
            Part::Figure(funnel(&a, &s.funnel), format!("Funnel Plot: {}", s.name))
        }
    })
}

/// The report's pieces as they will look. One that can't be made says why, and the others still show.
pub fn preview(p: &Project) -> Value {
    let show = |piece: &Piece| match part(p, piece) {
        Ok(Part::Heading(t)) => json!({ "heading": t }),
        Ok(Part::Text(t) | Part::Small(t)) => json!({ "text": t }),
        Ok(Part::Table(t)) => json!({ "table": t }),
        Ok(Part::Figure(plot, title)) => json!({ "plot": plot, "title": title }),
        Err(e) => json!({ "error": e }),
    };
    p.report.iter().map(show).collect()
}

/// The report as a Word document, ending with how each analysis in it was set up.
pub fn report(p: &Project, path: &Path) -> Result<()> {
    if extension(path) != "docx" {
        return Err("The report is saved as a Word document, .docx.".into());
    }
    if p.report.is_empty() {
        return Err("The report is empty. Add something to it first.".into());
    }
    let mut parts = p.report.iter().map(|x| part(p, x)).collect::<Result<Vec<_>>>()?;
    let used = |a: &&SavedAnalysis| p.report.iter().any(|x| x.analysis() == Some(a.id));
    for a in p.analyses.iter().filter(used) {
        parts.push(Part::Small(format!("{}: {}", a.name.replace('*', ""), tables::settings_line(&run(p, a.id)?.1))));
    }
    write(path, &docx::document(&p.title, &parts)?)
}
