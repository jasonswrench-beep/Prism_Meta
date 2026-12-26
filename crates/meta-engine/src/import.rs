//! Reading studies from CSV, tab-separated and Excel files.
//!
//! A file is read into plain text cells, its columns are matched to the study table's by name, and the person confirms or
//! changes the match before anything is added.

use std::io::Cursor;
use std::path::Path;

use calamine::{Data, Reader, SheetVisible, Xlsx};
use serde::{Deserialize, Serialize};

use crate::project::{parse_number, Kind, Project, Role};
use crate::Result;

const MAX_BYTES: u64 = 50_000_000;
const MAX_ROWS: usize = 20_000;
const MAX_COLUMNS: usize = 500;

/// A file's cells as text. The first row has the names, if the file has them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sheet {
    /// The workbook's visible sheets, and the one read. Empty for text files.
    pub sheets: Vec<String>,
    pub sheet: Option<String>,
    pub names: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// What was changed or guessed in reading it.
    pub notes: Vec<String>,
}

/// Where a file column goes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Target {
    Skip,
    /// A column of the table, or a statistic it could have.
    Column(String),
    /// A new moderator, named as in the file.
    Moderator(Kind),
}

pub fn read(path: &Path, sheet: Option<&str>, header: bool) -> Result<Sheet> {
    let failed = |e: std::io::Error| format!("The file couldn't be read: {e}");
    if std::fs::metadata(path).map_err(failed)?.len() > MAX_BYTES {
        return Err("The file is larger than 50 MB. Save only the study data to a new file and import that.".into());
    }
    let bytes = std::fs::read(path).map_err(failed)?;
    let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "xlsx" | "xlsm" => workbook(&bytes, sheet, header),
        "xls" | "ods" => Err("Only .xlsx workbooks can be imported. Open the file in its program, save it as .xlsx or .csv, and import that.".into()),
        "csv" | "tsv" | "tab" | "txt" => text(&bytes, matches!(ext.as_str(), "tsv" | "tab"), header),
        _ => Err("Prism Meta imports .csv, .tsv, .txt and .xlsx files.".into()),
    }
}

fn text(bytes: &[u8], tabs: bool, header: bool) -> Result<Sheet> {
    let mut notes = Vec::new();
    let decoded = if let Some((enc, _)) = encoding_rs::Encoding::for_bom(bytes) {
        enc.decode(bytes).0.into_owned()
    } else if bytes.starts_with(b"PK\x03\x04") || bytes.iter().take(8192).any(|b| *b == 0) {
        return Err("This isn't a text file, whatever its name says. If it is a workbook, rename it to end in .xlsx.".into());
    } else if let Ok(t) = std::str::from_utf8(bytes) {
        t.to_string()
    } else {
        notes.push("The file isn't UTF-8, so it was read as Western European text. Check any accented letters.".into());
        encoding_rs::WINDOWS_1252.decode(bytes).0.into_owned()
    };
    let first = decoded.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let count = |d: char| first.matches(d).count();
    let mark = if tabs || count('\t') > count(',').max(count(';')) {
        b'\t'
    } else if count(';') > count(',') {
        b';'
    } else {
        b','
    };
    let mut reader = csv::ReaderBuilder::new().delimiter(mark).has_headers(false).flexible(true).from_reader(decoded.as_bytes());
    let mut rows = Vec::new();
    for r in reader.records() {
        let r = r.map_err(|e| format!("The file couldn't be read: {e}"))?;
        rows.push(r.iter().map(|c| c.trim().to_string()).collect());
        if rows.len() > MAX_ROWS + 1 {
            break;
        }
    }
    let mut s = sheet_of(rows, header, notes)?;
    if mark == b';' {
        decimal_commas(&mut s);
    }
    Ok(s)
}

/// Files with semicolons between values usually have decimal commas. A column of nothing but such numbers is changed to
/// decimal points, and the person is told.
fn decimal_commas(s: &mut Sheet) {
    let number = |t: &str| {
        let t = t.trim_start_matches(['-', '+', '−']);
        !t.is_empty() && t.matches(',').count() <= 1 && t.chars().any(|c| c.is_ascii_digit()) && t.chars().all(|c| c.is_ascii_digit() || c == ',')
    };
    let mut changed = Vec::new();
    for (i, name) in s.names.iter().enumerate() {
        let cells = || s.rows.iter().map(|r| r[i].as_str()).filter(|t| !t.is_empty());
        if cells().all(number) && cells().any(|t| t.contains(',')) {
            changed.push((i, name.clone()));
        }
    }
    for r in &mut s.rows {
        for (i, _) in &changed {
            r[*i] = r[*i].replace(',', ".");
        }
    }
    if !changed.is_empty() {
        let names: Vec<String> = changed.into_iter().map(|c| c.1).collect();
        s.notes.push(format!("Decimal commas were read as decimal points in: {}.", names.join(", ")));
    }
}

