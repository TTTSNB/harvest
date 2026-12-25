//! Each changing command once with what it does and once refused, on invented statements.
use super::{tests::{category, charge, code, file, june, shop, used, NOW}, *};
use crate::intake::{common, fixture::Home};
use harvest_core::{
    file::ledger::{Books, Changed, What},
    model::{self, Account, Context, Intake, Pair, Random, Undo, Which, WriteError},
    money::Money,
    read::Kind,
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
        let split = |split, reason: &str| Ask::Split { charges: vec![first.clone()], split, reason: reason.to_owned(), payee: None };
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
            payee: None,
        };
        refused_as(books, split(String::new()), Code::ReasonNeeded);
        refused_as(books, split("a".repeat(REASON + 1)), Code::ReasonLong);
        stored(books, split("a".repeat(REASON)));
    });
}

/// Would fail if a check could not be split with a business part by naming who it was written to
/// in the same click, were split without the name, or the name stayed after the undo.
#[test]
fn a_check_is_split_when_the_same_click_names_who_it_was_written_to() {
    let home = two_cards();
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let check = charge(books, 3_000);
        let split = |payee: Option<&str>| Ask::Split {
            charges: vec![check.clone()],
            split: Split::Percent { percent: 5_000, category: supplies.clone() },
            reason: "half".to_owned(),
            payee: payee.map(str::to_owned),
        };
        let payee_of = |books: &Books| transactions(books, 2025).expect("lists").into_iter().find(|t| t.charge.id == check).and_then(|t| t.payee);
        refused_as(books, split(None), Code::Payee);
        refused_as(books, split(Some("  ")), Code::Payee);
        refused_as(books, split(Some(&"a".repeat(PAYEE + 1))), Code::PayeeLong);
        assert_eq!(places(books, "30.00", "CHECK 101"), ["not_filed"]);
        let click = stored(books, split(Some("Invented Person")));
        assert_eq!((places(books, "30.00", "CHECK 101"), payee_of(books).as_deref()), (vec!["business", "personal"], Some("Invented Person")));
        stored(books, Ask::Undo { click });
        assert_eq!((places(books, "30.00", "CHECK 101"), payee_of(books)), (vec!["not_filed"], None));
        // No business part: no name is needed, as today.
        let parts = Split::Parts(vec![
            PartOf { used: used("personal", None), amount: "10.00".to_owned() },
            PartOf { used: used("set_aside", None), amount: "20.00".to_owned() },
        ]);
        stored(books, Ask::Split { charges: vec![check.clone()], split: parts, reason: "two".to_owned(), payee: None });
        assert_eq!(places(books, "30.00", "CHECK 101"), ["personal", "set_aside"]);
    });
}

/// A card with this ending and these lines, filed as an account of its own.
fn another_card(books: &mut Books, n: u8, ending: &str, lines: &[common::Ln]) {
    let reading = common::card(ending, Some((2025, 5, 21)), (2025, 6, 20), lines);
    let mut mint = Random;
    let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
    let intake = Intake { file: common::file(n, "card.pdf"), reading: &reading, account: Account::New, pairs: &[], accepted: None, click: None };
    let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
    books.commit(built).expect("commits");
}

/// Would fail if a charge on hold could not be filed, or filing it left it on hold.
#[test]
fn a_charge_on_hold_is_filed_and_counts_as_he_says() {
    let home = june(&[common::Ln { kind: Kind::Payment, ..shop(-5_000, (2025, 6, 4), "PAYMENT RECEIVED") }]);
    home.look(|books| {
        let transfer = common::Ln { kind: Kind::BalanceTransfer, ..shop(5_000, (2025, 6, 3), "BALANCE TRANSFER TO 1111") };
        another_card(books, 2, "2222", &[transfer]);
        let held = |books: &Books| {
            let found = todo(books, 2025).expect("a list");
            found.then.iter().filter(|i| i.code == Code::FiledButMoved).count()
        };
        let moved = id_of(books, "50.00", "BALANCE TRANSFER TO 1111");
        assert_eq!((places(books, "50.00", "BALANCE TRANSFER TO 1111"), held(books)), (vec!["moved"], 0));
        stored(books, file(&moved, used("personal", None)));
        assert_eq!((places(books, "50.00", "BALANCE TRANSFER TO 1111"), held(books)), (vec!["held"], 1));
        // "Right, do not count it here."
        stored(books, file(&moved, used("transfer", None)));
        assert_eq!((places(books, "50.00", "BALANCE TRANSFER TO 1111"), held(books)), (vec!["moved"], 0));
    });
}

