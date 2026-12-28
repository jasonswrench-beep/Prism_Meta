//! The command layer: the interface sends a command name and JSON arguments, and gets JSON or a plain sentence back.
//! The desktop window and the browser test server both go through `Session::handle`, so what is tested is what ships.

mod output;

use std::fs::File;
use std::path::{Path, PathBuf};

use meta_engine::analysis::label;
use meta_engine::convert::{convert, Input};
use meta_engine::effect::{effect, Missing, Scale};
use meta_engine::project::{parse_number, Kind, Measure, Piece, Project, SavedAnalysis};
use meta_engine::{exchange, files, handoff, import, Result};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use serde_json::{json, Value};

const UNDO_STEPS: usize = 100;
const RECENT: usize = 10;

#[derive(Default)]
pub struct Session {
    project: Option<Project>,
    path: Option<PathBuf>,
    /// The project as last saved or opened. None until a new project is saved.
    saved: Option<Project>,
    undo: Vec<Project>,
    redo: Vec<Project>,
    /// The program's own folder, for recovery copies and the recent list.
    data: Option<PathBuf>,
    slot: Option<Slot>,
}

/// Where this window keeps its recovery copy. Two windows can be open at once (another program can start a second one),
/// so each holds a lock on its own slot, and a copy in a slot nobody holds was left by a crash.
struct Slot {
    file: PathBuf,
    _lock: File,
}

impl Slot {
    fn take(dir: &Path) -> Option<Slot> {
        std::fs::create_dir_all(dir).ok()?;
        let copy = |n: &u32| dir.join(format!("recovery-{n}.pmeta"));
        let take = |n: u32| {
            let lock = File::create(dir.join(format!("recovery-{n}.lock"))).ok()?;
            lock.try_lock().ok()?;
            Some(Slot { file: copy(&n), _lock: lock })
        };
        // A slot with a copy in it first, so that work left by a crash is offered.
        (1..=20).filter(|n| copy(n).is_file()).chain(1..=20).find_map(take)
    }
}

#[derive(Deserialize)]
struct Edit {
    row: u64,
    col: String,
    text: String,
}

#[derive(Deserialize)]
struct Import {
    path: PathBuf,
    sheet: Option<String>,
    header: bool,
    /// Where each file column goes. Only needed to import, not to look.
    #[serde(default)]
    map: Vec<import::Target>,
}

fn args<T: DeserializeOwned>(v: Value) -> Result<T> {
    serde_json::from_value(v).map_err(|e| format!("The command was given the wrong arguments: {e}"))
}

impl Session {
    pub fn new(data: Option<PathBuf>) -> Session {
        let slot = data.as_deref().and_then(Slot::take);
        Session { data, slot, ..Session::default() }
    }

