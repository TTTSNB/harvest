//! W3-help task H3: the exchange of the records at a start, stopped after every file step, in both
//! directions, with and without hard links, with a log left behind, with a full disk, with a file held
//! by another program. The harness is the one of `vault.rs` that stops a restore at every step.
//! Every name and amount is invented.
use super::tests::{contents, plain, One, LEFT, STOPPING};
use super::*;
use super::again::Note;
use crate::slot::StoreId;
use crate::backup::Backup;
use crate::model::{answer_change, category_change, ids::DocumentId, lit, numbers_change, store_change, Answer, Carried, CarriedFile, CategoryKind, Context, Decision, ExportKept, File as Doc, Mint};
use sha2::{Digest, Sha256};

#[derive(Default)]
struct Counted(u128);
impl Mint for Counted {
    fn id(&mut self) -> Result<[u8; 16], journal::Error> {
        self.0 += 1;
        Ok(self.0.to_be_bytes())
    }
}
const NOW: lit::Time = lit::Time(1_767_607_200);

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().map(|e| e.unwrap()) {
        let name = entry.file_name();
        if name == "harvest.lock" { continue; }
        if entry.path().is_dir() { copy_dir(&entry.path(), &to.join(name)); } else { fs::copy(entry.path(), to.join(name)).unwrap(); }
    }
}

/// A computer: a folder of records and the key the credential store holds.
struct Pc { dir: tempfile::TempDir, store: One }

impl Pc {
    /// Three stored files and some answers: a category, how sure he wants it to be, a tax answer.
    fn new() -> Pc {
        let dir = tempfile::tempdir().unwrap();
        let store = One::default();
        let vault = Vault::acquire(dir.path()).unwrap();
        let pending = vault.begin().unwrap();
        let typed = pending.words().join(" ");
        let opened = vault.finish(&pending, &typed, false, &store).unwrap();
        let mut model = Model::open(opened.records).unwrap();
        let mut mint = Counted::default();
        for n in 0..3u8 {
            let bytes = format!("an invented picture {n}").into_bytes();
            let sha256: [u8; 32] = Sha256::digest(&bytes).into();
            opened.docs.put(&sha256, bytes, "p.jpg", 0).unwrap();
            let name = format!("picture {n}.jpg");
            let file = Doc { sha256, name: &name, bytes: 1, media_type: "image/jpeg", pages: None };
            let built = store_change(&model, &file, &mut Context { now: NOW, mint: &mut mint }).unwrap().unwrap();
            model.commit(built).unwrap();
        }
        // Two numbered papers and an export: what the other set must still hold.
        let ids: Vec<DocumentId> = (0..2u8).map(|n| DocumentId::of(&Sha256::digest(format!("an invented picture {n}").into_bytes()).into())).collect();
        let built = numbers_change(&model, &ids, &mut Context { now: NOW, mint: &mut mint }).unwrap().unwrap();
        model.commit(built).unwrap();
        let export = ExportKept {
            year: 2025, number: 1, workbook: [0x22; 32], packet: [0x33; 32], workbook_name: "Rental 2025.xlsx".into(),
            packet_name: "Rental 2025.zip".into(), only_sums: false, figures: vec![],
        };
        let built = answer_change(&model, &[Answer { decision: Decision::Export(export), reason: None }], &mut Context { now: NOW, mint: &mut mint }).unwrap();
        model.commit(built).unwrap();
        answer(&mut model, &mut mint, "Fuel");
        for decision in [Decision::OwnTaxReturn(true), Decision::Certainty(99)] {
            let built = answer_change(&model, &[Answer { decision, reason: None }], &mut Context { now: NOW, mint: &mut mint }).unwrap();
            model.commit(built).unwrap();
        }
        drop(model);
        drop(vault);
        Pc { dir, store }
    }
    fn copy(&self) -> Pc {
        let dir = tempfile::tempdir().unwrap();
        copy_dir(self.dir.path(), dir.path());
        Pc { dir, store: One(std::cell::RefCell::new(*self.store.0.borrow())) }
    }
    fn vault(&self) -> Vault {
        let mut vault = Vault::acquire(self.dir.path()).unwrap();
        vault.steps.wait = |_| {};
        vault
    }
    /// The records as the app opens them, and what its start says.
    fn next(&self) -> Result<Next, VaultError> { next_start(&self.vault(), &self.store) }
    /// The statements of the live records, and their length and head.
    fn live(&self) -> (String, i64, [u8; 32]) {
        let Ok(Start::Open(o)) = self.vault().start(&self.store) else { panic!("the records do not open") };
        (plain(&o.records), o.records.len(), o.records.head_at(o.records.len()).unwrap())
    }
    /// More answers in the live records.
    fn answer_more(&self, label: &str) {
        let Ok(Start::Open(o)) = self.vault().start(&self.store) else { panic!("the records do not open") };
        let mut model = Model::open(o.records).unwrap();
        answer(&mut model, &mut Counted::default(), label);
    }
    fn names(&self) -> Vec<String> { contents(self.dir.path()).into_iter().map(|(n, _)| n).collect() }
    fn has(&self, name: &str) -> bool { self.dir.path().join(name).exists() }
    /// The statements of every set that was set aside, by its file.
    fn asides(&self) -> Vec<String> {
        let key = DataKey::from_bytes(self.store.0.borrow().unwrap());
        self.names().into_iter().filter(|n| n.starts_with(ASIDE) && n[ASIDE.len()..].bytes().all(|b| b.is_ascii_digit())).map(|n| {
            let copy = self.dir.path().join("check.copy");
            fs::copy(self.dir.path().join(&n), &copy).unwrap();
            let records = Records::load(Journal::read_only(&copy, &key).unwrap()).unwrap();
            let text = plain(&records);
            drop(records);
            fs::remove_file(&copy).unwrap();
            text
        }).collect()
    }
}