/// Would fail if a choice he can make were taken for no choice, or an accepted suggestion of the
/// business, or of a shop never filed, were stored wrongly.
#[test]
fn every_choice_of_a_command_is_taken() {
    let home = two_cards();
    home.look(|books| {
        for (name, kind) in [("Rents", "income"), ("Deposits", "not_counted")] {
            stored(books, Ask::Category { name: name.to_owned(), kind: kind.to_owned() });
        }
        let kinds: Vec<_> = year_categories(books);
        assert_eq!(kinds, ["not_counted", "income"]);

        let mine = account_of(books, "12.50", "PRAIRIE GAS");
        let owns = |choice: &str| Ask::Own {
            accounts: vec![Owns { account: mine.clone(), card: None, choice: choice.to_owned(), name: None }],
        };
        stored(books, owns("personal"));
        assert_eq!(places(books, "12.50", "PRAIRIE GAS"), ["personal"]);
        stored(books, owns("business"));
        assert_eq!(said(books, "owner").last().and_then(|s| s.choice), Some("business"));

        let supplies = category(books, "Supplies");
        let business = || used("business", Some(&supplies));
        let (first, second, third) = (charge(books, 1_250), charge(books, 1_300), charge(books, 1_400));
        refused_as(books, filing_of(&first, business(), None, true), Code::SuggestionChanged);
        stored(books, file(&first, business()));
        stored(books, file(&second, business()));
        stored(books, filing_of(&third, business(), None, true));
        assert_eq!(places(books, "14.00", "PRAIRIE GAS"), ["business"]);
    });
}

fn year_categories(books: &Books) -> Vec<&'static str> {
    year(books, 2025).expect("a year").categories.iter().map(|c| c.kind).collect()
}

/// Would fail if a new rule for moved money forgot the accounts of the old one, a shop could not be
/// asked about each time, or a second rule for a check were stored beside the first.
#[test]
fn rules_for_moved_money_and_for_asking() {
    let home = two_cards();
    home.look(|books| {
        another_card(books, 3, "3333", &[shop(100, (2025, 6, 5), "LAKE LENDING")]);
        let mine = account_of(books, "12.50", "PRAIRIE GAS");
        let second = account_of(books, "7.00", "RIVER HARDWARE");
        let third = account_of(books, "1.00", "LAKE LENDING");
        let market = id_of(books, "7.00", "COPPER MARKET");
        let always = |charge: &str, used| Ask::Always { charge: charge.to_owned(), used };
        let to = |account: &str| Used { used: "transfer".to_owned(), category: None, to: vec![account.to_owned()] };
        refused_as(books, always(&market, to(&mine)), Code::NotOnePayment);
        stored(books, always(&market, to(&second)));
        stored(books, always(&market, to(&third)));
        let found = rules(books).expect("rules");
        assert_eq!((found.len(), found[0].to.len()), (1, 2));
        stored(books, always(&market, used("review", None)));
        assert_eq!(rules(books).expect("rules")[0].used, "review");

        let check = charge(books, 3_000);
        stored(books, always(&check, used("review", None)));
        refused_as(books, always(&check, used("review", None)), Code::RuleThere);
    });
}

/// Would fail if one of these were stored, or answered with words of another fault.
#[test]
fn what_cannot_be_done_says_why() {
    let home = two_cards();
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let (first, second) = (charge(books, 1_250), charge(books, 1_300));
        let theirs = id_of(books, "7.00", "RIVER HARDWARE");
        refused_as(books, Ask::ThatPayment { charge: first.clone(), with: first.clone() }, Code::SameOne);
        refused_as(books, Ask::SameMoney { a: first.clone(), b: theirs }, Code::NotEqual);

        let part = |amount: &str| PartOf { used: used("personal", None), amount: amount.to_owned() };
        let split = |charges: Vec<String>, parts| Ask::Split { charges, split: Split::Parts(parts), reason: "two".to_owned(), payee: None };
        refused_as(books, split(vec![first.clone(), second], vec![part("6.25"), part("6.25")]), Code::NotPossible);
        refused_as(books, split(vec![first.clone()], vec![part("12.50"), part("0.00")]), Code::SplitZero);
        refused_as(books, split(vec![first.clone()], vec![part("twelve"), part("0.50")]), Code::OutOfRange);
        let half = Split::Percent { percent: 5_000, category: supplies };
        refused_as(books, Ask::Split { charges: vec![first], split: half, reason: " ".to_owned(), payee: None }, Code::ReasonNeeded);

        let account = account_of(books, "12.50", "PRAIRIE GAS");
        let none = |from: &str| Ask::NoStatement { account: account.clone(), from: from.to_owned(), to: None };
        refused_as(books, none("2025-02-30"), Code::OutOfRange);
        refused_as(books, none("soon"), Code::OutOfRange);

        stored(books, none("2025-02-01"));
        let answer = said(books, "no_statement")[0].answer.clone();
        stored(books, Ask::TakeBack { answers: vec![answer.clone()] });
        refused_as(books, Ask::TakeBack { answers: vec![answer] }, Code::WrongState);
    });
}

