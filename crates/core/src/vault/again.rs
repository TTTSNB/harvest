//! The exchange of the records at a start: "Start over" and "Go back" (W3-help section 4).
//!
//! The running app only writes a note (`want`) and closes. The next start finishes the exchange
//! before anything opens the records (`exchange`), and the table of steps below says what a stop at
//! each of them leaves. The old records are set aside whole and never written to again; nothing is
//! ever replaced; so at every moment there are records that open, the old or the other set.
//!
//! | # | Step | Stopped here, the next start finds |
//! |---|------|-----|
//! | 1 | one more try is counted in the note | the note: begins again |
//! | 2 | the other set is built as `again.<writer>.new`, proved, its SHA-256 goes into the note, it gets the name `records.harvest.next` | the old records and perhaps an unfinished file (swept): begins again |
//! | 3 | the old records are set aside, `records.harvest` first | `.next` and some of the old names: goes on |
//! | 4 | `.next` gets the name `records.harvest`, never over a file | `.next` and no records: goes on here; records of the note's hash: done |
//! | 5 | the note says "exchanged", before anything opens the new records | the new records and "exchanged": step 5 again, never the exchange |
//! | 6 | the note is removed, last (`exchanged`) | |
use super::*;
use crate::model::{check, bring, Carried, Context, Numbers, Sure};
use sha2::{Digest, Sha256};
use std::io::Read;

/// Where the other set waits, complete and proved, until the old records are set aside.
const NEXT: &str = "records.harvest.next";
const NOTE: &str = "start-over.txt";
/// The name of the note in the records folder: the program looks whether it is there when it starts.
pub const NOTE_NAME: &str = NOTE;
/// What the next start finds in the note first.
const MAGIC: &str = "HARVEST start over";
/// An unfinished exchange is tried this many times; then the old records open as if nothing had been.
const TRIES: u8 = 3;
const NOTE_LIMIT: u64 = 4096;

/// Which set he wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wanted {
    /// A new set: no answers, the files stay.
    Begin,
    /// The set of the records that were left once, by their length and their head.
    Back { length: i64, head: [u8; 32] },
}

/// The records that were left: their length and head are how `Back` finds them again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Left {
    /// When they were left, in seconds since 1970.
    pub at: i64,
    pub length: i64,
    pub head: [u8; 32],
}

/// Why the exchange was not made. Only before step 3: the old records open as they were.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gave {
    /// The key is not in the credential store, or it does not open these records.
    NoKey(Why),
    /// The set he chose is not on this computer, or does not fit.
    NotFound,
    /// There is no room on the disk.
    Full,
    /// Three tries went by.
    Tries,
    /// Anything else that could not be built or proved.
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exchanged {
    /// No note: the start goes on as always.
    NoNote,
    /// The exchange is made, and the note says "exchanged". The caller does what is of the app's
    /// (the small files and the list), opens the records, and then calls `Vault::exchanged`.
    Done { wanted: Wanted, left: Option<Left> },
    /// Nothing changed, the note is gone: the old records open.
    GaveUp(Gave),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Note {
    pub(super) wanted: Wanted,
    pub(super) tries: u8,
    pub(super) left: Option<Left>,
    /// The SHA-256 of the other set, once it is built and proved.
    pub(super) next: Option<[u8; 32]>,
    pub(super) exchanged: bool,
}

impl Note {
    pub(super) fn text(&self) -> String {
        let mut out = format!("{MAGIC}\n");
        match self.wanted {
            Wanted::Begin => out.push_str("want begin\n"),
            Wanted::Back { length, head } => out.push_str(&format!("want back {length} {}\n", docs::hex32(&head))),
        }
        out.push_str(&format!("tries {}\n", self.tries));
        if let Some(l) = self.left {
            out.push_str(&format!("left {} {} {}\n", l.at, l.length, docs::hex32(&l.head)));
        }
        if let Some(h) = self.next {
            out.push_str(&format!("next {}\n", docs::hex32(&h)));
        }
        if self.exchanged {
            out.push_str("exchanged\n");
        }
        out
    }

    /// `None`: not a note of this program, or a part of it is not as it is written.
    pub(super) fn parse(text: &str) -> Option<Note> {
        let mut lines = text.lines();
        if lines.next()? != MAGIC { return None; }
        let (mut wanted, mut tries, mut left, mut next, mut exchanged) = (None, None, None, None, false);
        for line in lines {
            let parts: Vec<&str> = line.split(' ').collect();
            match parts.as_slice() {
                ["want", "begin"] => wanted = Some(Wanted::Begin),
                ["want", "back", length, head] => wanted = Some(Wanted::Back { length: length.parse().ok()?, head: docs::unhex32(head)? }),
                ["tries", n] => tries = Some(n.parse().ok()?),
                ["left", at, length, head] => left = Some(Left { at: at.parse().ok()?, length: length.parse().ok()?, head: docs::unhex32(head)? }),
                ["next", hash] => next = Some(docs::unhex32(hash)?),
                ["exchanged"] => exchanged = true,
                _ => return None,
            }
        }
        Some(Note { wanted: wanted?, tries: tries?, left, next, exchanged })
    }
}

/// What the other set is made of; `Steps::other` builds it.
pub(super) struct Make<'a> {
    pub key: &'a DataKey,
    /// The key rows of the records he leaves: the new set keeps them.
    pub rows: &'a Rows,
    /// What the records he leaves carry.
    pub carried: &'a Carried,
    pub sure: Sure,
    /// A copy of a set that was set aside is in the file already: only what it lacks is brought.
    pub exists: bool,
}

