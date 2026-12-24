//! Invented statements, and a model in a temporary folder. Ids are counted and time is fixed.
#![allow(dead_code)] // each test binary uses its own part
use harvest_core::{
    graph::Records,
    journal::{self, DataKey, Journal},
    model::{check, ids::*, lit::Time, *},
    money::Money,
    read::{prove, Date, Draft, Kind, Label, Line, Proof, Reading, Rules},
    rows::{Region, Traced},
};
use std::path::PathBuf;

pub type Day = (i32, u8, u8);
pub const CARD: &str = "two-date-card";
pub const REPORT: &str = "card-year-report";

pub fn date(d: Day) -> Date {
    Date { year: d.0, month: d.1, day: d.2 }
}

pub fn money(cents: i64) -> Money {
    Money::from_cents(cents)
}

#[derive(Clone)]
pub struct Ln {
    pub cents: i64,
    pub made: Option<Day>,
    pub posted: Option<Day>,
    pub kind: Kind,
    pub description: Vec<String>,
    pub reference: Option<String>,
    /// The printed row, which is the line's place on the page.
    pub row: Option<u32>,
}

/// Made and posted on the same day.
pub fn on(cents: i64, day: Day) -> Ln {
    Ln { cents, made: Some(day), posted: Some(day), kind: Kind::Purchase, description: vec!["PRAIRIE GAS".into()], reference: None, row: None }
}
pub fn made(cents: i64, day: Day) -> Ln {
    Ln { posted: None, ..on(cents, day) }
}
pub fn posted(cents: i64, day: Day) -> Ln {
    Ln { made: None, ..on(cents, day) }
}
pub fn fee(cents: i64) -> Ln {
    Ln { made: None, posted: None, kind: Kind::Fee, description: vec!["ANNUAL FEE".into()], ..on(cents, (2025, 1, 1)) }
}
impl Ln {
    pub fn reference(mut self, r: &str) -> Ln {
        self.reference = Some(r.into());
        self
    }
    pub fn row(mut self, row: u32) -> Ln {
        self.row = Some(row);
        self
    }
    pub fn kind(mut self, kind: Kind) -> Ln {
        self.kind = kind;
        self
    }
}

fn traced<T>(value: T, text: String, row: u32, left: i32) -> Traced<T> {
    let (page, top) = (1 + row / 40, 10_000 + 1_500 * (row % 40) as i32);
    Traced { value, text, region: Region { page, left, top, right: left + 3_000, bottom: top + 900 } }
}
fn traced_money(cents: i64, row: u32, left: i32) -> Traced<Money> {
    traced(money(cents), money(cents).to_string(), row, left)
}
fn traced_date(d: Day, row: u32, left: i32) -> Traced<Date> {
    traced(date(d), format!("{:02}/{:02}", d.1, d.2), row, left)
}

pub fn lines(input: &[Ln]) -> Vec<Line> {
    input
        .iter()
        .enumerate()
        .map(|(i, l)| {
            let row = l.row.unwrap_or(i as u32);
            Line {
                kind: l.kind,
                made: l.made.map(|d| traced_date(d, row, 4_000)),
                posted: l.posted.map(|d| traced_date(d, row, 9_000)),
                description: l.description.iter().enumerate().map(|(n, t)| {
                    let mut d = traced(t.clone(), t.clone(), row, 15_000);
                    d.region.top += 500 * n as i32;
                    d
                }).collect(),
                amount: traced_money(l.cents, row, 50_000),
                reference: l.reference.as_ref().map(|r| traced(r.clone(), r.clone(), row, 30_000)),
                merchant_code: None,
                card: None,
                fee: None,
                through: None,
            }
        })
        .collect()
}

