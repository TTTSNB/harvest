//! W3-screens task 1 on invented records: accepting several suggestions in one click, the headline
//! figures, mending a category's kind, naming the click, and which year asks first (D24).
use super::{
    tests::{add, category, charge, code, file, june, shop, used, NOW},
    *,
};
use crate::intake::{common, fixture::Home};
use harvest_core::{
    file::ledger::Books,
    model::{self, Account, Context, Intake, Random},
    read::Kind,
};

fn run(books: &mut Books, year: i32, ask: &Ask) -> Done { change(books, ask, Some(year), None, NOW) }

/// The click of a command that must be carried out.
fn stored(books: &mut Books, year: i32, ask: Ask) -> String {
    match run(books, year, &ask) {
        Done::Stored { click, .. } => click.unwrap_or_default(),
        other => panic!("{ask:?}: {other:?}"),
    }
}

fn charge_of(books: &Books, year: i32, cents: i64) -> String {
    let rows = books.ledger().rows(year);
    rows.iter().find(|r| r.amount.cents() == cents).expect("the charge").id.as_str().to_owned()
}

fn places(books: &Books, year: i32, id: &str) -> Vec<&'static str> {
    let found = transactions(books, year).expect("lists");
    found.iter().find(|t| t.charge.id == id).expect("the charge").pieces.iter().map(|p| p.place.kind).collect()
}

fn accept(groups: &[(&str, Used)]) -> Ask {
    let group = |(charge, used): &(&str, Used)| Accepted { charges: vec![(*charge).to_owned()], used: used.clone() };
    Ask::Accept { groups: groups.iter().map(group).collect() }
}

fn offered(books: &Books, id: &str) -> bool {
    let id = harvest_core::model::ids::TransactionId::parse(id).expect("an id");
    books.ledger().row(&id).expect("the row").offered.is_some()
}

/// Would fail if two uses took two clicks or two undos, one stale suggestion stored the others, or
/// an accepted suggestion were stored as his own filing.
#[test]
fn accept_is_one_click() {
    let home = june(&[
        shop(1_000, (2025, 6, 2), "PRAIRIE GAS"),
        shop(1_100, (2025, 6, 9), "PRAIRIE GAS"),
        shop(2_000, (2025, 6, 3), "COPPER MARKET"),
        shop(2_100, (2025, 6, 10), "COPPER MARKET"),
    ]);
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let business = || used("business", Some(&supplies));
        let personal = || used("personal", None);
        stored(books, 2025, file(&charge(books, 1_000), business()));
        stored(books, 2025, file(&charge(books, 2_000), personal()));
        let (gas, market) = (charge(books, 1_100), charge(books, 2_100));

        let records = books.records().len();
        let stale = accept(&[(&gas, business()), (&market, business())]);
        assert_eq!(run(books, 2025, &stale), Done::Refused { code: Code::SuggestionChanged, charge: Some(market.clone()) });
        for (ask, why) in [
            (accept(&[]), Code::NotPossible),
            (accept(&[(&gas, used("review", None))]), Code::NotPossible),
            (accept(&[(&gas, Used { used: "transfer".to_owned(), category: None, to: vec![market.clone()] })]), Code::NotPossible),
            (accept(&[(&gas, business()), (&gas, business())]), Code::SameOne),
        ] {
            assert_eq!(code(&run(books, 2025, &ask)), Some(why), "{ask:?}");
        }
        assert_eq!(books.records().len(), records, "nothing is stored");
        assert_eq!(places(books, 2025, &gas), ["not_filed"]);

        let click = stored(books, 2025, accept(&[(&gas, business()), (&market, personal())]));
        assert_eq!((places(books, 2025, &gas), places(books, 2025, &market)), (vec!["business"], vec!["personal"]));
        assert!(offered(books, &gas) && offered(books, &market), "marked as accepted");
        stored(books, 2025, Ask::Undo { click });
        assert_eq!((places(books, 2025, &gas), places(books, 2025, &market)), (vec!["not_filed"], vec!["not_filed"]));
    });
}

/// Would fail if money out and money in that are not sorted were added into nothing.
#[test]
fn open_sum_keeps_in_and_out_apart() {
    let credit = common::Ln { kind: Kind::Credit, ..shop(-10_000, (2025, 6, 9), "COPPER MARKET") };
    let home = june(&[shop(10_000, (2025, 6, 2), "PRAIRIE GAS"), credit]);
    home.look(|books| {
        let shown = year(books, 2025).expect("a year");
        assert_eq!(shown.open_sum, OutIn { count: 2, out: "100.00".to_owned(), into: "100.00".to_owned() });
        assert_eq!(shown.own_only, OutIn { count: 0, out: "0.00".to_owned(), into: "0.00".to_owned() });
        assert_eq!((shown.income.as_str(), shown.expenses.as_str()), ("0.00", "0.00"));
    });
}