fn workbook(bytes: &[u8], sheet: Option<&str>, header: bool) -> Result<Sheet> {
    let damaged = |e: String| format!("The workbook couldn't be opened. It may be damaged or have a password. ({e})");
    // A small file can unpack to an enormous one, so its declared size is checked first.
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(|e| damaged(e.to_string()))?;
    let mut unpacked = 0u64;
    for i in 0..zip.len() {
        unpacked = unpacked.saturating_add(zip.by_index_raw(i).map_err(|e| damaged(e.to_string()))?.size());
    }
    if unpacked > 10 * MAX_BYTES {
        return Err("The workbook is too large. Copy only the study data to a new workbook and import that.".into());
    }
    let mut wb: Xlsx<_> = calamine::open_workbook_from_rs(Cursor::new(bytes)).map_err(|e: calamine::XlsxError| damaged(e.to_string()))?;
    let sheets: Vec<String> = wb.sheets_metadata().iter().filter(|m| m.visible == SheetVisible::Visible).map(|m| m.name.clone()).collect();
    let name = match sheet {
        Some(s) => sheets.iter().find(|n| *n == s).ok_or("That sheet is no longer in the workbook.")?.clone(),
        None => sheets.first().ok_or("The workbook has no sheets to read.")?.clone(),
    };
    let range = wb.worksheet_range(&name).map_err(|e| damaged(e.to_string()))?;
    if range.get_size().0 > 50 * MAX_ROWS {
        return Err(format!("The sheet has more than {MAX_ROWS} rows."));
    }
    let mut errors = 0;
    let mut cell = |d: &Data| match d {
        Data::Empty => String::new(),
        Data::String(s) | Data::DateTimeIso(s) | Data::DurationIso(s) => s.trim().to_string(),
        Data::Float(f) => plain(*f),
        Data::Int(i) => i.to_string(),
        Data::Bool(b) => if *b { "TRUE" } else { "FALSE" }.into(),
        Data::DateTime(t) => date(t),
        Data::Error(_) => {
            errors += 1;
            String::new()
        }
        #[allow(unreachable_patterns)]
        other => other.to_string(),
    };
    let rows: Vec<Vec<String>> = range.rows().map(|r| r.iter().map(&mut cell).collect()).collect();
    let mut s = sheet_of(rows, header, Vec::new())?;
    if errors > 0 {
        s.notes.push(format!("{errors} {} a formula error and will be left empty.", if errors == 1 { "cell holds" } else { "cells hold" }));
    }
    (s.sheets, s.sheet) = (sheets, Some(name));
    Ok(s)
}

/// A workbook number as text. Excel keeps 15 digits, so 0.1 + 0.2 comes as 0.3 and not 0.30000000000000004.
fn plain(f: f64) -> String {
    format!("{f:.14e}").parse::<f64>().unwrap_or(f).to_string()
}

fn date(t: &calamine::ExcelDateTime) -> String {
    let (y, m, d, h, min, s, _) = t.to_ymd_hms_milli();
    if t.is_duration() {
        return plain(t.as_f64());
    }
    if (h, min, s) == (0, 0, 0) {
        format!("{y:04}-{m:02}-{d:02}")
    } else {
        format!("{y:04}-{m:02}-{d:02} {h:02}:{min:02}:{s:02}")
    }
}

/// Drops empty rows, makes every row as wide as the widest, and takes the names off the top.
fn sheet_of(mut rows: Vec<Vec<String>>, header: bool, notes: Vec<String>) -> Result<Sheet> {
    rows.retain(|r| r.iter().any(|c| !c.is_empty()));
    let used = |r: &Vec<String>| r.iter().rposition(|c| !c.is_empty()).map_or(0, |i| i + 1);
    let width = rows.iter().map(used).max().unwrap_or(0);
    if width == 0 || (header && rows.len() < 2) {
        return Err("There are no studies in this file to import.".into());
    }
    if width > MAX_COLUMNS || rows.len() > MAX_ROWS + usize::from(header) {
        return Err(format!("Prism Meta imports up to {MAX_ROWS} rows and {MAX_COLUMNS} columns at once."));
    }
    rows.iter_mut().for_each(|r| r.resize(width, String::new()));
    let mut names = if header { rows.remove(0) } else { vec![String::new(); width] };
    for (i, n) in names.iter_mut().enumerate().filter(|(_, n)| n.is_empty()) {
        *n = format!("Column {}", i + 1);
    }
    Ok(Sheet { sheets: vec![], sheet: None, names, rows, notes })
}

