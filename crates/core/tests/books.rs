//! F12 and F18: the records and their ledger together, on an invented household filed as papers,
//! with random answers, undos and papers. Every value is invented and every seed is fixed.
mod common;
use common::*;
use harvest_core::{
    file::ledger::{Books, Changed, Place},
    model::{ids::*, *},
    read::{read_table, Kind, Reading},
};
use harvest_synth::household::{self as house, household, Household, Type};
use std::collections::BTreeSet;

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
}

impl Run {
    fn new(seed: u64) -> (tempfile::TempDir, Run) {
        let Home { w, category } = home(seed);
        let World { dir, model, mint } = w;
        let books = Books::open(model, date(TODAY)).expect("opens");
        (dir, Run { books, category, mint, random: Random(seed), clicks: vec![] })
    }

    fn rows(&self) -> Vec<Row> {
        YEARS.iter().flat_map(|&y| self.books.model().transactions(y).expect("lists")).collect()
    }

    fn answer(&mut self, decision: Decision) -> Option<Built> {
        let answers = [Answer { decision, reason: Some("because".into()) }];
        answer_change(self.books.model(), &answers, &mut Context { now: NOW, mint: &mut self.mint }).ok()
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
        let whole = |used| Decision::File(t.clone(), Filing::Whole(used));
        match self.random.below(14) {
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

    fn figures(&self) -> Vec<(i32, Place, (u32, i64))> {
        let mut out = vec![];
        for y in YEARS {
            let places = self.books.ledger().year(y).expect("a year").places;
            out.extend(places.into_iter().map(|(p, (n, sum))| (y, p, (n, sum.cents()))));
        }
        out
    }
}

/// What differs between two lists of figures, as `commit` names it.
fn differences(before: &[(i32, Place, (u32, i64))], after: &[(i32, Place, (u32, i64))]) -> Vec<Changed> {
    let keys: BTreeSet<(i32, Place)> = before.iter().chain(after).map(|f| (f.0, f.1.clone())).collect();
    let of = |list: &[(i32, Place, (u32, i64))], k: &(i32, Place)| {
        list.iter().find(|f| f.0 == k.0 && f.1 == k.1).map_or((0, money(0)), |f| (f.2 .0, money(f.2 .1)))
    };
    keys.iter()
        .map(|k| Changed { year: k.0, place: k.1.clone(), before: of(before, k), after: of(after, k) })
        .filter(|c| c.before != c.after)
        .collect()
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
fn the_ledger_never_lags() {
    let (_dir, mut run) = Run::new(11);
    for step in 0..300 {
        let built = run.next();
        run.books.commit(built).expect("commits");
        let fresh = run.books.afresh().expect("reads");
        assert!(run.books.ledger().same(&fresh), "step {step}");
    }
}
