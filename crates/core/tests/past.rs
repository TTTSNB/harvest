//! W2-workbooks section 7, Task 6 (K16 to K18): what past workbooks teach the ledger, and what they
//! may never move. Every shop, heading and amount is invented and every seed is fixed.
#[path = "common/house.rs"]
mod house;
mod common;
use common::*;
use harvest_core::{
    file::{
        ledger::{Books, Complete, Input, Ledger, Note, PastDue, Place, Year},
        history::{Record, Side, Suggestion},
        merchant,
        past::{compared, How, LabelId},
    },
    model::{ids::*, *},
    money::Money,
    read::book::{Book, Outcome, PastRow, Sheet, Shape, Sort},
    rows::Region,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const JUNE: (Day, Day) = ((2025, 5, 21), (2025, 6, 20));
const TODAY: Day = (2026, 3, 1);
const CLAY: &str = "CEDAR CLAY SUPPLY";

fn shop(cents: i64, day: Day, text: &str) -> Ln {
    Ln { description: vec![text.into()], ..on(cents, day) }
}

/// A row of a workbook: a payment of one shop under one heading, in line `line`.
fn line(line: i32, name: &str, cents: i64, heading: &str, day: Option<Day>) -> PastRow {
    PastRow {
        at: Region { page: 1, left: 2, top: line, right: 3, bottom: line + 1 },
        name: Some(name.to_owned()),
        day: day.map(date),
        day_text: day.map(|d| format!("{:04}-{:02}-{:02}", d.0, d.1, d.2)),
        paid_with: vec![],
        heading: heading.to_owned(),
        amount: Money::from_cents(cents),
        times: 1,
        sort: Sort::Payment,
    }
}

fn book(rows: Vec<PastRow>) -> Arc<Book> {
    let sheet = Sheet { number: 1, name: "Costs".into(), shape: Shape::Columns, rows, totals: vec![], outside: vec![] };
    Arc::new(Book { outcome: Outcome::Past, sheets: vec![sheet] })
}

/// The records and their ledger, a workbook's file among the papers, and two clay charges.
struct Shelf {
    books: Books,
    mint: Counted,
    _dir: tempfile::TempDir,
    pottery: CategoryId,
    candles: CategoryId,
    /// The two charges at CEDAR CLAY SUPPLY.
    clay: [TransactionId; 2],
    all: Vec<TransactionId>,
}

/// The card is only personal when `personal` says so. The second paper stands for a workbook's file.
fn shelf(personal: bool) -> Shelf {
    let mut w = World::new();
    let first = [
        shop(1_250, (2025, 6, 2), "RIVER HARDWARE #0412 DOVER NH"),
        shop(3_140, (2025, 6, 5), CLAY),
        shop(2_250, (2025, 6, 18), CLAY),
        shop(4_000, (2025, 6, 10), "PRAIRIE GAS"),
    ];
    w.add(1, &card("1111", Some(JUNE.0), JUNE.1, &first));
    w.add_as(2, &card("2222", Some(JUNE.0), JUNE.1, &[shop(-9_900, (2025, 6, 4), "PAYMENT THANK YOU")]), Account::New, &[]);
    let account = w.model.documents().into_iter().find(|d| d.id == doc(1)).and_then(|d| d.account).expect("an account");
    if personal {
        let owner = Owner { whose: Whose::Own(UsedFor::Personal), card: None, since: None };
        w.answer(Decision::Owner(account, owner));
    }
    let (pottery, candles) = (w.category("Pottery", CategoryKind::Expense), w.category("Candles", CategoryKind::Expense));
    let clay = [w.id(2025, 3_140), w.id(2025, 2_250)];
    let all = w.rows(2025).into_iter().map(|r| r.id).collect();
    let World { dir, model, mint } = w;
    Shelf { books: Books::open(model, date(TODAY)).expect("opens"), mint, _dir: dir, pottery, candles, clay, all }
}

impl Shelf {
    fn built(&mut self, decisions: Vec<Decision>) -> Built {
        let answers: Vec<Answer> = decisions.into_iter().map(|decision| Answer { decision, reason: Some("because".into()) }).collect();
        answer_change(self.books.model(), &answers, &mut Context { now: NOW, mint: &mut self.mint }).expect("answers")
    }
    fn say(&mut self, decision: Decision) -> ClickId {
        let built = self.built(vec![decision]);
        let click = built.click().cloned().expect("a click");
        self.books.commit(built).expect("commits");
        click
    }
    fn undo(&mut self, click: &ClickId) -> ClickId {
        let built = undo_change(self.books.model(), Undo::Click(click), &mut Context { now: NOW, mint: &mut self.mint }).expect("undoes");
        let click = built.click().cloned().expect("a click");
        self.books.commit(built).expect("commits");
        click
    }
    /// His word that file `n` is his workbook of a year, and the rows read from it.
    fn workbook(&mut self, n: u8, year: i32, rows: Vec<PastRow>) -> ClickId {
        self.books.set_book(doc(n), Some(book(rows))).expect("set");
        self.say(Decision::PastBook(doc(n), Some(year)))
    }
    fn heading(&mut self, text: &str, to: Option<&CategoryId>) -> ClickId {
        self.say(Decision::Heading(compared(text), to.cloned()))
    }
    fn place_of(&self, t: &TransactionId) -> Vec<Place> {
        self.books.ledger().why(t).into_iter().map(|p| p.0).collect()
    }
    fn due(&self) -> Vec<PastDue> {
        self.books.past_due(&BTreeSet::new()).expect("reads")
    }
}

/// Every figure and place of every year, and how right the learned rule was.
type Pieces = Vec<(Place, Money)>;

#[derive(PartialEq, Eq)]
struct Figures {
    years: Vec<(Year, Complete)>,
    charges: Vec<(Pieces, Vec<Note>)>,
    records: [Record; 2],
}

fn figures(s: &Shelf) -> Figures {
    let l = s.books.ledger();
    let years = [2024, 2025].iter().map(|&y| (l.year(y).expect("a year"), l.complete(y))).collect();
    let charges = s.all.iter().map(|t| (l.why(t).into_iter().map(|p| (p.0, p.1)).collect(), l.notes(t))).collect();
    Figures { years, charges, records: [l.record(false), l.record(true)] }
}

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % n as u64) as usize
    }
}