/// Other names people give the table's columns, in the form `simple` makes.
const NAMES: &[(&str, &[&str])] = &[
    ("study", &["studyid", "studyname", "author", "authors", "authoryear", "citation", "reference", "slab", "article", "paper"]),
    ("outcome", &["dv", "dependentvariable", "outcomes", "outcomemeasure", "variable"]),
    ("source", &["page", "pageortable", "table", "location", "sourcelocation"]),
    ("notes", &["note", "comment", "comments"]),
    ("r", &["correlation", "corr", "ri", "cor", "pearsonr"]),
    ("n", &["samplesize", "ni", "total", "ntotal", "sample"]),
    ("t", &["tvalue", "tstat", "tstatistic", "ti"]),
    ("p", &["pvalue", "ptwotailed", "sig"]),
    ("b", &["coefficient", "beta"]),
    ("se_b", &["seofb", "seb", "standarderror", "se"]),
    ("predictors", &["predictorsinthemodel"]),
    ("direction", &["direction", "sign"]),
    ("mean1", &["m1", "m1i", "meant", "treatmentmean", "meantreatment", "meane", "meanexperimental"]),
    ("sd1", &["sd1i", "sdt", "treatmentsd", "sdtreatment", "sde", "sdexperimental"]),
    ("n1", &["n1i", "nt", "treatmentn", "ntreatment", "ne", "nexperimental", "total1"]),
    ("mean2", &["m2", "m2i", "meanc", "controlmean", "meancontrol"]),
    ("sd2", &["sd2i", "sdc", "controlsd", "sdcontrol"]),
    ("n2", &["n2i", "nc", "controln", "ncontrol", "total2"]),
    ("d", &["cohensd", "cohend", "smd"]),
    ("f", &["fvalue", "ftwogroups", "fstatistic"]),
    ("mean_pre", &["meanbefore", "pretestmean", "meanpretest", "premean"]),
    ("sd_pre", &["sdbefore", "pretestsd", "sdpretest", "presd"]),
    ("mean_post", &["meanafter", "posttestmean", "meanposttest", "postmean"]),
    ("n_pairs", &["nbeforeandafter"]),
    ("r_pairs", &["rbeforewithafter", "rprepost"]),
    ("events1", &["ai", "event1", "evente", "eventse", "eventexperimental", "eventsexperimental", "eventst", "eventstreatment", "treatmentevents", "x1"]),
    ("events2", &["ci", "event2", "eventc", "eventcontrol", "eventsc", "eventscontrol", "controlevents", "x2"]),
    ("prop1", &["proportion1", "p1"]),
    ("prop2", &["proportion2", "p2"]),
    ("events", &["xi", "x", "event", "count", "cases"]),
    ("prop", &["proportion", "rate"]),
    ("mean", &["m", "mi", "average"]),
    ("sd", &["sdi", "standarddeviation", "stddev"]),
    ("effect", &["yi", "es", "effectsize", "estimate", "g", "d", "hedgesg", "te", "treatmenteffect"]),
    ("se", &["sei", "standarderror", "stderr", "seofeffect", "sete", "seyi", "seg", "sees"]),
];

