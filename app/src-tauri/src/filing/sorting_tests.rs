//! W3-screens task 1 on invented records: accepting several suggestions in one click, the headline
//! figures, mending a category's kind, naming the click, and which year asks first (D24).
use super::{
    tests::{add, category, charge, code, file, june, shop, used, NOW},
    *,
};
use crate::intake::{common, fixture::Home};
use harvest_core::{
    file::ledger::Books,
    model::{self, ids::TransactionId, Account, Context, Intake, Pair, Random, Undo, Which},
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
        let twice = accept(&[(&gas, business()), (&gas, business())]);
        assert_eq!(run(books, 2025, &twice), Done::Refused { code: Code::SameOne, charge: Some(gas.clone()) });
        assert_eq!(books.records().len(), records, "nothing is stored");
        assert_eq!(places(books, 2025, &gas), ["not_filed"]);

        let click = stored(books, 2025, accept(&[(&gas, business()), (&market, personal())]));
        assert_eq!((places(books, 2025, &gas), places(books, 2025, &market)), (vec!["business"], vec!["personal"]));
        assert!(offered(books, &gas) && offered(books, &market), "marked as accepted");
        stored(books, 2025, Ask::Undo { click });
        assert_eq!((places(books, 2025, &gas), places(books, 2025, &market)), (vec!["not_filed"], vec!["not_filed"]));
    });
}

/// The whole click is refused for this payment, which the page still shows as open, and names it.
fn refused_as_not_open(books: &mut Books, sorting: i32, open: &str, taken: &str) {
    let records = books.records().len();
    let ask = accept(&[(open, used("personal", None)), (taken, used("personal", None))]);
    let done = run(books, sorting, &ask);
    assert_eq!(done, Done::Refused { code: Code::SuggestionChanged, charge: Some(taken.to_owned()) });
    assert_eq!(books.records().len(), records, "nothing is stored");
}

fn gas(cents: i64, day: u8) -> common::Ln { shop(cents, (2025, 6, day), "PRAIRIE GAS") }

/// Would fail if a payment he filed by hand since the page read its list, with the very use its
/// shop suggests, became one he merely accepted (G4).
#[test]
fn accept_refuses_what_he_has_filed_by_hand() {
    let home = june(&[gas(1_000, 2), gas(1_100, 9), gas(1_200, 16)]);
    home.look(|books| {
        stored(books, 2025, file(&charge(books, 1_000), used("personal", None)));
        let (open, taken) = (charge(books, 1_100), charge(books, 1_200));
        stored(books, 2025, file(&taken, used("personal", None)));
        refused_as_not_open(books, 2025, &open, &taken);
    });
}

/// Would fail if a payment a rule of his has filed since were filed again by accepting.
#[test]
fn accept_refuses_what_a_rule_has_filed() {
    let home = june(&[gas(1_000, 2), gas(1_100, 9), gas(1_200, 16)]);
    home.look(|books| {
        stored(books, 2025, file(&charge(books, 1_000), used("personal", None)));
        let (open, taken) = (charge(books, 1_100), charge(books, 1_200));
        let account = books.ledger().rows(2025)[0].account.as_str().to_owned();
        let own = Owns { account, card: None, choice: "both".to_owned(), name: None };
        stored(books, 2025, Ask::Own { accounts: vec![own] });
        stored(books, 2025, Ask::Always { charge: taken.clone(), used: used("personal", None) });
        assert_eq!(places(books, 2025, &taken), ["personal"]);
        // The rule took the other too: sent back alone, it is open again.
        stored(books, 2025, file(&open, used("review", None)));
        refused_as_not_open(books, 2025, &open, &taken);
    });
}

/// Would fail if a payment that a question now holds were filed by accepting: here a yearly report
/// shows it, and whether it is the same payment has no answer.
#[test]
fn accept_refuses_what_has_become_held() {
    let home = june(&[common::made(800, (2025, 6, 3))]);
    home.look(|books| {
        // The shop was filed, and another of it is open, in the year before, which no report is of.
        let lines = [shop(900, (2024, 6, 10), "PRAIRIE GAS"), shop(950, (2024, 6, 11), "PRAIRIE GAS")];
        add(books, 2, &common::card("1111", Some((2024, 5, 21)), (2024, 6, 20), &lines));
        stored(books, 2024, file(&charge_of(books, 2024, 900), used("personal", None)));
        let open = charge_of(books, 2024, 950);
        let taken = hold(books, &charge(books, 800));
        assert_eq!(places(books, 2025, &taken), ["held"]);
        refused_as_not_open(books, 2024, &open, &taken);
    });
}

