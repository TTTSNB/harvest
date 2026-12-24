//! W1-exports Part C: exports are read and filed, what he is asked about them, and two accounts
//! that look like one. Every value is invented.
use super::{
    engine::{self, Intake},
    common,
    engine_tests::{engine as pdf_engine, filed, open, open_with, put, states, total, work},
    fixture::Home,
    questions::Known,
    Code,
};
use super::settings::Noted;
use crate::filing;
use harvest_core::model::{self, ids::{AccountId, DocumentId}};
use std::sync::{atomic::{AtomicBool, AtomicI64, Ordering}, Arc};

/// (month, day, cents he spent, status, id)
pub(super) type Row = (u8, u8, i64, &'static str, &'static str);

pub(super) fn plain(cents: i64) -> String {
    format!("{}{}.{:02}", if cents < 0 { "-" } else { "" }, cents.abs() / 100, cents.abs() % 100)
}

/// A running export of 2025: it proves itself by its balance.
pub(super) fn running(rows: &[Row]) -> Vec<u8> {
    let mut held = 900_000;
    let mut text = "Date,Time,TimeZone,Name,Type,Status,Currency,Amount,Balance,Transaction ID\n".to_owned();
    for (m, d, cents, status, id) in rows {
        held -= cents;
        text += &format!("{m:02}/{d:02}/2025,09:00:00,PST,Invented Shop,General Payment,{status},USD,{},{},{id}\n", plain(-cents), plain(held));
    }
    text.into_bytes()
}

