//! Task 3 of `docs/specs/W3-screens.md` on invented records: what one payment's page is told (A4),
//! and mending a value that was read wrongly (A6).
use super::{
    tests::{add, category, charge, code, file, june, shop, used, NOW},
    *,
};
use crate::intake::{common, fixture::Home};
use harvest_core::{
    file::ledger::Books,
    model::{self, Account, Context, Intake, Pair, Random, Which},
};
use std::collections::HashSet;

fn run(books: &mut Books, year: i32, ask: &Ask, now: i64) -> Done {
    change(books, ask, Some(year), None, now)
}

/// The click of a command that must be carried out.
fn stored(books: &mut Books, ask: Ask) -> String {
    match run(books, 2025, &ask, NOW) {
        Done::Stored { click, .. } => click.unwrap_or_default(),
        other => panic!("{ask:?}: {other:?}"),
    }
}

fn mend(charge: &str, amount: Option<&str>, date: Option<&str>, reason: &str) -> Ask {
    let own = str::to_owned;
    Ask::Correct { charge: own(charge), amount: amount.map(own), date: date.map(own), reason: own(reason) }
}

fn view(books: &Books, id: &str) -> DetailView {
    detail(books, id, &HashSet::new()).expect("the detail")
}

fn places(books: &Books, id: &str) -> Vec<(&'static str, Option<&'static str>, String)> {
    view(books, id).tx.pieces.into_iter().map(|p| (p.place.kind, p.place.why, p.amount)).collect()
}

fn kinds(books: &Books, id: &str) -> Vec<(&'static str, i64, Option<i64>)> {
    view(books, id).history.into_iter().map(|a| (a.kind, a.at, a.gone)).collect()
}

/// A statement of a card he has no paper of yet.
fn another(books: &mut Books, reading: &harvest_core::read::Reading) {
    let mut mint = Random;
    let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
    let file = common::file(2, "other.pdf");
    let intake = Intake { file, reading, account: Account::New, pairs: &[], accepted: None, click: None };
    let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
    books.commit(built).expect("commits");
}

/// A yearly report of the same card, whose line he says is the payment of June.
fn report_says(books: &mut Books, n: u8, cents: i64, kept: &str) {
    let mut mint = Random;
    let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
    let reading = common::report("1111", 2025, &[common::posted(cents, (2025, 6, 2))]);
    let kept = harvest_core::model::ids::TransactionId::parse(kept).expect("an id");
    let account = Account::Existing(books.ledger().row(&kept).expect("the row").account.clone());
    let pairs = [(Which::Line(1), Pair::With(kept))];
    let intake = Intake { file: common::file(n, "year.pdf"), reading: &reading, account, pairs: &pairs, accepted: None, click: None };
    let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
    books.commit(built).expect("commits");
}