    pub fn handle(&mut self, cmd: &str, a: Value) -> Result<Value> {
        #[derive(Deserialize)]
        struct New {
            title: String,
            measure: Measure,
        }
        #[derive(Deserialize)]
        struct At {
            path: PathBuf,
        }
        #[derive(Deserialize)]
        struct Title {
            title: String,
        }
        #[derive(Deserialize)]
        struct Cells {
            edits: Vec<Edit>,
        }
        #[derive(Deserialize)]
        struct Paste {
            row: u64,
            col: String,
            text: String,
        }
        #[derive(Deserialize)]
        struct Count {
            count: usize,
        }
        #[derive(Deserialize)]
        struct Rows {
            rows: Vec<u64>,
        }
        #[derive(Deserialize)]
        struct AddMod {
            name: String,
            kind: Kind,
        }
        #[derive(Deserialize)]
        struct Col {
            col: String,
        }
        #[derive(Deserialize)]
        struct Name {
            name: String,
        }
        #[derive(Deserialize)]
        struct Id {
            id: u32,
        }
        #[derive(Deserialize)]
        struct Export {
            id: u32,
            what: output::What,
            path: PathBuf,
        }
        #[derive(Deserialize)]
        struct Report {
            report: Vec<Piece>,
        }
        #[derive(Deserialize)]
        struct Sources {
            path: PathBuf,
            ids: Vec<String>,
        }
        #[derive(Deserialize)]
        struct On {
            scale: Scale,
        }
        match cmd {
            "state" => {}
            "new_project" => {
                let n: New = args(a)?;
                let title = if n.title.trim().is_empty() { "Untitled project" } else { &n.title };
                self.replace(Project::new(title, n.measure), None);
            }
            "open" => self.open(&args::<At>(a)?.path)?,
            "save" => self.save(args::<Option<At>>(a)?.map(|f| f.path))?,
            "close" => {
                self.project = None;
                self.path = None;
                self.saved = None;
                self.undo.clear();
                self.redo.clear();
                // Closed on purpose, saved or not, so there is nothing to recover.
                self.drop_recovery();
            }
            "set_title" => {
                let t: Title = args(a)?;
                self.change(|p| {
                    p.title = t.title.trim().to_string();
                    Ok(())
                })?;
            }
            "set_cells" => {
                let c: Cells = args(a)?;
                self.change(|p| c.edits.iter().try_for_each(|e| p.set_cell(e.row, &e.col, &e.text)))?;
            }
            "paste" => {
                let t: Paste = args(a)?;
                self.change(|p| paste(p, t.row, &t.col, &t.text))?;
            }
            "add_rows" => {
                let n = args::<Count>(a)?.count.min(10_000);
                self.change(|p| {
                    p.add_rows(n);
                    Ok(())
                })?;
            }
            "delete_rows" => {
                let r: Rows = args(a)?;
                self.change(|p| {
                    p.delete_rows(&r.rows);
                    Ok(())
                })?;
            }
            "add_moderator" => {
                let m: AddMod = args(a)?;
                self.change(|p| p.add_moderator(&m.name, m.kind))?;
            }
            "delete_moderator" => {
                let c: Col = args(a)?;
                self.change(|p| p.delete_moderator(&c.col))?;
            }
            "add_statistic" => {
                let c: Col = args(a)?;
                self.change(|p| p.add_statistic(&c.col))?;
            }
            "effects" => return effects(self.project()?, args::<On>(a)?.scale),
            "add_analysis" => {
                let n: Name = args(a)?;
                self.change(|p| {
                    p.add_analysis(&n.name);
                    Ok(())
                })?;
            }
            "update_analysis" => {
                let new: SavedAnalysis = args(a)?;
                self.change(|p| {
                    let old = p.analyses.iter_mut().find(|x| x.id == new.id).ok_or("That analysis is no longer in the project.")?;
                    *old = new;
                    Ok(())
                })?;
            }
            "delete_analysis" => {
                let i: Id = args(a)?;
                self.change(|p| {
                    p.delete_analysis(i.id);
                    Ok(())
                })?;
            }
            "results" => return output::results(self.project()?, args::<Id>(a)?.id),
            "checks" => return output::checks(self.project()?, args::<Id>(a)?.id),
            "export" => {
                let e: Export = args(a)?;
                output::export(self.project()?, e.id, e.what, &e.path)?;
                return Ok(Value::Null);
            }
            "set_report" => {
                let r: Report = args(a)?;
                self.change(|p| {
                    p.report = r.report;
                    p.check()
                })?;
            }
            "report_preview" => return Ok(output::preview(self.project()?)),
            "export_report" => {
                output::report(self.project()?, &args::<At>(a)?.path)?;
                return Ok(Value::Null);
            }
            "import_read" => return import_read(self.project()?, &args::<Import>(a)?),
            "import" => {
                let i: Import = args(a)?;
                let sheet = import::read(&i.path, i.sheet.as_deref(), i.header)?;
                self.change(|p| import::add(p, &sheet, &i.map).map(|_| ()))?;
            }
            "sources_read" => return Ok(json!(exchange::open(self.project()?, &args::<At>(a)?.path)?)),
            "sources_add" => {
                let s: Sources = args(a)?;
                self.change(|p| exchange::open(p, &s.path).and_then(|x| exchange::add(p, &x, &s.ids)))?;
            }
            "convert" => return Ok(json!(convert(&args::<Input>(a)?)?)),
            "undo" => {
                if let (Some(before), Some(now)) = (self.undo.pop(), self.project.as_mut()) {
                    self.redo.push(std::mem::replace(now, before));
                }
            }
            "redo" => {
                if let (Some(after), Some(now)) = (self.redo.pop(), self.project.as_mut()) {
                    self.undo.push(std::mem::replace(now, after));
                }
            }
            "autosave" => {
                self.autosave();
                return Ok(Value::Null);
            }
            "recent" => return Ok(json!(self.recent())),
            "recovery" => return Ok(json!(self.recovery_file().and_then(|f| files::open(&f).ok()).map(|p| p.title))),
            "recover" => {
                let file = self.recovery_file().ok_or("There is nothing to recover.")?;
                let p = files::open(&file)?;
                // Recovered work is unsaved, and the person chooses where it goes.
                self.replace(p, None);
            }
            "discard_recovery" => {
                self.drop_recovery();
                return Ok(Value::Null);
            }
            other => return Err(format!("There is no command {other}.")),
        }
        Ok(self.state())
    }

