//! When a backup is made and checked, and what the page is told of it. Core does the copying.
use super::{engine::{label, BackupState, Busy, Intake}, locked, settings::{LastGood, Settings}, Code, Shared};
use harvest_core::{
    backup::{Backup, BackupError, Live},
    journal::SlotRow,
    slot::StoreId,
};
use serde::Serialize;
use std::{cell::Cell, sync::{atomic::Ordering, Mutex}};

/// After the last change, when nothing is being taken in or read.
const QUIET: i64 = 120;
/// How often a long intake is backed up.
const DURING: i64 = 900;
/// A backup that failed is tried again after this long.
const AGAIN: i64 = 60;
const LATE: i64 = 7 * 86_400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asked { Backup, Check }

/// What the last check found, when it came to its end without a fault. Held in memory only: after a
/// restart it is not known, and nothing is said (W5-first-start 5.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Checked {
    /// When it ended.
    pub at: i64,
    /// How many documents it copied again.
    pub mended: u32,
    /// A newer copy of the records did not open.
    pub damaged: bool,
}

#[derive(Default)]
struct State {
    asked: Option<Asked>,
    running: bool,
    /// Why the last one was not good.
    failed: Option<Code>,
    tried: i64,
    /// The length of the records as last seen, and since when.
    length: Option<(i64, i64)>,
    made: i64,
    /// Whether what is backed up is what is here.
    current: bool,
    checked: Option<Checked>,
}

pub struct Backups {
    pub(super) id: StoreId,
    state: Mutex<State>,
}

/// The worker, as backup asks it.
struct Worker<'a> {
    shared: &'a Shared,
    /// The list of documents was not given: an empty one must not pass for it.
    gone: Cell<bool>,
}
impl Live for Worker<'_> {
    fn head_at(&self, length: i64) -> Option<[u8; 32]> {
        self.shared.desk.ask(move |m| m.head_at(length)).flatten()
    }
    fn documents(&self) -> Vec<[u8; 32]> {
        let listed = self.shared.desk.ask(|m| m.queue().iter().map(|d| d.id.sha256()).collect());
        listed.unwrap_or_else(|| {
            self.gone.set(true);
            Vec::new()
        })
    }
    fn mend_slot(&self, row: SlotRow) -> bool {
        self.shared.desk.ask(move |m| m.mend_slot(&row).is_ok()) == Some(true)
    }
}

fn code(error: BackupError) -> Code {
    match error {
        BackupError::PlaceMissing => Code::BackupPlaceMissing,
        BackupError::Full => Code::BackupFull,
        BackupError::NoSheet => Code::BackupNoSheet,
        _ => Code::BackupFailed,
    }
}

impl Backups {
    pub fn new(id: StoreId) -> Backups { Backups { id, state: Mutex::default() } }
    /// Another place: nothing that was known holds there, and nothing asked for the old one is made.
    pub fn forget(&self) {
        let mut state = locked(&self.state);
        (state.failed, state.current, state.length, state.tried) = (None, false, None, 0);
        (state.asked, state.checked) = (None, None);
    }
    /// A backup that did not come to its end.
    pub fn stopped(&self) {
        let mut state = locked(&self.state);
        if state.running { (state.running, state.failed) = (false, Some(Code::BackupFailed)); }
    }
    pub fn ask(&self, what: Asked) {
        let mut state = locked(&self.state);
        // A check does all a backup does.
        if state.asked != Some(Asked::Check) { state.asked = Some(what); }
    }
    pub fn state(&self, shared: &Shared, settings: &Settings) -> BackupState {
        let state = locked(&self.state);
        let at = settings.good.as_ref().map(|g| g.at);
        let late = !state.current && at.is_some_and(|at| shared.now() - at > LATE);
        let code = match () {
            () if state.running => Code::BackupRunning,
            () if settings.backup.is_none() => Code::BackupNone,
            () => state.failed.unwrap_or(match at {
                Some(_) if late => Code::BackupLate,
                Some(_) => Code::BackupGood,
                None => Code::BackupNone,
            }),
        };
        let missing = u32::try_from(locked(&shared.missing).len()).unwrap_or(u32::MAX);
        BackupState { label: settings.backup.as_deref().map(label), code, at, late, missing, checked: state.checked }
    }
}

