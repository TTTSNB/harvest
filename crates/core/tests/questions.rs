//! What the questions and commands of W2 Part D ask of the records and the ledger. Every value is
//! invented.
mod common;
use common::*;
use harvest_core::{
    file::{days::NoPaper, ledger::Books},
    model::{ids::*, *},
    read::VERSION,
};

fn shop(cents: i64, day: Day, name: &str) -> Ln {
    Ln { description: vec![name.into()], ..on(cents, day) }
}

/// One card statement of June 2025, the card his own for both, and two categories.
fn june() -> (World, CategoryId) {
    let mut w = World::new();
    let lines = [
        shop(1_250, (2025, 6, 2), "PRAIRIE GAS"),
        shop(700, (2025, 6, 9), "PRAIRIE GAS"),
        shop(3_000, (2025, 6, 10), "RIVER HARDWARE DOVER"),
        shop(4_000, (2025, 6, 11), "RIVER HARDWARE SALEM"),
    ];
    w.add(1, &card("1111", Some((2025, 5, 21)), (2025, 6, 20), &lines));
    let account = w.rows(2025)[0].account.clone();
    let owner = Owner { whose: Whose::Own(UsedFor::Both), card: None, since: None };
    w.answer(Decision::Owner(account, owner));
    let supplies = w.category("Supplies", CategoryKind::Expense);
    (w, supplies)
}

/// Would fail if a name were not trimmed, could be blank or taken twice, a thing could not be
/// written another way, or an id of nothing were renamed.
#[test]
fn a_thing_is_renamed_to_a_name_no_other_has() {
    let (mut w, supplies) = june();
    let rent = w.category("Rent", CategoryKind::Income);
    let tax = w.category("Tax paid", CategoryKind::NotCounted);
    let account = w.rows(2025)[0].account.clone();
    assert_eq!(w.model.account_names().expect("reads"), [(account.clone(), None)]);
    let refused = |w: &World, id: &str, name: &str| rename_change(&w.model, id, name).err();
    assert_eq!(refused(&w, supplies.as_str(), " rent "), Some(BuildError::LabelTaken));
    assert!(refused(&w, supplies.as_str(), "  ").is_some());
    assert_eq!(refused(&w, "nothing", "Other"), Some(BuildError::Unknown));
    assert!(refused(&w, &format!("urn:harvest:category/{}", "0".repeat(32)), "Other").is_some());
    for (id, name) in [(supplies.as_str(), " SUPPLIES "), (account.as_str(), "Main card")] {
        let built = rename_change(&w.model, id, name).expect("renames");
        w.commit(built);
    }
    let categories = w.model.categories().expect("reads");
    let expected = [
        (rent, "Rent".to_owned(), CategoryKind::Income),
        (supplies, "SUPPLIES".to_owned(), CategoryKind::Expense),
        (tax, "Tax paid".to_owned(), CategoryKind::NotCounted),
    ];
    assert!(categories == expected, "by name, with what each is for");
    assert_eq!(w.model.account_names().expect("reads"), [(account, Some("Main card".to_owned()))]);
    w.settle();
}

/// Would fail if "always" were offered for a shop he files in two ways, a rule were listed for
/// another shop or an earlier day, what he filed himself were counted as the rule's, or a rule
/// filed on an account with "same account?" open.
#[test]
fn a_shop_and_its_rule() {
    let (mut w, supplies) = june();
    let (first, second) = (w.id(2025, 1_250), w.id(2025, 700));
    let (dover, salem) = (w.id(2025, 3_000), w.id(2025, 4_000));
    let account = w.rows(2025)[0].account.clone();
    let always = Always { used: AlwaysUse::Personal(Some(money(5_000))), since: date((2025, 1, 1)) };
    let built = always_change(&w.model, &first, &always, &[], &mut Context { now: NOW, mint: &mut w.mint }).expect("a rule");
    w.commit(built);
    let World { dir: _dir, model, mut mint } = w;
    let mut books = Books::open(model, date((2026, 3, 1))).expect("opens");

    let ledger = books.ledger();
    let rule = ledger.answers().rules[0].clone();
    let (by_year, himself) = ledger.ruled(&rule);
    assert_eq!((by_year.get(&2025).copied(), himself), (Some((2, money(1_950))), 0));
    assert_eq!(ledger.rules_of(&second, date((2025, 1, 1))).len(), 1);
    assert_eq!(ledger.rules_of(&second, date((2025, 1, 2))).len(), 0, "it begins before that day");
    assert_eq!(ledger.rules_of(&dover, date((2025, 1, 1))).len(), 0, "another shop");
    assert!(ledger.offers_always(&first) && ledger.offers_always(&dover));
    assert!(!ledger.offers_always(&TransactionId::parse(&format!("https://github.com/TTTSNB/harvest/id/t/{}", "0".repeat(32))).expect("an id")));
    assert_eq!(ledger.alike_shops(&dover), std::slice::from_ref(&salem));
    assert_eq!(ledger.alike_shops(&first), [], "not the shop itself");

    let changed = books.set_asked(vec![account]).expect("adds up");
    assert!(!changed.is_empty());
    assert!(books.ledger().ruled(&rule).0.is_empty(), "no rule files while the question is open");
    books.set_asked(vec![]).expect("adds up");
    assert_eq!(books.ledger().ruled(&rule).0.get(&2025).copied(), Some((2, money(1_950))));

    let click = |books: &mut Books, mint: &mut Counted, decision: Decision| {
        let answer = Answer { decision, reason: Some("because".into()) };
        let built = answer_change(books, &[answer], &mut Context { now: NOW, mint }).expect("answers");
        books.commit(built).expect("commits");
    };
    click(&mut books, &mut mint, Decision::File(first.clone(), Filing::Whole(Use::Personal)));
    assert_eq!(books.ledger().ruled(&rule).1, 1, "he filed one of them himself");
    assert!(books.ledger().offers_always(&second), "filed one way");
    click(&mut books, &mut mint, Decision::File(second.clone(), Filing::Whole(Use::Business(supplies))));
    assert!(!books.ledger().offers_always(&second), "filed two ways");
    click(&mut books, &mut mint, Decision::NotJoined(dover.clone(), salem));
    assert_eq!(books.ledger().alike_shops(&dover), [], "he said no");
}

