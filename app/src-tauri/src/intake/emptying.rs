//! Which inbox files may leave the inbox (section 11); `recycle` moves them. Only a file whose
//! document is counted, asks nothing and is in the last backup. Whatever cannot be decided stays.
use super::{engine::{bin_token, Intake}, locked, read::QUESTIONS, settings::{Folder, Outcome}};
use crate::recycle::{self, Bin, Moved};
use harvest_core::{backup::Backup, model::{ids::DocumentId, Model, State}};
use std::{collections::{BTreeMap, HashSet}, fs, path::PathBuf, sync::{atomic::Ordering, Mutex, OnceLock}};

const EVERY: i64 = 10;

#[derive(Default)]
pub struct Emptying {
    bin: OnceLock<Box<dyn Bin>>,
    /// When the next turn is due; held while files move.
    next: Mutex<i64>,
    /// Paths the bin would not take, which are not tried again in this run; true: dismissed.
    refused: Mutex<BTreeMap<String, bool>>,
}

impl Emptying {
    /// The files to tell him of.
    pub fn refused(&self) -> Vec<String> {
        locked(&self.refused).iter().filter(|r| !r.1).map(|r| r.0.clone()).collect()
    }
    pub fn dismiss(&self, token_of: &str) {
        for (path, dismissed) in locked(&self.refused).iter_mut() {
            if bin_token(path) == token_of { *dismissed = true; }
        }
    }
    /// The inbox has taken a file at this path again: it is a new one to the bin.
    pub fn forget(&self, path: &str) {
        locked(&self.refused).remove(path);
    }
}

/// Those of `wanted` that may go, provided all of the records are what was backed up.
fn may_go(m: &Model, length: i64, head: [u8; 32], wanted: &[[u8; 32]]) -> HashSet<[u8; 32]> {
    let none = HashSet::new();
    if m.records().len() != length || m.head_at(length) != Some(head) { return none; }
    // Documents an open question is about.
    let mut asked = HashSet::new();
    for charge in m.not_answered() {
        let Ok(lines) = m.lines(&charge) else { return none };
        asked.extend(lines.iter().map(|l| l.1.sha256()));
    }
    for document in m.queue() {
        if let State::Refused { name, against: Some(other) } = &document.state {
            if QUESTIONS.contains(&name.as_str()) { asked.insert(other.sha256()); }
        }
    }
    wanted.iter()
        .filter(|d| !asked.contains(*d) && matches!(m.document(&DocumentId::of(d)), Ok(State::In(_))))
        .copied()
        .collect()
}

impl Intake {
    /// The Recycle Bin of this computer. Without one nothing leaves a folder.
    pub fn set_bin(&self, bin: Box<dyn Bin>) {
        let _ = self.emptying.bin.set(bin);
    }

    /// Brings back what a stop left aside, then moves what may go. `false`: nothing moved.
    pub fn turn_bin(&self) -> bool {
        if !self.may_work() { return false; }
        let Some(bin) = self.emptying.bin.get() else { return false };
        let mut next = locked(&self.emptying.next);
        let now = self.shared.now();
        if now < *next { return false; }
        *next = now + EVERY;
        let settings = locked(&self.settings).clone();
        let Some(inbox) = &settings.inbox else { return false };
        recycle::recover(inbox);
        // Lost settings: what he had chosen is not known.
        if self.lost.load(Ordering::SeqCst) || !settings.empty_inbox { return false; }
        // Nor what he dropped, without the list; and a part that failed is not trusted to judge.
        let shared = &self.shared;
        if shared.seen_unread.load(Ordering::SeqCst) || shared.seen_lost.load(Ordering::SeqCst) || self.hurt.load(Ordering::SeqCst) {
            return false;
        }
        let (Some(place), Some(good)) = (&settings.backup, &settings.good) else { return false };
        if !place.is_dir() { return false; }
        let (files, dropped) = {
            let seen = locked(&self.shared.seen);
            let refused = locked(&self.emptying.refused);
            let files: Vec<(String, [u8; 32])> = seen.folder(Folder::Inbox).iter()
                .filter_map(|(path, file)| match file.outcome {
                    Outcome::Document(d) if !refused.contains_key(path) => Some((path.clone(), d)),
                    _ => None,
                })
                .collect();
            let dropped: Vec<PathBuf> = seen.was_dropped.iter().chain(&seen.dropped).cloned().collect();
            (files, dropped)
        };
        // Not found or not readable at the last look: whatever is at that path now stays.
        let stalled = self.stalled_in_inbox();
        let files: Vec<(String, [u8; 32])> = files.into_iter().filter(|f| !stalled.contains(&f.0)).collect();
        if files.is_empty() { return false; }
        let (length, head) = (good.length, good.head);
        let wanted: Vec<[u8; 32]> = files.iter().map(|f| f.1).collect();
        let Some(go) = self.shared.desk.ask(move |m| may_go(m, length, head, &wanted)) else { return false };
        let real = |p: &PathBuf| fs::canonicalize(p).unwrap_or_else(|_| p.clone());
        let root = real(inbox);
        // A dropped path that is the inbox or around it says nothing about the inbox's own files.
        let mut barred: Vec<PathBuf> = dropped.iter().map(real).filter(|p| *p != root && p.starts_with(&root)).collect();
        barred.extend(settings.watched.iter().map(real));
        let backup = Backup::at(place, &self.backups.id);
        let mut moved = false;
        for (path, document) in files.iter().filter(|f| go.contains(&f.1)) {
            if !self.may_work() || !locked(&self.settings).empty_inbox { break; }
            if !backup.holds(&self.shared.docs, document) { continue; }
            match recycle::to_bin(inbox, path, document, &barred, &**bin, &|| {}) {
                Moved::Binned => moved = true,
                Moved::Refused => { locked(&self.emptying.refused).insert(path.clone(), false); }
                Moved::Stayed => {}
            }
        }
        moved
    }
}
