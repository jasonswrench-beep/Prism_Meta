//! The Prism Meta desktop app: a window around the React interface, with one door to the engine.
//!
//! The interface calls `invoke('call', { cmd, args })`, which goes to the same command layer the tests and the browser
//! test server use (crates/meta-api). Nothing here decides anything.
//!
//! `prism-meta <file>` opens a project (.pmeta) or data handed over by another program (.pmetax).

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

use meta_api::Session;
use serde_json::Value;
use tauri::{Manager, RunEvent, State};

struct Engine(Mutex<Session>);

impl Engine {
    fn session(&self) -> MutexGuard<'_, Session> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Runs one engine command. Async so a long one never freezes the window.
#[tauri::command]
async fn call(cmd: String, args: Option<Value>, engine: State<'_, Engine>) -> Result<Value, String> {
    engine.session().handle(&cmd, args.unwrap_or(Value::Null))
}

/// The file Prism Meta was started with, if any: a double-clicked project, or a hand-off from another program.
#[tauri::command]
fn opened_with() -> Option<String> {
    let known = |p: &PathBuf| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("pmeta") || e.eq_ignore_ascii_case("pmetax"));
    std::env::args_os().skip(1).map(PathBuf::from).find(known).map(|p| p.to_string_lossy().into_owned())
}

fn main() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            app.manage(Engine(Mutex::new(Session::new(app.path().app_local_data_dir().ok()))));
            let handle = app.handle().clone();
            std::thread::spawn(move || loop {
                std::thread::sleep(std::time::Duration::from_secs(30));
                autosave(&handle);
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![call, opened_with])
        .build(tauri::generate_context!())
        .expect("the Prism Meta window could not start");
    app.run(|handle, event| {
        // Shutting the computer down can end the program without the question about unsaved work, so keep a copy.
        if let RunEvent::Exit = event {
            autosave(handle);
        }
    });
}

fn autosave(handle: &tauri::AppHandle) {
    if let Some(engine) = handle.try_state::<Engine>() {
        let _ = engine.session().handle("autosave", Value::Null);
    }
}
