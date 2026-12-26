//! What an analysis shows: its results on the screen, its files, and the report made of its parts.

use std::path::Path;

use meta_engine::analysis::{analyze, Analysis};
use meta_engine::docx::{self, Part as Shown};
use meta_engine::plots::{bubble, forest, funnel, Plot};
use meta_engine::project::{Part, Piece, Project, SavedAnalysis, Words};
use meta_engine::robust::{bias, without_each};
use meta_engine::tables::{self, Table};
use meta_engine::{render, Result};
use serde::Deserialize;
use serde_json::{json, Value};

/// What can be saved to a file.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum What {
    /// Every effect size at full precision.
    Effects,
    #[serde(untagged)]
    Part(Part),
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
        "subgroups": a.subgroups.as_ref().map(|_| tables::subgroups(&a)).transpose()?,
        "regression": a.regression.as_ref().map(|_| tables::regression(&a)).transpose()?,
        "bubble": a.regression.as_ref().filter(|r| !r.lines.is_empty()).map(|_| bubble(&a, &saved.bubble)).transpose()?,
        "has_null": saved.settings.scale.has_null(),
        "analysis": a,
    }))
}

/// The checks on the overall summary. They refit the model many times, so they are made only when asked for.
pub fn checks(p: &Project, id: u32) -> Result<Value> {
    let (_, a) = run(p, id)?;
    let left = without_each(&a)?;
    Ok(json!({ "bias": tables::bias(&a, &bias(&a)?), "leave_one_out": tables::leave_one_out(&a, &left), "influence": tables::influence(&left) }))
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
        "docx" => docx::document("", &[Shown::Table(t)]),
        _ => Err("Tables can be saved as .docx or .csv.".into()),
    }
}

pub fn export(p: &Project, id: u32, what: What, path: &Path) -> Result<()> {
    let (saved, a) = run(p, id)?;
    let ext = extension(path);
    let bytes = match what {
        What::Effects if ext == "csv" => tables::effects_csv(&a)?,
        What::Effects => return Err("Effect sizes can be saved as .csv.".into()),
        What::Part(what) => match part(saved, &a, what)? {
            Shown::Table(t) => table_file(t, &ext)?,
            Shown::Figure(plot, _) => plot_file(&plot, &ext)?,
            Shown::Heading(t) | Shown::Text(t) | Shown::Small(t) if ext == "docx" => docx::document("", &[Shown::Text(t)])?,
            _ => return Err("Text can be saved as .docx.".into()),
        },
    };
    write(path, &bytes)
}

fn part(saved: &SavedAnalysis, a: &Analysis, what: Part) -> Result<Shown> {
    let figure = |plot: Plot, kind: &str| Shown::Figure(plot, format!("{kind}: {}", saved.name));
    Ok(match what {
        Part::Paragraph => Shown::Text(tables::paragraph(a)),
        Part::Summary => Shown::Table(tables::summary(a)),
        Part::Studies => Shown::Table(tables::studies(a)),
        Part::Forest => figure(forest(a, &saved.forest), "Forest Plot"),
        Part::Funnel => figure(funnel(a, &saved.funnel), "Funnel Plot"),
        Part::Subgroups => Shown::Table(tables::subgroups(a)?),
        Part::Regression => Shown::Table(tables::regression(a)?),
        Part::Bubble => figure(bubble(a, &saved.bubble)?, "Bubble Plot"),
        Part::Bias => Shown::Table(tables::bias(a, &bias(a)?)),
        Part::LeaveOneOut => Shown::Table(tables::leave_one_out(a, &without_each(a)?)),
        Part::Influence => Shown::Table(tables::influence(&without_each(a)?)),
    })
}

fn piece(p: &Project, piece: &Piece) -> Result<Shown> {
    match piece {
        Piece::Words { piece: Words::Heading, text } => Ok(Shown::Heading(text.clone())),
        Piece::Words { piece: Words::Text, text } => Ok(Shown::Text(text.clone())),
        Piece::Part { piece, analysis } => {
            let (saved, a) = run(p, *analysis)?;
            part(saved, &a, *piece)
        }
    }
}

/// The report's pieces as they will look. One that can't be made says why, and the others still show.
pub fn preview(p: &Project) -> Value {
    let show = |x: &Piece| match piece(p, x) {
        Ok(Shown::Heading(t)) => json!({ "heading": t }),
        Ok(Shown::Text(t) | Shown::Small(t)) => json!({ "text": t }),
        Ok(Shown::Table(t)) => json!({ "table": t }),
        Ok(Shown::Figure(plot, title)) => json!({ "plot": plot, "title": title }),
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
    let shown = |x: &Piece| {
        piece(p, x).map_err(|e| {
            let from = x.analysis().and_then(|id| p.analysis(id).ok()).map_or("an analysis", |a| &a.name);
            format!("{e} The report still has that part of {from}. Remove it from the report, or change the analysis back.")
        })
    };
    let mut parts = p.report.iter().map(shown).collect::<Result<Vec<_>>>()?;
    let used = |a: &&SavedAnalysis| p.report.iter().any(|x| x.analysis() == Some(a.id));
    for a in p.analyses.iter().filter(used) {
        parts.push(Shown::Small(format!("{}: {}", a.name.replace('*', ""), tables::settings_line(&run(p, a.id)?.1))));
    }
    write(path, &docx::document(&p.title, &parts)?)
}
