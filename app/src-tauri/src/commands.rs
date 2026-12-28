//! The commands the page calls: thin wrappers over the worker functions. Nothing typed or shown
//! is logged.
use crate::{first::Drive, first_commands, intake::engine::Intake, intake_commands::{with, Open, RestoreHold}, report};
use crate::worker::{restoring::{RestoreAnswer, Step, Steps}, Answer, AppState, Build, Code, Refusal, Screen, Session, System, Worker};
use harvest_core::{backup::Found, vault::Side};
use std::sync::{Arc, OnceLock};
use tauri::{State, WebviewWindow};
use zeroize::Zeroizing;

/// The version Tauri was built with, which a test build sets for itself.
static VERSION: OnceLock<String> = OnceLock::new();

pub fn set_version(version: String) { let _ = VERSION.set(version); }

pub fn build() -> Build {
    Build {
        version: VERSION.get().map_or(env!("CARGO_PKG_VERSION"), String::as_str),
        system: if cfg!(windows) { System::Windows } else { System::Macos },
    }
}

/// Who asked: the page looking at where things stand, or a form that may still hold typed words.
#[derive(Clone, Copy)]
enum Asked { Look, Form }

/// The window stays out of screen captures while recovery words can be on it. `None` leaves it as
/// it is: the page looks again once the form has gone, and only that lifts the protection.
fn protection(screen: Screen, asked: Asked) -> Option<bool> {
    match (screen, asked) {
        (Screen::FirstRun | Screen::NeedsCode, _) => Some(true),
        (Screen::Open | Screen::Problem, Asked::Look) => Some(false),
        (Screen::Open | Screen::Problem, Asked::Form) => None,
    }
}

fn protect(window: &WebviewWindow, state: &AppState, asked: Asked) {
    if let Some(on) = protection(state.screen, asked) {
        let _ = window.set_content_protected(on);
    }
}
/// The worker stopped: nothing can be read or written any more.
fn lost() -> AppState { AppState::new(build(), Screen::Problem, Some(Code::Io), None, Vec::new()) }

async fn state(window: WebviewWindow, worker: &Worker, job: fn(&mut Session) -> AppState, asked: Asked) -> AppState {
    let state = worker.ask(job).await.unwrap_or_else(lost);
    protect(&window, &state, asked);
    state
}
async fn answer(window: WebviewWindow, worker: &Worker, job: impl FnOnce(&mut Session) -> Answer + Send + 'static) -> Answer {
    let answer = worker.ask(job).await.unwrap_or_else(|| Answer::State(lost()));
    if let Answer::State(state) = &answer {
        protect(&window, state, Asked::Form);
    }
    answer
}

#[tauri::command]
pub async fn app_state(window: WebviewWindow, worker: State<'_, Worker>) -> Result<AppState, ()> {
    Ok(state(window, &worker, Session::app_state, Asked::Look).await)
}

