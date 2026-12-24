//! W3 task 2: what the page keeps over a restart (A9).
use super::{
    common,
    engine::{self, Intake},
    engine_tests::open_with,
    fixture::Home,
    questions::{Done, Known, Reply},
    Code, PAGE_LIMIT,
};
use crate::filing::{self, Call, Look, Owns, Sorting, Cause};
use crate::intake_commands::Or;
use harvest_core::model;
use std::{fs, path::PathBuf, sync::{atomic::Ordering, Arc}, time::Duration};

fn open(home: &Home) -> Arc<Intake> {
    let pages = super::read::Pdfium::load(std::path::Path::new("no library: no file is read here"));
    open_with(home, home.shared(), engine::on_disk(), Box::new(pages))
}
fn file(home: &Home) -> PathBuf { home.dir.path().join("records").join("page.sealed") }

/// What `kept.ts` writes, as section 9 says; 6b proves that it writes exactly this.
const KEPT: &str = include_str!("../../../src/contract/kept.json");

/// Keeps the text and waits until it is on disk.
#[track_caller]
fn keep(intake: &Intake, text: &str) {
    assert_eq!(intake.remember_page(text), Ok(()));
    assert!(intake.shared.page.drain(Duration::from_secs(10)), "not written");
}
/// What `remembered` answers the page.
fn answer(intake: &Intake) -> serde_json::Value {
    serde_json::to_value(Or::from(intake.remembered_page())).expect("plain")
}
fn found(intake: &Intake) -> Option<String> { intake.remembered_page().expect("read") }

#[test]
fn what_was_remembered_comes_back() {
    let mut home = Home::new();
    let intake = open(&home);
    assert_eq!(answer(&intake), serde_json::Value::Null, "nothing was kept yet");
    keep(&intake, KEPT);
    let sealed = fs::read(file(&home)).expect("a file of its own");
    for typed in ["Invented Person", "half a reas", "Supplies", "12.50", "urn:harvest"] {
        assert!(!sealed.windows(typed.len()).any(|w| w == typed.as_bytes()), "{typed} is readable");
    }
    drop(intake);
    home.restart();
    assert_eq!(found(&open(&home)).as_deref(), Some(KEPT));
    let shape: serde_json::Value = serde_json::from_str(KEPT).expect("JSON");
    assert_eq!(shape["version"], 1);
}

#[test]
fn one_byte_more_than_256_kb_is_refused_and_the_text_before_stands() {
    let home = Home::new();
    let intake = open(&home);
    let most = "é".repeat(PAGE_LIMIT / 2);
    keep(&intake, &most);
    assert_eq!(intake.remember_page(&format!("{most}x")), Err(Code::TooBig));
    assert_eq!(found(&intake), Some(most));
}

#[test]
fn a_damaged_file_gives_none_and_the_next_text_mends_it() {
    let home = Home::new();
    let intake = open(&home);
    keep(&intake, KEPT);
    let good = fs::read(file(&home)).expect("reads");
    for bad in [&b"not sealed"[..], &good[..good.len() - 1], &[]] {
        fs::write(file(&home), bad).expect("writes");
        assert_eq!(answer(&intake), serde_json::Value::Null, "{} bytes", bad.len());
    }
    keep(&intake, "{}");
    assert_eq!(found(&intake).as_deref(), Some("{}"));
}

/// Would fail if a file that is whole and cannot be read were taken for none, and so written over.
#[test]
fn a_read_that_fails_is_said_and_the_old_text_is_there_afterwards() {
    let home = Home::new();
    let intake = open(&home);
    keep(&intake, KEPT);
    let aside = file(&home).with_extension("aside");
    fs::rename(file(&home), &aside).expect("moves");
    fs::create_dir(file(&home)).expect("in the way");
    assert_eq!(answer(&intake), serde_json::json!({ "code": "io" }));
    fs::remove_dir(file(&home)).expect("removes");
    fs::rename(&aside, file(&home)).expect("moves back");
    assert_eq!(found(&intake).as_deref(), Some(KEPT));
}