fn answer(model: &mut Model, mint: &mut Counted, label: &str) {
    let (_, built) = category_change(model, label, CategoryKind::Expense, &mut Context { now: NOW, mint }).unwrap();
    model.commit(built).unwrap();
}

/// What a start of the app finds.
#[derive(Debug)]
struct Next { plain: String, done: Option<Wanted>, gave: Option<Gave> }

/// The start of the worker: the exchange, then the records, then the note's end.
fn next_start(vault: &Vault, store: &One) -> Result<Next, VaultError> {
    let mut mint = Counted::default();
    let mut cx = Context { now: NOW, mint: &mut mint };
    let (mut done, mut gave) = (None, None);
    match vault.exchange(store, &mut cx)? {
        Exchanged::NoNote => {}
        Exchanged::Done { wanted, .. } => done = Some(wanted),
        Exchanged::GaveUp(why) => gave = Some(why),
    }
    let Start::Open(opened) = vault.start(store)? else { return Err(VaultError::WrongState) };
    let text = plain(&opened.records);
    drop(opened);
    if done.is_some() { vault.exchanged()?; }
    Ok(Next { plain: text, done, gave })
}

/// A start that is stopped after `stop` file steps, as a program that is killed there.
fn killed(pc: &Pc, steps: Steps, stop: u32) -> bool {
    let mut vault = pc.vault();
    vault.steps = steps;
    LEFT.with(|l| l.set(stop));
    let mut mint = Counted::default();
    let done = match vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }) {
        Ok(Exchanged::Done { .. }) => vault.exchanged().is_ok(),
        Ok(Exchanged::NoNote) => true,
        Ok(Exchanged::GaveUp(_)) | Err(_) => false,
    };
    LEFT.with(|l| l.set(u32::MAX));
    // What the next start sees: unfinished files of another run.
    docs::as_after_a_restart(pc.dir.path());
    done
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Log { None, Beside, Real }

/// Gives the live records a log with a committed change in it, as a program that stopped leaves.
fn leave_a_log(pc: &Pc) {
    let live = pc.dir.path().join(DB);
    let db = Connection::open(&live).unwrap();
    db.execute_batch("PRAGMA wal_autocheckpoint=0; CREATE TABLE IF NOT EXISTS junk(x); INSERT INTO junk VALUES(1);").unwrap();
    let held = pc.dir.path().join("held");
    fs::create_dir(&held).unwrap();
    for ending in ["", "-wal"] { fs::copy(beside(&live, ending), held.join(format!("{DB}{ending}"))).unwrap(); }
    drop(db);
    for ending in ["", "-wal"] { fs::copy(held.join(format!("{DB}{ending}")), beside(&live, ending)).unwrap(); }
    fs::remove_dir_all(held).unwrap();
    assert!(fs::metadata(beside(&live, "-wal")).unwrap().len() > 0, "a log with something in it");
}

/// What a test changes in the steps.
type Tune = fn(&mut Steps);
const NO_LINKS: Tune = |s| s.link = |_, _| Err(io::ErrorKind::Unsupported.into());
/// A log that appears beside the old records while the other set is built: what a program that
/// scans the folder, or one that has just stopped, can leave there.
const BESIDE: Tune = |s| {
    s.other = |new, make, cx| {
        (STOPPING.other)(new, make, cx)?;
        let folder = new.parent().unwrap();
        fs::write(folder.join(WAL), b"").unwrap();
        fs::write(folder.join("records.harvest-shm"), b"a log's index").unwrap();
        Ok(())
    };
};

fn ask(pc: &Pc, wanted: &Wanted) { pc.vault().want(wanted).unwrap(); }

/// The other set, as a start that is not stopped makes it: what each start must show if it shows
/// the other.
fn other_set(pc: &Pc, wanted: &Wanted) -> String {
    let twin = pc.copy();
    ask(&twin, wanted);
    let made = twin.next().unwrap();
    assert!(made.done.is_some(), "{made:?}");
    made.plain
}

/// A stop after every file step of the exchange; then the start that follows, and the one after.
/// With `again`, that start is stopped too, at each of these steps first, on a copy of the folder.
fn every_stop(template: &Pc, wanted: &Wanted, tune: Tune, log: Log, again: &[u32]) {
    let (old, ..) = template.live();
    let base = template.copy();
    if log == Log::Real { leave_a_log(&base); }
    let new = other_set(&base, wanted);
    assert_ne!(old, new, "the two sets differ");
    let asides_before = base.asides().len();
    // The start that follows is not stopped: one of the two sets, never another, and then it stays so.
    let check = |pc: &Pc, what: &str| {
        let first = pc.next().unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert!(first.plain == old || first.plain == new, "{what}: a third set");
        let asides = pc.asides();
        if first.plain == new {
            assert_eq!(asides.len(), asides_before + 1, "{what}: exactly one set more");
            assert!(asides.contains(&old), "{what}: the old set is kept whole");
        } else {
            assert_eq!(asides.len(), asides_before, "{what}: nothing was set aside");
        }
        assert!(!pc.has("start-over.txt") && !pc.has("records.harvest.next"), "{what}: nothing is left of it");
        let after = pc.next().unwrap_or_else(|e| panic!("{what}: {e:?}"));
        assert_eq!((after.plain.as_str(), after.done.is_none()), (first.plain.as_str(), true), "{what}: the one after");
    };
    let mut finished = false;
    for stop in 0..400 {
        let pc = base.copy();
        ask(&pc, wanted);
        let mut steps = STOPPING;
        tune(&mut steps);
        let done = killed(&pc, steps, stop);
        for second in again {
            let twice = pc.copy();
            killed(&twice, steps, *second);
            check(&twice, &format!("{wanted:?} {log:?} stopped at {stop}, then at {second}"));
        }
        check(&pc, &format!("{wanted:?} {log:?} stopped at {stop}"));
        if done && stop > 0 {
            finished = true;
            break;
        }
    }
    assert!(finished, "the exchange never finished");
}

