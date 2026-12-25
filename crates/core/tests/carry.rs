//! A number once given is never given to anything else (W3-help section 5, task H2): through any
//! order of exporting, backing up, starting over, going back and restoring, on this PC or a new
//! one. Every value is invented and every seed is fixed.
mod common;
use common::*;
use harvest_core::{
    backup::{Backup, BackupError, Found, Good, Live},
    docs::Docs,
    journal::{DataKey, SlotRow},
    model::{
        answer_change, bring, ids::DocumentId, numbers_change, restore_into, store_change, vocab, Answer, Carried, Context, Decision, ExportKept, File, Model, Sure, LEAP,
    },
    slot::StoreId,
    vault::{SecretStore, Shown, Side, StoreError, Vault, VaultError},
};
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    sync::Arc,
};

/// Histories of the walk over models, and of the walk over the real vault, which derives a key at
/// every restore and so is run for fewer.
const WALKS: u64 = 300;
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

/// What the next number of each kind would be, for the tests that name a case.
fn next_paper(m: &mut Model, mint: &mut Counted, file: u8) -> u32 {
    let name = format!("next {file}.pdf");
    let built = store_change(m, &File { sha256: [file; 32], name: &name, bytes: 1, media_type: "application/pdf", pages: Some(1) }, &mut cx(mint)).expect("builds");
    if let Some(built) = built {
        m.commit(built).expect("commits");
    }
    let id = DocumentId::of(&[file; 32]);
    let built = numbers_change(m, std::slice::from_ref(&id), &mut cx(mint)).expect("builds");
    if let Some(built) = built {
        m.commit(built).expect("commits");
    }
    m.paper_numbers().expect("reads")[&id]
}

// ---- sets of records, in files ----

