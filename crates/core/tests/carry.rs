//! A number once given is never given to anything else (W3-help section 5, task H2), tried through
//! the real vault: backups, kept backups and restores on this PC or a new one. The walk over plain
//! sets of records, with start over and go back, is in `src/model/carry_tests.rs`. Every value is
//! invented and every seed is fixed.
mod common;
use common::*;
use harvest_core::{
    backup::{Backup, BackupError, Found, Good, Live},
    docs::Docs,
    journal::{DataKey, SlotRow},
    model::{
        account_change, answer_change, check, ids::DocumentId, Account, PaidFrom, numbers_change, store_change, Answer, Carried, Cleared, Context, Decision, ExportKept, File, Filing, Model, Owner, Use, UsedFor, Whose,
        LEAP, LEAP_EXPORTS,
    },
    slot::StoreId,
    vault::{SecretStore, Shown, Side, StoreError, Vault, VaultError},
};
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};

/// Histories of the walk over models, and of the walk over the real vault, which derives a key at
/// every restore and so is run for fewer.
const VAULT_WALKS: u64 = 20;
const STEPS: usize = 12;
/// Each computer mints ids and invents files of its own, as two real ones would.
static COMPUTERS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
fn computer() -> u64 { COMPUTERS.fetch_add(1, std::sync::atomic::Ordering::SeqCst) }

const T0: i64 = 1_768_478_400;
const DAY: i64 = 86_400;

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1) }
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

/// Every number ever given to anything, in any set of records, even one that was lost since.
#[derive(Default)]
struct Ledger {
    papers: BTreeMap<u32, [u8; 32]>,
    exports: BTreeMap<(i32, u32), [u8; 32]>,
}
impl Ledger {
    /// What a set of records says must be what was given: no number says two things.
    fn agrees(&self, m: &Model, what: &str) {
        for (id, n) in m.paper_numbers().expect("reads") {
            assert_eq!(self.papers.get(&n), Some(&id.sha256()), "{what}: a paper has a number that was given to another or to none");
        }
        for e in Carried::of(m).expect("carries").exports {
            assert_eq!(self.exports.get(&(e.year, e.number)), Some(&e.workbook), "{what}: an export has a number that was given to another or to none");
        }
    }
}

/// A context with the one clock of the tests.
fn cx(mint: &mut Counted) -> Context<'_> { Context { now: NOW, mint } }

fn hash32(n: u64, salt: u8) -> [u8; 32] {
    let mut out = [salt; 32];
    out[..8].copy_from_slice(&n.to_le_bytes());
    out
}

fn kept(year: i32, number: u32, workbook: [u8; 32]) -> ExportKept {
    ExportKept {
        year,
        number,
        workbook,
        packet: hash32(u64::from(number), 0x42),
        workbook_name: format!("Rental {year} workbook {number}.xlsx"),
        packet_name: format!("Rental {year} papers {number}.zip"),
        only_sums: false,
        figures: vec![],
    }
}


fn give_file(m: &mut Model, mint: &mut Counted, n: u64) -> DocumentId {
    let sha256 = hash32(n, 0x11);
    let name = format!("file {n}.pdf");
    let built = store_change(m, &File { sha256, name: &name, bytes: 1_000, media_type: "application/pdf", pages: Some(1) }, &mut cx(mint)).expect("builds").expect("new");
    m.commit(built).expect("commits");
    DocumentId::of(&sha256)
}