impl Intake {
    pub fn backup_now(&self) {
        self.backups.ask(Asked::Backup);
        self.nudge();
    }
    pub fn check_backup(&self) {
        self.backups.ask(Asked::Check);
        self.nudge();
    }

    /// The backup before an update, made now, while intake rests.
    pub fn backup_before_update(&self) -> Result<(), Code> {
        self.backup_good().map(drop)
    }

    /// The backup before the records are exchanged (start over, go back): the same, and marked as one that
    /// is never thinned (W3-help 4.4).
    /// The length and head of the records the backup holds.
    pub fn backup_before_again(&self) -> Result<(i64, [u8; 32]), Code> {
        let good = self.backup_good()?;
        let place = locked(&self.settings).backup.clone().ok_or(Code::BackupNone)?;
        Backup::at(&place, &self.backups.id).keep(&good).map_err(|_| Code::BackupFailed)?;
        Ok((good.length, good.head))
    }

    fn backup_good(&self) -> Result<harvest_core::backup::Good, Code> {
        let settings = locked(&self.settings).clone();
        let Some(place) = settings.backup.clone() else { return Err(Code::BackupNone) };
        if !place.is_dir() { return Err(Code::BackupPlaceMissing); }
        let shared = &*self.shared;
        let backup = Backup::at(&place, &self.backups.id);
        let live = Worker { shared, gone: Cell::new(false) };
        let records = self.records.join("records.harvest");
        let now = shared.now();
        let good = backup.make(&records, &shared.docs, &live, &settings.next, now, &|| !live.gone.get()).map_err(code)?;
        // With files unread it is not complete.
        if good.unread > 0 { return Err(Code::BackupFailed); }
        let last = LastGood { at: good.at, length: good.length, head: good.head };
        // The place was changed while it was made: it is not the backup of the place that is set now.
        let held = Cell::new(false);
        let _ = self.change(|s| {
            held.set(s.backup.as_deref() == Some(place.as_path()));
            if held.get() { (s.good, s.next) = (Some(last), good.next.clone()); }
        });
        if !held.get() { return Err(Code::BackupFailed); }
        let mut state = locked(&self.backups.state);
        (state.made, state.current, state.failed) = (now, true, None);
        Ok(good)
    }

