//! The plan of the accountant's workbook (W3-export sections 4, 7.2, 7.3 and 10; task A5): what
//! stands on each sheet, that the workbook equals the ledger to the cent, that every number leads
//! to its source, and that nothing private slips out. Every value is invented and every clock is
//! given.
#[path = "common/house.rs"]
mod house;
mod common;

use common::Day;
use common::*;
use harvest_core::{
    export::{
        open::open_items, plan, workbook, xlsx, Asked, At, Cell, Entry, ExportError, ExportRows, Figure, From as Src, Group, Layout, Look, Mark, Of, Piece, PlaceKind, Plan, PlanCell,
        YearAccount, YearPaper,
    },
    file::ledger::{Books, Complete, Ledger, OutIn, Place, Totals, Why, Year},
    model::{ids::*, *},
    money::Money,
    read::Kind,
};
use harvest_synth::household::*;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    str::FromStr,
    sync::Arc,
};

const TODAY: Day = (2026, 3, 1);
const ROOT: &str = "https://github.com/TTTSNB/harvest/id/";

fn asked(year: i32) -> Asked {
    Asked { year, now: NOW, today: date(TODAY), only_sums: false, mark: Mark { year, number: 1, check: 0x9f3a_21c7 }, gone: BTreeSet::new() }
}

fn the_plan(rows: &ExportRows, asked: &Asked) -> Plan {
    plan(rows, &Layout::Own, asked).expect("a plan")
}

fn fault(rows: &ExportRows, asked: &Asked) -> bool {
    matches!(plan(rows, &Layout::Own, asked), Err(ExportError::Fault(_)))
}

// ---- reading a plan the way a program that opens the workbook would ----

/// The cells of a plan by place, and what each comes to when added again.
struct Grid<'a> {
    plan: &'a Plan,
    cells: Vec<HashMap<At, &'a PlanCell>>,
}

fn at(row: u32, column: u32) -> At {
    At { row, column }
}

impl<'a> Grid<'a> {
    fn new(plan: &'a Plan) -> Grid<'a> {
        Grid { plan, cells: plan.sheets.iter().map(|s| s.cells.iter().map(|c| (c.at, c)).collect()).collect() }
    }

    fn cell(&self, sheet: usize, row: u32, column: u32) -> Option<&'a Cell> {
        self.cells[sheet].get(&at(row, column)).map(|c| &c.cell)
    }

    fn from(&self, sheet: usize, row: u32, column: u32) -> Option<&'a Src> {
        self.cells[sheet].get(&at(row, column)).and_then(|c| c.from.as_ref())
    }

    fn text(&self, sheet: usize, row: u32, column: u32) -> Option<&'a str> {
        match self.cell(sheet, row, column)? {
            Cell::Text(t) => Some(t),
            _ => None,
        }
    }

    fn sheet(&self, name: &str) -> Option<usize> {
        self.plan.sheets.iter().position(|s| s.name == name)
    }

    fn rows(&self, sheet: usize) -> u32 {
        self.cells[sheet].keys().map(|a| a.row).max().unwrap_or(0)
    }

    /// The first row at or after `from` whose first cell reads `label`.
    fn find(&self, sheet: usize, label: &str, from: u32) -> Option<u32> {
        (from..=self.rows(sheet)).find(|r| self.text(sheet, *r, 1) == Some(label))
    }

    /// What a cell comes to, in cents, from the cells it names: what Excel works out. A count is no
    /// money, and no sum may take one in.
    fn eval(&self, sheet: usize, place: At) -> Option<i64> {
        Some(match self.cell(sheet, place.row, place.column)? {
            Cell::Money(m) => m.cents(),
            Cell::Product { price, times, .. } => {
                let Cell::Count(n) = self.cell(sheet, times.row, times.column)? else { return None };
                self.eval(sheet, *price)? * i64::from(*n)
            }
            Cell::Sum { areas, .. } => {
                let mut sum = 0;
                for area in areas {
                    for row in area.from.row..=area.to.row {
                        for column in area.from.column..=area.to.column {
                            match self.cell(sheet, row, column) {
                                None | Some(Cell::Text(_) | Cell::Day(_)) => {}
                                Some(Cell::Count(_)) => return None,
                                Some(_) => sum += self.eval(sheet, at(row, column))?,
                            }
                        }
                    }
                }
                sum
            }
            Cell::Link { sheet: other, at, .. } => self.eval(*other, *at)?,
            Cell::Text(_) | Cell::Count(_) | Cell::Day(_) => return None,
        })
    }

    /// The money a cell holds, or what its formula says it comes to.
    fn money(&self, sheet: usize, row: u32, column: u32) -> Option<i64> {
        match self.cell(sheet, row, column)? {
            Cell::Money(m) => Some(m.cents()),
            Cell::Product { is, .. } | Cell::Sum { is, .. } | Cell::Link { is, .. } => Some(is.cents()),
            _ => None,
        }
    }

    fn count(&self, sheet: usize, row: u32, column: u32) -> Option<u32> {
        match self.cell(sheet, row, column)? {
            Cell::Count(n) => Some(*n),
            _ => None,
        }
    }

    /// Every word the workbook shows, with what stands beside the numbers: cells, sheet names, the
    /// reasons of the answers numbers lead to, the lines of what is open, the sheet "Papers".
    fn everything(&self) -> Vec<String> {
        let mut out: Vec<String> = self.plan.sheets.iter().map(|s| s.name.clone()).collect();
        for sheet in &self.plan.sheets {
            for cell in &sheet.cells {
                if let Cell::Text(t) = &cell.cell {
                    out.push(t.clone());
                }
                if let Some(Src::Answer { reason, .. }) = &cell.from {
                    out.push(reason.clone());
                }
            }
        }
        for item in &self.plan.open {
            out.push(item.says.clone());
            out.extend(item.touches.clone());
        }
        for paper in &self.plan.papers {
            // Its name is the packet's: the workbook shows it only in the cells.
            out.extend([paper.what.clone(), paper.folder.clone(), paper.account.clone().unwrap_or_default()]);
        }
        out
    }
}

/// Every formula of a plan comes to what the plan says: Excel adds again when it opens the file.
fn formulas_hold(plan: &Plan) -> usize {
    let grid = Grid::new(plan);
    let mut seen = 0;
    for (n, sheet) in plan.sheets.iter().enumerate() {
        for cell in &sheet.cells {
            if let Cell::Product { is, .. } | Cell::Sum { is, .. } | Cell::Link { is, .. } = &cell.cell {
                assert_eq!(grid.eval(n, cell.at), Some(is.cents()), "{} {:?}", sheet.name, cell.at);
                seen += 1;
            }
        }
    }
    seen
}

/// Every text of the file as the program that opens it sees it: the sheets and the properties.
fn the_file(bytes: &[u8]) -> String {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).expect("a zip");
    let mut all = String::new();
    for n in 0..archive.len() {
        let mut part = String::new();
        archive.by_index(n).expect("a part").read_to_string(&mut part).expect("text");
        all.push_str(&part);
    }
    all
}

// ---- rows made by hand ----

fn id(kind: &str, n: u128) -> String {
    format!("{ROOT}{kind}/{n:032x}")
}

fn category(n: u128) -> CategoryId {
    CategoryId::parse(&id("c", n)).expect("an id")
}

fn supplies() -> CategoryId {
    house::category()
}
fn rent() -> CategoryId {
    category(2)
}
fn notes() -> CategoryId {
    category(3)
}
fn fuel() -> CategoryId {
    category(4)
}

fn doc_id(n: u8) -> DocumentId {
    doc(n)
}

fn piece(n: u64, place: Place, cents: i64) -> Piece {
    Piece {
        charge: house::charge_id(n),
        place,
        amount: money(cents),
        whole: money(cents),
        day: date((2025, 3, 1 + u8::try_from(n % 27).expect("small"))),
        shop: format!("SHOP {n}"),
        account: house::account(1),
        reason: None,
        printed: None,
        sent_back: false,
        on: vec![],
        answer: None,
        also: vec![],
    }
}

fn business(c: &CategoryId) -> Place {
    Place::Business(c.clone())
}

fn kind_of(rows: &ExportRows, c: &CategoryId) -> CategoryKind {
    rows.categories.iter().find(|x| x.0 == *c).map_or(CategoryKind::NotCounted, |x| x.2)
}

fn out_in(o: &mut OutIn, amount: Money) {
    o.count += 1;
    if amount.cents() < 0 {
        o.into = o.into + -amount;
    } else {
        o.out = o.out + amount;
    }
}

/// The figures of the year as the ledger would count them from the pieces: what the plan is checked
/// against.
fn settled(mut r: ExportRows) -> ExportRows {
    let mut places: BTreeMap<Place, (u32, Money)> = BTreeMap::new();
    let mut totals = Totals::default();
    for p in &r.pieces {
        let held = places.entry(p.place.clone()).or_insert((0, Money::ZERO));
        *held = (held.0 + 1, held.1 + p.amount);
        match &p.place {
            Place::Business(c) => match kind_of(&r, c) {
                CategoryKind::Income => totals.income = totals.income - p.amount,
                CategoryKind::Expense => totals.expenses = totals.expenses + p.amount,
                CategoryKind::NotCounted => out_in(&mut totals.own_only, p.amount),
            },
            Place::NotFiled | Place::Held(_) | Place::Waiting(_) => out_in(&mut totals.open, p.amount),
            Place::Personal | Place::SetAside | Place::Moved | Place::Twin | Place::OtherBooks | Place::NotFinal => {}
        }
    }
    r.year = Year { places, you_and_business: r.year.you_and_business, on_the_way: r.year.on_the_way, share: None };
    r.totals = totals;
    r
}

fn account(n: usize, name: &str, ending: &str) -> YearAccount {
    YearAccount { account: house::account(n), name: name.into(), ending: ending.into(), personal_only: false, covered: vec![(date((2025, 1, 1)), date((2025, 12, 31)))] }
}

fn base() -> ExportRows {
    ExportRows {
        for_year: 2025,
        pieces: vec![],
        papers: vec![],
        accounts: vec![account(1, "Checking", "4417"), account(2, "Card", "8820")],
        categories: vec![
            (rent(), "Rent".into(), CategoryKind::Income),
            (supplies(), "Supplies".into(), CategoryKind::Expense),
            (fuel(), "Fuel".into(), CategoryKind::Expense),
            (notes(), "My notes".into(), CategoryKind::NotCounted),
        ],
        year: Year::default(),
        totals: Totals::default(),
        complete: Complete { papers: true, sorted: true, open: vec![] },
        quiet: vec![],
        ends: vec![],
        own_return: Some(false),
        last: None,
    }
}

