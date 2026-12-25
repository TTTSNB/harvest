//! The numbers of papers and exports across starting over, going back and restoring, over sets of
//! records in plain files (W3-help section 5, task H2): the property over 300 histories, and the
//! named cases. The real vault is tried in `tests/carry.rs`. Every value is invented and every
//! seed is fixed.
use super::{ids::DocumentId, *};
use crate::{graph::Records, journal::{DataKey, Journal}};
use std::{collections::{BTreeMap, BTreeSet}, path::{Path, PathBuf}};

const WALKS: u64 = 300;
const STEPS: usize = 12;
const NOW: lit::Time = lit::Time(1_767_607_200);

#[derive(Default)]
struct Counted(u128);
impl Mint for Counted {
    fn id(&mut self) -> Result<[u8; 16], crate::journal::Error> {
        self.0 += 1;
        Ok(self.0.to_be_bytes())
    }
}
fn key() -> DataKey { DataKey::from_bytes([7; 32]) }

/// A context with the one clock of the tests.
fn cx(mint: &mut Counted) -> Context<'_> { Context { now: NOW, mint } }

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
    /// Without the flushes of the real journal, which cost most of the time and prove nothing here.
    fn open(path: &Path) -> Model {
        let journal = Journal::open_unflushed(path, &key()).expect("the journal opens");
        Model::open(Records::load(journal).expect("the records load")).expect("opens")
    }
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
        let mut sources = vec![(here == 0).then(|| Numbers::of(&self.current).expect("reads"))];
        for newer in &self.backups[k + 1..] {
            sources.push((self.rng.below(6) != 0).then(|| Numbers::of(&Dir::open(newer)).expect("reads")));
        }
        restore_into(&mut restored, &sources).expect("floors");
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
        assert!(check::all(&self.current).expect("checks").is_empty(), "{}", self.what());
    }
}

/// H2: after any order of the steps no number is given to two papers or to two exports of a year.
/// 300 histories, in ten tests that the harness runs side by side.
macro_rules! walks {
    ($($name:ident: $from:expr),*) => {$(
        #[test]
        fn $name() {
            for seed in $from..$from + WALKS / 10 {
                Walk::new(seed).run();
            }
        }
    )*};
}
walks!(no_number_is_given_twice_0: 0, no_number_is_given_twice_1: 30, no_number_is_given_twice_2: 60, no_number_is_given_twice_3: 90, no_number_is_given_twice_4: 120,
    no_number_is_given_twice_5: 150, no_number_is_given_twice_6: 180, no_number_is_given_twice_7: 210, no_number_is_given_twice_8: 240, no_number_is_given_twice_9: 270);

// ---- named cases over models ----

fn world() -> (Dir, Ledger) { (Dir::new(), Ledger::default()) }

/// The numbers of some records, as a restore reads them.
fn numbers(m: &Model) -> Option<Numbers> { Some(Numbers::of(m).expect("reads")) }

#[test]
fn a_restore_gives_back_the_backup_and_raises_the_floors_over_what_was_given_since() {
    let (mut dir, mut ledger) = world();
    let (mut here, path) = dir.fresh();
    for n in 1..=3 { give_file(&mut here, &mut dir.mint, n); }
    let backup = dir.path();
    std::fs::copy(&path, &backup).expect("copies");
    export(&mut here, &mut dir.mint, &mut ledger, 2025, 3, "named");
    assert_eq!(here.paper_numbers().expect("reads").len(), 3);

    let mut restored = Dir::open(&backup);
    let rows = restored.records().len();
    let plan = restore_into(&mut restored, &[numbers(&here)]).expect("raises");
    assert_eq!(plan.leapt, None, "everything could be read: nothing leapt");
    assert!(restored.paper_numbers().expect("reads").is_empty(), "no paper comes back with a number it had not here");
    assert!(restored.answers().expect("reads").exports.is_empty() && Carried::of(&restored).expect("carries").exports.is_empty(), "no export either");
    assert_eq!((restored.papers_above(), restored.exports_above()), (Ok(3), Ok(1)));
    assert_eq!(restored.records().len(), rows + 1, "one row for both floors");
    // A paper that is added again gets a new number, and so does the next export.
    assert_eq!(next_paper(&mut restored, &mut dir.mint, 99), 4);
    assert_eq!(restored.next_export(2025), Ok(2));
    assert_eq!(restored.next_export(2024), Ok(2), "of every year: gaps mean nothing");

    // What is known already writes nothing: the floor row only comes if the records would give out
    // a number at or under a number known.
    let rows = restored.records().len();
    let own = numbers(&restored);
    let again = restore_into(&mut restored, &[numbers(&here), own]).expect("raises");
    assert!(again.is_empty() && restored.records().len() == rows);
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
    let plan = restore_into(&mut restored, &[None]).expect("leaps");
    assert_eq!(plan.leapt, Some(3 + LEAP + 1));
    assert_eq!(restored.papers_above(), Ok(3 + LEAP), "the papers over the highest it knows");
    assert_eq!(restored.exports_above(), Ok(1 + LEAP_EXPORTS), "the exports by a few only");
    let next = next_paper(&mut restored, &mut dir.mint, 99);
    assert_eq!(next, 3 + 1_000 + 1);
    assert!(!ledger.papers.contains_key(&next), "no number of before");
    assert_eq!(restored.next_export(2025), Ok(1 + 20 + 1), "the exports go above their floor, in every year");
    assert_eq!(restored.next_export(2024), Ok(1 + 20 + 1));
    // Twice in a row: it leaps again, never back.
    let plan = restore_into(&mut restored, &[None]).expect("leaps");
    assert_eq!(plan.leapt, Some(i64::from(next) + LEAP + 1));
    assert_eq!(restored.exports_above(), Ok(1 + 2 * LEAP_EXPORTS));
}