/// Would fail if the two figures beside the places were left out of what changed, or a full disk
/// were told as another fault.
#[test]
fn what_changed_and_why_it_was_not_stored() {
    let names = Names { categories: Vec::new(), accounts: Vec::new() };
    let cents = Money::from_cents;
    let changed = [
        Changed { year: 2024, what: What::YouAndBusiness(cents(0), cents(500)) },
        Changed { year: 2025, what: What::OnTheWay(cents(700), cents(0)) },
    ];
    let shown = figures(&changed, &names);
    let found: Vec<_> = shown.iter().map(|c| (c.year, c.place.kind, c.before.amount.as_str(), c.after.amount.as_str())).collect();
    assert_eq!(found, [(2024, "you_and_business", "0.00", "5.00"), (2025, "on_the_way", "7.00", "0.00")]);

    let full = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL), None);
    let code = super::change::write_code;
    assert_eq!(code(&WriteError::Journal(full.into())), Code::DiskFull);
    assert_eq!(code(&WriteError::Rejected(Vec::new())), Code::NotStored);
    assert_eq!(code(&WriteError::Stale), Code::WrongState);
    assert_eq!(code(&WriteError::Broken), Code::Io);
    let ahead = super::change::preview_code;
    assert_eq!(ahead(&WriteError::Graph("an invented total".to_owned())), Code::NotStored);
    assert_eq!(ahead(&WriteError::Broken), Code::Io);
}

/// Two payments of an app, each a day before its row on card 1111, more than a fortnight apart,
/// and his word that the app takes from that card.
fn an_app_and_its_bank() -> Home {
    let home = june(&[shop(5_000, (2025, 6, 3), "PAYPAL *SHOP ALDER"), shop(6_000, (2025, 6, 20), "PAYPAL *SHOP BIRCH")]);
    home.look(|books| {
        let lines = [shop(5_000, (2025, 6, 2), "ANN ASH"), shop(6_000, (2025, 6, 19), "BEA BIRCH")];
        let reading = common::card_as("pay-list", Some("7777"), Some((2025, 5, 21)), (2025, 6, 20), &lines);
        let mut mint = Random;
        let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
        let intake = Intake { file: common::file(2, "app.pdf"), reading: &reading, account: Account::New, pairs: &[], accepted: None, click: None };
        let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
        books.commit(built).expect("commits");
        let bank = account_of(books, "50.00", "PAYPAL *SHOP ALDER");
        let app = account_of(books, "50.00", "ANN ASH");
        let owns = |account: String| Owns { account, card: None, choice: "both".to_owned(), name: None };
        stored(books, Ask::Own { accounts: vec![owns(bank.clone()), owns(app)] });
        let charge = id_of(books, "50.00", "ANN ASH");
        stored(books, Ask::PaidFrom { charge, only_this: false, to: vec![bank], not_from: Vec::new() });
    });
    home
}

fn held_charges(books: &Books) -> usize {
    let found = transactions(books, 2025).expect("lists");
    found.iter().filter(|t| t.pieces.iter().any(|p| p.place.kind == "held")).count()
}

/// The one question of the app, and the ids of its two rows.
fn app_question(books: &Books) -> (AppName, [String; 2]) {
    let mut asked = todo(books, 2025).expect("a list").app_names;
    assert_eq!(asked.len(), 1);
    let one = asked.remove(0);
    let pair = [one.example[0].id.clone(), one.example[1].id.clone()];
    (one, pair)
}

