//! W2-workbooks Task 9 (K26 to K29): what he is asked about his past workbooks, and what a click of
//! his stores. Every shop, heading, name and amount is invented.
use super::{tests::{add, category, code, shop, NOW}, *};
use crate::intake::{common, fixture::Home};
use harvest_core::{
    file::ledger::{Books, Note, Place},
    kind,
    model::{self, ids::DocumentId, Answer, Context, Decision, ExportKept, Random, Refused},
    money::Money,
    read::book::{Book, Outcome, PastRow, Sheet, Shape, Sort},
    rows::Region,
};
use std::{collections::BTreeSet, sync::Arc};

const CLAY: &str = "CEDAR CLAY SUPPLY";

/// A row of a workbook: one payment of a shop under a heading.
fn row(line: i32, heading: &str, name: &str, cents: i64, day: Option<common::Day>) -> PastRow {
    PastRow {
        at: Region { page: 1, left: 2, top: line, right: 3, bottom: line + 1 },
        name: Some(name.to_owned()),
        day: day.map(common::date),
        day_text: day.map(|d| format!("{:04}-{:02}-{:02}", d.0, d.1, d.2)),
        paid_with: vec![],
        heading: heading.to_owned(),
        amount: Money::from_cents(cents),
        times: 1,
        sort: Sort::Payment,
    }
}

/// A workbook stored as one of a past year, with the rows read from it. Returns its id.
fn workbook(books: &mut Books, n: u8, name: &str, sheets: Vec<Sheet>) -> String {
    let file = model::File { sha256: [n; 32], name, bytes: 10, media_type: kind::WORKBOOK, pages: None };
    let (mut mint, id) = (Random, DocumentId::of(&[n; 32]));
    let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
    let built = model::refused_change(books, &file, Refused::Book(Outcome::Past), &mut cx).expect("builds").expect("new");
    books.commit(built).expect("commits");
    books.set_book(id.clone(), Some(Arc::new(Book { outcome: Outcome::Past, sheets }))).expect("set");
    id.as_str().to_owned()
}

fn costs(rows: Vec<PastRow>) -> Vec<Sheet> {
    vec![Sheet { number: 1, name: "Costs".into(), shape: Shape::Columns, rows, totals: vec![], outside: vec![] }]
}

fn doc(n: u8) -> String {
    DocumentId::of(&[n; 32]).as_str().to_owned()
}

/// Card 1111 in June of 2024 and 2025, only personal, with the clay shop in both years.
fn shelf() -> Home {
    let home = Home::new();
    home.look(|books| {
        let mut year = |n, y, lines: &[common::Ln]| add(books, n, &common::card("1111", Some((y, 5, 21)), (y, 6, 20), lines));
        year(1, 2024, &[shop(3_000, (2024, 6, 4), CLAY), shop(1_500, (2024, 6, 12), "PRAIRIE GAS")]);
        year(2, 2025, &[
            shop(3_140, (2025, 6, 5), CLAY),
            shop(2_250, (2025, 6, 18), CLAY),
            shop(1_250, (2025, 6, 2), "RIVER HARDWARE #0412 DOVER NH"),
            shop(4_000, (2025, 6, 10), "PRAIRIE GAS"),
        ]);
        let account = books.ledger().rows(2025)[0].account.as_str().to_owned();
        let own = Owns { account, card: None, choice: "personal".to_owned(), name: None };
        assert_eq!(code(&change(books, &Ask::Own { accounts: vec![own] }, Some(2025), None, NOW)), None);
    });
    home
}

fn run(books: &mut Books, ask: Ask) -> Done {
    change(books, &ask, None, None, NOW)
}

fn choose(books: &mut Books, list: &[(&str, Option<i32>)], last: &[&str]) -> Done {
    let books_said = list.iter().map(|(d, y)| BookChoice { document: (*d).to_owned(), year: *y }).collect();
    run(books, Ask::ChooseBooks { books: books_said, last: last.iter().map(|d| (*d).to_owned()).collect() })
}

fn heading(books: &mut Books, said: &[(&str, Option<Meaning>)]) -> Done {
    let headings = said.iter().map(|(h, to)| HeadingChoice { heading: (*h).to_owned(), to: to.clone() }).collect();
    run(books, Ask::SetHeadings { headings })
}

fn view(books: &Books) -> PastView {
    past(books, 0, &BTreeSet::new()).expect("reads")
}

/// The headings that are questions: those he has not answered.
fn open_headings(view: &PastView) -> Vec<&HeadingLine> {
    view.headings.iter().filter(|h| h.said.is_none()).collect()
}

/// The question of one year, with its figures.
fn ask_of(books: &Books, year: i32, looked: &[i32]) -> Option<AgainYear> {
    past_year(books, 0, &looked.iter().copied().collect(), year).expect("reads")
}

fn line_of<'a>(view: &'a PastView, document: &str) -> &'a BookLine {
    view.books.iter().find(|b| b.document == document).expect("the workbook")
}

fn stored(done: Done) -> Option<String> {
    match done {
        Done::Stored { click, .. } => click,
        other => panic!("not stored: {other:?}"),
    }
}

