//! The export's commands: shells only. What they do is in `exporting/`, where the tests reach it.
//! The page never gets a path: a folder is chosen in the system's own window (`choose_place`, with
//! `exports`) and opened by the app.
use crate::{
    exporting::{ExportView, Exporter, Reply, Start, Started, Status},
    intake::engine::Intake,
    intake_commands::Open,
};
use std::sync::Arc;
use tauri::State;

type Shared<'a> = State<'a, Arc<Exporter>>;

/// Runs `job` off the window's thread. An error: the records are not open.
async fn on<T: Send + 'static>(open: &Open, job: impl FnOnce(Arc<Intake>) -> T + Send + 'static) -> Result<T, ()> {
    let intake = Arc::clone(open.get().ok_or(())?);
    tauri::async_runtime::spawn_blocking(move || job(intake)).await.map_err(|_| ())
}

#[tauri::command]
pub async fn export_look(open: State<'_, Open>, exporter: Shared<'_>, year: i32) -> Result<Reply<ExportView>, ()> {
    let exporter = Arc::clone(&exporter);
    on(&open, move |intake| exporter.look(&intake, year)).await
}

/// The plan is made before this answers; the files are written on a thread of their own.
#[tauri::command(rename_all = "snake_case")]
pub async fn export_start(open: State<'_, Open>, exporter: Shared<'_>, year: i32, seen: String, only_sums: bool, open_ok: bool) -> Result<Started, ()> {
    let exporter = Arc::clone(&exporter);
    on(&open, move |intake| exporter.start(&intake, Start { year, seen, only_sums, open_ok })).await
}

#[tauri::command]
pub async fn export_status(exporter: Shared<'_>) -> Result<Status, ()> { Ok(exporter.status()) }

#[tauri::command]
pub async fn export_stop(exporter: Shared<'_>) -> Result<Status, ()> {
    exporter.stop();
    Ok(exporter.status())
}

/// Opens the folder of a year in the file manager.
#[tauri::command]
pub async fn export_folder(open: State<'_, Open>, exporter: Shared<'_>, year: i32, number: u32) -> Result<Started, ()> {
    let exporter = Arc::clone(&exporter);
    on(&open, move |intake| match exporter.open_folder(&intake, year, number) {
        Ok(()) => Started::default(),
        Err(code) => Started { code: Some(code), ..Started::default() },
    })
    .await
}