/// Would fail if the question did not appear, a charge it stands for were also asked elsewhere,
/// "yes" taught nothing about the other payment, or taking it back did not bring the question back.
#[test]
fn yes_to_who_carries_an_apps_payments_frees_what_it_can() {
    let home = an_app_and_its_bank();
    home.look(|books| {
        let (one, [a, b]) = app_question(books);
        let texts = [("50.00", "ANN ASH"), ("60.00", "BEA BIRCH"), ("50.00", "PAYPAL *SHOP ALDER"), ("60.00", "PAYPAL *SHOP BIRCH")];
        let rows = texts.map(|(amount, text)| id_of(books, amount, text));
        // Either payment may be the example, with its own row at the bank.
        assert!([[&rows[0], &rows[2]], [&rows[1], &rows[3]]].contains(&[&a, &b]), "{one:?}");
        assert_eq!((one.carrier.as_str(), one.frees), ("PAYPAL", 4));
        assert_eq!(one.app, account_of(books, "50.00", "ANN ASH"));
        assert_eq!(one.account, account_of(books, "50.00", "PAYPAL *SHOP ALDER"));
        assert_eq!(held_charges(books), 4);
        let view = todo(books, 2025).expect("a list");
        let grouped = view.suggested.iter().chain(&view.groups).flat_map(|g| &g.charges);
        let listed = view.first.iter().chain(&view.then).flat_map(|i| &i.charges);
        assert!(listed.chain(grouped).all(|c| !rows.contains(&c.id)), "asked once only");

        stored(books, Ask::SameMoney { a, b });
        assert!(todo(books, 2025).expect("a list").app_names.is_empty());
        // The payment of the 2nd follows from either answer. That of the 19th is too near the end of
        // the papers: unless he answered it himself, it waits for the next one, and stays listed.
        assert_eq!(places(books, "50.00", "PAYPAL *SHOP ALDER"), ["twin"]);
        let himself = one.example[0].amount == "60.00";
        assert_eq!(held_charges(books), if himself { 0 } else { 2 });
        let late = (places(books, "60.00", "PAYPAL *SHOP BIRCH"), places(books, "60.00", "BEA BIRCH"));
        assert_eq!((late.0[0], late.1[0]), if himself { ("twin", "not_filed") } else { ("held", "held") });

        let answer = said(books, "same_money")[0].answer.clone();
        stored(books, Ask::TakeBack { answers: vec![answer] });
        assert_eq!((app_question(books).0.frees, held_charges(books)), (4, 4));
    });
}

/// Would fail if "no" joined the two, asked the same pair again, or could not be taken back.
#[test]
fn no_keeps_them_apart_and_is_not_asked_again() {
    let home = an_app_and_its_bank();
    home.look(|books| {
        let (_, first) = app_question(books);
        let apart = |pair: &[String; 2]| Ask::NotSame { pairs: vec![pair.clone()] };
        stored(books, apart(&first));
        let (next, second) = app_question(books);
        assert!(second != first && next.frees == 2);
        assert_ne!(places(books, "50.00", "PAYPAL *SHOP ALDER"), ["twin"]);
        let click = stored(books, apart(&second));
        assert!(todo(books, 2025).expect("a list").app_names.is_empty());

        stored(books, Ask::Undo { click });
        assert_eq!(app_question(books).1, second);
        let answer = said(books, "not_same")[0].answer.clone();
        stored(books, Ask::TakeBack { answers: vec![answer] });
        assert_eq!((app_question(books).1, app_question(books).0.frees), (first, 4));
    });
}

/// Would fail if "none of these" left a pair of the question to be asked again.
#[test]
fn none_of_these_refuses_every_pair_shown() {
    let home = an_app_and_its_bank();
    home.look(|books| {
        let (one, first) = app_question(books);
        let pairs: Vec<[String; 2]> = one.pairs.iter().map(|[a, b]| [a.id.clone(), b.id.clone()]).collect();
        assert_eq!((pairs.len(), &pairs[0]), (2, &first));
        let done = run(books, Ask::NotSame { pairs });
        assert!(matches!(done, Done::Stored { click: Some(_), .. }), "{done:?}");
        assert!(todo(books, 2025).expect("a list").app_names.is_empty());
        assert_eq!(said(books, "not_same").len(), 2);
    });
}

/// Would fail if a charge waiting for a question about its file did not lead to that file.
#[test]
fn a_charge_waiting_for_its_files_question_names_the_file() {
    let home = june(&[common::made(800, (2025, 6, 3))]);
    home.look(|books| {
        let there = books.ledger().rows(2025)[0].id.clone();
        let account = books.ledger().rows(2025)[0].account.clone();
        let reading = common::report("1111", 2025, &[common::posted(800, (2025, 6, 5))]);
        let pairs = [(Which::Line(1), Pair::With(there))];
        let mut mint = Random;
        let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
        let file = common::file(2, "year.pdf");
        let intake = Intake { file, reading: &reading, account: Account::Existing(account), pairs: &pairs, accepted: None, click: None };
        let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
        let answers = built.answers().to_vec();
        books.commit(built).expect("commits");
        let said = answers.last().cloned().expect("his word");
        let built = model::undo_change(books, Undo::Answers(std::slice::from_ref(&said)), &mut cx).expect("takes it back");
        books.commit(built).expect("commits");
        let view = todo(books, 2025).expect("a list");
        let item = view.then.iter().find(|i| i.code == Code::FileQuestion).expect("asked");
        let files: Vec<String> = [common::doc(1), common::doc(2)].iter().map(|d| d.as_str().to_owned()).collect();
        assert!(item.document.as_ref().is_some_and(|d| files.contains(d)), "{item:?}");
    });
}