/// (month, day, cents he spent, who)
pub(super) type Listed = (u8, u8, i64, &'static str);

/// A card's own list, which proves nothing by itself.
pub(super) fn card_list(rows: &[Listed]) -> Vec<u8> {
    let mut text = "Transaction Date,Post Date,Description,Category,Type,Amount,Memo\n".to_owned();
    for (m, d, cents, who) in rows {
        text += &format!("{m:02}/{d:02}/2025,{m:02}/{d:02}/2025,{who},Shopping,Sale,{},\n", plain(-cents));
    }
    text.into_bytes()
}

pub(super) fn codes(intake: &Intake) -> Vec<(String, Code)> {
    let mut out: Vec<(String, Code)> = intake.documents().into_iter().map(|r| (r.name, r.code)).collect();
    out.sort_by(|a, b| a.0.cmp(&b.0));
    out
}

pub(super) fn drop_in(home: &Home, intake: &Arc<Intake>, files: &[(&str, &[u8])]) {
    for (name, bytes) in files {
        put(&home.inbox(), name, bytes);
    }
    work(home, intake);
}

const APP: [Row; 2] = [(3, 1, 700, "Completed", "A1"), (3, 5, 4_000, "Completed", "A2")];

#[test]
fn known_exports_are_read_and_a_table_that_is_not_known_says_so() {
    let home = Home::new();
    let intake = open(&home);
    let semicolons = String::from_utf8(running(&APP)).expect("text").replace(',', ";");
    let cut = running(&APP);
    drop_in(&home, &intake, &[
        ("app.csv", &running(&APP)),
        ("budget.csv", b"Item,Cost\nNails,4.00\n"),
        ("saved.csv", semicolons.as_bytes()),
        ("cut.csv", &cut[..cut.len() - 20]),
        ("list.csv", &card_list(&[(3, 2, 1_200, "RIVER HARDWARE")])),
        ("note.txt", b"a note"),
    ]);
    let found = codes(&intake);
    let expected = [
        ("app.csv", Code::Filed), ("budget.csv", Code::Export), ("cut.csv", Code::CutShort),
        ("list.csv", Code::NotProven), ("note.txt", Code::Later), ("saved.csv", Code::Resaved),
    ];
    assert_eq!(found, expected.map(|(n, c)| (n.to_owned(), c)), "{:?}", states(&home));
    assert_eq!((filed(&home), total(&home)), (1, 4_700));
    let status = intake.status();
    assert_eq!((status.to_read, status.questions), (0, 1), "{status:?}");
}

#[test]
fn an_export_stored_earlier_is_read_at_the_next_start() {
    let mut home = Home::new();
    let intake = open(&home);
    put(&home.inbox(), "app.csv", &running(&APP));
    for _ in 0..3 {
        home.pass(10);
        intake.turn_inbox();
    }
    assert_eq!((states(&home).len(), filed(&home)), (1, 0), "stored and not yet read");
    drop(intake);
    home.restart();
    let intake = open(&home);
    while intake.turn_reader() {}
    assert_eq!(codes(&intake), [("app.csv".to_owned(), Code::Filed)]);
}

/// The time to store and read a season of exports, printed and not judged.
#[test]
#[ignore = "release only: a report"]
fn forty_exports_are_taken_in() {
    use harvest_synth::table::{make_table, TablePlan, TableShape};
    let home = Home::new();
    let intake = open(&home);
    for n in 0..40 {
        let made = make_table(&TablePlan { shape: TableShape::AppRunning(10), seed: n, lines: 200, traits: vec![], flaws: vec![] });
        put(&home.inbox(), &format!("export {n}.csv"), &made.csv);
    }
    let began = std::time::Instant::now();
    work(&home, &intake);
    println!("40 exports of 200 rows: {:?}, {} filed", began.elapsed(), filed(&home));
    assert!(filed(&home) > 0);
}

// ---- which account, and whether a list is complete ----

use super::questions::{Done, FileReply, Question, Reply};

pub(super) fn one_question(intake: &Intake, code: Code) -> Question {
    let mut all = intake.questions();
    assert_eq!(all.iter().map(|q| q.code).collect::<Vec<_>>(), [code]);
    all.remove(0)
}

/// Every file of the question ticked, with his word where it is asked.
pub(super) fn reply(q: &Question, account: Option<&str>, count: bool) -> Reply {
    let files = q.batch.iter().flatten()
        .map(|f| FileReply { id: f.id.clone(), ask: f.ask.clone(), count: f.complete.as_ref().map(|_| count) })
        .collect();
    Reply::Files { account: account.map(str::to_owned), files }
}

pub(super) fn click(done: Done) -> String {
    match done {
        Done::Click { click: Some(click), .. } => click,
        other => panic!("expected a click, got {other:?}"),
    }
}

pub(super) fn accounts_in(intake: &Intake) -> std::collections::BTreeSet<String> {
    intake.documents().into_iter().filter_map(|r| r.account).collect()
}

fn june() -> Vec<u8> {
    card_list(&[(6, 2, 1_200, "RIVER HARDWARE"), (6, 9, -500, "RIVER HARDWARE"), (6, 20, 4_050, "PRAIRIE GAS")])
}

fn month(m: u8) -> (String, Vec<u8>) {
    let cents = i64::from(m) * 100;
    (format!("list-{m:02}.csv"), card_list(&[(m, 3, cents, "COPPER MARKET"), (m, 17, cents + 1, "PRAIRIE GAS")]))
}

#[test]
fn a_list_is_counted_only_on_his_word_about_both_ends() {
    let home = Home::new();
    let intake = open(&home);
    drop_in(&home, &intake, &[("june.csv", &june())]);
    let q = one_question(&intake, Code::NotProven);
    assert_eq!((q.accounts.as_ref(), q.files), (None, 1));
    let shown = q.batch.as_ref().expect("its files")[0].complete.clone().expect("figures");
    assert_eq!((shown.rows, shown.out.as_str(), shown.into.as_str()), (3, "52.50", "5.00"));
    assert_eq!((shown.first.date.as_str(), shown.first.text.as_str(), shown.first.amount.as_str()), ("2025-06-02", "RIVER HARDWARE", "12.00"));
    assert_eq!((shown.last.date.as_str(), shown.last.amount.as_str()), ("2025-06-20", "40.50"));
    assert_eq!(total(&home), 0, "nothing is counted before his word");
    // A word on other figures is no word.
    let mut stale = reply(&q, None, true);
    if let Reply::Files { files, .. } = &mut stale { files[0].ask = "0000000000000000".to_owned(); }
    assert!(matches!(intake.answer(&q.id, &q.ask, stale), Done::Changed { .. }));
    assert_eq!(filed(&home), 0);
    // "No" leaves it out, and can be undone.
    let no = click(intake.answer(&q.id, &q.ask, reply(&q, None, false)));
    work(&home, &intake);
    assert_eq!((codes(&intake)[0].1, intake.questions().len()), (Code::Out, 0));
    click(intake.undo(&no));
    work(&home, &intake);
    let q = one_question(&intake, Code::NotProven);
    let yes = click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    assert_eq!((filed(&home), total(&home), intake.questions().len()), (1, 4_750, 0));
    click(intake.undo(&yes));
    assert_eq!((filed(&home), total(&home)), (0, 0));
}

#[test]
fn five_lists_of_one_layout_are_one_question_one_click_and_one_undo() {
    let home = Home::new();
    let intake = open(&home);
    drop_in(&home, &intake, &[("june.csv", &june())]);
    let q = one_question(&intake, Code::NotProven);
    click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    let before = total(&home);
    let months: Vec<(String, Vec<u8>)> = (7..12).map(month).collect();
    drop_in(&home, &intake, &months.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect::<Vec<_>>());
    let q = one_question(&intake, Code::WhichAccount);
    let account = accounts_in(&intake).into_iter().next().expect("one");
    // Nothing is chosen for him, though there is one account only.
    assert_eq!(q.files, 5);
    assert!(q.batch.iter().flatten().all(|f| f.complete.as_ref().is_some_and(|c| c.rows == 2)), "{q:?}");
    // One left unticked waits.
    let mut four = reply(&q, Some(&account), true);
    if let Reply::Files { files, .. } = &mut four { files.pop(); }
    let done = click(intake.answer(&q.id, &q.ask, four));
    assert_eq!(filed(&home), 5);
    work(&home, &intake);
    assert_eq!(one_question(&intake, Code::WhichAccount).files, 1);
    click(intake.undo(&done));
    assert_eq!((filed(&home), total(&home)), (1, before));
}

#[test]
fn a_new_account_for_several_files_is_one_account() {
    let home = Home::new();
    let intake = open(&home);
    drop_in(&home, &intake, &[("june.csv", &june())]);
    let q = one_question(&intake, Code::NotProven);
    click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    let months: Vec<(String, Vec<u8>)> = (7..10).map(month).collect();
    drop_in(&home, &intake, &months.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect::<Vec<_>>());
    let q = one_question(&intake, Code::WhichAccount);
    click(intake.answer(&q.id, &q.ask, reply(&q, Some("new"), true)));
    assert_eq!((filed(&home), accounts_in(&intake).len()), (4, 2));
}

// ---- two accounts that look like one ----

/// One account's rows downloaded two ways, a card's list and a bank's: it stands twice.
fn twice(home: &Home, intake: &Arc<Intake>) {
    drop_in(home, intake, &[("june.csv", &june())]);
    let q = one_question(intake, Code::NotProven);
    click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    let again = "Transaction Date,Transaction Description,Amount\n2025-06-02,RIVER HARDWARE,- $12.00\n2025-06-09,RIVER HARDWARE,+ $5.00\n2025-06-20,PRAIRIE GAS,- $40.50\n2025-06-25,COPPER MARKET,- $3.00\n";
    drop_in(home, intake, &[("june again.csv", again.as_bytes())]);
    let q = one_question(intake, Code::NotProven);
    click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    work(home, intake);
}

#[test]
fn two_accounts_that_look_like_one_are_asked_about_and_yes_counts_once() {
    let home = Home::new();
    let intake = open(&home);
    twice(&home, &intake);
    assert_eq!((accounts_in(&intake).len(), total(&home)), (2, 4_750 + 5_050));
    let q = one_question(&intake, Code::SameAccount);
    let shown = q.twin.as_deref().expect("shown");
    assert_eq!((shown.files.clone(), shown.same, shown.rows, shown.examples.len()), (vec!["june again.csv".to_owned()], 3, 3, 3));
    assert_ne!(shown.from.id, shown.to.id);
    assert_eq!(intake.status().questions, 1);
    assert!(matches!(intake.answer(&q.id, "0000000000000000", Reply::Same(true)), Done::Changed { .. }));
    let yes = click(intake.answer(&q.id, &q.ask, Reply::Same(true)));
    work(&home, &intake);
    assert_eq!((accounts_in(&intake).len(), total(&home), intake.questions().len()), (1, 5_050, 0));
    click(intake.undo(&yes));
    work(&home, &intake);
    assert_eq!((accounts_in(&intake).len(), total(&home)), (2, 4_750 + 5_050), "as before the yes");
    one_question(&intake, Code::SameAccount);
}

#[test]
fn no_is_kept_and_the_question_blocks_nothing() {
    let mut home = Home::new();
    let intake = open(&home);
    twice(&home, &intake);
    // With the question open, filing works and both papers are in.
    let (name, bytes) = month(11);
    drop_in(&home, &intake, &[(&name, &bytes)]);
    assert_eq!(intake.questions().iter().map(|q| q.code).collect::<Vec<_>>(), [Code::WhichAccount, Code::SameAccount]);
    let q = intake.questions().pop().expect("the pair");
    let no = click(intake.answer(&q.id, &q.ask, Reply::Same(false)));
    work(&home, &intake);
    assert!(intake.questions().iter().all(|q| q.code != Code::SameAccount));
    assert_eq!(filed(&home), 2);
    drop(intake);
    home.restart();
    let intake = open(&home);
    work(&home, &intake);
    assert!(intake.questions().iter().all(|q| q.code != Code::SameAccount), "the no is in the records");
    click(intake.undo(&no));
    work(&home, &intake);
    assert!(intake.questions().iter().any(|q| q.code == Code::SameAccount));
}

// ---- his answer outlasts a restart ----

#[test]
fn the_account_he_chose_and_his_yes_survive_a_restart() {
    static FULL: AtomicBool = AtomicBool::new(false);
    let mut home = Home::new();
    let mut shared = home.shared();
    shared.commit = |m, b| {
        if !FULL.load(Ordering::SeqCst) { return super::commit(m, b); }
        let e = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
        Err(model::WriteError::Journal(e.into()))
    };
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(pdf_engine()));
    drop_in(&home, &intake, &[("june.csv", &june())]);
    let q = one_question(&intake, Code::NotProven);
    // He says yes, and nothing can be written.
    FULL.store(true, Ordering::SeqCst);
    assert_eq!(intake.answer(&q.id, &q.ask, reply(&q, None, true)), Done::Refused { code: Code::DiskFull });
    drop(intake);
    home.restart();
    let intake = open(&home);
    work(&home, &intake);
    // His yes is still there: the file needs no question, and the next round files it.
    let left = intake.questions();
    assert!(left.is_empty(), "asked again: {left:?}");
    work(&home, &intake);
    assert_eq!(codes(&intake), [("june.csv".to_owned(), Code::Filed)]);
    assert!(super::locked(&intake.shared.seen).said.is_empty(), "nothing is kept of a filed document");
}

