//! The Prism Meta desktop app: a window around the React interface, with one door to the engine.
//!
//! The interface calls `invoke('call', { cmd, args })`, which goes to the same command layer the tests and the browser
//! test server use (crates/meta-api). Nothing here decides anything.
//!
//! `prism-meta <file>` opens a project (.pmeta) or data handed over by another program (.pmetax). A Mac hands files over in
//! an event of its own, at the start or while the app is running.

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

/// A file the person asked for that the interface hasn't opened yet.
struct Asked(Mutex<Option<String>>);

fn known(path: PathBuf) -> Option<String> {
    let ours = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("pmeta") || e.eq_ignore_ascii_case("pmetax"));
    ours.then(|| path.to_string_lossy().into_owned())
}

/// The file to open, if any: a double-clicked project, or a hand-off from another program. Each is given out once.
#[tauri::command]
fn opened_with(asked: State<'_, Asked>) -> Option<String> {
    asked.0.lock().unwrap_or_else(|e| e.into_inner()).take()
}

/// Tauri's usual Mac menu, except that Quit closes the window, so it asks about unsaved work as the close button does.
#[cfg(target_os = "macos")]
fn mac_menu(handle: &tauri::AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, MenuItem};
    let menu = Menu::default(handle)?;
    if let Some(app) = menu.items()?.first().and_then(|m| m.as_submenu()) {
        app.remove_at(app.items()?.len() - 1)?;
        app.append(&MenuItem::with_id(handle, "quit", "Quit Prism Meta", true, Some("Cmd+Q"))?)?;
    }
    Ok(menu)
}

fn main() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(mac_menu).on_menu_event(|handle, event| {
        if event.id() == "quit" {
            if let Some(window) = handle.get_webview_window("main") {
                let _ = window.close();
            }
        }
    });
    let app = builder
        .manage(Asked(Mutex::new(std::env::args_os().skip(1).map(PathBuf::from).find_map(known))))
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
    app.run(|handle, event| match event {
        // Shutting the computer down can end the program without the question about unsaved work, so keep a copy.
        RunEvent::Exit => autosave(handle),
        #[cfg(target_os = "macos")]
        RunEvent::Opened { urls } => {
            if let Some(file) = urls.iter().filter_map(|u| u.to_file_path().ok()).find_map(known) {
                *handle.state::<Asked>().0.lock().unwrap_or_else(|e| e.into_inner()) = Some(file);
                // The interface asks for the file when it starts; one that is already running is told to ask again.
                let _ = tauri::Emitter::emit(handle, "file-asked", ());
            }
        }
        _ => {}
    });
}

fn autosave(handle: &tauri::AppHandle) {
    if let Some(engine) = handle.try_state::<Engine>() {
        let _ = engine.session().handle("autosave", Value::Null);
    }
}