fn nonce24(bytes: &[u8]) -> Result<[u8; 24], VaultError> { bytes.try_into().map_err(|_| VaultError::Damaged) }
fn no_room(e: &rusqlite::Error) -> bool { matches!(e.sqlite_error_code(), Some(ErrorCode::DiskFull)) }

/// The real way to build the other set. Everything is written into `new`, a file nothing opens.
pub(super) fn make(new: &Path, m: &Make, cx: &mut Context) -> Result<(), VaultError> {
    let slot = m.rows.slot.as_ref().ok_or(VaultError::NoKeyPossible)?;
    if !m.exists {
        drop(Journal::open(new, m.key).map_err(journal_error)?);
        let (store, keyslot) = ((nonce24(&m.rows.nonce)?, m.rows.proof.clone()), (nonce24(&slot.nonce)?, slot.proof.clone()));
        write_rows(new, &m.rows.id, &slot.body, store, keyslot).map_err(|e| if no_room(&e) { VaultError::Full } else { VaultError::Io })?;
    }
    let mut records = open_records(new, m.key)?;
    // The row the live records hold is the one the words open: a copy of an older set gets it.
    if !read_rows(new)?.slot_proof_holds(m.key) && m.rows.slot_proof_holds(m.key) {
        records.mend_slot(slot).map_err(journal_error)?;
    }
    let mut model = Model::open(records).map_err(|_| VaultError::Io)?;
    bring(&mut model, m.carried, m.sure, cx).map_err(|e| if e.0 == crate::model::NO_ROOM { VaultError::Full } else { VaultError::Io })?;
    Ok(())
}

fn sha_of(path: &Path) -> io::Result<[u8; 32]> {
    let mut file = File::open(path)?;
    let (mut hash, mut piece) = (Sha256::new(), vec![0u8; 64 * 1024]);
    loop {
        match file.read(&mut piece)? {
            0 => return Ok(hash.finalize().into()),
            n => hash.update(&piece[..n]),
        }
    }
}

/// How the other set stands against the old: nothing the old carried may be missing.
fn holds_all(old: &Carried, new: &Carried, old_numbers: &Numbers, new_numbers: &Numbers) -> bool {
    old.files.iter().all(|f| new.files.iter().any(|g| g.sha256 == f.sha256))
        && old.exports.iter().all(|e| new.exports.iter().any(|g| (g.year, g.number) == (e.year, e.number)))
        && new_numbers.highest_paper() >= old_numbers.highest_paper()
        && new_numbers.highest_export() >= old_numbers.highest_export()
        && new.certainty == old.certainty
}

