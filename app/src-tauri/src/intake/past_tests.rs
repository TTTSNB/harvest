//! W2-workbooks Task 9 (K29), the part of the reader thread: what his workbooks say of payments on
//! a card he said is only personal is asked once nothing is left to read, stored in one click for a
//! year he has not begun, and never twice. Every shop and amount is invented.
use super::{
    book_tests::{document_in, free, stored, workbook, KILN, SHOP},
    common,
    engine::{self, Intake},
    engine_tests::{open_with, put, work},
    fixture::Home,
    questions::Done as Answered,
};
use crate::filing::{self, Ask, BookChoice, Call, Done, HeadingChoice, Look, Meaning, Owns, Used};
use harvest_core::{
    file::ledger::Place,
    model::{self, ids::TransactionId},
};
use super::Code;
use serde_json::Value;
use std::sync::{atomic::{AtomicUsize, Ordering}, Arc};

const NOW: i64 = 1_900_000_000;
const KILN_TEXT: &str = "CEDAR KILN WORKS";

/// Card 1111 in June of 2024 and 2025, only personal: the kiln shop twice in 2025 and once in 2024.
fn statements(home: &Home) {
    home.look(|books| {
        let mut add = |n: u8, year: i32, lines: &[common::Ln]| {
            let reading = common::card("1111", Some((year, 5, 21)), (year, 6, 20), lines);
            let (mut mint, file) = (model::Random, common::file(n, "paper.pdf"));
            let mut cx = model::Context { now: model::lit::Time(NOW), mint: &mut mint };
            let intake = model::Intake { file, reading: &reading, account: model::Account::ByRule, pairs: &[], accepted: None, click: None };
            let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
            books.commit(built).expect("commits");
        };
        let shop = |cents, day, name: &str| common::Ln { description: vec![name.into()], ..common::on(cents, day) };
        add(1, 2024, &[shop(3_500, (2024, 6, 4), KILN_TEXT), shop(1_500, (2024, 6, 12), "PRAIRIE GAS")]);
        add(2, 2025, &[shop(4_000, (2025, 6, 3), KILN_TEXT), shop(4_100, (2025, 6, 20), KILN_TEXT), shop(900, (2025, 6, 10), "PRAIRIE GAS")]);
        let account = books.ledger().rows(2025)[0].account.as_str().to_owned();
        let own = Owns { account, card: None, choice: "personal".to_owned(), name: None };
        let done = filing::change(books, &Ask::Own { accounts: vec![own] }, Some(2025), None, NOW);
        assert!(matches!(done, Done::Stored { .. }), "{done:?}");
    });
}

fn charges(home: &Home, year: i32, text: &str) -> Vec<TransactionId> {
    home.look(|b| b.ledger().rows(year).into_iter().filter(|r| r.texts.iter().any(|t| t == text)).map(|r| r.id.clone()).collect())
}

fn places(home: &Home, id: &TransactionId) -> Vec<Place> {
    home.look(|b| b.ledger().why(id).into_iter().map(|p| p.0).collect())
}

fn records(home: &Home) -> i64 {
    home.look(|b| b.records().len())
}

fn stored_done(done: Done) -> Option<String> {
    match done {
        Done::Stored { click, .. } => click,
        other => panic!("not stored: {other:?}"),
    }
}

/// His word that the workbook is of 2023, and that "Clay" is a new category, Pottery.
fn decide(intake: &Intake, home: &Home, name: &str) {
    let document = home.look(|b| document_in(b, name).as_str().to_owned());
    let books = vec![BookChoice { document, year: Some(2023) }];
    stored_done(intake.call(Call::ChooseBooks { books, last: vec![] }));
    let headings = vec![HeadingChoice { heading: "CLAY".to_owned(), to: Some(Meaning::New("Pottery".to_owned())) }];
    stored_done(intake.call(Call::SetHeadings { headings }));
}

fn start(home: &Home, pages: super::book_tests::Odd) -> Arc<Intake> {
    super::book_tests::start(home, pages)
}

