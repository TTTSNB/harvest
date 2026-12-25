//! What the ledger knows of an export (W3-export 7.1, 7.3; task A3): which years were exported, and
//! which accounts have costs and missing days that nobody asks about. Every value is invented and
//! every clock is given.
mod common;
use common::*;
use harvest_core::{
    export::QuietGap,
    file::ledger::{Books, Open},
    model::{ids::*, *},
};
use std::collections::BTreeSet;

const TODAY: Day = (2025, 5, 10);

fn shop(cents: i64, day: Day, text: &str) -> Ln {
    Ln { description: vec![text.into()], ..on(cents, day) }
}

/// One card, with its statements of January, February and April 2025 (March is missing, and
/// nothing is expected after April on the day of `TODAY`). Three payments, one in each, of
/// $21.00, $13.40 and $178.00. The card's use is `whose`, if he said one.
struct Quiet {
    books: Books,
    mint: Counted,
    account: AccountId,
    supplies: CategoryId,
    payments: [TransactionId; 3],
    _dir: tempfile::TempDir,
}

fn quiet(whose: Option<Whose>, file: bool) -> Quiet {
    let mut w = World::new();
    let months = [
        (1, (2025, 1, 1), (2025, 1, 31), shop(2_100, (2025, 1, 9), "PRAIRIE GAS")),
        (2, (2025, 2, 1), (2025, 2, 28), shop(1_340, (2025, 2, 9), "CORNER PAPER SUPPLY")),
        (3, (2025, 4, 1), (2025, 4, 30), shop(17_800, (2025, 4, 9), "RIVER HARDWARE DOVER")),
    ];
    for (n, from, to, line) in months {
        w.add(n, &card("8820", Some(from), to, &[line]));
    }
    let account = w.rows(2025)[0].account.clone();
    if let Some(whose) = whose {
        w.answer(Decision::Owner(account.clone(), Owner { whose, card: None, since: None }));
    }
    let supplies = w.category("Supplies", CategoryKind::Expense);
    let payments = [w.id(2025, 2_100), w.id(2025, 1_340), w.id(2025, 17_800)];
    if file {
        for t in &payments {
            w.answer(Decision::File(t.clone(), Filing::Whole(Use::Business(supplies.clone()))));
        }
    }
    let World { dir, model, mint } = w;
    let books = Books::open(model, date(TODAY)).expect("opens");
    Quiet { books, mint, account, supplies, payments, _dir: dir }
}

fn march(account: &AccountId, asked: bool, costs: (u32, i64)) -> QuietGap {
    QuietGap { account: account.clone(), asked, costs: (costs.0, money(costs.1)), missing: vec![(date((2025, 3, 1)), date((2025, 3, 31)))] }
}

fn kept(year: i32, number: u32) -> ExportKept {
    ExportKept {
        year,
        number,
        workbook: [0xab; 32],
        packet: [0x0c; 32],
        workbook_name: format!("Rental {year} workbook, Feb 20 2026.xlsx"),
        packet_name: format!("Rental {year} ALL papers, keep for yourself, Feb 20 2026.zip"),
        only_sums: false,
        figures: vec![],
    }
}

fn store(books: &mut Books, mint: &mut Counted, decision: Decision) -> ClickId {
    let answer = Answer { decision, reason: None };
    let built = answer_change(books.model(), &[answer], &mut Context { now: NOW, mint }).expect("answers");
    let click = built.click().cloned().expect("a click");
    books.commit(built).expect("commits");
    click
}

fn take_back(books: &mut Books, mint: &mut Counted, click: &ClickId) {
    let built = undo_change(books.model(), Undo::Click(click), &mut Context { now: NOW, mint }).expect("undoes");
    books.commit(built).expect("commits");
}

/// Would fail if a year with an export in force were not "begun" (so that another year's answer
/// would change it without asking), if one never sorted in were never exported, or if "it was only
/// a try" did not take it back.
#[test]
fn an_exported_year_is_asked_first() {
    let mut s = quiet(Some(Whose::Own(UsedFor::Both)), false);
    assert!(!s.books.ledger().begun(2025), "nothing of his is stored: not even a filing");
    assert!(s.books.ledger().exported().is_empty());

    let click = store(&mut s.books, &mut s.mint, Decision::Export(kept(2025, 1)));
    assert_eq!(s.books.ledger().exported(), &BTreeSet::from([2025]));
    assert!(s.books.ledger().begun(2025), "exported, and never a payment sorted in it");
    assert!(!s.books.ledger().begun(2024) && !s.books.ledger().begun(2026), "the other years are not");

    // A second export of the year, and one of another: each counts for its year.
    let second = store(&mut s.books, &mut s.mint, Decision::Export(kept(2025, 2)));
    let other = store(&mut s.books, &mut s.mint, Decision::Export(kept(2024, 1)));
    assert_eq!(s.books.ledger().exported(), &BTreeSet::from([2024, 2025]));
    take_back(&mut s.books, &mut s.mint, &other);
    take_back(&mut s.books, &mut s.mint, &click);
    assert!(s.books.ledger().begun(2025), "the second export is still in force");
    take_back(&mut s.books, &mut s.mint, &second);
    assert!(s.books.ledger().exported().is_empty());
    assert!(!s.books.ledger().begun(2025), "after \"only a try\" it is not asked first");
    // Sorting begins a year as before.
    let t = s.payments[0].clone();
    store(&mut s.books, &mut s.mint, Decision::File(t, Filing::Whole(Use::Business(s.supplies.clone()))));
    assert!(s.books.ledger().begun(2025));
    // What the ledger says it made afresh from the records says the same.
    let fresh = s.books.afresh().expect("afresh");
    assert_eq!((fresh.exported(), fresh.begun(2025)), (s.books.ledger().exported(), true));
}