/// Would fail if an answer he replaced or took back were still listed, or one that holds had no id
/// to take it back with.
#[test]
fn what_he_said_is_read_back_with_what_takes_it_back() {
    let (mut w, _) = june();
    let (dover, salem) = (w.id(2025, 3_000), w.id(2025, 4_000));
    let account = w.rows(2025)[0].account.clone();
    let kinds = |w: &World| w.model.standing_answers().expect("reads").iter().map(|s| s.kind).collect::<Vec<_>>();
    assert_eq!(kinds(&w), ["owner"]);
    w.answer(Decision::Join(dover.clone(), salem.clone()));
    w.answer(Decision::NotJoined(salem, dover));
    w.answer(Decision::OwnTaxReturn(true));
    let no = w.answer(Decision::OwnTaxReturn(false));
    let day = date((2025, 7, 1));
    w.answer(Decision::NoStatement(NoPaper { account: account.clone(), from: day, to: None }));
    assert_eq!(kinds(&w), ["owner", "not_joined", "own_return", "no_statement"]);
    let found = w.model.standing_answers().expect("reads");
    let last = found.last().expect("one");
    assert_eq!((last.about.as_deref(), last.from, last.to), (Some(account.as_str()), Some(day), None));
    let built = answer_change_undo(&mut w, &no.answers);
    w.commit(built);
    assert_eq!(kinds(&w), ["owner", "not_joined", "own_return", "no_statement"], "the earlier one holds again");
}

fn answer_change_undo(w: &mut World, answers: &[AnswerId]) -> Built {
    w.try_undo(Undo::Answers(answers)).expect("undoes")
}

/// Would fail if a year of a paper without a charge were missing, or a row were offered that is
/// larger, of the other sign or paired.
#[test]
fn the_years_and_the_rows_to_pick_from() {
    let (w, _) = june();
    let first = w.id(2025, 1_250);
    let World { dir: _dir, model, .. } = w;
    let books = Books::open(model, date((2026, 3, 1))).expect("opens");
    assert_eq!(books.ledger().years().into_iter().collect::<Vec<_>>(), [2025]);
    assert_eq!(books.ledger().not_shown_rows(&first), (vec![], vec![]), "nothing is asked of it");
}

/// Would fail if a year, its rows or what a change alters were read wrongly from the books, or a
/// figure were printed in a debug line beside counts and places.
#[test]
fn the_books_answer_what_the_app_reads() {
    let (mut w, _) = june();
    let first = w.id(2025, 1_250);
    let account = w.rows(2025)[0].account.clone();
    let always = Always { used: AlwaysUse::Personal(None), since: date((2025, 1, 1)) };
    let built = always_change(&w.model, &first, &always, &[], &mut Context { now: NOW, mint: &mut w.mint }).expect("a rule");
    let World { dir: _dir, model, .. } = w;
    let mut books = Books::open(model, date((2025, 7, 1))).expect("opens");

    let ledger = books.ledger();
    assert_eq!((ledger.has_year(2025), ledger.has_year(2024)), (true, false));
    assert_eq!(ledger.rows(2025).len(), 4);
    assert!(ledger.others(&first).is_empty(), "nothing is asked of it");
    assert!(!ledger.cover().no_paper(&account, date((2025, 6, 2))));
    assert!(ledger.stale().is_empty());
    let year = ledger.year(2025).expect("a year");
    assert_eq!(format!("{year:?}"), "Year(1 places)");

    let seen = books.preview(&built).expect("previews");
    assert!(books.last_changed().is_empty(), "a look changes nothing");
    let (_, changed) = books.commit(built).expect("commits");
    assert!(changed == seen && books.last_changed() == changed);
    let lines = format!("{changed:?}");
    assert!(lines.contains("Changed(2025, ") && !lines.contains("PRAIRIE"));

    assert!(books.set_today(date((2026, 3, 1))).expect("reads").iter().all(|c| c.year == 2025));
    books.pretend_reader_version(VERSION + 1);
    assert_eq!(books.into_model().transactions(2025).expect("lists").len(), 4);
}