#[test]
fn a_newer_file_that_cannot_be_read_makes_it_leap_and_one_that_can_does_not() {
    let (mut dir, _) = world();
    let (mut a, _) = dir.fresh();
    give_file(&mut a, &mut dir.mint, 1);
    let one = numbers(&a);
    let (mut target, _) = dir.fresh();
    let plan = restore_into(&mut target, &[one.clone(), one.clone()]).expect("raises");
    assert!(plan.is_empty() && plan.leapt.is_none(), "readable, and nothing to raise");
    assert_eq!(target.papers_above(), Ok(0));
    let plan = restore_into(&mut target, &[one, None]).expect("leaps");
    assert_eq!(plan.leapt, Some(LEAP + 1));
    assert_eq!(target.papers_above(), Ok(LEAP));
}

#[test]
fn what_cannot_be_brought_is_an_error_and_writes_nothing() {
    let (mut dir, _) = world();
    let (mut target, _) = dir.fresh();
    let mut bad = Carried::of(&target).expect("carries");
    bad.files.push(CarriedFile { sha256: [5; 32], name: "a.pdf".into(), added: 1, bytes: u64::MAX, media_type: "application/pdf".into(), pages: None, number: Some(7), stopped: false });
    assert!(bring(&mut target, &bad, Sure::IfDiffers, &mut cx(&mut dir.mint)).is_err(), "a size the records cannot hold");
    assert_eq!(target.records().len(), 0);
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
    bring(&mut here, &carried, Sure::IfDiffers, &mut cx(&mut dir.mint)).expect("brings");
    let numbers = here.paper_numbers().expect("reads");
    assert_eq!(numbers.get(&d), Some(&1), "a number never changes");
    assert_eq!(numbers.get(&e), None, "a number that another paper holds stands there; the other has none yet");
    assert!(here.papers_above().expect("reads") >= 7, "the 7 that it did not take is kept out of reach");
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
    bring(&mut b, &carried, Sure::IfDiffers, &mut cx(&mut dir.mint)).expect("brings");
    assert_eq!(b.records().len(), 1 + 2, "the file, and each export with its undo in one change: a stop leaves both or neither");
    assert!(b.answers().expect("reads").exports.is_empty(), "not in force: nothing asks first because of it");
    assert_eq!(b.next_export(2025), Ok(3));
    assert_eq!(Carried::of(&b).expect("carries").exports, carried.exports, "but they are there, with their hashes and names");
    // One that is in force here stays in force, and nothing is written twice.
    let rows = b.records().len();
    bring(&mut b, &carried, Sure::IfDiffers, &mut cx(&mut dir.mint)).expect("brings again");
    assert_eq!(b.records().len(), rows, "carrying twice writes nothing more");
    // One that is in force here stays in force, and the other is added undone.
    let (mut c, _) = dir.fresh();
    let same = kept(2025, 1, carried.exports[0].workbook);
    let built = answer_change(&c, &[Answer { decision: Decision::Export(same), reason: None }], &mut cx(&mut dir.mint)).expect("builds");
    c.commit(built).expect("commits");
    bring(&mut c, &carried, Sure::IfDiffers, &mut cx(&mut dir.mint)).expect("brings");
    assert_eq!(c.answers().expect("reads").exports.len(), 1, "the one in force stays so");
    assert_eq!(Carried::of(&c).expect("carries").exports.len(), 2);
}

