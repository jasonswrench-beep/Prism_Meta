//! Project files (`.pmeta`): JSON with a format name and version, so any later version can tell what it is opening.
//! Described in docs/file-formats.md.

use std::io::Write;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::project::Project;
use crate::Result;

const FORMAT: &str = "prism-meta-project";
const VERSION: u32 = 1;

#[derive(Serialize)]
struct Out<'a> {
    format: &'a str,
    version: u32,
    saved_by: &'a str,
    project: &'a Project,
}

#[derive(Deserialize)]
struct In {
    project: Project,
}

/// Reads the format name and version of any of Prism Meta's JSON files, and refuses other files and newer versions.
pub(crate) fn check_header(bytes: &[u8], format: &str, version: u32, what: &str) -> Result<()> {
    #[derive(Deserialize)]
    struct Header {
        format: String,
        version: u32,
    }
    let wrong = || format!("This file isn't a {what}, or it is damaged.");
    let h: Header = serde_json::from_slice(bytes).map_err(|_| wrong())?;
    if h.format != format {
        return Err(wrong());
    }
    if h.version > version {
        return Err(format!("This {what} was made for a newer version of Prism Meta. Update Prism Meta to open it."));
    }
    Ok(())
}

pub fn from_bytes(bytes: &[u8]) -> Result<Project> {
    check_header(bytes, FORMAT, VERSION, "Prism Meta project")?;
    let file: In = serde_json::from_slice(bytes).map_err(|_| "This Prism Meta project is damaged and can't be opened.".to_string())?;
    file.project.check()?;
    Ok(file.project)
}

pub fn open(path: &Path) -> Result<Project> {
    from_bytes(&std::fs::read(path).map_err(|e| format!("The project couldn't be read: {e}"))?)
}

/// Writes beside the file and then swaps it in, so a failure partway never damages the copy already there.
pub fn save(project: &Project, path: &Path) -> Result<()> {
    let out = Out { format: FORMAT, version: VERSION, saved_by: env!("CARGO_PKG_VERSION"), project };
    let bytes = serde_json::to_vec_pretty(&out).map_err(|e| e.to_string())?;
    let mut name = path.file_name().ok_or("Choose a file name.")?.to_os_string();
    name.push(".saving");
    let temp = path.with_file_name(name);
    let write = || -> std::io::Result<()> {
        let mut f = std::fs::File::create(&temp)?;
        f.write_all(&bytes)?;
        f.sync_all()?;
        std::fs::rename(&temp, path)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&temp);
        format!("The project couldn't be saved: {e}")
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::Measure;

    #[test]
    fn a_saved_project_opens_the_same() {
        let dir = std::env::temp_dir().join(format!("pmeta-files-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("Études.pmeta");
        let mut p = Project::new("Self-disclosure", Measure::Correlation);
        p.set_cell(1, "r", ".450").unwrap();
        save(&p, &path).unwrap();
        save(&p, &path).unwrap();
        assert_eq!(open(&path).unwrap(), p);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn other_newer_and_damaged_files_are_refused() {
        let newer = br#"{"format":"prism-meta-project","version":99,"something":"else"}"#;
        assert!(from_bytes(newer).unwrap_err().contains("newer version"));
        assert!(from_bytes(b"{}").unwrap_err().contains("isn't"));
        assert!(from_bytes(b"\x00\x01").unwrap_err().contains("isn't"));
        let stray = br#"{"format":"prism-meta-project","version":1,"project":{"title":"","measure":"correlation","columns":[],"rows":[{"id":1,"cells":{"x":"1"}}]}}"#;
        assert!(from_bytes(stray).unwrap_err().contains("damaged"));
    }
}
