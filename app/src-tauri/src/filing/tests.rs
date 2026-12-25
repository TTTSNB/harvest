//! Part D on invented records: what the commands answer, and that nothing of another year is
//! stored before he has read it.
use super::*;
use crate::intake::{common, fixture::Home};
use harvest_core::{
    file::ledger::Books,
    model::{self, ids::ClickId, Account, Context, Intake, Random},
    read::Reading,
};

pub(super) const NOW: i64 = 1_900_000_000;

pub(super) fn add(books: &mut Books, n: u8, reading: &Reading) {
    let mut mint = Random;
    let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
    let file = common::file(n, "paper.pdf");
    let intake = Intake { file, reading, account: Account::ByRule, pairs: &[], accepted: None, click: None };
    let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
    books.commit(built).expect("commits");
}

pub(super) fn shop(cents: i64, day: common::Day, name: &str) -> common::Ln {
    common::Ln { description: vec![name.into()], ..common::on(cents, day) }
}

/// One card statement of June 2025.
pub(super) fn june(lines: &[common::Ln]) -> Home {
    let home = Home::new();
    let reading = common::card("1111", Some((2025, 5, 21)), (2025, 6, 20), lines);
    home.look(|books| add(books, 1, &reading));
    home
}

pub(super) fn charge(books: &Books, cents: i64) -> String {
    let rows = books.ledger().rows(2025);
    let row = rows.iter().find(|r| r.amount.cents() == cents).expect("the charge");
    row.id.as_str().to_owned()
}

pub(super) fn used(used: &str, category: Option<&str>) -> Used {
    Used { used: used.to_owned(), category: category.map(str::to_owned), to: Vec::new() }
}

pub(super) fn category(books: &mut Books, name: &str) -> String {
    let ask = Ask::Category { name: name.to_owned(), kind: "expense".to_owned() };
    match change(books, &ask, Some(2025), None, NOW) {
        Done::Stored { id: Some(id), .. } => id,
        other => panic!("{other:?}"),
    }
}

pub(super) fn file(charge: &str, used: Used) -> Ask {
    Ask::File { charges: vec![charge.to_owned()], used, payee: None, offered: false }
}

pub(super) fn code(done: &Done) -> Option<Code> {
    match done {
        Done::Stored { .. } => None,
        Done::Also { code, .. } | Done::Refused { code, .. } | Done::Two { code, .. } => Some(*code),
    }
}

/// Would fail on an `unwrap` of a row, a year or an id that is not there.
#[test]
fn a_page_may_send_anything_and_gets_a_code() {
    let home = Home::new();
    home.look(|books| {
        assert_eq!(year(books, 2025).err(), Some(Code::EmptyYear));
        assert_eq!(todo(books, -5).err(), Some(Code::EmptyYear));
        assert_eq!(transactions(books, i32::MAX).err(), Some(Code::EmptyYear));
        assert_eq!(coverage(books, 0).err(), Some(Code::EmptyYear));
        assert_eq!(rules(books).map(|r| r.len()), Ok(0));
        assert_eq!(would(books, "nothing", &used("personal", None), 2025).err(), Some(Code::NotThere));
        let gone = format!("urn:harvest:t/{}", "0".repeat(32));
        for ask in [
            file("nothing", used("personal", None)),
            file(&gone, used("personal", None)),
            Ask::Always { charge: gone.clone(), used: used("personal", None) },
            Ask::Undo { click: format!("urn:harvest:k/{}", "0".repeat(32)) },
            Ask::Remove { document: "../..".to_owned() },
            Ask::ThatPayment { charge: gone.clone(), with: gone.clone() },
            Ask::Rename { id: gone.clone(), name: "x".to_owned() },
        ] {
            assert_eq!(code(&change(books, &ask, Some(2025), None, NOW)), Some(Code::NotThere), "{ask:?}");
        }
        let none = Ask::File { charges: Vec::new(), used: used("personal", None), payee: None, offered: false };
        assert_eq!(code(&change(books, &none, Some(2025), None, NOW)), Some(Code::NotPossible));
    });
}