/// The kiln workbook of 2023 read, and the papers: nothing yet said about it.
fn read() -> (Home, Arc<Intake>) {
    let home = Home::new();
    statements(&home);
    let intake = start(&home, free());
    put(&home.inbox(), "costs.xlsx", &workbook(2023, &[KILN], &[]));
    work(&home, &intake);
    assert_eq!(stored(&home, "costs.xlsx"), "past-workbook");
    (home, intake)
}

/// He files a payment of 2025 himself. Not through the intake: that would also be a look at 2025.
fn begin_2025(home: &Home) {
    let gas = charges(home, 2025, "PRAIRIE GAS");
    let used = Used { used: "personal".to_owned(), category: None, to: vec![] };
    let ask = Ask::File { charges: gas.iter().map(|c| c.as_str().to_owned()).collect(), used, payee: None, offered: false };
    stored_done(home.look(|b| filing::change(b, &ask, Some(2025), None, NOW)));
}

/// The page asks for a year with nothing in it: a look, and none of the years with something due.
fn glance(intake: &Intake) {
    assert!(intake.look_up(Look::Year { year: 2023 }).get("code").is_some());
}

/// The lines the page is shown for what his workbooks moved.
fn lines(intake: &Intake, year: i32) -> Vec<Value> {
    let todo = intake.look_up(Look::Todo { year });
    let mut found: Vec<Value> = todo["also_changed"].as_array().expect("a list").iter().filter(|l| l["why"] == "workbook").cloned().collect();
    found.sort_by_key(|l| l["moved"]["year"].as_i64());
    found
}

/// The year and the number of payments a line says.
fn moved(line: &Value) -> (i64, i64) {
    (line["moved"]["year"].as_i64().expect("a year"), line["moved"]["count"].as_i64().expect("a count"))
}

/// Would fail if a year not begun were asked instead of moved, if it were moved without being told,
/// without a click that takes it back, or with one click for both years; if an Undo did not leave the
/// payments personal for good; or if the same state of the records were asked twice.
#[test]
fn a_year_not_begun_is_moved_in_one_click_told_and_not_again_after_an_undo() {
    let (home, intake) = read();
    let (a, b) = (charges(&home, 2024, KILN_TEXT), charges(&home, 2025, KILN_TEXT));
    assert_eq!((a.len(), b.len()), (1, 2));
    decide(&intake, &home, "costs.xlsx");
    assert!(b.iter().chain(&a).all(|c| places(&home, c) == [Place::Personal]), "a workbook moves nothing by itself");
    // The page has not asked for a year yet: he is about to see one, and nothing is moved.
    work(&home, &intake);
    assert!(b.iter().chain(&a).all(|c| places(&home, c) == [Place::Personal]), "no look at any year yet");
    glance(&intake);
    work(&home, &intake);
    for c in a.iter().chain(&b) {
        assert_eq!(places(&home, c), [Place::NotFiled], "under To sort");
    }
    // Told: one line for each year, with the workbook and its own click.
    let told = lines(&intake, 2025);
    assert_eq!(told.iter().map(moved).collect::<Vec<_>>(), [(2024, 1), (2025, 2)]);
    let document = home.look(|b| document_in(b, "costs.xlsx").as_str().to_owned());
    assert!(told.iter().all(|t| t["document"] == document.as_str() && t["code"] == "also_changed" && !t["changes"].as_array().expect("a list").is_empty()), "{told:?}");
    let clicks: Vec<String> = told.iter().map(|t| t["click"].as_str().expect("a click").to_owned()).collect();
    assert_ne!(clicks[0], clicks[1], "one click for each year");
    // The page is never shown the payments themselves, only how many.
    assert!(told.iter().all(|t| t["moved"].get("charges").is_none() && t["moved"].as_object().map(|m| m.len()) == Some(2)), "{told:?}");
    // Not again for one state of the records.
    let rows = records(&home);
    work(&home, &intake);
    assert_eq!(records(&home), rows);
    // Undo: they stay personal for good, whatever happens next; its line is gone, the other stays.
    assert!(matches!(intake.undo(&clicks[1]), Answered::Click { click: Some(_), .. }));
    for c in &b {
        assert_eq!(places(&home, c), [Place::Personal]);
    }
    assert_eq!(places(&home, &a[0]), [Place::NotFiled]);
    work(&home, &intake);
    for c in &b {
        assert_eq!(places(&home, c), [Place::Personal], "after an undo never again");
    }
    assert_eq!(lines(&intake, 2025).iter().map(moved).collect::<Vec<_>>(), [(2024, 1)]);
    let rows = records(&home);
    work(&home, &intake);
    assert_eq!(records(&home), rows);
}