/// The numbering of some files and one export, the way the export does it: numbers first, then the
/// export, each in a change of its own. What is new is entered in the ledger, which refuses a number
/// that was given before.
fn export(m: &mut Model, mint: &mut Counted, ledger: &mut Ledger, year: i32, files: usize, what: &str) {
    let numbered = m.paper_numbers().expect("reads");
    let todo: Vec<DocumentId> = m.documents().into_iter().map(|d| d.id).filter(|id| !numbered.contains_key(id)).take(files).collect();
    if !todo.is_empty() {
        let built = numbers_change(m, &todo, &mut cx(mint)).expect("builds").expect("new numbers");
        m.commit(built).expect("commits");
        let after = m.paper_numbers().expect("reads");
        for id in &todo {
            let n = after[id];
            assert!(ledger.papers.insert(n, id.sha256()).is_none(), "{what}: the number {n} of a paper was given before");
        }
    }
    let number = m.next_export(year).expect("reads");
    let workbook = hash32(u64::from(number) + (u64::try_from(year).expect("a year") << 32), 0x22);
    let one = kept(year, number, workbook);
    let built = answer_change(m, &[Answer { decision: Decision::Export(one), reason: None }], &mut cx(mint)).expect("builds");
    m.commit(built).expect("commits");
    assert!(ledger.exports.insert((year, number), workbook).is_none(), "{what}: the number {number} of an export of {year} was given before");
}


// ---- the real vault ----

#[derive(Default)]
struct Memory(RefCell<BTreeMap<String, [u8; 32]>>);
impl SecretStore for Memory {
    fn load(&self, id: &StoreId) -> Result<Option<DataKey>, StoreError> { Ok(self.0.borrow().get(&id.hex()).map(|k| DataKey::from_bytes(*k))) }
    fn save(&self, id: &StoreId, key: &DataKey) -> Result<(), StoreError> {
        self.0.borrow_mut().insert(id.hex(), *key.expose());
        Ok(())
    }
}

fn id_of(dir: &Path) -> StoreId {
    let db = Connection::open(dir.join("records.harvest")).expect("opens");
    let id: Vec<u8> = db.query_row("SELECT id FROM store", [], |r| r.get(0)).expect("an id");
    StoreId::from_bytes(id.try_into().expect("16 bytes"))
}

/// A set-up computer, whose records may be closed for a restore.
struct Pc {
    dir: tempfile::TempDir,
    vault: Vault,
    store: Memory,
    words: String,
    id: StoreId,
    model: RefCell<Option<Model>>,
    docs: Option<Arc<Docs>>,
    mint: RefCell<Counted>,
    files: u64,
}
impl Live for Pc {
    fn head_at(&self, length: i64) -> Option<[u8; 32]> { self.model.borrow().as_ref().and_then(|m| m.head_at(length)) }
    fn documents(&self) -> Vec<[u8; 32]> { self.model.borrow().as_ref().map(|m| m.documents().iter().map(|d| d.id.sha256()).collect()).unwrap_or_default() }
    fn mend_slot(&self, row: SlotRow) -> bool { self.model.borrow_mut().as_mut().is_some_and(|m| m.mend_slot(&row).is_ok()) }
}