// ---- what taking an answer back does: the sentences of Settings say it, and these prove it ----

fn back(books: &mut Books, kind: &str) {
    let answer = said(books, kind)[0].answer.clone();
    stored(books, Ask::TakeBack { answers: vec![answer] });
}

fn owns(account: &str, choice: &str) -> Owns {
    Owns { account: account.to_owned(), card: None, choice: choice.to_owned(), name: None }
}

fn first_codes(books: &Books) -> Vec<Code> {
    todo(books, 2025).expect("a list").first.iter().map(|i| i.code).collect()
}

/// Would fail if "which account paid" of the app, or of one payment, were worded from a payment
/// that the answer does not carry, or if taking it back did not ask again which account paid.
#[test]
fn taking_back_which_account_an_app_paid_from_asks_it_again() {
    let home = an_app_and_its_bank();
    home.look(|books| {
        let app = account_of(books, "50.00", "ANN ASH");
        let bank = account_of(books, "50.00", "PAYPAL *SHOP ALDER");
        // For the whole app: the answer is about the app's account, and names no payment.
        let found = said(books, "paid_from");
        assert_eq!((found[0].account.as_deref(), found[0].charges.len(), found[0].to.clone()), (Some(app.as_str()), 0, vec![bank.clone()]));
        assert!(!first_codes(books).contains(&Code::WhichSource));
        back(books, "paid_from");
        let asked = todo(books, 2025).expect("a list").first;
        let source = asked.iter().find(|i| i.code == Code::WhichSource).expect("asked again");
        assert_eq!((source.account.as_deref(), source.charges.len()), (Some(app.as_str()), 2));

        // For one payment: the answer names that payment and no account.
        let ann = id_of(books, "50.00", "ANN ASH");
        stored(books, Ask::PaidFrom { charge: ann.clone(), only_this: true, to: vec![bank.clone()], not_from: Vec::new() });
        let found = said(books, "paid_from");
        assert_eq!((found[0].account.clone(), found[0].charges.iter().map(|c| c.id.clone()).collect::<Vec<_>>(), found[0].to.clone()), (None, vec![ann], vec![bank]));
        let left = |books: &Books| todo(books, 2025).expect("a list").first.iter().find(|i| i.code == Code::WhichSource).map(|i| i.charges.len());
        assert_eq!(left(books), Some(1));
        back(books, "paid_from");
        assert_eq!(left(books), Some(2));
    });
}

/// Would fail if taking back "the same payment" brought back only the pair, or "two different
/// payments" did not bring the question back.
#[test]
fn taking_back_the_same_payment_brings_back_more_than_the_pair() {
    let home = an_app_and_its_bank();
    home.look(|books| {
        let (one, [a, b]) = app_question(books);
        stored(books, Ask::SameMoney { a, b });
        let himself = one.example[0].amount == "60.00";
        let before = held_charges(books);
        // Payments he never answered about were matched by that answer.
        assert_eq!(before, if himself { 0 } else { 2 });
        back(books, "same_money");
        assert!(held_charges(books) > before + 1, "other payments of the app wait again too");
        assert_eq!(app_question(books).0.frees, 4);
        assert!(!first_codes(books).is_empty());
    });
}

/// Would fail if a rule of one shop did not file the payments of a shop joined to it, or taking
/// the join back left them filed.
#[test]
fn taking_back_a_join_leaves_what_a_rule_filed_because_of_it() {
    let home = two_cards();
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let mine = account_of(books, "12.50", "PRAIRIE GAS");
        stored(books, Ask::Own { accounts: vec![owns(&mine, "both")] });
        let (gas, market) = (charge(books, 1_250), id_of(books, "7.00", "COPPER MARKET"));
        stored(books, Ask::Always { charge: gas.clone(), used: used("business", Some(&supplies)) });
        let at = |books: &Books| (places(books, "7.00", "COPPER MARKET"), places(books, "8.00", "COPPER MARKET"));
        assert_eq!(at(books), (vec!["not_filed"], vec!["not_filed"]));
        stored(books, Ask::Join { a: gas.clone(), b: market.clone(), same: true });
        assert_eq!(at(books), (vec!["business"], vec!["business"]));
        back(books, "join");
        assert_eq!(at(books), (vec!["not_filed"], vec!["not_filed"]));
    });
}