/// Commits until `left` comes to nothing, then the disk is full until it is armed again.
macro_rules! fills_up {
    ($home:ident, $left:ident) => {{
        let mut shared = $home.shared();
        shared.commit = |m, b| {
            if $left.fetch_sub(1, Ordering::SeqCst) != 0 { return super::commit(m, b); }
            $left.store(0, Ordering::SeqCst);
            let e = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
            Err(model::WriteError::Journal(e.into()))
        };
        open_with(&$home, shared, engine::on_disk(), Box::new(pdf_engine()))
    }};
}

/// June on its account, and three more months that ask which account.
fn three_more(home: &Home, intake: &Arc<Intake>) -> Question {
    drop_in(home, intake, &[("june.csv", &june())]);
    let q = one_question(intake, Code::NotProven);
    click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    let months: Vec<(String, Vec<u8>)> = (7..10).map(month).collect();
    drop_in(home, intake, &months.iter().map(|(n, b)| (n.as_str(), b.as_slice())).collect::<Vec<_>>());
    one_question(intake, Code::WhichAccount)
}

/// Rounds until what was noted is filed; the page asks for the questions between them.
fn settle(home: &Home, intake: &Intake) {
    for _ in 0..4 {
        work(home, intake);
        intake.questions();
    }
}

#[test]
fn a_new_account_for_several_files_is_one_account_after_a_stop() {
    static LEFT: AtomicI64 = AtomicI64::new(i64::MAX);
    let mut home = Home::new();
    let intake = fills_up!(home, LEFT);
    let q = three_more(&home, &intake);
    LEFT.store(0, Ordering::SeqCst);
    assert_eq!(intake.answer(&q.id, &q.ask, reply(&q, Some("new"), true)), Done::Refused { code: Code::DiskFull });
    drop(intake);
    home.restart();
    let intake = open(&home);
    settle(&home, &intake);
    assert_eq!((filed(&home), accounts_in(&intake).len()), (4, 2));
    assert!(super::locked(&intake.shared.seen).said.is_empty());
}