const SHOPS: [(&str, i64, Day); 5] = [
    (CLAY, 3_140, (2025, 6, 5)),
    (CLAY, 2_250, (2025, 6, 18)),
    ("RIVER HARDWARE #0412 DOVER NH", 1_250, (2025, 6, 2)),
    ("Prairie Gas", 4_000, (2025, 6, 10)),
    ("Nobody Known", 777, (2025, 1, 1)),
];
const HEADINGS: [&str; 3] = ["Pottery", "Candles", "Gas & Oil"];

/// A workbook of random rows, some of them the very payments of the papers.
fn random_book(r: &mut Random) -> Arc<Book> {
    let rows = (0..1 + r.below(6))
        .map(|n| {
            let (name, cents, day) = SHOPS[r.below(SHOPS.len())];
            let day = [Some(day), None][r.below(2)];
            line(1 + n as i32, name, cents, HEADINGS[r.below(3)], day)
        })
        .collect();
    book(rows)
}

/// K16. Whatever workbooks he gives, whatever he says of them: no place, total, completeness,
/// note or record moves, and the ledger is what the records and the same workbooks make afresh.
/// 300 random sets of workbooks, answers and undos, 15 to each set of records.
#[test]
fn labels_move_nothing() {
    let mut taught = 0;
    for group in 0..20u64 {
        let mut s = shelf(group % 2 == 0);
        let first = figures(&s);
        let (pottery, candles) = (s.pottery.clone(), s.candles.clone());
        let mut clicks: Vec<ClickId> = vec![];
        for set in 0..15u64 {
            let seed = group * 15 + set;
            let mut r = Random(seed);
            for step in 0..6 {
                match r.below(10) {
                    0..=2 => s.books.set_book(doc(1 + r.below(2) as u8), Some(random_book(&mut r))).expect("set"),
                    3 => s.books.set_book(doc(1 + r.below(2) as u8), None).expect("set"),
                    4..=6 => {
                        let year = [Some(2024), Some(2025), None][r.below(3)];
                        clicks.push(s.say(Decision::PastBook(doc(1 + r.below(2) as u8), year)));
                    }
                    7 | 8 => {
                        let to = [Some(&pottery), Some(&candles), None][r.below(3)];
                        clicks.push(s.heading(HEADINGS[r.below(3)], to));
                    }
                    _ if !clicks.is_empty() => {
                        let click = clicks.remove(r.below(clicks.len()));
                        s.undo(&click);
                    }
                    _ => {}
                }
                assert!(figures(&s) == first, "set {seed}, step {step}: a figure moved");
                let fresh = s.books.afresh().expect("afresh");
                assert!(fresh.same(s.books.ledger()), "set {seed}, step {step}: not what the same books make afresh");
                assert!(fresh.labels() == s.books.ledger().labels(), "set {seed}, step {step}");
                taught += usize::from(!s.books.ledger().labels().all().is_empty());
            }
        }
    }
    // A property over nothing proves nothing: workbooks did teach in many of the steps.
    assert!(taught > 400, "{taught} of 1,800 steps had labels");
}

