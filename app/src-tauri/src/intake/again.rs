//! What the page reads before "Start over" or "Go back" (W3-help section 6): how much of his work a start over
//! clears and what stays, counted in his words, and the records he left before.
use super::{engine::Intake, locked, Code};
use harvest_core::{docs, model::{Cleared, State}};
use serde::Serialize;

/// The records he left, as he sees them: the day, and which they are.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Earlier {
    pub at: i64,
    /// Which set; what `again_back` is given.
    pub head: String,
}

/// What is read before the dialog: counts, never names.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Look {
    pub sorted: u32,
    pub rules: u32,
    pub categories: u32,
    pub accounts: u32,
    /// What else he said that is cleared and no number above counts (the company question, a changed amount, joined shops, a
    /// workbook's year, a file taken out, an export): only whether there is any is told, in a word.
    pub other: u32,
    /// Stored files.
    pub files: u32,
    /// Files he took out, which are read and counted again.
    pub taken_out: u32,
    /// Stored files that are not on this PC any more.
    pub missing: u32,
    /// The years of which an export is in force.
    pub exported: Vec<i32>,
    /// Why there is no backup to make first: no place, or a place that is gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup: Option<Code>,
    pub earlier: Vec<Earlier>,
}

impl Intake {
    /// `None`: the records could not be read now.
    pub fn again_look(&self) -> Option<Look> {
        let settings = locked(&self.settings).clone();
        let backup = match settings.backup.as_deref() {
            None => Some(Code::BackupNone),
            Some(place) if !place.is_dir() => Some(Code::BackupPlaceMissing),
            Some(_) => None,
        };
        let (cleared, files, taken_out, exported, listed) = self.shared.desk.his(|m| {
            let cleared = Cleared::of(m).ok()?;
            let rows = m.documents();
            let taken = rows.iter().filter(|d| matches!(d.state, State::Out(_))).count();
            let listed: Vec<[u8; 32]> = rows.iter().map(|d| d.id.sha256()).collect();
            Some((cleared, rows.len(), taken, m.ledger().exported().iter().copied().collect::<Vec<i32>>(), listed))
        })??;
        let missing = self.shared.docs.look(&listed).map_or(0, |l: docs::Look| l.missing.len());
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        Some(Look {
            sorted: cleared.sorted, rules: cleared.rules, categories: cleared.categories, accounts: cleared.accounts, other: cleared.other,
            files: count(files), taken_out: count(taken_out), missing: count(missing), exported, backup,
            earlier: settings.earlier.iter().rev().map(|e| Earlier { at: e.at, head: head_hex(&e.head) }).collect(),
        })
    }

    /// For tests: a line on the list of records he left.
    #[cfg(test)]
    pub fn list_earlier_for_tests(&self, line: super::settings::LastGood) {
        let _ = self.change(|s| s.earlier.push(line));
    }

    /// For tests: a turn that is in hand, which intake must wait for before it rests.
    #[cfg(test)]
    pub fn hold_a_turn_for_tests(&self) { self.turning.fetch_add(1, std::sync::atomic::Ordering::SeqCst); }
    #[cfg(test)]
    pub fn let_the_turn_go_for_tests(&self) { self.turning.fetch_sub(1, std::sync::atomic::Ordering::SeqCst); }

    /// A note of an exchange is waiting in the records folder.
    pub fn note_waits(&self) -> bool {
        self.records.join(harvest_core::vault::NOTE_NAME).exists()
    }

    /// The records he left, by the head `again_look` gave: their length and head.
    pub fn earlier_by(&self, head: &str) -> Option<(i64, [u8; 32])> {
        locked(&self.settings).earlier.iter().find(|e| head_hex(&e.head) == head).map(|e| (e.length, e.head))
    }
}

fn head_hex(head: &[u8; 32]) -> String {
    head.iter().map(|b| format!("{b:02x}")).collect()
}
