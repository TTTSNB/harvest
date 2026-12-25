//! F12 and F18: the records and their ledger together, on an invented household filed as papers,
//! with random answers, undos and papers. Every value is invented and every seed is fixed.
mod common;
use common::*;
use harvest_core::{
    file::ledger::{Books, Changed, Complete, Note, Place, What, Year},
    model::{ids::*, *},
    read::{book::Outcome, read_table, Kind, Reading, Refusal},
};
use harvest_synth::household::{self as house, household, Household, Type};
use std::collections::{BTreeMap, BTreeSet};

const YEARS: [i32; 3] = [2024, 2025, 2026];
const TODAY: Day = (2026, 3, 1);

fn plain(cents: i64) -> String {
    format!("{}{}.{:02}", if cents < 0 { "-" } else { "" }, cents.abs() / 100, cents.abs() % 100)
}

fn table(text: &str) -> Reading {
    read_table(text.as_bytes()).expect("the invented list reads")
}

fn bank_list(rows: &[&house::Row]) -> Reading {
    let mut text = "Transaction Date,Transaction Description,Amount\n".to_owned();
    for r in rows {
        let sign = if r.cents > 0 { "- " } else { "+ " };
        text += &format!("{}-{:02}-{:02},{},{sign}${}\n", r.day.0, r.day.1, r.day.2, r.text, plain(r.cents.abs()));
    }
    table(&text)
}

fn app_list(rows: &[&house::Row]) -> Reading {
    let mut held = 9_000_000;
    let mut text = "Date,Time,TimeZone,Name,Type,Status,Currency,Amount,Balance,Transaction ID\n".to_owned();
    for (i, r) in rows.iter().enumerate() {
        held -= r.cents;
        let (name, kind) = if r.kind == Type::Transfer { ("", "General Card Deposit") } else { (r.text.as_str(), "General Payment") };
        let (y, m, d) = r.day;
        text += &format!("{m:02}/{d:02}/{y},09:00:00,PST,{name},{kind},Completed,USD,{},{},T{i}\n", plain(-r.cents), plain(held));
    }
    table(&text)
}

fn pay_list(rows: &[&house::Row]) -> Reading {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut text = "Date,Type,Description,Amount\n".to_owned();
    for r in rows {
        let (y, m, d) = r.day;
        text += &format!("\"{} {d:02}, {y}\",Payment,{},-{}0000\n", MONTHS[usize::from(m - 1)], r.text, plain(r.cents));
    }
    table(&text)
}

fn statement(h: &Household, paper: usize, rows: &[&house::Row]) -> Reading {
    let p = &h.papers[paper];
    let lines: Vec<Ln> = rows
        .iter()
        .map(|r| {
            let kind = match r.kind {
                Type::Payment => Kind::Payment,
                Type::Credit | Type::PaymentOrCredit => Kind::Credit,
                _ => Kind::Purchase,
            };
            Ln { description: vec![r.text.clone()], ..on(r.cents, r.day) }.kind(kind)
        })
        .collect();
    let ending = house::ENDINGS[p.account].expect("a card prints its ending");
    card(ending, p.opening, p.last, &lines)
}

/// Files a paper, with his word where it is a list without a total.
fn put(w: &mut World, n: u8, reading: &Reading, account: Account) {
    let sum = |sign: i64| money(reading.lines().iter().map(|l| l.amount.value.cents() * sign).filter(|c| *c > 0).sum());
    let rows = reading.lines().len() as u32;
    let accepted = Some(Listing { rows, out: sum(1), into: sum(-1), ends: [1, rows] });
    let name = format!("file-{n}");
    let intake = Intake { file: file(n, &name), reading, account, pairs: &[], accepted, click: None };
    let built = statement_change(&w.model, &intake, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
    w.commit(built);
}

/// One month of a household, and two categories.
struct Home {
    w: World,
    category: CategoryId,
}

fn home(seed: u64) -> Home {
    let h = household(seed, 2025, 1, 1);
    let mut w = World::new();
    let mut n = 0;
    let mut cards = BTreeSet::new();
    for paper in 0..h.papers.len() {
        let mut rows: Vec<&house::Row> = h.rows.iter().filter(|r| r.paper == paper).collect();
        rows.sort_by_key(|r| r.day);
        if rows.is_empty() {
            continue;
        }
        n += 1;
        let on = h.papers[paper].account;
        match on {
            house::CARD_A | house::CARD_B => {
                let account = if cards.insert(on) { Account::New } else { Account::ByRule };
                put(&mut w, n, &statement(&h, paper, &rows), account);
            }
            house::APP => put(&mut w, n, &app_list(&rows), Account::New),
            house::PAY_LIST => put(&mut w, n, &pay_list(&rows), Account::New),
            _ => put(&mut w, n, &bank_list(&rows), Account::New),
        }
    }
    let category = w.category("Supplies", CategoryKind::Expense);
    Home { w, category }
}

struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        ((self.0 >> 33) % n.max(1) as u64) as usize
    }
}