struct Dir {
    dir: tempfile::TempDir,
    count: u32,
    mint: Counted,
}
impl Dir {
    fn new() -> Dir { Dir { dir: tempfile::tempdir().expect("a folder"), count: 0, mint: Counted::default() } }
    fn path(&mut self) -> PathBuf {
        self.count += 1;
        self.dir.path().join(format!("set-{}", self.count))
    }
    fn open(path: &Path) -> Model { Model::open(records(path.to_path_buf())).expect("opens") }
    fn fresh(&mut self) -> (Model, PathBuf) {
        let path = self.path();
        (Dir::open(&path), path)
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

// ---- the walk over models ----

struct Walk {
    seed: u64,
    rng: Rng,
    sets: Dir,
    current: Model,
    path: PathBuf,
    /// Records he left by starting over or going back, or set aside by a restore.
    earlier: Vec<PathBuf>,
    /// Copies of the records, oldest first.
    backups: Vec<PathBuf>,
    ledger: Ledger,
    files: u64,
    log: Vec<String>,
}

impl Walk {
    fn new(seed: u64) -> Walk {
        let mut sets = Dir::new();
        let (current, path) = sets.fresh();
        Walk { seed, rng: Rng::new(seed), sets, current, path, earlier: vec![], backups: vec![], ledger: Ledger::default(), files: 0, log: vec![] }
    }
    fn what(&self) -> String { format!("seed {}, after {:?}", self.seed, self.log) }

    fn add(&mut self) {
        for _ in 0..=self.rng.below(3) {
            self.files += 1;
            give_file(&mut self.current, &mut self.sets.mint, self.files);
        }
    }
    fn give(&mut self) {
        let year = [2024, 2025][self.rng.below(2) as usize];
        let files = 1 + self.rng.below(3) as usize;
        let what = self.what();
        export(&mut self.current, &mut self.sets.mint, &mut self.ledger, year, files, &what);
    }
    fn back_up(&mut self) {
        let to = self.sets.path();
        std::fs::copy(&self.path, &to).expect("copies");
        self.backups.push(to);
    }
    fn carried(&self) -> Carried { Carried::of(&self.current).expect("carries") }
    /// Leaves these records for others, which are open from now on.
    fn move_to(&mut self, model: Model, path: PathBuf, leave: bool) {
        drop(std::mem::replace(&mut self.current, model));
        let old = std::mem::replace(&mut self.path, path);
        if leave {
            self.earlier.push(old);
        } else {
            self.earlier.clear();
        }
    }
    fn start_over(&mut self) {
        let carried = self.carried();
        let (mut fresh, path) = self.sets.fresh();
        bring(&mut fresh, &carried, Sure::Always, &mut cx(&mut self.sets.mint)).expect("brings");
        self.move_to(fresh, path, true);
    }
    fn go_back(&mut self) {
        if self.earlier.is_empty() {
            return;
        }
        let at = self.rng.below(self.earlier.len() as u64) as usize;
        let path = self.earlier.remove(at);
        let carried = self.carried();
        let mut target = Dir::open(&path);
        bring(&mut target, &carried, Sure::IfDiffers, &mut cx(&mut self.sets.mint)).expect("brings");
        self.move_to(target, path, true);
    }
    /// An older backup, with the records here good, damaged or gone, and now and then a newer file
    /// that cannot be read.
    fn restore(&mut self) {
        if self.backups.is_empty() {
            self.back_up();
        }
        let k = self.rng.below(self.backups.len() as u64) as usize;
        let here = self.rng.below(3);
        let to = self.sets.path();
        std::fs::copy(&self.backups[k], &to).expect("copies");
        let mut restored = Dir::open(&to);
        let mut sources = vec![(here == 0).then(|| self.carried())];
        for newer in &self.backups[k + 1..] {
            sources.push((self.rng.below(6) != 0).then(|| Carried::of(&Dir::open(newer)).expect("carries")));
        }
        restore_into(&mut restored, &sources, &mut cx(&mut self.sets.mint));
        self.move_to(restored, to, here == 0);
        // The app backs up after a restore, so a leap is on record before anything is given.
        self.back_up();
    }

    fn run(mut self) {
        for step in 0..STEPS {
            let did = match self.rng.below(15) {
                0..=2 => { self.add(); "add" }
                3..=6 => { self.give(); "export" }
                7..=9 => { self.back_up(); "backup" }
                10..=12 => { self.restore(); "restore" }
                13 => { self.start_over(); "start over" }
                _ => { self.go_back(); "go back" }
            };
            self.log.push(format!("{step}:{did}"));
            let what = self.what();
            self.ledger.agrees(&self.current, &what);
        }
        // And every set he could still go back to, as it is read from its file.
        for path in self.earlier.clone() {
            let what = self.what();
            self.ledger.agrees(&Dir::open(&path), &what);
        }
    }
}

/// H2: after any order of the steps no number is given to two papers or to two exports of a year.
#[test]
fn no_number_is_given_twice() {
    for seed in 0..WALKS {
        Walk::new(seed).run();
    }
}

// ---- named cases over models ----

fn world() -> (Dir, Ledger) { (Dir::new(), Ledger::default()) }

#[test]
fn a_restore_of_an_older_backup_brings_the_numbers_of_the_records_here() {
    let (mut dir, mut ledger) = world();
    let (mut here, path) = dir.fresh();
    for n in 1..=3 { give_file(&mut here, &mut dir.mint, n); }
    let backup = dir.path();
    std::fs::copy(&path, &backup).expect("copies");
    export(&mut here, &mut dir.mint, &mut ledger, 2025, 3, "named");
    let given = here.paper_numbers().expect("reads");
    assert_eq!(given.len(), 3);

    let mut restored = Dir::open(&backup);
    assert!(restored.paper_numbers().expect("reads").is_empty(), "the backup knew none");
    assert!(restore_into(&mut restored, &[Some(Carried::of(&here).expect("carries"))], &mut cx(&mut dir.mint)));
    assert_eq!(restored.paper_numbers().expect("reads"), given);
    // The export is not in force, so nothing asks about it; its number is taken all the same.
    assert!(restored.answers().expect("reads").exports.is_empty());
    assert_eq!(restored.next_export(2025), Ok(2));
    assert_eq!(restored.numbers_above(), Ok(0), "nothing leapt");
    ledger.agrees(&restored, "named");
    assert_eq!(next_paper(&mut restored, &mut dir.mint, 99), 4);
}

#[test]
fn a_restore_leaps_when_it_cannot_know() {
    let (mut dir, mut ledger) = world();
    let (mut here, path) = dir.fresh();
    for n in 1..=3 { give_file(&mut here, &mut dir.mint, n); }
    export(&mut here, &mut dir.mint, &mut ledger, 2025, 3, "named");
    let backup = dir.path();
    std::fs::copy(&path, &backup).expect("copies");
    // Given after the last backup, and the PC is gone.
    give_file(&mut here, &mut dir.mint, 4);
    export(&mut here, &mut dir.mint, &mut ledger, 2025, 1, "named");
    assert_eq!(here.paper_numbers().expect("reads").len(), 4);
    drop(here);

    // A new PC: nothing here to look at.
    let mut restored = Dir::open(&backup);
    assert!(!restore_into(&mut restored, &[None], &mut cx(&mut dir.mint)), "it leapt");
    assert_eq!(restored.numbers_above(), Ok(3 + LEAP), "over the highest it knows");
    let next = next_paper(&mut restored, &mut dir.mint, 99);
    assert_eq!(next, 3 + 1_000 + 1);
    assert!(!ledger.papers.contains_key(&next), "no number of before");
    assert_eq!(restored.next_export(2025), Ok(1_003 + 1), "the exports go above it too");
    assert_eq!(restored.next_export(2024), Ok(1_003 + 1));
    // Twice in a row: it leaps again, never back.
    assert!(!restore_into(&mut restored, &[None], &mut cx(&mut dir.mint)));
    assert_eq!(restored.numbers_above(), Ok(i64::from(next) + LEAP));
}

#[test]
fn a_newer_file_that_cannot_be_read_makes_it_leap_and_one_that_can_does_not() {
    let (mut dir, _) = world();
    let (mut a, _) = dir.fresh();
    give_file(&mut a, &mut dir.mint, 1);
    let one = Carried::of(&a).expect("carries");
    let (mut target, _) = dir.fresh();
    assert!(restore_into(&mut target, &[Some(one.clone()), Some(one.clone())], &mut cx(&mut dir.mint)), "readable, nothing leaps");
    assert_eq!(target.numbers_above(), Ok(0));
    assert!(!restore_into(&mut target, &[Some(one), None], &mut cx(&mut dir.mint)));
    assert_eq!(target.numbers_above(), Ok(LEAP));
}

#[test]
fn what_cannot_be_brought_leaps_and_does_not_fail() {
    let (mut dir, _) = world();
    let (mut target, _) = dir.fresh();
    let mut bad = Carried::of(&target).expect("carries");
    bad.files.push(harvest_core::model::CarriedFile { sha256: [5; 32], name: "a.pdf".into(), added: 1, bytes: u64::MAX, media_type: "application/pdf".into(), pages: None, number: Some(7), stopped: false });
    assert!(bring(&mut target, &bad, Sure::Not, &mut cx(&mut dir.mint)).is_err(), "a size the records cannot hold");
    assert!(!restore_into(&mut target, &[Some(bad)], &mut cx(&mut dir.mint)));
    assert_eq!(target.numbers_above(), Ok(7 + LEAP), "what was promised is not lost");
}

#[test]
fn a_file_with_another_number_here_keeps_the_other_out_of_reach() {
    let (mut dir, _) = world();
    let (mut here, _) = dir.fresh();
    let d = give_file(&mut here, &mut dir.mint, 1);
    let e = give_file(&mut here, &mut dir.mint, 2);
    let built = numbers_change(&here, std::slice::from_ref(&d), &mut cx(&mut dir.mint)).expect("builds").expect("new");
    here.commit(built).expect("commits");
    assert_eq!(here.paper_numbers().expect("reads")[&d], 1);
    // Another history numbered the same paper 7, and the other paper 1.
    let mut carried = Carried::of(&here).expect("carries");
    for file in &mut carried.files {
        file.number = Some(if file.sha256 == d.sha256() { 7 } else { 1 });
    }
    bring(&mut here, &carried, Sure::Not, &mut cx(&mut dir.mint)).expect("brings");
    let numbers = here.paper_numbers().expect("reads");
    assert_eq!(numbers.get(&d), Some(&1), "a number never changes");
    assert_eq!(numbers.get(&e), None, "a number that another paper holds stands there; the other has none yet");
    assert!(here.numbers_above().expect("reads") >= 7, "the 7 that it did not take is kept out of reach");
    let built = numbers_change(&here, std::slice::from_ref(&e), &mut cx(&mut dir.mint)).expect("builds").expect("new");
    here.commit(built).expect("commits");
    assert!(here.paper_numbers().expect("reads")[&e] > 7, "and the next number goes above it");
}

#[test]
fn an_export_that_is_brought_keeps_its_number_and_counts_for_nothing() {
    let (mut dir, mut ledger) = world();
    let (mut a, _) = dir.fresh();
    give_file(&mut a, &mut dir.mint, 1);
    export(&mut a, &mut dir.mint, &mut ledger, 2025, 1, "named");
    export(&mut a, &mut dir.mint, &mut ledger, 2025, 0, "named");
    assert_eq!(a.answers().expect("reads").exports.len(), 2, "in force there");
    let carried = Carried::of(&a).expect("carries");
    assert_eq!(carried.exports.len(), 2);
    assert!(carried.exports.iter().all(|e| e.figures.is_empty()), "no figure of his goes along");

    let (mut b, _) = dir.fresh();
    bring(&mut b, &carried, Sure::Not, &mut cx(&mut dir.mint)).expect("brings");
    assert!(b.answers().expect("reads").exports.is_empty(), "not in force: nothing asks first because of it");
    assert_eq!(b.next_export(2025), Ok(3));
    assert_eq!(Carried::of(&b).expect("carries").exports, carried.exports, "but they are there, with their hashes and names");
    // One that is in force here stays in force, and nothing is written twice.
    let rows = b.records().len();
    bring(&mut b, &carried, Sure::Not, &mut cx(&mut dir.mint)).expect("brings again");
    assert_eq!(b.records().len(), rows, "carrying twice writes nothing more");
    // One that is in force here stays in force, and the other is added undone.
    let (mut c, _) = dir.fresh();
    let same = kept(2025, 1, carried.exports[0].workbook);
    let built = answer_change(&c, &[Answer { decision: Decision::Export(same), reason: None }], &mut cx(&mut dir.mint)).expect("builds");
    c.commit(built).expect("commits");
    bring(&mut c, &carried, Sure::Not, &mut cx(&mut dir.mint)).expect("brings");
    assert_eq!(c.answers().expect("reads").exports.len(), 1, "the one in force stays so");
    assert_eq!(Carried::of(&c).expect("carries").exports.len(), 2);
}

#[test]
fn the_certainty_goes_as_it_is_asked_to() {
    let (mut dir, _) = world();
    let (mut a, _) = dir.fresh();
    let set = |m: &mut Model, mint: &mut Counted, at: u8| {
        let built = answer_change(m, &[Answer { decision: Decision::Certainty(at), reason: None }], &mut cx(mint)).expect("builds");
        m.commit(built).expect("commits");
    };
    set(&mut a, &mut dir.mint, 100);
    let carried = Carried::of(&a).expect("carries");
    assert_eq!(carried.certainty, 100);
    let (mut b, _) = dir.fresh();
    bring(&mut b, &carried, Sure::Not, &mut cx(&mut dir.mint)).expect("brings");
    assert_eq!((b.answers().expect("reads").certainty, b.records().len()), (90, 0), "a restore keeps what the backup said and writes nothing");
    bring(&mut b, &carried, Sure::IfDiffers, &mut cx(&mut dir.mint)).expect("brings");
    assert_eq!(b.answers().expect("reads").certainty, 100, "never does not fall to 90");
    let rows = b.records().len();
    bring(&mut b, &carried, Sure::IfDiffers, &mut cx(&mut dir.mint)).expect("brings");
    assert_eq!(b.records().len(), rows, "when it is the same, nothing is written");
    bring(&mut b, &carried, Sure::Always, &mut cx(&mut dir.mint)).expect("brings");
    assert_eq!(b.records().len(), rows + 1, "starting over always writes it, so the journal is never empty");
    let (mut empty, _) = dir.fresh();
    let nothing = Carried::of(&empty).expect("carries");
    bring(&mut empty, &nothing, Sure::Always, &mut cx(&mut dir.mint)).expect("brings");
    assert!(!empty.records().is_empty());
}

#[test]
fn a_file_the_reader_stopped_on_stays_set_aside() {
    use harvest_core::model::{refused_change, Refused};
    let (mut dir, _) = world();
    let (mut a, _) = dir.fresh();
    let sha256 = hash32(1, 0x11);
    let file = File { sha256, name: "bad.pdf", bytes: 10, media_type: "application/pdf", pages: Some(1) };
    let built = refused_change(&a, &file, Refused::Stopped, &mut cx(&mut dir.mint)).expect("builds").expect("new");
    a.commit(built).expect("commits");
    let carried = Carried::of(&a).expect("carries");
    assert!(carried.files[0].stopped);
    assert_eq!(format!("{carried:?}"), "Carried(1 files, 0 exports, above 0)", "no name or number in what is printed");
    let (mut b, _) = dir.fresh();
    bring(&mut b, &carried, Sure::Not, &mut cx(&mut dir.mint)).expect("brings");
    assert!(Carried::of(&b).expect("carries").files[0].stopped, "so it would not close the app twice more");
    let rows = b.records().len();
    bring(&mut b, &carried, Sure::Not, &mut cx(&mut dir.mint)).expect("brings");
    assert_eq!(b.records().len(), rows);
}

/// What each class of the records is, as far as carrying goes. A class that is added has to be
/// put here by somebody who has decided whether his answers about it may come along.
const CLASSES: [(&str, bool); 36] = [
    ("Document", true),
    // Only the refusal that stopped the reader.
    ("Reading", true),
    ("Statement", false),
    ("Line", false),
    ("Value", false),
    ("Account", false),
    ("Category", false),
    ("Transaction", false),
    ("Part", false),
    // The answer that an export is, and that is undone, and the setting of how sure to be.
    ("Answer", true),
    ("Filing", false),
    ("Override", false),
    ("Pairing", false),
    ("AccountChoice", false),
    ("Replacement", false),
    ("Removal", false),
    ("Undo", true),
    ("Acceptance", false),
    ("NotAccount", false),
    ("Party", false),
    ("OwnTaxReturn", false),
    ("Ownership", false),
    ("PaidFrom", false),
    ("Always", false),
    ("Join", false),
    ("SameMoney", false),
    ("NotSame", false),
    ("NotJoined", false),
    ("NoStatement", false),
    ("FilesFromHistory", false),
    ("Certainty", true),
    ("PastBook", false),
    ("Heading", false),
    ("AskAgain", false),
    ("Export", true),
    ("Figure", false),
];

#[test]
fn nothing_of_his_answers_is_brought() {
    // Every class has been decided about.
    let decided: BTreeSet<String> = CLASSES.iter().map(|c| format!("{}{}", vocab::H, c.0)).collect();
    let all: BTreeSet<String> = vocab::class::ALL.iter().map(|c| (*c).to_owned()).collect();
    assert_eq!(decided, all, "a class was added or taken away: decide whether his answers about it may be carried");

    // A set with answers of every kind he can give that does not need a statement, and files.
    let (mut dir, mut ledger) = world();
    let (mut a, _) = dir.fresh();
    let fuel = {
        let (id, built) = harvest_core::model::category_change(&a, "Fuel", harvest_core::model::CategoryKind::Expense, &mut cx(&mut dir.mint)).expect("builds");
        a.commit(built).expect("commits");
        id
    };
    for decision in [Decision::OwnTaxReturn(true), Decision::Certainty(99), Decision::Heading("fuel".into(), Some(fuel))] {
        let built = answer_change(&a, &[Answer { decision, reason: None }], &mut cx(&mut dir.mint)).expect("builds");
        a.commit(built).expect("commits");
    }
    give_file(&mut a, &mut dir.mint, 1);
    export(&mut a, &mut dir.mint, &mut ledger, 2025, 1, "named");

    let (mut b, _) = dir.fresh();
    bring(&mut b, &Carried::of(&a).expect("carries"), Sure::Always, &mut cx(&mut dir.mint)).expect("brings");
    let text = b.records().export().expect("exports");
    for (class, brought) in CLASSES {
        let held = text.lines().any(|l| l.contains("22-rdf-syntax-ns#type>") && l.contains(&format!("<{}{class}>", vocab::H)));
        assert!(brought || !held, "{class} came along");
    }
    for class in ["Document", "Export", "Certainty", "Undo"] {
        assert!(text.lines().any(|l| l.contains(&format!("<{}{class}>", vocab::H))), "{class} is there");
    }
    // What his answers say is nowhere in it either.
    for term in ["label", "kind"] {
        assert!(!text.contains(&format!("#{term}>")), "{term}");
    }
    assert_eq!(b.answers().expect("reads").certainty, 99, "only how sure he wants it to be");
    assert!(b.answers().expect("reads").own_tax_return.is_none() && b.answers().expect("reads").headings.is_empty());
}

#[test]
fn records_without_a_floor_open_and_give_numbers_as_before() {
    let (mut dir, _) = world();
    let (mut a, _) = dir.fresh();
    assert_eq!(a.numbers_above(), Ok(0));
    give_file(&mut a, &mut dir.mint, 1);
    assert!(!a.records().export().expect("exports").contains("#numbersAbove>"), "nothing is written until a number cannot be known");
    assert_eq!(next_paper(&mut a, &mut dir.mint, 2), 1);
    assert_eq!(a.next_export(2025), Ok(1));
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
    /// A restore from `found[at..]`, with `found[..at]` newer, as the screen does it.
    fn restore(&mut self, found: &[Found], at: usize, side: Side) {
        drop(self.model.borrow_mut().take());
        let (newer, from) = found.split_at(at);
        let done = match self.vault.restore_with(newer, from, &self.words, &self.store, &|_, _| true) {
            Err(VaultError::Parted { here, backup }) => {
                let shown = Shown { here: Some(here), backup };
                self.vault.restore_parted_with(newer, side, &shown, from, &self.words, &self.store, &|_, _| true)
            }
            other => other,
        };
        let opened = done.unwrap_or_else(|e| panic!("a restore that works today fails: {e:?}")).opened;
        self.docs = self.adopt(opened);
    }
}

fn find(place: &Path) -> Vec<Found> { Backup::find(place).expect("finds") }

#[test]
fn a_restore_over_records_that_went_another_way_brings_their_numbers() {
    let mut ledger = Ledger::default();
    let mut old = Pc::new();
    for _ in 0..3 { old.add(); }
    let place = tempfile::tempdir().expect("a place");
    old.backup(place.path(), T0);

    // A new computer is restored from that backup, and goes on in a way of its own.
    let mut new = old.elsewhere();
    let found = find(place.path());
    new.restore(&found, 0, Side::Backup);
    // A computer with nothing leapt, once.
    let floor = new.with(|m, _| m.numbers_above().expect("reads"));
    assert_eq!(floor, LEAP);
    new.export(&mut ledger, 2025, 3, "new PC");
    let given = new.with(|m, _| m.paper_numbers().expect("reads"));
    assert_eq!(given.len(), 3);
    // The old computer goes on in another way, and is backed up in the same place.
    old.add();
    old.backup(place.path(), T0 + DAY);

    // Records that have gone different ways: he uses the backup, and the numbers stay.
    let found = find(place.path());
    assert_eq!(found.len(), 2);
    new.restore(&found, 0, Side::Backup);
    new.with(|m, _| {
        let now = m.paper_numbers().expect("reads");
        assert_eq!(now, given, "the numbers given on the way left behind are in the records that are used");
        ledger.agrees(m, "named");
        assert_eq!(m.numbers_above(), Ok(floor), "it did not leap again, since everything could be read");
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
    new.restore(&find(place.path()), 0, Side::Backup);
    new.with(|m, mint| {
        assert_eq!(m.numbers_above(), Ok(2 + LEAP));
        assert_eq!(m.paper_numbers().expect("reads").len(), 2);
        new_files(m, mint, &mut ledger);
    });
}

fn new_files(m: &mut Model, mint: &mut Counted, ledger: &mut Ledger) {
    give_file(m, mint, 9_001);
    export(m, mint, ledger, 2025, 1, "the new computer");
}

#[test]
fn a_newer_file_that_is_not_a_database_makes_the_numbers_leap_and_the_restore_goes_on() {
    let mut ledger = Ledger::default();
    let mut old = Pc::new();
    old.add();
    old.export(&mut ledger, 2025, 1, "old");
    let place = tempfile::tempdir().expect("a place");
    old.backup(place.path(), T0);
    old.add();
    old.export(&mut ledger, 2025, 1, "old");
    let newest = old.backup(place.path(), T0 + DAY);
    let found = find(place.path());
    assert_eq!(found.len(), 2);
    // The newer file cannot be read; he restores the older one.
    std::fs::write(found[0].path(), b"not a database").expect("spoiled");
    assert_eq!(newest.length, old.with(|m, _| m.records().len()));

    let mut new = old.elsewhere();
    new.restore(&found, 1, Side::Backup);
    new.with(|m, mint| {
        assert!(m.numbers_above().expect("reads") >= LEAP, "unreadable newer file: the numbers leap");
        new_files(m, mint, &mut ledger);
    });
}

#[test]
fn a_kept_backup_is_never_thinned() {
    let mut pc = Pc::new();
    pc.add();
    let place = tempfile::tempdir().expect("a place");
    let first = pc.backup(place.path(), T0);
    Backup::at(place.path(), &pc.id).keep(&first).expect("kept");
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

// ---- the walk over the real vault ----

/// Fewer histories, since each restore derives a key: the steps that need the vault itself.
#[test]
fn no_number_is_given_twice_by_the_vault() {
    for seed in 0..VAULT_WALKS {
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
    }
}