/// A year with every kind of place, and nothing on a paper.
fn mixed() -> ExportRows {
    let mut r = base();
    r.pieces = vec![
        piece(1, business(&supplies()), 12_500),
        piece(2, business(&supplies()), -2_000),
        piece(3, business(&fuel()), 4_000),
        piece(4, business(&rent()), -150_000),
        piece(5, business(&rent()), -150_000),
        piece(6, business(&notes()), 3_300),
        piece(7, business(&notes()), -300),
        piece(8, Place::NotFiled, 7_000),
        piece(9, Place::Held(Why::WhichPayment), -3_100),
        piece(10, Place::Waiting(house::account(2)), 1_200),
        piece(11, Place::Personal, 800),
        piece(12, Place::Personal, -50),
        piece(13, Place::SetAside, 700),
        piece(14, Place::Moved, 5_000),
        piece(15, Place::Twin, 900),
        piece(16, Place::OtherBooks, 6_600),
        piece(17, Place::NotFinal, 1_900),
    ];
    r.year.you_and_business = money(90_000);
    r.year.on_the_way = money(5_000);
    settled(r)
}

// ---- the same as the ledger, to the cent ----

fn home(seed: u64) -> Household {
    household(seed, 2025, 3, 1)
}

fn true_pairs(h: &Household) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for event in 0..h.events.len() {
        let rows = h.rows.iter().enumerate().filter(move |(_, r)| r.event == event);
        let spoken = rows.clone().filter(|(_, r)| r.speaks.is_some()).max_by_key(|(_, r)| r.cents);
        let silent = rows.clone().find(|(_, r)| r.speaks.is_none() && r.account != APP && r.account != PAY_LIST);
        out.extend(spoken.zip(silent).map(|(a, b)| (a.0, b.0)));
    }
    out
}

/// Every payment answered from the truth, and every fifth that is big enough split in two.
fn answered(h: &Household, salt: u64) -> harvest_core::file::ledger::Input {
    let mut input = house::input(h, salt);
    house::routes_and_sources(&mut input);
    input.answers.same = true_pairs(h).into_iter().map(|(a, b)| [house::id_of(a, salt), house::id_of(b, salt)]).collect();
    let business = Use::Business(house::category());
    for (n, r) in h.rows.iter().enumerate() {
        let t = house::id_of(n, salt);
        let real = h.events[r.event].meaning == Meaning::Real;
        let filing = if !real {
            Filing::Whole(Use::Transfer)
        } else if n % 5 == 0 && r.cents >= 200 {
            Filing::Split(vec![(business.clone(), Money::from_cents(r.cents / 2)), (Use::Personal, Money::from_cents(r.cents - r.cents / 2))])
        } else {
            Filing::Whole(business.clone())
        };
        let row = Arc::make_mut(input.rows.get_mut(&t).expect("the row"));
        row.filing = Some(filing);
        row.filed_by = Some(house::answer_id(900));
    }
    input
}

/// What `Books::export_rows` would give for a ledger alone: no papers, and one category of the kind
/// asked for.
fn rows_of(l: &Ledger, year: i32, kind: CategoryKind) -> ExportRows {
    let mut accounts: Vec<AccountId> = l.rows(year).iter().map(|r| r.account.clone()).collect();
    accounts.sort();
    accounts.dedup();
    ExportRows {
        for_year: year,
        pieces: l.export_pieces(year).expect("pieces"),
        papers: vec![],
        accounts: accounts.into_iter().enumerate().map(|(n, a)| YearAccount { account: a, name: "Account".into(), ending: format!("{n:04}"), personal_only: false, covered: vec![] }).collect(),
        categories: vec![(house::category(), "Supplies".into(), kind)],
        year: l.year(year).expect("a year"),
        totals: l.totals(year, |_| kind).expect("totals"),
        complete: l.complete(year),
        quiet: l.quiet_gaps(year, |_| kind),
        ends: vec![],
        own_return: Some(false),
        last: None,
    }
}

/// What the plan says of a year, found again by what is written beside it: the two blocks, what is
/// kept apart and "Not sorted".
fn the_ledgers_figures_stand_in_the_plan(rows: &ExportRows, p: &Plan) {
    let g = Grid::new(p);
    let total = |label: &str| g.find(0, label, 1).and_then(|r| g.money(0, r, 3)).unwrap_or(0);
    assert_eq!(total("All income"), rows.totals.income.cents(), "income");
    assert_eq!(total("All costs"), rows.totals.expenses.cents(), "costs");
    let apart = g.find(0, "All kept apart", 1);
    let apart = |column| apart.and_then(|r| g.money(0, r, column)).unwrap_or(0);
    assert_eq!((apart(3), apart(4)), (rows.totals.own_only.out.cents(), rows.totals.own_only.into.cents()), "kept apart");
    let (out, into) = match g.sheet("Not sorted") {
        // The sheet of only their number and sum has its two sums beside their words.
        Some(s) if g.text(s, 5, 1) == Some("Paid out") => (g.money(s, 5, 2).unwrap_or(0), g.money(s, 6, 2).unwrap_or(0)),
        Some(s) => (g.money(s, 1, 3).unwrap_or(0), g.money(s, 1, 4).unwrap_or(0)),
        None => (0, 0),
    };
    assert_eq!((out, into), (rows.totals.open.out.cents(), rows.totals.open.into.cents()), "not sorted");
    assert_eq!(g.sheet("Not sorted").is_some(), rows.totals.open.count > 0, "the sheet is there when something is not sorted");
}

/// Each payment stands once: on a sheet of its category, or on "Not sorted", or in the table of what
/// is not in the totals. The row says which piece it is.
fn each_piece_stands_once(rows: &ExportRows, p: &Plan, listed: bool) {
    let g = Grid::new(p);
    let mut got: Vec<(TransactionId, i64)> = Vec::new();
    for (n, sheet) in p.sheets.iter().enumerate() {
        if sheet.name == "Start here" || sheet.name == "Papers" {
            continue;
        }
        for row in 3..=g.rows(n) {
            // "How often" on a sheet of a category; "Paid out" or "Received" on "Not sorted".
            let key = if sheet.name == "Not sorted" { [3, 4].into_iter().find_map(|c| g.from(n, row, c)) } else { g.from(n, row, 5) };
            if let Some(Src::Pieces(pieces)) = key {
                got.extend(pieces.iter().map(|(t, m)| (t.clone(), m.cents())));
            }
        }
    }
    let mut want: Vec<(TransactionId, i64)> =
        rows.pieces.iter().filter(|x| matches!(x.place, Place::Business(_) | Place::NotFiled | Place::Held(_) | Place::Waiting(_))).map(|x| (x.charge.clone(), x.amount.cents())).collect();
    // With "only their number and sum" a payment that is not sorted has no row.
    if !listed {
        want.retain(|w| !rows.pieces.iter().any(|x| x.charge == w.0 && x.amount.cents() == w.1 && matches!(x.place, Place::NotFiled | Place::Held(_) | Place::Waiting(_))));
    }
    got.sort();
    want.sort();
    assert_eq!(got, want, "every piece, once");
}

/// A property over households with splits, refunds, fees, twins and moved money: the checks of 7.2.
#[test]
fn the_export_equals_the_ledger() {
    let (mut checked, mut formulas, mut kinds, mut places) = (0, 0, BTreeSet::new(), BTreeSet::new());
    for seed in 0..300u64 {
        let h = home(seed);
        let kind = [CategoryKind::Expense, CategoryKind::Income, CategoryKind::NotCounted][usize::try_from(seed % 3).expect("small")];
        let inputs = [house::input(&h, seed), answered(&h, seed), answered(&h.without(usize::try_from(seed).expect("small") % h.papers.len()), seed)];
        for input in inputs {
            let l = Ledger::new(input, date(TODAY)).expect("a ledger");
            for year in l.years() {
                let rows = rows_of(&l, year, kind);
                if rows.pieces.is_empty() {
                    continue;
                }
                let p = plan(&rows, &Layout::Own, &asked(year)).expect("a plan");
                the_ledgers_figures_stand_in_the_plan(&rows, &p);
                each_piece_stands_once(&rows, &p, true);
                formulas += formulas_hold(&p);
                // The figures kept for the next export are the pieces, once each.
                assert_eq!(p.figures.iter().map(|f| f.count as usize).sum::<usize>(), rows.pieces.len(), "{year}: a figure for every piece");
                places.extend(rows.pieces.iter().map(|x| PlaceKind::of(&x.place)));
                kinds.insert(format!("{kind:?}"));
                checked += rows.pieces.len();
            }
        }
    }
    // A property over nothing proves nothing.
    assert!(checked > 20_000, "{checked} pieces");
    assert!(formulas > 1_000, "{formulas} formulas");
    assert_eq!(kinds.len(), 3, "a sheet of costs, of income and of what is only for his overview");
    for kind in [None, Some(PlaceKind::Personal), Some(PlaceKind::Moved), Some(PlaceKind::Twin)] {
        assert!(places.contains(&kind), "no {kind:?} among {places:?}");
    }
}

#[test]
fn the_blocks_are_the_sheets_added_up() {
    let rows = mixed();
    let p = the_plan(&rows, &asked(2025));
    let g = Grid::new(&p);
    // Sheets: Start here, income first, then costs in his order, then what is only for him, then
    // "Not sorted", then "Papers" is not there: no paper.
    let names: Vec<&str> = p.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Start here", "Rent", "Supplies", "Fuel", "My notes", "Not sorted"]);
    // Money received is positive on a sheet of income, money back is negative with its words.
    let (rent_sheet, supplies_sheet) = (1, 2);
    assert_eq!((g.money(rent_sheet, 3, 4), g.money(rent_sheet, 1, 6)), (Some(150_000), Some(300_000)));
    assert_eq!(g.money(supplies_sheet, 1, 6), Some(10_500));
    assert_eq!(g.text(supplies_sheet, 4, 7), Some("Money back"));
    assert_eq!(g.text(supplies_sheet, 3, 7), None, "a payment that is not money back has no word of it");
    assert!(formulas_hold(&p) > 15, "every formula of the plan comes to what is stored");
    the_ledgers_figures_stand_in_the_plan(&rows, &p);
    each_piece_stands_once(&rows, &p, true);
    // The row: shop, day, account, amount, how often, total.
    assert_eq!(g.text(supplies_sheet, 3, 1), Some("SHOP 1"));
    assert_eq!(g.cell(supplies_sheet, 3, 2), Some(&Cell::Day(date((2025, 3, 2)))));
    assert_eq!(g.text(supplies_sheet, 3, 3), Some("Checking 4417"));
    assert_eq!(g.cell(supplies_sheet, 3, 5), Some(&Cell::Count(1)));
    assert!(matches!(g.cell(supplies_sheet, 3, 6), Some(Cell::Product { price, times, is }) if *price == at(3, 4) && *times == at(3, 5) && is.cents() == 12_500));
    assert_eq!(g.text(supplies_sheet, 1, 1), Some("Supplies"));
    assert_eq!(g.text(supplies_sheet, 1, 5), Some("Total"));
    assert_eq!(g.text(supplies_sheet, 2, 1), Some("Shop or person"));
}

