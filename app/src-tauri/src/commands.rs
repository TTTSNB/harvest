//! The commands the page calls: thin wrappers over the worker functions. Nothing typed or shown
//! is logged.
use crate::worker::{Answer, AppState, Build, Code, Screen, Session, System, Worker};
use tauri::{State, WebviewWindow};
use zeroize::Zeroizing;

pub const BUILD: Build = Build {
    version: env!("CARGO_PKG_VERSION"),
    system: if cfg!(windows) { System::Windows } else { System::Macos },
};

/// The window stays out of screen captures while recovery words can be on it.
fn protect(window: &WebviewWindow, state: &AppState) {
    let _ = window.set_content_protected(!matches!(state.screen, Screen::Open | Screen::Problem));
}
/// The worker stopped: nothing can be read or written any more.
fn lost() -> AppState { AppState::new(BUILD, Screen::Problem, Some(Code::Io), None, Vec::new()) }

async fn state(window: WebviewWindow, worker: &Worker, job: fn(&mut Session) -> AppState) -> AppState {
    let state = worker.ask(job).await.unwrap_or_else(lost);
    protect(&window, &state);
    state
}
async fn answer(window: WebviewWindow, worker: &Worker, job: impl FnOnce(&mut Session) -> Answer + Send + 'static) -> Answer {
    let answer = worker.ask(job).await.unwrap_or_else(|| Answer::State(lost()));
    if let Answer::State(state) = &answer {
        protect(&window, state);
    }
    answer
}

#[tauri::command]
pub async fn app_state(window: WebviewWindow, worker: State<'_, Worker>) -> Result<AppState, ()> {
    Ok(state(window, &worker, Session::app_state).await)
}

#[tauri::command]
pub async fn retry(window: WebviewWindow, worker: State<'_, Worker>) -> Result<AppState, ()> {
    Ok(state(window, &worker, Session::retry).await)
}

#[tauri::command]
pub async fn setup_begin(window: WebviewWindow, worker: State<'_, Worker>) -> Result<Answer, ()> {
    Ok(answer(window, &worker, Session::setup_begin).await)
}

#[tauri::command]
pub async fn setup_finish(window: WebviewWindow, worker: State<'_, Worker>, typed: String, printed: bool) -> Result<Answer, ()> {
    let typed = Zeroizing::new(typed);
    Ok(answer(window, &worker, move |s| s.setup_finish(&typed, printed)).await)
}

#[tauri::command]
pub async fn recover(window: WebviewWindow, worker: State<'_, Worker>, typed: String) -> Result<Answer, ()> {
    let typed = Zeroizing::new(typed);
    Ok(answer(window, &worker, move |s| s.recover(&typed)).await)
}