#[test]
fn a_click_that_fails_halfway_says_so_and_forgets_only_what_is_in() {
    static LEFT: AtomicI64 = AtomicI64::new(i64::MAX);
    let mut home = Home::new();
    let intake = fills_up!(home, LEFT);
    let q = three_more(&home, &intake);
    // One file goes in, and nothing after it.
    LEFT.store(1, Ordering::SeqCst);
    let done = intake.answer(&q.id, &q.ask, reply(&q, Some("new"), true));
    let Done::Partly { click: first, code } = done else { panic!("{done:?}") };
    assert_eq!((code, filed(&home), super::locked(&intake.shared.seen).said.len()), (Code::DiskFull, 2, 2));
    assert!(!first.is_empty());
    drop(intake);
    home.restart();
    let intake = open(&home);
    settle(&home, &intake);
    assert_eq!((filed(&home), accounts_in(&intake).len()), (4, 2), "the others went to the account that was made");
}

#[test]
fn files_that_wait_for_a_file_that_is_then_left_out_are_asked_again() {
    static LEFT: AtomicI64 = AtomicI64::new(i64::MAX);
    let mut home = Home::new();
    let intake = fills_up!(home, LEFT);
    let q = three_more(&home, &intake);
    let first = DocumentId::parse(&q.batch.as_ref().expect("its files")[0].id).expect("a document");
    LEFT.store(0, Ordering::SeqCst);
    assert_eq!(intake.answer(&q.id, &q.ask, reply(&q, Some("new"), true)), Done::Refused { code: Code::DiskFull });
    drop(intake);
    home.restart();
    // Left out where its note is not dropped, as after a stop between the two.
    home.look(|m| {
        super::write(m, 0, super::commit, |m, cx| model::leave_out_change(m, &first, cx).map(Some)).expect("writes");
    });
    let intake = open(&home);
    settle(&home, &intake);
    assert_eq!(one_question(&intake, Code::WhichAccount).files, 2);
    assert_eq!(filed(&home), 1);
}