#[test]
fn a_difference_is_a_fault() {
    let good = mixed();
    assert!(plan(&good, &Layout::Own, &asked(2025)).is_ok());
    let mut cases: Vec<(&str, ExportRows, Asked)> = Vec::new();
    let mut case = |what: &'static str, edit: &dyn Fn(&mut ExportRows)| {
        let mut r = good.clone();
        edit(&mut r);
        cases.push((what, r, asked(2025)));
    };
    case("the rows are of another year", &|r| r.for_year = 2024);
    case("a piece is missing", &|r| {
        r.pieces.remove(0);
    });
    case("a piece is there twice", &|r| r.pieces.push(r.pieces[0].clone()));
    case("a count of the year is off", &|r| r.year.places.get_mut(&business(&supplies())).expect("a place").0 += 1);
    case("a sum of the year is off", &|r| r.year.places.get_mut(&business(&fuel())).expect("a place").1 = money(1));
    case("a place of the year has no piece", &|r| {
        r.year.places.insert(Place::SetAside, (9, money(9)));
    });
    case("income is not the sheets", &|r| r.totals.income = money(1));
    case("costs are not the sheets", &|r| r.totals.expenses = r.totals.expenses + money(1));
    case("what is kept apart is not the sheet", &|r| r.totals.own_only.into = money(1));
    case("not sorted is not what is open", &|r| r.totals.open.out = r.totals.open.out + money(1));
    case("a category that is not in his list", &|r| r.pieces[0].place = business(&category(77)));
    cases.push(("a mark of another year", good.clone(), Asked { mark: Mark { year: 2024, ..asked(2025).mark }, ..asked(2025) }));
    for (what, rows, asked) in &cases {
        assert!(fault(rows, asked), "{what}: no plan, and a fault");
    }
}

#[test]
fn a_paper_without_a_number_is_a_fault_never_a_p() {
    let paper = |n: u8, number: Option<u32>| YearPaper {
        document: doc_id(n),
        number,
        name: format!("statement {n}.pdf"),
        group: Group::Counted,
        what: "Statement".into(),
        media: "application/pdf".into(),
        left_out: None,
        account: Some(house::account(1)),
        first: Some(date((2025, 1, 1))),
        last: Some(date((2025, 12, 31))),
        payments: 1,
        personal_only: false,
    };
    let mut r = base();
    let mut one = piece(1, business(&supplies()), 1_000);
    one.on = vec![(doc_id(1), Spot::Cell { row: 4, column: 2 })];
    r.pieces = vec![one];
    r.papers = vec![paper(1, Some(1))];
    let r = settled(r);
    let p = the_plan(&r, &asked(2025));
    let g = Grid::new(&p);
    let heading = |name: &str| (1..=20).find(|c| g.text(1, 2, *c) == Some(name)).expect("a heading");
    assert_eq!((g.text(1, 3, heading("Paper")), g.text(1, 3, heading("Where"))), (Some("P1"), Some("line 4")));
    // The paper has no number yet.
    let mut numberless = r.clone();
    numberless.papers = vec![paper(1, None)];
    assert!(fault(&numberless, &asked(2025)), "its payment would say \"P\"");
    // A paper of the workbook that nobody gave a number, though no payment stands on it.
    let mut unlisted = r.clone();
    unlisted.papers = vec![paper(1, Some(1)), YearPaper { payments: 0, ..paper(2, None) }];
    assert!(fault(&unlisted, &asked(2025)), "its line in Papers would have an empty cell");
    // A payment on a paper the rows do not list.
    let mut unknown = r.clone();
    unknown.papers = vec![];
    assert!(fault(&unknown, &asked(2025)));
    // The count of payments on a paper is the pieces that stand on it.
    let mut counted = r.clone();
    counted.papers[0].payments = 2;
    assert!(fault(&counted, &asked(2025)));
    // A paper whose stored copy is known to be missing keeps its number and is not in the packet.
    let gone = Asked { gone: BTreeSet::from([doc_id(1)]), ..asked(2025) };
    let p = the_plan(&r, &gone);
    assert_eq!(p.papers[0].entry, Entry::Out { why: harvest_core::export::LeftOut::Gone, number: Some(1) });
    // A row cites it, so "Papers" lists it too, and says that it is not in the packet.
    let g = Grid::new(&p);
    let sheet = g.sheet("Papers").expect("a paper that a row cites is listed");
    assert_eq!(g.text(sheet, 4, 1), Some("P1"));
    assert_eq!(g.text(sheet, 4, 8), Some("Not in the packet: HARVEST's stored copy could not be opened."));
    assert_eq!(g.text(sheet, 2, 1), Some("All of these are in the complete packet unless their line says otherwise. A packet that was sent has a list of its own."));
}

#[test]
fn a_plan_that_is_too_large_is_refused_before_anything_is_written() {
    // 61 sheets of categories and the first sheet are over the 60 the reader takes.
    let mut r = base();
    r.categories = (10..71u128).map(|n| (category(n), format!("Category {n}"), CategoryKind::Expense)).collect();
    r.pieces = (10..71u128).map(|n| piece(n as u64, business(&category(n)), 100)).collect();
    assert_eq!(plan(&settled(r), &Layout::Own, &asked(2025)).err(), Some(ExportError::TooLarge));
    // Over 300,000 cells with content.
    let mut r = base();
    r.pieces = (0..55_000u64).map(|n| piece(n, business(&supplies()), 100)).collect();
    assert_eq!(plan(&settled(r), &Layout::Own, &asked(2025)).err(), Some(ExportError::TooLarge));
}

// ---- a year with papers, answers and everything unsorted ----

struct Story {
    world: World,
    fuel: CategoryId,
    supplies: CategoryId,
    rent: CategoryId,
}

fn shop(cents: i64, day: Day, text: &str) -> Ln {
    Ln { description: vec![text.into()], ..on(cents, day) }
}

fn story() -> Story {
    let mut w = World::new();
    let june = [
        shop(1_250, (2025, 6, 2), "PRAIRIE GAS #0412 DOVER NH"),
        shop(3_000, (2025, 6, 10), "RIVER HARDWARE DOVER"),
        shop(6_124, (2025, 6, 11), "RIVER HARDWARE SALEM"),
        shop(9_137, (2025, 6, 12), "CORNER PAPER SUPPLY"),
        shop(-500, (2025, 6, 13), "RIVER HARDWARE DOVER").kind(Kind::Credit),
        shop(800, (2025, 6, 14), "SUNNY CAFE"),
        shop(700, (2025, 6, 15), "LAKE BAKERY"),
        shop(450, (2025, 6, 16), "UNKNOWN SHOP"),
        shop(2_000, (2025, 6, 17), "OLD MILL TOOLS"),
        shop(5_000, (2025, 6, 18), "TRANSFER OUT"),
        shop(1_900, (2025, 6, 19), "PENDING SHOP").kind(Kind::Pending),
        shop(4_000, (2025, 6, 20), "TILE AND LUMBER"),
        shop(-12_000, (2025, 6, 20), "THE TENANT AT NUMBER 3").kind(Kind::Credit),
    ];
    w.add(1, &card("1111", Some((2025, 5, 21)), (2025, 6, 20), &june));
    // The report of the year shows them once more.
    let account = w.model.documents().into_iter().find(|d| d.id == doc(1)).and_then(|d| d.account).expect("an account");
    w.add_as(2, &report_between("1111", [(2025, 5, 21), (2025, 6, 20)], &june), Account::Existing(account), &[]);
    w.add(9, &card("1111", Some((2025, 12, 21)), (2026, 1, 20), &[shop(777, (2025, 12, 31), "NEW YEAR EVE SHOP")]));
    // A file nobody read.
    let unread = store_change(&w.model, &file(3, "scan-0007.jpg"), &mut Context { now: NOW, mint: &mut w.mint }).expect("builds").expect("new");
    w.commit(unread);
    let card_account = w.rows(2025)[0].account.clone();
    w.answer(Decision::Owner(card_account, Owner { whose: Whose::Own(UsedFor::Both), card: None, since: None }));
    let (fuel, supplies, rent) = (w.category("Fuel", CategoryKind::Expense), w.category("Supplies", CategoryKind::Expense), w.category("Rent", CategoryKind::Income));
    let file_as = |w: &mut World, cents: i64, filing: Filing, reason: Option<&str>| {
        let t = w.id(2025, cents);
        w.answers(&[Answer { decision: Decision::File(t, filing), reason: reason.map(Into::into) }]);
    };
    file_as(&mut w, 1_250, Filing::Whole(Use::Business(fuel.clone())), None);
    file_as(&mut w, 3_000, Filing::Whole(Use::Business(supplies.clone())), Some("for the shop roof"));
    let split = w.id(2025, 6_124);
    let parts = vec![(Use::Business(supplies.clone()), money(3_062), None), (Use::Business(fuel.clone()), money(1_000), None), (Use::Personal, money(2_062), None)];
    w.answers(&[Answer { decision: Decision::SplitTo(split, parts), reason: Some("half was for the house".into()) }]);
    let half = w.id(2025, 4_000);
    let parts = vec![(Use::Business(supplies.clone()), money(2_000), None), (Use::Personal, money(2_000), None)];
    w.answers(&[Answer { decision: Decision::SplitTo(half, parts), reason: Some("the other half is for the house".into()) }]);
    let changed = w.id(2025, 9_137);
    w.answers(&[Answer { decision: Decision::Amount(changed, money(9_170)), reason: Some("the paper has a smudge".into()) }]);
    file_as(&mut w, 9_170, Filing::Whole(Use::Business(fuel.clone())), None);
    file_as(&mut w, -500, Filing::Whole(Use::Business(supplies.clone())), None);
    file_as(&mut w, -12_000, Filing::Whole(Use::Business(rent.clone())), None);
    file_as(&mut w, 800, Filing::Whole(Use::Personal), None);
    file_as(&mut w, 700, Filing::Whole(Use::SetAside), None);
    file_as(&mut w, 2_000, Filing::Review, None);
    file_as(&mut w, 5_000, Filing::Whole(Use::Transfer), None);
    // The papers have their numbers when an export begins.
    let docs: Vec<DocumentId> = w.model.documents().into_iter().map(|d| d.id).collect();
    if let Some(built) = numbers_change(&w.model, &docs, &mut Context { now: NOW, mint: &mut w.mint }).expect("builds") {
        w.commit(built);
    }
    Story { world: w, fuel, supplies, rent }
}

fn books(w: &World) -> Books {
    Books::open(Model::open(records(w.path())).expect("opens"), date(TODAY)).expect("books")
}

fn parse(text: &str) -> Money {
    Money::from_str(text.trim()).expect("an amount")
}