/// Would fail if a rule, "sent back" or an answer about an account began a year, if a filing, a
/// split or an accepted suggestion of his did not, or if a filing taken back still counted.
#[test]
fn a_year_is_begun_by_a_filing_of_his_own() {
    let (mut w, supplies) = june();
    let (first, second) = (w.id(2025, 1_250), w.id(2025, 700));
    let always = Always { used: AlwaysUse::Personal(None), since: date((2025, 1, 1)) };
    let built = always_change(&w.model, &first, &always, &[], &mut Context { now: NOW, mint: &mut w.mint }).expect("a rule");
    w.commit(built);
    w.answer(Decision::File(second.clone(), Filing::Review));
    let World { dir: _dir, model, mut mint } = w;
    let mut books = Books::open(model, date((2026, 3, 1))).expect("opens");
    assert!(!books.ledger().begun(2025), "an account answer, a rule and \"sent back\"");

    let filings = [
        Decision::File(second.clone(), Filing::Whole(Use::Business(supplies.clone()))),
        Decision::SplitTo(second.clone(), vec![(Use::Personal, money(300), None), (Use::Business(supplies), money(400), None)]),
        Decision::Offered(second, Filing::Whole(Use::Personal), Offer::Once),
    ];
    for decision in filings {
        let answer = Answer { decision, reason: Some("because".into()) };
        let built = answer_change(&books, &[answer], &mut Context { now: NOW, mint: &mut mint }).expect("answers");
        let click = built.click().cloned().expect("a click");
        books.commit(built).expect("commits");
        assert!(books.ledger().begun(2025) && !books.ledger().begun(2024));
        let built = undo_change(&books, Undo::Click(&click), &mut Context { now: NOW, mint: &mut mint }).expect("undoes");
        books.commit(built).expect("commits");
        assert!(!books.ledger().begun(2025), "taken back");
    }
}

/// Would fail if a click could write what an older HARVEST cannot read without raising the version,
/// so that after "Go back" the older one opened records it does not understand.
#[test]
fn a_click_that_needs_a_newer_harvest_keeps_an_older_one_out() {
    let (w, _) = june();
    let path = w.path();
    let charge = w.id(2025, 1_250);
    let World { dir: _dir, model, mut mint } = w;
    let mut books = Books::open(model, date((2026, 3, 1))).expect("opens");
    let mut click = |books: &mut Books, used: Use| {
        let answer = Answer { decision: Decision::File(charge.clone(), Filing::Whole(used)), reason: None };
        let built = answer_change(books, &[answer], &mut Context { now: NOW, mint: &mut mint }).expect("answers");
        books.commit(built).expect("commits");
    };
    click(&mut books, Use::Personal);
    drop(books);
    let mut books = Books::open(Model::open(records(path.clone())).expect("this version opens it"), date((2026, 3, 1))).expect("opens");
    books.pretend_since(|_| 2);
    click(&mut books, Use::SetAside);
    drop(books);
    assert!(matches!(Model::open(records(path)), Err(OpenError::Newer(2))));
}

/// Would fail if an answer did not name its click, or a category's kind could not be mended.
#[test]
fn a_click_is_named_and_a_kind_is_mended() {
    let (mut w, supplies) = june();
    let said = w.answer(Decision::OwnTaxReturn(true));
    let found = w.model.standing_answers().expect("reads");
    assert_eq!(found.last().expect("one").click, said.click);
    assert!(said.click.is_some());

    let built = kind_change(&w.model, supplies.as_str(), CategoryKind::NotCounted).expect("a change");
    w.commit(built);
    let kinds: Vec<_> = w.model.categories().expect("reads").into_iter().map(|c| c.2).collect();
    assert_eq!(kinds, [CategoryKind::NotCounted]);
    let account = w.rows(2025)[0].account.clone();
    for no_category in [account.as_str(), "nothing"] {
        let refused = kind_change(&w.model, no_category, CategoryKind::Income);
        assert!(matches!(refused, Err(BuildError::Unknown)));
    }
}