#[test]
fn a_later_file_keeps_its_first_files_account_when_the_first_asks_and_the_disk_is_full() {
    static LEFT: AtomicI64 = AtomicI64::new(i64::MAX);
    let home = Home::new();
    let mut shared = home.shared();
    // The first is refused by a check, its note is written, and then the disk is full.
    shared.commit = |m, b| {
        let left = LEFT.fetch_sub(1, Ordering::SeqCst);
        if left > 1 { return super::commit(m, b); }
        if left == 1 { return Err(model::WriteError::Rejected(vec![])); }
        if left == 0 { return super::commit(m, b); }
        let e = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
        Err(model::WriteError::Journal(e.into()))
    };
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(pdf_engine()));
    let q = three_more(&home, &intake);
    let later = DocumentId::parse(&q.batch.as_ref().expect("its files")[1].id).expect("a document").sha256();
    LEFT.store(1, Ordering::SeqCst);
    assert_eq!(intake.answer(&q.id, &q.ask, reply(&q, Some("new"), true)), Done::Refused { code: Code::DiskFull });
    assert!(matches!(super::locked(&intake.shared.seen).choice(&later).0, Noted::As(_)));
}

#[test]
fn a_noted_account_that_is_gone_is_forgotten_and_the_file_asked_again() {
    let home = Home::new();
    let intake = open(&home);
    drop_in(&home, &intake, &[("june.csv", &june())]);
    let q = one_question(&intake, Code::NotProven);
    let gone = AccountId::parse(&format!("{}a/{}", model::vocab::ID, "ab".repeat(16))).expect("a name");
    let sha256 = DocumentId::parse(&q.id).expect("a document").sha256();
    super::locked(&intake.shared.seen).note_choice(&sha256, &(Noted::Account(model::Account::Existing(gone)), None));
    let q = one_question(&intake, Code::NotProven);
    click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    assert_eq!((filed(&home), intake.questions().len()), (1, 0));
}

#[test]
fn a_yes_that_cannot_be_carried_out_writes_nothing_and_says_so() {
    static REFUSE: AtomicBool = AtomicBool::new(false);
    let home = Home::new();
    let mut shared = home.shared();
    shared.commit = |m, b| {
        if !REFUSE.load(Ordering::SeqCst) { return super::commit(m, b); }
        Err(model::WriteError::Rejected(vec![]))
    };
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(pdf_engine()));
    twice(&home, &intake);
    let q = one_question(&intake, Code::SameAccount);
    REFUSE.store(true, Ordering::SeqCst);
    let done = intake.answer(&q.id, &q.ask, Reply::Same(true));
    assert_eq!(done, Done::NotJoined { code: Code::NotJoined, file: "june again.csv".to_owned(), other: None });
    assert_eq!((accounts_in(&intake).len(), total(&home)), (2, 4_750 + 5_050));
}

#[test]
fn the_answer_does_not_wait_for_a_comparison_under_way() {
    let home = Home::new();
    let intake = open(&home);
    twice(&home, &intake);
    let q = one_question(&intake, Code::SameAccount);
    // The reader thread has begun to compare again, and holds what it has.
    intake.questions.compare.store(true, Ordering::SeqCst);
    assert!(intake.compare_step());
    // What was last compared stays shown meanwhile.
    one_question(&intake, Code::SameAccount);
    click(intake.answer(&q.id, &q.ask, Reply::Same(true)));
    assert!(intake.questions().is_empty());
    assert_eq!(total(&home), 5_050);
}

// ---- a table that is not read files nothing of itself ----

/// The one file, set aside with `code` at `row`, and nothing of it counted.
#[track_caller]
fn nothing_of(bytes: &[u8], code: Code, row: Option<u32>) {
    let home = Home::new();
    let intake = open(&home);
    drop_in(&home, &intake, &[("list.csv", bytes)]);
    let rows = intake.documents();
    assert_eq!((rows[0].code, rows[0].row, rows[0].lines), (code, row, 0));
    assert_eq!((accounts_in(&intake).len(), filed(&home), total(&home), intake.questions().len()), (0, 0, 0, 0));
}

const CARD_HEADING: &str = "Transaction Date,Post Date,Description,Category,Type,Amount,Memo\n";

#[test]
fn a_table_with_one_bad_row_files_nothing_of_itself() {
    let good = "06/02/2025,06/02/2025,PRAIRIE GAS,Gas,Sale,-12.00,\n";
    let bad = "06/03/2025,06/03/2025,PRAIRIE GAS,Gas,Sale,12.5O,\n";
    nothing_of(format!("{CARD_HEADING}{good}{bad}{good}").as_bytes(), Code::BadRow, Some(3));
}

#[test]
fn a_table_that_is_too_large_files_nothing_and_says_so() {
    let row = "06/02/2025,06/02/2025,PRAIRIE GAS,Gas,Sale,-12.00,\n";
    nothing_of(format!("{CARD_HEADING}{}", row.repeat(40_000)).as_bytes(), Code::TableTooLarge, None);
}

#[test]
fn a_known_heading_with_foreign_rows_is_refused_with_the_row() {
    let foreign = "06/09/2025,06/09/2025,INVENTED PAYEE,Shopping,Sale,- $1.00,\n";
    nothing_of(format!("{CARD_HEADING}{foreign}{foreign}").as_bytes(), Code::BadRow, Some(2));
}