/// Would fail if `carry_out` committed before it looked, or took any `seen` for a yes.
#[test]
fn a_change_of_another_year_is_stored_only_once_he_has_read_it() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS"), shop(700, (2025, 6, 9), "COPPER MARKET")]);
    home.look(|books| {
        let supplies = category(books, "Supplies");
        // He has begun 2025.
        let begun = file(&charge(books, 700), used("personal", None));
        assert_eq!(code(&change(books, &begun, Some(2025), None, NOW)), None);
        let ask = file(&charge(books, 1_250), used("business", Some(&supplies)));
        let rows = books.records().len();
        let Done::Also { changes, seen, .. } = change(books, &ask, Some(2024), None, NOW) else { panic!("asks first") };
        assert!(changes.iter().all(|c| c.year == 2025) && !changes.is_empty());
        assert!(changes.iter().any(|c| c.place.name.as_deref() == Some("Supplies") && c.after.amount == "12.50"));
        assert_eq!(code(&change(books, &ask, Some(2024), Some("0000000000000000"), NOW)), Some(Code::AlsoChanges));
        assert_eq!(books.records().len(), rows, "nothing is stored");
        let Done::Stored { click: Some(click), .. } = change(books, &ask, Some(2024), Some(&seen), NOW) else { panic!("stored") };
        assert!(books.records().len() > rows);
        // The undo changes the same year, and says so first.
        let undo = Ask::Undo { click };
        assert_eq!(code(&change(books, &undo, Some(2024), None, NOW)), Some(Code::AlsoChanges));
        let Done::Stored { changed, .. } = change(books, &undo, Some(2025), None, NOW) else { panic!("its own year") };
        assert!(changed.iter().any(|c| c.place.kind == "not_filed" && c.after.count == 1));
    });
}

/// Would fail if a year he has not begun were asked about, or a rule, or a filing he has taken
/// back, began one (D24).
#[test]
fn a_year_not_begun_is_told_and_not_asked() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS"), shop(700, (2025, 6, 9), "COPPER MARKET")]);
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let id = charge(books, 1_250);
        // Sorting 2024: 2025 is another year, and he has filed nothing of it. A rule files only on
        // an account he has said is his, and that answer is no filing either.
        let account = books.ledger().rows(2025)[0].account.as_str().to_owned();
        let own = Owns { account, card: None, choice: "both".to_owned(), name: None };
        // Each change told of another year comes with a click to undo it.
        let owned = change(books, &Ask::Own { accounts: vec![own] }, Some(2024), None, NOW);
        assert!(matches!(owned, Done::Stored { click: Some(_), .. }), "{owned:?}");
        let always = Ask::Always { charge: id.clone(), used: used("business", Some(&supplies)) };
        let Done::Stored { click: Some(_), changed, .. } = change(books, &always, Some(2024), None, NOW) else { panic!("stored at once") };
        assert!(!changed.is_empty() && changed.iter().all(|c| c.year == 2025), "told: {changed:?}");
        // Only a rule has filed it: still not begun.
        let market = file(&charge(books, 700), used("personal", None));
        let Done::Stored { click: Some(click), .. } = change(books, &market, Some(2024), None, NOW) else { panic!("stored at once") };
        // Now it is begun; and no longer once the filing is taken back.
        let other = file(&id, used("personal", None));
        assert_eq!(code(&change(books, &other, Some(2024), None, NOW)), Some(Code::AlsoChanges));
        assert_eq!(code(&change(books, &Ask::Undo { click }, Some(2025), None, NOW)), None);
        assert_eq!(code(&change(books, &other, Some(2024), None, NOW)), None);
    });
}

/// Would fail if a part of nothing were stored, or the refusal named no charge.
#[test]
fn a_split_that_leaves_nothing_names_the_charge() {
    let home = june(&[shop(1, (2025, 6, 2), "PRAIRIE GAS")]);
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let id = charge(books, 1);
        let split = Split::Percent { percent: 5_000, category: supplies };
        let ask = Ask::Split { charges: vec![id.clone()], split, reason: "half".to_owned(), payee: None };
        let done = change(books, &ask, Some(2025), None, NOW);
        assert_eq!(done, Done::Refused { code: Code::SplitZero, charge: Some(id) });
    });
}

/// Would fail if `up_to` were not twice the largest, or a new rule left the old one beside it.
#[test]
fn always_takes_back_the_rule_it_replaces() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS")]);
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let id = charge(books, 1_250);
        for used in [used("business", Some(&supplies)), used("personal", None)] {
            let ask = Ask::Always { charge: id.clone(), used };
            assert_eq!(code(&change(books, &ask, Some(2025), None, NOW)), None);
        }
        let found = rules(books).expect("rules");
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].used, found[0].up_to.as_deref(), found[0].since.as_str()), ("personal", Some("25.00"), "2025-01-01"));
    });
}

