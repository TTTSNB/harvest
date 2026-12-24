//! What the questions and commands of W2 Part D ask of the records and the ledger. Every value is
//! invented.
mod common;
use common::*;
use harvest_core::{
    file::ledger::Books,
    model::{ids::*, *},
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
    assert!(!ledger.offers_always(&TransactionId::parse(&format!("urn:harvest:t/{}", "0".repeat(32))).expect("an id")));
    assert_eq!(ledger.alike_shops(&dover), [salem.clone()]);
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