    /// Makes or checks a backup if one is due. `false`: nothing was done.
    pub fn turn_backup(&self) -> bool {
        let _turning = Busy::on(&self.turning);
        if !self.may_work() { return false; }
        let settings = locked(&self.settings).clone();
        let Some(place) = settings.backup.clone() else { return false };
        let shared = &*self.shared;
        let now = shared.now();
        let Some((length, head)) = shared.desk.ask(|m| {
            let length = m.records().len();
            (length, m.head_at(length))
        }) else { return false };
        // "Backed up" means the live head at the remembered length equals the remembered head.
        let backed = settings.good.as_ref().is_some_and(|g| g.length == length && Some(g.head) == head);
        let idle = {
            let counts = locked(&self.counts);
            counts.to_read == 0
        };
        let asked = {
            let mut state = locked(&self.backups.state);
            let first = state.length.is_none();
            if state.length.is_none_or(|l| l.0 != length) { state.length = Some((length, now)); }
            state.current = backed;
            let quiet = state.length.is_some_and(|l| now - l.1 >= QUIET);
            let due = !backed && (first || (idle && quiet) || (!idle && now - state.made >= DURING));
            // A place that is gone, or a failure, is left alone for a minute.
            let wait = state.failed.is_some() && now - state.tried < AGAIN;
            if state.asked.is_none() && (!due || wait) { return false; }
            (state.running, state.tried) = (true, now);
            state.asked.take().unwrap_or(Asked::Backup)
        };
        let records = self.records.join("records.harvest");
        let backup = Backup::at(&place, &self.backups.id);
        let live = Worker { shared, gone: Cell::new(false) };
        // Stops too once the list has not been given.
        let go_on = || !self.resting.load(Ordering::SeqCst) && !live.gone.get();
        // The place is his to make; one that is gone is not made again.
        let (mut checked, mut made) = (None, false);
        let failed = if !place.is_dir() {
            Some(Code::BackupPlaceMissing)
        } else if asked == Asked::Check {
            match backup.check(&records, &shared.docs, &live, &go_on) {
                Ok(found) if !found.findings.is_empty() => Some(Code::RecordsFault),
                Ok(found) if found.missing > 0 => Some(Code::DocumentsMissing),
                Ok(found) if found.unread > 0 => Some(Code::BackupFailed),
                Ok(found) => {
                    checked = Some(Checked { at: shared.now(), mended: found.mended, damaged: !found.damaged.is_empty() });
                    None
                }
                Err(e) => Some(code(e)),
            }
        } else {
            match backup.make(&records, &shared.docs, &live, &settings.next, now, &go_on) {
                // With files unread it is not complete: try again.
                Ok(good) if good.unread > 0 => Some(Code::BackupFailed),
                Ok(good) => {
                    let last = LastGood { at: good.at, length: good.length, head: good.head };
                    // Noted only if the place is still the one it was made in.
                    let held = Cell::new(false);
                    let saved = self.change(|s| {
                        held.set(s.backup.as_deref() == Some(place.as_path()));
                        if held.get() { (s.good, s.next) = (Some(last), good.next); }
                    }).is_ok();
                    made = held.get() && saved;
                    (held.get() && !saved).then_some(Code::BackupFailed)
                }
                Err(e) => Some(code(e)),
            }
        };
        // What was missing may have been brought back.
        let missing: Vec<[u8; 32]> = locked(&shared.missing).iter().copied().collect();
        if !missing.is_empty() {
            if let Ok(look) = shared.docs.look(&missing) {
                locked(&shared.missing).retain(|d| look.missing.contains(d));
            }
        }
        // What the end of this turn says belongs to the place it was made in: another place, chosen
        // meanwhile, has its own state (`forget`). The settings are taken first, as `choose` takes them.
        let settings = locked(&self.settings);
        let mut state = locked(&self.backups.state);
        state.running = false;
        if settings.backup.as_deref() == Some(place.as_path()) {
            (state.failed, state.checked) = (failed, checked);
            if made { (state.made, state.current) = (now, true); }
        } else {
            // What this turn has seen of the length is of the old place: the new one is due at once.
            (state.length, state.tried, state.current) = (None, 0, false);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stops_a_backup_has_its_code() {
        assert_eq!(code(BackupError::PlaceMissing), Code::BackupPlaceMissing);
        assert_eq!(code(BackupError::Full), Code::BackupFull);
        assert_eq!(code(BackupError::NoSheet), Code::BackupNoSheet);
        assert_eq!(code(BackupError::Stopped), Code::BackupFailed);
    }

    #[test]
    fn a_list_of_documents_that_was_not_given_is_not_an_empty_one() {
        struct Gone;
        impl crate::intake::Books for Gone {
            fn run(&self, _: crate::intake::Job) -> bool { false }
        }
        let home = crate::intake::fixture::Home::new();
        let shared = Shared::new(std::sync::Arc::clone(&home.docs), crate::intake::Desk::new(Box::new(Gone)), Box::new(|| 0));
        let live = Worker { shared: &shared, gone: Cell::new(false) };
        assert!(live.documents().is_empty() && live.gone.get());
    }
}
