//! Intake's commands and its start: thin wrappers. A folder is chosen in the system's own window,
//! so the page never holds a path.
use crate::{
    exporting::files::{self, Pc, Roots},
    filing::Ask,
    intake::{
        engine::{self, Chosen, Intake, SettingsView, Status, Which},
        listing::DocumentRow,
        pictures,
        questions::{Done, OnlyHere, Question, Reply},
        read::Pdfium,
        Code, Desk, Shared,
    },
    recycle,
    worker::Worker,
};
use serde::Serialize;
use std::{path::PathBuf, sync::{atomic::{AtomicBool, Ordering}, Arc, OnceLock}, time::{Duration, Instant, SystemTime, UNIX_EPOCH}};
use tauri::{App, Manager, State, WebviewWindow};

/// The intake of the records, once they are open.
pub type Open = Arc<OnceLock<Arc<Intake>>>;

/// Set while a restore runs: the intake that opens meanwhile holds its backups until the restore has put its places in order,
/// so that no backup thins the files the restore stands on before they are marked (W5-first-start 10 A).
#[derive(Clone, Default)]
pub struct RestoreHold(Arc<AtomicBool>);

/// Lets the hold go when the restore command ends, whatever way it ends.
pub struct Holding(Arc<AtomicBool>);
impl Drop for Holding {
    fn drop(&mut self) { self.0.store(false, Ordering::SeqCst); }
}

impl RestoreHold {
    pub fn hold(&self) -> Holding {
        self.0.store(true, Ordering::SeqCst);
        Holding(Arc::clone(&self.0))
    }
}

/// However it ends, a hold is let go of after this: the restore's own release is the end of it, this is for the one that fails.
const HOLD: Duration = Duration::from_secs(60);

/// An intake that opens while a restore runs holds its backups.
fn hold_if_restoring(intake: &Intake, hold: &AtomicBool) {
    if hold.load(Ordering::SeqCst) { intake.hold_backups(Instant::now() + HOLD); }
}

/// Starts intake when the records open.
pub fn at_open(app: &App, worker: &Worker, open: &Open, hold: &RestoreHold, records: PathBuf) -> tauri::Result<()> {
    let library = app.path().resource_dir()?.join(if cfg!(windows) { "pdfium.dll" } else { "libpdfium.dylib" });
    // The rule of the exports: Documents, unless that lies in OneDrive. Where Documents is now, whatever the
    // rule says, tells intake whether Windows has moved it since the inbox was made.
    let roots = Roots { documents: app.path().document_dir().ok(), home: app.path().home_dir().ok() };
    let inbox = files::default_inbox(&Pc, &roots);
    let documents_inbox = roots.documents.map(|documents| documents.join(files::inbox_name()));
    let (books, open, hold) = (worker.clone(), Arc::clone(open), Arc::clone(&hold.0));
    worker.on_open(move |docs, id| {
        let clock = || SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        let shared = Shared::new(docs, Desk::new(Box::new(books.clone())), Box::new(clock));
        let intake = Intake::open(Arc::new(shared), &records, id, inbox.as_deref(), Box::new(Pdfium::load(&library)), engine::on_disk());
        intake.set_bin(Box::new(recycle::OsBin));
        if let Some(path) = documents_inbox.clone() { intake.set_documents_inbox(path); }
        hold_if_restoring(&intake, &hold);
        if open.set(Arc::clone(&intake)).is_ok() {
            intake.spawn();
        }
    });
    Ok(())
}