/// Would fail if "two shops" moved anything when taken back, or did not let HARVEST ask again.
#[test]
fn taking_back_two_shops_lets_harvest_ask_again() {
    let home = june(&[shop(1_250, (2025, 6, 2), "LOWBRIDGE HARDWARE"), shop(700, (2025, 6, 9), "LOWBRIDGE HARDWARE SUPPLY CO"), shop(800, (2025, 6, 10), "COPPER MARKET")]);
    home.look(|books| {
        let (main, branch) = (charge(books, 1_250), charge(books, 700));
        let asks = |books: &Books| !would(books, &main, &used("personal", None), 2025).expect("would").same_shop.is_empty();
        assert!(asks(books), "alike names are asked about");
        stored(books, Ask::Join { a: main.clone(), b: branch.clone(), same: false });
        assert_eq!(said(books, "not_joined").len(), 1);
        assert!(!asks(books));
        back(books, "not_joined");
        assert!(asks(books), "asked again whether they are one shop");
    });
}

/// Would fail if the days he said have no statement did not come back as missing, with the
/// account's end, when the answer is taken back.
#[test]
fn taking_back_no_statement_brings_the_days_back() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS")]);
    home.look(|books| {
        let reading = common::card("1111", Some((2025, 8, 21)), (2025, 9, 20), &[shop(900, (2025, 9, 2), "PRAIRIE GAS")]);
        super::tests::add(books, 2, &reading);
        let mine = account_of(books, "12.50", "PRAIRIE GAS");
        let missing = |books: &Books| coverage(books, 2025).expect("coverage").missing.iter().map(|o| (o.from.clone().unwrap(), o.to.clone().unwrap())).collect::<Vec<_>>();
        let hole = ("2025-06-21".to_owned(), "2025-08-20".to_owned());
        assert!(missing(books).contains(&hole));
        stored(books, Ask::NoStatement { account: mine.clone(), from: hole.0.clone(), to: Some(hole.1.clone()) });
        assert!(!missing(books).contains(&hole));
        let found = said(books, "no_statement");
        assert_eq!((found[0].account.as_deref(), found[0].from.as_deref(), found[0].until.as_deref()), (Some(mine.as_str()), Some("2025-06-21"), Some("2025-08-20")));
        back(books, "no_statement");
        assert!(missing(books).contains(&hole));

        // "Closed": the days after the last paper are asked about again.
        let tail = ("2025-09-21".to_owned(), "2025-12-31".to_owned());
        stored(books, Ask::NoStatement { account: mine.clone(), from: tail.0.clone(), to: None });
        assert!(!missing(books).contains(&tail));
        let found = said(books, "no_statement");
        assert_eq!((found[0].from.as_deref(), found[0].until.clone()), (Some("2025-09-21"), None));
        back(books, "no_statement");
        assert!(missing(books).contains(&tail));
    });
}

/// Would fail if "no" changed any figure when taken back, either answer did not bring the question
/// back, or a later answer undid the earlier one (it only stands in front of it).
#[test]
fn taking_back_the_tax_return_asks_it_again() {
    let home = two_cards();
    home.look(|books| {
        let mine = account_of(books, "12.50", "PRAIRIE GAS");
        stored(books, Ask::Own { accounts: vec![owns(&mine, "both")] });
        let figures = |books: &Books| serde_json::to_string(&year(books, 2025).expect("a year").places).expect("json");
        stored(books, Ask::OwnReturn { says: false });
        assert_eq!(said(books, "own_return")[0].choice, Some("no"));
        assert!(!first_codes(books).contains(&Code::OwnReturn));
        let with_no = figures(books);
        back(books, "own_return");
        assert_eq!(figures(books), with_no, "no changes no figure");
        assert!(first_codes(books).contains(&Code::OwnReturn));

        stored(books, Ask::OwnReturn { says: true });
        assert_eq!(said(books, "own_return")[0].choice, Some("yes"));
        back(books, "own_return");
        assert!(first_codes(books).contains(&Code::OwnReturn));

        // The commands can store a second answer, which then stands in front of the first. The
        // screens never ask once there is one, so he cannot give it from them.
        stored(books, Ask::OwnReturn { says: false });
        assert!(!first_codes(books).contains(&Code::OwnReturn));
        stored(books, Ask::OwnReturn { says: true });
        assert_eq!(said(books, "own_return").len(), 1);
        back(books, "own_return");
        assert_eq!(said(books, "own_return")[0].choice, Some("no"), "the earlier answer holds again");
    });
}