impl Pc {
    fn new() -> Pc {
        let dir = tempfile::tempdir().expect("a folder");
        let vault = Vault::acquire(dir.path()).expect("lock");
        let store = Memory::default();
        let pending = vault.begin().expect("begin");
        let words = pending.words().join(" ");
        let opened = vault.finish(&pending, &words, false, &store).expect("finish");
        let id = id_of(dir.path());
        Pc { dir, vault, store, words, id, model: RefCell::new(Some(Model::open(opened.records).expect("a model"))), docs: Some(opened.docs), mint: RefCell::new(Counted(u128::from(computer()) << 64)), files: computer() << 32 }
    }
    /// The same store on another computer, with nothing but the words.
    fn elsewhere(&self) -> Pc {
        let dir = tempfile::tempdir().expect("a folder");
        let vault = Vault::acquire(dir.path()).expect("lock");
        Pc { dir, vault, store: Memory::default(), words: self.words.clone(), id: self.id, model: RefCell::new(None), docs: None, mint: RefCell::new(Counted(u128::from(computer()) << 64)), files: computer() << 32 }
    }
    fn records(&self) -> PathBuf { self.dir.path().join("records.harvest") }
    fn with<T>(&self, run: impl FnOnce(&mut Model, &mut Counted) -> T) -> T {
        run(self.model.borrow_mut().as_mut().expect("open"), &mut self.mint.borrow_mut())
    }
    fn add(&mut self) {
        self.files += 1;
        let bytes = format!("an invented file, number {:06}", self.files).into_bytes();
        let sha256: [u8; 32] = Sha256::digest(&bytes).into();
        self.docs.as_ref().expect("set up").put(&sha256, bytes, "f.pdf", NOW.0).expect("sealed");
        self.with(|m, mint| {
            let built = store_change(m, &File { sha256, name: "f.pdf", bytes: 30, media_type: "application/pdf", pages: Some(1) }, &mut cx(mint)).expect("builds").expect("new");
            m.commit(built).expect("commits");
        });
    }
    fn export(&self, ledger: &mut Ledger, year: i32, files: usize, what: &str) {
        self.with(|m, mint| export(m, mint, ledger, year, files, what));
    }
    fn backup(&self, place: &Path, now: i64) -> Good {
        Backup::at(place, &self.id).make(&self.records(), self.docs.as_ref().expect("set up"), self, "", now, &|| true).expect("a good backup")
    }
    fn adopt(&self, opened: harvest_core::vault::Opened) -> Option<Arc<Docs>> {
        *self.model.borrow_mut() = Some(Model::open(opened.records).expect("a model"));
        Some(opened.docs)
    }
    /// A restore from `found[at..]`, with `found[..at]` newer, as the screen does it. The records
    /// that come out are the ones in hand from then on.
    fn try_restore(&mut self, found: &[Found], at: usize, side: Side) -> Result<Done, VaultError> {
        drop(self.model.borrow_mut().take());
        let (newer, from) = found.split_at(at);
        let done = match self.vault.restore_with(newer, from, &self.words, &self.store, &|_, _| true) {
            Err(VaultError::Parted { here, backup }) => {
                let shown = Shown { here: Some(here), backup };
                self.vault.restore_parted_with(newer, side, &shown, from, &self.words, &self.store, &|_, _| true)
            }
            other => other,
        }?;
        let (leapt, kept_live) = (done.leapt, done.kept_live);
        self.docs = self.adopt(done.opened);
        Ok(Done { leapt, kept_live })
    }
    fn restore(&mut self, found: &[Found], at: usize, side: Side) -> Done {
        self.try_restore(found, at, side).unwrap_or_else(|e| panic!("a restore that works today fails: {e:?}"))
    }
    /// The records as an older state of them: `bytes` were read earlier from the live file.
    fn put_back(&self, bytes: &[u8]) {
        drop(self.model.borrow_mut().take());
        for ending in ["-wal", "-shm"] {
            let _ = std::fs::remove_file(self.dir.path().join(format!("records.harvest{ending}")));
        }
        std::fs::write(self.records(), bytes).expect("put back");
    }
    fn floors(&self) -> (i64, i64) {
        self.with(|m, _| (m.papers_above().expect("reads"), m.exports_above().expect("reads")))
    }
}

/// What a restore says of itself that these tests look at.
struct Done {
    leapt: Option<u32>,
    kept_live: bool,
}

fn find(place: &Path) -> Vec<Found> { Backup::find(place).expect("finds") }