impl Vault {
    fn note(&self) -> Result<Option<Note>, VaultError> {
        match docs::read(&self.files(), &self.dir.join(NOTE), NOTE_LIMIT) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(_) => Err(VaultError::Held),
            Ok(bytes) => match std::str::from_utf8(&bytes).ok().and_then(Note::parse) {
                Some(note) => Ok(Some(note)),
                None => Err(VaultError::Damaged),
            },
        }
    }
    fn try_note(&self, note: &Note) -> io::Result<()> {
        docs::place(&self.files(), &self.dir.join(NOTE), &[note.text().as_bytes()])
    }
    fn put_note(&self, note: &Note) -> Result<(), VaultError> {
        self.try_note(note).map_err(|_| VaultError::Held)
    }
    /// What a note that cannot be written is: no room, or something else; never a held file.
    fn why_not_written(e: &io::Error) -> Gave {
        if e.kind() == io::ErrorKind::StorageFull { Gave::Full } else { Gave::Failed }
    }

    /// A restore ends a waiting exchange before it sets anything aside: the note and the second name
    /// hold nothing that is not in a file set aside. If they cannot go, nothing has been renamed yet, and
    /// the restore stops.
    pub(super) fn end_note(&self) -> Result<(), VaultError> {
        self.remove(NEXT).map_err(|_| VaultError::Io)?;
        self.remove(NOTE).map_err(|_| VaultError::Io)?;
        (self.steps.flush_dir)(&self.dir).map_err(|_| VaultError::Io)
    }

    /// What a note that waits asks for, if there is one that can be read.
    pub fn asked(&self) -> Option<Wanted> {
        self.note().ok().flatten().map(|note| note.wanted)
    }

    /// Step 3 of the running app: the note, and nothing else. The caller has the records closed
    /// and lets go of the lock; the next start does the rest.
    ///
    /// # Errors
    /// `WrongState`: no records here, or an exchange is under way. `Held`: the note could not be
    /// written, and nothing has changed.
    pub fn want(&self, wanted: &Wanted) -> Result<(), VaultError> {
        if !self.has(DB)? || self.has(NOTE)? { return Err(VaultError::WrongState); }
        // No room for the note is told as no room.
        self.try_note(&Note { wanted: *wanted, tries: 0, left: None, next: None, exchanged: false })
            .map_err(|e| if e.kind() == io::ErrorKind::StorageFull { VaultError::Full } else { VaultError::Held })
    }

    /// Step 6: the exchange is over for good. The note goes last.
    ///
    /// # Errors
    /// `Held`: a file is held; the next start does this again.
    pub fn exchanged(&self) -> Result<(), VaultError> {
        // The second name of the new records, if hard links gave it one.
        self.remove(NEXT).map_err(|_| VaultError::Held)?;
        self.remove(NOTE).map_err(|_| VaultError::Held)?;
        (self.steps.flush_dir)(&self.dir).map_err(|_| VaultError::Held)
    }

    /// The exchange, when a note asks for it. Before `start`: it takes the folder as it finds it,
    /// whatever step the last start was stopped at, and goes on from there.
    ///
    /// # Errors
    /// `Held`: a file is held or a step failed after the old records were set aside; nothing is
    /// lost, and the same call goes on. `Damaged`: the note or the file it names is not as it was
    /// written.
    pub fn exchange(&self, s: &dyn SecretStore, cx: &mut Context) -> Result<Exchanged, VaultError> {
        let note = match self.note() {
            Ok(Some(note)) => note,
            Ok(None) => return Ok(Exchanged::NoNote),
            // Not a note of ours: where there are records, they are the records, whichever set they
            // are, and nothing is left to carry out.
            Err(VaultError::Damaged) if self.has(DB)? => return self.give_up(Gave::Failed),
            Err(e) => return Err(e),
        };
        if note.exchanged {
            return Ok(Exchanged::Done { wanted: note.wanted, left: note.left });
        }
        let Some(hash) = note.next else { return self.before(note, s, cx) };
        match self.stage(&hash) {
            Ok(Stage::Ready) => self.carry_on(note, true),
            Ok(Stage::Done) => self.carry_on(note, false),
            // The "exchanged" of the note was lost with the rest of a power cut, and the new records
            // have written since: the old set is a file set aside already, so this is past step 3.
            Ok(Stage::Before) => match self.left_is(&note, s)? {
                Left_::Aside => self.carry_on(note, false),
                // The records here are the set that was left: nothing is to be exchanged.
                Left_::Here => self.give_up(Gave::Failed),
                Left_::Nowhere => self.before(note, s, cx),
            },
            // No records and no proved other set: the set that was left gets its place back, as a copy.
            Err(e @ (VaultError::Damaged | VaultError::RecordsGone)) if note.left.is_some() && !self.has(DB)? => {
                if self.put_back(&note, s) { self.give_up(Gave::Failed) } else { Err(e) }
            }
            Err(e) => Err(e),
        }
    }

    /// Whether the other set is built, proved and still the one the note names: `.next` is there
    /// and holds its bytes, or it already is the records.
    fn stage(&self, hash: &[u8; 32]) -> Result<Stage, VaultError> {
        let (db, next) = (self.dir.join(DB), self.dir.join(NEXT));
        let same = |path: &Path| self.retry(|| sha_of(path)).map(|found| found == *hash).map_err(|_| VaultError::Held);
        if self.has(DB)? && same(&db)? { return Ok(Stage::Done); }
        if self.has(NEXT)? {
            if same(&next)? { return Ok(Stage::Ready); }
            // Not what was proved. Before step 3 it is ours to remove; after, there is nothing to remove it for.
            if !self.has(DB)? { return Err(VaultError::Damaged); }
            self.remove(NEXT).map_err(|_| VaultError::Held)?;
        } else if !self.has(DB)? {
            // Neither the records nor the other set: only a disk that lies can come to this.
            return Err(VaultError::RecordsGone);
        }
        Ok(Stage::Before)
    }

    /// The files set aside, newest first.
    fn asides(&self) -> Vec<PathBuf> {
        let number = |n: &String| n.to_ascii_lowercase().strip_prefix(ASIDE).and_then(|rest| rest.parse::<u32>().ok());
        let mut found: Vec<(u32, String)> = self.names(&self.dir).unwrap_or_default().into_iter().filter_map(|n| number(&n).map(|k| (k, n))).collect();
        found.sort_by(|a, b| b.cmp(a));
        found.into_iter().map(|(_, n)| self.dir.join(n)).collect()
    }

    /// Where the set the note says was left is: set aside (the records here are the other set), or the records
    /// here themselves (nothing was exchanged, or it was put back), or nowhere. A copy that cannot be made now
    /// is a held file, not "nowhere".
    fn left_is(&self, note: &Note, s: &dyn SecretStore) -> Result<Left_, VaultError> {
        let Some(left) = note.left else { return Ok(Left_::Nowhere) };
        let db = self.dir.join(DB);
        let Ok(rows) = (if hot(&db) { read_rows(&db) } else { look_at(&db) }) else { return Ok(Left_::Nowhere) };
        let Ok(Some(key)) = s.load(&rows.id) else { return Ok(Left_::Nowhere) };
        if fits(&db, &rows.id, &key, left.length, &left.head) { return Ok(Left_::Here); }
        let new = docs::new_name(&self.dir.join("again"));
        let found = self.copy_earlier(left.length, &left.head, &rows.id, &key, &new, true);
        self.discard(&new);
        match found {
            Ok(()) => Ok(Left_::Aside),
            Err(Gave::NotFound) => Ok(Left_::Nowhere),
            Err(_) => Err(VaultError::Held),
        }
    }

    /// Names a copy of the set that was left as the records. `false`: none could be.
    fn put_back(&self, note: &Note, s: &dyn SecretStore) -> bool {
        let Some(left) = note.left else { return false };
        let new = docs::new_name(&self.dir.join("again"));
        let files = self.files();
        let mut done = false;
        for from in self.asides() {
            if fs::metadata(beside(&from, "-wal")).is_ok_and(|m| m.len() > 0) { continue; }
            if backup::clear(&files, &new).is_err() || docs::copy(&files, &from, &new).is_err() { continue; }
            let Ok(rows) = look_at(&new) else { continue };
            let Ok(Some(key)) = s.load(&rows.id) else { continue };
            if fits(&new, &rows.id, &key, left.length, &left.head) {
                done = self.name_as(&new, &self.dir.join(DB)).is_ok();
                break;
            }
        }
        self.discard(&new);
        done
    }

    fn give_up(&self, why: Gave) -> Result<Exchanged, VaultError> {
        self.sweep();
        self.remove(NEXT).map_err(|_| VaultError::Held)?;
        self.remove(NOTE).map_err(|_| VaultError::Held)?;
        (self.steps.flush_dir)(&self.dir).map_err(|_| VaultError::Held)?;
        Ok(Exchanged::GaveUp(why))
    }

    /// Steps 1 and 2.
    fn before(&self, mut note: Note, s: &dyn SecretStore, cx: &mut Context) -> Result<Exchanged, VaultError> {
        if note.tries >= TRIES { return self.give_up(Gave::Tries); }
        note.tries += 1;
        // No room for sixty bytes, while the records are where they were: nothing is changed.
        if let Err(e) = self.try_note(&note) { return self.give_up(Self::why_not_written(&e)); }
        // What an earlier try left is not wanted.
        self.sweep();
        match self.build(&mut note, s, cx) {
            Ok(()) => self.carry_on(note, true),
            Err(why) => self.give_up(why),
        }
    }

    /// Step 2: builds the other set, proves it, and gives it its second name.
    fn build(&self, note: &mut Note, s: &dyn SecretStore, cx: &mut Context) -> Result<(), Gave> {
        let path = self.dir.join(DB);
        if !self.has(DB).map_err(|_| Gave::Failed)? { return Err(Gave::Failed); }
        let rows = (if hot(&path) { read_rows(&path) } else { look_at(&path) }).map_err(|_| Gave::Failed)?;
        let key = match s.load(&rows.id) {
            Ok(Some(key)) if rows.store_proof_holds(&key) => key,
            Ok(Some(_)) | Err(StoreError::Malformed) => return Err(Gave::NoKey(Why::Mismatch)),
            Ok(None) => return Err(Gave::NoKey(Why::Missing)),
            Err(StoreError::Unavailable) => return Err(Gave::NoKey(Why::Unavailable)),
        };
        // What he leaves, read once; the records are closed again before anything else is done.
        let (carried, old_numbers, left) = {
            let model = Model::open(open_records(&path, &key).map_err(|_| Gave::Failed)?).map_err(|_| Gave::Failed)?;
            let length = model.records().len();
            let left = Left { at: cx.now.0, length, head: model.records().head_at(length).unwrap_or_default() };
            (Carried::of(&model).map_err(|_| Gave::Failed)?, Numbers::of(&model).map_err(|_| Gave::Failed)?, left)
        };
        // The set that is set aside must be whole by itself: no log may hold what the file lacks.
        if !self.log_empty(&path) { return Err(Gave::Failed); }
        let new = docs::new_name(&self.dir.join("again"));
        let made = self.make_other(&new, note.wanted, &rows, &key, &carried, &old_numbers, cx);
        let hash = match made {
            Ok(hash) => hash,
            Err(why) => {
                self.discard(&new);
                return Err(why);
            }
        };
        // The note first: a stop between the two leaves a hash and no `.next`, and that is step 1 again.
        note.left = Some(left);
        note.next = Some(hash);
        if let Err(why) = self.try_note(note).map_err(|e| Self::why_not_written(&e)).and_then(|()| self.name_as(&new, &self.dir.join(NEXT)).map_err(|_| Gave::Failed)) {
            self.discard(&new);
            return Err(why);
        }
        // From here on the second name is `.next` and the working name goes.
        self.discard(&new);
        (self.steps.flush_dir)(&self.dir).map_err(|_| Gave::Failed)
    }

    /// The other set as a closed, proved file. Returns its SHA-256.
    #[allow(clippy::too_many_arguments)]
    fn make_other(&self, new: &Path, wanted: Wanted, rows: &Rows, key: &DataKey, carried: &Carried, old_numbers: &Numbers, cx: &mut Context) -> Result<[u8; 32], Gave> {
        let files = self.files();
        backup::clear(&files, new).map_err(|_| Gave::Failed)?;
        let exists = match wanted {
            Wanted::Begin => false,
            Wanted::Back { length, head } => {
                self.copy_earlier(length, &head, &rows.id, key, new, false)?;
                true
            }
        };
        let sure = if exists { Sure::IfDiffers } else { Sure::Always };
        (self.steps.other)(new, &Make { key, rows, carried, sure, exists }, cx).map_err(|e| if e == VaultError::Full { Gave::Full } else { Gave::Failed })?;
        if !self.log_empty(new) { return Err(Gave::Failed); }
        self.prove_other(new, rows, key, carried, old_numbers)?;
        // Proving only looked; it must leave nothing in a log either.
        if !self.log_empty(new) { return Err(Gave::Failed); }
        self.retry(|| (self.steps.flush)(new)).map_err(|_| Gave::Failed)?;
        self.retry(|| sha_of(new)).map_err(|_| Gave::Failed)
    }

    /// Looks for the set he chose among the files set aside, newest first, and copies it to `new`.
    fn copy_earlier(&self, length: i64, head: &[u8; 32], id: &StoreId, key: &DataKey, new: &Path, strict: bool) -> Result<(), Gave> {
        let number = |n: &String| n.to_ascii_lowercase().strip_prefix(ASIDE).and_then(|rest| rest.parse::<u32>().ok());
        let mut asides: Vec<(u32, String)> = self.names(&self.dir).map_err(|_| Gave::Failed)?.into_iter().filter_map(|n| number(&n).map(|k| (k, n))).collect();
        asides.sort_by(|a, b| b.cmp(a));
        let files = self.files();
        for (_, name) in asides {
            let from = self.dir.join(name);
            // A log with something in it: the file alone is not that set.
            if fs::metadata(beside(&from, "-wal")).is_ok_and(|m| m.len() > 0) { continue; }
            backup::clear(&files, new).map_err(|_| Gave::Failed)?;
            match docs::copy(&files, &from, new) {
                Ok(()) => {}
                // A file that cannot be read now is passed over for the next, unless the answer must be sure.
                Err(Cut::From(_)) if !strict => continue,
                Err(Cut::From(_)) => return Err(Gave::Failed),
                Err(Cut::To(e)) => return Err(if e.kind() == io::ErrorKind::StorageFull { Gave::Full } else { Gave::Failed }),
            }
            if fits(new, id, key, length, head) { return Ok(()); }
        }
        backup::clear(&files, new).map_err(|_| Gave::Failed)?;
        Err(Gave::NotFound)
    }

    /// The new file opens with the key, holds both proofs, passes the check, and has everything
    /// the old records carried.
    fn prove_other(&self, new: &Path, rows: &Rows, key: &DataKey, old: &Carried, old_numbers: &Numbers) -> Result<(), Gave> {
        let now = look_at(new).map_err(|_| Gave::Failed)?;
        if now.id != rows.id || !now.store_proof_holds(key) || now.slot_proof_holds(key) != rows.slot_proof_holds(key) {
            return Err(Gave::Failed);
        }
        let model = Model::open(Records::load(Journal::read_only(new, key).map_err(|_| Gave::Failed)?).map_err(|_| Gave::Failed)?).map_err(|_| Gave::Failed)?;
        if !check::all(&model).map_err(|_| Gave::Failed)?.is_empty() { return Err(Gave::Failed); }
        let (carried, numbers) = (Carried::of(&model).map_err(|_| Gave::Failed)?, Numbers::of(&model).map_err(|_| Gave::Failed)?);
        let fine = holds_all(old, &carried, old_numbers, &numbers);
        if fine { Ok(()) } else { Err(Gave::Failed) }
    }

    /// Steps 3 to 5. `move_records`: the records are the old ones still, or something of them is.
    fn carry_on(&self, mut note: Note, move_records: bool) -> Result<Exchanged, VaultError> {
        let (db, next) = (self.dir.join(DB), self.dir.join(NEXT));
        if move_records {
            // Step 3. Anything left of the old names is set aside; none may be left after.
            self.set_aside().map_err(|_| VaultError::Held)?;
            for name in LIVE {
                if self.has(name)? { return Err(VaultError::Held); }
            }
            // Step 4.
            self.name_as(&next, &db).map_err(|_| VaultError::Held)?;
        }
        (self.steps.flush_dir)(&self.dir).map_err(|_| VaultError::Held)?;
        // Step 5: before anything opens the new records, which may change their bytes.
        note.exchanged = true;
        // No room for the note is told as no room: the records are the new set already.
        self.try_note(&note).map_err(|e| if e.kind() == io::ErrorKind::StorageFull { VaultError::Full } else { VaultError::Held })?;
        // The second name goes now if it can; if not, `exchanged` removes it.
        let _ = self.remove(NEXT);
        Ok(Exchanged::Done { wanted: note.wanted, left: note.left })
    }
}

enum Stage { Before, Ready, Done }
/// Where the set that was left is.
#[allow(non_camel_case_types)]
enum Left_ { Aside, Here, Nowhere }

/// Whether the file is the set of this store with this length and head.
fn fits(path: &Path, id: &StoreId, key: &DataKey, length: i64, head: &[u8; 32]) -> bool {
    let Ok(rows) = look_at(path) else { return false };
    if rows.id != *id || !rows.store_proof_holds(key) { return false; }
    Journal::read_only(path, key).ok().and_then(|j| Records::load(j).ok()).is_some_and(|r| r.len() == length && r.head_at(length) == Some(*head))
}