/// K17, and the table of section 7, a line each.
#[test]
fn asked_again_by_hand() {
    let mut s = shelf(true);
    let [one, two] = s.clay.clone();
    let pottery = s.pottery.clone();
    // A year before: he filed CEDAR CLAY SUPPLY under Pottery. It is the shop's text, not a payment.
    s.workbook(2, 2024, vec![line(1, CLAY, 2_000, "Pottery", None)]);
    assert_eq!(s.due(), [], "no answer for the heading: no label");
    s.heading("Pottery", Some(&pottery));
    assert_eq!(s.place_of(&one), [Place::Personal], "the card is only personal; a workbook moves nothing");
    let mut both = vec![(one.clone(), pottery.clone()), (two.clone(), pottery.clone())];
    both.sort();
    let want = vec![PastDue { year: 2025, charges: both }];
    assert_eq!(s.due(), want, "both clay charges, with their year; not the hardware or the gas");

    // An exported year is never due.
    assert_eq!(s.books.past_due(&[2025].into()).expect("reads"), []);
    // Stored: they are asked about again, with or without the workbook.
    let built = past_due_change(s.books.model(), &want[0].charges, &mut Context { now: NOW, mint: &mut s.mint }).expect("builds");
    let click = built.click().cloned().expect("a click");
    s.books.commit(built).expect("commits");
    assert_eq!(s.place_of(&one), [Place::NotFiled]);
    assert!(s.books.ledger().notes(&one).contains(&Note::CardIsPersonal(pottery.clone())));
    s.books.set_book(doc(2), None).expect("set");
    assert_eq!(s.place_of(&one), [Place::NotFiled], "no workbook set: it still stands");
    assert!(s.books.ledger().notes(&one).contains(&Note::CardIsPersonal(pottery.clone())));
    assert_eq!(s.due(), [], "and is not due again");

    // Undone: personal, and never due again, whatever the workbooks say.
    s.undo(&click);
    s.books.set_book(doc(2), Some(book(vec![line(1, CLAY, 2_000, "Pottery", None)]))).expect("set");
    assert_eq!(s.place_of(&one), [Place::Personal]);
    assert!(s.books.ledger().notes(&one).is_empty());
    assert_eq!(s.due(), [], "what he undid is never due again");
}

