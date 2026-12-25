//! "Start over" and "Go back": the four commands (W3-help sections 4.2 and 9). The running app only makes the
//! backup, writes the note and closes; the next start exchanges the records (`harvest_core::vault`, `worker_again`).
use crate::{
    intake::{AgainLook, Code as IntakeCode},
    intake_commands::{with, Open, Or},
    updates::{Code as UpdateCode, Updater},
    worker::{Code, Worker},
};
use harvest_core::vault::{VaultError, Wanted};
use serde::Serialize;
use serde_json::{json, Value};
use std::{sync::Arc, time::Duration};
use tauri::{AppHandle, State};

/// How long intake may take to finish the file in hand.
const QUIET: Duration = Duration::from_secs(60);
/// The word he types before the records are cleared.
const WORD: &str = "clear";

/// Reads how much a start over clears and what the records he left are.
#[tauri::command]
pub async fn again_look(open: State<'_, Open>) -> Result<Or<AgainLook>, ()> {
    with(&open, |intake| intake.again_look().map_or(Or::Code { code: IntakeCode::ListUnread }, Or::Answer)).await
}

/// Whether the records are being put in order at the start. It does not wait for the worker.
#[tauri::command]
pub async fn again_waiting(worker: State<'_, Worker>) -> Result<bool, ()> {
    Ok(worker.putting_in_order())
}

#[tauri::command]
pub async fn again_start(word: String, open: State<'_, Open>, worker: State<'_, Worker>, updater: State<'_, Arc<Updater>>, app: AppHandle) -> Result<Value, ()> {
    if !word.trim().eq_ignore_ascii_case(WORD) {
        return Ok(json!({ "code": said(Code::WrongState) }));
    }
    run(&open, &worker, &updater, Wanted::Begin, app).await
}

#[tauri::command]
pub async fn again_back(head: String, open: State<'_, Open>, worker: State<'_, Worker>, updater: State<'_, Arc<Updater>>, app: AppHandle) -> Result<Value, ()> {
    let Some((length, head)) = open.get().and_then(|intake| intake.earlier_by(&head)) else {
        return Ok(json!({ "code": said(Code::EarlierGone) }));
    };
    run(&open, &worker, &updater, Wanted::Back { length, head }, app).await
}

async fn run(open: &Open, worker: &Worker, updater: &Arc<Updater>, wanted: Wanted, app: AppHandle) -> Result<Value, ()> {
    let (open, worker, updater) = (Arc::clone(open), worker.clone(), Arc::clone(updater));
    let code = tauri::async_runtime::spawn_blocking(move || hand_over(&open, &worker, &updater, &wanted)).await.map_err(|_| ())?;
    if code == "started" {
        // The answer reaches the page first, which says that HARVEST closes now.
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(1500));
            app.request_restart();
        });
    }
    Ok(json!({ "code": code }))
}

/// The word the page reads for a code.
fn said(code: impl Serialize) -> String {
    serde_json::to_value(code).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

/// Steps 1 to 4 of 4.2, for the app to close next. A word: what the page is told. Every failure before the
/// note leaves everything as it was: updates may begin again, intake goes on. After the note, nothing opens the
/// records again in this program.
pub fn hand_over(open: &Open, worker: &Worker, updater: &Updater, wanted: &Wanted) -> String {
    let Some(intake) = open.get() else { return said(Code::WrongState) };
    // Not beside an installer, an update that is not proved yet, or a step of an update.
    if intake.is_exporting() || !updater.claim_for_again() {
        return said(Code::AgainNotNow);
    }
    let undo = |code: String| {
        updater.release_again();
        worker.set_shut(false);
        intake.resume();
        code
    };
    if !intake.rest(QUIET) {
        return undo(said(UpdateCode::StillBusy));
    }
    if let Err(code) = intake.backup_before_again() {
        return undo(said(code));
    }
    // What the page sent last is on disk, and nothing more is written until the program has gone.
    intake.give_up_page();
    worker.set_shut(true);
    let w = *wanted;
    match tauri::async_runtime::block_on(worker.ask(move |s| s.leave_for_again(&w))) {
        Some(Ok(())) => "started".to_owned(),
        Some(Err(VaultError::Full)) => undo(said(IntakeCode::DiskFull)),
        _ => undo(said(Code::AgainFailed)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intake::Earlier;
    use std::path::Path;

    /// The contract file is what the real types serialise, and the page's types are checked against it.
    #[test]
    fn the_contract_is_what_the_real_types_serialise() {
        let look = AgainLook {
            sorted: 412, rules: 14, categories: 9, accounts: 5, files: 57, taken_out: 3, missing: 2, exported: vec![2025], backup: None,
            earlier: vec![Earlier { at: 1_900_000_000, head: "ab".repeat(32) }],
        };
        let bare = AgainLook { sorted: 0, rules: 0, categories: 0, accounts: 0, files: 4, taken_out: 0, missing: 0, exported: vec![], backup: Some(IntakeCode::BackupNone), earlier: vec![] };
        let made = json!({
            "look": [look, bare],
            "answers": ["started", said(IntakeCode::BackupFull), said(IntakeCode::BackupPlaceMissing), said(UpdateCode::StillBusy), said(IntakeCode::DiskFull), said(Code::AgainFailed), said(Code::AgainNotNow), said(Code::EarlierGone), said(Code::WrongState)],
            "waiting": [true, false],
        });
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/contract/again.json");
        let text = serde_json::to_string_pretty(&made).expect("serialises") + "\n";
        if std::env::var_os("HARVEST_WRITE_CONTRACT").is_some_and(|v| v == "1") {
            std::fs::write(&path, &text).expect("writes the contract");
        }
        assert_eq!(std::fs::read_to_string(&path).unwrap_or_default(), text, "again.json differs from what the real types serialise");
    }

    #[test]
    fn the_word_is_clear_in_any_case_and_with_spaces() {
        for ok in ["CLEAR", " clear ", "Clear"] {
            assert!(ok.trim().eq_ignore_ascii_case(WORD), "{ok}");
        }
        for bad in ["clea", "clearr", "", "clear it"] {
            assert!(!bad.trim().eq_ignore_ascii_case(WORD), "{bad}");
        }
    }
}