    fn project(&self) -> Result<&Project> {
        self.project.as_ref().ok_or("Open or start a project first.".into())
    }

    fn dirty(&self) -> bool {
        self.project.is_some() && self.project != self.saved
    }

    fn state(&self) -> Value {
        let Some(p) = &self.project else { return Value::Null };
        // Cells in number columns whose text can't be read as a number.
        let problems: Vec<Value> = p
            .rows
            .iter()
            .flat_map(|r| {
                p.columns
                    .iter()
                    .filter(|c| c.kind == Kind::Number && r.cells.get(&c.id).is_some_and(|t| parse_number(t).is_none()))
                    .map(|c| json!({ "row": r.id, "col": c.id }))
            })
            .collect();
        // Rows with an effect size on any of the project's scales.
        let usable = p.rows.iter().filter(|r| Scale::of(p.measure).iter().any(|s| effect(r, p.measure, *s).is_ok())).count();
        json!({
            "project": p,
            "problems": problems,
            "usable": usable,
            "citations": p.citations.iter().map(|c| json!({ "study": c.study, "about": c.about() })).collect::<Vec<_>>(),
            "more_statistics": p.more_statistics().iter().map(|(id, name)| json!({ "id": id, "name": name })).collect::<Vec<_>>(),
            "scales": Scale::of(p.measure).iter().map(|s| json!({ "id": s, "name": s.name() })).collect::<Vec<_>>(),
            "file": self.path.as_ref().and_then(|f| f.file_name()).map(|n| n.to_string_lossy()),
            "dirty": self.dirty(),
            "can_undo": !self.undo.is_empty(),
            "can_redo": !self.redo.is_empty(),
        })
    }

    fn replace(&mut self, project: Project, path: Option<PathBuf>) {
        self.saved = path.is_some().then(|| project.clone());
        self.project = Some(project);
        self.path = path;
        self.undo.clear();
        self.redo.clear();
    }

