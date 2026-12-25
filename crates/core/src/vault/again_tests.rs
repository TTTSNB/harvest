//! W3-help task H3: the exchange of the records at a start, stopped after every file step, in both
//! directions, with and without hard links, with a log left behind, with a full disk, with a file held
//! by another program. The harness is the one of `vault.rs` that stops a restore at every step.
//! Every name and amount is invented.
use super::tests::{contents, plain, One, LEFT, STOPPING};
use super::*;
use super::again::Note;
use crate::slot::StoreId;
use crate::model::{answer_change, category_change, lit, store_change, Answer, CategoryKind, Context, Decision, File as Doc, Mint};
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
    // Where the other set has been named already, a note that cannot be read is not guessed at.
    let pc = Pc::new();
    ask(&pc, &Wanted::Begin);
    let mut vault = pc.vault();
    vault.steps.rename = |a, b| if a.ends_with(DB) { Err(io::Error::from_raw_os_error(32)) } else { fs::rename(a, b) };
    let mut mint = Counted::default();
    assert_eq!(vault.exchange(&pc.store, &mut Context { now: NOW, mint: &mut mint }).err(), Some(VaultError::Held));
    fs::write(pc.dir.path().join("start-over.txt"), b"not a note").unwrap();
    drop(vault);
    assert_eq!(pc.next().err(), Some(VaultError::Damaged));
    assert!(pc.has("records.harvest.next") && pc.has("start-over.txt"), "nothing was removed");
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
fn an_other_set_that_is_not_what_was_proved_is_built_again_while_the_old_records_are_there() {
    let pc = Pc::new();
    let (old, ..) = pc.live();
    let new = other_set(&pc, &Wanted::Begin);
    ask(&pc, &Wanted::Begin);
    held(&pc, false);
    fs::write(pc.dir.path().join("records.harvest.next"), b"not what was proved").unwrap();
    let made = pc.next().unwrap();
    assert_eq!((made.plain.as_str(), made.done), (new.as_str(), Some(Wanted::Begin)));
    assert_eq!(pc.asides(), vec![old]);
}

#[test]
fn an_other_set_that_is_not_what_was_proved_is_never_taken_once_the_old_records_are_set_aside() {
    let pc = Pc::new();
    ask(&pc, &Wanted::Begin);
    held(&pc, true);
    let next = pc.dir.path().join("records.harvest.next");
    fs::write(&next, b"not what was proved").unwrap();
    assert_eq!(pc.next().err(), Some(VaultError::Damaged));
    assert_eq!(fs::read(&next).unwrap(), b"not what was proved", "nothing is removed that could be wanted");
    assert!(pc.has("start-over.txt") && !pc.has(DB) && pc.asides().len() == 1);
    // Neither the records nor the other set: no guess is made.
    fs::remove_file(&next).unwrap();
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