/// G5: each number of the plan leads to something that can be followed.
#[test]
fn every_number_has_a_source() {
    let s = story();
    let books = books(&s.world);
    let rows = books.export_rows(2025).expect("rows");
    let p = the_plan(&rows, &asked(2025));
    let g = Grid::new(&p);
    let (mut paper, mut answer, mut pieces_only) = (0, 0, 0);
    for (n, sheet) in p.sheets.iter().enumerate() {
        for cell in &sheet.cells {
            let number = matches!(cell.cell, Cell::Money(_) | Cell::Count(_) | Cell::Product { .. } | Cell::Sum { .. } | Cell::Link { .. } | Cell::Day(_));
            assert_eq!(cell.from.is_some(), number, "{} {:?} {:?}: a number has a source, and a text has none", sheet.name, cell.at, cell.cell);
            match (&cell.cell, &cell.from) {
                // A total leads to its cells, and a product to its two.
                (Cell::Sum { areas, is }, Some(Src::Cells(cells))) => {
                    assert!(cells.iter().all(|c| g.cell(c.sheet, c.at.row, c.at.column).is_some() && areas.iter().any(|a| (a.from.row..=a.to.row).contains(&c.at.row))), "{}", sheet.name);
                    let added: i64 = cells.iter().map(|c| g.money(c.sheet, c.at.row, c.at.column).expect("a number")).sum();
                    assert_eq!(added, is.cents(), "{}: a total is its cells", sheet.name);
                }
                (Cell::Product { price, times, .. }, Some(Src::Cells(cells))) => {
                    assert_eq!(cells.iter().map(|c| c.at).collect::<Vec<_>>(), [*price, *times]);
                }
                (Cell::Link { sheet: other, at, .. }, Some(Src::Cells(cells))) => assert_eq!(cells.iter().map(|c| (c.sheet, c.at)).collect::<Vec<_>>(), [(*other, *at)]),
                (Cell::Count(c), Some(Src::Pieces(list))) => assert_eq!(*c as usize, list.len(), "{} {:?}", sheet.name, cell.at),
                // What went between the owner and the business, and what is on the way, are only a
                // part of the moved payments, and the rows do not say which: they lead to all of them.
                (Cell::Money(_), Some(Src::Pieces(_))) if sheet.name == "Start here" && cell.at.column == 3 && g.text(n, cell.at.row, 1).is_some_and(|t| t.starts_with("of these") || t.starts_with("on the way")) => {}
                (Cell::Money(m), Some(Src::Pieces(list))) => {
                    let (out, into): (i64, i64) = list.iter().fold((0, 0), |a, x| if x.1.cents() < 0 { (a.0, a.1 - x.1.cents()) } else { (a.0 + x.1.cents(), a.1) });
                    let net = out - into;
                    pieces_only += 1;
                    assert!([out, into, net, -net, 0].contains(&m.cents()), "{} {:?}: {} of {out} out, {into} in", sheet.name, cell.at, m.cents());
                }
                (Cell::Day(_), Some(Src::Paper(regions))) => assert!(!regions.is_empty()),
                (Cell::Day(_), Some(Src::Pieces(list))) => assert_eq!(list.len(), 1),
                _ => {}
            }
        }
    }
    // The row of every payment: its amount leads to the paper that prints it, or to his answer.
    for (n, sheet) in p.sheets.iter().enumerate() {
        if matches!(sheet.name.as_str(), "Start here" | "Not sorted" | "Papers") {
            continue;
        }
        let sign = if rows.categories.iter().any(|c| c.1 == sheet.name && c.2 == CategoryKind::Income) { -1 } else { 1 };
        for row in 3..=g.rows(n) {
            let Some(Src::Pieces(one)) = g.from(n, row, 5) else { panic!("a row of {} has no piece", sheet.name) };
            let (charge, amount) = (&one[0].0, one[0].1);
            let piece = rows.pieces.iter().find(|x| x.charge == *charge && x.amount == amount).expect("its piece");
            let shown = g.money(n, row, 4).expect("an amount");
            assert_eq!(shown, sign * amount.cents());
            match g.from(n, row, 4).expect("a source") {
                Src::Paper(regions) => {
                    paper += 1;
                    assert_eq!(*regions, piece.on);
                    // The region reads back as the value.
                    let read = match books.model().trace(charge, Fact::Amount).expect("traces") {
                        Source::Page { text, .. } | Source::Cell { text, .. } => parse(&text),
                        other => panic!("{other:?}: a printed amount has a printed text"),
                    };
                    assert_eq!(read.cents().abs(), shown.abs(), "{}: the printed text of {charge:?}", sheet.name);
                }
                Src::Answer { id, reason, .. } => {
                    answer += 1;
                    assert_eq!(Some(id), piece.answer.as_ref());
                    assert!(!reason.trim().is_empty(), "an answer is followed with its reason");
                    // A split or a change says why, in his words.
                    if let Some(his) = &piece.reason {
                        assert_eq!(reason, his);
                    }
                }
                other => panic!("{other:?}: every payment of this year is on a paper or answered"),
            }
        }
    }
    assert!(paper >= 4 && answer >= 3 && pieces_only >= 6, "{paper} papers, {answer} answers, {pieces_only} sums of pieces: all three ways are walked");
}

#[test]
fn a_split_shows_whole_share_and_result() {
    let s = story();
    let rows = books(&s.world).export_rows(2025).expect("rows");
    let p = the_plan(&rows, &asked(2025));
    let g = Grid::new(&p);
    let (fuel, supplies) = (g.sheet("Fuel").expect("a sheet"), g.sheet("Supplies").expect("a sheet"));
    let row_of = |sheet: usize, whole: i64, amount: i64| {
        (3..=g.rows(sheet)).find(|r| g.money(sheet, *r, 4) == Some(amount) && (3..=20).any(|c| g.money(sheet, *r, c) == Some(whole) && c > 7)).expect("its row")
    };
    let heading = |sheet: usize, name: &str| (1..=20).find(|c| g.text(sheet, 2, *c) == Some(name));
    // A payment of 61.24 split over two categories and himself: three pieces, each in its place.
    let a = row_of(supplies, 6_124, 3_062);
    let whole = heading(supplies, "Whole payment").expect("a column for a split");
    let share = heading(supplies, "Share").expect("a column for a share");
    assert_eq!(g.money(supplies, a, whole), Some(6_124));
    assert_eq!(g.text(supplies, a, share), Some("50% of the payment, on this sheet"));
    assert_eq!(g.money(supplies, a, 6), Some(3_062), "the result is the piece");
    let note = g.text(supplies, a, 7).expect("a note");
    assert_eq!(note, "half was for the house; Fuel 10.00; not for the business 20.62");
    let b = row_of(fuel, 6_124, 1_000);
    assert_eq!(g.text(fuel, b, heading(fuel, "Share").expect("a share")), Some("10.00 of 61.24"));
    assert_eq!(g.text(fuel, b, 7), Some("half was for the house; Supplies 30.62; not for the business 20.62"), "the rest of the payment is named");
    // A payment split between the business and himself: the share is for the business.
    let c = row_of(supplies, 4_000, 2_000);
    assert_eq!(g.text(supplies, c, share), Some("50% for the business"));
    assert_eq!(g.text(supplies, c, 7), Some("the other half is for the house; not for the business 20.00"));
    // A payment that is not split has neither.
    let plain = (3..=g.rows(fuel)).find(|r| g.money(fuel, *r, 4) == Some(1_250)).expect("a plain row");
    assert_eq!(g.text(fuel, plain, share), None);
    // The amount he changed says what the statement says, in his words.
    let changed = (3..=g.rows(fuel)).find(|r| g.money(fuel, *r, 4) == Some(9_170)).expect("the changed row");
    let at = heading(fuel, "Changed").expect("a column for a change");
    assert_eq!(g.text(fuel, changed, at), Some("The statement says 91.37. Changed by the owner."));
    // The papers: the first file, where on it, and the other file that shows it too.
    let first = heading(fuel, "Paper").expect("a column");
    assert!(g.text(fuel, plain, first).is_some_and(|t| t.starts_with('P')));
    let also = heading(fuel, "Also on").expect("a column for the other file");
    assert!(g.text(fuel, plain, also).is_some_and(|t| t.starts_with('P') && t.contains(", page ") || t.contains(", line ")), "the report shows it again: {:?}", g.text(fuel, plain, also));
    assert_eq!(g.text(fuel, plain, 7), None, "and the note does not say it");
    // Each heading row ends with the mark, in a cell of its own.
    for (n, sheet) in p.sheets.iter().enumerate() {
        let last = g.cells[n].keys().filter(|a| a.row == if n == 0 { 1 } else if sheet.name == "Papers" { 3 } else { 2 }).map(|a| a.column).max().expect("a heading");
        let cell = g.text(n, if n == 0 { 1 } else if sheet.name == "Papers" { 3 } else { 2 }, last).expect("text");
        assert_eq!(Mark::parse(cell), Some(p.mark), "{}: the last heading is the mark", sheet.name);
    }
}

#[test]
fn only_sums_names_no_shop() {
    let s = story();
    let rows = books(&s.world).export_rows(2025).expect("rows");
    let unsorted = ["UNKNOWN SHOP", "OLD MILL TOOLS", "NEW YEAR EVE SHOP"];
    // With the list, the shops are there: otherwise the rest proves nothing.
    let with = the_plan(&rows, &asked(2025));
    let g = Grid::new(&with);
    for shop in unsorted {
        assert!(g.everything().iter().any(|t| t.contains(shop)), "{shop} is on Not sorted");
    }
    let only = Asked { only_sums: true, ..asked(2025) };
    let p = the_plan(&rows, &only);
    let g = Grid::new(&p);
    let bytes = workbook(&p).expect("a workbook");
    let file = the_file(&bytes);
    for shop in unsorted {
        let words = shop.to_lowercase();
        assert!(g.everything().iter().all(|t| !t.to_lowercase().contains(&words)), "{shop} is in a text of the plan");
        assert!(!file.to_lowercase().contains(&words), "{shop} is in the file");
    }
    let sheet = g.sheet("Not sorted").expect("the sheet is there");
    assert_eq!(g.text(sheet, 2, 1), Some("3 payments are not sorted: $32.27 paid out, $0.00 received. The owner has the list."));
    assert_eq!([g.text(sheet, 4, 1), g.text(sheet, 5, 1), g.text(sheet, 6, 1)], [Some("Payments"), Some("Paid out"), Some("Received")]);
    assert_eq!((g.count(sheet, 4, 2), g.money(sheet, 5, 2), g.money(sheet, 6, 2)), (Some(3), Some(2_000 + 450 + 777), Some(0)));
    assert_eq!(g.rows(sheet), 6, "no row of a payment");
    // The sums are still those of the ledger, and the payments are still counted once.
    the_ledgers_figures_stand_in_the_plan(&rows, &p);
    each_piece_stands_once(&rows, &p, false);
}

#[test]
fn an_unread_paper_has_no_name_in_the_workbook() {
    let s = story();
    let rows = books(&s.world).export_rows(2025).expect("rows");
    let p = the_plan(&rows, &asked(2025));
    let g = Grid::new(&p);
    let unread = p.papers.iter().find(|x| x.name == "scan-0007.jpg").expect("the file nobody read");
    assert!(!unread.named_in_workbook);
    assert_eq!(unread.folder, "Not read by HARVEST");
    let Entry::In(number) = unread.entry else { panic!("it is in the packet") };
    let sheet = g.sheet("Papers").expect("the last sheet");
    assert_eq!(p.sheets.last().map(|s| s.name.as_str()), Some("Papers"));
    // Its line says so, in words, and the name is nowhere.
    let line = (1..=g.rows(sheet)).find(|r| g.text(sheet, *r, 1) == Some(format!("P{number}").as_str())).expect("its line");
    assert_eq!(g.text(sheet, line, 2), Some("Not read by HARVEST. The owner has its name."));
    let bytes = workbook(&p).expect("a workbook");
    assert!(!the_file(&bytes).contains("scan-0007"), "not in the file");
    assert!(g.everything().iter().all(|t| !t.contains("scan-0007")));
    // A statement is named, in a folder of its account, and says where it is in the packet.
    let named = p.papers.iter().find(|x| x.named_in_workbook).expect("a statement");
    assert!(named.folder.starts_with("Statements/"), "{}", named.folder);
    assert!(g.everything().iter().any(|t| *t == long_free(&named.name)), "{}", named.name);
    assert_eq!(g.text(sheet, 2, 1), Some("All of these are in the complete packet unless their line says otherwise. A packet that was sent has a list of its own."));
}