/// Would fail if a year he has begun were moved by the reader, or not asked about in `past`. It
/// holds `begun` alone: 2025 is not a year he has looked at, only the one he filed in.
#[test]
fn a_begun_year_is_left_to_him_and_asked_in_past() {
    let (home, intake) = read();
    begin_2025(&home);
    decide(&intake, &home, "costs.xlsx");
    glance(&intake);
    work(&home, &intake);
    let b = charges(&home, 2025, KILN_TEXT);
    assert!(b.iter().all(|c| places(&home, c) == [Place::Personal]), "nothing is stored of a year he has begun");
    assert_eq!(charges(&home, 2024, KILN_TEXT).iter().map(|c| places(&home, c)).collect::<Vec<_>>(), [[Place::NotFiled]], "another year is moved");
    assert_eq!(lines(&intake, 2025).iter().map(moved).collect::<Vec<_>>(), [(2024, 1)]);
    let past = intake.look_up(Look::Past {});
    assert_eq!(past["again"].as_array().map(Vec::len), Some(1), "{past}");
    assert_eq!((past["again"][0]["year"].clone(), past["reading"].clone()), (2025.into(), 0.into()));
    // He says yes to what he saw: now it is moved, and by his click.
    assert_eq!(past["again"][0], serde_json::json!({ "year": 2025, "count": 2 }), "no figures in the list");
    let ask = &intake.look_up(Look::PastYear { year: 2025 });
    let charges: Vec<String> = ask["charges"].as_array().expect("a list").iter().map(|c| c.as_str().expect("text").to_owned()).collect();
    let seen = ask["seen"].as_str().expect("text").to_owned();
    let stale = intake.call(Call::SayAgain { year: 2025, charges: charges.clone(), ask: true, seen: Some("0000000000000000".to_owned()) });
    assert!(matches!(stale, Done::Also { .. }), "{stale:?}");
    assert!(b.iter().all(|c| places(&home, c) == [Place::Personal]));
    stored_done(intake.call(Call::SayAgain { year: 2025, charges, ask: true, seen: Some(seen) }));
    assert!(b.iter().all(|c| places(&home, c) == [Place::NotFiled]));
    let rows = records(&home);
    work(&home, &intake);
    assert_eq!(records(&home), rows, "asked once");
    assert_eq!(intake.look_up(Look::Past {})["again"], serde_json::json!([]));
}

/// Would fail if a year he has looked at were moved before he was asked, or were moved once he looks
/// at another: it stays asked about. A year he has not looked at is moved.
#[test]
fn a_year_he_has_looked_at_is_asked_and_stays_asked() {
    let (home, intake) = read();
    assert!(intake.look_up(Look::Todo { year: 2024 }).get("year").is_some());
    decide(&intake, &home, "costs.xlsx");
    work(&home, &intake);
    let (a, b) = (charges(&home, 2024, KILN_TEXT), charges(&home, 2025, KILN_TEXT));
    assert!(a.iter().all(|c| places(&home, c) == [Place::Personal]), "a year he looks at waits for him");
    assert!(b.iter().all(|c| places(&home, c) == [Place::NotFiled]), "one he has not looked at is moved");
    assert_eq!(intake.look_up(Look::Past {})["again"][0]["year"], 2024);
    // He looks at another year, and at one with nothing in it: 2024 is still asked about.
    glance(&intake);
    assert!(intake.look_up(Look::Todo { year: 2025 }).get("year").is_some());
    work(&home, &intake);
    assert!(a.iter().all(|c| places(&home, c) == [Place::Personal]), "also after he looks elsewhere");
    assert_eq!(intake.look_up(Look::Past {})["again"][0]["year"], 2024);
}

