use crate::{
    Paths, attachments,
    definitions::{self, DefinitionEntry, OpenedDefinition, Summary},
    editor,
    registry::{
        self, Connection, InstallOutcome, NewTicket, Progress, RowsResult, TicketForm,
        TicketSummary,
    },
    report::{self, Report},
    store::{self, Draft, DraftSummary, QRef, SavedRecord, SavedSummary},
};
use kreuzchen_engine::{
    Grading, Input,
    schema::{Definition, Norms},
};
use serde::Serialize;
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

#[derive(Serialize)]
pub struct Graded {
    pub grading: Grading,
    pub text: String,
}

#[tauri::command]
pub fn list_definitions(paths: State<Paths>) -> Vec<DefinitionEntry> {
    definitions::scan_all(&paths.definitions, &paths.registry)
}

#[tauri::command]
pub fn get_definition(
    paths: State<Paths>,
    file: String,
    locked: bool,
) -> Result<OpenedDefinition, String> {
    let (q, hash) = definitions::open(paths.dir(locked), &file)?;
    Ok(OpenedDefinition {
        file,
        hash,
        definition: q.def,
        locked,
    })
}

#[tauri::command]
pub fn grade(
    paths: State<Paths>,
    file: String,
    locked: bool,
    hash: String,
    input: Input,
) -> Result<Graded, String> {
    let (q, current) = definitions::open(paths.dir(locked), &file)?;
    definitions::check_hash(&current, &hash)?;
    let grading = q.grade(&input).map_err(|e| e.to_string())?;
    let text = q.plain_text(&grading);
    Ok(Graded { grading, text })
}

#[tauri::command]
pub fn data_dir(paths: State<Paths>) -> String {
    paths.definitions.to_string_lossy().into_owned()
}