fn long_free(name: &str) -> String {
    harvest_core::cut::long_numbers(name)
}

#[test]
fn long_numbers_are_cut_wherever_they_leave() {
    let mut r = base();
    let mut one = piece(1, business(&supplies()), 1_000);
    one.shop = "CARD 4417123456789 STORE".into();
    one.reason = Some("paid with 1234 5678 9012 3456 for the roof".into());
    one.on = vec![(doc_id(1), Spot::Cell { row: 2, column: 1 })];
    r.pieces = vec![one];
    r.papers = vec![YearPaper {
        document: doc_id(1),
        number: Some(1),
        name: "statement 0012345678901.pdf".into(),
        group: Group::Counted,
        what: "Statement".into(),
        media: "application/pdf".into(),
        left_out: None,
        account: Some(house::account(1)),
        first: Some(date((2025, 1, 1))),
        last: Some(date((2025, 12, 31))),
        payments: 1,
        personal_only: false,
    }];
    let p = the_plan(&settled(r), &asked(2025));
    let g = Grid::new(&p);
    assert_eq!(g.text(1, 3, 1), Some("CARD \u{2026}6789 STORE"));
    assert!(g.text(1, 3, 7).expect("a note").contains("\u{2026}3456"));
    let papers = g.sheet("Papers").expect("a sheet");
    assert_eq!(g.text(papers, 4, 2), Some("statement \u{2026}8901.pdf"));
    // The packet names the file by the name he gave it.
    assert_eq!(p.papers[0].name, "statement 0012345678901.pdf");
    let file = the_file(&workbook(&p).expect("a workbook"));
    assert!(!file.contains("4417123456789") && !file.contains("0012345678901") && !file.contains("1234 5678"));
}

// ---- what changed since the last export ----

fn kept_of(plan: &Plan, number: u32) -> ExportKept {
    ExportKept {
        year: plan.year,
        number,
        workbook: [0xab; 32],
        packet: [0x0c; 32],
        workbook_name: format!("Rental {} workbook, Feb 20 2026.xlsx", plan.year),
        packet_name: format!("Rental {} ALL papers, keep for yourself, Feb 20 2026.zip", plan.year),
        only_sums: false,
        figures: plan
            .figures
            .iter()
            .map(|f| match &f.of {
                Of::Category(c) => KeptFigure { category: Some(c.clone()), place: None, count: f.count, amount: f.amount },
                Of::Place(k) => KeptFigure { category: None, place: Some(k.name().to_owned()), count: f.count, amount: f.amount },
            })
            .collect(),
    }
}

fn text_with<'a>(g: &Grid<'a>, needle: &str) -> Vec<&'a str> {
    (1..=g.rows(0)).filter_map(|r| g.text(0, r, 1)).filter(|t| t.contains(needle)).collect()
}

#[test]
fn what_changed_is_read_from_what_was_stored() {
    let mut s = story();
    // The first export has no such line.
    let rows = books(&s.world).export_rows(2025).expect("rows");
    let first = the_plan(&rows, &asked(2025));
    let g = Grid::new(&first);
    assert!(text_with(&g, "No figure has changed").is_empty() && text_with(&g, "Since the").is_empty() && text_with(&g, "What changed").is_empty(), "nothing was exported before");
    assert_eq!(harvest_core::export::changed_since(&rows).expect("lines"), Vec::<String>::new(), "no export before: nothing said, with no paper numbered");
    // Its figures are what he sees: a category with its payments, and the places.
    let count = |plan: &Plan, of: Of| plan.figures.iter().find(|f| f.of == of).map(|f| (f.count, f.amount.cents()));
    assert_eq!(count(&first, Of::Category(s.rent.clone())), Some((1, 12_000)));
    assert_eq!(count(&first, Of::Place(PlaceKind::NotFiled)).map(|c| c.0), Some(3));
    // Stored, and the records opened again: nothing has changed.
    s.world.answer(Decision::Export(kept_of(&first, 1)));
    let rows = books(&s.world).export_rows(2025).expect("rows");
    assert_eq!(rows.last.as_ref().map(|l| l.number), Some(1));
    let same = the_plan(&rows, &Asked { mark: Mark { number: 2, ..asked(2025).mark }, ..asked(2025) });
    assert_eq!(text_with(&Grid::new(&same), "No figure has changed"), ["No figure has changed since the export of Feb 20, 2026."]);
    assert_eq!(same.figures, first.figures);
    // One payment is sorted: its category is named with both figures, and what is not sorted with
    // one payment fewer.
    let t = s.world.id(2025, 450);
    s.world.answers(&[Answer { decision: Decision::File(t, Filing::Whole(Use::Business(s.fuel.clone()))), reason: None }]);
    let rows = books(&s.world).export_rows(2025).expect("rows");
    let before = count(&first, Of::Category(s.fuel.clone())).expect("a figure");
    let now = the_plan(&rows, &Asked { mark: Mark { number: 2, ..asked(2025).mark }, ..asked(2025) });
    let after = count(&now, Of::Category(s.fuel.clone())).expect("a figure");
    assert_eq!((after.0, after.1), (before.0 + 1, before.1 + 450));
    let dollars = |cents: i64| format!("${}.{:02}", cents / 100, cents % 100);
    let g = Grid::new(&now);
    let from = (1..=g.rows(0)).find(|r| g.text(0, *r, 1) == Some("Since the export of Feb 20, 2026:")).expect("the sentence of what changed");
    assert_eq!(
        g.text(0, from + 1, 1).map(str::to_owned),
        Some(format!("Fuel was {} ({} lines), is {} ({}).", dollars(before.1), before.0, dollars(after.1), after.0))
    );
    assert_eq!(g.text(0, from + 2, 1), Some("Not sorted: 1 payment fewer."));
    // The screen says what the sheet says, from the rows alone.
    let said = harvest_core::export::changed_since(&rows).expect("lines");
    assert_eq!(said.first().map(String::as_str), Some("Since the export of Feb 20, 2026:"));
    assert!(said.len() >= 3 && said.iter().all(|line| g.everything().iter().any(|t| t.contains(line.as_str()))), "{said:?}");
    assert!(g.text(0, from + 3, 1).is_none_or(|t| !t.contains(" was ") && !t.contains("payments fewer")), "no other figure is named");
    // The day of the export is the one the records know: where they know none, no sentence has one.
    let mut dayless = rows.clone();
    dayless.last.as_mut().expect("an export").day = None;
    let g2 = the_plan(&dayless, &asked(2025));
    let g2 = Grid::new(&g2);
    let said = text_with(&g2, "number 1");
    assert!(said.len() == 1 && said[0] == "Since the last export (number 1):", "{said:?}");
    assert!(g2.everything().iter().all(|t| !t.contains("Feb 20")), "a day that the records do not know is not made up");
    let mut same_dayless = rows.clone();
    same_dayless.last = rows.last.clone().map(|l| harvest_core::export::PastExport { day: None, figures: now.figures.clone(), ..l });
    let g3 = the_plan(&same_dayless, &asked(2025));
    assert_eq!(text_with(&Grid::new(&g3), "No figure has changed"), ["No figure has changed since the last export (number 1)."]);
    // A category that is new, and one that has no payment now.
    let mut gone = rows.clone();
    gone.last.as_mut().expect("an export").figures.push(Figure { of: Of::Category(category(99)), count: 2, amount: money(5_000) });
    gone.last.as_mut().expect("an export").figures.retain(|f| f.of != Of::Category(s.rent.clone()));
    let p = the_plan(&gone, &asked(2025));
    let lines = text_with(&Grid::new(&p), "");
    assert!(lines.contains(&"Rent is new: $120.00 (1 line)."), "{lines:?}");
    assert!(lines.contains(&"A category that is no longer in the list had $50.00 (2 lines) and has none now."), "{lines:?}");
}

// ---- "Start here" ----

/// The lines of the first sheet that stand in its first column, in order.
fn lines_of<'a>(g: &Grid<'a>) -> Vec<&'a str> {
    (1..=g.rows(0)).filter_map(|r| g.text(0, r, 1)).collect()
}

fn look_of(p: &Plan, sheet: usize, row: u32) -> Option<Look> {
    p.sheets[sheet].looks.iter().find(|l| l.0 == row).map(|l| l.1)
}