/// Would fail if the rule an "always" replaces were found by the printed words of the shop, or told
/// where there is none, or told as another use.
#[test]
fn would_names_the_rule_it_replaces_by_the_shop_the_core_knows() {
    let home = june(&[shop(1_250, (2025, 6, 2), "RIVER HARDWARE DOVER"), shop(700, (2025, 6, 3), "HARBOR MARKET"), shop(900, (2025, 6, 4), "TOWN PUMP 7")]);
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let (hardware, market, pump) = (charge(books, 1_250), charge(books, 700), charge(books, 900));
        let replaces = |books: &Books, on: &str| {
            let found = would(books, on, &used("personal", None), 2025).expect("would");
            serde_json::to_value(found.replaces).expect("json")
        };
        assert_eq!(replaces(books, &hardware), serde_json::Value::Null, "no rule yet");
        let ask = Ask::Always { charge: hardware.clone(), used: used("business", Some(&supplies)) };
        assert_eq!(code(&change(books, &ask, Some(2025), None, NOW)), None);
        assert_eq!(replaces(books, &hardware), serde_json::json!({ "used": "business", "category": supplies }));
        assert_eq!(replaces(books, &market), serde_json::Value::Null, "another shop");
        // Two names, one shop, because he said so: the printed words differ.
        let join = Ask::Join { a: hardware.clone(), b: pump.clone(), same: true };
        assert_eq!(code(&change(books, &join, Some(2025), None, NOW)), None);
        assert_eq!(replaces(books, &pump), serde_json::json!({ "used": "business", "category": supplies }));
        // A rule is told as the use it is, and the newest of the shop's is the one told.
        let personal = Ask::Always { charge: hardware, used: used("personal", None) };
        assert_eq!(code(&change(books, &personal, Some(2025), None, NOW)), None);
        assert_eq!(replaces(books, &pump), serde_json::json!({ "used": "personal" }));
    });
}

/// Would fail if, with two rules of one shop from the same day (his rules can stand so after an
/// older version), `would` named the older one, or another than the newest that the click takes
/// back with the rest.
#[test]
fn with_two_rules_of_the_same_day_would_names_the_newest_and_the_click_takes_back_both() {
    use harvest_core::model::{always_change, ids::TransactionId, Always, AlwaysUse, Context, Random};
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS"), shop(1_300, (2025, 6, 9), "PRAIRIE GAS")]);
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let id = charge(books, 1_250);
        let second = TransactionId::parse(&charge(books, 1_300)).expect("an id");
        let since = harvest_core::read::Date { year: 2025, month: 1, day: 1 };
        let category_id = harvest_core::model::ids::CategoryId::parse(&supplies).expect("an id");
        // Two rules from the same day, made on two payments of the shop, the second without replacing the first.
        let on = [TransactionId::parse(&id).expect("an id"), second];
        for (t, used) in on.iter().zip([AlwaysUse::Business(category_id, None), AlwaysUse::Personal(None)]) {
            let mut mint = Random;
            let mut cx = Context { now: harvest_core::model::lit::Time(NOW), mint: &mut mint };
            let built = always_change(books, t, &Always { used, since }, &[], &mut cx).expect("builds");
            books.commit(built).expect("commits");
        }
        assert_eq!(rules(books).expect("rules").len(), 2);
        let named = would(books, &id, &used("business", Some(&supplies)), 2025).expect("would").replaces;
        assert_eq!(named, Some(Replaced { used: "personal", category: None }), "the later of the two");
        let ask = Ask::Always { charge: id, used: used("business", Some(&supplies)) };
        assert_eq!(code(&change(books, &ask, Some(2025), None, NOW)), None);
        let left = rules(books).expect("rules");
        assert_eq!((left.len(), left[0].used), (1, "business"), "both older rules are taken back");
    });
}

