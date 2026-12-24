//! Each changing command once with what it does and once refused, on invented statements.
use super::{tests::{category, charge, code, file, june, shop, used, NOW}, *};
use crate::intake::{common, fixture::Home};
use harvest_core::{
    file::ledger::Books,
    model::{self, Account, Context, Intake, Random},
};

/// Card 1111 in June 2025 with four charges, and card 2222 with one of the same amount as one.
fn two_cards() -> Home {
    let home = june(&[
        shop(1_250, (2025, 6, 2), "PRAIRIE GAS"),
        shop(1_300, (2025, 6, 9), "PRAIRIE GAS"),
        shop(1_400, (2025, 6, 16), "PRAIRIE GAS"),
        shop(3_000, (2025, 6, 17), "CHECK 101"),
        shop(700, (2025, 6, 3), "COPPER MARKET"),
        shop(800, (2025, 6, 4), "COPPER MARKET"),
    ]);
    home.look(|books| {
        let reading = common::card("2222", Some((2025, 5, 21)), (2025, 6, 20), &[shop(700, (2025, 6, 3), "RIVER HARDWARE")]);
        let mut mint = Random;
        let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
        let intake = Intake { file: common::file(2, "other.pdf"), reading: &reading, account: Account::New, pairs: &[], accepted: None, click: None };
        let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
        books.commit(built).expect("commits");
    });
    home
}

fn run(books: &mut Books, ask: Ask) -> Done { change(books, &ask, Some(2025), None, NOW) }

/// The click of a command that must be carried out.
fn stored(books: &mut Books, ask: Ask) -> String {
    match run(books, ask.clone()) {
        Done::Stored { click, .. } => click.unwrap_or_default(),
        other => panic!("{ask:?}: {other:?}"),
    }
}

fn refused_as(books: &mut Books, ask: Ask, why: Code) {
    let records = books.records().len();
    assert_eq!(code(&run(books, ask.clone())), Some(why), "{ask:?}");
    assert_eq!(books.records().len(), records, "nothing is stored: {ask:?}");
}

/// The places of the charge of this amount and text.
fn places(books: &Books, amount: &str, text: &str) -> Vec<&'static str> {
    let found = transactions(books, 2025).expect("lists");
    let row = found.iter().find(|t| t.charge.amount == amount && t.charge.text.as_deref() == Some(text)).expect("the charge");
    let mut kinds: Vec<_> = row.pieces.iter().map(|p| p.place.kind).collect();
    // The parts of a split stand in no order of their own.
    kinds.sort_unstable();
    kinds
}

fn id_of(books: &Books, amount: &str, text: &str) -> String {
    let found = transactions(books, 2025).expect("lists");
    found.iter().find(|t| t.charge.amount == amount && t.charge.text.as_deref() == Some(text)).expect("the charge").charge.id.clone()
}

fn account_of(books: &Books, amount: &str, text: &str) -> String {
    let found = transactions(books, 2025).expect("lists");
    found.iter().find(|t| t.charge.amount == amount && t.charge.text.as_deref() == Some(text)).expect("the charge").charge.account.clone()
}

fn said(books: &Books, kind: &str) -> Vec<SaidView> {
    answers(books).expect("reads").into_iter().filter(|s| s.kind == kind).collect()
}

fn filing_of(charge: &str, used: Used, payee: Option<&str>, offered: bool) -> Ask {
    Ask::File { charges: vec![charge.to_owned()], used, payee: payee.map(str::to_owned), offered }
}