#[test]
fn start_here_says_first_what_a_stranger_needs() {
    let rows = mixed();
    let p = the_plan(&rows, &asked(2025));
    let g = Grid::new(&p);
    let lines = lines_of(&g);
    // Whose year, and when it was made; whether the figures are final; then the totals.
    assert_eq!(lines[0], "2025 payments by category, for the accountant");
    assert_eq!(Mark::parse(g.text(0, 1, 5).expect("the mark stands beside the title")), Some(p.mark));
    assert_eq!(lines[1], "Made on Mar 1, 2026 with HARVEST, a program the owner uses to sort bank and card statements.");
    assert_eq!(lines[2], "Not final: 3 things are open. They are listed below under \"What is open\". 3 payments are not sorted and are in no total.");
    assert_eq!(lines[3], "Totals");
    assert_eq!((look_of(&p, 0, 1), look_of(&p, 0, 3)), (Some(Look::Title), Some(Look::Status)));
    assert_eq!(look_of(&p, 0, g.find(0, "Totals", 1).expect("a row")), Some(Look::Section));
    // Income and costs, each category with its lines and a link to its sheet, and a sum.
    let income = g.find(0, "Income", 1).expect("a table");
    assert_eq!(look_of(&p, 0, income), Some(Look::Head));
    assert_eq!((g.text(0, income, 2), g.text(0, income, 3)), (Some("Lines"), Some("Total")));
    assert_eq!((g.text(0, income + 1, 1), g.count(0, income + 1, 2)), (Some("Rent"), Some(2)));
    assert!(matches!(g.cell(0, income + 1, 3), Some(Cell::Link { sheet: 1, at: a, is }) if *a == at_total() && is.cents() == 300_000));
    assert_eq!((g.text(0, income + 2, 1), g.count(0, income + 2, 2), g.money(0, income + 2, 3)), (Some("All income"), Some(2), Some(300_000)));
    assert_eq!(look_of(&p, 0, income + 2), Some(Look::Total));
    let costs = g.find(0, "Costs", 1).expect("a table");
    assert_eq!([g.text(0, costs + 1, 1), g.text(0, costs + 2, 1), g.text(0, costs + 3, 1)], [Some("Supplies"), Some("Fuel"), Some("All costs")]);
    assert_eq!(g.money(0, costs + 3, 3), Some(10_500 + 4_000));
    // What is kept apart, paid out and received apart.
    let apart = g.find(0, "Kept apart: not in income or costs", 1).expect("a table");
    assert_eq!((g.text(0, apart, 2), g.text(0, apart, 3), g.text(0, apart, 4)), (Some("Lines"), Some("Paid out"), Some("Received")));
    assert_eq!((g.text(0, apart + 1, 1), g.count(0, apart + 1, 2), g.money(0, apart + 1, 3), g.money(0, apart + 1, 4)), (Some("My notes"), Some(2), Some(3_300), Some(300)));
    assert_eq!((g.text(0, apart + 2, 1), g.money(0, apart + 2, 3), g.money(0, apart + 2, 4)), (Some("All kept apart"), Some(3_300), Some(300)));
    // What is open comes before what is not in the totals: each line of 7.1 in its words, in one cell.
    let open: Vec<String> = open_items(&rows).into_iter().map(|i| match i.touches {
        Some(t) => format!("{} {t}", i.says),
        None => i.says,
    }).collect();
    let at = lines.iter().position(|l| *l == "What is open").expect("a section");
    assert_eq!(look_of(&p, 0, g.find(0, "What is open", 1).expect("a row")), Some(Look::Section));
    assert_eq!(lines[at + 1..at + 1 + open.len()], open[..], "each line of what is open, in the words of 7.1");
    assert!(lines.iter().position(|l| *l == "Not in these totals") > Some(at), "after what is open");
    // What is not in these totals: each place, its lines and what was paid out and received.
    let not_in = g.find(0, "Not in these totals", 1).expect("a section");
    assert_eq!([g.text(0, not_in + 1, 1), g.text(0, not_in + 1, 2), g.text(0, not_in + 1, 3), g.text(0, not_in + 1, 4)], [Some("Why"), Some("Lines"), Some("Paid out"), Some("Received")]);
    let row = |label: &str| g.find(0, label, not_in).map(|r| (g.count(0, r, 2).expect("a count"), g.money(0, r, 3).expect("paid out"), g.money(0, r, 4).expect("received")));
    assert_eq!(row("Personal"), Some((2, 800, 50)));
    assert_eq!(row("Not counted again"), Some((1, 700, 0)));
    assert_eq!(row("Not final yet"), Some((1, 1_900, 0)));
    assert_eq!(row("Another company's"), Some((1, 6_600, 0)));
    assert_eq!(row("Moved between accounts"), Some((1, 5_000, 0)));
    let moved = g.find(0, "Moved between accounts", not_in).expect("a line");
    assert_eq!((g.text(0, moved + 1, 1), g.money(0, moved + 1, 3)), (Some("of these, between the owner and the business"), Some(90_000)));
    assert_eq!((g.text(0, moved + 2, 1), g.money(0, moved + 2, 3)), (Some("on the way at the end of the year"), Some(5_000)));
    assert!(lines.contains(&"1 row is the same payment as a row on another list. It is counted there."));
    // How to read it, and the layout last, then the mark.
    let how = lines.iter().position(|l| *l == "How to read this workbook").expect("a section");
    assert_eq!(
        lines[how + 1..],
        [
            "Each category has a sheet: one line for each payment, its total at the top.",
            "A payment shared between categories has a line on each sheet, with the whole payment beside it.",
            "The sheet \"Not sorted\" lists the payments that are not sorted yet.",
            "P12, page 2 means: the file whose name begins with P12 in the packet of papers, page 2.",
            "Layout: HARVEST's own.",
            p.mark.text().as_str(),
        ]
    );
    assert!(!lines.iter().any(|l| l.contains("below zero")));
    assert!(g.everything().iter().all(|t| !t.contains("2024")));
}

fn at_total() -> At {
    at(1, 6)
}

#[test]
fn start_here_says_whether_the_figures_are_final() {
    let status = |r: &ExportRows| {
        let p = the_plan(r, &asked(2025));
        Grid::new(&p).text(0, 3, 1).expect("a status").to_owned()
    };
    // Nothing open at all.
    assert_eq!(status(&base()), "Nothing is open for the accounts listed below.");
    // Open, and everything sorted: no word about payments.
    let mut r = base();
    r.complete.open = vec![harvest_core::file::ledger::Open::NotOver];
    r.own_return = None;
    assert_eq!(status(&r), "Not final: 2 things are open. They are listed below under \"What is open\".");
    // One thing: in the singular.
    r.complete.open.clear();
    assert_eq!(status(&r), "Not final: 1 thing is open. It is listed below under \"What is open\".");
    // One payment not sorted, said in the singular, with the thing it makes open.
    let mut r = base();
    r.pieces = vec![piece(1, Place::NotFiled, 100)];
    assert_eq!(status(&settled(r)), "Not final: 1 thing is open. It is listed below under \"What is open\". 1 payment is not sorted and is in no total.");
}

#[test]
fn start_here_is_true_when_there_is_little() {
    // Nothing sorted at all: no table of income or costs, and nothing said that is not so.
    let mut r = base();
    r.pieces = vec![piece(1, Place::NotFiled, 2_500)];
    let p = the_plan(&settled(r), &asked(2025));
    let g = Grid::new(&p);
    let lines = lines_of(&g);
    assert!(lines.contains(&"No payment is sorted as income.") && lines.contains(&"No payment is sorted as a cost."));
    assert!(!lines.contains(&"Each category has a sheet: one line for each payment, its total at the top."), "there is no sheet of a category");
    assert!(g.find(0, "All income", 1).is_none() && g.find(0, "All costs", 1).is_none());
    assert_eq!(p.sheets.iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Start here", "Not sorted"]);
    assert!(lines.contains(&"No payment was left out of the totals for these reasons."));
    // With only their number and sum, the sheet says so and the owner has the list.
    let only = Asked { only_sums: true, ..asked(2025) };
    let mut one = base();
    one.pieces = vec![piece(1, Place::NotFiled, 2_500)];
    let p = the_plan(&settled(one), &only);
    let g = Grid::new(&p);
    assert_eq!(g.text(g.sheet("Not sorted").expect("there"), 2, 1), Some("1 payment is not sorted: $25.00 paid out, $0.00 received. The owner has the list."));
    assert!(lines_of(&g).contains(&"The sheet \"Not sorted\" gives only their number and sum. The owner has the list."));
    assert!(!lines_of(&g).iter().any(|l| l.contains("lists the payments")), "it lists none");
    // Nothing at all: no payment, no sheet but the first, and no sentence about a sheet that is not there.
    let p = the_plan(&base(), &asked(2025));
    assert_eq!(p.sheets.len(), 1);
    assert!(p.figures.is_empty());
    let lines = lines_of(&Grid::new(&p));
    assert!(!lines.iter().any(|l| l.contains("Not sorted") || l.contains("\"Papers\"")), "{lines:?}");
}

#[test]
fn the_words_of_an_income_sheet_are_true() {
    // 50.00 paid back, 10.00 received: more was paid back than came in.
    let mut r = base();
    r.pieces = vec![piece(1, business(&rent()), 5_000), piece(2, business(&rent()), -1_000)];
    let p = the_plan(&settled(r), &asked(2025));
    let g = Grid::new(&p);
    let rent_sheet = g.sheet("Rent").expect("a sheet");
    let words: Vec<Option<&str>> = (3..=4).map(|row| g.text(rent_sheet, row, 7)).collect();
    assert_eq!(g.money(rent_sheet, 1, 6), Some(-4_000));
    assert_eq!(words, [Some("Paid back"), None], "money paid back is not \"Money back\", and a receipt has no word");
    let lines = lines_of(&g);
    let income = g.find(0, "All income", 1).expect("a row");
    assert_eq!(g.text(0, income + 1, 1), Some("A total below zero: more was paid back than came in."), "under its own table");
    assert!(!lines.iter().any(|l| l.contains("more came back")), "nothing is said of costs");
    // A cost: money back, and the other sentence under the costs.
    let mut r = base();
    r.pieces = vec![piece(1, business(&supplies()), -2_500)];
    let p = the_plan(&settled(r), &asked(2025));
    let g = Grid::new(&p);
    assert_eq!(g.text(g.sheet("Supplies").expect("a sheet"), 3, 7), Some("Money back"));
    let costs = g.find(0, "All costs", 1).expect("a row");
    assert_eq!(g.text(0, costs + 1, 1), Some("A total below zero: more came back than was paid."));
    // A sheet only for his overview, below zero: Start here shows no total of it, so says nothing.
    let mut r = base();
    r.pieces = vec![piece(1, business(&notes()), -2_500)];
    let p = the_plan(&settled(r), &asked(2025));
    assert!(!lines_of(&Grid::new(&p)).iter().any(|l| l.contains("below zero")));
}

#[test]
fn a_figure_between_the_owner_and_the_business_is_on_its_side_and_not_said_when_nothing() {
    let mut r = mixed();
    r.year.you_and_business = money(-90_000);
    r.year.on_the_way = Money::ZERO;
    let p = the_plan(&r, &asked(2025));
    let g = Grid::new(&p);
    let moved = g.find(0, "Moved between accounts", 1).expect("a line");
    assert_eq!((g.text(0, moved + 1, 1), g.money(0, moved + 1, 3), g.money(0, moved + 1, 4)), (Some("of these, between the owner and the business"), None, Some(90_000)), "received, by its sign");
    assert_ne!(g.text(0, moved + 2, 1), Some("on the way at the end of the year"), "a line of nothing is not said");
    let mut r = mixed();
    r.year.you_and_business = Money::ZERO;
    assert!(!lines_of(&Grid::new(&the_plan(&r, &asked(2025)))).iter().any(|l| l.starts_with("of these")));
}

#[test]
fn two_categories_of_one_name_are_told_apart() {
    let mut r = base();
    r.categories = vec![(rent(), "Rent".into(), CategoryKind::Income), (category(9), "Rent".into(), CategoryKind::Expense)];
    r.pieces = vec![piece(1, business(&rent()), -1_000), piece(2, business(&category(9)), 10)];
    let p = the_plan(&settled(r.clone()), &asked(2025));
    let g = Grid::new(&p);
    let labels: Vec<&str> = (1..=g.rows(0)).filter_map(|row| g.text(0, row, 1)).filter(|t| t.starts_with("Rent")).collect();
    assert_eq!(labels, ["Rent", "Rent (2)"], "the sheets' names, not the same name twice");
    // And in what changed.
    let mut now = settled(r);
    let figure = |c: CategoryId, amount: i64| Figure { of: Of::Category(c), count: 1, amount: money(amount) };
    now.last = Some(harvest_core::export::PastExport {
        answer: house::answer_id(5),
        year: 2025,
        number: 1,
        day: Some(date((2026, 2, 20))),
        workbook: [1; 32],
        packet: [2; 32],
        workbook_name: "a.xlsx".into(),
        packet_name: "a.zip".into(),
        only_sums: false,
        figures: vec![figure(rent(), 500), figure(category(9), 20)],
    });
    let p = the_plan(&now, &asked(2025));
    let lines = lines_of(&Grid::new(&p));
    assert!(lines.contains(&"Rent was $5.00 (1 line), is $10.00 (1)."), "{lines:?}");
    assert!(lines.contains(&"Rent (2) was $0.20 (1 line), is $0.10 (1)."), "{lines:?}");
}

#[test]
fn a_category_total_below_zero_keeps_its_minus_in_what_changed() {
    let mut r = base();
    r.pieces = vec![piece(1, business(&supplies()), -2_500)];
    let mut r = settled(r);
    r.last = Some(harvest_core::export::PastExport {
        answer: house::answer_id(5),
        year: 2025,
        number: 1,
        day: Some(date((2026, 2, 20))),
        workbook: [1; 32],
        packet: [2; 32],
        workbook_name: "a.xlsx".into(),
        packet_name: "a.zip".into(),
        only_sums: false,
        figures: vec![Figure { of: Of::Category(supplies()), count: 3, amount: money(1_000) }],
    });
    let first = the_plan(&r, &asked(2025));
    let lines = lines_of(&Grid::new(&first));
    assert!(lines.contains(&"Supplies was $10.00 (3 lines), is -$25.00 (1)."), "{lines:?}");
    // The same number of payments with another sum is said so; one of another year is a fault.
    r.last.as_mut().expect("an export").figures = vec![Figure { of: Of::Category(supplies()), count: 1, amount: money(-2_500) }, Figure { of: Of::Place(PlaceKind::Personal), count: 2, amount: money(5) }];
    r.pieces.push(piece(2, Place::Personal, 9));
    r.pieces.push(piece(3, Place::Personal, 1));
    let r = settled(r);
    let second = the_plan(&r, &asked(2025));
    let lines = lines_of(&Grid::new(&second));
    assert!(lines.contains(&"Personal: the same number of payments, but the sum is different."), "{lines:?}");
    let mut other = r.clone();
    other.last.as_mut().expect("an export").year = 2024;
    assert!(fault(&other, &asked(2025)), "an export of another year says nothing of this one");
}

#[test]
fn sheet_names_are_allowed_and_different() {
    let mut r = base();
    let long = "x".repeat(60);
    let names: Vec<String> = ["Start here", "papers", "Not sorted", "A/B: C?[D]*", "'Quoted'", "Supplies", "supplies", long.as_str(), "History"].map(str::to_owned).to_vec();
    r.categories = names.iter().enumerate().map(|(n, name)| (category(10 + n as u128), name.clone(), CategoryKind::Expense)).collect();
    r.pieces = r.categories.iter().enumerate().map(|(n, c)| piece(n as u64 + 1, business(&c.0), 100)).collect();
    r.pieces.push(piece(50, Place::NotFiled, 100));
    let paper = YearPaper {
        document: doc_id(1),
        number: Some(1),
        name: "a.pdf".into(),
        group: Group::Counted,
        what: "Statement".into(),
        media: "application/pdf".into(),
        left_out: None,
        account: Some(house::account(1)),
        first: None,
        last: None,
        payments: 0,
        personal_only: false,
    };
    r.papers = vec![paper];
    let p = the_plan(&settled(r), &asked(2025));
    let mut seen: Vec<String> = Vec::new();
    for s in &p.sheets {
        assert_eq!(xlsx::sheet_name(&s.name, &seen), s.name, "a name every program accepts, different from the others");
        seen.push(s.name.clone());
    }
    // The three that are always the same keep their names, and a category is the one that yields.
    let names: Vec<&str> = p.sheets.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names[0], "Start here");
    assert!(names.contains(&"Not sorted") && names.contains(&"Papers") && names.last() == Some(&"Papers"));
    assert_eq!(names.len(), 12);
    // A link to a sheet with an apostrophe or an ampersand in its name is one the writer can write.
    workbook(&p).expect("the writer takes every name");
}