/// A card statement that balances from a previous balance of 100.00.
pub fn card_as(layout: &'static str, ending: Option<&str>, opening: Option<Day>, closing: Day, input: &[Ln]) -> Reading {
    let mut kinds: Vec<Kind> = input.iter().map(|l| l.kind).collect();
    kinds.sort_unstable();
    kinds.dedup();
    let sum = |kind: Kind| input.iter().filter(|l| l.kind == kind).map(|l| l.cents).sum::<i64>();
    let total: i64 = input.iter().map(|l| l.cents).sum();
    let draft = Draft {
        lines: lines(input),
        totals: kinds.iter().enumerate().map(|(i, k)| (*k, traced_money(sum(*k), 500 + i as u32, 50_000))).collect(),
        previous: Some(traced_money(10_000, 600, 50_000)),
        new: Some(traced_money(10_000 + total, 601, 50_000)),
        opening: opening.map(|d| traced_date(d, 602, 4_000)),
        closing: Some(traced_date(closing, 603, 4_000)),
        account: ending.map(|e| traced(e.to_string(), e.to_string(), 604, 4_000)),
        ..Draft::default()
    };
    let rules = Rules { proof: Proof::Balanced, required: &[Label::Closing], signed_totals: true };
    prove(layout, &rules, draft).expect("the invented statement adds up")
}
pub fn card(ending: &str, opening: Option<Day>, closing: Day, input: &[Ln]) -> Reading {
    card_as(CARD, Some(ending), opening, closing, input)
}

/// A yearly report: one total.
pub fn report_between(ending: &str, range: [Day; 2], input: &[Ln]) -> Reading {
    let total: i64 = input.iter().map(|l| l.cents).sum();
    let draft = Draft {
        lines: lines(input),
        report_total: Some(traced_money(total, 700, 50_000)),
        opening: Some(traced_date(range[0], 701, 4_000)),
        closing: Some(traced_date(range[1], 702, 4_000)),
        account: Some(traced(ending.to_string(), ending.to_string(), 703, 4_000)),
        ..Draft::default()
    };
    let rules = Rules { proof: Proof::TotalOnly, required: &[Label::ReportTotal], signed_totals: true };
    prove(REPORT, &rules, draft).expect("the invented report adds up")
}
/// A yearly report as they are printed: no card number.
pub fn report_unnumbered(year: i32, input: &[Ln]) -> Reading {
    let total: i64 = input.iter().map(|l| l.cents).sum();
    let draft = Draft {
        lines: lines(input),
        report_total: Some(traced_money(total, 700, 50_000)),
        opening: Some(traced_date((year, 1, 1), 701, 4_000)),
        closing: Some(traced_date((year, 12, 31), 702, 4_000)),
        ..Draft::default()
    };
    let rules = Rules { proof: Proof::TotalOnly, required: &[Label::ReportTotal], signed_totals: true };
    prove(REPORT, &rules, draft).expect("the invented report adds up")
}
pub fn report(ending: &str, year: i32, input: &[Ln]) -> Reading {
    report_between(ending, [(year, 1, 1), (year, 12, 31)], input)
}

#[derive(Default)]
pub struct Counted(pub u128);
impl Mint for Counted {
    fn id(&mut self) -> Result<[u8; 16], journal::Error> {
        self.0 += 1;
        Ok(self.0.to_be_bytes())
    }
}

pub const NOW: Time = Time(1_767_607_200);

pub struct World {
    pub dir: tempfile::TempDir,
    pub model: Model,
    pub mint: Counted,
}

pub fn key() -> DataKey {
    DataKey::from_bytes([7; 32])
}
pub fn records(path: PathBuf) -> Records {
    Records::load(Journal::open(&path, &key()).expect("the journal opens")).expect("the records load")
}

pub fn file(n: u8, name: &str) -> File<'_> {
    File { sha256: [n; 32], name, bytes: 1_000, media_type: "application/pdf", pages: Some(1) }
}
pub fn doc(n: u8) -> DocumentId {
    DocumentId::of(&[n; 32])
}

pub type Pairs = [(Which, Pair)];