/// Would fail if a filing, a check's payee, an accepted suggestion, moved money, a charge sent
/// back or a split did not reach the figures, or a wrong one were stored.
#[test]
fn what_he_files_stands_where_he_put_it() {
    let home = two_cards();
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let (first, second, third) = (charge(books, 1_250), charge(books, 1_300), charge(books, 1_400));
        let check = charge(books, 3_000);
        stored(books, file(&first, used("personal", None)));
        assert_eq!(places(books, "12.50", "PRAIRIE GAS"), ["personal"]);
        stored(books, file(&second, used("personal", None)));
        refused_as(books, filing_of(&third, used("business", Some(&supplies)), None, true), Code::SuggestionChanged);
        stored(books, filing_of(&third, used("personal", None), None, true));
        assert_eq!(places(books, "14.00", "PRAIRIE GAS"), ["personal"]);

        refused_as(books, file(&check, used("business", Some(&supplies))), Code::Payee);
        stored(books, filing_of(&check, used("business", Some(&supplies)), Some("Invented Person"), false));
        assert_eq!(places(books, "30.00", "CHECK 101"), ["business"]);

        let other = account_of(books, "7.00", "RIVER HARDWARE");
        let moved = Used { used: "transfer".to_owned(), category: None, to: vec![other.clone()] };
        stored(books, file(&first, moved));
        assert_eq!(places(books, "12.50", "PRAIRIE GAS"), ["moved"]);
        stored(books, file(&first, used("review", None)));
        assert_eq!(places(books, "12.50", "PRAIRIE GAS"), ["not_filed"]);
        refused_as(books, file(&first, used("nothing", None)), Code::NotPossible);

        let percent = |p| Split::Percent { percent: p, category: supplies.clone() };
        let split = |split, reason: &str| Ask::Split { charges: vec![first.clone()], split, reason: reason.to_owned() };
        refused_as(books, split(percent(0), "half"), Code::OutOfRange);
        stored(books, split(percent(5_000), "half"));
        assert_eq!(places(books, "12.50", "PRAIRIE GAS"), ["business", "personal"]);
        let part = |used: Used, amount: &str| PartOf { used, amount: amount.to_owned() };
        let parts = |second: &str| Split::Parts(vec![part(used("personal", None), "10.00"), part(used("set_aside", None), second)]);
        refused_as(books, split(parts("2.00"), "two"), Code::SplitSum);
        stored(books, split(parts("2.50"), "two"));
        assert_eq!(places(books, "12.50", "PRAIRIE GAS"), ["personal", "set_aside"]);
        let shown = transactions(books, 2025).expect("lists");
        let filed = shown.iter().find(|t| t.charge.id == first).and_then(|t| t.charge.filed.clone()).expect("how he filed it");
        assert_eq!((filed.used, filed.parts.len()), ("split", 2));
    });
}

/// Would fail if an answer about whose an account is did not reach the figures, an "always" filed
/// nothing, or a yes to another company were stored without its name.
#[test]
fn whose_an_account_is_and_what_a_shop_always_is() {
    let home = two_cards();
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let mine = account_of(books, "12.50", "PRAIRIE GAS");
        let other = account_of(books, "7.00", "RIVER HARDWARE");
        let owns = |account: &str, choice: &str, name: Option<&str>| Owns {
            account: account.to_owned(),
            card: None,
            choice: choice.to_owned(),
            name: name.map(str::to_owned),
        };
        refused_as(books, Ask::Own { accounts: vec![owns(&mine, "neither", None)] }, Code::NotPossible);
        stored(books, Ask::Own { accounts: vec![owns(&mine, "both", None), owns(&other, "other", Some("Invented Holdings"))] });
        assert_eq!(places(books, "7.00", "RIVER HARDWARE"), ["other_books"]);
        let found = said(books, "owner");
        assert_eq!(found.len(), 2);
        assert!(found.iter().any(|s| s.choice == Some("both") && s.name.is_none()));
        assert!(found.iter().any(|s| s.choice == Some("other") && s.name.as_deref() == Some("Invented Holdings")));
        stored(books, Ask::Own { accounts: vec![owns(&other, "other", Some("invented holdings "))] });
        assert_eq!(books.ledger().answers().parties.iter().filter(|p| p.name.contains("nvented")).count(), 1);

        let first = charge(books, 1_250);
        let always = |charge: &str, used| Ask::Always { charge: charge.to_owned(), used };
        stored(books, always(&first, used("business", Some(&supplies))));
        assert_eq!(places(books, "13.00", "PRAIRIE GAS"), ["business"]);
        let (a, b) = (id_of(books, "7.00", "COPPER MARKET"), id_of(books, "8.00", "COPPER MARKET"));
        stored(books, file(&a, used("personal", None)));
        stored(books, file(&b, used("business", Some(&supplies))));
        refused_as(books, always(&a, used("personal", None)), Code::NotOffered);

        stored(books, Ask::OwnReturn { says: false });
        assert_eq!(said(books, "own_return")[0].choice, Some("no"));

        let shown = year(books, 2025).expect("a year");
        assert!(!shown.places.is_empty() && shown.accounts.len() == 2 && shown.categories.len() == 1);
        assert!(!rules(books).expect("rules")[0].filed.is_empty());
        assert_eq!(coverage(books, 2025).expect("coverage").accounts.len(), 2);
        assert_eq!(years(books), [2025]);
    });
}