#[test]
fn a_yes_names_the_payments_that_only_one_list_shows() {
    let home = Home::new();
    let intake = open(&home);
    let card = card_list(&[(6, 2, 1_200, "RIVER HARDWARE"), (6, 9, 700, "COPPER MARKET"), (6, 12, 3_015, "PRAIRIE GAS"), (6, 20, 4_050, "PRAIRIE GAS")]);
    // The same account downloaded another way, one payment with its later amount.
    let bank = "Transaction Date,Transaction Description,Amount\n2025-06-02,RIVER HARDWARE,- $13.00\n2025-06-09,COPPER MARKET,- $7.00\n2025-06-12,PRAIRIE GAS,- $30.15\n2025-06-20,PRAIRIE GAS,- $40.50\n";
    for (name, bytes) in [("june.csv", card.as_slice()), ("june again.csv", bank.as_bytes())] {
        drop_in(&home, &intake, &[(name, bytes)]);
        let q = one_question(&intake, Code::NotProven);
        click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    }
    work(&home, &intake);
    let q = one_question(&intake, Code::SameAccount);
    let done = intake.answer(&q.id, &q.ask, Reply::Same(true));
    let Done::Joined { click: yes, count, only } = done else { panic!("{done:?}") };
    let mut named: Vec<(&str, &str, &str)> = only.iter().map(|o| (o.date.as_str(), o.amount.as_str(), o.file.as_str())).collect();
    named.sort_unstable();
    assert_eq!((count, named), (2, vec![("2025-06-02", "12.00", "june.csv"), ("2025-06-02", "13.00", "june again.csv")]));
    assert_eq!(total(&home), 1_200 + 1_300 + 700 + 3_015 + 4_050, "all others once");
    let id = |name: &str| intake.documents().into_iter().find(|r| r.name == name).expect("listed").id;
    let here = intake.only_here(&id("june.csv")).expect("kept in the records");
    assert_eq!(here.others, ["june again.csv"]);
    assert_eq!(here.only.iter().map(|o| o.amount.as_str()).collect::<Vec<_>>(), ["12.00"]);
    click(intake.undo(&yes));
    assert_eq!(intake.only_here(&id("june.csv")), None);
}

/// Would fail if "this is that payment" of a row only one list shows were refused, left both
/// counted, or held the charge for its two amounts.
#[test]
fn this_is_that_payment_counts_a_row_of_one_list_once() {
    let home = Home::new();
    let intake = open(&home);
    // Four of five are the same, so the accounts look like one.
    let card = card_list(&[
        (6, 2, 1_200, "RIVER HARDWARE"), (6, 9, 700, "COPPER MARKET"), (6, 12, 800, "COPPER MARKET"),
        (6, 16, 900, "COPPER MARKET"), (6, 20, 1_100, "COPPER MARKET"),
    ]);
    let bank = "Transaction Date,Transaction Description,Amount\n2025-06-02,RIVER HARDWARE,- $13.00\n2025-06-09,COPPER MARKET,- $7.00\n2025-06-12,COPPER MARKET,- $8.00\n2025-06-16,COPPER MARKET,- $9.00\n2025-06-20,COPPER MARKET,- $11.00\n";
    for (name, bytes) in [("june.csv", card.as_slice()), ("june again.csv", bank.as_bytes())] {
        drop_in(&home, &intake, &[(name, bytes)]);
        let q = one_question(&intake, Code::NotProven);
        click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    }
    work(&home, &intake);
    let q = one_question(&intake, Code::SameAccount);
    let done = intake.answer(&q.id, &q.ask, Reply::Same(true));
    assert!(matches!(done, Done::Joined { .. }), "{done:?}");
    let june = intake.documents().into_iter().find(|r| r.name == "june.csv").expect("listed").id;
    let only = intake.only_here(&june).expect("kept in the records").only;
    let [one] = only.as_slice() else { panic!("{only:?}") };
    let [other] = one.may_be.as_slice() else { panic!("{:?}", one.may_be) };
    assert_eq!((one.amount.as_str(), other.amount.as_str()), ("12.00", "13.00"));
    let ask = filing::Ask::ThatPayment { charge: one.charge.clone(), with: other.id.clone() };
    home.look(|books| {
        let done = filing::change(books, &ask, Some(2025), None, 1_900_000_000);
        assert!(matches!(done, filing::Done::Stored { .. }), "{done:?}");
        let rows = books.ledger().rows(2025);
        let found: Vec<_> = rows.iter().map(|r| (r.amount.cents(), r.held.is_some())).collect();
        assert_eq!(found, [(1_300, false), (700, false), (800, false), (900, false), (1_100, false)]);
    });
    assert_eq!(total(&home), 1_300 + 700 + 800 + 900 + 1_100);
    assert_eq!(intake.only_here(&june).map_or(0, |here| here.only.len()), 0);
}