fn begin_and_back() -> (Pc, Wanted, Pc) {
    let pc = Pc::new();
    let (_, length, head) = pc.live();
    let begun = pc.copy();
    ask(&begun, &Wanted::Begin);
    begun.next().unwrap().done.unwrap();
    // Answers given since: the records he leaves when he goes back.
    begun.answer_more("Lodging");
    (begun, Wanted::Back { length, head }, pc)
}

#[test]
fn a_kill_at_every_step() {
    let begin = Pc::new();
    let (back, wanted, _) = begin_and_back();
    let cases: [(Tune, Log); 4] = [
        (|_| {}, Log::None),
        (NO_LINKS, Log::None),
        (BESIDE, Log::Beside),
        (|s| { NO_LINKS(s); BESIDE(s); }, Log::Beside),
    ];
    for (tune, log) in cases {
        every_stop(&begin, &Wanted::Begin, tune, log, &[]);
        every_stop(&back, &wanted, tune, log, &[]);
    }
}

#[test]
fn a_log_with_something_in_it_is_taken_in_before_the_records_are_set_aside() {
    let begin = Pc::new();
    every_stop(&begin, &Wanted::Begin, |_| {}, Log::Real, &[]);
}

#[test]
fn a_second_stop_leaves_the_same_two_ways() {
    let begin = Pc::new();
    let (back, wanted, _) = begin_and_back();
    let second = [0, 1, 2, 3, 4, 5, 7, 9, 12, 16];
    every_stop(&begin, &Wanted::Begin, |_| {}, Log::None, &second);
    every_stop(&back, &wanted, NO_LINKS, Log::None, &second);
}

fn bytes_of_asides(pc: &Pc) -> Vec<(String, Vec<u8>)> {
    contents(pc.dir.path()).into_iter().filter(|(n, _)| n.starts_with(ASIDE)).collect()
}

#[test]
fn the_set_aside_file_keeps_its_bytes() {
    let pc = Pc::new();
    let (old, ..) = pc.live();
    ask(&pc, &Wanted::Begin);
    pc.next().unwrap().done.unwrap();
    let first = bytes_of_asides(&pc);
    assert_eq!(first.len(), 1);
    let mut sets = vec![old];
    // Start over again, go back to the first, go back to the second: nothing set aside is touched.
    pc.answer_more("Lodging");
    let (second, length, head) = pc.live();
    sets.push(second);
    ask(&pc, &Wanted::Begin);
    pc.next().unwrap().done.unwrap();
    ask(&pc, &Wanted::Back { length, head });
    let back = pc.next().unwrap();
    assert_eq!(back.done, Some(Wanted::Back { length, head }));
    let now = bytes_of_asides(&pc);
    assert_eq!(now.len(), 3, "each exchange sets one set aside");
    for (name, bytes) in &first {
        assert_eq!(now.iter().find(|(n, _)| n == name).map(|(_, b)| b), Some(bytes), "{name}: renamed over, written to or removed");
    }
    assert!(sets.iter().all(|s| pc.asides().contains(s)), "every set he left is on the disk");
    let _ = back;
}

#[test]
fn begin_leaves_nothing_of_his_answers_but_what_is_carried() {
    let pc = Pc::new();
    let (old, ..) = pc.live();
    ask(&pc, &Wanted::Begin);
    let made = pc.next().unwrap();
    for class in ["Category", "Account", "Rule"] {
        assert!(!made.plain.lines().any(|l| l.contains(&format!("#{class}>"))), "{class} came along");
    }
    assert!(old.lines().any(|l| l.contains("#Category>")), "the old set had one");
    let carried = |text: &str, class: &str| text.lines().filter(|l| l.contains(&format!("#{class}>")) && l.contains("22-rdf-syntax-ns#type>")).count();
    assert_eq!((carried(&made.plain, "Document"), carried(&old, "Document")), (3, 3), "the files stay");
    assert_eq!(carried(&made.plain, "Certainty"), 1, "how sure he wants it to be stays");
}

#[test]
fn no_key_changes_nothing() {
    for (what, store) in [("missing", None), ("other", Some([9u8; 32]))] {
        let pc = Pc::new();
        let (old, ..) = pc.live();
        let before = contents(pc.dir.path());
        ask(&pc, &Wanted::Begin);
        let right = *pc.store.0.borrow();
        *pc.store.0.borrow_mut() = store;
        let vault = pc.vault();
        let mut mint = Counted::default();
        let said = vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).unwrap();
        drop(vault);
        assert!(matches!(said, Exchanged::GaveUp(Gave::NoKey(_))), "{what}: {said:?}");
        assert!(!pc.has("start-over.txt"), "{what}: the note goes");
        *pc.store.0.borrow_mut() = right;
        // Looking at the records leaves the empty log and index of a reader, as every start does.
        let after: Vec<_> = contents(pc.dir.path()).into_iter().filter(|(n, b)| !(n.ends_with("-shm") || n.ends_with("-wal") && b.is_empty())).collect();
        let diff: Vec<_> = after.iter().filter(|a| !before.contains(a)).map(|(n, b)| (n.clone(), b.len())).chain(before.iter().filter(|a| !after.contains(a)).map(|(n, b)| (format!("gone {n}"), b.len()))).collect();
        assert!(diff.is_empty(), "{what}: no file more, none less, and not a byte written: {diff:?}");
        assert_eq!(pc.live().0, old, "{what}");
        assert!(pc.asides().is_empty());
    }
}