struct Run {
    books: Books,
    category: CategoryId,
    mint: Counted,
    random: Random,
    clicks: Vec<ClickId>,
    /// Files put in after the books were opened.
    papers: u8,
    /// The kinds of change a builder accepted.
    drawn: BTreeSet<usize>,
}

impl Run {
    fn new(seed: u64) -> (tempfile::TempDir, Run) {
        let Home { w, category } = home(seed);
        let World { dir, model, mint } = w;
        let books = Books::open(model, date(TODAY)).expect("opens");
        (dir, Run { books, category, mint, random: Random(seed), clicks: vec![], papers: 100, drawn: BTreeSet::new() })
    }

    fn rows(&self) -> Vec<Row> {
        YEARS.iter().flat_map(|&y| self.books.model().transactions(y).expect("lists")).collect()
    }

    fn answer(&mut self, decision: Decision) -> Option<Built> {
        let answers = [Answer { decision, reason: Some("because".into()) }];
        answer_change(self.books.model(), &answers, &mut Context { now: NOW, mint: &mut self.mint }).ok()
    }

    /// A further list on an account he has, with a row of an amount and day already there, so
    /// that charges meet.
    fn add_paper(&mut self, like: &Row) -> Option<Built> {
        self.papers = self.papers.checked_add(1)?;
        let (y, m, d) = (like.date.year, like.date.month, like.date.day);
        let cents = like.amount.cents();
        let sign = if cents > 0 { "- " } else { "+ " };
        let text = format!("Transaction Date,Transaction Description,Amount\n{y}-{m:02}-{d:02},ADDED {},{sign}${}\n", self.papers, plain(cents.abs()));
        let reading = table(&text);
        let out = money(cents.max(0));
        let into = money((-cents).max(0));
        let name = format!("file-{}", self.papers);
        let accepted = Some(Listing { rows: 1, out, into, ends: [1, 1] });
        let account = Account::Existing(like.account.clone());
        let intake = Intake { file: file(self.papers, &name), reading: &reading, account, pairs: &[], accepted, click: None };
        statement_change(self.books.model(), &intake, &mut Context { now: NOW, mint: &mut self.mint }).ok().flatten()
    }

    /// A change that a builder accepts, or none this time.
    fn change(&mut self) -> Option<Built> {
        let rows = self.rows();
        if rows.is_empty() {
            return self.undo();
        }
        let a = &rows[self.random.below(rows.len())];
        let b = &rows[self.random.below(rows.len())];
        let (t, u) = (a.id.clone(), b.id.clone());
        let kind = self.random.below(19);
        let built = self.change_of(kind, a, b, t, u);
        if built.is_some() {
            self.drawn.insert(kind);
        }
        built
    }