// ---- the same twice, and through the writer ----

#[test]
fn the_same_rows_give_the_same_plan_and_the_writer_takes_it() {
    let s = story();
    let rows = books(&s.world).export_rows(2025).expect("rows");
    let a = the_plan(&rows, &asked(2025));
    let b = the_plan(&rows, &asked(2025));
    assert!(a == b, "a pure function of the rows, the layout and the day");
    assert_eq!(workbook(&a).expect("a workbook"), workbook(&b).expect("a workbook"));
    assert_eq!(a.made, NOW);
    assert_eq!(a.mark, asked(2025).mark);
    assert_eq!(a.open, open_items(&rows), "the screen and the sheet read one list");
    formulas_hold(&a);
    // The papers of the packet: the numbers they have, in order, each once, with the folder.
    let numbers: Vec<u32> = a.papers.iter().filter_map(|x| if let Entry::In(n) = x.entry { Some(n) } else { None }).collect();
    assert_eq!(numbers, (1..=u32::try_from(numbers.len()).expect("small")).collect::<Vec<_>>());
    // Another day, another file: the plan says what day it is.
    let later = Asked { today: date((2026, 4, 2)), ..asked(2025) };
    assert!(Grid::new(&the_plan(&rows, &later)).everything().iter().any(|t| t.starts_with("Made on Apr 2, 2026 with HARVEST")));
    // The exported year is of the asked, not of the rows' guess.
    assert!(fault(&rows, &asked(2024)));
    let _ = (s.rent, s.supplies);
}

#[test]
fn a_figure_of_a_place_is_kept_for_every_kind_there_is() {
    let p = the_plan(&mixed(), &asked(2025));
    let kinds: BTreeSet<PlaceKind> = p.figures.iter().filter_map(|f| if let Of::Place(k) = &f.of { Some(*k) } else { None }).collect();
    assert_eq!(kinds, PlaceKind::ALL.iter().map(|k| k.0).collect::<BTreeSet<_>>());
    let of = |k: PlaceKind| p.figures.iter().find(|f| f.of == Of::Place(k)).map(|f| (f.count, f.amount.cents()));
    assert_eq!(of(PlaceKind::Personal), Some((2, 750)));
    assert_eq!(of(PlaceKind::Held), Some((1, -3_100)));
    assert_eq!(of(PlaceKind::Waiting), Some((1, 1_200)));
    // A category is kept as the sheet shows it: money received is positive.
    assert_eq!(p.figures.iter().find(|f| f.of == Of::Category(rent())).map(|f| (f.count, f.amount.cents())), Some((2, 300_000)));
    // Every figure is one the records accept.
    let mut w = World::new();
    let stored = w.category("Rent", CategoryKind::Income);
    let figures = p.figures.iter().filter(|f| matches!(f.of, Of::Place(_)) || f.of == Of::Category(rent())).map(|f| match &f.of {
        Of::Category(_) => KeptFigure { category: Some(stored.clone()), place: None, count: f.count, amount: f.amount },
        Of::Place(k) => KeptFigure { category: None, place: Some(k.name().to_owned()), count: f.count, amount: f.amount },
    });
    let kept = ExportKept { figures: figures.collect(), ..kept_of(&p, 1) };
    w.answer(Decision::Export(kept));
    w.settle();
}

#[test]
fn the_quiet_words_of_the_debug_hold_counts_only() {
    let p = the_plan(&mixed(), &asked(2025));
    let shown = format!("{p:?}");
    assert!(!shown.contains("SHOP") && !shown.contains("Checking"), "{shown}");
}

// ---- the rest of a payment, the papers, and what a sheet looks like ----

fn year_paper(n: u8, number: Option<u32>, group: Group, name: &str, what: &str, payments: u32) -> YearPaper {
    YearPaper {
        document: doc_id(n),
        number,
        name: name.into(),
        group,
        what: what.into(),
        media: "text/csv".into(),
        left_out: None,
        account: None,
        first: None,
        last: None,
        payments,
        personal_only: false,
    }
}

/// The pieces of one payment, each in its place.
fn charge_of(n: u64, whole: i64, parts: &[(Place, i64)]) -> Vec<Piece> {
    parts.iter().map(|(place, cents)| Piece { whole: money(whole), ..piece(n, place.clone(), *cents) }).collect()
}

#[test]
fn the_rest_of_a_split_is_named() {
    // Each place a rest can go to has the words Start here has for it.
    for (place, words) in [
        (Place::Personal, "not for the business"),
        (Place::SetAside, "Not counted again"),
        (Place::OtherBooks, "Another company's"),
        (Place::NotFinal, "Not final yet"),
        (Place::Moved, "Moved between accounts"),
        (Place::Twin, "Rows on another list"),
        (Place::NotFiled, "Not sorted"),
        (Place::Held(Why::WhichSource), "Not sorted"),
        (Place::Waiting(house::account(2)), "Not sorted"),
    ] {
        let mut r = base();
        r.pieces = charge_of(1, 900, &[(business(&supplies()), 700), (place.clone(), 200)]);
        let p = the_plan(&settled(r), &asked(2025));
        let g = Grid::new(&p);
        let sheet = g.sheet("Supplies").expect("a sheet");
        assert_eq!(g.text(sheet, 3, 7), Some(format!("{words} 2.00").as_str()), "{place:?}");
        assert_eq!(g.text(sheet, 3, 9), Some("7.00 of 9.00"), "the piece, and the whole beside it, when it is not a round share");
    }
    // The shares that come out, in the fewest digits.
    for (piece, whole, share) in [(125, 1_000, "12.5% for the business"), (1_234, 10_000, "12.34% for the business"), (500, 1_000, "50% for the business"), (100, 300, "1.00 of 3.00")] {
        let mut r = base();
        r.pieces = charge_of(1, whole, &[(business(&supplies()), piece), (Place::Personal, whole - piece)]);
        let p = the_plan(&settled(r), &asked(2025));
        let g = Grid::new(&p);
        assert_eq!(g.text(g.sheet("Supplies").expect("a sheet"), 3, 9), Some(share));
    }
    // A payment split over two categories: each names the other and what is left.
    let mut r = base();
    r.pieces = charge_of(1, 1_000, &[(business(&supplies()), 500), (business(&fuel()), 300), (Place::Personal, 200)]);
    let p = the_plan(&settled(r), &asked(2025));
    let g = Grid::new(&p);
    assert_eq!(g.text(g.sheet("Supplies").expect("a sheet"), 3, 7), Some("Fuel 3.00; not for the business 2.00"));
    assert_eq!(g.text(g.sheet("Fuel").expect("a sheet"), 3, 9), Some("30% of the payment, on this sheet"));
}

/// A payment of which one piece is sorted and another is not: the piece that is sorted is a row of its
/// category, and that row shows the shop. What is not sorted of it stays a sum. (A fee that is taken
/// out of a transfer is the one way the ledger gives such a payment; the rows of A4 may show more.)
#[test]
fn a_split_with_a_piece_not_sorted_keeps_its_shop_on_the_category_row() {
    let mut r = base();
    let mut pieces = charge_of(1, 3_500, &[(business(&supplies()), 3_000), (Place::NotFiled, 500)]);
    for p in &mut pieces {
        p.shop = "TILE DEPOT NORTH".into();
    }
    r.pieces = pieces;
    let r = settled(r);
    let only = Asked { only_sums: true, ..asked(2025) };
    let p = the_plan(&r, &only);
    let g = Grid::new(&p);
    let sheet = g.sheet("Supplies").expect("a sheet");
    assert_eq!(g.text(sheet, 3, 1), Some("TILE DEPOT NORTH"), "that piece is sorted");
    assert_eq!(g.text(sheet, 3, 7), Some("Not sorted 5.00"), "what is not sorted of it is a sum");
    let unsorted = g.sheet("Not sorted").expect("a sheet");
    assert!((1..=g.rows(unsorted)).all(|row| (1..=9).all(|c| g.text(unsorted, row, c).is_none_or(|t| !t.contains("TILE")))), "none of it on Not sorted");
    assert_eq!(g.money(unsorted, 5, 2), Some(500));
    // Without the tick the other piece is a row there, with its shop.
    let g2 = the_plan(&r, &asked(2025));
    let g2 = Grid::new(&g2);
    assert_eq!(g2.text(g2.sheet("Not sorted").expect("a sheet"), 3, 2), Some("TILE DEPOT NORTH"));
}