impl World {
    pub fn new() -> World {
        let dir = tempfile::tempdir().expect("a folder");
        let model = Model::open(records(dir.path().join("j"))).expect("opens");
        World { dir, model, mint: Counted::default() }
    }
    pub fn path(&self) -> PathBuf {
        self.dir.path().join("j")
    }
    pub fn export(&self) -> String {
        self.model.records().export().expect("exports")
    }
    pub fn build(&mut self, n: u8, reading: &Reading, account: Account, pairs: &Pairs) -> Result<Option<Built>, BuildError> {
        let name = format!("file-{n}.pdf");
        let intake = Intake { file: file(n, &name), reading, account, pairs, accepted: None, click: None };
        statement_change(&self.model, &intake, &mut Context { now: NOW, mint: &mut self.mint })
    }
    pub fn commit(&mut self, built: Built) -> i64 {
        self.model.commit(built).expect("commits")
    }
    pub fn add_as(&mut self, n: u8, reading: &Reading, account: Account, pairs: &Pairs) -> Built0 {
        let built = self.build(n, reading, account, pairs).expect("builds").expect("something new");
        let click = built.click().cloned();
        let answers = built.answers().to_vec();
        self.commit(built);
        Built0 { click, answers }
    }
    pub fn add(&mut self, n: u8, reading: &Reading) -> Built0 {
        self.add_as(n, reading, Account::ByRule, &[])
    }
    /// The error a filing is refused with.
    pub fn refusal(&mut self, n: u8, reading: &Reading, account: Account, pairs: &Pairs) -> BuildError {
        let before = self.export();
        let error = self.build(n, reading, account, pairs).err().expect("refused");
        assert_eq!(self.export(), before, "nothing is written");
        error
    }
    pub fn replace(&mut self, old: u8, n: u8, reading: &Reading) -> Built0 {
        let name = format!("file-{n}.pdf");
        let intake = Intake { file: file(n, &name), reading, account: Account::ByRule, pairs: &[], accepted: None, click: None };
        let built = replace_change(&self.model, &doc(old), &intake, Some("corrected"), &mut Context { now: NOW, mint: &mut self.mint }).expect("replaces");
        let done = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
        self.commit(built);
        done
    }
    pub fn remove(&mut self, n: u8) -> Built0 {
        let built = remove_change(&self.model, &doc(n), None, &mut Context { now: NOW, mint: &mut self.mint }).expect("removes");
        let done = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
        self.commit(built);
        done
    }
    pub fn category(&mut self, label: &str, kind: CategoryKind) -> CategoryId {
        let (id, built) = category_change(&self.model, label, kind, &mut Context { now: NOW, mint: &mut self.mint }).expect("a category");
        self.commit(built);
        id
    }
    pub fn try_answers(&mut self, answers: &[Answer]) -> Result<Built, BuildError> {
        answer_change(&self.model, answers, &mut Context { now: NOW, mint: &mut self.mint })
    }
    pub fn answer(&mut self, decision: Decision) -> Built0 {
        self.answers(&[Answer { decision, reason: Some("because".into()) }])
    }
    pub fn answers(&mut self, answers: &[Answer]) -> Built0 {
        let built = self.try_answers(answers).expect("answers");
        let done = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
        self.commit(built);
        done
    }
    pub fn try_undo(&mut self, what: Undo) -> Result<Built, BuildError> {
        undo_change(&self.model, what, &mut Context { now: NOW, mint: &mut self.mint })
    }
    /// Undoes everything one click did; returns the undo, which can be undone in turn.
    pub fn undo(&mut self, of: &Built0) -> Built0 {
        let click = of.click.clone().expect("a click");
        let built = self.try_undo(Undo::Click(&click)).expect("undoes");
        let done = Built0 { click: built.click().cloned(), answers: built.answers().to_vec() };
        self.commit(built);
        done
    }
    pub fn rows(&self, year: i32) -> Vec<Row> {
        self.model.transactions(year).expect("lists")
    }
    /// The charges of a year that count, as (date, cents).
    pub fn counted(&self, year: i32) -> Vec<(Day, i64)> {
        let mut out: Vec<_> = self.rows(year).iter().filter(|r| r.held.is_none()).map(|r| ((r.date.year, r.date.month, r.date.day), r.amount.cents())).collect();
        out.sort_unstable();
        out
    }
    /// (how many charges count, their sum in cents)
    pub fn total(&self, year: i32) -> (usize, i64) {
        let counted = self.counted(year);
        (counted.len(), counted.iter().map(|c| c.1).sum())
    }
    pub fn id(&self, year: i32, cents: i64) -> TransactionId {
        let found: Vec<_> = self.rows(year).into_iter().filter(|r| r.amount.cents() == cents).collect();
        assert_eq!(found.len(), 1, "one charge of that amount");
        found[0].id.clone()
    }
    /// The shared end check: the journal loaded again gives the same records, and all is well.
    pub fn settle(&self) {
        assert_eq!(records(self.path()).export().expect("exports"), self.export(), "loaded again");
        assert_eq!(check::all(&self.model).expect("checks"), vec![]);
    }
}

#[derive(Debug)]
pub struct Built0 {
    pub click: Option<ClickId>,
    pub answers: Vec<AnswerId>,
}