/// The statements of June 2024 and June 2025 of one card, with these shops in each.
fn two_years() -> Home {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS"), shop(700, (2025, 6, 9), "COPPER MARKET")]);
    home.look(|books| {
        let lines = [shop(1_150, (2024, 6, 2), "PRAIRIE GAS"), shop(600, (2024, 6, 9), "COPPER MARKET")];
        add(books, 2, &common::card("1111", Some((2024, 5, 21)), (2024, 6, 20), &lines));
    });
    home
}

fn kind_of(category: &str, kind: &str) -> Ask {
    Ask::CategoryKind { category: category.to_owned(), kind: kind.to_owned() }
}

fn figures_of(books: &Books, of: i32) -> (String, String) {
    let shown = year(books, of).expect("a year");
    (shown.income, shown.expenses)
}

/// Would fail if a cost entered as income could not be mended, or a begun year moved unasked.
#[test]
fn a_kind_can_be_mended() {
    let home = two_years();
    home.look(|books| {
        let ask = Ask::Category { name: "Supplies".to_owned(), kind: "income".to_owned() };
        let Done::Stored { id: Some(supplies), .. } = run(books, 2025, &ask) else { panic!("made") };
        let business = || used("business", Some(&supplies));
        stored(books, 2024, file(&charge_of(books, 2024, 600), business()));
        stored(books, 2025, file(&charge_of(books, 2025, 700), business()));
        assert_eq!(figures_of(books, 2024), ("-6.00".to_owned(), "0.00".to_owned()));

        let records = books.records().len();
        let mend = kind_of(&supplies, "expense");
        let Done::Also { changes, seen, .. } = run(books, 2025, &mend) else { panic!("2024 is begun: asked") };
        let found: Vec<_> = changes.iter().map(|c| (c.year, c.place.name.as_deref(), c.before.amount.as_str(), c.after.amount.as_str())).collect();
        assert_eq!(found, [(2024, Some("Supplies"), "6.00", "6.00")]);
        assert_eq!(books.records().len(), records, "nothing is stored");
        let Done::Stored { click, changed, .. } = change(books, &mend, Some(2025), Some(&seen), NOW) else { panic!("stored") };
        assert_eq!(click, None);
        assert_eq!(changed.iter().map(|c| c.year).collect::<Vec<_>>(), [2024, 2025]);
        assert_eq!(figures_of(books, 2024), ("0.00".to_owned(), "6.00".to_owned()));
        assert_eq!(figures_of(books, 2025), ("0.00".to_owned(), "7.00".to_owned()));

        // To the kind it has: no figure moves, so nothing is asked or told.
        let Done::Stored { changed, .. } = run(books, 2025, &mend) else { panic!("stored") };
        assert!(changed.is_empty());
        let gone = format!("urn:harvest:c/{}", "0".repeat(32));
        assert_eq!(code(&run(books, 2025, &kind_of("nothing", "income"))), Some(Code::NotThere));
        assert_eq!(code(&run(books, 2025, &kind_of(&gone, "income"))), Some(Code::NotThere));
        assert_eq!(code(&run(books, 2025, &kind_of(&supplies, "other"))), Some(Code::NotPossible));
    });
}

/// Would fail if an answer did not name the click that stored it, so that what one click stored
/// could not be taken back together.
#[test]
fn one_click_is_named() {
    let home = two_years();
    home.look(|books| {
        let account = books.ledger().rows(2025)[0].account.as_str().to_owned();
        let (a, b) = (charge_of(books, 2025, 1_250), charge_of(books, 2025, 700));
        let (c, d) = (charge_of(books, 2024, 1_150), charge_of(books, 2024, 600));
        let own = Owns { account: account.clone(), card: None, choice: "both".to_owned(), name: None };
        let none = |from: &str, to: &str| Ask::NoStatement { account: account.clone(), from: from.to_owned(), to: Some(to.to_owned()) };
        let mut clicks = std::collections::BTreeMap::new();
        for (kind, ask) in [
            ("owner", Ask::Own { accounts: vec![own] }),
            ("own_return", Ask::OwnReturn { says: true }),
            ("join", Ask::Join { a: a.clone(), b: b.clone(), same: true }),
            ("rule", Ask::Always { charge: a.clone(), used: used("personal", None) }),
            ("no_statement", none("2025-02-01", "2025-02-28")),
        ] {
            clicks.insert(kind, stored(books, 2025, ask));
        }
        // Two answers of one click, about rows of two accounts.
        let lines = [shop(1_150, (2024, 6, 2), "RIVER HARDWARE"), shop(600, (2024, 6, 9), "RIVER HARDWARE")];
        let reading = common::card("2222", Some((2024, 5, 21)), (2024, 6, 20), &lines);
        let mut mint = Random;
        let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
        let file = common::file(3, "other.pdf");
        let intake = Intake { file, reading: &reading, account: Account::New, pairs: &[], accepted: None, click: None };
        let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
        books.commit(built).expect("commits");
        let other = |cents| {
            let rows = books.ledger().rows(2024);
            let found = rows.iter().find(|r| r.amount.cents() == cents && r.account.as_str() != account);
            found.expect("the other card").id.as_str().to_owned()
        };
        let pairs = vec![[c, other(1_150)], [d, other(600)]];
        clicks.insert("not_same", stored(books, 2025, Ask::NotSame { pairs }));
        let said = answers(books).expect("reads");
        // Each kind once, but the two of "not the same".
        assert_eq!(said.len(), clicks.len() + 1);
        for one in said {
            assert_eq!(one.click.as_ref(), clicks.get(one.kind), "{}", one.kind);
        }
    });
}