#[test]
fn what_he_said_or_filed_himself_is_never_due() {
    let mut s = shelf(true);
    let [one, two] = s.clay.clone();
    let (pottery, candles) = (s.pottery.clone(), s.candles.clone());
    s.workbook(2, 2024, vec![line(1, CLAY, 2_000, "Pottery", None)]);
    s.heading("Pottery", Some(&pottery));
    assert_eq!(s.due()[0].charges.len(), 2);
    // "They are personal": stored without a category.
    s.say(Decision::AskAgain(one.clone(), None));
    assert_eq!(s.place_of(&one), [Place::Personal]);
    let due: Vec<_> = s.due().into_iter().flat_map(|d| d.charges).map(|c| c.0).collect();
    assert_eq!(due, std::slice::from_ref(&two), "only the other one");
    // His own filing wins: he filed the other as Candles, so it is no longer personal at all.
    s.say(Decision::File(two.clone(), Filing::Whole(Use::Business(candles))));
    assert_eq!(s.due(), []);
    assert_eq!(s.place_of(&two), [Place::Business(s.candles.clone())]);
}

#[test]
fn a_shop_he_filed_the_other_way_or_has_a_rule_for_is_not_due() {
    let mut s = shelf(true);
    let [one, two] = s.clay.clone();
    let pottery = s.pottery.clone();
    s.workbook(2, 2024, vec![line(1, CLAY, 2_000, "Pottery", None)]);
    s.heading("Pottery", Some(&pottery));
    assert_eq!(s.due()[0].charges.len(), 2);
    // He filed one of them as personal himself: his word and the workbook's differ, so nothing is asked.
    let click = s.say(Decision::File(one.clone(), Filing::Whole(Use::Personal)));
    assert_eq!(s.due(), [], "he said personal, a workbook says a cost: his word stands");
    s.undo(&click);
    assert_eq!(s.due()[0].charges.len(), 2);
    // A rule of his for the shop holds.
    let rule = Always { used: AlwaysUse::Personal(None), since: date((2025, 1, 1)) };
    s.say(Decision::Always(two.clone(), rule));
    assert_eq!(s.due(), []);
}

#[test]
fn only_a_card_that_is_only_personal_is_asked_about() {
    let mut s = shelf(false);
    s.workbook(2, 2024, vec![line(1, CLAY, 2_000, "Pottery", None)]);
    let pottery = s.pottery.clone();
    s.heading("Pottery", Some(&pottery));
    assert!(!s.books.ledger().labels().all().is_empty());
    assert_eq!(s.due(), [], "no answer says the card is only personal");
}

/// K18.
#[test]
fn his_answer_replaces_the_label() {
    let mut s = shelf(false);
    let [one, two] = s.clay.clone();
    let (pottery, candles) = (s.pottery.clone(), s.candles.clone());
    // The workbook of 2025 lists the first clay charge: same amount, day and a name that agrees.
    let click = s.workbook(2, 2025, vec![line(1, "Cedar Clay Supply", 3_140, "Pottery", Some((2025, 6, 5)))]);
    s.heading("Pottery", Some(&pottery));
    let ledger = s.books.ledger();
    let labels = ledger.labels().all().to_vec();
    assert_eq!(labels.len(), 1);
    assert_eq!((&labels[0].id, &labels[0].category, labels[0].how), (&LabelId::Charge(one.clone()), &pottery, How::DayAndName));
    let before = ledger.labels().clone();
    let suggested = |s: &Shelf, t: &TransactionId| s.books.ledger().suggestion(t);
    assert_eq!(suggested(&s, &two), Suggestion::Once { side: Side::Business(pottery.clone()) }, "the other charge is suggested what the row said");

    // He files the very charge as Candles: his word replaces the label, once.
    let filing = s.say(Decision::File(one.clone(), Filing::Whole(Use::Business(candles.clone()))));
    let merchant = labels[0].merchant;
    let LabelId::Charge(joined) = &labels[0].id else { panic!("a row that joined no payment") };
    assert_eq!(s.books.ledger().merchant(joined), Some(merchant), "the label and the payment name one shop");
    let filed = |t: &TransactionId| s.books.ledger().row(t).is_some_and(|r| r.filing.is_some());
    assert!(s.books.ledger().labels().of(merchant, &filed).is_empty(), "the label of a charge he filed is left out");
    assert_eq!(suggested(&s, &two), Suggestion::Once { side: Side::Business(candles) }, "his filing counts once, the label not at all");
    s.undo(&filing);
    let filed = |t: &TransactionId| s.books.ledger().row(t).is_some_and(|r| r.filing.is_some());
    assert_eq!(s.books.ledger().labels().of(merchant, &filed).len(), 1, "undone: it is back");
    assert_eq!(suggested(&s, &two), Suggestion::Once { side: Side::Business(pottery) });

    // The workbook taken out: the labels are gone; back: the same.
    let out = s.say(Decision::PastBook(doc(2), None));
    assert!(s.books.ledger().labels().all().is_empty());
    s.undo(&out);
    assert!(s.books.ledger().labels() == &before);
    let gone = s.undo(&click);
    assert!(s.books.ledger().labels().all().is_empty(), "his word that it is a workbook, undone");
    s.undo(&gone);
    assert!(s.books.ledger().labels() == &before);
}

