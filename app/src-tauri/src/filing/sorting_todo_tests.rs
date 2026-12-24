//! W3-screens task 1 on a ledger made by hand, with the cases of the file that holds it: what a
//! question carries for the page, and the headline figures over its households.
use super::*;
use harvest_core::model::CategoryKind;

/// Would fail if "No" to a route left one of its pairs open, or named a pair that is none.
#[test]
fn a_route_names_its_open_pairs() {
    let mut c = Case::new();
    let bank = c.row(CHECK, (2025, 6, 4), 5_000, Kind::Paid, "PAYAPP TRANSFER");
    let load = c.row(PAYAPP, (2025, 6, 3), -5_000, Kind::Transfer, "Moved");
    let second = c.row(CHECK, (2025, 6, 18), 6_000, Kind::Paid, "PAYAPP TRANSFER");
    let loaded = c.row(PAYAPP, (2025, 6, 17), -6_000, Kind::Transfer, "Moved");
    let item = asked(&c.todo(), &bank);
    let mut pairs: Vec<Vec<&str>> = item.pairs.iter().map(|p| ids_of(p)).collect();
    pairs.sort();
    let mut expected = vec![vec![bank.as_str(), load.as_str()], vec![second.as_str(), loaded.as_str()]];
    expected.sort();
    assert_eq!(pairs, expected);
    // "No" to one of the two leaves the other to be asked, alone.
    c.input.answers.not_same.push([bank.clone(), load.clone()]);
    let item = asked(&c.todo(), &second);
    let left: Vec<Vec<&str>> = item.pairs.iter().map(|p| ids_of(p)).collect();
    assert_eq!(left, [[second.as_str(), loaded.as_str()]]);
    c.input.answers.not_same.push([second, loaded]);
    assert!(c.todo().first.iter().all(|i| i.code != Code::Route));
}

/// Would fail if a payment that a rule of his sends to an account read like one of an app.
#[test]
fn a_rule_that_is_not_shown_says_so() {
    let mut c = Case::new();
    c.paper(CHECK, false, (2025, 1, 1), (2025, 12, 31));
    let loan = c.row(CHECK, (2025, 3, 4), 40_000, Kind::Paid, "LAKE LENDING LOAN");
    c.rule(&loan, AlwaysUse::Transfer(vec![account(LENDER)]));
    c.paper(LENDER, false, (2025, 1, 1), (2025, 12, 31));
    let item = asked(&c.todo(), &loan);
    assert_eq!((item.code, item.by_rule), (Code::NotShown, true));

    let mut c = Case::new();
    let app = c.app_paid((2025, 6, 2), 5_000);
    c.row(CHECK, (2025, 6, 22), 5_000, Kind::Paid, "SHOP BIRCH");
    let item = asked(&c.todo(), &app);
    assert_eq!((item.code, item.by_rule), (Code::NotShown, false));
}

/// Would fail if the page could not tell one kind of held charge from another.
#[test]
fn held_says_why() {
    for (held, word) in [(Held::SourcesDisagree, "sources_disagree"), (Held::SplitDiffers, "split_differs")] {
        let mut c = Case::new();
        let t = c.row(CHECK, (2025, 6, 2), 1_000, Kind::Paid, "SHOP ALDER");
        c.edit(&t, |r| r.held = Some(held));
        let item = asked(&c.todo(), &t);
        assert_eq!((item.code, item.why), (Code::Held, Some(word)));
    }
    // One that has no question of its own: an app's payment whose account is not known. `todo` asks
    // it with the app's source, so this is read through a helper that asks nothing first: it proves
    // the word the backstop gives, not that `todo` says it today.
    let mut c = Case::new();
    let app = c.app_paid((2025, 6, 2), 5_000);
    c.edit(&app, |r| r.through = Some("Elsewhere x-7777".to_owned()));
    let alone = crate::filing::views::all_left_over(&c.ledger(), 2025);
    let item = alone.iter().find(|i| i.charges.iter().any(|x| x.id == app.as_str())).expect("asked alone");
    assert_eq!((item.code, item.why), (Code::Held, Some("which_source")));
}

/// Would fail if money of a category the list does not know left the figures, or landed in
/// another, without a word.
#[test]
fn a_category_the_list_does_not_know_is_a_fault() {
    let mut c = Case::new();
    let t = c.row(CHECK, (2025, 6, 2), 1_000, Kind::Paid, "SHOP ALDER");
    c.file(&t, Use::Business(category()));
    let listed = [(category(), "Supplies".to_owned(), CategoryKind::Expense)];
    let totals = |list: &[(CategoryId, String, CategoryKind)]| crate::filing::views::headline(&c.ledger(), 2025, list);
    assert_eq!(totals(&listed).map(|t| t.expenses.cents()), Ok(1_000));
    assert_eq!(totals(&[]).err(), Some(Code::Io));
}

/// Would fail if a business piece were in two of the headline figures or in none, or a refund were
/// not taken off. Every household of the test above, filed in a category of each kind.
#[test]
fn income_and_expenses_are_every_business_piece() {
    let kinds = [CategoryKind::Income, CategoryKind::Expense, CategoryKind::NotCounted];
    let ids: Vec<CategoryId> = (1..=3u32)
        .map(|n| CategoryId::parse(&format!("https://github.com/TTTSNB/harvest/id/c/{n:032x}")).expect("an id"))
        .collect();
    let kind_of = |c: &CategoryId| kinds[ids.iter().position(|i| i == c).expect("one of the three")];
    // Which kind has been seen with money paid and with money received.
    let mut seen = BTreeSet::new();
    for seed in 0..20 {
        for state in 0..5 {
            let mut input = mixed_household(seed, state);
            for (n, row) in input.rows.values_mut().enumerate() {
                if n % 4 != 3 {
                    let row = Arc::make_mut(row);
                    row.filing = Some(Filing::Whole(Use::Business(ids[n % 3].clone())));
                    row.filed_by = Some(answer_id(900));
                }
            }
            let ledger = Ledger::new(input, date((2027, 3, 1))).expect("a ledger");
            for year in ledger.years() {
                let (mut income, mut expenses, mut own) = (0, 0, (0, 0, 0));
                for row in ledger.rows(year) {
                    for (place, amount, _) in ledger.why(&row.id) {
                        let Place::Business(c) = place else { continue };
                        let cents = amount.cents();
                        seen.insert((ids.iter().position(|i| *i == c), cents < 0));
                        match kind_of(&c) {
                            CategoryKind::Income => income -= cents,
                            CategoryKind::Expense => expenses += cents,
                            CategoryKind::NotCounted => own = (own.0 + 1, own.1 + cents.max(0), own.2 - cents.min(0)),
                        }
                    }
                }
                let totals = ledger.totals(year, kind_of).expect("totals");
                assert_eq!((totals.income.cents(), totals.expenses.cents()), (income, expenses), "seed {seed} {state} {year}");
                let shown = (totals.own_only.count, totals.own_only.out.cents(), totals.own_only.into.cents());
                assert_eq!(shown, own, "seed {seed} {state} {year}");
            }
        }
    }
    assert_eq!(seen.len(), 6, "money both ways in each kind: {seen:?}");
}