#[test]
fn a_shop_and_why_it_is_open_stand_on_not_sorted_cut_and_in_words() {
    let mut r = base();
    let mut put_back = piece(2, Place::NotFiled, 200);
    put_back.sent_back = true;
    let mut shop = piece(1, Place::NotFiled, 100);
    shop.shop = "STORE 4417123456789".into();
    r.pieces = vec![shop, put_back, piece(3, Place::Held(Why::WhichPayment), -300), piece(4, Place::Waiting(house::account(2)), 400)];
    let p = the_plan(&settled(r), &asked(2025));
    let g = Grid::new(&p);
    let sheet = g.sheet("Not sorted").expect("a sheet");
    let rows: Vec<(Option<&str>, Option<&str>)> = (3..=6).map(|row| (g.text(sheet, row, 2), g.text(sheet, row, 6))).collect();
    // By day, then shop: the days follow the numbers.
    assert_eq!(
        rows,
        [
            (Some("STORE \u{2026}6789"), Some("Not sorted yet")),
            (Some("SHOP 2"), Some("Put back by the owner, to look at again")),
            (Some("SHOP 3"), Some("May be the same as another payment")),
            (Some("SHOP 4"), Some("Waiting for a statement of Card 8820")),
        ]
    );
    // Received is a positive number in its own column.
    assert_eq!((g.money(sheet, 5, 3), g.money(sheet, 5, 4)), (None, Some(300)));
}

#[test]
fn an_empty_list_is_named_and_a_list_nobody_read_is_not() {
    let mut r = base();
    let mut one = piece(1, business(&supplies()), 1_000);
    one.on = vec![(doc_id(1), Spot::Cell { row: 2, column: 1 })];
    r.pieces = vec![one];
    r.papers = vec![
        YearPaper { account: Some(house::account(1)), media: "application/pdf".into(), ..year_paper(1, Some(1), Group::Counted, "march.pdf", "Statement", 1) },
        year_paper(2, Some(2), Group::Empty, "may.csv", "No payments in it", 0),
        year_paper(3, Some(3), Group::NotRead, "scan-0007.jpg", "Not read by HARVEST", 0),
    ];
    let p = the_plan(&settled(r), &asked(2025));
    let g = Grid::new(&p);
    let sheet = g.sheet("Papers").expect("a sheet");
    assert_eq!((g.text(sheet, 5, 1), g.text(sheet, 5, 2), g.text(sheet, 5, 3)), (Some("P2"), Some("may.csv"), Some("List, no payments in it")));
    assert_eq!((g.text(sheet, 6, 1), g.text(sheet, 6, 2)), (Some("P3"), Some("Not read by HARVEST. The owner has its name.")));
    let empty = p.papers.iter().find(|x| x.name == "may.csv").expect("the list");
    assert_eq!(empty.folder, "Not read by HARVEST", "an empty list is filed with those nobody read, as 5.3 has it");
    assert!(empty.named_in_workbook && !p.papers.iter().find(|x| x.name == "scan-0007.jpg").expect("the file").named_in_workbook);
    let statement = p.papers.iter().find(|x| x.name == "march.pdf").expect("the statement");
    assert_eq!(statement.folder, "Statements/Checking 4417");
}

#[test]
fn a_cited_paper_that_is_not_in_the_packet_is_listed_and_says_why() {
    use harvest_core::export::LeftOut::*;
    for (why, words) in [
        (PastWorkbook, "Not in the packet: a workbook of an earlier year."),
        (OwnExport, "Not in the packet: an export of HARVEST."),
        (TakenOut, "Not in the packet: the owner took it out."),
        (Replaced, "Not in the packet: the owner replaced it with another file."),
    ] {
        let mut r = base();
        let mut one = piece(1, business(&supplies()), 1_000);
        one.on = vec![(doc_id(1), Spot::Cell { row: 2, column: 1 })];
        r.pieces = vec![one];
        // One that no row cites, and that never goes in, is not listed.
        r.papers = vec![YearPaper { left_out: Some(why), ..year_paper(1, Some(1), Group::NotRead, "old.xlsx", "x", 1) }, YearPaper { left_out: Some(why), ..year_paper(2, Some(2), Group::NotRead, "other.xlsx", "x", 0) }];
        let p = the_plan(&settled(r), &asked(2025));
        let g = Grid::new(&p);
        let sheet = g.sheet("Papers").expect("a sheet");
        assert_eq!((g.text(sheet, 4, 1), g.text(sheet, 4, 8)), (Some("P1"), Some(words)), "{why:?}");
        assert_eq!(g.text(sheet, 5, 1), None, "{why:?}: the one no row cites is not listed");
    }
}

#[test]
fn an_account_he_named_with_a_long_number_is_cut() {
    let mut r = base();
    r.accounts = vec![YearAccount { name: "Card 4417123456789".into(), ending: String::new(), ..account(1, "x", "") }];
    r.pieces = vec![piece(1, business(&supplies()), 1_000)];
    let p = the_plan(&settled(r), &asked(2025));
    let g = Grid::new(&p);
    assert_eq!(g.text(g.sheet("Supplies").expect("a sheet"), 3, 3), Some("Card \u{2026}6789"));
    assert!(g.everything().iter().all(|t| !t.contains("4417123456789")));
}

#[test]
fn an_honest_empty_year_gives_a_plan() {
    use harvest_core::file::{days::PaperDays, ledger::Input};
    // A year with a statement and no payment in it.
    let mut input = Input::default();
    input.papers.push(PaperDays { account: house::account(1), export: false, opening: None, first: date((2025, 1, 1)), last: date((2025, 12, 31)), balances: None });
    let l = Ledger::new(input, date(TODAY)).expect("a ledger");
    assert!(l.years().contains(&2025));
    let rows = rows_of(&l, 2025, CategoryKind::Expense);
    assert!(rows.pieces.is_empty());
    let p = the_plan(&rows, &asked(2025));
    assert_eq!(p.sheets.len(), 1);
}

/// What each sheet looks like (section 5 of the review of A5): the page, what stays in view, the
/// widths, what wraps, what is printed, and how each row looks.
#[test]
fn each_sheet_has_its_layout() {
    let s = story();
    let rows = books(&s.world).export_rows(2025).expect("rows");
    let p = the_plan(&rows, &asked(2025));
    let by = |name: &str| p.sheets.iter().find(|x| x.name == name).expect(name);
    let start = by("Start here");
    assert_eq!((start.landscape, start.headings, start.frozen_columns, start.print_columns), (false, 1, 0, 4));
    assert_eq!((start.widths.clone(), start.wrap.clone(), start.numbers.clone()), (vec![62, 10, 14, 14, 4], vec![1], vec![2, 3, 4]));
    assert_eq!((by("Not sorted").numbers.clone(), by("Papers").numbers.clone()), (vec![1, 3, 4], vec![7]));
    // A category with every optional column.
    let fuel = by("Fuel");
    assert_eq!((fuel.landscape, fuel.headings, fuel.frozen_columns, fuel.print_columns), (true, 2, 1, 13));
    assert_eq!(fuel.widths, [30, 12, 16, 13, 9, 13, 36, 13, 20, 22, 7, 10, 14, 4]);
    assert_eq!(fuel.numbers, [2, 4, 5, 6, 8], "the headings over figures stand to the right");
    assert_eq!(fuel.wrap, [3, 7, 9, 10, 13]);
    assert_eq!(fuel.looks, [(1, Look::Title), (2, Look::Head)]);
    // One with only the file that shows each payment first: the page prints all but the mark.
    let rent = by("Rent");
    assert_eq!(rent.widths, [30, 12, 16, 13, 9, 13, 36, 7, 10, 14, 4]);
    assert_eq!((rent.print_columns, rent.wrap.clone()), (10, vec![3, 7, 10]));
    let small = the_plan(&mixed(), &asked(2025));
    let plain = small.sheets.iter().find(|x| x.name == "Supplies").expect("a sheet");
    assert_eq!((plain.widths.clone(), plain.print_columns, plain.wrap.clone()), (vec![30, 12, 16, 13, 9, 13, 36, 7, 10, 4], 9, vec![3, 7]));
    let listed = by("Not sorted");
    assert_eq!((listed.landscape, listed.headings, listed.frozen_columns, listed.print_columns), (true, 2, 2, 8));
    assert_eq!((listed.widths.clone(), listed.wrap.clone()), (vec![12, 30, 13, 13, 18, 40, 7, 9, 4], vec![2, 6]));
    let papers = by("Papers");
    assert_eq!((papers.landscape, papers.headings, papers.frozen_columns, papers.print_columns), (true, 3, 1, 8));
    assert_eq!((papers.widths.clone(), papers.wrap.clone()), (vec![7, 34, 22, 18, 13, 13, 10, 34, 4], vec![2, 8]));
    assert_eq!(papers.looks, [(1, Look::Title), (3, Look::Head)]);
    let only = the_plan(&rows, &Asked { only_sums: true, ..asked(2025) });
    let sums = only.sheets.iter().find(|x| x.name == "Not sorted").expect("a sheet");
    assert_eq!((sums.landscape, sums.headings, sums.print_columns), (false, 1, 2));
    assert_eq!((sums.widths.clone(), sums.wrap.clone(), sums.looks.clone()), (vec![62, 14, 4], vec![1], vec![(1, Look::Title)]));
    assert_eq!(Mark::parse(Grid::new(&only).text(only.sheets.iter().position(|x| x.name == "Not sorted").expect("there"), 1, 3).expect("the mark")), Some(only.mark));
    // Every sheet is a plan the writer takes, and its names are in the footer.
    let bytes = workbook(&p).expect("a workbook");
    assert!(the_file(&bytes).contains(&p.mark.text()));
}

#[test]
fn rows_are_by_day_then_shop_then_id_whatever_order_they_come_in() {
    let mut r = base();
    let mut late = piece(26, business(&supplies()), 100);
    late.day = date((2025, 9, 1));
    let mut early = piece(28, business(&supplies()), 200);
    early.day = date((2025, 2, 1));
    let (mut b, mut a) = (piece(30, business(&supplies()), 300), piece(29, business(&supplies()), 400));
    (b.day, a.day, b.shop, a.shop) = (date((2025, 5, 5)), date((2025, 5, 5)), "B SHOP".into(), "A SHOP".into());
    r.pieces = vec![late, early, b, a];
    let p = the_plan(&settled(r), &asked(2025));
    let g = Grid::new(&p);
    let sheet = g.sheet("Supplies").expect("a sheet");
    let order: Vec<Option<i64>> = (3..=6).map(|row| g.money(sheet, row, 4)).collect();
    assert_eq!(order, [Some(200), Some(400), Some(300), Some(100)], "by day, and on one day by shop");
}