fn nothing_stored(books: &mut Books, ask: Ask, why: Code) {
    let records = books.records().len();
    assert_eq!(code(&run(books, ask.clone())), Some(why), "{ask:?}");
    assert_eq!(books.records().len(), records, "nothing is stored: {ask:?}");
}

// ---- K26: the year ----

/// A workbook's name and rows, and the year proposed and the year its days say.
type YearCase = (&'static str, Vec<PastRow>, Option<i32>, Option<i32>, Option<&'static str>);
/// The headings of one click, and why it is refused.
type HeadingCase = (Vec<(&'static str, Option<Meaning>)>, Code);

/// Would fail if a year were taken from the wrong place, or told when the name and the days agree.
#[test]
fn the_year_is_proposed() {
    let home = shelf();
    home.look(|books| {
        let days = |year: i32, n: usize| -> Vec<PastRow> { (0..n).map(|i| row(1 + i as i32, "Pottery", "A Shop", 100, Some((year, 3, 1 + i as u8)))).collect() };
        let mixed = |a: (i32, usize), b: (i32, usize)| [days(a.0, a.1), days(b.0, b.1)].concat();
        let cases: [YearCase; 8] = [
            // The name and the days agree: the name, and nothing is said of the days.
            ("costs 2021.xlsx", days(2021, 4), Some(2021), None, Some("name")),
            // They differ: the name, with the year the days say.
            ("costs 2021.xlsx", days(2020, 4), Some(2021), Some(2020), Some("name")),
            // No year in the name: the days; none of the next year's few change it.
            ("costs.xlsx", mixed((2019, 3), (2020, 1)), Some(2019), None, Some("dates")),
            ("costs 2021.xlsx", mixed((2021, 3), (2022, 2)), Some(2021), None, Some("name")),
            // Two years in the name say nothing; one of five digits is no year.
            ("costs 2021 2022.xlsx", days(2020, 4), Some(2020), None, Some("dates")),
            ("costs 20211.xlsx", days(2020, 4), Some(2020), None, Some("dates")),
            // Neither: no proposal. Half is not more than half.
            ("costs.xlsx", mixed((2019, 2), (2020, 2)), None, None, None),
            ("costs.xlsx", vec![], None, None, None),
        ];
        for (n, (name, rows, proposed, dates_say, from)) in cases.into_iter().enumerate() {
            let id = workbook(books, 10 + n as u8, name, costs(rows));
            let found = view(books);
            let line = line_of(&found, &id);
            assert_eq!((line.proposed, line.dates_say, line.proposed_from, line.year), (proposed, dates_say, from, None), "{name} {n}");
        }
        // His word replaces the proposal.
        let id = doc(10);
        assert!(stored(choose(books, &[(&id, Some(2020))], &[])).is_some());
        let found = view(books);
        let line = line_of(&found, &id);
        assert_eq!((line.year, line.proposed, line.dates_say, line.proposed_from, line.in_use, line.not_mine), (Some(2020), None, None, None, true, false));
    });
}

#[test]
fn a_year_is_found_in_a_name_only_as_one_number_of_four_digits() {
    assert_eq!(year_in_name("costs 2021.xlsx"), Some(2021));
    assert_eq!(year_in_name("2021-2021"), Some(2021));
    assert_eq!(year_in_name("2021 and 2022"), None);
    assert_eq!(year_in_name("12021"), None);
    assert_eq!(year_in_name("1999"), None);
    assert_eq!(year_in_name("2021"), Some(2021));
    assert_eq!(year_in_name(""), None);
}

/// Would fail if a click about workbooks stored some of it, accepted a year no year can be, or a
/// file that is no workbook.
#[test]
fn his_word_about_the_workbooks_is_all_or_nothing() {
    let home = shelf();
    home.look(|books| {
        let (a, b) = (workbook(books, 5, "a.xlsx", costs(vec![])), workbook(books, 6, "b.xlsx", costs(vec![])));
        let pdf = "urn:harvest:d/".to_owned() + &"1".repeat(64);
        nothing_stored(books, Ask::ChooseBooks { books: vec![BookChoice { document: a.clone(), year: Some(2020) }, BookChoice { document: pdf, year: Some(2021) }], last: vec![] }, Code::NotThere);
        nothing_stored(books, Ask::ChooseBooks { books: vec![BookChoice { document: a.clone(), year: Some(2020) }, BookChoice { document: b.clone(), year: Some(1989) }], last: vec![] }, Code::YearOutOfRange);
        nothing_stored(books, Ask::ChooseBooks { books: vec![BookChoice { document: a.clone(), year: Some(2020) }, BookChoice { document: a.clone(), year: Some(2021) }], last: vec![] }, Code::NotPossible);
        nothing_stored(books, Ask::ChooseBooks { books: vec![], last: vec![] }, Code::NotPossible);
        nothing_stored(books, Ask::ChooseBooks { books: vec![BookChoice { document: a.clone(), year: Some(2020) }], last: vec!["nothing".to_owned()] }, Code::NotThere);
        let found = view(books);
        assert!(found.books.iter().all(|l| l.year.is_none() && !l.not_mine && !l.in_use));
        // A statement is no workbook.
        let statement = DocumentId::of(&[1; 32]).as_str().to_owned();
        nothing_stored(books, Ask::ChooseBooks { books: vec![BookChoice { document: statement, year: Some(2020) }], last: vec![] }, Code::NotThere);
        // "Not a workbook of mine" is his word too, and a later year takes it back.
        stored(choose(books, &[(&a, Some(2020)), (&b, None)], &[]));
        let found = view(books);
        assert_eq!((line_of(&found, &a).year, line_of(&found, &a).in_use), (Some(2020), true));
        assert_eq!((line_of(&found, &b).year, line_of(&found, &b).not_mine, line_of(&found, &b).in_use), (None, true, false));
        stored(choose(books, &[(&b, Some(2021))], &[]));
        let found = view(books);
        assert_eq!((line_of(&found, &b).year, line_of(&found, &b).not_mine), (Some(2021), false));
    });
}

// ---- K27: two of a year ----

/// Would fail if two workbooks of one year were stored without his word which is the last, or the
/// word were not kept, or the counts of rows told what both have.
#[test]
fn two_versions_are_asked_about() {
    let home = shelf();
    home.look(|books| {
        let both = vec![row(1, "Pottery", "Cedar Clay Supply", 2_000, None), row(2, "Pottery", "Corner Cafe", 500, None)];
        let (a, b) = (workbook(books, 5, "first.xlsx", costs(both.clone())), workbook(books, 6, "second.xlsx", costs([both, vec![row(3, "Pottery", "Wax Works", 900, None)]].concat())));
        // One proposed year gives no question: only what he says does.
        assert_eq!(view(books).books.len(), 2);
        let records = books.records().len();
        let two = choose(books, &[(&a, Some(2021)), (&b, Some(2021))], &[]);
        assert_eq!(two, Done::Two { code: Code::TwoOfAYear, only_in: vec![OnlyIn { document: a.clone(), year: 2021, rows: 0 }, OnlyIn { document: b.clone(), year: 2021, rows: 1 }] });
        assert_eq!(books.records().len(), records, "nothing is stored");
        // A word that names neither, or both, is none.
        for last in [vec![], vec![doc(9)], vec![a.clone(), b.clone()]] {
            let last: Vec<&str> = last.iter().map(String::as_str).collect();
            let done = choose(books, &[(&a, Some(2021)), (&b, Some(2021))], &last);
            assert_eq!(code(&done), Some(Code::TwoOfAYear), "{last:?}");
        }
        assert_eq!(books.records().len(), records);
        // With it, in either order of the two: that one is used.
        for (last, other) in [(&a, &b), (&b, &a)] {
            stored(choose(books, &[(&a, Some(2021)), (&b, Some(2021))], &[last]));
            let found = view(books);
            assert_eq!((line_of(&found, last).in_use, line_of(&found, other).in_use), (true, false), "the last one is used");
            assert_eq!((line_of(&found, last).year, line_of(&found, other).year), (Some(2021), Some(2021)));
        }
        // A third for the same year is asked about too, and the word may name a workbook he gave a year before.
        let c = workbook(books, 7, "third.xlsx", costs(vec![row(1, "Pottery", "Moon Tea", 100, None)]));
        let asked = choose(books, &[(&c, Some(2021))], &[]);
        let Done::Two { only_in, .. } = asked else { panic!("asks: {asked:?}") };
        assert_eq!(only_in.iter().map(|o| o.document.as_str()).collect::<Vec<_>>(), [c.as_str(), a.as_str(), b.as_str()]);
        stored(choose(books, &[(&c, Some(2021))], &[&a]));
        let found = view(books);
        assert_eq!((line_of(&found, &a).in_use, line_of(&found, &b).in_use, line_of(&found, &c).in_use), (true, false, false));
    });
}

// ---- K28: headings ----

/// Would fail if a rule of section 6 were out of order, if two at one step were proposed, or if "no
/// cost of the business" were ever the proposal.
#[test]
fn headings_are_proposed() {
    let home = shelf();
    home.look(|books| {
        let pottery = category(books, "Pottery");
        let candles = category(books, "Candles");
        let gas = category(books, "Gas and Oil");
        let _ = (category(books, "Kiln"), category(books, "Kiln works"));
        let lines = |rows: &[(&str, &str)], year| rows.iter().enumerate().map(|(n, (h, name))| row(1 + n as i32, h, name, 100 + n as i64, Some((year, 3, 1)))).collect::<Vec<_>>();
        // The older workbook: one heading for each rule, and the newest has the two that the shops rule needs.
        let old = lines(&[
            ("POTTERY", "Cedar Clay Supply"),
            ("Gas & Oil", "Prairie Gas"),
            ("Candles and wax", "Moon Tea"),
            ("Materials", "Shop A"),
            ("Materials", "Shop B"),
            ("Materials", "Shop C"),
            ("Materials", "Shop D"),
            ("Studio rent", "Old Landlord"),
            ("Kiln fees", "Kiln Co"),
            ("Fares", "Bus"),
            ("Fares", "Bus"),
            ("Fares", "Train"),
            // A heading of nothing but marks is no heading.
            ("***", "Odd One"),
        ], 2023);
        let new = lines(&[
            ("Kiln supplies", "Shop A"),
            ("Kiln supplies", "Shop B"),
            ("Kiln supplies", "Shop C"),
            ("Kiln supplies", "Shop Z"),
            ("Postage", "Bus"),
            ("Postage", "Train"),
            ("Postage", "Moon Tea"),
        ], 2024);
        let (older, newer) = (workbook(books, 5, "old.xlsx", costs(old)), workbook(books, 6, "new.xlsx", costs(new)));
        stored(choose(books, &[(&older, Some(2023)), (&newer, Some(2024))], &[]));
        let found = view(books);
        let of = |name: &str| found.headings.iter().find(|h| h.name == name).unwrap_or_else(|| panic!("{name}: {:?}", found.headings));
        let key = |name: &str| harvest_core::file::past::compared(name);
        // Compared texts are equal, with "&" read as "and".
        assert_eq!(of("POTTERY").proposed, Some(Proposal::Category { category: pottery }));
        assert_eq!(of("Gas & Oil").proposed, Some(Proposal::Category { category: gas }));
        // One begins with the first word of the other.
        assert_eq!(of("Candles and wax").proposed, Some(Proposal::Category { category: candles }));
        // Three shops, and half of the rows, are the newest workbook's under one heading.
        assert_eq!(of("Materials").proposed, Some(Proposal::As { r#as: key("Kiln supplies") }));
        // Nothing of that: a new category of this name. Two at one step: none.
        assert_eq!(of("Studio rent").proposed, Some(Proposal::New { new: "Studio rent".to_owned() }));
        assert_eq!(of("Kiln fees").proposed, None, "Kiln and Kiln works both fit");
        assert!(found.headings.iter().all(|h| !h.heading.is_empty()), "{:?}", found.headings);
        // Two shops are not three.
        assert_eq!(of("Fares").proposed, Some(Proposal::New { new: "Fares".to_owned() }));
        // What each shows: the compared text to send back, its years and rows, its most frequent shops.
        let fares = of("Fares");
        assert_eq!((fares.heading.as_str(), fares.years.as_slice(), fares.rows), ("FARES", [2023].as_slice(), 3));
        assert_eq!(fares.shops, ["Bus", "Train"]);
        assert_eq!(of("Materials").shops, ["Shop A", "Shop B", "Shop C"]);
        // The newest workbook first, and then by name.
        let order: Vec<&str> = found.headings.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(&order[..2], ["Kiln supplies", "Postage"]);
    });
}

/// Would fail if a heading he said is no cost of the business were proposed to another, or one he
/// has answered stayed on the screen.
#[test]
fn no_cost_of_the_business_is_never_proposed_and_an_answer_leaves_the_screen() {
    let home = shelf();
    home.look(|books| {
        let shops = ["Shop A", "Shop B", "Shop C"];
        let old: Vec<PastRow> = shops.iter().enumerate().map(|(n, s)| row(1 + n as i32, "Materials", s, 100, None)).collect();
        let new: Vec<PastRow> = shops.iter().enumerate().map(|(n, s)| row(1 + n as i32, "Kiln supplies", s, 100, None)).collect();
        let (older, newer) = (workbook(books, 5, "old.xlsx", costs(old)), workbook(books, 6, "new.xlsx", costs(new)));
        stored(choose(books, &[(&older, Some(2023)), (&newer, Some(2024))], &[]));
        let found = view(books);
        assert_eq!(found.headings.len(), 2);
        let materials = found.headings.iter().find(|h| h.name == "Materials").expect("on the screen");
        assert_eq!(materials.proposed, Some(Proposal::As { r#as: "KILNSUPPLIES".to_owned() }));
        // The newest heading is no cost of the business: nothing is proposed in its place.
        stored(heading(books, &[("KILNSUPPLIES", None)]));
        let found = view(books);
        assert_eq!(open_headings(&found).iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), ["Materials"]);
        assert_eq!(open_headings(&found)[0].proposed, Some(Proposal::New { new: "Materials".to_owned() }));
        // Said to be one of his categories, it is proposed as that one.
        let kiln = category(books, "Kiln stuff");
        stored(heading(books, &[("MATERIALS", Some(Meaning::Category(kiln)))]));
        assert!(open_headings(&view(books)).is_empty());
    });
}

/// Would fail if a click stored some of its answers, or left a category behind when it was refused.
#[test]
fn one_screens_click_stores_all_its_answers_or_none() {
    let home = shelf();
    home.look(|books| {
        let rows = |h: &str| vec![row(1, h, "Shop A", 100, None)];
        let sheets = ["Rent", "Fares", "Wax"].iter().enumerate().map(|(n, h)| Sheet { number: 1 + n as u32, name: (*h).to_owned(), shape: Shape::Columns, rows: rows(h), totals: vec![], outside: vec![] }).collect();
        let id = workbook(books, 5, "old.xlsx", sheets);
        stored(choose(books, &[(&id, Some(2023))], &[]));
        let pottery = category(books, "Pottery");
        let before = (books.categories().expect("reads").len(), books.records().len());
        let said = |a: &Books| a.ledger().answers().headings.len();
        // A heading that is not on any workbook, a name that is taken, one that is blank or too long, and a category that is not there.
        let long = "x".repeat(81);
        let gone = format!("urn:harvest:c/{}", "0".repeat(32));
        let cases: Vec<HeadingCase> = vec![
            (vec![("RENT", Some(Meaning::New("Studio rent".into()))), ("NOWHERE", None)], Code::NotThere),
            (vec![("RENT", Some(Meaning::New("Studio rent".into()))), ("FARES", Some(Meaning::New("  ".into())))], Code::NameBlank),
            (vec![("RENT", Some(Meaning::New("Studio rent".into()))), ("FARES", Some(Meaning::New(long)))], Code::NameLong),
            (vec![("RENT", Some(Meaning::New("Studio rent".into()))), ("FARES", Some(Meaning::Category(gone)))], Code::NotThere),
            (vec![("RENT", Some(Meaning::New("Studio rent".into()))), ("FARES", Some(Meaning::Category("no id".into())))], Code::NotThere),
            (vec![("RENT", None), ("RENT", Some(Meaning::Category(pottery.clone())))], Code::NotPossible),
            (vec![], Code::NotPossible),
        ];
        for (list, why) in cases {
            nothing_stored(books, Ask::SetHeadings { headings: list.iter().map(|(h, to)| HeadingChoice { heading: (*h).to_owned(), to: to.clone() }).collect() }, why);
            assert_eq!((books.categories().expect("reads").len(), said(books), books.records().len()), (before.0, 0, before.1), "{why:?}");
        }
        // Whole: two headings of one new name share it.
        let done = heading(books, &[("RENT", Some(Meaning::New("Studio rent".into()))), ("FARES", Some(Meaning::New("studio rent".into()))), ("WAX", None)]);
        assert!(stored(done).is_some());
        assert_eq!((books.categories().expect("reads").len(), said(books)), (before.0 + 1, 3));
        assert!(open_headings(&view(books)).is_empty());
    });
}

// ---- K29: payments his workbooks list as costs ----

/// His workbook of 2023 says the clay shop is Pottery: the two clay charges of 2025 and the one of
/// 2024 are due.
fn taught(books: &mut Books) -> String {
    let pottery = workbook(books, 5, "costs 2023.xlsx", costs(vec![row(1, "Pottery", "Cedar Clay Supply", 2_000, None)]));
    stored(choose(books, &[(&pottery, Some(2023))], &[]));
    stored(heading(books, &[("POTTERY", Some(Meaning::New("Pottery".into())))]));
    pottery
}

fn charges_of(books: &Books, year: i32, text: &str) -> Vec<String> {
    let mut found: Vec<String> = books.ledger().rows(year).into_iter().filter(|r| r.texts.iter().any(|t| t == text)).map(|r| r.id.as_str().to_owned()).collect();
    found.sort();
    found
}

fn places(books: &Books, charge: &str) -> Vec<Place> {
    let id = harvest_core::model::ids::TransactionId::parse(charge).expect("an id");
    books.ledger().why(&id).into_iter().map(|p| p.0).collect()
}

fn say(books: &mut Books, year: i32, charges: &[String], ask: bool, seen: Option<&str>) -> Done {
    change(books, &Ask::SayAgain { year, charges: charges.to_vec(), ask }, None, seen, NOW)
}

/// Would fail if a year he has begun were moved without being asked, if a stale look were taken for
/// a yes, if what he said stored anything but what he saw, or if it were asked twice.
#[test]
fn a_begun_year_is_asked_first() {
    let home = shelf();
    home.look(|books| {
        taught(books);
        let clay = charges_of(books, 2025, CLAY);
        assert_eq!(clay.len(), 2);
        assert_eq!(places(books, &clay[0]), [Place::Personal], "the card is only personal: a workbook moves nothing");
        // Not begun: nothing is asked here, the reader stores it by itself.
        assert_eq!(view(books).again, []);
        // He begins 2025 by filing one payment himself.
        let gas = charges_of(books, 2025, "PRAIRIE GAS");
        let supplies = category(books, "Supplies");
        stored(run(books, Ask::File { charges: gas, used: Used { used: "business".to_owned(), category: Some(supplies), to: vec![] }, payee: None, offered: false }));
        let found = view(books);
        assert_eq!(found.again, [Again { year: 2025, count: 2 }], "the list has no figures");
        assert_eq!(ask_of(books, 2024, &[]), None, "none is asked of a year not begun");
        let ask = &ask_of(books, 2025, &[]).expect("asked");
        assert_eq!((ask.year, &ask.charges), (2025, &clay));
        assert!(!ask.changes.is_empty() && ask.changes.iter().all(|c| c.year == 2025), "{:?}", ask.changes);
        assert!(ask.changes.iter().any(|c| c.place.kind == "not_filed" && c.after.count > c.before.count));
        // Nothing is stored without his yes, or with the figures of another time.
        let records = books.records().len();
        let Done::Also { code: Code::AlsoChanges, changes, seen } = say(books, 2025, &clay, true, None) else { panic!("asks first") };
        assert_eq!((&changes, &seen), (&ask.changes, &ask.seen));
        assert_eq!(code(&say(books, 2025, &clay, true, Some("0000000000000000"))), Some(Code::AlsoChanges));
        assert_eq!(books.records().len(), records);
        assert_eq!(places(books, &clay[0]), [Place::Personal]);
        // A payment twice in one click is refused before anything else.
        assert_eq!(code(&say(books, 2025, &[clay[0].clone(), clay[0].clone()], true, Some(&seen))), Some(Code::NotPossible));
        // Of what is due and nothing else: another year's, or a payment that is no cost.
        let other = charges_of(books, 2025, "RIVER HARDWARE #0412 DOVER NH");
        assert_eq!(code(&say(books, 2025, &other, true, Some(&seen))), Some(Code::SuggestionChanged));
        assert_eq!(code(&say(books, 2024, &clay, true, Some(&seen))), Some(Code::SuggestionChanged));
        assert_eq!(code(&say(books, 2025, &["nothing".to_owned()], true, Some(&seen))), Some(Code::NotThere));
        assert_eq!(code(&say(books, 2025, &[], true, Some(&seen))), Some(Code::NotThere));
        assert_eq!(books.records().len(), records);
        // His yes, with what he saw: stored, with its click, and the payments wait under "To sort".
        let Done::Stored { click: Some(click), changed, .. } = say(books, 2025, &clay, true, Some(&seen)) else { panic!("stored") };
        assert!(changed.iter().any(|c| c.year == 2025 && c.place.kind == "not_filed"));
        for c in &clay {
            assert_eq!(places(books, c), [Place::NotFiled]);
            let id = harvest_core::model::ids::TransactionId::parse(c).expect("an id");
            assert!(books.ledger().notes(&id).iter().any(|n| matches!(n, Note::CardIsPersonal(_))));
        }
        // Not asked twice for one state of the records, nor after he undoes it.
        assert_eq!(view(books).again, []);
        assert_eq!(code(&say(books, 2025, &clay, true, Some(&seen))), Some(Code::SuggestionChanged));
        let undone = change(books, &Ask::Undo { click }, Some(2025), None, NOW);
        assert_eq!(code(&undone), None);
        assert_eq!(places(books, &clay[0]), [Place::Personal]);
        assert_eq!(view(books).again, [], "after an undo never again");
    });
}

/// Would fail if "They are personal" moved a payment, or were asked about again, or needed a look.
#[test]
fn they_are_personal_is_stored_and_not_asked_again() {
    let home = shelf();
    home.look(|books| {
        taught(books);
        let clay = charges_of(books, 2025, CLAY);
        let gas = charges_of(books, 2025, "PRAIRIE GAS");
        stored(run(books, Ask::File { charges: gas, used: Used { used: "personal".to_owned(), category: None, to: vec![] }, payee: None, offered: false }));
        assert_eq!(view(books).again.len(), 1);
        assert!(stored(say(books, 2025, &clay[..1], false, None)).is_some());
        for c in &clay[..1] {
            assert_eq!(places(books, c), [Place::Personal]);
        }
        // The one he left is still asked about; the one he said is personal is not.
        let found = view(books);
        assert_eq!(found.again, [Again { year: 2025, count: 1 }]);
        assert_eq!(ask_of(books, 2025, &[]).map(|a| a.charges), Some(clay[1..].to_vec()));
        assert_eq!(code(&say(books, 2025, &clay[..1], false, None)), Some(Code::SuggestionChanged));
    });
}

/// Would fail if the year at the top were not asked about before it is moved, or if anything were
/// asked while a workbook waits to be read.
#[test]
fn the_year_at_the_top_is_asked_about_and_nothing_while_a_workbook_waits() {
    let home = shelf();
    home.look(|books| {
        taught(books);
        assert_eq!(view(books).again, [], "2024 is not begun, and not at the top");
        let found = past(books, 0, &BTreeSet::from([2024])).expect("reads");
        assert_eq!(found.again, [Again { year: 2024, count: 1 }]);
        let ask = ask_of(books, 2024, &[2024]).expect("asked");
        assert_eq!(ask.charges.len(), 1);
        assert!(ask.changes.iter().all(|c| c.year == 2024), "only the years that matter");
        // A workbook waits to be read: its labels are not all there.
        let waiting = past(books, 1, &BTreeSet::from([2024])).expect("reads");
        assert_eq!((waiting.reading, &waiting.again), (1, &vec![]));
        assert_eq!(past_year(books, 1, &BTreeSet::from([2024]), 2024).expect("reads"), None, "nothing is asked while a workbook waits");
        // The year at the top is asked as a begun one is.
        let Done::Also { seen, .. } = say(books, 2024, &ask.charges, true, None) else { panic!("asks") };
        assert_eq!(seen, ask.seen);
        let moved = say(books, 2024, &ask.charges, true, Some(&seen));
        assert!(stored(moved).is_some());
    });
}

/// Would fail if a workbook moved a payment of an exported year, asked about or told.
#[test]
fn an_exported_year_is_never_asked_about() {
    let home = shelf();
    home.look(|books| {
        taught(books);
        let gas = charges_of(books, 2025, "PRAIRIE GAS");
        stored(run(books, Ask::File { charges: gas, used: Used { used: "personal".to_owned(), category: None, to: vec![] }, payee: None, offered: false }));
        let clay = charges_of(books, 2025, CLAY);
        let seen = ask_of(books, 2025, &[]).expect("asked").seen;
        let export = ExportKept {
            year: 2025,
            number: 1,
            workbook: [0xab; 32],
            packet: [0x0c; 32],
            workbook_name: "Rental 2025 workbook.xlsx".to_owned(),
            packet_name: "Rental 2025 papers.zip".to_owned(),
            only_sums: false,
            figures: vec![],
        };
        let (mut mint, answer) = (Random, Answer { decision: Decision::Export(export), reason: None });
        let built = model::answer_change(books, &[answer], &mut Context { now: model::lit::Time(NOW), mint: &mut mint }).expect("answers");
        books.commit(built).expect("commits");
        assert_eq!(view(books).again, []);
        assert_eq!(code(&say(books, 2025, &clay, true, Some(&seen))), Some(Code::SuggestionChanged));
        assert_eq!(code(&say(books, 2025, &clay, false, None)), Some(Code::SuggestionChanged));
        assert_eq!(places(books, &clay[0]), [Place::Personal]);
    });
}

// ---- K30 and the workbooks listed ----

/// Would fail if an amount of a row, a path, or a long number left in a name or a heading.
#[test]
fn nothing_private_leaves() {
    let home = shelf();
    home.look(|books| {
        let rows = vec![
            row(1, "Account 123456789012", "Shop 98765432109", 1_234_567, Some((2023, 3, 1))),
            row(2, "Account 123456789012", "Shop 98765432109", 7_654_321, Some((2023, 3, 2))),
        ];
        let hidden = Sheet { number: 2, name: "Old 123456789012".into(), shape: Shape::Hidden, rows: vec![], totals: vec![], outside: vec![] };
        let sheets = [costs(rows), vec![hidden]].concat();
        let id = workbook(books, 5, "costs-1234567890.xlsx", sheets);
        stored(choose(books, &[(&id, Some(2023))], &[]));
        let text = serde_json::to_string(&view(books)).expect("json");
        for private in ["12345.67", "76543.21", "1234567", "7654321", "123456789012", "98765432109", "1234567890", "/Users", "C:", "\\\\"] {
            assert!(!text.contains(private), "{private} in {text}");
        }
        assert!(text.contains("costs-\u{2026}7890.xlsx") && text.contains("\"why\":\"hidden\""), "{text}");
        assert!(text.contains("Shop \u{2026}2109") && text.contains("ACCOUNT\u{2026}9012"), "{text}");
        // And what is cut still finds its heading again.
        let found = view(books);
        let sent = &found.headings[0].heading;
        assert!(stored(heading(books, &[(sent, None)])).is_some());
        assert!(open_headings(&view(books)).is_empty());
    });
}

/// Would fail if a sheet were not given its reason, or the rows counted from a sheet that is not used.
#[test]
fn the_sheets_not_used_are_named_with_their_reason() {
    let home = shelf();
    home.look(|books| {
        let sheet = |n: u32, name: &str, shape, rows| Sheet { number: n, name: name.into(), shape, rows, totals: vec![], outside: vec![] };
        let sheets = vec![
            sheet(1, "Costs", Shape::Columns, vec![row(1, "Pottery", "A", 1, None), row(2, "Pottery", "B", 1, None)]),
            sheet(2, "Lines", Shape::Lines, vec![row(1, "Wax", "C", 1, None)]),
            sheet(3, "Totals", Shape::NoTotals, vec![]),
            sheet(4, "Overview", Shape::Summary, vec![]),
            sheet(5, "Empty", Shape::NoAmounts, vec![]),
            sheet(6, "Old", Shape::Hidden, vec![]),
        ];
        let id = workbook(books, 5, "costs.xlsx", sheets);
        let found = view(books);
        let line = line_of(&found, &id);
        assert_eq!(line.rows, 3);
        let why: Vec<(&str, &str)> = line.not_used.iter().map(|n| (n.sheet.as_str(), n.why)).collect();
        assert_eq!(why, [("Totals", "no_totals"), ("Overview", "summary"), ("Empty", "no_amounts"), ("Old", "hidden")]);
        assert_eq!(line.added, NOW);
        // A workbook that was not read yet is listed with no rows; one that is no past workbook is not listed.
        let file = model::File { sha256: [9; 32], name: "unread.xlsx", bytes: 10, media_type: kind::WORKBOOK, pages: None };
        let mut mint = Random;
        let mut cx = Context { now: model::lit::Time(NOW), mint: &mut mint };
        let built = model::refused_change(books, &file, Refused::Book(Outcome::Past), &mut cx).expect("builds").expect("new");
        books.commit(built).expect("commits");
        let blank = model::File { sha256: [8; 32], name: "blank.xlsx", bytes: 10, media_type: kind::WORKBOOK, pages: None };
        let built = model::refused_change(books, &blank, Refused::Book(Outcome::Blank), &mut cx).expect("builds").expect("new");
        books.commit(built).expect("commits");
        let found = view(books);
        assert_eq!(found.books.len(), 2);
        assert_eq!(line_of(&found, &doc(9)).rows, 0);
    });
}

/// Would fail if the years of two groups were not told with each group, or a year of two taken for
/// one list of four.
#[test]
fn each_year_with_more_than_one_workbook_is_asked_with_its_year() {
    let home = shelf();
    home.look(|books| {
        let ids: Vec<String> = (5..9).map(|n| workbook(books, n, &format!("w{n}.xlsx"), costs(vec![row(1, "Pottery", &format!("Shop {n}"), 100, None)]))).collect();
        let list = [(&ids[0], 2021), (&ids[1], 2021), (&ids[2], 2022), (&ids[3], 2022)].map(|(d, y)| (d.as_str(), Some(y)));
        let Done::Two { only_in, .. } = choose(books, &list, &[]) else { panic!("asks") };
        let found: Vec<(&str, i32, u32)> = only_in.iter().map(|o| (o.document.as_str(), o.year, o.rows)).collect();
        assert_eq!(found, [(ids[0].as_str(), 2021, 1), (ids[1].as_str(), 2021, 1), (ids[2].as_str(), 2022, 1), (ids[3].as_str(), 2022, 1)]);
        // One word for each of the years is enough.
        stored(choose(books, &list, &[ids[1].as_str(), ids[2].as_str()]));
        let found = view(books);
        assert_eq!(found.books.iter().filter(|b| b.in_use).map(|b| b.document.as_str()).collect::<BTreeSet<_>>(), BTreeSet::from([ids[1].as_str(), ids[2].as_str()]));
    });
}

/// Would fail if two headings that differ only inside a long number were sent as one, took each
/// other's answer, or sent the number.
#[test]
fn two_headings_with_one_cut_form_are_told_apart_and_never_send_the_number() {
    let home = shelf();
    home.look(|books| {
        let rows = vec![row(1, "Card 12345674444", "Shop A", 100, None), row(2, "Card 99999994444", "Shop B", 100, None)];
        let id = workbook(books, 5, "old.xlsx", costs(rows));
        stored(choose(books, &[(&id, Some(2023))], &[]));
        let found = view(books);
        let sent: Vec<String> = found.headings.iter().map(|h| h.heading.clone()).collect();
        assert_eq!(sent.len(), 2);
        assert_ne!(sent[0], sent[1]);
        assert!(sent.iter().all(|s| !s.contains("1234567") && !s.contains("9999999")), "{sent:?}");
        let (first, second) = (&found.headings[0], &found.headings[1]);
        stored(heading(books, &[(&first.heading, None)]));
        let left = view(books);
        assert_eq!(open_headings(&left).iter().map(|h| h.name.as_str()).collect::<Vec<_>>(), [second.name.as_str()], "only the one he answered");
    });
}

/// Would fail if what he answered were not on the list after the questions, newest workbook first,
/// or could not be changed in one click that moves no figure; or if a new name he has took another category.
#[test]
fn answered_headings_follow_the_questions_and_can_be_changed() {
    let home = shelf();
    home.look(|books| {
        let sheet = |n: u32, h: &str| Sheet { number: n, name: h.to_owned(), shape: Shape::Columns, rows: vec![row(1, h, "Shop A", 100, None)], totals: vec![], outside: vec![] };
        let (old, new) = (workbook(books, 5, "old.xlsx", vec![sheet(1, "Rent"), sheet(2, "Fares")]), workbook(books, 6, "new.xlsx", vec![sheet(1, "Wax"), sheet(2, "Tea")]));
        stored(choose(books, &[(&old, Some(2022)), (&new, Some(2023))], &[]));
        let pottery = category(books, "Pottery");
        assert_eq!(open_headings(&view(books)).len(), 4);
        // Answered: the one of the older workbook as a category, the newer one as no cost.
        stored(heading(books, &[("RENT", Some(Meaning::Category(pottery.clone()))), ("WAX", None)]));
        let found = view(books);
        let order: Vec<(&str, Option<&HeadingSays>)> = found.headings.iter().map(|h| (h.name.as_str(), h.said.as_ref())).collect();
        let (category_says, no_cost) = (HeadingSays::Category { category: pottery.clone() }, HeadingSays::NoCost { no_cost: true });
        assert_eq!(order, [("Tea", None), ("Fares", None), ("Wax", Some(&no_cost)), ("Rent", Some(&category_says))]);
        assert!(found.headings.iter().filter(|h| h.said.is_some()).all(|h| h.proposed.is_none()));
        assert_eq!(open_headings(&found).len(), 2, "only the unanswered are questions");
        // Changed later: one click, and no figure moves.
        let Done::Stored { changed, .. } = heading(books, &[("RENT", None), ("WAX", Some(Meaning::New("pottery".into())))]) else { panic!("stored") };
        assert!(changed.is_empty(), "{changed:?}");
        let found = view(books);
        let said = |name: &str| found.headings.iter().find(|h| h.name == name).and_then(|h| h.said.clone());
        assert_eq!((said("Rent"), said("Wax")), (Some(no_cost), Some(category_says)), "a new name he has is that category");
        assert_eq!(books.categories().expect("reads").iter().filter(|c| c.1 == "Pottery").count(), 1);
    });
}