#[test]
fn a_full_disk_changes_nothing() {
    let (back, wanted, _) = begin_and_back();
    let begin = Pc::new();
    for (pc, wanted, breaks) in [
        (&begin, Wanted::Begin, (|s: &mut Steps| s.other = |_, _, _| Err(VaultError::Full)) as fn(&mut Steps)),
        (&back, wanted, |s| s.files.copy = |_, _| Err(Cut::To(io::ErrorKind::StorageFull.into()))),
    ] {
        let pc = pc.copy();
        let (old, ..) = pc.live();
        ask(&pc, &wanted);
        let mut vault = pc.vault();
        breaks(&mut vault.steps);
        let mut mint = Counted::default();
        let said = vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).unwrap();
        assert_eq!(said, Exchanged::GaveUp(Gave::Full), "{wanted:?}");
        drop(vault);
        assert!(!pc.has("start-over.txt") && !pc.has("records.harvest.next"));
        assert!(pc.names().iter().all(|n| !n.starts_with("again")), "{:?}", pc.names());
        assert_eq!(pc.live().0, old, "the old records open as they were");
        let sets = pc.asides().len();
        // Room again: the same question can be asked again.
        ask(&pc, &wanted);
        assert!(pc.next().unwrap().done.is_some());
        assert_eq!(pc.asides().len(), sets + 1);
    }
}

#[test]
fn the_set_he_asked_for_is_not_found() {
    let (back, _, _) = begin_and_back();
    let (old, ..) = back.live();
    for wanted in [Wanted::Back { length: 5, head: [3; 32] }, Wanted::Back { length: 1, head: [0; 32] }] {
        ask(&back, &wanted);
        let made = back.next().unwrap();
        assert_eq!((made.gave, made.done.is_some(), made.plain.as_str()), (Some(Gave::NotFound), false, old.as_str()), "{wanted:?}");
        assert!(!back.has("start-over.txt"));
    }
}

#[test]
fn a_held_file_waits_and_goes_on() {
    let begin = Pc::new();
    let (old, ..) = begin.live();
    let new = other_set(&begin, &Wanted::Begin);
    // Held at the first rename (the old records cannot be set aside), and held at the naming of the
    // other set (they have been): both wait; nothing is lost; the same start goes on once it is free.
    for (what, hold) in [("set aside", (|a: &Path, b: &Path| if a.ends_with(DB) { Err(io::Error::from_raw_os_error(32)) } else { fs::rename(a, b) }) as fn(&Path, &Path) -> io::Result<()>),
                         ("naming", |a, b| if b.ends_with(DB) { Err(io::Error::from_raw_os_error(32)) } else { fs::rename(a, b) })] {
        let pc = begin.copy();
        ask(&pc, &Wanted::Begin);
        let mut vault = pc.vault();
        vault.steps.rename = hold;
        // No hard links either, or the naming would not be a rename.
        NO_LINKS(&mut vault.steps);
        let mut mint = Counted::default();
        let waits = vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint });
        assert_eq!(waits.err(), Some(VaultError::Held), "{what}");
        assert!(pc.has("start-over.txt") && pc.has("records.harvest.next"), "{what}: the note and the other set wait");
        // Nothing is gone: either the old records are where they were, or they are set aside and the other set is ready.
        let aside = pc.asides();
        assert!(pc.has(DB) || (aside.contains(&old) && pc.has("records.harvest.next")), "{what}");
        assert_eq!(waits_again(&vault, &pc), Some(VaultError::Held), "{what}: and again");
        drop(vault);
        // Free.
        let made = pc.next().unwrap();
        assert_eq!((made.plain.as_str(), made.done.is_some()), (new.as_str(), true), "{what}");
        assert_eq!(pc.asides(), vec![old.clone()]);
    }
}

fn waits_again(vault: &Vault, pc: &Pc) -> Option<VaultError> {
    let mut mint = Counted::default();
    vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).err()
}

#[test]
fn three_tries_then_the_old_records() {
    let pc = Pc::new();
    let (old, ..) = pc.live();
    ask(&pc, &Wanted::Begin);
    for tries in 1..=3 {
        // Killed in the middle of building the other set, each time.
        let mut found = None;
        for stop in 0..60 {
            let tried = pc.copy();
            killed(&tried, STOPPING, stop);
            let note = fs::read_to_string(tried.dir.path().join("start-over.txt")).unwrap();
            if note.contains(&format!("tries {tries}\n")) && !note.contains("next ") { found = Some(stop); break; }
        }
        let stop = found.unwrap_or_else(|| panic!("no stop with try {tries}"));
        killed(&pc, STOPPING, stop);
        let note = fs::read_to_string(pc.dir.path().join("start-over.txt")).unwrap();
        assert!(note.contains(&format!("tries {tries}\n")), "{note}");
    }
    let made = pc.next().unwrap();
    assert_eq!((made.gave, made.done.is_some(), made.plain.as_str()), (Some(Gave::Tries), false, old.as_str()));
    assert!(!pc.has("start-over.txt") && pc.asides().is_empty());
    assert!(pc.names().iter().all(|n| !n.starts_with("again")), "the unfinished file goes: {:?}", pc.names());
}

#[test]
fn a_note_is_only_what_it_says() {
    let hash = [7u8; 32];
    for wanted in [Wanted::Begin, Wanted::Back { length: 12, head: hash }] {
        let note = Note { wanted, tries: 2, left: Some(Left { at: 9, length: 4, head: [1; 32] }), next: Some(hash), exchanged: true };
        assert_eq!(Note::parse(&note.text()), Some(note.clone()));
        let bare = Note { left: None, next: None, exchanged: false, ..note };
        assert_eq!(Note::parse(&bare.text()), Some(bare));
    }
    for bad in ["", "HARVEST start over\n", "HARVEST start over\nwant begin\n", "HARVEST start over\nwant begin\ntries x\n",
                "HARVEST start over\nwant back 1 abc\ntries 1\n", "HARVEST start over\nwant begin\ntries 1\nsomething else\n", "another\nwant begin\ntries 1\n"] {
        assert_eq!(Note::parse(bad), None, "{bad:?}");
    }
}