#[tauri::command]
pub async fn retry(window: WebviewWindow, worker: State<'_, Worker>) -> Result<AppState, ()> {
    Ok(state(window, &worker, Session::retry, Asked::Form).await)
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

/// A restore step on the worker; what opens or stays is protected as after any form.
async fn restoring(window: WebviewWindow, worker: &Worker, open: &Open, restorer: &Restorer, job: impl FnOnce(&mut Session) -> RestoreAnswer + Send + 'static) -> RestoreAnswer {
    // The intake that opens meanwhile holds its backups until the places are in order (10 A).
    let _holding = restorer.hold.hold();
    let (answer, used) = worker.ask(move |s| (job(s), s.take_used())).await.unwrap_or_else(|| (RestoreAnswer::State(lost()), None));
    if let RestoreAnswer::State(state) = &answer {
        protect(&window, state, Asked::Form);
    }
    restored(open, &restorer.drive, answer, used).await
}

/// What the commands of a restore share: the hold of the backups, and Google's drive.
pub struct Restorer { pub hold: RestoreHold, pub drive: Arc<Drive> }

/// The answer of a restore step, once the first steps are finished and the places are back if it restored records.
async fn restored(open: &Open, drive: &Arc<Drive>, answer: RestoreAnswer, used: Option<Found>) -> RestoreAnswer {
    let (held, drive) = (answer.clone(), Arc::clone(drive));
    with(open, move |intake| restored_first(intake, &drive, held, used.as_ref())).await.unwrap_or(answer)
}

/// After a restore the first steps are finished, whatever the records said: HARVEST makes no folder there (W5-first-start 5.2).
/// The places that can be known from the backup he used come back in one change, and the page is told which (10 A). Any other
/// answer leaves everything as it is.
fn restored_first(intake: &Intake, drive: &Arc<Drive>, mut answer: RestoreAnswer, used: Option<&Found>) -> RestoreAnswer {
    if let RestoreAnswer::State(AppState { restored: Some(report), .. }) = &mut answer {
        intake.first_after_restore();
        report.places = first_commands::restore_places(intake, drive, used);
    } else {
        intake.release_backups();
    }
    answer
}

#[tauri::command]
pub async fn restore_look(window: WebviewWindow, worker: State<'_, Worker>, open: State<'_, Open>, restorer: State<'_, Restorer>) -> Result<RestoreAnswer, ()> {
    let chosen = rfd::AsyncFileDialog::new().set_parent(&window).pick_folder().await;
    let Some(chosen) = chosen else { return Ok(RestoreAnswer::Refused(Refusal { code: Code::NothingChosen, at: None })) };
    // The words are typed next.
    let _ = window.set_content_protected(true);
    let place = chosen.path().to_path_buf();
    Ok(restoring(window, &worker, &open, &restorer, move |s| s.restore_look(&place)).await)
}

#[tauri::command]
pub async fn restore(window: WebviewWindow, worker: State<'_, Worker>, open: State<'_, Open>, restorer: State<'_, Restorer>, steps: State<'_, Arc<Steps>>, made: i64, typed: String) -> Result<RestoreAnswer, ()> {
    let (typed, steps) = (Zeroizing::new(typed), Arc::clone(&steps));
    Ok(restoring(window, &worker, &open, &restorer, move |s| s.restore(made, &typed, &steps)).await)
}

/// `side`: `backup` or `here`.
#[tauri::command]
pub async fn restore_side(window: WebviewWindow, worker: State<'_, Worker>, open: State<'_, Open>, restorer: State<'_, Restorer>, steps: State<'_, Arc<Steps>>, side: String) -> Result<RestoreAnswer, ()> {
    let side = match side.as_str() {
        "backup" => Side::Backup,
        "here" => Side::Here,
        _ => return Ok(RestoreAnswer::Refused(Refusal { code: Code::WrongState, at: None })),
    };
    let steps = Arc::clone(&steps);
    Ok(restoring(window, &worker, &open, &restorer, move |s| s.restore_side(side, &steps)).await)
}

#[tauri::command]
pub async fn restore_again(window: WebviewWindow, worker: State<'_, Worker>, open: State<'_, Open>, restorer: State<'_, Restorer>, steps: State<'_, Arc<Steps>>, without: bool) -> Result<RestoreAnswer, ()> {
    let steps = Arc::clone(&steps);
    Ok(restoring(window, &worker, &open, &restorer, move |s| s.restore_again(without, &steps)).await)
}

/// Without waiting for the worker, which is restoring.
#[tauri::command]
pub async fn restore_step(steps: State<'_, Arc<Steps>>) -> Result<Step, ()> { Ok(steps.read()) }

/// The words of "Report a problem" and the one address; works with the records closed.
#[tauri::command]
pub async fn report_text(open: State<'_, Open>, about: report::About) -> Result<report::Text, ()> {
    let records = with(&open, |intake| { let status = intake.status(); report::Records::new(&status.backup.code, status.to_read) }).await.ok();
    let build = build();
    let pc = report::Machine { version: build.version.to_owned(), system: build.system, number: system_build(), records };
    Ok(report::text(&about, report::address(), &pc))
}

/// Opens his mail program with `text`. What the system is handed is only what `report::mail` made.
#[tauri::command]
pub async fn report_open(text: String) -> Result<report::Opened, ()> {
    tauri::async_runtime::spawn_blocking(move || report::open(report::address(), &text, hand_over)).await.map_err(|_| ())
}

#[cfg(windows)]
fn hand_over(url: &str) -> bool { crate::webview::open_mail(url) }
#[cfg(not(windows))]
fn hand_over(_: &str) -> bool { false }
#[cfg(windows)]
fn system_build() -> Option<u32> { crate::webview::build_number() }
#[cfg(not(windows))]
fn system_build() -> Option<u32> { None }

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{intake::{engine, fixture::Home, read::Pdfium}, worker::restoring::{Places, Report}};

    fn drive() -> Arc<Drive> { Arc::new(Drive::new(Arc::new(crate::first::windows::Pc))) }

    #[test]
    fn a_form_never_lifts_the_capture_protection_itself() {
        for words in [Screen::FirstRun, Screen::NeedsCode] {
            assert_eq!(protection(words, Asked::Look), Some(true));
            assert_eq!(protection(words, Asked::Form), Some(true));
        }
        for none in [Screen::Open, Screen::Problem] {
            assert_eq!(protection(none, Asked::Look), Some(false));
            assert_eq!(protection(none, Asked::Form), None, "the form is still on screen");
        }
    }

    /// F14: after a restore, also of records without a document, the first steps are finished; any other answer leaves them.
    #[test]
    fn f14_a_restore_finishes_the_first_steps() {
        let home = Home::new();
        let records = home.dir.path().join("records");
        let intake = Intake::open(Arc::new(home.shared()), &records, home.id, Some(&home.inbox()), Box::new(Pdfium::load(std::path::Path::new("nowhere"))), engine::on_disk());
        assert_eq!(intake.first_step(), 3, "records without a document, and no backup place");
        let state = AppState::new(build(), Screen::Open, None, None, Vec::new());
        let refusal = Refusal { code: Code::WrongState, at: None };
        for other in [RestoreAnswer::State(state.clone()), RestoreAnswer::Refused(refusal)] {
            assert_eq!(restored_first(&intake, &drive(), other.clone(), None), other, "the answer is as it was");
            assert_eq!(intake.first_step(), 3, "nothing was restored");
        }
        let done = AppState { restored: Some(Report { used: Some(1), missing: 0, unread: 0, passed_over: Vec::new(), leapt: None, places: None }), ..state };
        restored_first(&intake, &drive(), RestoreAnswer::State(done), None);
        assert_eq!(intake.first_step(), 0);
        assert_eq!(crate::intake::settings::load(&home.docs).expect("settings").first, Some(0), "kept, not only said");
    }

    /// F14, item 6: a restore that finishes the first steps does it before its answer is given, and when that cannot be kept
    /// the press that makes folders is not offered on this run either.
    #[test]
    fn f14_restoring_finishes_the_first_steps_also_when_they_cannot_be_kept() {
        let home = Home::new();
        let intake = Intake::open(Arc::new(home.shared()), &home.dir.path().join("records"), home.id, Some(&home.inbox()), Box::new(Pdfium::load(std::path::Path::new("nowhere"))), engine::on_disk());
        let open: Open = Arc::default();
        assert!(open.set(Arc::clone(&intake)).is_ok());
        let state = AppState::new(build(), Screen::Open, None, None, Vec::new());
        let report = |places| RestoreAnswer::State(AppState { restored: Some(Report { used: Some(1), missing: 0, unread: 0, passed_over: Vec::new(), leapt: None, places }), ..state.clone() });
        let (done, said) = (report(None), report(Some(Places::default())));
        let settings = home.dir.path().join("records").join("settings.sealed");
        let kept = std::fs::read(&settings).expect("kept");
        std::fs::remove_file(&settings).expect("takes it away");
        std::fs::create_dir(&settings).expect("in its place");
        assert_eq!(tauri::async_runtime::block_on(restored(&open, &drive(), done.clone(), None)), said, "the answer is the same, and says that no place is on");
        assert_eq!(intake.first_step(), 0, "not led into step 3 when 0 cannot be kept");
        assert!(intake.drive_plan().restored, "and a press would be refused");
        std::fs::remove_dir(&settings).expect("takes it away");
        std::fs::write(&settings, kept).expect("puts it back");
        assert_eq!(tauri::async_runtime::block_on(restored(&open, &drive(), done.clone(), None)), said);
        assert_eq!(crate::intake::settings::load(&home.docs).expect("settings").first, Some(0), "kept when it can be");
    }
}