/// Would fail if `alike_shops` offered the shop itself, or one he said is another.
#[test]
fn same_shop_is_asked_beside_an_always_and_not_again_after_no() {
    let home = june(&[shop(1_250, (2025, 6, 2), "RIVER HARDWARE DOVER"), shop(700, (2025, 6, 3), "RIVER HARDWARE SALEM")]);
    home.look(|books| {
        let (a, b) = (charge(books, 1_250), charge(books, 700));
        let asked = |books: &Books| would(books, &a, &used("personal", None), 2025).expect("would").same_shop.len();
        assert_eq!(asked(books), 1);
        let no = Ask::Join { a: a.clone(), b, same: false };
        assert_eq!(code(&change(books, &no, Some(2025), None, NOW)), None);
        assert_eq!(asked(books), 0);
    });
}

/// Would fail if two payments of two statements could be made one, or the refusal had no words of
/// its own. The case the command is for is in `intake/exports_tests.rs`.
#[test]
fn two_payments_of_two_statements_stay_two() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS")]);
    home.look(|books| {
        let july = common::card("1111", Some((2025, 6, 21)), (2025, 7, 20), &[shop(1_300, (2025, 7, 2), "PRAIRIE GAS")]);
        add(books, 2, &july);
        let records = books.records().len();
        let ask = Ask::ThatPayment { charge: charge(books, 1_300), with: charge(books, 1_250) };
        assert_eq!(code(&change(books, &ask, Some(2025), None, NOW)), Some(Code::TwoPayments));
        assert_eq!((books.records().len(), books.ledger().rows(2025).len()), (records, 2));
    });
}

/// Would fail if a name could be taken twice, or a thing not renamed to its own name.
#[test]
fn a_name_is_his_and_only_once() {
    let home = Home::new();
    home.look(|books| {
        let (a, b) = (category(books, "Supplies"), category(books, "Repairs"));
        let rename = |books: &mut Books, id: &str, name: &str| {
            let ask = Ask::Rename { id: id.to_owned(), name: name.to_owned() };
            code(&change(books, &ask, Some(2025), None, NOW))
        };
        assert_eq!(rename(books, &b, "supplies "), Some(Code::NameTaken));
        assert_eq!(rename(books, &a, "SUPPLIES"), None);
        assert_eq!(books.categories().expect("reads").iter().map(|c| c.1.as_str()).collect::<Vec<_>>(), ["Repairs", "SUPPLIES"]);
    });
}

/// Would fail if a command changed the ledger before the records were stored, or called a change
/// that was dropped saved.
#[test]
fn a_write_that_fails_leaves_records_and_ledger_as_they_were() {
    let mut home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS")]);
    let file_of_records = home.dir.path().join("records").join("records.harvest");
    rusqlite::Connection::open(file_of_records)
        .expect("opens")
        .execute_batch("CREATE TRIGGER t BEFORE INSERT ON journal BEGIN SELECT RAISE(IGNORE); END")
        .expect("set");
    let seen = |books: &mut Books| (books.records().len(), transactions(books, 2025).expect("lists"));
    let before = home.look(|books| {
        let before = seen(books);
        let ask = file(&charge(books, 1_250), used("personal", None));
        assert_eq!(code(&change(books, &ask, Some(2025), None, NOW)), Some(Code::Io));
        assert!(seen(books) == before, "as they were");
        before
    });
    home.restart();
    assert!(home.look(seen) == before, "and in the file");
}

/// Would fail if a paper's own years were told as others, a change of another year were not told,
/// or a paper no longer counted stayed on the list.
#[test]
fn a_paper_that_changed_another_year_is_on_the_list_of_work() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS")]);
    home.look(|books| {
        let later = common::card("1111", Some((2026, 1, 21)), (2026, 2, 20), &[shop(900, (2026, 2, 5), "PRAIRIE GAS")]);
        add(books, 3, &later);
        // What the last commit changed, as if the paper of 2026 had brought it.
        let ask = file(&charge(books, 1_250), used("personal", None));
        let Done::Stored { click, .. } = change(books, &ask, Some(2025), None, NOW) else { panic!("stored") };
        let click = click.and_then(|c| ClickId::parse(&c));
        assert!(crate::intake::other_years(books, &common::doc(1), click.as_ref()).is_none(), "its own year");
        let told = crate::intake::other_years(books, &common::doc(3), click.as_ref()).expect("2025 is not its year");
        assert!(told.changes.iter().all(|c| c.year == 2025));
        let gone = Told { document: Some(common::doc(9).as_str().to_owned()), ..told.clone() };
        let view = todo(books, 2025).expect("a list");
        assert_eq!(with_told(books, view, vec![told.clone(), gone]).also_changed, [told]);
    });
}