/// Would fail if the reader asked about payments while a workbook still waited to be read, or the
/// status did not say that they are being read.
#[test]
fn nothing_is_moved_while_a_workbook_waits_and_the_status_says_they_are_read() {
    let (home, intake) = read();
    decide(&intake, &home, "costs.xlsx");
    // Two more workbooks, stored and not read.
    put(&home.inbox(), "older.xlsx", &workbook(2022, &[SHOP], &[]));
    put(&home.inbox(), "oldest.xlsx", &workbook(2021, &[SHOP], &[]));
    for _ in 0..4 {
        home.pass(10);
        intake.turn_inbox();
    }
    assert_eq!((stored(&home, "older.xlsx"), stored(&home, "oldest.xlsx")), ("waiting".to_owned(), "waiting".to_owned()));
    glance(&intake);
    let a = charges(&home, 2024, KILN_TEXT);
    assert_eq!(intake.status().workbooks, 0, "not yet looked at");
    // One turn reads one: one waits, and nothing has been moved.
    assert!(intake.turn_reader());
    assert_eq!(intake.status().workbooks, 1);
    // What he says to a question about them waits too: they are not all read.
    let ask = Call::SayAgain { year: 2025, charges: vec![], ask: false, seen: None };
    assert!(matches!(intake.call(ask), Done::Refused { code: filing::Code::ReadingBooks, .. }));
    assert_eq!(intake.look_up(Look::Past {})["reading"], 1);
    assert_eq!(places(&home, &a[0]), [Place::Personal]);
    assert!(intake.turn_reader());
    assert_eq!(places(&home, &a[0]), [Place::Personal]);
    for _ in 0..50 {
        if !intake.turn_reader() {
            break;
        }
    }
    assert_eq!(intake.status().workbooks, 0);
    assert_eq!(places(&home, &a[0]), [Place::NotFiled], "once every workbook is read");
}

/// Would fail if a workbook whose sealed copy is gone kept the others' labels from being asked.
#[test]
fn a_workbook_that_failed_in_this_run_does_not_hold_the_others_back() {
    let (mut home, intake) = read();
    put(&home.inbox(), "lost.xlsx", &workbook(2022, &[SHOP], &[]));
    work(&home, &intake);
    decide(&intake, &home, "costs.xlsx");
    drop(intake);
    // Every sealed copy is gone when the records open again; only the first workbook's is put back.
    for path in super::book_tests::sealed(&home) {
        std::fs::remove_file(path).expect("removes");
    }
    home.restart();
    super::book_tests::put_back(&home, "costs.xlsx", &workbook(2023, &[KILN], &[]));
    let a = charges(&home, 2024, KILN_TEXT);
    assert_eq!(places(&home, &a[0]), [Place::Personal]);
    let intake = start(&home, free());
    glance(&intake);
    work(&home, &intake);
    assert_eq!(intake.status().workbooks, 0, "nothing is left to read");
    assert_eq!(places(&home, &a[0]), [Place::NotFiled], "the readable workbook taught, and the other has failed");
}