    fn change_of(&mut self, kind: usize, a: &Row, b: &Row, t: TransactionId, u: TransactionId) -> Option<Built> {
        let whole = |used| Decision::File(t.clone(), Filing::Whole(used));
        match kind {
            0 => {
                let used = Use::Business(self.category.clone());
                self.answer(whole(used))
            }
            1 => self.answer(whole(Use::Personal)),
            2 => self.answer(whole(Use::Transfer)),
            3 => self.answer(Decision::File(t, Filing::Review)),
            4 => self.answer(Decision::Always(t, Always { used: AlwaysUse::Personal(None), since: date((2025, 1, 1)) })),
            5 => self.answer(Decision::Join(t, u)),
            6 => {
                let used = [UsedFor::Business, UsedFor::Personal, UsedFor::Both][self.random.below(3)];
                let owner = Owner { whose: Whose::Own(used), card: None, since: None };
                self.answer(Decision::Owner(a.account.clone(), owner))
            }
            7 => {
                let yes = self.random.below(2) == 0;
                self.answer(Decision::OwnTaxReturn(yes))
            }
            8 => self.answer(Decision::SameMoney(t, u)),
            9 => self.answer(Decision::NotSame(t, u)),
            10 => {
                let year = YEARS[self.random.below(3)];
                self.answer(Decision::Date(t, date((year, 6, 2))))
            }
            11 => self.undo(),
            12 => {
                let documents = self.books.model().documents();
                let d = documents[self.random.below(documents.len())].id.clone();
                remove_change(self.books.model(), &d, None, &mut Context { now: NOW, mint: &mut self.mint }).ok()
            }
            13 => self.add_paper(a),
            14 => {
                let half = money(a.amount.cents() / 2);
                let rest = money(a.amount.cents() - a.amount.cents() / 2);
                let parts = vec![(Use::Personal, half), (Use::Business(self.category.clone()), rest)];
                self.answer(Decision::File(t, Filing::Split(parts)))
            }
            15 => {
                let line = self.books.model().lines(&t).ok()?.first()?.0.clone();
                let pair = if self.random.below(2) == 0 { Pair::Own } else { Pair::With(u) };
                self.answer(Decision::Pair(line, pair))
            }
            16 => {
                let used = AlwaysUse::Transfer(vec![b.account.clone()]);
                self.answer(Decision::Always(t, Always { used, since: date((2024, 1, 1)) }))
            }
            17 => {
                let used = [UsedFor::Business, UsedFor::Personal, UsedFor::Both][self.random.below(3)];
                // The invented statements print no card; the answer is one that names one.
                let owner = Owner { whose: Whose::Own(used), card: Some(house::SECOND_CARD.to_owned()), since: None };
                self.answer(Decision::Owner(a.account.clone(), owner))
            }
            18 => {
                let owner = Owner { whose: Whose::Business(UsedFor::Business), card: None, since: None };
                self.answer(Decision::Owner(a.account.clone(), owner))
            }
            _ => {
                let through = a.through.clone();
                let said = PaidFrom { about: Ok(a.account.clone()), through, to: vec![b.account.clone()], not_from: vec![] };
                self.answer(Decision::PaidFrom(said))
            }
        }
    }

    fn undo(&mut self) -> Option<Built> {
        if self.clicks.is_empty() {
            return None;
        }
        let click = self.clicks[self.random.below(self.clicks.len())].clone();
        undo_change(self.books.model(), Undo::Click(&click), &mut Context { now: NOW, mint: &mut self.mint }).ok()
    }

    fn next(&mut self) -> Built {
        for _ in 0..1_000 {
            if let Some(built) = self.change() {
                self.clicks.extend(built.click().cloned());
                return built;
            }
        }
        panic!("no builder accepts anything");
    }

    /// Every figure of every year, as he can see it.
    fn figures(&self) -> Figures {
        let ledger = self.books.ledger();
        let rows = self.rows();
        YEARS
            .iter()
            .map(|&y| {
                let ids = rows.iter().filter(|r| r.date.year == y).map(|r| r.id.clone());
                let notes = ids.map(|t| (t.clone(), ledger.notes(&t))).filter(|n| !n.1.is_empty()).collect();
                (y, ledger.year(y).expect("a year"), ledger.complete(y), notes)
            })
            .collect()
    }
}

type Figures = Vec<(i32, Year, Complete, BTreeMap<TransactionId, Vec<Note>>)>;

/// What differs between two lists of figures, as `commit` names it.
fn differences(before: &Figures, after: &Figures) -> Vec<Changed> {
    let mut out = vec![];
    for ((year, a, was, noted), (_, b, is, notes)) in before.iter().zip(after) {
        let year = *year;
        // A year with no charge has nothing to say.
        if a.places.is_empty() && b.places.is_empty() {
            continue;
        }
        let mut add = |what| out.push(Changed { year, what });
        let places: BTreeSet<&Place> = a.places.keys().chain(b.places.keys()).collect();
        for p in places {
            let of = |y: &Year| y.places.get(p).copied().unwrap_or((0, money(0)));
            if of(a) != of(b) {
                add(What::Place(p.clone(), of(a), of(b)));
            }
        }
        if a.you_and_business != b.you_and_business {
            add(What::YouAndBusiness(a.you_and_business, b.you_and_business));
        }
        if a.on_the_way != b.on_the_way {
            add(What::OnTheWay(a.on_the_way, b.on_the_way));
        }
        if was != is {
            add(What::Complete(was.clone(), is.clone()));
        }
        let charges: BTreeSet<&TransactionId> = noted.keys().chain(notes.keys()).collect();
        let differ: Vec<TransactionId> = charges.into_iter().filter(|t| noted.get(t) != notes.get(t)).cloned().collect();
        if !differ.is_empty() {
            add(What::Notes(differ));
        }
    }
    out
}

