//! The commands of the first start: thin wrappers (docs/specs/W5-first-start.md 5.5). No answer holds a path, a letter, the
//! name of a drive or an account.
use crate::{
    first::Drive,
    intake::{engine::Intake, Code},
    intake_commands::{with, Open, Or},
};
use serde::Serialize;
use std::sync::Arc;
use tauri::State;

/// What a look found, and nothing else: no path, letter, name of a drive or account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Looked { Missing, NotReady, Several, NotRecognised, Ready, Working }

/// What one press came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "result", rename_all = "snake_case")]
pub enum Used {
    /// Both places are set, and the first backup is asked for.
    Done,
    /// Nothing was made: the drive is not ready, or another press is at work.
    State { state: Looked },
    Refused {
        code: Code,
        /// A sheet number, or one of the two folder names; nothing else.
        #[serde(skip_serializing_if = "Option::is_none")]
        about: Option<String>,
    },
}

/// Where the first steps stand: 3, or 0 for finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct FirstView { pub step: u8 }

/// Whether the page opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Page { pub opened: bool }

pub fn view(intake: &Intake) -> FirstView { FirstView { step: intake.first_step() } }

pub fn at(intake: &Intake, step: u8) -> Or<FirstView> { intake.first_at(step).map(|()| FirstView { step }).into() }

/// Hands the one address to the system. Anything else it is asked for is not its business: it takes no argument.
pub fn page(hand_over: impl FnOnce() -> bool) -> Page { Page { opened: hand_over() } }

#[cfg(windows)]
fn open_google_page() -> bool { crate::webview::open_google_page() }
#[cfg(not(windows))]
fn open_google_page() -> bool { false }

#[tauri::command]
pub async fn first_view(open: State<'_, Open>) -> Result<FirstView, ()> { with(&open, view).await }

#[tauri::command]
pub async fn first_at(open: State<'_, Open>, step: u8) -> Result<Or<FirstView>, ()> { with(&open, move |intake| at(intake, step)).await }

#[tauri::command]
pub async fn drive_look(drive: State<'_, Arc<Drive>>) -> Result<Looked, ()> {
    let drive = Arc::clone(&drive);
    tauri::async_runtime::spawn_blocking(move || drive.look()).await.map_err(|_| ())
}

#[tauri::command]
pub async fn drive_use(open: State<'_, Open>, drive: State<'_, Arc<Drive>>, anyway: bool) -> Result<Used, ()> {
    let drive = Arc::clone(&drive);
    with(&open, move |intake| drive.use_drive(intake, anyway)).await
}

#[tauri::command]
pub async fn google_page() -> Result<Page, ()> {
    tauri::async_runtime::spawn_blocking(|| page(open_google_page)).await.map_err(|_| ())
}