/// Would fail if an answer were missing, one taken back were not marked with the time it was taken
/// back, or a time were not that of the stored click.
#[test]
fn the_history_is_complete() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS")]);
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let id = charge(books, 1_250);
        let step = |books: &mut Books, ask: Ask, now: i64| assert_eq!(code(&run(books, 2025, &ask, now)), None, "{ask:?}");
        step(books, file(&id, used("personal", None)), NOW + 1);
        let split = Split::Percent { percent: 5_000, category: supplies.clone() };
        step(books, Ask::Split { charges: vec![id.clone()], split, reason: "half".to_owned() }, NOW + 2);
        step(books, mend(&id, Some("13.00"), Some("2025-06-04"), "misread"), NOW + 3);
        let split = view(books, &id).history.iter().find(|a| a.at == NOW + 2).expect("the split").answer.clone();
        step(books, Ask::TakeBack { answers: vec![split] }, NOW + 4);

        let found = view(books, &id);
        let mut shown: Vec<_> = kinds(books, &id);
        assert_eq!(shown.len(), 4);
        shown[..2].sort();
        assert_eq!(shown, [("amount", NOW + 3, None), ("date", NOW + 3, None), ("filed", NOW + 2, Some(NOW + 4)), ("filed", NOW + 1, None)]);
        let halved = found.history[2].filed.as_ref().expect("how");
        assert_eq!((halved.used, halved.parts.len(), found.history[2].reason.as_deref()), ("split", 2, Some("half")));
        assert_eq!(found.history[3].filed.as_ref().map(|f| f.used), Some("personal"));
        let mended: Vec<_> = found.history[..2].iter().map(|a| (a.amount.as_deref(), a.date.as_deref(), a.reason.as_deref())).collect();
        assert!(mended.contains(&(Some("13.00"), None, Some("misread"))) && mended.contains(&(None, Some("2025-06-04"), Some("misread"))));
        // The values of the file stand beside what he mended.
        assert_eq!((found.tx.charge.amount.as_str(), found.tx.charge.date.as_str()), ("13.00", "2025-06-04"));
        assert_eq!((found.printed.amount.as_str(), found.printed.date.as_deref()), ("12.50", Some("2025-06-02")));
        let on_file = &found.files[0];
        assert_eq!((on_file.amount.as_str(), on_file.date.as_deref(), on_file.read), ("12.50", Some("2025-06-02"), NOW));
        assert!(matches!(on_file.amount_at, Some(At::Page { page: 1, .. })));
        assert_eq!(places(books, &id), [("personal", None, "13.00".to_owned())], "the filing before the split holds again");
    });
}

/// Would fail if a number of seven digits or more left the core in a text of the payment or a name
/// of a file, or a fee were given a day.
#[test]
fn no_whole_number_leaves_and_a_fee_has_no_day() {
    let home = Home::new();
    home.look(|books| {
        let lines = [shop(1_250, (2025, 6, 2), "TRANSFER TO 000123456789"), common::fee(300)];
        add(books, 1, &common::card("1111", Some((2025, 5, 21)), (2025, 6, 20), &lines));
        let moved = view(books, &charge(books, 1_250));
        assert_eq!(moved.tx.charge.text.as_deref(), Some("TRANSFER TO \u{2026}6789"));
        let fee = view(books, &charge(books, 300));
        let file = &fee.files[0];
        assert_eq!((&file.date, &file.date_at, &fee.printed.date), (&None, &None, &None));
        assert!(file.amount_at.is_some() && file.whole.is_some());
        for gone in ["", "nothing", "urn:harvest:t/00000000000000000000000000000000"] {
            assert_eq!(detail(books, gone, &HashSet::new()).err(), Some(Code::NotThere));
        }
    });
}

/// Would fail if `correct` could not settle two files that print different amounts, or its undo
/// did not bring the question back.
#[test]
fn two_files_that_disagree_are_settled() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS")]);
    home.look(|books| {
        let id = charge(books, 1_250);
        report_says(books, 2, 1_300, &id);
        let before = places(books, &id);
        assert_eq!(before, [("held", Some("sources_disagree"), before[0].2.clone())]);
        let files = view(books, &id).files;
        let mut amounts: Vec<&str> = files.iter().map(|f| f.amount.as_str()).collect();
        amounts.sort_unstable();
        assert_eq!(amounts, ["12.50", "13.00"]);
        let pairing = view(books, &id).history;
        assert_eq!(pairing[0].kind, "same_file_payment");
        assert_eq!(pairing[0].other.as_ref().map(|o| (o.amount.as_str(), o.date.as_str())), Some(("13.00", "2025-06-02")));

        let click = stored(books, mend(&id, Some("13.00"), None, "Taken from year.pdf."));
        assert_eq!(places(books, &id), [("not_filed", None, "13.00".to_owned())]);
        stored(books, Ask::Undo { click });
        assert_eq!(places(books, &id), before);
    });
}

