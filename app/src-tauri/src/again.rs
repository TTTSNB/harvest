//! "Start over" and "Go back": the four commands (W3-help sections 4.2 and 9). The running app only makes the
//! backup, writes the note and closes; the next start exchanges the records (`harvest_core::vault`, `worker_again`).
use crate::{
    intake::Code as IntakeCode,
    intake_commands::Open,
    updates::{Code as UpdateCode, Updater},
    worker::{Code, Worker},
};
use harvest_core::vault::{VaultError, Wanted};
use serde::Serialize;
use std::time::Duration;

/// The word he types before the records are cleared.
const WORD: &str = "clear";

/// Asks for the restart after the answer has reached the page, and if the program is still there some seconds
/// later, ends it: the records are let go already, so it must not stay open, claimed. The next start (by itself
/// or by his hand, as the page says) does the exchange.
pub fn close_for_restart(restart: impl FnOnce(), exit: impl FnOnce(), sleep: impl Fn(Duration)) {
    sleep(Duration::from_millis(1500));
    restart();
    sleep(RESTART_WAITS);
    exit();
}
/// Whether what he typed is the word, in any case and with spaces at the ends.
pub fn word_is_clear(word: &str) -> bool {
    word.trim().eq_ignore_ascii_case(WORD)
}

const RESTART_WAITS: Duration = Duration::from_secs(10);

/// The word the page reads for a code.
pub fn said(code: impl Serialize) -> String {
    serde_json::to_value(code).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default()
}

/// Steps 1 to 4 of 4.2, for the app to close next. A word: what the page is told. Every failure before the
/// note leaves everything as it was: updates may begin again, intake goes on. After the note, nothing opens the
/// records again in this program.
pub fn hand_over(open: &Open, worker: &Worker, updater: &Updater, wanted: &Wanted, quiet: Duration) -> String {
    let Some(intake) = open.get() else { return said(Code::WrongState) };
    // Not beside an installer, an update that is not proved yet, or a step of an update.
    if intake.is_exporting() || !updater.claim_for_again() {
        return said(Code::AgainNotNow);
    }
    // A note that was left over, held when it should have gone: nothing is made until a start has seen to it.
    if intake.note_waits() {
        updater.release_again();
        return said(Code::AgainNotNow);
    }
    let undo = |code: String| {
        updater.release_again();
        worker.set_shut(false);
        intake.resume();
        code
    };
    if !intake.rest(quiet) {
        return undo(said(UpdateCode::StillBusy));
    }
    let kept = match intake.backup_before_again() {
        Ok(kept) => kept,
        Err(code) => return undo(said(code)),
    };
    // What the page sent last is on disk, and nothing more is written until the program has gone.
    intake.give_up_page();
    worker.set_shut(true);
    let w = *wanted;
    match left(tauri::async_runtime::block_on(worker.ask(move |s| s.leave_for_again(&w, kept)))) {
        Ok(()) => "started".to_owned(),
        Err(code) => undo(code),
    }
}

/// What the worker's answer to "leave the records now" means for him.
fn left(answer: Option<Result<(), VaultError>>) -> Result<(), String> {
    match answer {
        Some(Ok(())) => Ok(()),
        Some(Err(VaultError::Full)) => Err(said(IntakeCode::DiskFull)),
        // A change came in after the copy: it is not in the backup that is kept.
        Some(Err(VaultError::WrongState)) => Err(said(Code::AgainNotNow)),
        _ => Err(said(Code::AgainFailed)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_answer_of_the_worker_is_told_in_words() {
        assert_eq!(left(Some(Ok(()))), Ok(()));
        assert_eq!(left(Some(Err(VaultError::Full))), Err("disk_full".to_owned()));
        assert_eq!(left(Some(Err(VaultError::WrongState))), Err("again_not_now".to_owned()));
        assert_eq!(left(Some(Err(VaultError::Held))), Err("again_failed".to_owned()));
        assert_eq!(left(None), Err("again_failed".to_owned()));
    }

    use std::cell::RefCell;

    /// J: the restart is asked for, and if the program is still there after the wait, it ends itself.
    #[test]
    fn a_restart_that_does_not_come_ends_the_program() {
        let log = RefCell::new(Vec::new());
        close_for_restart(|| log.borrow_mut().push("restart".to_owned()), || log.borrow_mut().push("exit".to_owned()), |d| log.borrow_mut().push(format!("wait {}", d.as_millis())));
        assert_eq!(*log.borrow(), ["wait 1500", "restart", "wait 10000", "exit"]);
    }

    use crate::intake::{AgainLook, Earlier};
    use serde_json::json;
    use std::path::Path;

    /// The contract file is what the real types serialise, and the page's types are checked against it.
    #[test]
    fn the_contract_is_what_the_real_types_serialise() {
        let look = AgainLook {
            sorted: 412, rules: 14, categories: 9, accounts: 5, other: 8, files: 57, taken_out: 3, missing: 2, exported: vec![2025], backup: None,
            earlier: vec![Earlier { at: 1_900_000_000, head: "ab".repeat(32) }],
        };
        let bare = AgainLook { sorted: 0, rules: 0, categories: 0, accounts: 0, other: 0, files: 4, taken_out: 0, missing: 0, exported: vec![], backup: Some(IntakeCode::BackupNone), earlier: vec![] };
        // Only what no number counts: the company question and a changed amount.
        let only = AgainLook { sorted: 0, rules: 0, categories: 0, accounts: 0, other: 2, files: 4, taken_out: 0, missing: 0, exported: vec![], backup: None, earlier: vec![] };
        let made = json!({
            "look": [look, bare, only],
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
            assert!(word_is_clear(ok), "{ok}");
        }
        for bad in ["clea", "clearr", "", "clear it"] {
            assert!(!word_is_clear(bad), "{bad}");
        }
    }
}