#[test]
fn a_note_that_cannot_be_read_is_given_up_while_the_records_are_where_they_were() {
    let pc = Pc::new();
    let (old, ..) = pc.live();
    fs::write(pc.dir.path().join("start-over.txt"), b"not a note").unwrap();
    let made = pc.next().unwrap();
    assert_eq!((made.gave, made.plain.as_str()), (Some(Gave::Failed), old.as_str()));
    assert!(!pc.has("start-over.txt"));
    // Where the records are not there, a note that cannot be read is not guessed at.
    let pc = Pc::new();
    ask(&pc, &Wanted::Begin);
    held(&pc, true);
    fs::write(pc.dir.path().join("start-over.txt"), b"not a note").unwrap();
    assert_eq!(pc.next().err(), Some(VaultError::Damaged));
    assert!(pc.has("records.harvest.next") && pc.has("start-over.txt"), "nothing was removed");
    // Where they are, whichever set they are, there is nothing left to carry out.
    let pc = Pc::new();
    ask(&pc, &Wanted::Begin);
    held(&pc, false);
    fs::write(pc.dir.path().join("start-over.txt"), b"not a note").unwrap();
    let made = pc.next().unwrap();
    assert_eq!(made.gave, Some(Gave::Failed));
    assert!(!pc.has("start-over.txt") && !pc.has("records.harvest.next"));
}

#[test]
fn nothing_is_asked_where_there_are_no_records_or_an_exchange_is_under_way() {
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::acquire(dir.path()).unwrap();
    assert_eq!(vault.want(&Wanted::Begin), Err(VaultError::WrongState), "no records");
    let pc = Pc::new();
    ask(&pc, &Wanted::Begin);
    assert_eq!(pc.vault().want(&Wanted::Begin), Err(VaultError::WrongState), "one at a time");
    assert_eq!(pc.vault().exchanged().ok(), Some(()), "the end of one that never began is no harm");
}

#[test]
fn what_a_start_does_without_a_note() {
    let pc = Pc::new();
    let (old, ..) = pc.live();
    let made = pc.next().unwrap();
    assert_eq!((made.plain.as_str(), made.done.is_none(), made.gave), (old.as_str(), true, None));
}

#[test]
fn an_unfinished_other_set_is_swept_with_the_rest() {
    let pc = Pc::new();
    for name in ["again.0000000000000000ffffffff.new", "again.0000000000000000ffffffff.new-wal", "start-over.0000000000000000ffffffff.new"] {
        fs::write(pc.dir.path().join(name), b"a stop left this").unwrap();
    }
    pc.next().unwrap();
    assert!(pc.names().iter().all(|n| !n.starts_with("again") && !n.starts_with("start-over")), "{:?}", pc.names());
}

fn sharing_violation() -> io::Error { io::Error::from_raw_os_error(32) }

/// The exchange stopped by a held file, either when the old records are to be set aside or when the
/// other set is to be named.
fn held(pc: &Pc, at_naming: bool) {
    let mut vault = pc.vault();
    vault.steps.rename = if at_naming {
        |a, b| if b.ends_with(DB) { Err(sharing_violation()) } else { fs::rename(a, b) }
    } else {
        |a, b| if a.ends_with(DB) { Err(sharing_violation()) } else { fs::rename(a, b) }
    };
    NO_LINKS(&mut vault.steps);
    let mut mint = Counted::default();
    assert_eq!(vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).err(), Some(VaultError::Held));
}

#[test]
fn an_other_set_that_is_not_what_was_proved_is_not_taken_and_the_old_records_stay() {
    let pc = Pc::new();
    let (old, ..) = pc.live();
    ask(&pc, &Wanted::Begin);
    held(&pc, false);
    fs::write(pc.dir.path().join("records.harvest.next"), b"not what was proved").unwrap();
    // The records here are the set that was left: nothing is exchanged, and he is told so.
    let made = pc.next().unwrap();
    assert_eq!((made.gave, made.done, made.plain.as_str()), (Some(Gave::Failed), None, old.as_str()));
    assert!(pc.asides().is_empty() && !pc.has("start-over.txt") && !pc.has("records.harvest.next"));
}

#[test]
fn an_other_set_that_is_not_what_was_proved_is_never_taken_and_the_set_that_was_left_gets_its_place_back() {
    let pc = Pc::new();
    let (old, ..) = pc.live();
    ask(&pc, &Wanted::Begin);
    held(&pc, true);
    let next = pc.dir.path().join("records.harvest.next");
    fs::write(&next, b"not what was proved").unwrap();
    // No records, no proved other set, and the note knows which set was left: a copy of it is named.
    let made = pc.next().unwrap();
    assert_eq!((made.gave, made.done, made.plain.as_str()), (Some(Gave::Failed), None, old.as_str()));
    assert!(!pc.has("start-over.txt") && !pc.has("records.harvest.next"));
    assert_eq!(pc.asides(), vec![old.clone()], "the file set aside stays, whole");
    // Neither the records nor the other set, and no note that says what was left: no guess is made.
    let pc = Pc::new();
    ask(&pc, &Wanted::Begin);
    held(&pc, true);
    fs::remove_file(pc.dir.path().join("records.harvest.next")).unwrap();
    fs::write(pc.dir.path().join("start-over.txt"), "HARVEST start over\nwant begin\ntries 1\nnext 0000000000000000000000000000000000000000000000000000000000000000\n").unwrap();
    assert_eq!(pc.next().err(), Some(VaultError::RecordsGone));
    assert!(pc.has("start-over.txt") && pc.asides().len() == 1);
}

/// A credential store that says what it was told to.
struct Says(Result<Option<[u8; 32]>, StoreError>);
impl SecretStore for Says {
    fn load(&self, _: &StoreId) -> Result<Option<DataKey>, StoreError> { self.0.map(|k| k.map(DataKey::from_bytes)) }
    fn save(&self, _: &StoreId, _: &DataKey) -> Result<(), StoreError> { Err(StoreError::Unavailable) }
}

#[test]
fn a_store_that_cannot_answer_changes_nothing() {
    for (says, why) in [(StoreError::Unavailable, Why::Unavailable), (StoreError::Malformed, Why::Mismatch)] {
        let pc = Pc::new();
        let (old, ..) = pc.live();
        ask(&pc, &Wanted::Begin);
        let vault = pc.vault();
        let mut mint = Counted::default();
        let said = vault.exchange(&Says(Err(says)), &mut Context { now: NOW, mint: &mut mint }).unwrap();
        assert_eq!(said, Exchanged::GaveUp(Gave::NoKey(why)));
        drop(vault);
        assert_eq!((pc.live().0, pc.has("start-over.txt")), (old, false));
    }
}