#[test]
fn a_restore_over_records_that_went_another_way_brings_no_paper_and_raises_the_floors() {
    let mut ledger = Ledger::default();
    let mut old = Pc::new();
    for _ in 0..3 { old.add(); }
    let place = tempfile::tempdir().expect("a place");
    old.backup(place.path(), T0);

    // A new computer is restored from that backup, and goes on in a way of its own.
    let mut new = old.elsewhere();
    let found = find(place.path());
    assert_eq!(new.restore(&found, 0, Side::Backup).leapt, Some(u32::try_from(LEAP).expect("small") + 1), "a computer with nothing leaps, once");
    assert_eq!(new.floors(), (LEAP, LEAP_EXPORTS));
    new.export(&mut ledger, 2025, 3, "new PC");
    let given = new.with(|m, _| m.paper_numbers().expect("reads"));
    assert_eq!(given.len(), 3);
    // The old computer goes on in another way, and is backed up in the same place.
    old.add();
    old.backup(place.path(), T0 + DAY);

    // Records that have gone different ways: he uses the backup. It comes back as it was, and the
    // floors stand over what the other way gave.
    let found = find(place.path());
    assert_eq!(found.len(), 2);
    let done = new.restore(&found, 0, Side::Backup);
    assert_eq!(done.leapt, None, "everything could be read: it only raised");
    let top = given.values().copied().max().map(i64::from).expect("some");
    new.with(|m, mint| {
        assert!(m.paper_numbers().expect("reads").is_empty(), "no paper comes back with the number it had on the other way");
        assert!(Carried::of(m).expect("carries").exports.is_empty());
        assert_eq!(m.papers_above(), Ok(top));
        assert_eq!(m.exports_above(), Ok(LEAP_EXPORTS + 1));
        ledger.agrees(m, "named");
        // A paper that is added again gets a new number.
        new_files(m, mint, &mut ledger);
    });
    assert!(std::fs::read_dir(new.dir.path()).expect("lists").any(|e| e.expect("entry").file_name().to_string_lossy().starts_with("records.harvest set aside")));
}

#[test]
fn a_restore_on_a_new_computer_leaps_and_still_works() {
    let mut ledger = Ledger::default();
    let mut old = Pc::new();
    for _ in 0..2 { old.add(); }
    old.export(&mut ledger, 2025, 2, "old");
    let place = tempfile::tempdir().expect("a place");
    old.backup(place.path(), T0);
    // Numbers given after the backup, and then the computer is lost.
    old.add();
    old.export(&mut ledger, 2025, 1, "old");

    let mut new = old.elsewhere();
    let done = new.restore(&find(place.path()), 0, Side::Backup);
    assert_eq!(done.leapt, Some(2 + 1_000 + 1), "it says where the numbers go on");
    assert_eq!(new.floors(), (2 + LEAP, 1 + LEAP_EXPORTS));
    new.with(|m, mint| {
        assert_eq!(m.paper_numbers().expect("reads").len(), 2);
        new_files(m, mint, &mut ledger);
        ledger.agrees(m, "named");
    });
}

fn new_files(m: &mut Model, mint: &mut Counted, ledger: &mut Ledger) {
    give_file(m, mint, 9_001);
    export(m, mint, ledger, 2025, 1, "the new computer");
}

/// Records behind the newest backups: what the restore looks at is the files that are newer.
fn behind() -> (Pc, tempfile::TempDir, Vec<Found>) {
    let mut pc = Pc::new();
    pc.add();
    let older = std::fs::read(pc.records()).expect("reads");
    pc.add();
    let place = tempfile::tempdir().expect("a place");
    pc.backup(place.path(), T0);
    pc.add();
    pc.backup(place.path(), T0 + DAY);
    let found = find(place.path());
    assert_eq!(found.len(), 2);
    pc.put_back(&older);
    (pc, place, found)
}

#[test]
fn a_newer_file_that_cannot_be_read_makes_the_numbers_leap_and_one_that_can_does_not() {
    // The records here are readable and behind: the only thing that can make it leap is the file.
    let (mut pc, _place, found) = behind();
    let done = pc.restore(&found, 1, Side::Backup);
    assert_eq!(done.leapt, None, "the newer file says nothing that is not here: it only raises, and here it has nothing to");
    assert_eq!(pc.floors(), (0, 0));

    let (mut pc, _place, found) = behind();
    std::fs::write(found[0].path(), b"not a database").expect("spoiled");
    let done = pc.restore(&found, 1, Side::Backup);
    assert_eq!(done.leapt, Some(u32::try_from(LEAP).expect("small") + 1), "a newer file that cannot be read: what was given there is not known");
    assert_eq!(pc.floors(), (LEAP, LEAP_EXPORTS));
    pc.with(|m, _| assert_eq!(m.documents().len(), 2, "and the records are those of the file that was chosen"));
}