#[test]
fn a_workbook_that_is_not_his_gives_nothing_and_a_year_of_two_gives_the_later() {
    let mut s = shelf(false);
    let pottery = s.pottery.clone();
    s.heading("Pottery", Some(&pottery));
    s.books.set_book(doc(1), Some(book(vec![line(1, CLAY, 2_000, "Pottery", None)]))).expect("set");
    assert!(s.books.ledger().labels().all().is_empty(), "read, but not said to be his workbook of a year");
    s.say(Decision::PastBook(doc(1), Some(2024)));
    assert_eq!(s.books.ledger().labels().all().len(), 1);
    // Two workbooks of one year: only the one of the later answer is used.
    s.books.set_book(doc(2), Some(book(vec![line(1, "PRAIRIE GAS", 500, "Pottery", None)]))).expect("set");
    s.say(Decision::PastBook(doc(2), Some(2024)));
    let names: Vec<&str> = s.books.ledger().labels().shops().iter().map(|x| x.name.as_str()).collect();
    assert_eq!(names, ["PRAIRIE GAS"]);
}

/// The ledger reads each text's key from `Input.keys` and from nothing else: a text without its
/// key would silently match nothing, and one read again costs more than the whole join may.
#[test]
fn a_payments_texts_take_their_keys_from_the_ledger() {
    use harvest_core::model::ids::{AnswerId, DocumentId};
    let day = (2025, 6, 5);
    let mut input = Input::default();
    let charge = house::row(house::charge_id(1), 0, day, 3_140, harvest_core::read::Kind::Purchase, "QQQ MMM");
    input.rows.insert(charge.id.clone(), Arc::new(charge));
    let owner = house::owned(1, 0, Whose::Own(UsedFor::Both), None, None);
    input.answers.owned.push(owner);
    let pottery = house::category();
    let document = DocumentId::of(&[9; 32]);
    input.answers.past_books.push(PastBook { id: AnswerId::parse(&format!("{}x/{:032x}", vocab::ID, 7)).expect("an id"), number: 1, document: document.clone(), year: Some(2024) });
    input.answers.headings.push(HeadingSaid { id: house::answer_id(8), number: 2, text: compared("Pottery"), category: Some(pottery) });
    // A shop his workbook knows by a bank text that the charge's own text does not print.
    input.books.insert(document, book(vec![line(1, "ZEBRA QUILL", 100, "Pottery", None)]));
    let today = date(TODAY);
    let none = Ledger::new(input.clone(), today).expect("ledger");
    assert!(none.labels().all().is_empty(), "the texts' own keys differ: nothing matches");
    // The ledger has read this text's key already, and it is the shop's: so it matches, and nothing reads it again.
    let mut keys = BTreeMap::new();
    keys.insert("QQQ MMM".to_owned(), merchant::key("ZEBRA QUILL"));
    input.keys = Arc::new(keys.into_iter().collect());
    let some = Ledger::new(input, today).expect("ledger");
    assert_eq!(some.labels().all().len(), 1, "the key the ledger had read was used");
}

