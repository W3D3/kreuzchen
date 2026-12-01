use std::{
    fs,
    path::{Path, PathBuf},
};
mod attachments;
mod commands;
mod definitions;
mod editor;
mod migrate;
mod registry;
pub mod report;
mod store;

use tauri::Manager;

/// Files the 0.4 upgrade on this start left as they were, for the banner.
pub struct MigrationProblems(pub Vec<String>);

pub struct Paths {
    /// App data folder; holds `registry.json`.
    pub data: PathBuf,
    pub definitions: PathBuf,
    pub results: PathBuf,
    pub drafts: PathBuf,
    pub registry: PathBuf,
    /// PDFs handed to the system viewer; emptied on every start.
    pub pdf: PathBuf,
}

impl Paths {
    /// The registry folder for locked entries, else the local definitions folder.
    pub fn dir(&self, locked: bool) -> &Path {
        if locked {
            &self.registry
        } else {
            &self.definitions
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_process::init())
        // The window starts hidden (tauri.conf.json) and shows once the page has painted
        // in its theme, so there is no white flash on start.
        .on_page_load(|webview, payload| {
            if payload.event() == tauri::webview::PageLoadEvent::Finished {
                let _ = webview.window().show();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_definitions,
            commands::get_definition,
            commands::grade,
            commands::data_dir,
            commands::open_definitions_folder,
            commands::save_result,
            commands::list_results,
            commands::open_result,
            commands::delete_result,
            commands::export_result,
            commands::export_pdf,
            commands::open_pdf,
            commands::import_result,
            commands::save_draft,
            commands::list_drafts,
            commands::open_draft,
            commands::delete_draft,
            commands::validate_definition,
            commands::definition_to_yaml,
            commands::yaml_to_definition,
            commands::grade_draft,
            commands::read_definition_source,
            commands::save_definition,
            commands::delete_definition,
            commands::duplicate_definition,
            commands::registry_connection,
            commands::registry_connect,
            commands::registry_disconnect,
            commands::registry_rows,
            commands::registry_install,
            commands::registry_remove,
            commands::send_ticket,
            commands::list_tickets,
            commands::reply_ticket,
            commands::inspect_attachments,
            commands::upload_attachment,
            commands::download_attachment,
            commands::migration_problems,
        ])
        .setup(|app| {
            #[cfg(desktop)]
            app.handle()
                .plugin(tauri_plugin_updater::Builder::new().build())?;
            let base = app.path().app_data_dir()?;
            let problems = migrate::run(&base);
            problems.iter().for_each(|p| eprintln!("migration: {p}"));
            app.manage(MigrationProblems(problems));
            let paths = Paths {
                definitions: base.join("definitions"),
                results: base.join("results"),
                drafts: base.join("drafts"),
                registry: base.join("registry"),
                data: base,
                pdf: app.path().app_cache_dir()?.join("pdf"),
            };
            // A PDF still open in a locking viewer survives until the next start.
            let _ = fs::remove_dir_all(&paths.pdf);
            fs::create_dir_all(&paths.definitions)?;
            fs::create_dir_all(&paths.results)?;
            fs::create_dir_all(&paths.drafts)?;
            fs::create_dir_all(&paths.registry)?;
            app.manage(paths);
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