#[test]
fn a_newer_backup_after_a_restore_on_a_new_computer_is_not_a_way_of_its_own() {
    let place = tempfile::tempdir().expect("a place");
    let mut old = Pc::new();
    for _ in 0..2 { old.add(); }
    old.backup(place.path(), T0);
    let mut new = old.elsewhere();
    assert!(new.restore(&find(place.path()), 0, Side::Backup).leapt.is_some());
    // The old line went on, and was backed up.
    old.add();
    old.backup(place.path(), T0 + DAY);
    // The records here are the first file and a row that only sets the floors: they are behind, not parted.
    let done = new.try_restore(&find(place.path()), 0, Side::Backup).expect("no question is asked");
    assert!(!done.kept_live && done.leapt.is_none());
    assert_eq!(new.floors(), (LEAP, LEAP_EXPORTS), "and the floors stand");
    new.with(|m, _| assert_eq!(m.documents().len(), 3, "he has the newer file"));

    // And the other way: a backup that ends in such a row, over records that are the file before it.
    let place = tempfile::tempdir().expect("a place");
    let mut first = Pc::new();
    first.add();
    first.backup(place.path(), T0);
    let mut second = first.elsewhere();
    second.restore(&find(place.path()), 0, Side::Backup);
    second.backup(place.path(), T0 + DAY);
    let found = find(place.path());
    assert_eq!(found.len(), 2);
    let done = first.try_restore(&found, 0, Side::Backup).expect("no question is asked");
    assert!(done.kept_live, "the records here are the same as the newest file but for the floors, and are kept");
    assert_eq!(first.floors(), (LEAP, LEAP_EXPORTS), "with the floors of the file");
}

#[test]
fn files_and_records_of_another_store_are_none_of_his() {
    let (mut pc, _place, found) = behind();
    // A newer file that is another store's: it is passed by, and is no reason to leap.
    let strange = tempfile::tempdir().expect("a place");
    let mut other = Pc::new();
    other.add();
    other.backup(strange.path(), T0 + 5);
    let alien = find(strange.path());
    let mut files = alien.clone();
    files.extend(found.clone());
    assert_eq!(pc.restore(&files, 2, Side::Backup).leapt, None);

    // Records of another store here: nothing of them can be known, so the numbers leap.
    let (donor, _place, found) = behind();
    let mut here = Pc::new();
    here.words = donor.words.clone();
    here.add();
    let done = here.restore(&found, 1, Side::Backup);
    assert!(done.leapt.is_some());
    assert_eq!(here.floors(), (LEAP, LEAP_EXPORTS));
}

#[test]
fn a_kept_backup_is_never_thinned() {
    let mut pc = Pc::new();
    pc.add();
    let place = tempfile::tempdir().expect("a place");
    let first = pc.backup(place.path(), T0);
    Backup::at(place.path(), &pc.id).keep(&first).expect("kept");
    pc.add();
    let second = pc.backup(place.path(), T0 + DAY);
    for i in 2..40 {
        pc.backup(place.path(), T0 + i * 11 * DAY);
    }
    let found = find(place.path());
    let here = |good: &Good| found.iter().find(|f| f.made == good.at);
    assert!(here(&first).is_some_and(|f| f.kept), "the kept one is there, shown as a backup, and marked");
    assert!(here(&second).is_none(), "one that was not kept is thinned, as it always was");
    let others = found.iter().filter(|f| !f.kept).count();
    assert!(others >= 10, "ten others are there too, since the kept one does not count among them: {others}");
    assert!(found.iter().filter(|f| !f.kept).take(10).all(|f| f.made >= T0 + 30 * 11 * DAY), "and they are the newest");
    // It restores.
    let mut new = pc.elsewhere();
    let at = found.iter().position(|f| f.kept).expect("there");
    new.restore(&found, at, Side::Backup);
    new.with(|m, _| assert_eq!(m.documents().len(), 1, "as it was when it was made"));
    // Something that is not there cannot be kept.
    let gone = Good { at: T0 + 5, ..first.clone() };
    assert_eq!(Backup::at(place.path(), &pc.id).keep(&gone), Err(BackupError::Records));
}

