//! "Start over" and "Go back" in the worker: what the running app hands over, and what the next
//! start does before anything opens the records (W3-help section 4). The steps with the files are
//! `harvest_core::vault`'s; this is the wiring, and what belongs to the app: the small files, the
//! list of the records he left, and the notices.
use super::*;
use harvest_core::vault::{Left, Wanted};
use std::{path::Path, time::{SystemTime, UNIX_EPOCH}};

pub fn seconds() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// What an exchange made, for the small files: the set he asked for, and the set he left.
pub type Made = (Wanted, Option<Left>);

/// The small files after an exchange, once the new records are open. `false`: not now; the note stays
/// and the next start does it again.
pub fn settle(docs: &Docs, wanted: Wanted, left: Option<Left>) -> bool {
    intake::after_exchange(docs, wanted, left)
}

impl Session {
    /// The exchange of records, when a note asks for it: before `Vault::start` looks at them. What it
    /// made, and the notices it leaves on the screen that opens.
    pub(super) fn exchange(&mut self, vault: &Vault) -> Result<(Option<Made>, Vec<Code>), VaultError> {
        let mut cx = Context { now: lit::Time((self.now)()), mint: &mut Random };
        Ok(match vault.exchange(&*self.store, &mut cx)? {
            Exchanged::NoNote => (None, Vec::new()),
            Exchanged::Done { wanted, left } => {
                let said = if matches!(wanted, Wanted::Begin) { Code::StartedOver } else { Code::GoneBack };
                (Some((wanted, left)), vec![said])
            }
            // The records are as they were. Without a key the screen asks for the words first; the notice comes after them.
            Exchanged::GaveUp(Gave::NoKey(_)) => (None, vec![Code::AgainFailed]),
            Exchanged::GaveUp(Gave::NotFound) => (None, vec![Code::EarlierGone]),
            Exchanged::GaveUp(Gave::Full) => (None, vec![Code::AgainFull]),
            Exchanged::GaveUp(_) => (None, vec![Code::AgainFailed]),
        })
    }

    /// The note goes last, when the new records are open and the small files are in order.
    pub(super) fn finish_exchange(&mut self) {
        if let Some(vault) = &self.vault {
            let _ = vault.exchanged();
        }
    }

    /// What the running app hands over to the next start: the note, then the records and the lock
    /// are let go, as for an update. The caller has made the backup, has rested intake, and closes the
    /// program next. `false`: nothing was changed.
    ///
    /// # Errors
    /// `Full`: no room for the note. Anything else: nothing was changed, and the records are open still.
    pub fn leave_for_again(&mut self, wanted: &Wanted) -> Result<(), VaultError> {
        if self.books.is_none() { return Err(VaultError::WrongState); }
        let Some(vault) = &self.vault else { return Err(VaultError::WrongState) };
        vault.want(wanted)?;
        self.let_go_for_update();
        Ok(())
    }
}

impl Worker {
    /// The first job of a start: everything else waits behind it, so every command is answered from
    /// the records that are open when it runs, the exchanged ones if a note asked for them.
    ///
    /// `note_waits`: a note is in the records folder, so the page can say that records are being put in order.
    pub fn first(&self, note_waits: bool) {
        self.putting_in_order.store(note_waits, std::sync::atomic::Ordering::SeqCst);
        let flag = Arc::clone(&self.putting_in_order);
        let _ = self.jobs.send(Box::new(move |session| {
            session.app_state();
            flag.store(false, std::sync::atomic::Ordering::SeqCst);
        }));
    }

    /// Whether the records are being put in order at the start. Does not wait for the worker.
    pub fn putting_in_order(&self) -> bool {
        self.putting_in_order.load(std::sync::atomic::Ordering::SeqCst)
    }
}

/// For the smoke test of the installed test build (`app/smoke/again.mjs`): the file `restart-probe.txt`
/// in the records folder holds how many restarts are still to be made. Each start notes itself in
/// `restart-probe.log`, takes one off, and asks to be restarted, until none is left; then the file goes.
/// Without the file this does nothing, and only the test build calls it.
#[cfg_attr(not(feature = "test-updates"), allow(dead_code))]
pub fn probe(folder: &Path, restart: impl FnOnce()) {
    let file = folder.join("restart-probe.txt");
    let Some(left) = std::fs::read_to_string(&file).ok().and_then(|text| text.trim().parse::<u32>().ok()) else { return };
    use std::io::Write;
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(folder.join("restart-probe.log")).and_then(|mut log| writeln!(log, "start"));
    if left == 0 {
        let _ = std::fs::remove_file(&file);
    } else if std::fs::write(&file, (left - 1).to_string()).is_ok() {
        restart();
    }
}
