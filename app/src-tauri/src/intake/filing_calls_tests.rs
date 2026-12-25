//! The filing commands as they run: through intake's one way to the records.
use super::{
    engine,
    engine_tests::{engine as pages, file_reading, june, open, open_with, total},
    fixture::{Held, Home},
    questions::Done,
    Books, Code as Intaken, Desk, Job, Shared,
};
use crate::filing::{self, Call, Code, Look, Sorting, Used};
use std::sync::{atomic::{AtomicBool, Ordering}, Arc};

/// The records, which an update can close.
struct Closing(Held, Arc<AtomicBool>);
impl Books for Closing {
    fn run(&self, job: Job) -> bool { !self.shut() && self.0.run(job) }
    fn shut(&self) -> bool { self.1.load(Ordering::SeqCst) }
}

fn personal() -> Used {
    Used { used: "personal".to_owned(), category: None, to: Vec::new() }
}

fn home() -> Home {
    let home = Home::new();
    file_reading(&home, 1, &june(), None);
    home
}

fn first_charge(home: &Home) -> String {
    home.look(|books| books.ledger().rows(2025)[0].id.as_str().to_owned())
}

fn file(charge: &str) -> Call {
    let on = Sorting { year: 2025, seen: None };
    Call::File { charges: vec![charge.to_owned()], used: personal(), payee: None, offered: false, on }
}

/// Would fail if a filing command left intake's questions and comparisons as they were, or one
/// that stored nothing set them going.
#[test]
fn after_a_filing_the_records_are_looked_at_again() {
    let home = home();
    let intake = open(&home);
    let charge = first_charge(&home);
    intake.shared.changed.store(false, Ordering::SeqCst);
    let refused = intake.call(file("nothing"));
    assert_eq!(refused, filing::refused(Code::NotThere));
    assert!(!intake.shared.changed.load(Ordering::SeqCst));
    let done = intake.call(file(&charge));
    assert!(matches!(done, filing::Done::Stored { .. }), "{done:?}");
    assert!(intake.shared.changed.load(Ordering::SeqCst));
}

/// Would fail if a panic in one command stopped the thread that holds the records.
#[test]
fn a_panic_is_one_refused_step() {
    let home = home();
    let intake = open(&home);
    let done = intake.his_filing(|_| panic!("an invented fault"));
    assert_eq!(done, filing::refused(Code::Fault));
    assert_eq!(intake.his_reading(|_| panic!("an invented fault")), serde_json::json!({ "code": "fault" }));
    let done = intake.call(file(&first_charge(&home)));
    assert!(matches!(done, filing::Done::Stored { .. }), "{done:?}");
}

/// Would fail if a reading command answered another's question.
#[test]
fn every_reading_command_answers() {
    let home = home();
    let intake = open(&home);
    let charge = first_charge(&home);
    let year = 2025;
    let looks = [
        (Look::Year { year }, "you_and_business"),
        (Look::Todo { year }, "also_changed"),
        (Look::Transactions { year }, "offers_always"),
        (Look::Coverage { year }, "list_ends"),
        (Look::Would { charge, used: personal(), year }, "same_shop"),
    ];
    for (look, has) in looks {
        let said = intake.look_up(look).to_string();
        assert!(said.contains(has), "{said}");
    }
    assert_eq!(intake.look_up(Look::Rules {}), serde_json::json!([]));
    assert_eq!(intake.look_up(Look::Answers {}), serde_json::json!([]));
    assert_eq!(intake.look_up(Look::Years {}), serde_json::json!([2025]));
    // The setting is read through the same door, and written by a click like any other.
    let (setting, on) = (|| intake.look_up(Look::Certainty {}), Sorting { year, seen: None });
    assert_eq!(setting(), serde_json::json!({ "at_least": 90, "may_start": false }));
    assert!(matches!(intake.call(Call::SetCertainty { at_least: 99, on }), filing::Done::Stored { .. }));
    assert_eq!(setting(), serde_json::json!({ "at_least": 99, "may_start": false }));
    assert_eq!(intake.look_up(Look::Year { year: 1999 }), serde_json::json!({ "code": "empty_year" }));
}