#[test]
fn starting_over_carries_the_floors_too() {
    let (mut dir, _) = world();
    let (mut a, _) = dir.fresh();
    restore_into(&mut a, &[None]).expect("leaps");
    let (mut b, _) = dir.fresh();
    bring(&mut b, &Carried::of(&a).expect("carries"), Sure::Always, &mut cx(&mut dir.mint)).expect("brings");
    assert_eq!((b.papers_above(), b.exports_above()), (Ok(LEAP), Ok(LEAP_EXPORTS)));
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
    assert_eq!(b.answers().expect("reads").certainty, 90);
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
    use super::{refused_change, Refused};
    let (mut dir, _) = world();
    let (mut a, _) = dir.fresh();
    let sha256 = hash32(1, 0x11);
    let file = File { sha256, name: "bad.pdf", bytes: 10, media_type: "application/pdf", pages: Some(1) };
    let built = refused_change(&a, &file, Refused::Stopped, &mut cx(&mut dir.mint)).expect("builds").expect("new");
    a.commit(built).expect("commits");
    let carried = Carried::of(&a).expect("carries");
    assert!(carried.files[0].stopped);
    assert_eq!(format!("{carried:?}"), "Carried(1 files, 0 exports, above 0 and 0)", "no name or number in what is printed");
    let (mut b, _) = dir.fresh();
    bring(&mut b, &carried, Sure::IfDiffers, &mut cx(&mut dir.mint)).expect("brings");
    assert!(Carried::of(&b).expect("carries").files[0].stopped, "so it would not close the app twice more");
    let rows = b.records().len();
    bring(&mut b, &carried, Sure::IfDiffers, &mut cx(&mut dir.mint)).expect("brings");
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
        let (id, built) = category_change(&a, "Fuel", CategoryKind::Expense, &mut cx(&mut dir.mint)).expect("builds");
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
    assert_eq!((a.papers_above(), a.exports_above()), (Ok(0), Ok(0)));
    give_file(&mut a, &mut dir.mint, 1);
    assert!(!a.records().export().expect("exports").contains("Above>"), "nothing is written until a number cannot be known");
    assert_eq!(next_paper(&mut a, &mut dir.mint, 2), 1);
    assert_eq!(a.next_export(2025), Ok(1));
}

#[test]
fn cleared_counts_his_answers_in_his_words() {
    let (mut dir, _) = world();
    let (mut a, _) = dir.fresh();
    assert!(Cleared::of(&a).expect("counts").is_none());
    give_file(&mut a, &mut dir.mint, 1);
    assert!(Cleared::of(&a).expect("counts").is_none(), "a file is not an answer");
    let (_, built) = category_change(&a, "Fuel", CategoryKind::Expense, &mut cx(&mut dir.mint)).expect("builds");
    a.commit(built).expect("commits");
    let (_, built) = account_change(&a, "Card ending 1234", &mut cx(&mut dir.mint)).expect("builds");
    a.commit(built).expect("commits");
    let counted = Cleared::of(&a).expect("counts");
    assert_eq!((counted.categories, counted.accounts, counted.sorted, counted.rules), (1, 1, 0, 0));
    assert!(!counted.is_none());
}

#[test]
fn every_kind_of_answer_is_counted_by_a_number_of_the_start_over_or_stays_by_name() {
    let decided: BTreeSet<String> = carry::KINDS.iter().map(|(c, _)| format!("{}{c}", vocab::H)).collect();
    let all: BTreeSet<String> = vocab::class::ALL.iter().map(|c| (*c).to_owned()).collect();
    assert_eq!(decided.len(), carry::KINDS.len(), "a class is in the list twice");
    assert_eq!(decided, all, "a class was added or taken away: decide which number of \"Start over\" counts it, or that it stays");
}

#[test]
fn an_export_in_force_and_a_heading_he_said_are_something_to_clear() {
    let (mut dir, mut ledger) = world();
    let (mut a, _) = dir.fresh();
    give_file(&mut a, &mut dir.mint, 1);
    assert!(Cleared::of(&a).expect("counts").is_none());
    export(&mut a, &mut dir.mint, &mut ledger, 2025, 1, "named");
    let counted = Cleared::of(&a).expect("counts");
    assert!(counted.other > 0 && !counted.is_none(), "an export in force");
    let (mut b, _) = dir.fresh();
    let built = answer_change(&b, &[Answer { decision: Decision::Heading("fuel".into(), None), reason: None }], &mut cx(&mut dir.mint)).expect("builds");
    b.commit(built).expect("commits");
    let counted = Cleared::of(&b).expect("counts");
    assert!(counted.other > 0 && !counted.is_none(), "a heading he said is no cost of the business");
}