/// Would fail if a row 26 days away were offered as the same payment, though its amount is nearer.
#[test]
fn a_payment_weeks_away_is_not_offered_as_the_same() {
    let home = Home::new();
    let intake = open(&home);
    let card = card_list(&[
        (6, 2, 1_200, "RIVER HARDWARE"), (6, 9, 700, "COPPER MARKET"), (6, 12, 800, "COPPER MARKET"),
        (6, 16, 900, "COPPER MARKET"), (6, 20, 1_100, "COPPER MARKET"), (6, 30, 600, "COPPER MARKET"),
    ]);
    let bank = "Transaction Date,Transaction Description,Amount\n2025-06-02,RIVER HARDWARE,- $13.00\n2025-06-09,COPPER MARKET,- $7.00\n2025-06-12,COPPER MARKET,- $8.00\n2025-06-16,COPPER MARKET,- $9.00\n2025-06-20,COPPER MARKET,- $11.00\n2025-06-28,RIVER HARDWARE,- $12.10\n2025-06-30,COPPER MARKET,- $6.00\n";
    for (name, bytes) in [("june.csv", card.as_slice()), ("june again.csv", bank.as_bytes())] {
        drop_in(&home, &intake, &[(name, bytes)]);
        let q = one_question(&intake, Code::NotProven);
        click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    }
    work(&home, &intake);
    let q = one_question(&intake, Code::SameAccount);
    let done = intake.answer(&q.id, &q.ask, Reply::Same(true));
    assert!(matches!(done, Done::Joined { .. }), "{done:?}");
    let june = intake.documents().into_iter().find(|r| r.name == "june.csv").expect("listed").id;
    let only = intake.only_here(&june).expect("kept in the records").only;
    let [one] = only.as_slice() else { panic!("{only:?}") };
    assert_eq!(one.may_be.iter().map(|c| c.amount.as_str()).collect::<Vec<_>>(), ["13.00"]);
}

// ---- one file of a click asks something else, and answers that are none ----

#[test]
fn a_file_of_a_click_that_cannot_be_built_is_noted_and_the_others_go_in() {
    static LEFT: AtomicI64 = AtomicI64::new(i64::MAX);
    let home = Home::new();
    let mut shared = home.shared();
    shared.commit = |m, b| {
        if LEFT.fetch_sub(1, Ordering::SeqCst) != 0 { return super::commit(m, b); }
        Err(model::WriteError::Rejected(vec![]))
    };
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(pdf_engine()));
    let q = three_more(&home, &intake);
    LEFT.store(1, Ordering::SeqCst);
    click(intake.answer(&q.id, &q.ask, reply(&q, Some("new"), true)));
    assert_eq!((filed(&home), accounts_in(&intake).len()), (3, 2), "the file after it went in");
    assert_eq!(super::locked(&intake.shared.seen).said.len(), 1, "what he said of that one is kept");
}

#[test]
fn a_refused_file_that_cannot_be_noted_stops_the_click_and_loses_no_answer() {
    static LEFT: AtomicI64 = AtomicI64::new(i64::MAX);
    let home = Home::new();
    let mut shared = home.shared();
    shared.commit = |m, b| {
        let left = LEFT.fetch_sub(1, Ordering::SeqCst);
        if left > 0 { return super::commit(m, b); }
        if left == 0 { return Err(model::WriteError::Rejected(vec![])); }
        let e = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
        Err(model::WriteError::Journal(e.into()))
    };
    let intake = open_with(&home, shared, engine::on_disk(), Box::new(pdf_engine()));
    let q = three_more(&home, &intake);
    LEFT.store(1, Ordering::SeqCst);
    let done = intake.answer(&q.id, &q.ask, reply(&q, Some("new"), true));
    assert!(matches!(done, Done::Partly { code: Code::DiskFull, .. }), "{done:?}");
    assert_eq!((filed(&home), super::locked(&intake.shared.seen).said.len()), (2, 2));
}

#[test]
fn an_answer_that_is_none_writes_nothing() {
    let home = Home::new();
    let intake = open(&home);
    let wrong = Done::Refused { code: Code::WrongState };
    drop_in(&home, &intake, &[("june.csv", &june())]);
    let q = one_question(&intake, Code::NotProven);
    // An account where none is asked, no file, a count that is missing, a file that is not asked about.
    assert_eq!(intake.answer(&q.id, &q.ask, reply(&q, Some("new"), true)), wrong);
    assert_eq!(intake.answer(&q.id, &q.ask, Reply::Files { account: None, files: vec![] }), wrong);
    let mut unsaid = reply(&q, None, true);
    if let Reply::Files { files, .. } = &mut unsaid { files[0].count = None; }
    assert_eq!(intake.answer(&q.id, &q.ask, unsaid), wrong);
    assert_eq!(intake.remove_document("nothing"), wrong);
    assert_eq!(intake.undo("nothing"), wrong);
    assert_eq!(intake.count_again("nothing", None), wrong);
    assert_eq!(intake.only_here("nothing"), None);
    assert_eq!(filed(&home), 0);
    // Which account: a name that is none.
    click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    let (name, bytes) = month(7);
    drop_in(&home, &intake, &[(&name, &bytes)]);
    let q = one_question(&intake, Code::WhichAccount);
    assert_eq!(intake.answer(&q.id, &q.ask, reply(&q, Some("nothing"), true)), wrong);
    assert_eq!(filed(&home), 1);
    // A file that is not asked about gives him the question as it stands.
    let mut more = reply(&q, Some("new"), true);
    if let Reply::Files { files, .. } = &mut more {
        files.push(FileReply { id: "nothing".to_owned(), ask: String::new(), count: Some(true) });
    }
    assert!(matches!(intake.answer(&q.id, &q.ask, more), Done::Changed { .. }));
    assert_eq!(filed(&home), 1);
}