#[test]
fn a_set_aside_file_that_cannot_be_read_is_passed_over_for_the_next() {
    let (pc, wanted, _) = begin_and_back();
    // A newer file set aside that no one can read now.
    fs::write(pc.dir.path().join(format!("{ASIDE}9")), b"unread").unwrap();
    let new = other_set(&pc, &wanted);
    ask(&pc, &wanted);
    let mut vault = pc.vault();
    vault.steps.files.copy = |from, to| if from.to_string_lossy().ends_with("aside 9") { Err(Cut::From(io::Error::other("unplugged"))) } else { (FILES.copy)(from, to) };
    let mut mint = Counted::default();
    let said = vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).unwrap();
    drop(vault);
    assert!(matches!(said, Exchanged::Done { .. }), "{said:?}");
    assert_eq!(pc.live().0, new);
}

#[test]
fn a_set_he_goes_back_to_gets_the_key_row_that_opens_now() {
    let (pc, wanted, _) = begin_and_back();
    // The earlier set's row for the recovery words no longer opens its records.
    let aside = pc.dir.path().join(format!("{ASIDE}1"));
    Connection::open(&aside).unwrap().execute("UPDATE keyslot SET proof=zeroblob(length(proof))", []).unwrap();
    ask(&pc, &wanted);
    let made = pc.next().unwrap();
    assert_eq!(made.done, Some(wanted));
    let Ok(Start::Open(o)) = pc.vault().start(&pc.store) else { panic!("the records do not open") };
    assert!(o.sheet_ok, "the recovery sheet still opens them");
}

#[test]
fn an_other_set_that_does_not_hold_what_the_old_one_does_is_not_taken() {
    let pc = Pc::new();
    let (old, ..) = pc.live();
    ask(&pc, &Wanted::Begin);
    let mut vault = pc.vault();
    // The file is built, and then its recovery proof is spoiled: it must not be named.
    vault.steps.other = |new, make, cx| {
        (REAL.other)(new, make, cx)?;
        Connection::open(new).unwrap().execute("UPDATE keyslot SET proof=zeroblob(length(proof))", []).unwrap();
        Ok(())
    };
    let mut mint = Counted::default();
    let said = vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).unwrap();
    drop(vault);
    assert_eq!(said, Exchanged::GaveUp(Gave::Failed));
    assert_eq!((pc.live().0, pc.has("records.harvest.next"), pc.has("start-over.txt")), (old, false, false));
}

/// R1: a restore that names records ends a waiting exchange.
#[test]
fn a_restore_ends_a_waiting_note_and_the_records_he_restored_are_not_exchanged() {
    let (target, words, export) = super::tests::backed_up();
    let found = Backup::find(target.path()).unwrap();
    for garbled in [false, true] {
        let pc = Pc::new();
        ask(&pc, &Wanted::Begin);
        held(&pc, true);
        let note = pc.dir.path().join("start-over.txt");
        if garbled { fs::write(&note, b"not a note").unwrap(); } else { fs::write(pc.dir.path().join("records.harvest.next"), b"gone wrong").unwrap(); }
        // Nothing of the set that was left can be put back, so the problem screen offers Restore.
        for name in pc.names().into_iter().filter(|n| n.starts_with(ASIDE)) { fs::remove_file(pc.dir.path().join(name)).unwrap(); }
        assert!(pc.next().is_err(), "the problem screen offers Restore");
        let restored = pc.vault().restore(&found, &words, &pc.store, &|_, _| true).unwrap();
        drop(restored);
        let made = pc.next().unwrap();
        assert_eq!((made.done, made.gave, made.plain.as_str()), (None, None, export.as_str()), "garbled {garbled}: the records he restored");
        assert!(!pc.has("start-over.txt") && !pc.has("records.harvest.next"));
    }
}

/// Note 6: the "exchanged" of the note was lost with a power cut, and the new records have written since.
#[test]
fn a_lost_exchanged_note_is_past_step_3() {
    let pc = Pc::new();
    let (old, ..) = pc.live();
    ask(&pc, &Wanted::Begin);
    let before_5 = {
        let mut kept = None;
        // The note as it was before step 5: the text without its last line.
        let vault = pc.vault();
        let mut mint = Counted::default();
        assert!(matches!(vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).unwrap(), Exchanged::Done { .. }));
        let text = fs::read_to_string(pc.dir.path().join("start-over.txt")).unwrap();
        kept.get_or_insert(text.replace("exchanged\n", ""));
        kept.unwrap()
    };
    pc.answer_more("Lodging");
    fs::write(pc.dir.path().join("start-over.txt"), before_5).unwrap();
    let (nearly_empty, ..) = pc.live();
    let made = pc.next().unwrap();
    assert_eq!((made.done, made.plain.as_str()), (Some(Wanted::Begin), nearly_empty.as_str()), "the new records, with what he did since");
    assert_eq!(pc.asides(), vec![old], "no second exchange: one set aside, and it is the one he left");
}

/// R2: a read error is a held file, never "not the new records".
#[cfg(unix)]
#[test]
fn a_read_error_after_step_4_is_held_and_nothing_is_set_aside() {
    use std::os::unix::fs::PermissionsExt;
    let pc = Pc::new();
    ask(&pc, &Wanted::Begin);
    let vault = pc.vault();
    let mut mint = Counted::default();
    vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).unwrap();
    let note = pc.dir.path().join("start-over.txt");
    let text = fs::read_to_string(&note).unwrap();
    fs::write(&note, text.replace("exchanged\n", "")).unwrap();
    drop(vault);
    let db = pc.dir.path().join(DB);
    fs::set_permissions(&db, fs::Permissions::from_mode(0o000)).unwrap();
    // A program that holds it without sharing: it cannot be read now.
    let held = pc.vault();
    let mut mint = Counted::default();
    let said = held.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint });
    drop(held);
    fs::set_permissions(&db, fs::Permissions::from_mode(0o644)).unwrap();
    assert_eq!(said.err(), Some(VaultError::Held));
    assert_eq!(pc.asides().len(), 1, "the new records were not set aside");
    let made = pc.next().unwrap();
    assert!(made.done.is_some());
    assert_eq!(pc.asides().len(), 1);
}