#[test]
fn a_write_that_fails_keeps_the_text_and_is_no_trouble_state() {
    let home = Home::new();
    let intake = open(&home);
    fs::create_dir(file(&home)).expect("in the way");
    assert_eq!(intake.remember_page(KEPT), Ok(()));
    assert!(!intake.shared.page.drain(Duration::from_millis(100)));
    assert_eq!(found(&intake).as_deref(), Some(KEPT), "from the box");
    assert_eq!(intake.shared.trouble(), None);
    fs::remove_dir(file(&home)).expect("removes");
    assert!(intake.shared.page.drain(Duration::from_secs(10)));
    let left: Vec<String> = fs::read_dir(home.dir.path().join("records"))
        .expect("lists")
        .map(|e| e.expect("an entry").file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".new"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn the_later_of_two_texts_is_the_one_that_stands() {
    let home = Home::new();
    let intake = open(&home);
    for c in 'a'..='h' {
        assert_eq!(intake.remember_page(&c.to_string().repeat(100_000)), Ok(()));
    }
    assert_eq!(intake.remember_page("the later"), Ok(()));
    assert_eq!(found(&intake).as_deref(), Some("the later"), "from the box, before it is written");
    intake.write_out();
    drop(intake);
    assert_eq!(found(&open(&home)).as_deref(), Some("the later"));
}

/// Would fail if closing left the text in the box, or wrote after the folder was given up.
#[test]
fn closing_writes_the_box_out_and_nothing_is_written_after() {
    let home = Home::new();
    let intake = open(&home);
    assert_eq!(intake.remember_page(KEPT), Ok(()));
    intake.close();
    let written = fs::read(file(&home)).expect("on disk when close returns");
    assert_eq!(intake.remember_page("typed too late"), Ok(()));
    assert!(!intake.shared.page.drain(Duration::from_secs(10)));
    assert_eq!(fs::read(file(&home)).expect("reads"), written);
}

#[test]
fn an_unfinished_text_of_an_earlier_run_is_removed_at_start() {
    let mut home = Home::new();
    let left = home.dir.path().join("records").join(format!("page.{}.new", "0".repeat(24)));
    fs::write(&left, b"half").expect("writes");
    home.restart();
    assert!(!left.exists());
}

// ---- what moved without a click of his (A8) ----

/// Two statements of a card that prints no ending, one filed apart, so that they are asked about;
/// with `personal` he has said both cards are only his own, which files their payments by itself.
fn twins(home: &Home, intake: &Arc<Intake>, personal: bool) -> Vec<String> {
    let rows = [common::on(1_250, (2025, 6, 2)), common::on(700, (2025, 6, 9)), common::on(3_015, (2025, 6, 12))];
    for (n, name, from, to) in [(1, "earlier.pdf", (2025, 5, 21), (2025, 6, 20)), (2, "later.pdf", (2025, 5, 25), (2025, 6, 24))] {
        let reading = common::card_as(common::CARD, None, Some(from), to, &rows);
        home.look(|m| {
            let filing = model::Intake { file: common::file(n, name), reading: &reading, account: model::Account::New, pairs: &[], accepted: None, click: None };
            super::write(m, 0, super::commit, |m, cx| model::statement_change(m, &filing, cx)).expect("files");
        });
        super::locked(&intake.questions.readings).insert([n; 32], Known::of(name, 1_000, reading));
    }
    let accounts: Vec<String> = home.look(|m| m.account_names().expect("reads").into_iter().map(|(a, _)| a.as_str().to_owned()).collect());
    assert_eq!(accounts.len(), 2);
    if personal {
        let owns = accounts.iter().map(|a| Owns { account: a.clone(), card: None, choice: "personal".to_owned(), name: None }).collect();
        let done = intake.call(Call::Own { accounts: owns, on: Sorting { year: 2025, seen: None } });
        assert!(matches!(done, filing::Done::Stored { .. }), "{done:?}");
    }
    compare(intake);
    accounts
}
fn compare(intake: &Intake) {
    intake.questions.compare.store(true, Ordering::SeqCst);
    while intake.compare_step() {}
}

#[test]
fn two_accounts_asked_about_are_named_with_what_that_moved() {
    let home = Home::new();
    let intake = open(&home);
    let accounts = twins(&home, &intake, true);
    let told = intake.told();
    let [line] = told.as_slice() else { panic!("one line: {told:?}") };
    assert_eq!((line.why, &line.document, &line.click), (Cause::Account, &None, &None));
    let because = line.because.as_ref().expect("says why");
    let mut named = [because.account.clone(), because.other.clone()];
    named.sort();
    let mut both = accounts.clone();
    both.sort();
    assert_eq!((named.to_vec(), because.count), (both, 6));
    assert!(line.changes.iter().any(|c| c.year == 2025 && c.place.kind == "personal"), "{:?}", line.changes);
    let shown = intake.look_up(Look::Todo { year: 2025 });
    assert_eq!(shown["also_changed"][0]["why"], "account");
    assert!(shown["also_changed"][0].get("document").is_none());
    // Compared again, the question is the same one: it is not told twice, and nothing is stored.
    let records = home.look(|m| m.records().len());
    compare(&intake);
    assert_eq!(intake.told(), told);
    assert_eq!(home.look(|m| m.records().len()), records);
    // Once he has answered, the line has nothing left to ask.
    let question = intake.questions().into_iter().find(|q| q.code == Code::SameAccount).expect("asked");
    let done = intake.answer(&question.id, &question.ask, Reply::Same(false));
    assert!(matches!(done, Done::Click { .. }), "{done:?}");
    compare(&intake);
    assert!(intake.told().is_empty(), "{:?}", intake.told());
}

#[test]
fn a_question_that_moves_no_figure_tells_nothing() {
    let home = Home::new();
    let intake = open(&home);
    twins(&home, &intake, false);
    assert!(intake.questions().iter().any(|q| q.code == Code::SameAccount));
    assert!(intake.told().is_empty(), "{:?}", intake.told());
}