#[test]
fn an_answer_about_two_accounts_that_does_not_fit_or_comes_again_writes_nothing() {
    let home = Home::new();
    let intake = open(&home);
    let wrong = Done::Refused { code: Code::WrongState };
    twice(&home, &intake);
    let q = one_question(&intake, Code::SameAccount);
    assert_eq!(intake.answer(&q.id, &q.ask, Reply::Lines(vec![])), wrong);
    assert_eq!(intake.answer(&format!("{} more", q.id), &q.ask, Reply::Same(true)), wrong);
    click(intake.answer(&q.id, &q.ask, Reply::Same(false)));
    // The page had not heard of the first answer.
    assert_eq!(intake.answer(&q.id, &q.ask, Reply::Same(true)), wrong);
    assert_eq!(accounts_in(&intake).len(), 2);
}

#[test]
fn a_yes_while_the_reader_is_stuck_says_the_files_are_not_read_yet() {
    let mut home = Home::new();
    let intake = open(&home);
    twice(&home, &intake);
    let q = one_question(&intake, Code::SameAccount);
    drop(intake);
    home.restart();
    let intake = open(&home);
    let since = home.now.load(Ordering::SeqCst) - 61;
    super::locked(&intake.shared.reading).replace(super::read::InHand::begun([0; 32], since));
    assert_eq!(intake.answer(&q.id, &q.ask, Reply::Same(true)), Done::Refused { code: Code::StillReading });
    assert_eq!(accounts_in(&intake).len(), 2);
}

// ---- why "Yes" could not be carried out ----

/// Two statements of a card that prints no ending, one filed apart: they are asked about.
fn two_statements(home: &Home, intake: &Arc<Intake>) -> Question {
    let rows = [common::on(1_250, (2025, 6, 2)), common::on(700, (2025, 6, 9)), common::on(3_015, (2025, 6, 12))];
    for (n, name, from, to) in [(1, "earlier.pdf", (2025, 5, 21), (2025, 6, 20)), (2, "later.pdf", (2025, 5, 25), (2025, 6, 24))] {
        let reading = common::card_as(common::CARD, None, Some(from), to, &rows);
        home.look(|m| {
            let filing = model::Intake { file: common::file(n, name), reading: &reading, account: model::Account::New, pairs: &[], accepted: None, click: None };
            super::write(m, 0, super::commit, |m, cx| model::statement_change(m, &filing, cx)).expect("files");
        });
        super::locked(&intake.questions.readings).insert([n; 32], Known::of(name, 1_000, reading));
    }
    intake.questions.compare.store(true, Ordering::SeqCst);
    while intake.compare_step() {}
    one_question(intake, Code::SameAccount)
}

#[test]
fn a_yes_that_cannot_be_carried_out_says_which_file_and_why() {
    for code in [Code::SameDays, Code::ReadsAnew, Code::ReadNewer] {
        let home = Home::new();
        let intake = open(&home);
        let q = two_statements(&home, &intake);
        let shown = q.twin.as_deref().expect("shown");
        let (file, other) = (shown.files[0].clone(), shown.others[0].clone());
        assert_ne!(file, other);
        match code {
            // The stored file no longer reads as it was counted.
            Code::ReadsAnew => {
                let n: u8 = if file == "earlier.pdf" { 1 } else { 2 };
                let anew = common::card("1111", Some((2025, 5, 21)), (2025, 6, 20), &[common::on(100, (2025, 6, 2))]);
                super::locked(&intake.questions.readings).insert([n; 32], Known::of(&file, 1_000, anew));
            }
            // This HARVEST is older than the one that counted the file.
            Code::ReadNewer => home.look(|m| m.pretend_reader_version(0)),
            _ => {}
        }
        let other = (code == Code::SameDays).then_some(other);
        assert_eq!(intake.answer(&q.id, &q.ask, Reply::Same(true)), Done::NotJoined { code, file, other });
        assert_eq!(accounts_in(&intake).len(), 2, "nothing moved");
    }
}