fn simple(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// A first match of the file's columns to the table's. A column with an unknown name isn't imported unless asked for,
/// except into a moderator of the same name.
pub fn guess(p: &Project, s: &Sheet) -> Vec<Target> {
    let mut open: Vec<(String, String)> = p.columns.iter().map(|c| (c.id.clone(), c.name.clone())).chain(p.more_statistics().iter().map(|(i, n)| (i.to_string(), n.to_string()))).collect();
    let mut out = vec![Target::Skip; s.names.len()];
    // Exact names first, so that a looser match never takes their place.
    for exact in [true, false] {
        for (i, name) in s.names.iter().enumerate() {
            let name = simple(name);
            let fits = |id: &str, own: &str| if exact { simple(id) == name || simple(own) == name } else { NAMES.iter().any(|(i, others)| *i == id && others.contains(&name.as_str())) };
            if out[i] == Target::Skip && !name.is_empty() {
                if let Some(at) = open.iter().position(|(id, own)| fits(id, own)) {
                    out[i] = Target::Column(open.remove(at).0);
                }
            }
        }
    }
    out
}

/// Adds the file's rows after the last filled row. Returns how many were added.
pub fn add(p: &mut Project, s: &Sheet, map: &[Target]) -> Result<usize> {
    if map.len() != s.names.len() {
        return Err("The file has changed since it was opened here. Import it again.".into());
    }
    let mut to: Vec<(usize, String)> = Vec::new();
    for (i, t) in map.iter().enumerate() {
        let id = match t {
            Target::Skip => continue,
            Target::Column(id) => {
                if p.more_statistics().iter().any(|(m, _)| m == id) {
                    p.add_statistic(id)?;
                }
                id.clone()
            }
            Target::Moderator(kind) => {
                let before: Vec<String> = p.columns.iter().map(|c| c.id.clone()).collect();
                p.add_moderator(&s.names[i], *kind)?;
                p.columns.iter().map(|c| c.id.clone()).find(|c| !before.contains(c)).expect("a column was just added")
            }
        };
        if let Some((j, _)) = to.iter().find(|(_, other)| *other == id) {
            return Err(format!("{} and {} both go to the same column. Choose one of them.", s.names[*j], s.names[i]));
        }
        to.push((i, id));
    }
    if to.is_empty() {
        return Err("Choose at least one column to import.".into());
    }
    let rows: Vec<&Vec<String>> = s.rows.iter().filter(|r| to.iter().any(|(i, _)| !r[*i].is_empty())).collect();
    let start = p.rows.iter().rposition(|r| !r.cells.is_empty()).map_or(0, |i| i + 1);
    p.add_rows((start + rows.len()).saturating_sub(p.rows.len()));
    for (at, r) in rows.iter().enumerate() {
        let id = p.rows[start + at].id;
        for (i, col) in &to {
            p.set_cell(id, col, &r[*i])?;
        }
    }
    Ok(rows.len())
}

/// Whether every value in a file column is a number, to suggest a moderator's kind.
pub fn numeric(s: &Sheet, column: usize) -> bool {
    let mut cells = s.rows.iter().map(|r| r[column].as_str()).filter(|t| !t.is_empty()).peekable();
    cells.peek().is_some() && cells.all(|t| parse_number(t).is_some())
}

/// The columns a file column can go to, by id and name: the table's own, then the statistics it could have.
pub fn choices(p: &Project) -> Vec<(String, String, Role)> {
    let own = p.columns.iter().map(|c| (c.id.clone(), c.name.clone(), c.role));
    own.chain(p.more_statistics().iter().map(|(i, n)| (i.to_string(), n.to_string(), Role::Statistic))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Measure;

    fn csv(t: &str) -> Sheet {
        text(t.as_bytes(), false, true).unwrap()
    }

    #[test]
    fn a_file_is_matched_by_name_and_added_after_what_is_there() {
        let mut p = Project::new("T", Measure::Correlation);
        p.set_cell(1, "study", "First").unwrap();
        let s = csv("Author(s),Sample size,Correlation,t value,Country,Junk\n\"Lee, 2020\",40,.30,,US,1\n\nKim,\"1,204\",,2.5,KR,2\n");
        let mut map = guess(&p, &s);
        assert_eq!(map, [Target::Column("study".into()), Target::Column("n".into()), Target::Column("r".into()), Target::Column("t".into()), Target::Skip, Target::Skip]);
        map[4] = Target::Moderator(Kind::Text);
        assert_eq!(add(&mut p, &s, &map).unwrap(), 2);
        assert_eq!((p.rows[1].cells["study"].as_str(), p.rows[2].cells["n"].as_str(), p.rows[2].cells["t"].as_str(), p.rows[2].cells["mod1"].as_str()), ("Lee, 2020", "1,204", "2.5", "KR"));
        assert_eq!(p.rows.len(), 10);
        p.check().unwrap();
        // A second file finds the moderator by its name.
        assert_eq!(guess(&p, &csv("country,n\nUS,4\n"))[0], Target::Column("mod1".into()));
        assert!(add(&mut p, &s, &[Target::Column("n".into()), Target::Column("n".into()), Target::Skip, Target::Skip, Target::Skip, Target::Skip]).unwrap_err().contains("both go"));
        assert!(add(&mut p, &s, &vec![Target::Skip; 6]).is_err());
    }

    #[test]
    fn decimal_commas_and_old_encodings_are_read_and_mentioned() {
        let s = text(b"Study;r;n\nM\xfcller;0,45;1200\nB;-,2;30\n", false, true).unwrap();
        assert_eq!(s.rows, [["Müller", "0.45", "1200"], ["B", "-.2", "30"]]);
        assert_eq!(s.notes.len(), 2);
        assert_eq!(text(b"A;1\n", false, false).unwrap().names, ["Column 1", "Column 2"]);
        for bad in [&b""[..], b"a,b\n", b"PK\x03\x04", b"\x00\x01"] {
            assert!(text(bad, false, true).is_err());
        }
    }

    /// A small workbook made by hand: a hidden sheet, then one with text, numbers, a date, an error and a blank row.
    fn sample() -> Vec<u8> {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(Cursor::new(Vec::new()));
        let sheet = |b: &str| format!("<worksheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><sheetData>{b}</sheetData></worksheet>");
        let s = |at: &str, t: &str| format!("<c r=\"{at}\" t=\"inlineStr\"><is><t>{t}</t></is></c>");
        let data = format!(
            "<row r=\"2\">{}{}{}{}</row><row r=\"3\">{}<c r=\"C3\"><v>0.30000000000000004</v></c><c r=\"D3\"><v>40</v></c><c r=\"E3\" s=\"1\"><v>46023</v></c></row><row r=\"5\">{}<c r=\"C5\" t=\"e\"><v>#DIV/0!</v></c></row>",
            s("B2", "Study"), s("C2", "r"), s("D2", "N"), s("E2", "When"), s("B3", "A &amp; B"), s("B5", "C")
        );
        let rel = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
        let ct = "application/vnd.openxmlformats-officedocument.spreadsheetml";
        for (name, body) in [
            ("[Content_Types].xml", format!("<Types xmlns=\"http://schemas.openxmlformats.org/package/2006/content-types\"><Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/><Override PartName=\"/xl/workbook.xml\" ContentType=\"{ct}.sheet.main+xml\"/><Override PartName=\"/xl/styles.xml\" ContentType=\"{ct}.styles+xml\"/><Override PartName=\"/xl/worksheets/sheet1.xml\" ContentType=\"{ct}.worksheet+xml\"/><Override PartName=\"/xl/worksheets/sheet2.xml\" ContentType=\"{ct}.worksheet+xml\"/></Types>")),
            ("_rels/.rels", format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{rel}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>")),
            ("xl/workbook.xml", format!("<workbook xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\" xmlns:r=\"{rel}\"><sheets><sheet name=\"Old\" sheetId=\"1\" state=\"hidden\" r:id=\"rId1\"/><sheet name=\"Data\" sheetId=\"2\" r:id=\"rId2\"/></sheets></workbook>")),
            ("xl/_rels/workbook.xml.rels", format!("<Relationships xmlns=\"http://schemas.openxmlformats.org/package/2006/relationships\"><Relationship Id=\"rId1\" Type=\"{rel}/worksheet\" Target=\"worksheets/sheet1.xml\"/><Relationship Id=\"rId2\" Type=\"{rel}/worksheet\" Target=\"worksheets/sheet2.xml\"/><Relationship Id=\"rId3\" Type=\"{rel}/styles\" Target=\"styles.xml\"/></Relationships>")),
            ("xl/styles.xml", "<styleSheet xmlns=\"http://schemas.openxmlformats.org/spreadsheetml/2006/main\"><cellXfs count=\"2\"><xf numFmtId=\"0\"/><xf numFmtId=\"14\" applyNumberFormat=\"1\"/></cellXfs></styleSheet>".into()),
            ("xl/worksheets/sheet1.xml", sheet("")),
            ("xl/worksheets/sheet2.xml", sheet(&data)),
        ] {
            z.start_file(name, zip::write::SimpleFileOptions::default()).unwrap();
            z.write_all(body.as_bytes()).unwrap();
        }
        z.finish().unwrap().into_inner()
    }

    #[test]
    fn a_workbook_is_read_as_it_shows() {
        let s = workbook(&sample(), None, true).unwrap();
        assert_eq!((s.sheets.as_slice(), s.sheet.as_deref()), (&["Data".to_string()][..], Some("Data")));
        assert_eq!(s.names, ["Study", "r", "N", "When"]);
        assert_eq!(s.rows, [["A & B", "0.3", "40", "2026-01-01"], ["C", "", "", ""]]);
        assert_eq!(s.notes, ["1 cell holds a formula error and will be left empty."]);
        assert!(workbook(&sample(), Some("Old"), true).is_err());
        assert!(workbook(&sample()[..300], None, true).is_err());
    }
}