#[test]
fn a_records_file_that_was_found_can_be_kept_again_and_again_but_only_in_a_folder_of_a_sheet() {
    let mut pc = Pc::new();
    pc.add();
    let place = tempfile::tempdir().expect("a place");
    pc.backup(place.path(), T0);
    pc.backup(place.path(), T0 + DAY);
    let found = find(place.path());
    assert!(found.iter().all(|f| !f.kept));
    Backup::keep_found(&found[1]).expect("kept");
    Backup::keep_found(&found[1]).expect("a note that is there is fine");
    let now = find(place.path());
    assert_eq!(now.iter().map(|f| f.kept).collect::<Vec<_>>(), [false, true], "only that one, and the note is not a file of its own");
    // A file that does not lie in the folder of a sheet, or is not there, is refused and nothing is written.
    let loose = tempfile::tempdir().expect("a folder");
    std::fs::copy(found[0].path(), loose.path().join(found[0].path().file_name().expect("named"))).expect("copies");
    let apart = Backup::find(loose.path()).expect("finds");
    assert_eq!(Backup::keep_found(&apart[0]), Err(BackupError::Records));
    assert_eq!(std::fs::read_dir(loose.path()).expect("lists").count(), 1);
    std::fs::remove_file(found[0].path()).expect("goes");
    assert_eq!(Backup::keep_found(&found[0]), Err(BackupError::Records));
}

// ---- the walk over the real vault ----

/// Fewer histories, since each restore derives a key: the steps that need the vault itself. In
/// four tests that the harness runs side by side.
macro_rules! vault_walks {
    ($($name:ident: $from:expr),*) => {$(
        #[test]
        fn $name() { vault_walk($from..$from + VAULT_WALKS / 4); }
    )*};
}
vault_walks!(no_number_is_given_twice_by_the_vault_0: 0, no_number_is_given_twice_by_the_vault_1: 5, no_number_is_given_twice_by_the_vault_2: 10, no_number_is_given_twice_by_the_vault_3: 15);

fn vault_walk(seeds: std::ops::Range<u64>) {
    for seed in seeds {
        let mut rng = Rng::new(seed + 1_000);
        let mut ledger = Ledger::default();
        let place = tempfile::tempdir().expect("a place");
        let mut pc = Pc::new();
        let (mut clock, mut log) = (T0, vec![]);
        for step in 0..STEPS / 2 {
            let what = format!("seed {seed}, after {log:?}");
            let did = match rng.below(10) {
                0..=1 => { pc.add(); "add" }
                2..=4 => { pc.add(); pc.export(&mut ledger, [2024, 2025][rng.below(2) as usize], 1 + rng.below(2) as usize, &what); "export" }
                5..=6 => {
                    clock += DAY;
                    let good = pc.backup(place.path(), clock);
                    if rng.below(2) == 0 { Backup::at(place.path(), &pc.id).keep(&good).expect("kept"); }
                    "backup"
                }
                _ => {
                    let found = find(place.path());
                    if found.is_empty() { continue; }
                    let at = rng.below(found.len() as u64) as usize;
                    let side = if rng.below(2) == 0 { Side::Backup } else { Side::Here };
                    // The records here are good, or, on a new computer, gone.
                    if rng.below(2) == 0 { pc = pc.elsewhere(); }
                    pc.restore(&found, at, side);
                    clock += DAY;
                    pc.backup(place.path(), clock);
                    "restore"
                }
            };
            log.push(format!("{step}:{did}"));
            pc.with(|m, _| ledger.agrees(m, &format!("seed {seed}, after {log:?}")));
        }
        pc.with(|m, _| assert!(check::all(m).expect("checks").is_empty(), "seed {seed}"));
    }
}


// ---- what "Start over" says it clears (W3-help section 6) ----