/// R3: no room for the note, while the records are there.
#[test]
fn no_room_for_the_note_is_no_room_and_the_old_records_open() {
    let pc = Pc::new();
    let (old, ..) = pc.live();
    ask(&pc, &Wanted::Begin);
    let mut vault = pc.vault();
    vault.steps.files.write = |p, parts| if p.to_string_lossy().contains("start-over") { Err(io::ErrorKind::StorageFull.into()) } else { (FILES.write)(p, parts) };
    let mut mint = Counted::default();
    let said = vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).unwrap();
    drop(vault);
    assert_eq!(said, Exchanged::GaveUp(Gave::Full));
    assert_eq!((pc.live().0, pc.has("start-over.txt")), (old.clone(), false));
    // The same when only the second writing of the note has no room.
    ask(&pc, &Wanted::Begin);
    let mut vault = pc.vault();
    thread_local! { static WRITES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
    WRITES.with(|w| w.set(0));
    vault.steps.files.write = |p, parts| {
        let second = p.to_string_lossy().contains("start-over") && WRITES.with(|w| { w.set(w.get() + 1); w.get() > 1 });
        if second { Err(io::ErrorKind::StorageFull.into()) } else { (FILES.write)(p, parts) }
    };
    let mut mint = Counted::default();
    let said = vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).unwrap();
    drop(vault);
    assert_eq!(said, Exchanged::GaveUp(Gave::Full));
    assert_eq!(pc.live().0, old);
}

// R5: the order of the file steps, written down.
thread_local! { static CALLS: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) }; }
fn note_call(what: &str, path: &Path) {
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    // The working names carry a writer's mark.
    let name = if name.starts_with("again.") { "again".to_owned() } else if name.starts_with("start-over.") && name.ends_with(".new") { "note-new".to_owned() } else { name };
    CALLS.with(|c| c.borrow_mut().push(format!("{what} {name}")));
}
fn recording(s: &mut Steps) {
    s.flush = |p| { note_call("flush", p); (REAL.flush)(p) };
    s.link = |a, b| { note_call("link-from", a); note_call("link-to", b); (REAL.link)(a, b) };
    s.rename = |a, b| { note_call("rename-from", a); note_call("rename-to", b); (REAL.rename)(a, b) };
    s.files.rename = |a, b| { note_call("files-rename-to", b); (FILES.rename)(a, b) };
    s.files.flush = |p| { note_call("files-flush", p); (FILES.flush)(p) };
}
fn position(calls: &[String], what: &str) -> usize {
    calls.iter().position(|c| c == what).unwrap_or_else(|| panic!("{what} is not in {calls:?}"))
}

#[test]
fn the_steps_are_taken_in_their_order() {
    let pc = Pc::new();
    ask(&pc, &Wanted::Begin);
    CALLS.with(|c| c.borrow_mut().clear());
    let mut vault = pc.vault();
    recording(&mut vault.steps);
    // A log beside the records, so that the order of the names set aside is seen.
    vault.steps.other = |new, make, cx| {
        (REAL.other)(new, make, cx)?;
        let folder = new.parent().unwrap();
        fs::write(folder.join(WAL), b"").unwrap();
        fs::write(folder.join("records.harvest-shm"), b"index").unwrap();
        Ok(())
    };
    let mut mint = Counted::default();
    let said = vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).unwrap();
    // "Exchanged" is on the disk before anything opens the records.
    assert!(matches!(said, Exchanged::Done { .. }));
    assert!(fs::read_to_string(pc.dir.path().join("start-over.txt")).unwrap().contains("exchanged\n"));
    drop(vault);
    let calls = CALLS.with(|c| c.borrow().clone());
    // The other set is on the disk before it is linked, and the note that names its hash before it has its second name.
    let link = position(&calls, "link-to records.harvest.next");
    let flush = calls.iter().position(|c| c == "flush again").expect("the other set is flushed");
    assert!(flush < link, "{calls:?}");
    let notes = calls.iter().enumerate().filter(|(_, c)| *c == "files-rename-to start-over.txt").map(|(i, _)| i).collect::<Vec<_>>();
    assert!(notes.len() >= 3 && notes[1] < link && notes[2] > link, "the note of the try, the note of the hash, then .next, then the note of the end: {calls:?}");
    // The records are set aside before their log, and then the other set is named.
    let db = position(&calls, "rename-from records.harvest");
    let wal = position(&calls, "rename-from records.harvest-wal");
    assert!(db < wal, "{calls:?}");
    assert!(wal < position(&calls, "link-to records.harvest"), "the other set is named only when the old names are gone: {calls:?}");
    // The log goes with the file: one number.
    let names = pc.names();
    assert!(names.contains(&format!("{ASIDE}1")) && names.contains(&format!("{ASIDE}1-wal")), "{names:?}");
}

/// What a test takes out of what the old records carry.
type Change = fn(&Carried) -> Carried;

fn spoiled(change: Change) -> Exchanged {
    // An other set that is built from less than the old records carry.
    thread_local! { static CHANGE: std::cell::Cell<Option<Change>> = const { std::cell::Cell::new(None) }; }
    CHANGE.with(|c| c.set(Some(change)));
    let pc = Pc::new();
    ask(&pc, &Wanted::Begin);
    let mut vault = pc.vault();
    vault.steps.other = |new, make, cx| {
        let less = CHANGE.with(|c| c.get()).unwrap()(make.carried);
        (REAL.other)(new, &super::again::Make { key: make.key, rows: make.rows, carried: &less, sure: make.sure, exists: make.exists }, cx)
    };
    let mut mint = Counted::default();
    let said = vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).unwrap();
    drop(vault);
    assert!(!pc.has("start-over.txt") && !pc.has("records.harvest.next"));
    said
}