/// Would fail if a removal or an undo on the Documents screen changed figures without saying so.
#[test]
fn a_removal_and_its_undo_say_what_they_changed() {
    let home = home();
    let intake = open(&home);
    let id = intake.documents()[0].id.clone();
    let before = total(&home);
    let Done::Click { click: Some(click), changed } = intake.remove_document(&id) else { panic!("removes") };
    assert!(changed.iter().any(|c| c.year == 2025 && c.place.kind == "not_filed" && c.after.count == 0), "{changed:?}");
    let Done::Click { changed, .. } = intake.undo(&click) else { panic!("undoes") };
    assert!(changed.iter().any(|c| c.place.kind == "not_filed" && c.before.count == 0), "{changed:?}");
    assert_eq!(total(&home), before);
    let sorted = intake.sorting(filing::Ask::Remove { document: id }, 2025, None);
    assert!(matches!(sorted, Done::Sorting(filing::Done::Stored { .. })), "{sorted:?}");
}

/// Would fail if a file that does not count could not be left out, if the year still waited for it
/// afterwards, if a figure moved, if Documents did not say it was left out, or if its answer could
/// not be taken back; and if a file that counts were left out by the same command without leaving
/// its payments in the totals.
#[test]
fn a_file_that_cannot_be_read_is_left_out_and_comes_back() {
    let home = home();
    let intake = open(&home);
    let locked = b"%PDF- invented, with a password".to_vec();
    let sha256 = super::engine_tests::hash(&locked);
    home.docs.put(&sha256, locked, "locked.pdf", 5).expect("puts");
    home.look(|m| {
        let file = harvest_core::model::File { sha256, name: "locked.pdf", bytes: 31, media_type: "application/pdf", pages: None };
        super::write(m, 0, super::commit, |m, cx| harvest_core::model::refused_change(m, &file, harvest_core::model::Refused::Pdf(harvest_core::pdf::PdfError::Locked), cx)).expect("writes");
    });
    let id = harvest_core::model::ids::DocumentId::of(&sha256).as_str().to_owned();
    let code = |intake: &super::engine::Intake| intake.documents().into_iter().find(|r| r.id == id).map(|r| (r.code, r.replaced)).expect("listed");
    let waits = || home.look(|books| books.ledger().complete(2025).open.iter().any(|o| matches!(o, harvest_core::file::ledger::Open::Document(d) if d.as_str() == id)));
    assert_eq!((code(&intake), waits()), ((Intaken::Locked, false), true));
    let before = total(&home);
    let Done::Click { click: Some(click), changed } = intake.remove_document(&id) else { panic!("leaves it out") };
    assert!(changed.is_empty(), "no figure moves: {changed:?}");
    assert_eq!((code(&intake), waits(), total(&home)), ((Intaken::Out, false), false, before));
    // Taking the answer back brings the question back; and "Count again" does the same.
    clicked(intake.undo(&click));
    assert_eq!((code(&intake), waits()), ((Intaken::Locked, false), true));
    intake.remove_document(&id);
    assert!(matches!(intake.count_again(&id, None), Done::Click { .. }));
    assert_eq!((code(&intake), waits(), total(&home)), ((Intaken::Locked, false), true, before));
    // Left out twice is refused, and so is a file that is not there.
    intake.remove_document(&id);
    assert_eq!(intake.remove_document(&id), Done::Refused { code: Intaken::WrongState });
    assert_eq!(intake.remove_document("nothing"), Done::Refused { code: Intaken::WrongState });
    // The way the page sends it while he sorts the year.
    clicked(intake.count_again(&id, None));
    let sorted = intake.sorting(filing::Ask::Remove { document: id.clone() }, 2025, None);
    assert!(matches!(sorted, Done::Sorting(filing::Done::Stored { .. })), "{sorted:?}");
    assert_eq!((code(&intake), waits()), ((Intaken::Out, false), false));
}