/// A payment that is held, or pending, cannot be a row's, but it can lie nearer to the row than the
/// payment that is: the row is then Open, and teaches the shop only.
#[test]
fn a_held_payment_is_a_nearer_payment_the_ledger_hands_over_as_seen_only() {
    use harvest_core::read::Kind;
    use std::sync::Arc;
    let mut input = Input::default();
    let day = |m, d| (2024, m, d);
    for (n, (at, kind, text)) in [(day(3, 3), Kind::Purchase, "CORNER CAFE 12"), (day(2, 27), Kind::Hold, "CRNR CF 88")].into_iter().enumerate() {
        let charge = house::row(house::charge_id(n as u64 + 1), 0, at, 1_961, kind, text);
        input.rows.insert(charge.id.clone(), Arc::new(charge));
    }
    input.answers.owned.push(house::owned(1, 0, Whose::Own(UsedFor::Both), None, None));
    let document = harvest_core::model::ids::DocumentId::of(&[9; 32]);
    let id = |n: u32| harvest_core::model::ids::AnswerId::parse(&format!("{}x/{:032x}", vocab::ID, n)).expect("an id");
    input.answers.past_books.push(PastBook { id: id(7), number: 1, document: document.clone(), year: Some(2024) });
    input.answers.headings.push(HeadingSaid { id: id(8), number: 2, text: compared("Pottery"), category: Some(house::category()) });
    input.books.insert(document, book(vec![line(1, "Corner Cafe", 1_961, "Pottery", Some((2024, 2, 27)))]));
    let by_charge = |input: Input| {
        let ledger = Ledger::new(input, date(TODAY)).expect("ledger");
        ledger.labels().all().iter().filter(|l| matches!(l.id, LabelId::Charge(_))).count()
    };
    assert_eq!(by_charge(input.clone()), 0, "the held payment of the day is nearer: the row is open");
    // Without it the same row is joined to the payment that agrees.
    input.rows.retain(|_, r| r.kind != Kind::Hold);
    assert_eq!(by_charge(input), 1);
}

/// Changing one answer reads no workbook again: the rows read stay, shared, in what the ledger is
/// made of.
#[test]
fn an_answer_reads_no_workbook_again() {
    let mut s = shelf(false);
    let pottery = s.pottery.clone();
    let rows = book(vec![line(1, CLAY, 2_000, "Pottery", None)]);
    s.books.set_book(doc(2), Some(rows.clone())).expect("set");
    s.say(Decision::PastBook(doc(2), Some(2024)));
    s.heading("Pottery", Some(&pottery));
    let labels = s.books.ledger().labels().clone();
    assert_eq!(Arc::strong_count(&rows), 2, "mine and the books'");
    for t in s.all.clone() {
        s.say(Decision::File(t, Filing::Whole(Use::Personal)));
    }
    assert_eq!(Arc::strong_count(&rows), 2, "no copy of the rows was made, and none read");
    assert!(s.books.ledger().labels() == &labels);
}

#[test]
fn no_row_leaves_unless_the_check_asks() {
    assert_eq!(harvest_core::HAS_CHECK, cfg!(feature = "check"));
}

/// With the feature `check`: each row of the workbooks in use, its year and what the join said.
#[cfg(feature = "check")]
#[test]
fn the_check_gets_the_rows_with_their_joins() {
    use harvest_core::file::past::Joined;
    let mut s = shelf(false);
    let [one, _] = s.clay.clone();
    let pottery = s.pottery.clone();
    s.workbook(2, 2025, vec![line(1, "Cedar Clay Supply", 3_140, "Pottery", Some((2025, 6, 5))), line(2, "Nobody Known", 777, "Pottery", None)]);
    s.heading("Pottery", Some(&pottery));
    let rows = s.books.past_rows();
    assert_eq!(rows.len(), 2);
    let joined: Vec<(i64, Joined)> = rows.iter().map(|r| (r.2.amount.cents(), r.3.clone())).collect();
    assert!(joined.contains(&(3_140, Joined::To(vec![one]))));
    assert!(joined.contains(&(777, Joined::Unmatched)));
    assert!(rows.iter().all(|r| r.1 == 2025));
    // The first text of each shop's payments, for a person to read.
    let texts: Vec<String> = s.books.shop_texts().into_values().collect();
    assert!(texts.iter().any(|t| t == CLAY) && texts.iter().any(|t| t == "RIVER HARDWARE #0412 DOVER NH"), "{texts:?}");
}