const JUNE: (Day, Day) = ((2025, 5, 21), (2025, 6, 20));
const MAY: (Day, Day) = ((2025, 4, 21), (2025, 5, 20));
const JULY: (Day, Day) = ((2025, 6, 21), (2025, 7, 20));

/// Records that were only read: one card statement of four payments.
fn only_read() -> World {
    let mut w = World::new();
    w.add(1, &card("1111", Some(JUNE.0), JUNE.1, &[on(1_250, (2025, 6, 2)), on(4_000, (2025, 6, 3)), on(2_200, (2025, 6, 4)), on(3_300, (2025, 6, 5))]));
    w
}

fn personal() -> Filing { Filing::Whole(Use::Personal) }

#[test]
fn records_that_were_only_read_have_nothing_to_clear() {
    let w = only_read();
    let counted = Cleared::of(&w.model).expect("counts");
    assert!(counted.is_none(), "reading a statement made an account, which is no answer of his: {:?}", (counted.sorted, counted.rules, counted.categories, counted.accounts));
}

#[test]
fn only_the_payments_sorted_now_are_counted_and_a_split_is_one() {
    let mut w = only_read();
    let (a, b, c) = (w.id(2025, 1_250), w.id(2025, 4_000), w.id(2025, 2_200));
    // Filed, then filed again another way: one payment, not two.
    w.answer(Decision::File(a.clone(), personal()));
    w.answer(Decision::File(a.clone(), Filing::Whole(Use::Personal)));
    // Filed and taken back: not sorted now.
    let done = w.answer(Decision::File(b.clone(), personal()));
    w.undo(&done);
    // A split is one payment, whatever the number of its parts.
    w.answer(Decision::File(c.clone(), Filing::Split(vec![(Use::Personal, money(1_000)), (Use::Personal, money(1_200))])));
    assert_eq!(Cleared::of(&w.model).expect("counts").sorted, 2, "the payments with a filing in force are the first and the third");
    // Sent back to be asked again is not sorted either.
    w.answer(Decision::File(a, Filing::Review));
    assert_eq!(Cleared::of(&w.model).expect("counts").sorted, 1);
}

#[test]
fn an_account_counts_when_he_said_something_of_it_that_holds() {
    let mut w = only_read();
    let account = w.model.documents().into_iter().find_map(|d| d.account).expect("an account");
    let whose = Owner { whose: Whose::Business(UsedFor::Business), card: None, since: None };
    let done = w.answer(Decision::Owner(account.clone(), whose));
    assert_eq!(Cleared::of(&w.model).expect("counts").accounts, 1, "whose it is");
    w.undo(&done);
    assert_eq!(Cleared::of(&w.model).expect("counts").accounts, 0, "the answer was taken back");
    assert!(Cleared::of(&w.model).expect("counts").is_none());
}

#[test]
fn a_paper_he_put_on_an_account_is_counted_but_the_programs_own_choice_is_not() {
    let mut w = only_read();
    let first = w.model.documents().into_iter().find_map(|d| d.account).expect("an account");
    // A second statement that reading puts on an account by itself: nothing of his.
    w.add(2, &card("1111", Some(MAY.0), MAY.1, &[on(500, (2025, 5, 6))]));
    assert!(Cleared::of(&w.model).expect("counts").is_none(), "the program's own choice is no answer");
    // A third that he puts on a new account by his own word, and a fourth on the first.
    w.add_as(3, &card("2222", Some(JUNE.0), JUNE.1, &[on(600, (2025, 6, 7))]), Account::New, &[]);
    assert_eq!(Cleared::of(&w.model).expect("counts").accounts, 1, "the paper he put on a new account");
    w.add_as(4, &card("2222", Some(JULY.0), JULY.1, &[on(700, (2025, 7, 8))]), Account::Existing(first), &[]);
    assert_eq!(Cleared::of(&w.model).expect("counts").accounts, 2, "the paper he put on an account");
}