fn clicked(done: Done) -> String {
    let Done::Click { click: Some(click), .. } = done else { panic!("a click to undo: {done:?}") };
    click
}

/// Would fail if a command that could not write left intake filing on, with nothing told him.
#[test]
fn a_command_that_cannot_write_stops_intake_and_says_so() {
    let home = home();
    let intake = open(&home);
    let charge = first_charge(&home);
    rusqlite::Connection::open(home.dir.path().join("records").join("records.harvest"))
        .expect("opens")
        .execute_batch("CREATE TRIGGER t BEFORE INSERT ON journal BEGIN SELECT RAISE(IGNORE); END")
        .expect("set");
    assert_eq!(intake.call(file(&charge)), filing::refused(Code::Io));
    assert_eq!(intake.status().pause, Some(super::Code::Io));
}

/// Would fail if a click or a look during an update read as a fault or as done, or stored anything.
#[test]
fn while_an_update_has_the_records_closed_he_is_told_so() {
    let home = home();
    let charge = first_charge(&home);
    let shut = Arc::new(AtomicBool::new(false));
    let now = Arc::clone(&home.now);
    let desk = Desk::new(Box::new(Closing(home.held.clone(), Arc::clone(&shut))));
    let shared = Shared::new(Arc::clone(&home.docs), desk, Box::new(move || now.load(Ordering::SeqCst)));
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(pages()));
    let records = home.look(|books| books.records().len());
    shut.store(true, Ordering::SeqCst);
    assert_eq!(intake.call(file(&charge)), filing::refused(Code::Updating));
    let updating = serde_json::json!({ "code": "updating" });
    assert_eq!(intake.look_up(Look::Todo { year: 2025 }), updating);
    assert_eq!(intake.look_up(Look::Years {}), updating);
    let refused = [
        intake.undo("x"),
        intake.remove_document("x"),
        intake.count_again("x", None),
        intake.answer("x", "x", super::questions::Reply::One(None)),
    ];
    for done in refused {
        assert!(matches!(done, Done::Refused { code: Intaken::Updating }), "{done:?}");
    }
    assert!(intake.shared.trouble().is_none());
    assert_eq!(home.look(|books| books.records().len()), records);
}

/// Would fail if a click with no year sent moved a year he has begun before he read how, or then
/// gave him no undo.
#[test]
fn with_no_year_sent_a_begun_year_is_still_asked_about() {
    let home = home();
    let intake = open(&home);
    let records = || home.look(|books| books.records().len());
    let asked = |done: Done| {
        let Done::Sorting(filing::Done::Also { changes, seen, .. }) = done else { panic!("asks first: {done:?}") };
        assert!(changes.iter().any(|c| c.year == 2025), "{changes:?}");
        Some(seen)
    };
    let clicked = |done: Done| {
        let Done::Click { click: Some(click), .. } = done else { panic!("a click to undo: {done:?}") };
        click
    };
    let first = intake.documents()[0].id.clone();
    let filing::Done::Stored { click: Some(filed), .. } = intake.call(file(&first_charge(&home))) else { panic!("files") };
    let before = records();
    let seen = asked(intake.undo(&filed));
    assert_eq!(records(), before, "nothing is stored");
    clicked(intake.undo_seen(&filed, seen));
    intake.call(file(&first_charge(&home)));
    let before = records();
    let seen = asked(intake.remove_document(&first));
    assert_eq!(records(), before);
    clicked(intake.remove_document_seen(&first, seen));
    // Another paper of the year, begun; counting the first again changes its figures.
    file_reading(&home, 2, &june(), None);
    assert!(matches!(intake.call(file(&first_charge(&home))), filing::Done::Stored { .. }));
    let before = records();
    let seen = asked(intake.count_again(&first, None));
    assert_eq!(records(), before);
    clicked(intake.count_again_seen(&first, None, None, seen));
}