/// Would fail if a commit that was refused left the payments moved, set no trouble, or were never
/// tried again once the disk had room; or if one the records refused were tried again and again.
#[test]
fn a_commit_that_fails_moves_nothing_and_is_tried_again_only_where_it_may_pass() {
    static FAIL: AtomicUsize = AtomicUsize::new(0);
    let home = Home::new();
    statements(&home);
    let mut shared = home.shared();
    shared.commit = |m, b| match FAIL.load(Ordering::SeqCst) {
        0 => super::commit(m, b),
        1 => {
            let e = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
            Err(model::WriteError::Journal(e.into()))
        }
        2 => Err(model::WriteError::Rejected(vec![])),
        _ => Err(model::WriteError::Broken),
    };
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(free()));
    put(&home.inbox(), "costs.xlsx", &workbook(2023, &[KILN], &[]));
    work(&home, &intake);
    decide(&intake, &home, "costs.xlsx");
    let a = charges(&home, 2024, KILN_TEXT);
    glance(&intake);
    // A full disk: nothing is moved, he is told why work stops, and it goes on when there is room.
    FAIL.store(1, Ordering::SeqCst);
    work(&home, &intake);
    assert_eq!(places(&home, &a[0]), [Place::Personal]);
    assert_eq!(intake.status().pause, Some(Code::DiskFull));
    FAIL.store(0, Ordering::SeqCst);
    home.pass(61);
    work(&home, &intake);
    assert_eq!(places(&home, &a[0]), [Place::NotFiled], "tried again once there was room");
    assert_eq!(intake.status().pause, None);
    // The same state of the records is not asked again when it passes by the second, and no trouble is made.
    assert!(!intake.past_step());
    intake.shared.due_again.store(true, Ordering::SeqCst);
    assert!(!intake.past_step(), "nothing has changed since it was last asked");
}

#[test]
fn a_refused_commit_is_not_asked_again_and_one_that_broke_stops_work() {
    static FAIL: AtomicUsize = AtomicUsize::new(0);
    let home = Home::new();
    statements(&home);
    let mut shared = home.shared();
    shared.commit = |m, b| if FAIL.load(Ordering::SeqCst) == 0 { super::commit(m, b) } else if FAIL.load(Ordering::SeqCst) == 2 { Err(model::WriteError::Rejected(vec![])) } else { Err(model::WriteError::Broken) };
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(free()));
    put(&home.inbox(), "costs.xlsx", &workbook(2023, &[KILN], &[]));
    work(&home, &intake);
    decide(&intake, &home, "costs.xlsx");
    let a = charges(&home, 2024, KILN_TEXT);
    glance(&intake);
    FAIL.store(2, Ordering::SeqCst);
    work(&home, &intake);
    assert_eq!((places(&home, &a[0]), intake.status().pause), ([Place::Personal].to_vec(), None), "refused by the records: no fault of the disk");
    FAIL.store(0, Ordering::SeqCst);
    intake.shared.due_again.store(true, Ordering::SeqCst);
    assert!(!intake.past_step(), "it is not asked again before something changes");
    // Something changes, and the commit breaks: the records can no longer be written.
    FAIL.store(3, Ordering::SeqCst);
    let gas = charges(&home, 2024, "PRAIRIE GAS");
    let used = Used { used: "personal".to_owned(), category: None, to: vec![] };
    stored_done(intake.call(Call::File { charges: vec![gas[0].as_str().to_owned()], used, payee: None, offered: false, on: filing::Sorting { year: 2024, seen: None } }));
    work(&home, &intake);
    assert_eq!(intake.status().pause, Some(Code::Io));
    assert_eq!(places(&home, &a[0]), [Place::Personal]);
}

/// Would fail if the reader moved several years in one job: his click would wait for all of them.
#[test]
fn each_year_the_reader_moves_is_a_turn_of_its_own() {
    let (home, intake) = read();
    decide(&intake, &home, "costs.xlsx");
    glance(&intake);
    let told = |intake: &Intake| intake.told().iter().filter(|t| t.why == filing::Cause::Workbook).count();
    assert!(intake.past_step(), "the first year");
    assert_eq!(told(&intake), 1);
    assert!(intake.past_step(), "the next");
    assert_eq!(told(&intake), 2);
    assert!(!intake.past_step(), "and then nothing");
    assert_eq!(told(&intake), 2);
}