/// The payments of 2024, 2025 and 2026 of one card: one shop for the rule, one to begin a year with.
fn three_years() -> Home {
    let home = two_years();
    home.look(|books| {
        let lines = [shop(1_350, (2026, 6, 2), "PRAIRIE GAS"), shop(800, (2026, 6, 9), "COPPER MARKET")];
        add(books, 3, &common::card("1111", Some((2026, 5, 21)), (2026, 6, 20), &lines));
    });
    home
}

fn years_of(changes: &[Change]) -> std::collections::BTreeSet<i32> {
    changes.iter().map(|c| c.year).collect()
}

/// Would fail if a split or an accepted suggestion did not begin a year, "sent back" began one, or
/// a year not begun stood among those asked about (D24).
#[test]
fn a_begun_year_is_asked_about() {
    for way in ["filed", "split", "accepted"] {
        let home = three_years();
        home.look(|books| {
            let supplies = category(books, "Supplies");
            let account = books.ledger().rows(2025)[0].account.as_str().to_owned();
            let own = Owns { account, card: None, choice: "both".to_owned(), name: None };
            stored(books, 2024, Ask::Own { accounts: vec![own] });
            stored(books, 2024, file(&charge_of(books, 2024, 1_150), used("personal", None)));
            let gas = charge_of(books, 2025, 1_250);
            let begin = match way {
                "filed" => file(&gas, used("personal", None)),
                "split" => {
                    let split = Split::Percent { percent: 5_000, category: supplies.clone() };
                    Ask::Split { charges: vec![gas.clone()], split, reason: "half".to_owned() }
                }
                _ => accept(&[(&gas, used("personal", None))]),
            };
            stored(books, 2024, begin);
            // "Sent back" is no filing of his: 2026 stays not begun.
            stored(books, 2024, file(&charge_of(books, 2026, 1_350), used("review", None)));

            let market = charge_of(books, 2024, 600);
            let always = Ask::Always { charge: market, used: used("business", Some(&supplies)) };
            let records = books.records().len();
            let Done::Also { changes, seen, .. } = run(books, 2024, &always) else { panic!("{way}: asked") };
            assert_eq!(years_of(&changes), [2025].into(), "{way}");
            assert_eq!(books.records().len(), records, "nothing is stored");
            let Done::Stored { click: Some(click), changed, .. } = change(books, &always, Some(2024), Some(&seen), NOW) else {
                panic!("stored")
            };
            assert!(years_of(&changed).is_superset(&[2025, 2026].into()), "the other follows in the note");

            let rule = answers(books).expect("reads").into_iter().find(|s| s.kind == "rule").expect("the rule").answer;
            for back in [Ask::Undo { click }, Ask::TakeBack { answers: vec![rule] }] {
                let Done::Also { changes, .. } = run(books, 2024, &back) else { panic!("{way}: {back:?}") };
                assert_eq!(years_of(&changes), [2025].into(), "{way}: {back:?}");
            }
        });
    }
}

/// Would fail if taking a file out changed a begun year unasked, or asked about one not begun.
#[test]
fn removing_a_file_asks_about_the_begun_year_only() {
    let home = june(&[shop(1_250, (2025, 6, 2), "PRAIRIE GAS")]);
    home.look(|books| {
        let lines = [shop(900, (2025, 12, 28), "COPPER MARKET"), shop(950, (2026, 1, 5), "COPPER MARKET")];
        add(books, 4, &common::card("1111", Some((2025, 12, 21)), (2026, 1, 20), &lines));
        stored(books, 2025, file(&charge(books, 1_250), used("personal", None)));
        let remove = Ask::Remove { document: common::doc(4).as_str().to_owned() };
        let Done::Also { changes, .. } = run(books, 2024, &remove) else { panic!("asked") };
        assert_eq!(years_of(&changes), [2025].into());
    });
}