/// A workbook of his, the year before, files the clay shop as a cost on a card that is only
/// personal: `past_due` offers to ask again. Would fail if it did so for a year that was exported.
#[test]
fn no_workbook_moves_an_exported_year() {
    use harvest_core::{
        file::past::compared,
        read::book::{Book, Outcome, PastRow, Sheet, Shape, Sort},
        rows::Region,
    };
    use std::sync::Arc;
    let mut w = World::new();
    w.add(1, &card("1111", Some((2025, 5, 21)), (2025, 6, 20), &[shop(3_140, (2025, 6, 5), "CEDAR CLAY SUPPLY"), shop(2_250, (2025, 6, 18), "CEDAR CLAY SUPPLY")]));
    w.add_as(2, &card("2222", Some((2025, 5, 21)), (2025, 6, 20), &[shop(-9_900, (2025, 6, 4), "PAYMENT THANK YOU")]), Account::New, &[]);
    let account = w.model.documents().into_iter().find(|d| d.id == doc(1)).and_then(|d| d.account).expect("an account");
    w.answer(Decision::Owner(account, Owner { whose: Whose::Own(UsedFor::Personal), card: None, since: None }));
    let pottery = w.category("Pottery", CategoryKind::Expense);
    let World { dir: _dir, model, mut mint } = w;
    let mut books = Books::open(model, date((2026, 3, 1))).expect("opens");
    let row = PastRow {
        at: Region { page: 1, left: 2, top: 1, right: 3, bottom: 2 },
        name: Some("CEDAR CLAY SUPPLY".to_owned()),
        day: None,
        day_text: None,
        paid_with: vec![],
        heading: "Pottery".to_owned(),
        amount: money(2_000),
        times: 1,
        sort: Sort::Payment,
    };
    let sheet = Sheet { number: 1, name: "Costs".into(), shape: Shape::Columns, rows: vec![row], totals: vec![], outside: vec![] };
    books.set_book(doc(2), Some(Arc::new(Book { outcome: Outcome::Past, sheets: vec![sheet] }))).expect("set");
    store(&mut books, &mut mint, Decision::PastBook(doc(2), Some(2024)));
    store(&mut books, &mut mint, Decision::Heading(compared("Pottery"), Some(pottery)));
    let due = books.past_due(&BTreeSet::new()).expect("reads");
    assert_eq!(due.len(), 1, "before the export it is due");
    assert_eq!(due[0].year, 2025);

    store(&mut books, &mut mint, Decision::Export(kept(2025, 1)));
    // Not the caller's list: the ledger knows which years were exported.
    assert_eq!(books.past_due(&BTreeSet::new()).expect("reads"), [], "no workbook moves a payment of an exported year");
    assert_eq!(books.past_due(&BTreeSet::from([2024])).expect("reads"), []);
}

/// Would fail if an account only personal with costs and a missing March were not named, if one
/// with no cost were, if one with no word of his had no missing days, or if an account used for the
/// business (which `Open::Missing` already names) were here too.
#[test]
fn a_quiet_account_is_named() {
    // Only personal, with three costs and a missing March.
    let s = quiet(Some(Whose::Own(UsedFor::Personal)), true);
    let gaps = s.books.ledger().quiet_gaps(2025);
    assert_eq!(gaps, [march(&s.account, false, (3, 21_240))], "3 payments, $212.40");
    assert!(s.books.ledger().complete(2025).open.iter().all(|o| !matches!(o, Open::Missing(_))), "nothing else says it");
    assert_eq!(s.books.ledger().quiet_gaps(2024), [], "another year has none");

    // Only personal, no cost: it is personal, and nothing is lost.
    let s = quiet(Some(Whose::Own(UsedFor::Personal)), false);
    assert_eq!(s.books.ledger().quiet_gaps(2025), []);

    // No word of his: its missing days, and the costs it has (none sorted yet).
    let s = quiet(None, false);
    assert_eq!(s.books.ledger().quiet_gaps(2025), [march(&s.account, true, (0, 0))]);
    let s = quiet(None, true);
    assert_eq!(s.books.ledger().quiet_gaps(2025), [march(&s.account, true, (3, 21_240))]);

    // Used for the business, or for both: `Open::Missing` says it, so it is not quiet.
    for use_ in [UsedFor::Business, UsedFor::Both] {
        let s = quiet(Some(Whose::Own(use_)), true);
        assert_eq!(s.books.ledger().quiet_gaps(2025), []);
        assert!(s.books.ledger().complete(2025).open.iter().any(|o| matches!(o, Open::Missing(_))));
    }
}

/// What counts is what stands as a cost now: a payment he sent back to look at again does not.
#[test]
fn only_what_stands_as_a_cost_is_counted() {
    let mut s = quiet(Some(Whose::Own(UsedFor::Personal)), true);
    // One of the three is sent back: it is no cost any more.
    let click = store(&mut s.books, &mut s.mint, Decision::File(s.payments[2].clone(), Filing::Review));
    assert_eq!(s.books.ledger().quiet_gaps(2025), [march(&s.account, false, (2, 3_440))]);
    take_back(&mut s.books, &mut s.mint, &click);
    assert_eq!(s.books.ledger().quiet_gaps(2025), [march(&s.account, false, (3, 21_240))]);
}