/// Would fail if a command without a reason, with nothing to mend or with a value that is none
/// stored anything.
#[test]
fn a_mend_that_cannot_be_is_refused() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS")]);
    home.look(|books| {
        let id = charge(books, 1_250);
        let records = books.records().len();
        let long = "x".repeat(REASON + 1);
        let gone = "urn:harvest:t/00000000000000000000000000000000";
        for (ask, why) in [
            (mend(&id, Some("13.00"), None, "  "), Code::ReasonNeeded),
            (mend(&id, Some("13.00"), None, &long), Code::ReasonLong),
            (mend(&id, None, None, "why"), Code::NotPossible),
            (mend(&id, Some("13"), None, "why"), Code::OutOfRange),
            (mend(&id, Some("99999999999.00"), None, "why"), Code::OutOfRange),
            (mend(&id, None, Some("2025-02-30"), "why"), Code::OutOfRange),
            (mend(&id, None, Some("yesterday"), "why"), Code::OutOfRange),
            (mend(gone, Some("13.00"), None, "why"), Code::NotThere),
        ] {
            assert_eq!(code(&run(books, 2025, &ask, NOW)), Some(why), "{ask:?}");
        }
        assert_eq!(books.records().len(), records);
    });
}

/// Would fail if a day moved into a year he has begun were stored before he has read what it does
/// there, or one click did not undo it.
#[test]
fn a_date_moved_to_another_year_asks_first() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS")]);
    home.look(|books| {
        another(books, &common::card("2222", Some((2024, 5, 21)), (2024, 6, 20), &[shop(700, (2024, 6, 2), "COPPER MARKET")]));
        let supplies = category(books, "Supplies");
        let old = books.ledger().rows(2024)[0].id.as_str().to_owned();
        let filed = change(books, &file(&old, used("personal", None)), Some(2024), None, NOW);
        assert_eq!(code(&filed), None);
        let id = charge(books, 1_250);
        stored(books, file(&id, used("business", Some(&supplies))));

        let ask = mend(&id, None, Some("2024-12-30"), "The year was read wrongly.");
        let records = books.records().len();
        let Done::Also { changes, seen, .. } = run(books, 2025, &ask, NOW) else { panic!("asks first") };
        assert!(!changes.is_empty() && changes.iter().all(|c| c.year == 2024), "{changes:?}");
        assert_eq!(books.records().len(), records);
        let Done::Stored { click: Some(click), changed, .. } = change(books, &ask, Some(2025), Some(&seen), NOW) else { panic!("stored") };
        assert!(changed.iter().any(|c| c.year == 2025) && changed.iter().any(|c| c.year == 2024));
        assert_eq!((books.ledger().rows(2025).len(), books.ledger().rows(2024).len()), (0, 2));
        assert_eq!(view(books, &id).files[0].date.as_deref(), Some("2025-06-02"), "the file says what it says");
        assert_eq!(code(&change(books, &Ask::Undo { click: click.clone() }, Some(2024), None, NOW)), None, "2025 is empty of his filings");
        assert_eq!((books.ledger().rows(2025).len(), places(books, &id)[0].0), (1, "business"));
    });
}

/// Would fail if an amount the statement's own total contradicts were refused or changed what the
/// statement says, or one undo did not restore every figure.
#[test]
fn an_amount_against_the_statement_total_is_his_to_say() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS"), shop(700, (2025, 6, 9), "COPPER MARKET")]);
    home.look(|books| {
        let id = charge(books, 1_250);
        stored(books, file(&id, used("personal", None)));
        let before = year(books, 2025).expect("a year");
        let click = stored(books, mend(&id, Some("913.70"), None, "misread"));
        assert_eq!(places(books, &id), [("personal", None, "913.70".to_owned())]);
        assert_eq!(view(books, &id).printed.amount, "12.50");
        let after = year(books, 2025).expect("a year");
        assert_eq!((after.papers, after.sorted), (before.papers, before.sorted));
        stored(books, Ask::Undo { click });
        assert_eq!(year(books, 2025).expect("a year"), before);
    });
}