#[test]
fn other_years_are_named() {
    let (_dir, mut run) = Run::new(3);
    for step in 0..300 {
        let built = run.next();
        let before = run.figures();
        let told = run.books.preview(&built).expect("previews");
        assert_eq!(run.figures(), before, "step {step}: a preview changes nothing");
        let (_, changed) = run.books.commit(built).expect("commits");
        assert_eq!(told, changed, "step {step}");
        assert_eq!(differences(&before, &run.figures()), changed, "step {step}");
        let fresh = run.books.afresh().expect("reads");
        for y in YEARS {
            assert!(run.books.ledger().year(y).expect("a year") == fresh.year(y).expect("a year"), "step {step}, {y}");
        }
    }
}

#[test]
fn undo_of_a_click_that_changed_another_year_names_it() {
    let (_dir, mut run) = Run::new(5);
    let t = run.rows()[0].id.clone();
    let before = run.figures();
    let built = run.answer(Decision::Date(t, date((2024, 6, 2)))).expect("builds");
    let click = built.click().cloned().expect("a click");
    let (_, changed) = run.books.commit(built).expect("commits");
    assert!(changed.iter().any(|c| c.year == 2024));
    let undo = undo_change(run.books.model(), Undo::Click(&click), &mut Context { now: NOW, mint: &mut run.mint }).expect("undoes");
    let (_, changed) = run.books.commit(undo).expect("commits");
    assert!(changed.iter().any(|c| c.year == 2024));
    assert_eq!(run.figures(), before);
}

#[test]
fn a_side_without_a_record_is_stopped_again() {
    let (_dir, mut run) = Run::new(7);
    let due = |run: &mut Run| {
        let cx = &mut Context { now: NOW, mint: &mut run.mint };
        run.books.learned_due(2025, cx).expect("asks")
    };
    // Nothing starts before the build may (P3).
    assert!(due(&mut run).is_none());
    let cx = &mut Context { now: NOW, mint: &mut run.mint };
    let start = history_change(run.books.model(), false, date((2025, 1, 1)), cx).expect("builds");
    run.books.commit(start).expect("commits");
    let stop = due(&mut run).expect("a stop");
    run.books.commit(stop).expect("commits");
    assert!(run.books.model().answers().expect("reads").files_from_history.is_empty());
    assert!(due(&mut run).is_none());
}

#[test]
fn a_change_of_day_or_of_what_is_asked_tells_what_it_altered() {
    let (_dir, mut run) = Run::new(9);
    for _ in 0..40 {
        let built = run.next();
        run.books.commit(built).expect("commits");
    }
    let before = run.figures();
    let changed = run.books.set_today(date((2027, 1, 5))).expect("a new day");
    assert_eq!(differences(&before, &run.figures()), changed);
    let before = run.figures();
    let asked = run.rows().iter().map(|r| r.account.clone()).collect();
    let changed = run.books.set_asked(asked).expect("asks");
    assert_eq!(differences(&before, &run.figures()), changed);
    let model = run.books.into_model();
    assert!(model.answers().is_ok());
}

#[test]
fn the_ledger_never_lags() {
    let (_dir, mut run) = Run::new(11);
    for step in 0..300 {
        let built = run.next();
        run.books.commit(built).expect("commits");
        let fresh = run.books.afresh().expect("reads");
        assert!(run.books.ledger().same(&fresh), "step {step}");
    }
    for kind in 13..19 {
        assert!(run.drawn.contains(&kind), "no change of kind {kind}");
    }
}