/// A yearly report that shows this payment, and his word that it is the same one taken back: the
/// report's payment is held until he answers. Its id.
fn hold(books: &mut Books, id: &str) -> String {
    let id = TransactionId::parse(id).expect("an id");
    let account = books.ledger().row(&id).expect("the row").account.clone();
    let reading = common::report("1111", 2025, &[common::posted(800, (2025, 6, 5))]);
    let pairs = [(Which::Line(1), Pair::With(id))];
    let mut mint = Random;
    let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
    let file = common::file(5, "year.pdf");
    let intake = Intake { file, reading: &reading, account: Account::Existing(account), pairs: &pairs, accepted: None, click: None };
    let built = model::statement_change(books, &intake, &mut cx).expect("builds").expect("new");
    let said = built.answers().last().cloned().expect("his word");
    books.commit(built).expect("commits");
    let built = model::undo_change(books, Undo::Answers(std::slice::from_ref(&said)), &mut cx).expect("takes it back");
    books.commit(built).expect("commits");
    let found = transactions(books, 2025).expect("lists");
    let held = found.iter().find(|t| t.pieces.iter().any(|p| p.place.kind == "held")).expect("one is held");
    held.charge.id.clone()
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

/// Each line of what is asked or told: the year, the figure, before and after.
fn lines_of(changes: &[Change]) -> Vec<(i32, &'static str, &str, &str)> {
    changes.iter().map(|c| (c.year, c.place.kind, c.before.amount.as_str(), c.after.amount.as_str())).collect()
}

fn own_only_of(books: &Books, of: i32) -> (u32, String, String) {
    let shown = year(books, of).expect("a year").own_only;
    (shown.count, shown.out, shown.into)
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
        assert_eq!(lines_of(&changes), [(2024, "income", "-6.00", "0.00"), (2024, "expenses", "0.00", "6.00")]);
        assert_eq!(books.records().len(), records, "nothing is stored");
        let Done::Stored { click, changed, .. } = change(books, &mend, Some(2025), Some(&seen), NOW) else { panic!("stored") };
        assert_eq!(click, None);
        let of_2025 = [(2025, "income", "-7.00", "0.00"), (2025, "expenses", "0.00", "7.00")];
        assert_eq!(lines_of(&changed)[2..], of_2025);
        assert_eq!(changed.len(), 4);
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

/// Would fail if a kind changed back did not ask again or restore the figures, a year not begun
/// were asked about, or money of his own categories did not show where it went.
#[test]
fn a_kind_goes_to_the_overview_and_back() {
    let home = three_years();
    home.look(|books| {
        let supplies = category(books, "Supplies");
        let business = || used("business", Some(&supplies));
        stored(books, 2025, file(&charge_of(books, 2025, 700), business()));
        stored(books, 2024, file(&charge_of(books, 2024, 600), business()));
        // 2026 has pieces of the category, by a rule alone: it is not begun.
        let account = books.ledger().rows(2025)[0].account.as_str().to_owned();
        let own = Owns { account, card: None, choice: "both".to_owned(), name: None };
        stored(books, 2025, Ask::Own { accounts: vec![own] });
        stored(books, 2026, Ask::Always { charge: charge_of(books, 2026, 800), used: business() });

        let away = kind_of(&supplies, "not_counted");
        let Done::Also { changes, seen, .. } = run(books, 2025, &away) else { panic!("asked") };
        assert_eq!(lines_of(&changes), [(2024, "expenses", "6.00", "0.00"), (2024, "own_only", "0.00", "6.00")]);
        let Done::Stored { changed, .. } = change(books, &away, Some(2025), Some(&seen), NOW) else { panic!("stored") };
        assert_eq!(years_of(&changed), [2024, 2025, 2026].into());
        assert_eq!(own_only_of(books, 2024), (1, "6.00".to_owned(), "0.00".to_owned()));
        assert_eq!(figures_of(books, 2024), ("0.00".to_owned(), "0.00".to_owned()));

        let back = kind_of(&supplies, "expense");
        let Done::Also { changes, seen, .. } = run(books, 2025, &back) else { panic!("asked again") };
        assert_eq!(lines_of(&changes), [(2024, "expenses", "0.00", "6.00"), (2024, "own_only", "6.00", "0.00")]);
        assert_eq!(code(&change(books, &back, Some(2025), Some(&seen), NOW)), None);
        assert_eq!(own_only_of(books, 2024), (0, "0.00".to_owned(), "0.00".to_owned()));
        assert_eq!(figures_of(books, 2024), ("0.00".to_owned(), "6.00".to_owned()));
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
                    Ask::Split { charges: vec![gas.clone()], split, reason: "half".to_owned(), payee: None }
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

/// Would fail if an account he has answered no longer said how many payments the answer decides
/// about in each year, or said another number than the question did.
#[test]
fn an_answered_account_says_what_it_decides_about_as_its_question_did() {
    let home = three_years();
    home.look(|books| {
        let per_year = |books: &Books| -> Vec<(i32, u32)> {
            let rows = |y: i32| u32::try_from(books.ledger().rows(y).len()).expect("a count");
            books.ledger().years().into_iter().map(|y| (y, rows(y))).filter(|c| c.1 > 0).collect()
        };
        let asked = todo(books, 2025).expect("a list");
        let item = asked.first.iter().find(|i| i.code == Code::WhoseAccount).expect("asked");
        let wanted = per_year(books);
        assert!(wanted.len() >= 3, "{wanted:?}");
        assert_eq!(item.per_year.iter().map(|c| (c.year, c.count)).collect::<Vec<_>>(), wanted);
        let account = books.ledger().rows(2025)[0].account.as_str().to_owned();
        stored(books, 2025, Ask::Own { accounts: vec![Owns { account, card: None, choice: "both".to_owned(), name: None }] });
        let said = answers(books).expect("reads").into_iter().find(|s| s.kind == "owner").expect("the answer");
        assert_eq!(said.per_year.iter().map(|c| (c.year, c.count)).collect::<Vec<_>>(), wanted);
    });
}