/// The stamp tells a caller that nothing has changed since it looked: a commit and a workbook read
/// move it, a look does not.
#[test]
fn the_stamp_moves_with_the_records_and_the_workbooks_only() {
    let mut s = shelf(true);
    let first = s.books.stamp();
    let _ = s.books.past_due(&BTreeSet::new()).expect("reads");
    let _ = s.books.ledger().labels();
    assert_eq!(s.books.stamp(), first, "a look changes nothing");
    s.books.set_book(doc(2), Some(book(vec![line(1, CLAY, 2_000, "Pottery", None)]))).expect("set");
    let read = s.books.stamp();
    assert_ne!(read, first, "a workbook read");
    s.say(Decision::PastBook(doc(2), Some(2024)));
    assert_ne!(s.books.stamp(), read, "a commit");
}

#[test]
fn the_workbook_that_taught_most_is_named() {
    let mut s = shelf(true);
    let pottery = s.pottery.clone();
    // 2023 says Pottery once, 2024 twice: for the clay shop the workbook of 2024 taught most.
    s.workbook(1, 2023, vec![line(1, CLAY, 2_000, "Pottery", None)]);
    s.workbook(2, 2024, vec![line(1, CLAY, 2_000, "Pottery", None), line(2, CLAY, 2_100, "Pottery", None)]);
    s.heading("Pottery", Some(&pottery));
    let [one, two] = s.clay.clone();
    assert_eq!(s.books.ledger().workbook_of(&[one.clone(), two]), Some(doc(2)));
    assert_eq!(s.books.ledger().workbook_of(&[]), None);
    // A shop no workbook says anything of has no workbook.
    let other = s.all.iter().find(|t| s.books.ledger().row(t).is_some_and(|r| r.amount.cents() == 4_000)).cloned().expect("the gas charge");
    assert_eq!(s.books.ledger().workbook_of(&[other]), None);
    assert_eq!(s.books.ledger().books_read().len(), 2);
}

fn heading_answers(s: &Shelf) -> Vec<(String, Option<CategoryId>)> {
    let mut out: Vec<_> = s.books.ledger().answers().headings.iter().map(|h| (h.text.clone(), h.category.clone())).collect();
    out.sort();
    out
}