/// Would fail if one of these were not stored, or could not be read back and taken back.
#[test]
fn what_he_says_of_charges_and_accounts() {
    let home = two_cards();
    home.look(|books| {
        let mine = account_of(books, "12.50", "PRAIRIE GAS");
        let other = account_of(books, "7.00", "RIVER HARDWARE");
        let (gas, market) = (charge(books, 1_250), id_of(books, "7.00", "COPPER MARKET"));
        let theirs = id_of(books, "7.00", "RIVER HARDWARE");

        let paid = |to: Vec<String>| Ask::PaidFrom { charge: gas.clone(), only_this: false, to, not_from: Vec::new() };
        refused_as(books, paid(Vec::new()), Code::NotPossible);
        stored(books, paid(vec![other.clone()]));
        assert_eq!(said(books, "paid_from")[0].to, std::slice::from_ref(&other));

        let join = |b: &str| Ask::Join { a: gas.clone(), b: b.to_owned(), same: true };
        refused_as(books, join(&gas), Code::SameOne);
        stored(books, join(&market));
        assert_eq!(said(books, "join")[0].charges.len(), 2);

        let same = |a: &str, b: &str| Ask::SameMoney { a: a.to_owned(), b: b.to_owned() };
        refused_as(books, same(&gas, &market), Code::NotOnePayment);
        stored(books, same(&market, &theirs));
        assert_eq!(said(books, "same_money").len(), 1);

        refused_as(books, Ask::NotSame { pairs: vec![[gas.clone(), gas.clone()]] }, Code::NotOnePayment);
        stored(books, Ask::NotSame { pairs: vec![[market.clone(), theirs.clone()]] });
        assert_eq!((said(books, "not_same").len(), said(books, "same_money").len()), (1, 0));

        let none = |from: &str, to: &str| Ask::NoStatement { account: mine.clone(), from: from.to_owned(), to: Some(to.to_owned()) };
        refused_as(books, none("2025-03-01", "2025-02-01"), Code::DaysReversed);
        stored(books, none("2025-02-01", "2025-02-28"));
        assert_eq!(coverage(books, 2025).expect("coverage").said.len(), 1);

        // Taken back by its own id, long after the click.
        let answer = said(books, "no_statement")[0].answer.clone();
        refused_as(books, Ask::TakeBack { answers: vec!["x".to_owned()] }, Code::NotThere);
        stored(books, Ask::TakeBack { answers: vec![answer] });
        assert!(coverage(books, 2025).expect("coverage").said.is_empty());
    });
}

/// Would fail if a name, a category, an undo or a removal did not show.
#[test]
fn names_and_taking_back() {
    let home = two_cards();
    home.look(|books| {
        let supplies = category(books, "Supplies");
        refused_as(books, Ask::Category { name: "Rent".to_owned(), kind: "other".to_owned() }, Code::NotPossible);
        let rename = |name: &str| Ask::Rename { id: supplies.clone(), name: name.to_owned() };
        stored(books, rename("Repairs"));
        assert_eq!(year(books, 2025).expect("a year").categories[0].name, "Repairs");
        category(books, "Rent");
        refused_as(books, rename("rent"), Code::NameTaken);

        let first = charge(books, 1_250);
        let click = stored(books, file(&first, used("personal", None)));
        stored(books, Ask::Undo { click });
        assert_eq!(places(books, "12.50", "PRAIRIE GAS"), ["not_filed"]);
        refused_as(books, Ask::Undo { click: "x".to_owned() }, Code::NotThere);

        refused_as(books, Ask::Remove { document: "x".to_owned() }, Code::NotThere);
        stored(books, Ask::Remove { document: common::doc(2).as_str().to_owned() });
        assert_eq!(transactions(books, 2025).expect("lists").len(), 6);
        let gone = format!("urn:harvest:t/{}", "0".repeat(32));
        refused_as(books, Ask::ThatPayment { charge: gone.clone(), with: gone }, Code::NotThere);
    });
}

/// Would fail if a text could be blank or of any length, or anything were stored of one that is.
#[test]
fn what_he_types_has_a_length() {
    let home = two_cards();
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let account = account_of(books, "12.50", "PRAIRIE GAS");
        let new = |name: String| Ask::Category { name, kind: "expense".to_owned() };
        refused_as(books, new("  ".to_owned()), Code::NameBlank);
        refused_as(books, new("é".repeat(NAME + 1)), Code::NameLong);
        refused_as(books, Ask::Rename { id: supplies.clone(), name: "a".repeat(NAME + 1) }, Code::NameLong);
        let other = |name: String| Ask::Own {
            accounts: vec![Owns { account: account.clone(), card: None, choice: "other".to_owned(), name: Some(name) }],
        };
        refused_as(books, other(String::new()), Code::NameBlank);
        refused_as(books, other("a".repeat(NAME + 1)), Code::NameLong);
        stored(books, new("é".repeat(NAME)));

        let check = charge(books, 3_000);
        let paid = |payee: String| filing_of(&check, used("business", Some(&supplies)), Some(&payee), false);
        refused_as(books, paid(" ".to_owned()), Code::Payee);
        refused_as(books, paid("a".repeat(PAYEE + 1)), Code::PayeeLong);
        stored(books, paid("a".repeat(PAYEE)));

        let first = charge(books, 1_250);
        let split = |reason: String| Ask::Split {
            charges: vec![first.clone()],
            split: Split::Percent { percent: 5_000, category: supplies.clone() },
            reason,
        };
        refused_as(books, split(String::new()), Code::ReasonNeeded);
        refused_as(books, split("a".repeat(REASON + 1)), Code::ReasonLong);
        stored(books, split("a".repeat(REASON)));
    });
}