/// Would fail if taking back an account's answer did not ask whose it is again.
#[test]
fn taking_back_whose_an_account_is_asks_again() {
    let home = two_cards();
    home.look(|books| {
        let mine = account_of(books, "12.50", "PRAIRIE GAS");
        assert!(first_codes(books).contains(&Code::WhoseAccount));
        stored(books, Ask::Own { accounts: vec![owns(&mine, "business")] });
        let asked = |books: &Books| todo(books, 2025).expect("a list").first.iter().filter(|i| i.code == Code::WhoseAccount && i.account.as_deref() == Some(mine.as_str())).count();
        assert_eq!(asked(books), 0);
        back(books, "owner");
        assert_eq!(asked(books), 1);
    });
}

/// Would fail if removing a rule were worded as always sending the payments to Needs review: a
/// rule of an earlier day takes them over, a rule for moved money sends them elsewhere, and the
/// page is told which (`then`, `changed`).
#[test]
fn removing_a_rule_says_where_its_payments_go() {
    let home = two_cards();
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let repairs = category(books, "Repairs");
        let mine = account_of(books, "12.50", "PRAIRIE GAS");
        let second = account_of(books, "7.00", "RIVER HARDWARE");
        stored(books, Ask::Own { accounts: vec![owns(&mine, "both"), owns(&second, "both")] });
        let gas = charge(books, 1_250);
        let delta = |changed: &[Change], kind: &str| changed.iter().filter(|c| c.year == 2025 && c.place.kind == kind).map(|c| i64::from(c.after.count) - i64::from(c.before.count)).sum::<i64>();

        // Alone: they wait in Needs review.
        let always = |used| Ask::Always { charge: gas.clone(), used };
        stored(books, always(used("business", Some(&supplies))));
        assert!(rules(books).expect("rules")[0].then.is_none());
        let id = rules(books).expect("rules")[0].answer.clone();
        let Done::Stored { changed, .. } = run(books, Ask::TakeBack { answers: vec![id] }) else { panic!("stored") };
        assert_eq!((delta(&changed, "not_filed"), delta(&changed, "business")), (3, -3));
        assert_eq!(places(books, "13.00", "PRAIRIE GAS"), ["not_filed"]);

        // An earlier rule of the shop takes them over: none go to Needs review.
        let early = change(books, &always(used("business", Some(&supplies))), Some(2024), None, NOW);
        assert!(matches!(early, Done::Stored { .. }), "{early:?}");
        stored(books, always(used("business", Some(&repairs))));
        let found = rules(books).expect("rules");
        let later = found.iter().find(|r| r.since == "2025-01-01").expect("the later rule");
        assert_eq!(later.then.as_ref().map(|t| (t.used, t.category.clone(), t.since.as_str())), Some(("business", Some(supplies.clone()), "2024-01-01")));
        assert!(found.iter().find(|r| r.since == "2024-01-01").expect("the earlier").then.is_none());
        let Done::Stored { changed, .. } = run(books, Ask::TakeBack { answers: vec![later.answer.clone()] }) else { panic!("stored") };
        assert_eq!((delta(&changed, "not_filed"), delta(&changed, "business")), (0, 0), "{changed:?}");
        let names: Vec<_> = changed.iter().filter(|c| c.year == 2025).map(|c| (c.place.name.clone().unwrap_or_default(), i64::from(c.after.count) - i64::from(c.before.count))).collect();
        assert!(names.contains(&("Supplies".to_owned(), 3)) && names.contains(&("Repairs".to_owned(), -3)), "{names:?}");
        assert_eq!(places(books, "13.00", "PRAIRIE GAS"), ["business"]);

        // A rule for moved money: its payments wait for a statement, not in "not filed".
        let market = id_of(books, "7.00", "COPPER MARKET");
        let to = Used { used: "transfer".to_owned(), category: None, to: vec![second.clone()] };
        stored(books, Ask::Always { charge: market, used: to });
        assert_eq!(places(books, "8.00", "COPPER MARKET"), ["held"]);
        let id = rules(books).expect("rules").into_iter().find(|r| r.used == "transfer").expect("the rule").answer;
        let Done::Stored { changed, .. } = run(books, Ask::TakeBack { answers: vec![id] }) else { panic!("stored") };
        assert_eq!((delta(&changed, "held"), delta(&changed, "not_filed")), (-2, 2));
        assert_eq!(places(books, "8.00", "COPPER MARKET"), ["not_filed"]);
    });
}

/// Would fail if the count of payments he filed himself were of those filed another way only.
#[test]
fn a_rule_counts_every_payment_he_filed_himself_from_its_day() {
    let home = two_cards();
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let mine = account_of(books, "12.50", "PRAIRIE GAS");
        stored(books, Ask::Own { accounts: vec![owns(&mine, "both")] });
        let (first, second, third) = (charge(books, 1_250), charge(books, 1_300), charge(books, 1_400));
        stored(books, file(&first, used("business", Some(&supplies))));
        stored(books, file(&second, used("business", Some(&supplies))));
        stored(books, Ask::Always { charge: third, used: used("business", Some(&supplies)) });
        // Both were filed the very same way, and are counted.
        assert_eq!(rules(books).expect("rules")[0].otherwise, 2);
    });
}