#[tauri::command]
pub fn open_definitions_folder(app: tauri::AppHandle, paths: State<Paths>) -> Result<(), String> {
    app.opener()
        .open_path(paths.definitions.to_string_lossy(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// A stored record with the installed definition it belongs to, if any.
#[derive(Serialize)]
pub struct Opened<T> {
    pub record: T,
    pub current: Option<DefinitionEntry>,
    /// The installed definition differs from the one the record was made with.
    pub outdated: bool,
}

/// A saved result as `Opened`, plus the norm tables of its definition for the PDF profile.
#[derive(Serialize)]
pub struct OpenedResult {
    #[serde(flatten)]
    pub opened: Opened<SavedRecord>,
    /// `None` when the definition is gone, changed since grading, or has no norms.
    pub norms: Option<Norms>,
}

fn with_current<T>(paths: &Paths, record: T, q: &QRef) -> Opened<T> {
    let current =
        definitions::find_by_id(&paths.definitions, &paths.registry, &q.id, Some(&q.hash));
    let outdated = current.as_ref().is_some_and(|c| c.hash != q.hash);
    Opened {
        record,
        current,
        outdated,
    }
}

#[tauri::command]
pub fn save_result(
    paths: State<Paths>,
    record: SavedRecord,
    name: Option<String>,
    draft: Option<String>,
) -> Result<String, String> {
    store::save_finished(
        &paths.results,
        &paths.drafts,
        &record,
        name.as_deref(),
        draft.as_deref(),
    )
}

#[tauri::command]
// Async so reading thousands of records stays off the UI thread; `Result` because it borrows `State`.
pub async fn list_results(paths: State<'_, Paths>) -> Result<Vec<SavedSummary>, String> {
    Ok(store::list(&paths.results))
}

#[tauri::command]
pub fn open_result(paths: State<Paths>, name: String) -> Result<OpenedResult, String> {
    open_saved(&paths, &name)
}

fn open_saved(paths: &Paths, name: &str) -> Result<OpenedResult, String> {
    let record: SavedRecord = store::load(&paths.results, name)?;
    let q = record.questionnaire.clone();
    let opened = with_current(paths, record, &q);
    // Only the version that graded it: other tables would put the saved values on a foreign axis.
    let norms = opened
        .current
        .as_ref()
        .filter(|_| !opened.outdated)
        .and_then(|c| definitions::open(paths.dir(c.locked), &c.file).ok())
        .and_then(|(q, _)| q.def.norms);
    Ok(OpenedResult { opened, norms })
}

#[tauri::command]
pub fn delete_result(paths: State<Paths>, name: String) -> Result<(), String> {
    store::delete(&paths.results, &name)
}

#[tauri::command]
pub fn save_draft(
    paths: State<Paths>,
    name: Option<String>,
    draft: Draft,
) -> Result<String, String> {
    store::save_draft(&paths.drafts, name.as_deref(), &draft)
}

#[tauri::command]
pub fn list_drafts(paths: State<Paths>) -> Vec<DraftSummary> {
    store::list_drafts(&paths.drafts)
}

#[tauri::command]
pub fn open_draft(paths: State<Paths>, name: String) -> Result<Opened<Draft>, String> {
    let draft: Draft = store::load(&paths.drafts, &name)?;
    let q = draft.questionnaire.clone();
    Ok(with_current(&paths, draft, &q))
}

#[tauri::command]
pub fn delete_draft(paths: State<Paths>, name: String) -> Result<(), String> {
    store::delete(&paths.drafts, &name)
}

#[tauri::command]
pub fn migration_problems(
    paths: State<Paths>,
    problems: State<crate::MigrationProblems>,
) -> MigrationReport {
    MigrationReport {
        problems: problems.0.clone(),
        folder: paths.data.to_string_lossy().into_owned(),
    }
}

/// Files the 0.4 upgrade left as they were, and the data folder holding the backup.
#[derive(Serialize)]
pub struct MigrationReport {
    problems: Vec<String>,
    folder: String,
}

#[tauri::command]
// Paths come from OS dialogs; import only accepts valid records.
pub fn export_result(paths: State<Paths>, name: String, dest: String) -> Result<(), String> {
    store::export(&paths.results, &name, Path::new(&dest))
}

#[tauri::command]
// `dest` comes from the OS save dialog. Async, so typesetting stays off the UI thread.
pub async fn export_pdf(report: Report, dest: String) -> Result<(), String> {
    std::fs::write(dest, report::pdf(&report))
        .map_err(|e| format!("PDF konnte nicht gespeichert werden: {e}"))
}

#[tauri::command]
// Rust-side opening needs no opener permission for the webview; only the file-name part of `name` is used.
pub async fn open_pdf(
    app: tauri::AppHandle,
    paths: State<'_, Paths>,
    report: Report,
    name: String,
) -> Result<(), String> {
    let path = write_temp_pdf(&paths.pdf, &name, &report::pdf(&report))
        .map_err(|e| format!("PDF konnte nicht erstellt werden: {e}"))?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|e| format!("PDF konnte nicht geöffnet werden: {e}"))
}

/// Writes `<name>.pdf` into `dir`, or `<name> (n).pdf` when that holds another report.
/// Never overwrites: a viewer may still show the old file (or lock it, on Windows).
/// The same report opened again reuses its file; the folder is emptied on start.
fn write_temp_pdf(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<PathBuf> {
    fs::create_dir_all(dir)?;
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Auswertung");
    for n in 1.. {
        let path = dir.join(match n {
            1 => format!("{stem}.pdf"),
            _ => format!("{stem} ({n}).pdf"),
        });
        match fs::File::create_new(&path) {
            Ok(mut f) => return f.write_all(bytes).map(|()| path),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                if fs::read(&path).is_ok_and(|old| old == bytes) {
                    return Ok(path);
                }
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

#[tauri::command]
// Paths come from OS dialogs; import only accepts valid records.
pub fn import_result(paths: State<Paths>, src: String) -> Result<String, String> {
    store::import(&paths.results, Path::new(&src))
}

#[tauri::command]
pub fn validate_definition(yaml: String) -> Result<Summary, Vec<String>> {
    kreuzchen_engine::load(&yaml)
        .map(|q| definitions::summary(&q))
        .map_err(|errs| errs.iter().map(|e| e.to_string()).collect())
}

#[tauri::command]
pub fn definition_to_yaml(mut def: Definition) -> String {
    kreuzchen_engine::raise_min_app(&mut def);
    kreuzchen_engine::to_yaml(&def)
}

#[tauri::command]
pub fn yaml_to_definition(yaml: String) -> Result<Definition, String> {
    kreuzchen_engine::parse_definition(&yaml).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn grade_draft(yaml: String, input: Input) -> Result<Graded, String> {
    let q = definitions::load_text(&yaml)?;
    let grading = q.grade(&input).map_err(|e| e.to_string())?;
    let text = q.plain_text(&grading);
    Ok(Graded { grading, text })
}

#[tauri::command]
pub fn read_definition_source(
    paths: State<Paths>,
    file: String,
    locked: bool,
) -> Result<String, String> {
    editor::read_source(paths.dir(locked), &file)
}

fn refuse_locked(locked: bool) -> Result<(), String> {
    if locked {
        Err("Fragebögen aus der Bibliothek können nicht geändert werden.".into())
    } else {
        Ok(())
    }
}

#[tauri::command]
pub fn save_definition(
    paths: State<Paths>,
    file: String,
    locked: bool,
    yaml: String,
    expected_hash: Option<String>,
    id_change_confirmed: bool,
) -> Result<String, String> {
    refuse_locked(locked)?;
    editor::save(
        &paths.definitions,
        &paths.registry,
        &file,
        &yaml,
        expected_hash.as_deref(),
        id_change_confirmed,
    )
}

#[tauri::command]
pub fn delete_definition(paths: State<Paths>, file: String, locked: bool) -> Result<(), String> {
    refuse_locked(locked)?;
    editor::delete(&paths.definitions, &file)
}

#[tauri::command]
pub fn duplicate_definition(
    paths: State<Paths>,
    file: String,
    locked: bool,
) -> Result<String, String> {
    editor::duplicate(&paths.definitions, &paths.registry, locked, &file)
}

#[derive(Serialize)]
pub struct ConnectionInfo {
    pub url: String,
    pub user: String,
}

#[tauri::command]
pub fn registry_connection(paths: State<Paths>) -> Option<ConnectionInfo> {
    registry::load_connection(&paths.data).map(|c| ConnectionInfo {
        url: c.url,
        user: c.user,
    })
}

#[tauri::command]
pub async fn registry_connect(
    paths: State<'_, Paths>,
    url: String,
    user: String,
    key: String,
) -> Result<(), String> {
    let c = Connection::new(&url, &user, &key)?;
    registry::fetch_list(&c).await?;
    registry::save_connection(&paths.data, &c)
}

#[tauri::command]
pub fn registry_disconnect(paths: State<Paths>) {
    registry::clear_connection(&paths.data)
}

#[tauri::command]
// Tauri requires `Result` from async commands that borrow `State`; remote errors arrive in `error`.
pub async fn registry_rows(paths: State<'_, Paths>) -> Result<RowsResult, String> {
    let installed = definitions::scan(&paths.registry);
    let c = registry::load_connection(&paths.data);
    Ok(registry::rows_result(c.as_ref(), &installed).await)
}

#[tauri::command]
pub async fn registry_install(
    paths: State<'_, Paths>,
    id: String,
    replace_local: bool,
    on_progress: tauri::ipc::Channel<Progress>,
) -> Result<InstallOutcome, String> {
    let c = registry::load_connection(&paths.data).ok_or(NOT_CONNECTED)?;
    // A closed channel only loses the progress display, never the install.
    registry::install(&c, &paths, &id, replace_local, |p| {
        let _ = on_progress.send(p);
    })
    .await
}

const NOT_CONNECTED: &str = "Kein Bibliotheksserver verbunden.";

/// Sends what the user typed plus metadata; the ticket number on success.
#[tauri::command]
pub async fn send_ticket(
    app: AppHandle,
    paths: State<'_, Paths>,
    form: TicketForm,
    questionnaire: Option<QRef>,
    attachments: Vec<String>,
) -> Result<u64, String> {
    let c = registry::load_connection(&paths.data).ok_or(NOT_CONNECTED)?;
    let version = app.package_info().version.to_string();
    let ticket = NewTicket {
        form: &form,
        questionnaire: questionnaire.as_ref(),
        app_version: &version,
        os: std::env::consts::OS,
        attachments: &attachments,
    };
    registry::send_ticket(&c, &ticket).await
}

/// Size and type (by content) of picked files, before anything is sent.
#[tauri::command]
pub fn inspect_attachments(paths: Vec<String>) -> Vec<attachments::FileCheck> {
    paths
        .iter()
        .map(|p| attachments::check_file(std::path::Path::new(p)))
        .collect()
}

/// Uploads one file for the next ticket; `on_progress` gets the bytes sent so far.
#[tauri::command]
pub async fn upload_attachment(
    paths: State<'_, Paths>,
    path: String,
    on_progress: tauri::ipc::Channel<u64>,
) -> Result<attachments::Attachment<String>, String> {
    let c = registry::load_connection(&paths.data).ok_or(NOT_CONNECTED)?;
    attachments::upload_attachment(&c, std::path::Path::new(&path), move |n| {
        let _ = on_progress.send(n);
    })
    .await
}

/// Saves attachment `n` of the practice's own ticket `ticket` to `dest`.
#[tauri::command]
pub async fn download_attachment(
    paths: State<'_, Paths>,
    ticket: u64,
    n: u64,
    dest: String,
) -> Result<(), String> {
    let c = registry::load_connection(&paths.data).ok_or(NOT_CONNECTED)?;
    let bytes = attachments::download_attachment(&c, ticket, n).await?;
    fs::write(&dest, bytes).map_err(|e| format!("Speichern fehlgeschlagen: {e}"))
}

#[tauri::command]
pub async fn list_tickets(paths: State<'_, Paths>) -> Result<Vec<TicketSummary>, String> {
    let c = registry::load_connection(&paths.data).ok_or(NOT_CONNECTED)?;
    registry::list_tickets(&c).await
}

/// Only the typed text goes out, nothing else.
#[tauri::command]
pub async fn reply_ticket(
    paths: State<'_, Paths>,
    id: u64,
    message: String,
) -> Result<TicketSummary, String> {
    let c = registry::load_connection(&paths.data).ok_or(NOT_CONNECTED)?;
    registry::reply_ticket(&c, id, &message).await
}

#[tauri::command]
pub fn registry_remove(paths: State<Paths>, file: String) -> Result<(), String> {
    registry::remove(&paths.registry, &file)
}

#[cfg(test)]
mod tests {
    use super::{definitions, open_saved, refuse_locked, with_current, write_temp_pdf};
    use crate::{
        Paths,
        store::{self, QRef},
    };
    use kreuzchen_engine::Input;
    use std::{collections::BTreeMap, fs};

    #[test]
    fn opened_draft_tracks_changed_and_removed_definition() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path();
        let paths = Paths {
            data: p.into(),
            definitions: p.join("definitions"),
            results: p.join("results"),
            drafts: p.join("drafts"),
            registry: p.join("registry"),
            pdf: p.join("pdf"),
        };
        fs::create_dir(&paths.definitions).unwrap();
        fs::create_dir(&paths.registry).unwrap();
        let yaml = include_str!("../../examples/definitions/beispiel.yaml");
        let file = paths.definitions.join("beispiel.yaml");
        fs::write(&file, yaml).unwrap();
        let hash = crate::definitions::scan(&paths.definitions)[0].hash.clone();
        let q = |hash: &str| QRef {
            id: "beispiel".into(),
            title: "Beispiel".into(),
            version: "1".into(),
            hash: hash.into(),
        };

        let same = with_current(&paths, (), &q(&hash));
        assert_eq!(same.current.unwrap().file, "beispiel.yaml");
        assert!(!same.outdated);

        let changed = with_current(&paths, (), &q("alt"));
        assert!(changed.current.is_some() && changed.outdated);

        fs::remove_file(&file).unwrap();
        let gone = with_current(&paths, (), &q(&hash));
        assert!(gone.current.is_none() && !gone.outdated);
    }

    #[test]
    fn saved_result_brings_the_norms_of_the_unchanged_definition() {
        let tmp = tempfile::tempdir().unwrap();
        let paths = Paths {
            data: tmp.path().into(),
            definitions: tmp.path().join("definitions"),
            results: tmp.path().join("results"),
            drafts: tmp.path().join("drafts"),
            registry: tmp.path().join("registry"),
            pdf: tmp.path().join("pdf"),
        };
        for dir in [&paths.definitions, &paths.results, &paths.registry] {
            fs::create_dir_all(dir).unwrap();
        }
        let yaml = include_str!("../../examples/definitions/beispiel_normen.yaml");
        let def = paths.definitions.join("beispiel_normen.yaml");
        fs::write(&def, yaml).unwrap();
        let q = kreuzchen_engine::load(yaml).unwrap();
        let input = Input {
            fields: BTreeMap::new(),
            answers: BTreeMap::new(),
        };
        let (_, hash) = definitions::open(&paths.definitions, "beispiel_normen.yaml").unwrap();
        let save = |hash: &str| {
            let record: store::SavedRecord = serde_json::from_value(serde_json::json!({
                "format": 1, "subject_id": "K", "created_at": "2026-11-17T14:30:00",
                "questionnaire": { "id": "beispiel_normen", "title": "B", "version": "1", "hash": hash },
                "input": input, "grading": q.grade(&input).unwrap(), "text": "",
            }))
            .unwrap();
            store::save(&paths.results, &record).unwrap()
        };
        let same = save(&hash);
        let changed = save("alt");

        assert_eq!(open_saved(&paths, &same).unwrap().norms, q.def.norms);
        // Saved values come from the old tables; the new ones must not frame them.
        let opened = open_saved(&paths, &changed).unwrap();
        assert!(opened.opened.outdated);
        assert_eq!(opened.norms, None);

        fs::remove_file(def).unwrap();
        assert_eq!(open_saved(&paths, &same).unwrap().norms, None);
    }

    #[test]
    fn locked_save_and_delete_are_refused() {
        assert_eq!(
            refuse_locked(true),
            Err("Fragebögen aus der Bibliothek können nicht geändert werden.".into())
        );
        assert_eq!(refuse_locked(false), Ok(()));
    }

    #[test]
    fn temp_pdf_keeps_other_reports_and_reuses_its_own() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("pdf");

        // Two evaluations of the same subject id and questionnaire share a name.
        let a = write_temp_pdf(&dir, "K – Test.pdf", b"child A").unwrap();
        let b = write_temp_pdf(&dir, "K – Test.pdf", b"child B").unwrap();
        assert_eq!(a, dir.join("K – Test.pdf"));
        assert_eq!(b, dir.join("K – Test (2).pdf"));
        assert_eq!(fs::read(&a).unwrap(), b"child A");
        assert_eq!(fs::read(&b).unwrap(), b"child B");

        assert_eq!(write_temp_pdf(&dir, "K – Test.pdf", b"child B").unwrap(), b);
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 2);
    }

    #[test]
    fn temp_pdf_stays_in_its_folder() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("pdf");
        let escaped = write_temp_pdf(&dir, "../../böse.pdf", b"x").unwrap();
        assert_eq!(escaped, dir.join("böse.pdf"));
        assert_eq!(
            write_temp_pdf(&dir, "..", b"x").unwrap(),
            dir.join("Auswertung.pdf")
        );
    }

    #[test]
    fn temp_pdf_skips_a_name_it_cannot_read() {
        let tmp = tempfile::tempdir().unwrap();
        // A directory stands in for a file a viewer keeps locked.
        fs::create_dir_all(tmp.path().join("K.pdf")).unwrap();
        let path = write_temp_pdf(tmp.path(), "K.pdf", b"x").unwrap();
        assert_eq!(path, tmp.path().join("K (2).pdf"));
    }
}