/// Would fail if a split kept its old parts over a new amount, or one undo did not bring it back.
#[test]
fn an_amount_mended_under_a_split_is_asked_again() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS")]);
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let id = charge(books, 1_250);
        let split = Split::Percent { percent: 5_000, category: supplies };
        stored(books, Ask::Split { charges: vec![id.clone()], split, reason: "half".to_owned() });
        let before = places(books, &id);
        let click = stored(books, mend(&id, Some("13.00"), None, "misread"));
        assert_eq!(places(books, &id), [("held", Some("split_differs"), "13.00".to_owned())]);
        stored(books, Ask::Undo { click });
        assert_eq!(places(books, &id), before);
    });
}

/// Would fail if a payment matched with a row of a bank were counted twice, or not at all, once
/// an amount of the pair is mended, or one undo did not restore both.
#[test]
fn a_matched_payment_after_a_mend() {
    let home = june(&[shop(5_000, (2025, 6, 3), "PAYPAL *SHOP ALDER")]);
    home.look(|books| {
        let lines = [shop(5_000, (2025, 6, 2), "ANN ASH")];
        another(books, &common::card_as("pay-list", Some("7777"), Some((2025, 5, 21)), (2025, 6, 20), &lines));
        let id_of = |books: &Books, text: &str| {
            let rows = books.ledger().rows(2025);
            rows.iter().find(|r| r.texts[0] == text).expect("the row").id.as_str().to_owned()
        };
        let (bank, app) = (id_of(books, "PAYPAL *SHOP ALDER"), id_of(books, "ANN ASH"));
        let owns = |account| Owns { account, card: None, choice: "both".to_owned(), name: None };
        let accounts = [&bank, &app].map(|id| view(books, id).tx.charge.account);
        stored(books, Ask::Own { accounts: accounts.clone().map(owns).to_vec() });
        stored(books, Ask::PaidFrom { charge: app.clone(), only_this: false, to: vec![accounts[0].clone()], not_from: vec![] });
        stored(books, Ask::SameMoney { a: app.clone(), b: bank.clone() });
        let both = |books: &Books| [places(books, &app), places(books, &bank)];
        let before = both(books);
        let row = |kind, amount: &str| vec![(kind, None, amount.to_owned())];
        assert_eq!(before, [row("not_filed", "50.00"), row("twin", "50.00")]);
        assert_eq!(view(books, &app).history[0].kind, "same_money");
        // Counted once, at the app's row: the bank's amount is not what counts.
        for (id, after) in [(&app, ["55.00", "50.00"]), (&bank, ["50.00", "55.00"])] {
            let click = stored(books, mend(id, Some("55.00"), None, "misread"));
            assert_eq!(both(books), [row("not_filed", after[0]), row("twin", after[1])]);
            stored(books, Ask::Undo { click });
            assert_eq!(both(books), before);
        }
    });
}

/// Would fail if the history left out "not the same" or "paid another way".
#[test]
fn the_answers_about_two_payments_are_in_the_history() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS")]);
    home.look(|books| {
        another(books, &common::card("2222", Some((2025, 5, 21)), (2025, 6, 20), &[shop(1_250, (2025, 6, 3), "PRAIRIE GAS")]));
        let ids: Vec<String> = books.ledger().rows(2025).iter().map(|r| r.id.as_str().to_owned()).collect();
        let account = view(books, &ids[1]).tx.charge.account;
        stored(books, Ask::PaidFrom { charge: ids[0].clone(), only_this: true, to: vec![account], not_from: vec![] });
        stored(books, Ask::NotSame { pairs: vec![[ids[0].clone(), ids[1].clone()]] });
        let found = view(books, &ids[0]).history;
        assert_eq!(found.iter().map(|a| a.kind).collect::<Vec<_>>(), ["not_same", "paid_from"]);
        assert_eq!(found[0].other.as_ref().map(|o| o.id.as_str()), Some(ids[1].as_str()));
    });
}
