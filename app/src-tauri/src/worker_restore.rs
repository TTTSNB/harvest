//! Restore, as the worker does it.
use super::*;
use harvest_core::{recovery::CodeError, backup::{Backup, BackupError, Found}, vault::{History, Passed, Restored, Shown, Side}};
use std::{path::Path, sync::atomic::AtomicU32};
use zeroize::Zeroizing;

/// The documents brought so far, read without waiting for the worker.
#[derive(Default)]
pub struct Steps { pub done: AtomicU32, pub of: AtomicU32 }

/// What the answer of the vault is about, kept while he is asked. His words are wiped when it goes.
pub struct Attempt {
    pub typed: Zeroizing<String>,
    pub from: Vec<Found>,
    /// The files of the backup newer than the one he chose, and those he went on without: their
    /// numbers are carried, or, where they cannot be read, the numbers leap.
    pub newer: Vec<Found>,
    /// His side, if he had already given it.
    pub answer: Option<(Side, Shown)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Why { Damaged, Newer, Faulty }
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PassedOver { pub made: i64, pub why: Why }
/// What is on again after a restore, as Settings names the places: no path.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Places {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub papers: Option<String>,
}
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Report {
    /// The backup file the records came from; none: the records here were kept.
    pub used: Option<i64>,
    pub missing: u32,
    pub unread: u32,
    pub passed_over: Vec<PassedOver>,
    /// The number the next new paper gets, when the numbers leapt: said once, quietly.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub leapt: Option<u32>,
    /// What is on again, once the places were looked at; absent until then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub places: Option<Places>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Step { pub done: u32, pub of: u32 }

/// The figures of one side, as he is shown them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Figures {
    pub rows: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub documents: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last: Option<i64>,
    /// The day of the backup's file; the side here has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub made: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum RestoreAnswer {
    /// `kept`: those of `made` that were marked to stay, made before he started over or went back.
    Look { sheet: String, made: Vec<i64>, kept: Vec<i64> },
    State(AppState),
    /// `parted` or `live_unread`: which of the two is to count is his to say.
    Choose { code: Code, #[serde(skip_serializing_if = "Option::is_none")] here: Option<Figures>, backup: Figures },
    /// A file of the backup could not be read: again, or without it.
    File { code: Code, made: i64 },
    Refused(Refusal),
}

impl Steps {
    pub fn read(&self) -> Step { Step { done: self.done.load(Ordering::SeqCst), of: self.of.load(Ordering::SeqCst) } }
}

/// What a question of the vault is.
enum Question { Side(Shown), File(Found) }

/// What restore keeps between his steps: none of it goes to the page.
#[derive(Default)]
pub struct Restoring {
    found: Vec<Found>,
    open: Option<(Question, Attempt)>,
    /// The backup file the records just restored came from, for the places that come back with them.
    used: Option<Found>,
}

fn refusal(code: Code) -> RestoreAnswer { RestoreAnswer::Refused(Refusal { code, at: None }) }
fn figures(history: History) -> Figures {
    Figures { rows: history.rows, documents: history.documents, last: history.last, made: history.made }
}
fn why(passed: Passed) -> Why {
    match passed {
        Passed::Damaged => Why::Damaged,
        Passed::Newer => Why::Newer,
        Passed::Faulty => Why::Faulty,
    }
}

impl Session {
    /// Restore is offered on the set-up screen and where the records cannot be opened.
    fn may_restore(&mut self) -> bool {
        let state = self.app_state();
        match state.screen {
            Screen::FirstRun => true,
            Screen::Problem => matches!(state.code, Some(Code::Damaged | Code::NoKeyPossible | Code::RecordsGone)),
            Screen::NeedsCode | Screen::Open => false,
        }
    }

    /// The backup file the last restore used, once: what the places that come back are made of.
    pub fn take_used(&mut self) -> Option<Found> { self.restoring.used.take() }

    /// The backups in the folder he picked. Reads names only.
    pub fn restore_look(&mut self, place: &Path) -> RestoreAnswer {
        self.restoring = Restoring::default();
        if !self.may_restore() { return refusal(Code::WrongState); }
        let mut found = match Backup::find(place) {
            Ok(found) => found,
            Err(BackupError::PlaceMissing) => return refusal(Code::BackupPlaceMissing),
            Err(_) => return refusal(Code::Io),
        };
        // One set of records: that of the newest file.
        let Some(sheet) = found.first().map(|f| f.sheet.clone()) else { return refusal(Code::BackupNotFound) };
        found.retain(|f| f.sheet == sheet);
        let made = found.iter().map(|f| f.made).collect();
        let kept = found.iter().filter(|f| f.kept).map(|f| f.made).collect();
        self.restoring.found = found;
        RestoreAnswer::Look { sheet, made, kept }
    }

    /// Restores from the backup made then, or from an earlier one.
    pub fn restore(&mut self, made: i64, typed: &str, steps: &Steps) -> RestoreAnswer {
        if !self.may_restore() || !self.restoring.found.iter().any(|f| f.made == made) { return refusal(Code::WrongState); }
        let from = self.restoring.found.iter().filter(|f| f.made <= made).cloned().collect();
        let newer = self.restoring.found.iter().filter(|f| f.made > made).cloned().collect();
        self.attempt(Attempt { typed: Zeroizing::new(typed.to_owned()), from, newer, answer: None }, steps)
    }

    /// His choice between the records here and those of the backup, for what he was shown.
    pub fn restore_side(&mut self, side: Side, steps: &Steps) -> RestoreAnswer {
        match self.restoring.open.take() {
            Some((Question::Side(shown), mut attempt)) if self.may_restore() => {
                attempt.answer = Some((side, shown));
                self.attempt(attempt, steps)
            }
            other => {
                self.restoring.open = other;
                refusal(Code::WrongState)
            }
        }
    }

    /// After a file that could not be read: once more, or without it.
    pub fn restore_again(&mut self, without: bool, steps: &Steps) -> RestoreAnswer {
        match self.restoring.open.take() {
            Some((Question::File(file), mut attempt)) if self.may_restore() => {
                // Left out, a file is still a file whose numbers nobody knows.
                if without {
                    attempt.from.retain(|f| *f != file);
                    attempt.newer.push(file);
                }
                self.attempt(attempt, steps)
            }
            other => {
                self.restoring.open = other;
                refusal(Code::WrongState)
            }
        }
    }

    fn attempt(&mut self, attempt: Attempt, steps: &Steps) -> RestoreAnswer {
        let Some(vault) = &self.vault else { return refusal(Code::WrongState) };
        steps.done.store(0, Ordering::SeqCst);
        steps.of.store(0, Ordering::SeqCst);
        let step = |done, of| {
            steps.done.store(done, Ordering::SeqCst);
            steps.of.store(of, Ordering::SeqCst);
            true
        };
        let restored = match &attempt.answer {
            None => vault.restore_with(&attempt.newer, &attempt.from, &attempt.typed, &*self.store, &step),
            Some((side, shown)) => vault.restore_parted_with(&attempt.newer, *side, shown, &attempt.from, &attempt.typed, &*self.store, &step),
        };
        match restored {
            Ok(restored) => self.restored(restored),
            Err(e) => self.not_restored(e, attempt),
        }
    }

    pub(in crate::worker) fn restored(&mut self, restored: Restored) -> RestoreAnswer {
        self.restoring = Restoring { used: restored.used.clone(), ..Restoring::default() };
        let report = Report {
            used: restored.used.as_ref().map(|f| f.made),
            missing: restored.missing,
            unread: restored.unread,
            passed_over: restored.passed_over.iter().map(|(file, passed)| PassedOver { made: file.made, why: why(*passed) }).collect(),
            leapt: restored.leapt,
            places: None,
        };
        // He has named records: an exchange that was waiting is not carried out on them.
        // (Records he kept here are opened as they are, and the small files are put in order.)
        if !restored.kept_live { (self.owed, self.told) = (None, Vec::new()); }
        let mut state = self.opened(restored.opened, Vec::new());
        if state.screen == Screen::Open {
            for (is_so, code) in [
                (restored.kept_live, Code::RestoredLive), (restored.missing > 0, Code::RestoredMissing),
                (restored.fault, Code::RecordsFault), (restored.unread > 0, Code::RestoredUnread),
            ] {
                if is_so { state.notices.push(code); }
            }
            // The page's next look says the same, without the report.
            self.state = Some(state.clone());
            state.restored = Some(report);
        }
        RestoreAnswer::State(state)
    }

    /// The answer for a restore that was not done, keeping what a further step needs.
    pub fn not_restored(&mut self, error: VaultError, attempt: Attempt) -> RestoreAnswer {
        self.restoring.open = None;
        match error {
            VaultError::Parted { here, backup } => {
                self.restoring.open = Some((Question::Side(Shown { here: Some(here), backup }), attempt));
                RestoreAnswer::Choose { code: Code::Parted, here: Some(figures(here)), backup: figures(backup) }
            }
            VaultError::LiveUnread { backup } => {
                self.restoring.open = Some((Question::Side(Shown { here: None, backup }), attempt));
                RestoreAnswer::Choose { code: Code::LiveUnread, here: None, backup: figures(backup) }
            }
            VaultError::FileUnread { file } => {
                let made = file.made;
                self.restoring.open = Some((Question::File(file), attempt));
                RestoreAnswer::File { code: Code::FileUnread, made }
            }
            // He had chosen the records here, and they cannot be read now: he may choose again.
            VaultError::Unread => {
                if let Some((_, shown)) = attempt.answer {
                    self.restoring.open = Some((Question::Side(shown), attempt));
                }
                refusal(Code::RecordsUnread)
            }
            VaultError::Code(CodeError::Count(_)) => refusal(Code::CodeCount),
            VaultError::Code(CodeError::Word(at)) => RestoreAnswer::Refused(Refusal { code: Code::CodeWord, at: Some(at) }),
            VaultError::Code(CodeError::Checksum) => refusal(Code::CodeChecksum),
            VaultError::WrongCode => refusal(Code::WrongCode),
            VaultError::Store(_) => refusal(Code::StoreUnavailable),
            VaultError::NoBackup => refusal(Code::BackupNotFound),
            VaultError::Stopped => refusal(Code::WrongState),
            VaultError::WrongState => {
                self.state = None;
                refusal(Code::WrongState)
            }
            e => refusal(problem_code(&e)),
        }
    }
}

#[cfg(test)]
#[path = "worker_restore_tests.rs"]
mod tests;