#[test]
fn an_account_reading_made_is_his_once_he_says_who_paid_it_and_once_he_names_one() {
    let mut w = only_read();
    let made = w.model.documents().into_iter().find_map(|d| d.account).expect("an account");
    w.add_as(2, &card("2222", Some(JUNE.0), JUNE.1, &[on(800, (2025, 6, 9))]), Account::New, &[]);
    let other = w.model.documents().into_iter().find(|d| d.id == doc(2)).and_then(|d| d.account).expect("an account");
    assert_eq!(Cleared::of(&w.model).expect("counts").accounts, 1, "the paper he put on a new account");
    let paid = PaidFrom { about: Ok(made), through: Some("card 5678".into()), to: vec![other], not_from: vec![] };
    w.answer(Decision::PaidFrom(paid));
    assert_eq!(Cleared::of(&w.model).expect("counts").accounts, 2, "who paid it");
    let (_, built) = account_change(&w.model, "Smoke account", &mut Context { now: NOW, mint: &mut w.mint }).expect("builds");
    w.commit(built);
    assert_eq!(Cleared::of(&w.model).expect("counts").accounts, 3, "his own name for an account");
}

// ---- what no number counts, and is cleared all the same (W3-help section 6) ----

/// `is_none` is false, and `other` says why: nothing of the four numbers is there.
fn only_other(w: &World, what: &str) {
    let counted = Cleared::of(&w.model).expect("counts");
    assert!(counted.other > 0, "{what}: the other answers are not counted");
    assert!(!counted.is_none(), "{what}: he would read that he has answered nothing");
}

#[test]
fn what_no_number_counts_is_still_cleared_and_said() {
    // The company question.
    let mut w = only_read();
    w.answer(Decision::OwnTaxReturn(true));
    only_other(&w, "the company question");
    assert_eq!((Cleared::of(&w.model).expect("counts").sorted, Cleared::of(&w.model).expect("counts").rules), (0, 0));

    // A changed amount, and a changed day.
    let mut w = only_read();
    let a = w.id(2025, 1_250);
    w.answer(Decision::Amount(a.clone(), money(1_300)));
    only_other(&w, "a changed amount");
    let mut w = only_read();
    let a = w.id(2025, 1_250);
    w.answer(Decision::Date(a, date((2025, 6, 9))));
    only_other(&w, "a changed day");

    // Shops joined, and "not the same".
    let mut w = only_read();
    let (a, b) = (w.id(2025, 1_250), w.id(2025, 4_000));
    w.answer(Decision::Join(a.clone(), b.clone()));
    only_other(&w, "joined shops");
    let mut w = only_read();
    let (a, b) = (w.id(2025, 1_250), w.id(2025, 4_000));
    w.answer(Decision::NotJoined(a, b));
    only_other(&w, "shops said not to be the same");

    // "No statement".
    let mut w = only_read();
    let account = w.model.documents().into_iter().find_map(|d| d.account).expect("an account");
    w.answer(Decision::NoStatement(harvest_core::file::days::NoPaper { account, from: date((2025, 7, 1)), to: None }));
    only_other(&w, "no statement");

    // A file taken out; and payments sorted only on a file that is out now.
    let mut w = only_read();
    let a = w.id(2025, 1_250);
    w.answer(Decision::File(a, personal()));
    assert_eq!(Cleared::of(&w.model).expect("counts").sorted, 1);
    w.remove(1);
    let counted = Cleared::of(&w.model).expect("counts");
    assert_eq!(counted.sorted, 0, "the payment is not shown any more");
    only_other(&w, "a file taken out, with a payment sorted on it");
}

#[test]
fn how_sure_he_wants_it_is_no_answer_that_is_cleared() {
    let mut w = only_read();
    w.answer(Decision::Certainty(99));
    assert!(Cleared::of(&w.model).expect("counts").is_none(), "it stays, so it is not a thing to clear");
}

#[test]
fn an_answer_taken_back_is_not_another_answer() {
    let mut w = only_read();
    let done = w.answer(Decision::OwnTaxReturn(true));
    w.undo(&done);
    assert!(Cleared::of(&w.model).expect("counts").is_none());
}