/// An answer, or why there is none.
#[derive(Serialize)]
#[serde(untagged)]
pub enum Or<T> {
    Answer(T),
    Code { code: Code },
    /// The inbox he chose is copied to the internet by `service`: he is asked, and `use_place_anyway` is his yes.
    Asked { code: Code, service: &'static str },
}
impl From<Chosen> for Or<SettingsView> {
    fn from(chosen: Chosen) -> Self {
        match chosen {
            Chosen::Done(view) => Or::Answer(view),
            Chosen::Refused(code) => Or::Code { code },
            Chosen::Asked(service) => Or::Asked { code: Code::PlaceSynced, service },
        }
    }
}
impl<T> From<Result<T, Code>> for Or<T> {
    fn from(result: Result<T, Code>) -> Or<T> { result.map_or_else(|code| Or::Code { code }, Or::Answer) }
}

/// Runs `job` off the window's thread. An error: the records are not open.
pub(crate) async fn with<T: Send + 'static>(open: &Open, job: impl FnOnce(&Intake) -> T + Send + 'static) -> Result<T, ()> {
    let intake = Arc::clone(open.get().ok_or(())?);
    tauri::async_runtime::spawn_blocking(move || job(&intake)).await.map_err(|_| ())
}

#[tauri::command]
pub async fn intake_status(open: State<'_, Open>) -> Result<Status, ()> { with(&open, Intake::status).await }
#[tauri::command]
pub async fn documents(open: State<'_, Open>) -> Result<Vec<DocumentRow>, ()> { with(&open, Intake::documents).await }

#[derive(Serialize)]
pub struct Added { code: Code }

#[tauri::command]
pub async fn add_files(window: WebviewWindow, open: State<'_, Open>) -> Result<Added, ()> {
    let chosen = rfd::AsyncFileDialog::new().set_parent(&window).pick_files().await;
    let Some(chosen) = chosen else { return Ok(Added { code: Code::NothingChosen }) };
    let paths: Vec<PathBuf> = chosen.iter().map(|file| file.path().to_path_buf()).collect();
    with(&open, move |intake| intake.add(paths)).await?;
    Ok(Added { code: Code::Started })
}

#[tauri::command]
pub async fn look_now(open: State<'_, Open>) -> Result<Status, ()> {
    with(&open, |intake| {
        intake.look_now();
        intake.status()
    }).await
}
/// "Dismiss" beside a file that was not taken; `dismiss` is what its line carried.
#[tauri::command]
pub async fn dismiss_dropped(open: State<'_, Open>, dismiss: String) -> Result<Status, ()> {
    with(&open, move |intake| {
        intake.dismiss(&dismiss);
        intake.status()
    }).await
}
#[tauri::command]
pub async fn set_paused(open: State<'_, Open>, paused: bool) -> Result<Or<Status>, ()> {
    with(&open, move |intake| intake.set_paused(paused).map(|_| intake.status()).into()).await
}
#[tauri::command]
pub async fn settings(open: State<'_, Open>) -> Result<SettingsView, ()> { with(&open, Intake::settings).await }

#[tauri::command]
pub async fn choose_place(window: WebviewWindow, open: State<'_, Open>, which: Which) -> Result<Or<SettingsView>, ()> {
    let chosen = rfd::AsyncFileDialog::new().set_parent(&window).pick_folder().await;
    let Some(chosen) = chosen else { return Ok(Or::Code { code: Code::NothingChosen }) };
    let path = chosen.path().to_path_buf();
    with(&open, move |intake| Or::from(intake.choose_checked(which, &path))).await
}
/// His yes to the question `choose_place` asked: the folder it kept, which the page never held.
#[tauri::command]
pub async fn use_place_anyway(open: State<'_, Open>) -> Result<Or<SettingsView>, ()> {
    with(&open, |intake| Or::from(intake.choose_pending())).await
}
/// Only the watched folder can be given up.
#[tauri::command]
pub async fn forget_place(open: State<'_, Open>, which: Which) -> Result<Or<SettingsView>, ()> {
    if which != Which::Watched { return Ok(Or::Code { code: Code::WrongState }); }
    with(&open, |intake| intake.forget_watched().into()).await
}
#[tauri::command]
pub async fn set_empty_inbox(open: State<'_, Open>, on: bool) -> Result<Or<SettingsView>, ()> {
    with(&open, move |intake| intake.set_empty_inbox(on).into()).await
}

#[tauri::command]
pub async fn questions(open: State<'_, Open>) -> Result<Vec<Question>, ()> { with(&open, Intake::questions).await }
#[tauri::command]
pub async fn answer(open: State<'_, Open>, id: String, ask: String, answer: Reply) -> Result<Done, ()> {
    with(&open, move |intake| intake.answer(&id, &ask, answer)).await
}
/// `year`: the year he is sorting, if he is; `seen`: the other years' figures he has read.
#[tauri::command]
pub async fn remove_document(open: State<'_, Open>, id: String, year: Option<i32>, seen: Option<String>) -> Result<Done, ()> {
    with(&open, move |intake| match year {
        Some(year) => intake.sorting(Ask::Remove { document: id }, year, seen),
        None => intake.remove_document_seen(&id, seen),
    }).await
}
#[tauri::command]
pub async fn only_here(open: State<'_, Open>, id: String) -> Result<Option<OnlyHere>, ()> {
    with(&open, move |intake| intake.only_here(&id)).await
}
#[tauri::command]
pub async fn count_again(open: State<'_, Open>, id: String, ask: Option<String>, year: Option<i32>, seen: Option<String>) -> Result<Done, ()> {
    with(&open, move |intake| intake.count_again_seen(&id, ask.as_deref(), year, seen)).await
}
#[tauri::command]
pub async fn undo(open: State<'_, Open>, click: String, year: Option<i32>, seen: Option<String>) -> Result<Done, ()> {
    with(&open, move |intake| match year {
        Some(year) => intake.sorting(Ask::Undo { click }, year, seen),
        None => intake.undo_seen(&click, seen),
    }).await
}

#[tauri::command]
pub async fn page_image(open: State<'_, Open>, document: String, page: u32, width: u32) -> Result<tauri::ipc::Response, ()> {
    with(&open, move |intake| pictures::picture_answer(intake.page_image(&document, page, width))).await
}
#[tauri::command]
pub async fn table_rows(open: State<'_, Open>, document: String, row: u32) -> Result<serde_json::Value, ()> {
    with(&open, move |intake| pictures::rows_answer(intake.table_rows(&document, row))).await
}

// Not `async`: such a command runs on the window's thread, in the order the page sent them and
// before the window can close, so the last text is the one that stands (W3 A9). It only puts the
// text in a box; another thread writes it, so the window never waits for the disk.
#[tauri::command]
pub fn remember(open: State<'_, Open>, text: String) -> Result<Or<()>, ()> {
    Ok(open.get().ok_or(())?.remember_page(&text).into())
}
#[tauri::command]
pub async fn remembered(open: State<'_, Open>) -> Result<Or<Option<String>>, ()> { with(&open, |intake| intake.remembered_page().into()).await }

#[tauri::command]
pub async fn backup_now(open: State<'_, Open>) -> Result<Status, ()> {
    with(&open, |intake| {
        intake.backup_now();
        intake.status()
    }).await
}
#[tauri::command]
pub async fn check_backup(open: State<'_, Open>) -> Result<Status, ()> {
    with(&open, |intake| {
        intake.check_backup();
        intake.status()
    }).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intake::{fixture::Home, read::Pdfium};

    #[test]
    fn an_intake_that_opens_during_a_restore_holds_its_backups_until_the_restore_lets_go() {
        let home = Home::new();
        let open = |home: &Home| Intake::open(Arc::new(home.shared()), &home.dir.path().join("records"), home.id, Some(&home.inbox()), Box::new(Pdfium::load(std::path::Path::new("nowhere"))), engine::on_disk());
        let (hold, folder) = (RestoreHold::default(), home.dir.path().join("stick"));
        std::fs::create_dir(&folder).expect("makes");
        open(&home).choose(Which::Backup, &folder).expect("chosen");
        let holding = hold.hold();
        let during = open(&home);
        hold_if_restoring(&during, &hold.0);
        during.backup_now();
        assert!(!during.turn_backup(), "a restore is running: the turn that spawn starts makes no backup");
        drop(holding);
        let after = open(&home);
        hold_if_restoring(&after, &hold.0);
        after.backup_now();
        assert!(after.turn_backup(), "the command ended, whatever way: an intake that opens later is not held");
        during.release_backups();
        during.backup_now();
        assert!(during.turn_backup(), "and the one that was held goes on once released");
    }
}