/// Why W3 A8 has no line for a new day. Would fail if where a payment stands came to rest on the
/// day: then the owner has to be told when a day alone moves a figure.
#[test]
fn a_new_day_alone_moves_no_figure() {
    let mut completeness = 0;
    for seed in [3, 9, 17] {
        let (_dir, mut run) = Run::new(seed);
        for _ in 0..60 {
            let built = run.next();
            run.books.commit(built).expect("commits");
        }
        for year in 2024..=2027 {
            for month in 1..=12 {
                for day in [1, 11, 21] {
                    for changed in run.books.set_today(date((year, month, day))).expect("a new day") {
                        assert!(matches!(changed.what, What::Complete(..)), "{seed} {year}-{month}-{day}: {changed:?}");
                        completeness += 1;
                    }
                }
            }
        }
    }
    assert!(completeness > 0, "the days went by unnoticed");
}

/// K15: a workbook he has dropped in is no gap in a year, and a spreadsheet nobody knows is.
#[test]
fn a_known_workbook_is_no_gap() {
    let Home { mut w, .. } = home(11);
    let open_papers = |w: &World| {
        let model = Model::open(records(w.path())).expect("opens");
        let books = Books::open(model, date(TODAY)).expect("opens");
        YEARS.iter().map(|&y| books.ledger().complete(y).open.iter().filter(|o| matches!(o, harvest_core::file::ledger::Open::Document(_))).count()).collect::<Vec<_>>()
    };
    let store = |w: &mut World, n: u8, why: Refused| {
        let name = format!("book-{n}.xlsx");
        let f = File { media_type: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", ..file(n, &name) };
        let built = refused_change(&w.model, &f, why, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
        w.commit(built);
    };
    let base = open_papers(&w);
    assert_eq!(base, [0, 0, 0], "nothing waits");
    store(&mut w, 100, Refused::Book(Outcome::Past));
    store(&mut w, 101, Refused::Book(Outcome::Blank));
    assert_eq!(open_papers(&w), base, "known workbooks leave every year as it was");
    for (n, outcome, name) in [(100, Outcome::Past, "past-workbook"), (101, Outcome::Blank, "blank-workbook")] {
        assert_eq!(outcome.name(), name);
        assert!(matches!(w.model.document(&doc(n)), Ok(State::Refused { name: stored, .. }) if stored == name));
    }
    assert!(w.export().contains("#method> \"table\""), "stored as a table");
    store(&mut w, 102, Refused::Book(Outcome::Other));
    assert_eq!(open_papers(&w), [1, 1, 1], "an unknown spreadsheet may hold payments");
    store(&mut w, 103, Refused::Book(Outcome::Old));
    assert_eq!(open_papers(&w), [2, 2, 2], "so may one that must be saved again");
}

/// A10: an export of HARVEST that came back is known, holds no payment, and is no gap in any year.
#[test]
fn an_export_that_came_back_is_no_gap() {
    let Home { mut w, .. } = home(11);
    let open_papers = |w: &World| {
        let model = Model::open(records(w.path())).expect("opens");
        let books = Books::open(model, date(TODAY)).expect("opens");
        YEARS.iter().map(|&y| books.ledger().complete(y).open.iter().filter(|o| matches!(o, harvest_core::file::ledger::Open::Document(_))).count()).collect::<Vec<_>>()
    };
    let store = |w: &mut World, n: u8, media_type: &'static str, why: Refused| {
        let name = format!("kept-{n}");
        let f = File { media_type, ..file(n, &name) };
        let built = refused_change(&w.model, &f, why, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
        w.commit(built);
    };
    let base = open_papers(&w);
    assert_eq!(base, [0, 0, 0], "nothing waits");
    // The same name is stored for a workbook and for a table of one tab, and neither is a gap.
    let book = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
    store(&mut w, 110, book, Refused::Reader(Refusal::OwnExport));
    store(&mut w, 111, "text/csv", Refused::Reader(Refusal::OwnExport));
    assert_eq!(open_papers(&w), base, "an export that came back leaves every year as it was");
    assert!(matches!(w.model.document(&doc(110)), Ok(State::Refused { name, .. }) if name == "own-export"));
    // Control: a refusal of the same kind that is not known still keeps a year open.
    store(&mut w, 112, book, Refused::Reader(Refusal::Resaved));
    assert_eq!(open_papers(&w), [1, 1, 1]);
}