    /// One undoable change. If any part of it fails, nothing changes.
    fn change(&mut self, f: impl FnOnce(&mut Project) -> Result<()>) -> Result<()> {
        let now = self.project.as_mut().ok_or("Open or start a project first.")?;
        let mut next = now.clone();
        f(&mut next)?;
        if next != *now {
            self.undo.push(std::mem::replace(now, next));
            if self.undo.len() > UNDO_STEPS {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        Ok(())
    }

    /// Opens a project, or makes a new one from a hand-off file.
    fn open(&mut self, path: &Path) -> Result<()> {
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pmetax")) {
            let (project, _) = handoff::open(path)?;
            self.replace(project, None);
        } else {
            let project = files::open(path)?;
            self.replace(project, Some(path.to_path_buf()));
            self.remember(path);
        }
        Ok(())
    }

    fn save(&mut self, path: Option<PathBuf>) -> Result<()> {
        let project = self.project.as_ref().ok_or("There is no project to save.")?;
        let path = path.or_else(|| self.path.clone()).ok_or("Choose where to save the project.")?;
        files::save(project, &path)?;
        self.saved = self.project.clone();
        self.remember(&path);
        self.path = Some(path);
        self.autosave();
        Ok(())
    }

    fn data_file(&self, name: &str) -> Option<PathBuf> {
        self.data.as_ref().map(|d| d.join(name))
    }

    fn recovery_file(&self) -> Option<PathBuf> {
        self.slot.as_ref().map(|s| s.file.clone()).filter(|f| f.is_file())
    }

    fn drop_recovery(&self) {
        if let Some(f) = self.recovery_file() {
            let _ = std::fs::remove_file(f);
        }
    }

    /// Keeps a copy of unsaved work for the next start after a crash, and removes it once the work is saved. With no
    /// project open it leaves an earlier copy alone, because the person may not have answered about it yet.
    fn autosave(&self) {
        let (Some(slot), Some(p)) = (&self.slot, &self.project) else { return };
        if self.dirty() {
            let _ = files::save(p, &slot.file);
        } else {
            self.drop_recovery();
        }
    }

    fn recent(&self) -> Vec<PathBuf> {
        let list = self.data_file("recent.json").and_then(|f| std::fs::read(f).ok());
        let list: Vec<PathBuf> = list.and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        list.into_iter().filter(|p| p.is_file()).collect()
    }

    fn remember(&self, path: &Path) {
        let (Some(dir), Some(file)) = (&self.data, self.data_file("recent.json")) else { return };
        let mut list = self.recent();
        list.retain(|p| p != path);
        list.insert(0, path.to_path_buf());
        list.truncate(RECENT);
        // The list is a convenience: failing to write it never stops an open or a save.
        let _ = std::fs::create_dir_all(dir);
        let _ = std::fs::write(file, json!(list).to_string());
    }
}

/// What a file holds, and where its columns would go, for the person to confirm.
fn import_read(p: &Project, i: &Import) -> Result<Value> {
    let s = import::read(&i.path, i.sheet.as_deref(), i.header)?;
    let columns: Vec<Value> = s
        .names
        .iter()
        .zip(import::guess(p, &s))
        .enumerate()
        .map(|(c, (name, to))| {
            let sample: Vec<&str> = s.rows.iter().map(|r| r[c].as_str()).filter(|t| !t.is_empty()).take(3).collect();
            json!({ "name": name, "sample": sample, "to": to, "numeric": import::numeric(&s, c) })
        })
        .collect();
    let choices: Vec<Value> = import::choices(p).into_iter().map(|(id, name, role)| json!({ "id": id, "name": name, "role": role })).collect();
    Ok(json!({ "sheets": s.sheets, "sheet": s.sheet, "rows": s.rows.len(), "notes": s.notes, "columns": columns, "choices": choices }))
}

/// Every row's effect size on a scale, or why it has none. Rows with nothing entered are left out.
fn effects(p: &Project, scale: Scale) -> Result<Value> {
    if !Scale::of(p.measure).contains(&scale) {
        return Err(format!("{} can't be worked out from the statistics in this project.", scale.name()));
    }
    let row = |r: &meta_engine::project::Row| match effect(r, p.measure, scale) {
        Ok(e) => Some(json!({ "row": r.id, "label": label(p, r.id), "effect": e })),
        Err(Missing::Empty) => None,
        Err(Missing::Problem(why)) => Some(json!({ "row": r.id, "label": label(p, r.id), "why": why })),
    };
    Ok(p.rows.iter().filter_map(row).collect())
}

/// Pastes a block copied from a spreadsheet (tabs between cells, a line for each row), adding rows as needed.
fn paste(p: &mut Project, row: u64, col: &str, text: &str) -> Result<()> {
    let r0 = p.rows.iter().position(|r| r.id == row).ok_or("That row is no longer in the table.")?;
    let c0 = p.columns.iter().position(|c| c.id == col).ok_or("That column is no longer in the table.")?;
    let text = text.replace("\r\n", "\n");
    let lines: Vec<Vec<&str>> = text.strip_suffix('\n').unwrap_or(&text).split('\n').map(|l| l.split('\t').collect()).collect();
    let wide = lines.iter().map(Vec::len).max().unwrap_or(0);
    if c0 + wide > p.columns.len() {
        return Err(format!("The copied block is {wide} columns wide, and only {} fit from here. Nothing was pasted.", p.columns.len() - c0));
    }
    let more = (r0 + lines.len()).saturating_sub(p.rows.len());
    p.add_rows(more);
    for (i, line) in lines.iter().enumerate() {
        for (j, cell) in line.iter().enumerate() {
            let (id, col) = (p.rows[r0 + i].id, p.columns[c0 + j].id.clone());
            p.set_cell(id, &col, cell)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pmeta-api-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn started(data: Option<PathBuf>) -> Session {
        let mut s = Session::new(data);
        s.handle("new_project", json!({ "title": "T", "measure": "correlation" })).unwrap();
        s
    }

    #[test]
    fn a_change_can_be_undone_redone_and_saved() {
        let dir = temp("undo");
        let mut s = started(Some(dir.join("data")));
        let st = s.handle("set_cells", json!({ "edits": [{ "row": 1, "col": "r", "text": "abc" }] })).unwrap();
        assert_eq!(st["problems"], json!([{ "row": 1, "col": "r" }]));
        assert_eq!(s.handle("undo", Value::Null).unwrap()["problems"], json!([]));
        assert_eq!(s.handle("redo", Value::Null).unwrap()["project"]["rows"][0]["cells"]["r"], "abc");
        assert!(s.handle("save", Value::Null).is_err());
        let path = dir.join("a.pmeta");
        let st = s.handle("save", json!({ "path": path })).unwrap();
        assert_eq!((st["dirty"].clone(), st["file"].clone()), (json!(false), json!("a.pmeta")));
        // Undoing past the save makes it unsaved again; redoing returns to the saved state.
        assert_eq!(s.handle("undo", Value::Null).unwrap()["dirty"], true);
        assert_eq!(s.handle("redo", Value::Null).unwrap()["dirty"], false);
        assert_eq!(s.handle("recent", Value::Null).unwrap(), json!([path]));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_pasted_block_adds_rows_or_changes_nothing() {
        let mut s = started(None);
        let st = s.handle("paste", json!({ "row": 10, "col": "r", "text": ".2\t50\r\n.3\t60\r\n" })).unwrap();
        assert_eq!(st["project"]["rows"].as_array().unwrap().len(), 11);
        assert_eq!(st["project"]["rows"][10]["cells"], json!({ "r": ".3", "n": "60" }));
        assert!(s.handle("paste", json!({ "row": 1, "col": "notes", "text": "a\tb" })).is_err());
        assert_eq!(s.handle("state", Value::Null).unwrap(), st);
    }

    #[test]
    fn effect_sizes_and_the_analysis_come_from_the_table() {
        let mut s = started(None);
        let st = s.handle("add_analysis", json!({ "name": "" })).unwrap();
        assert_eq!(st["project"]["analyses"][0]["name"], "Analysis 1");
        assert!(s.handle("results", json!({ "id": 1 })).unwrap_err().contains("at least 2"));
        let st = s.handle("add_statistic", json!({ "col": "t" })).unwrap();
        assert!(!st["more_statistics"].to_string().contains("\"t\""));
        s.handle("paste", json!({ "row": 1, "col": "r", "text": ".2\t50\n.4\t80\n\t60\t2.5\n.3" })).unwrap();
        let e = s.handle("effects", json!({ "scale": "fisher_z" })).unwrap();
        assert_eq!(e[2]["effect"]["from"], "t and N");
        assert_eq!(s.handle("state", Value::Null).unwrap()["usable"], 3);
        assert_eq!(e[3], json!({ "row": 4, "label": "Row 4", "why": "Still needs N." }));
        let r = s.handle("results", json!({ "id": 1 })).unwrap();
        let a = &r["analysis"];
        assert!(r["forest"]["svg"].as_str().unwrap().starts_with("<svg"));
        assert_eq!((a["settings"]["method"].clone(), a["studies"].as_array().unwrap().len(), a["skipped"].as_array().unwrap().len()), (json!("reml"), 3, 1));
        assert!(s.handle("effects", json!({ "scale": "hedges_g" })).is_err());
        assert_eq!(s.handle("convert", json!({ "from": "d", "value": 0.0 })).unwrap()[0]["value"], 0.0);
    }

    #[test]
    fn plots_tables_and_the_report_are_saved_as_files() {
        let dir = temp("export");
        let mut s = started(None);
        s.handle("add_analysis", json!({ "name": "Main" })).unwrap();
        s.handle("paste", json!({ "row": 1, "col": "r", "text": ".2\t50\n.4\t80\n.1\t60" })).unwrap();
        for (what, name, start) in [
            ("forest", "a.png", &b"\x89PNG"[..]),
            ("forest", "a.svg", b"<svg"),
            ("funnel", "b.pdf", b"%PDF"),
            ("summary", "c.docx", b"PK"),
            ("studies", "d.csv", b"\xEF\xBB\xBFStudy"),
            ("effects", "e.csv", b"\xEF\xBB\xBFstudy"),
        ] {
            let path = dir.join(name);
            s.handle("export", json!({ "id": 1, "what": what, "path": path })).unwrap();
            assert!(std::fs::read(&path).unwrap().starts_with(start), "{name}");
        }
        assert!(s.handle("export", json!({ "id": 1, "what": "forest", "path": dir.join("a.gif") })).is_err());
        let path = dir.join("report.docx");
        assert!(s.handle("export_report", json!({ "path": path })).unwrap_err().contains("empty"));
        let pieces = json!([{ "piece": "heading", "text": "Results" }, { "piece": "paragraph", "analysis": 1 }, { "piece": "forest", "analysis": 1 }]);
        assert!(s.handle("set_report", json!({ "report": [{ "piece": "forest", "analysis": 9 }] })).is_err());
        s.handle("set_report", json!({ "report": pieces })).unwrap();
        assert_eq!(s.handle("report_preview", Value::Null).unwrap()[0]["heading"], "Results");
        s.handle("export_report", json!({ "path": path })).unwrap();
        assert!(std::fs::read(&path).unwrap().starts_with(b"PK"));
        // A report's parts go with their analysis, and undo brings both back.
        assert_eq!(s.handle("delete_analysis", json!({ "id": 1 })).unwrap()["project"]["report"].as_array().unwrap().len(), 1);
        assert_eq!(s.handle("undo", Value::Null).unwrap()["project"]["report"].as_array().unwrap().len(), 3);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_file_is_looked_at_and_then_imported_as_one_step() {
        let dir = temp("import");
        let path = dir.join("s.csv");
        std::fs::write(&path, "Study,r,N,Year\nA,.3,50,2001\nB,.4,60,2010\n").unwrap();
        let mut s = started(None);
        let look = s.handle("import_read", json!({ "path": path, "sheet": null, "header": true })).unwrap();
        assert_eq!((look["rows"].clone(), look["columns"][1]["to"].clone(), look["columns"][3]["numeric"].clone()), (json!(2), json!({ "column": "r" }), json!(true)));
        let map = json!([{ "column": "study" }, { "column": "r" }, { "column": "n" }, { "moderator": "number" }]);
        let st = s.handle("import", json!({ "path": path, "sheet": null, "header": true, "map": map })).unwrap();
        assert_eq!(st["project"]["rows"][1]["cells"], json!({ "study": "B", "r": ".4", "n": "60", "mod1": "2010" }));
        assert_eq!(s.handle("undo", Value::Null).unwrap()["can_undo"], false);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn moderators_and_checks_reach_the_screen_files_and_report() {
        let dir = temp("moderators");
        let mut s = started(None);
        s.handle("add_moderator", json!({ "name": "Country", "kind": "text" })).unwrap();
        s.handle("add_moderator", json!({ "name": "Year", "kind": "number" })).unwrap();
        s.handle("paste", json!({ "row": 1, "col": "r", "text": ".3\t50\tUS\t2001\n.5\t160\tUK\t2010\n-.1\t40\tUS\t2004\n.4\t90\tUK\t2015\n.2\t70\tUS\t2019" })).unwrap();
        let mut a = s.handle("add_analysis", json!({ "name": "Main" })).unwrap()["project"]["analyses"][0].clone();
        let r = s.handle("results", json!({ "id": 1 })).unwrap();
        assert!(r["subgroups"].is_null() && r["regression"].is_null() && r["bubble"].is_null());
        a["settings"]["subgroup"] = json!("mod1");
        a["settings"]["moderators"] = json!(["mod2"]);
        s.handle("update_analysis", a).unwrap();
        let r = s.handle("results", json!({ "id": 1 })).unwrap();
        assert_eq!((r["subgroups"]["rows"].as_array().unwrap().len(), r["regression"]["rows"][1][0].clone()), (2, json!("Year")));
        assert!(r["bubble"]["svg"].as_str().unwrap().starts_with("<svg"));
        let c = s.handle("checks", json!({ "id": 1 })).unwrap();
        assert_eq!((c["leave_one_out"]["rows"].as_array().unwrap().len(), c["influence"]["rows"].as_array().unwrap().len()), (6, 5));

        for (what, file) in [("subgroups", "a.docx"), ("regression", "b.csv"), ("bubble", "c.png"), ("bias", "d.docx"), ("leave_one_out", "e.csv"), ("influence", "f.docx"), ("effects", "g.csv")] {
            s.handle("export", json!({ "id": 1, "what": what, "path": dir.join(file) })).unwrap();
            assert!(dir.join(file).metadata().unwrap().len() > 100, "{file}");
        }
        assert!(s.handle("export", json!({ "id": 1, "what": "bubble", "path": dir.join("c.csv") })).is_err());
        let report = ["subgroups", "regression", "bubble", "bias", "leave_one_out", "influence"].map(|p| json!({ "piece": p, "analysis": 1 }));
        s.handle("set_report", json!({ "report": report })).unwrap();
        assert!(s.handle("report_preview", Value::Null).unwrap().as_array().unwrap().iter().all(|p| p.get("error").is_none()));
        s.handle("save", json!({ "path": dir.join("p.pmeta") })).unwrap();
        s.handle("open", json!({ "path": dir.join("p.pmeta") })).unwrap();
        assert_eq!(s.handle("state", Value::Null).unwrap()["project"]["report"][2], json!({ "piece": "bubble", "analysis": 1 }));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn unsaved_work_is_recovered_after_a_crash() {
        let dir = temp("recovery");
        let mut s = started(Some(dir.clone()));
        s.handle("autosave", Value::Null).unwrap();
        drop(s);
        let mut s = Session::new(Some(dir.clone()));
        // A tick before the person answers must not lose the copy.
        s.handle("autosave", Value::Null).unwrap();
        assert_eq!(s.handle("recovery", Value::Null).unwrap(), "T");
        assert_eq!(s.handle("recover", Value::Null).unwrap()["dirty"], true);
        s.handle("save", json!({ "path": dir.join("kept.pmeta") })).unwrap();
        assert_eq!(s.handle("recovery", Value::Null).unwrap(), Value::Null);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_second_window_leaves_the_first_ones_copy_alone() {
        let dir = temp("two");
        let mut a = started(Some(dir.clone()));
        a.handle("autosave", Value::Null).unwrap();
        let mut b = started(Some(dir.clone()));
        assert_eq!(b.handle("recovery", Value::Null).unwrap(), Value::Null);
        b.handle("set_title", json!({ "title": "Second" })).unwrap();
        b.handle("autosave", Value::Null).unwrap();
        // The second crashes; the first is still open, and a third is offered the second's work.
        drop(b);
        let mut c = Session::new(Some(dir.clone()));
        assert_eq!(c.handle("recovery", Value::Null).unwrap(), "Second");
        a.handle("close", Value::Null).unwrap();
        drop(a);
        drop(c);
        let mut d = Session::new(Some(dir.clone()));
        assert_eq!(d.handle("recovery", Value::Null).unwrap(), "Second");
        drop(d);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_hand_off_becomes_a_new_unsaved_project() {
        let mut s = Session::new(None);
        let example = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/examples/handoff.pmetax");
        let st = s.handle("open", json!({ "path": example })).unwrap();
        assert_eq!((st["dirty"].clone(), st["file"].clone()), (json!(true), Value::Null));
        assert_eq!(st["project"]["rows"][0]["cells"]["study"], "Example Study A");
    }

    #[test]
    fn studies_from_the_reference_manager_are_linked_in_one_step() {
        let dir = temp("exchange");
        let path = dir.join("prism-exchange.json");
        let source = |id: &str, family: &str| json!({ "id": id, "citekey": "", "inclusion": "included", "csl": { "id": id, "type": "book", "title": "T", "author": [{ "family": family }], "issued": { "date-parts": [[2020]] } } });
        let file = json!({ "manifest": { "format": "prism-family-exchange", "version": "1.1", "library_id": "L" }, "sources": [source("1", "Okafor"), source("2", "Novak")], "excerpts": [] });
        std::fs::write(&path, file.to_string()).unwrap();
        let mut s = started(None);
        let look = s.handle("sources_read", json!({ "path": path })).unwrap();
        assert_eq!((look["sources"][1]["citation"]["study"].as_str(), look["sources"][1]["standing"].as_str()), (Some("Novak (2020)"), Some("new")));
        let st = s.handle("sources_add", json!({ "path": path, "ids": ["2"] })).unwrap();
        assert_eq!(st["citations"], json!([{ "study": "Novak (2020)", "about": "Novak. 2020. T" }]));
        let saved = dir.join("p.pmeta");
        s.handle("save", json!({ "path": saved })).unwrap();
        assert_eq!(s.handle("open", json!({ "path": saved })).unwrap()["citations"], st["citations"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