/// One screen's click stores every answer and every new category, or none of them.
#[test]
fn a_screen_of_headings_is_stored_whole_or_not_at_all() {
    let mut s = shelf(false);
    let pottery = s.pottery.clone();
    let heads = |s: &mut Shelf, list: &[(String, HeadingTo)]| headings_change(s.books.model(), list, &mut Context { now: NOW, mint: &mut s.mint });
    let categories = |s: &Shelf| s.books.model().categories().expect("reads").len();
    // A category of income: a name it has is taken, and a heading cannot be made to mean it by name.
    let (_, built) = category_change(s.books.model(), "Rent in", CategoryKind::Income, &mut Context { now: NOW, mint: &mut s.mint }).expect("made");
    s.books.commit(built).expect("commits");
    let before = categories(&s);
    let list = vec![
        (compared("Pottery"), HeadingTo::Existing(pottery.clone())),
        (compared("Studio rent"), HeadingTo::New("Studio rent".into())),
        (compared("Glaze"), HeadingTo::New("studio RENT".into())),
        (compared("Fares"), HeadingTo::NoCost),
    ];
    let built = heads(&mut s, &list).expect("builds");
    s.books.commit(built).expect("commits");
    // Two headings of one new name share the category it makes, and nothing else is made.
    assert_eq!(categories(&s), before + 1);
    let rent = s.books.model().categories().expect("reads").into_iter().find(|c| c.1 == "Studio rent").expect("made");
    assert_eq!(rent.2, CategoryKind::Expense);
    let said = heading_answers(&s);
    let want = [("FARES", None), ("GLAZE", Some(rent.0.clone())), ("POTTERY", Some(pottery.clone())), ("STUDIORENT", Some(rent.0.clone()))];
    assert_eq!(said, want.map(|(t, c)| (t.to_owned(), c)));

    // A name that is taken refuses the whole screen: no answer, and no category left behind.
    let again = vec![(compared("Kiln"), HeadingTo::New("rent IN".into())), (compared("Clay"), HeadingTo::New("Wax".into()))];
    let refused = heads(&mut s, &again).err();
    assert_eq!(refused, Some(BuildError::LabelTaken));
    assert_eq!((categories(&s), heading_answers(&s).len()), (before + 1, 4));
    // A category that is not there, an empty screen and one heading twice refuse too.
    let gone = vec![(compared("Kiln"), HeadingTo::Existing(CategoryId::parse(&format!("{}c/{:032x}", vocab::ID, 9)).expect("an id")))];
    assert!(heads(&mut s, &gone).is_err());
    assert_eq!(heads(&mut s, &[]).err(), Some(BuildError::Empty));
    let twice = vec![(compared("Kiln"), HeadingTo::NoCost), (compared("KILN"), HeadingTo::Existing(pottery))];
    assert_eq!(heads(&mut s, &twice).err(), Some(BuildError::SameFactTwice));
}

/// Answers of one click share a number, so of two workbooks of one year given in one click the one
/// whose answer was minted last is the one in use, whatever the order of the documents.
#[test]
fn of_two_workbooks_of_one_click_the_later_answer_is_used() {
    for order in [[1, 2], [2, 1]] {
        let mut s = shelf(false);
        let said: Vec<Answer> = order.iter().map(|n| Answer { decision: Decision::PastBook(doc(*n), Some(2024)), reason: None }).collect();
        let built = answer_change(s.books.model(), &said, &mut Context { now: NOW, mint: &mut s.mint }).expect("answers");
        s.books.commit(built).expect("commits");
        let in_use: Vec<_> = s.books.ledger().answers().books_in_use().iter().map(|b| b.document.clone()).collect();
        assert_eq!(in_use, [doc(order[1])], "the answer minted last wins: {order:?}");
    }
}

/// Would fail if two new names that differ in capitals or by a space at an end made two categories,
/// or one he has already, of costs, were made twice instead of taken.
#[test]
fn equal_new_names_are_one_category_and_a_name_he_has_is_that_one() {
    let mut s = shelf(false);
    let candles = s.candles.clone();
    let heads = |s: &mut Shelf, list: &[(String, HeadingTo)]| {
        let built = headings_change(s.books.model(), list, &mut Context { now: NOW, mint: &mut s.mint }).expect("builds");
        s.books.commit(built).expect("commits");
    };
    let count = |s: &Shelf| s.books.model().categories().expect("reads").len();
    let before = count(&s);
    let new = |h: &str, name: &str| (compared(h), HeadingTo::New(name.to_owned()));
    heads(&mut s, &[new("A", "Supplies"), new("B", "  SUPPLIES "), new("C", "supplies")]);
    assert_eq!(count(&s), before + 1, "one category");
    let said = heading_answers(&s);
    let supplies = said[0].1.clone().expect("a category");
    assert!(said.iter().all(|h| h.1.as_ref() == Some(&supplies)), "all three mean it");
    // Another click with the name: the category he has, not another.
    heads(&mut s, &[new("D", "supplies"), new("E", "CANDLES")]);
    assert_eq!(count(&s), before + 1);
    let said = heading_answers(&s);
    let of = |t: &str| said.iter().find(|h| h.0 == t).and_then(|h| h.1.clone());
    assert_eq!((of("D"), of("E")), (Some(supplies), Some(candles)));
}