#[test]
fn an_other_set_that_lacks_what_the_old_one_carries_is_not_taken() {
    let lacking: [(&str, Change); 5] = [
        ("a file", |c| Carried { files: c.files[1..].to_vec(), ..c.clone() }),
        ("the numbers", |c| Carried { files: c.files.iter().map(|f| CarriedFile { number: None, ..f.clone() }).collect(), papers_above: 0, ..c.clone() }),
        ("an export", |c| Carried { exports: vec![], exports_above: 0, ..c.clone() }),
        ("how sure he must be", |c| Carried { certainty: if c.certainty == 95 { 90 } else { 95 }, ..c.clone() }),
        ("the floor of the numbers", |c| Carried { papers_above: 0, exports_above: 0, files: c.files.iter().map(|f| CarriedFile { number: None, ..f.clone() }).collect(), exports: vec![], ..c.clone() }),
    ];
    for (what, change) in lacking {
        assert_eq!(spoiled(change), Exchanged::GaveUp(Gave::Failed), "an other set without {what}");
    }
}

/// A: the records here are the set that was left, a copy put back: the old set is still set aside, and still nothing was exchanged.
#[test]
fn records_that_are_the_set_that_was_left_are_not_exchanged_because_it_is_set_aside() {
    let pc = Pc::new();
    let (old, ..) = pc.live();
    ask(&pc, &Wanted::Begin);
    held(&pc, true);
    let note = pc.dir.path().join("start-over.txt");
    let text = fs::read_to_string(&note).unwrap();
    fs::remove_file(pc.dir.path().join("records.harvest.next")).unwrap();
    // The set that was left gets its place back, and the program stops before the note goes.
    let put = pc.next().unwrap();
    assert_eq!((put.gave, put.plain.as_str()), (Some(Gave::Failed), old.as_str()));
    fs::write(&note, text).unwrap();
    let made = pc.next().unwrap();
    assert_eq!((made.gave, made.done, made.plain.as_str()), (Some(Gave::Failed), None, old.as_str()), "nothing is exchanged");
    assert_eq!(pc.asides().len(), 1);
}

/// D: a copy that cannot be made now is a held file.
#[test]
fn a_set_aside_file_that_cannot_be_copied_now_is_a_held_file_and_not_a_set_that_is_not_there() {
    let pc = Pc::new();
    ask(&pc, &Wanted::Begin);
    let vault = pc.vault();
    let mut mint = Counted::default();
    let Exchanged::Done { .. } = vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).unwrap() else { panic!("done") };
    let note = pc.dir.path().join("start-over.txt");
    let text = fs::read_to_string(&note).unwrap();
    fs::write(&note, text.replace("exchanged\n", "")).unwrap();
    drop(vault);
    pc.answer_more("Lodging");
    let mut vault = pc.vault();
    vault.steps.files.copy = |_, _| Err(Cut::From(io::Error::from_raw_os_error(32)));
    let mut mint = Counted::default();
    assert_eq!(vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).err(), Some(VaultError::Held));
    drop(vault);
    assert_eq!(pc.asides().len(), 1, "no second exchange");
    assert!(pc.next().unwrap().done.is_some(), "and it goes on once the file is free");
    assert_eq!(pc.asides().len(), 1);
}

/// B: a restore ends a waiting note before it renames anything; a note that cannot go stops it.
#[test]
fn a_restore_stops_when_the_waiting_note_cannot_be_removed_and_nothing_is_renamed() {
    let (target, words, _) = super::tests::backed_up();
    let found = Backup::find(target.path()).unwrap();
    let pc = Pc::new();
    let (old, ..) = pc.live();
    ask(&pc, &Wanted::Begin);
    let mut vault = pc.vault();
    vault.steps.remove = |p| if p.to_string_lossy().contains("start-over") { Err(io::Error::from_raw_os_error(32)) } else { fs::remove_file(p) };
    vault.steps.files.remove = |p| if p.to_string_lossy().contains("start-over") { Err(io::Error::from_raw_os_error(32)) } else { fs::remove_file(p) };
    assert!(vault.restore(&found, &words, &pc.store, &|_, _| true).is_err());
    drop(vault);
    assert!(pc.has("start-over.txt") && pc.asides().is_empty(), "the note waits and nothing was set aside");
    assert_eq!(pc.live().0, old);
}

/// E: no room for "exchanged" is no room.
#[test]
fn no_room_for_the_note_of_the_end_is_no_room_and_the_exchange_goes_on_when_there_is() {
    let pc = Pc::new();
    ask(&pc, &Wanted::Begin);
    let mut vault = pc.vault();
    thread_local! { static WRITES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) }; }
    WRITES.with(|w| w.set(0));
    vault.steps.files.write = |p, parts| {
        let third = p.to_string_lossy().contains("start-over") && WRITES.with(|w| { w.set(w.get() + 1); w.get() > 2 });
        if third { Err(io::ErrorKind::StorageFull.into()) } else { (FILES.write)(p, parts) }
    };
    let mut mint = Counted::default();
    assert_eq!(vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).err(), Some(VaultError::Full));
    drop(vault);
    assert_eq!(pc.asides().len(), 1, "the records are the new set already");
    let made = pc.next().unwrap();
    assert!(made.done.is_some() && pc.asides().len() == 1);
}

#[test]
fn what_a_waiting_note_asks_for_can_be_read() {
    let pc = Pc::new();
    assert_eq!(pc.vault().asked(), None);
    let want = Wanted::Back { length: 3, head: [4; 32] };
    ask(&pc, &want);
    assert_eq!(pc.vault().asked(), Some(want));
}