/// The keys that a kind of answer really has, for each way he gives it.
fn shapes(books: &Books) -> std::collections::BTreeMap<String, std::collections::BTreeSet<Vec<String>>> {
    let mut out: std::collections::BTreeMap<String, std::collections::BTreeSet<Vec<String>>> = Default::default();
    for s in answers(books).expect("reads") {
        let value = serde_json::to_value(&s).expect("json");
        let mut keys: Vec<String> = value.as_object().expect("an object").keys().cloned().collect();
        keys.sort();
        out.entry(s.kind.to_owned()).or_default().insert(keys);
    }
    out
}

/// Would fail if `answers()` of the contract file held a shape that the core never sends, for any
/// kind of answer (it once had a payment on an answer about an app's account).
#[test]
fn the_answers_of_the_contract_have_the_shapes_the_core_sends() {
    let home = an_app_and_its_bank();
    home.look(|books| {
        let bank = account_of(books, "50.00", "PAYPAL *SHOP ALDER");
        let (ann, bea, alder, birch) = (id_of(books, "50.00", "ANN ASH"), id_of(books, "60.00", "BEA BIRCH"), id_of(books, "50.00", "PAYPAL *SHOP ALDER"), id_of(books, "60.00", "PAYPAL *SHOP BIRCH"));
        let supplies = category(books, "Supplies");
        let mut real = shapes(books);
        back(books, "paid_from");
        stored(books, Ask::PaidFrom { charge: bea.clone(), only_this: true, to: vec![bank.clone()], not_from: Vec::new() });
        stored(books, Ask::SameMoney { a: ann.clone(), b: alder.clone() });
        stored(books, Ask::NotSame { pairs: vec![[bea.clone(), birch.clone()]] });
        stored(books, Ask::Join { a: ann.clone(), b: bea.clone(), same: true });
        stored(books, Ask::Join { a: alder.clone(), b: birch.clone(), same: false });
        stored(books, Ask::NoStatement { account: bank.clone(), from: "2025-07-01".to_owned(), to: Some("2025-07-31".to_owned()) });
        stored(books, Ask::NoStatement { account: bank.clone(), from: "2025-09-21".to_owned(), to: None });
        stored(books, Ask::Always { charge: ann.clone(), used: used("business", Some(&supplies)) });
        stored(books, Ask::OwnReturn { says: false });
        // An answer given again from a year: it has a first day. Another company's card has its name.
        stored(books, Ask::Own { accounts: vec![owns(&bank, "personal"), Owns { account: bank.clone(), card: Some("1234".to_owned()), choice: "other".to_owned(), name: Some("Invented Holdings".to_owned()) }] });
        for (kind, keys) in shapes(books) {
            real.entry(kind).or_default().extend(keys);
        }
        stored(books, Ask::OwnReturn { says: true });
        real.entry("own_return".to_owned()).or_default().extend(shapes(books).remove("own_return").unwrap_or_default());
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/contract/filing.json");
        let file: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(path).expect("the contract")).expect("json");
        let mut sample: std::collections::BTreeMap<String, std::collections::BTreeSet<Vec<String>>> = Default::default();
        for s in file["answers"].as_array().expect("answers") {
            let mut keys: Vec<String> = s.as_object().expect("an object").keys().cloned().collect();
            keys.sort();
            sample.entry(s["kind"].as_str().expect("a kind").to_owned()).or_default().insert(keys);
        }
        // A key may be absent when it is empty (a count, a first day); the rest is there or never.
        for (kind, shapes) in &sample {
            let all: std::collections::BTreeSet<&String> = real[kind].iter().flatten().collect();
            let always: std::collections::BTreeSet<&String> = all.iter().copied().filter(|k| real[kind].iter().all(|s| s.contains(*k))).collect();
            for keys in shapes {
                let has: std::collections::BTreeSet<&String> = keys.iter().collect();
                assert!(has.is_subset(&all) && always.is_subset(&has), "{kind}: {keys:?} is not what the core sends: {:?}", real[kind]);
            }
        }
        assert_eq!(sample.keys().collect::<Vec<_>>(), real.keys().collect::<Vec<_>>());
        // Every kind there is.
        let kinds: Vec<_> = real.keys().map(String::as_str).collect();
        assert_eq!(kinds, ["join", "no_statement", "not_joined", "not_same", "own_return", "owner", "paid_from", "rule", "same_money"]);
    });
}
