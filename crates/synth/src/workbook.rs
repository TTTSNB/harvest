//! Invented yearly workbooks with their truth (`docs/specs/W2-workbooks.md` section 9). The truth is
//! written from the plan, never by reading the file, and the XML is written by hand so that the flaws
//! can be made. Every heading, name, shop, amount and layout here is invented.
//!
//! Money in a plan is in cents with money that leaves him positive; [`BookTrait::SignsTurned`] stores it
//! the other way round. Cells are counted from 1, as a spreadsheet numbers them.
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Cursor, Write},
};

use zip::{write::SimpleFileOptions, CompressionMethod, DateTime, System, ZipWriter};

use super::household::{household, Household, Meaning, Type, CARD_A, CARD_B, CHECKING, ENDINGS};
use super::table::{make_table, TablePlan, TableShape};
use super::{civil, days, SplitMix};

pub type Day = (i32, u8, u8);

/// Where a total stands: over or under its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Names {
    Left,
    Right,
}

/// What stands in the day cell of a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DayPlan {
    /// A number shown as a date.
    Real(Day),
    /// The words `2025-03-04`.
    Iso(Day),
    /// The words `3/4/25`.
    Short(Day),
    /// The words `03/04/2025`.
    Slashed(Day),
    Words(String),
    None,
}

/// The amount of a line of a sheet with a column for each category; `column` counts the categories
/// from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InColumn {
    One { column: usize, cents: i64 },
    /// Amounts in two categories.
    Two { columns: [usize; 2], cents: [i64; 2] },
    /// A formula that adds two cells.
    Added { column: usize, parts: [i64; 2] },
    /// A formula that points to another sheet.
    Linked { column: usize, cents: i64 },
}

/// The amount of a line of a sheet of one category: a price and how often, in hundredths. No times: the
/// cell is empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Times {
    pub price: i64,
    pub times: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowPlan<A> {
    pub name: Option<String>,
    pub day: DayPlan,
    pub paid_with: Option<String>,
    pub amount: A,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SummaryKind {
    /// Formulas that point to the totals of the other sheets.
    Links,
    /// Months side by side with a sum at the end of each row.
    AlongRows,
    /// The totals of the other sheets typed again.
    TypedCopy,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SheetKind {
    Columns {
        total: Place,
        names: Names,
        headings: Vec<String>,
        rows: Vec<RowPlan<InColumn>>,
        /// A number two rows below everything, in this category's column.
        outside: Option<(usize, i64)>,
    },
    /// `title` is the words of the first row; without one the sheet's name is the heading.
    Lines { total: Place, title: Option<String>, rows: Vec<RowPlan<Times>> },
    Summary(SummaryKind),
    /// Months side by side, names and amounts, no sums.
    Blocks { months: usize },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SheetPlan {
    pub name: String,
    pub hidden: bool,
    pub kind: SheetKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookTrait {
    SignsTurned,
    Dates1904,
    /// Formulas shared down a column and to the right along a row.
    SharedFormulas,
    /// A sum along the row of totals.
    GrandTotal,
    MergedTitles,
    /// Rows with a style and no content.
    StyledEmptyRows,
    /// Totals below their rows, and nothing under them: the headings are at the top only.
    HeadingsOnTop,
    /// Totals below their rows, with a note under each, and the headings at the top.
    NoteUnder,
    /// A sheet's title row also says what its total is: `Total:` and a number, apart from the title.
    TitleTotal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BookFlaw {
    CutFile,
    PartTwice,
    NoWorkbookPart,
    /// A part unpacks to more than it says.
    SizesLie,
    UnpacksTooLarge,
    TooManyCells,
    LongCell,
    /// Many sums over a long column.
    WideSums,
    /// One long shared formula over many cells.
    WideShared,
    /// Formulas that are too long together, though neither the shared ones nor the others alone are.
    ManyFormulas,
    /// A second sheet that reads the part of the first.
    SharedPart,
    Password,
    OldForm,
    /// An export of an account, saved as a workbook.
    ResavedExport,
    /// Only cells at A1 and at the last corner. No error.
    FarCorner,
    /// The first total is not what its rows add up to. No error.
    TotalWrong,
    /// Formulas without stored results. No error.
    NoResults,
    /// Error values in a day cell and beside the rows. No error.
    ErrorCells,
}

/// The year the file name carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameYear {
    Right,
    Wrong,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BookPlan {
    pub seed: u64,
    pub year: i32,
    pub name_year: NameYear,
    pub sheets: Vec<SheetPlan>,
    pub traits: Vec<BookTrait>,
    pub flaws: Vec<BookFlaw>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Past,
    Blank,
    Other,
    Old,
    Damaged,
    TooLarge,
    Resaved,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Columns,
    Lines,
    NoTotals,
    Summary,
    NoAmounts,
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    Payment,
    Several,
    Empty,
    Sum,
    Shared,
    Estimate,
    Refund,
}

/// A cell: the sheet, the column and the row, each from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct At {
    pub page: u32,
    pub left: u32,
    pub top: u32,
}

/// A row as the reader must give it. `times * cents` is what the sum counts, except that a shared bill
/// and an estimate have `times` 1 and the counted amount.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruthRow {
    pub at: At,
    pub name: Option<String>,
    pub day: Option<Day>,
    /// The day cell as words; a number shown as a date is written `2025-03-04`.
    pub day_text: Option<String>,
    pub paid_with: Vec<String>,
    pub heading: String,
    pub cents: i64,
    pub times: u32,
    pub sort: Sort,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruthTotal {
    pub at: At,
    pub heading: String,
    pub says: i64,
    pub adds: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruthSheet {
    pub number: u32,
    pub name: String,
    pub shape: Shape,
    pub rows: Vec<TruthRow>,
    pub totals: Vec<TruthTotal>,
    /// Numbers in a category column that no sum covers.
    pub outside: Vec<At>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MadeBook {
    pub bytes: Vec<u8>,
    /// The file name.
    pub name: String,
    pub outcome: Outcome,
    /// None where the file gives no book. Sheets a flaw adds are not listed.
    pub sheets: Vec<TruthSheet>,
    /// Every cell of the planned sheets with content: a number as stored, a date as `2025-03-04`.
    pub cells: Vec<(At, String)>,
}

#[derive(Debug, Clone)]
enum Value {
    Text(String),
    /// Hundredths.
    Number(i64),
    Day(Day),
    Error,
    /// A style and no content.
    Styled,
}

#[derive(Debug, Clone)]
enum Formula {
    None,
    Own(String),
    /// The first cell of a shared formula: its number, the cells it covers and its text.
    Anchor(u32, String, String),
    Derived(u32),
}

/// Cells by row and column.
type Grid = BTreeMap<(u32, u32), (Value, Formula)>;

fn put(grid: &mut Grid, row: u32, column: u32, value: Value) {
    grid.insert((row, column), (value, Formula::None));
}

fn text(grid: &mut Grid, row: u32, column: u32, words: &str) {
    put(grid, row, column, Value::Text(words.to_owned()));
}

fn letters(column: u32) -> String {
    let mut n = column;
    let mut out = Vec::new();
    while n > 0 {
        out.push(b'A' + ((n - 1) % 26) as u8);
        n = (n - 1) / 26;
    }
    out.iter().rev().map(|b| char::from(*b)).collect()
}

fn a1(row: u32, column: u32) -> String {
    format!("{}{row}", letters(column))
}

/// Hundredths as a number: `13.40`, `5`, `-0.50`.
fn number(n: i64) -> String {
    let sign = if n < 0 { "-" } else { "" };
    let (whole, part) = (n.unsigned_abs() / 100, n.unsigned_abs() % 100);
    if part == 0 {
        format!("{sign}{whole}")
    } else {
        format!("{sign}{whole}.{part:02}")
    }
}

fn iso((y, m, d): Day) -> String {
    format!("{y:04}-{m:02}-{d:02}")
}

/// The words and the day of a day cell.
fn day_of(plan: &DayPlan) -> (Option<String>, Option<Day>) {
    match plan {
        DayPlan::Real(d) | DayPlan::Iso(d) => (Some(iso(*d)), Some(*d)),
        DayPlan::Short(d) => (Some(format!("{}/{}/{:02}", d.1, d.2, d.0.rem_euclid(100))), Some(*d)),
        DayPlan::Slashed(d) => (Some(format!("{:02}/{:02}/{:04}", d.1, d.2, d.0)), Some(*d)),
        DayPlan::Words(w) => (Some(w.clone()), None),
        DayPlan::None => (None, None),
    }
}

fn put_day(grid: &mut Grid, row: u32, column: u32, plan: &DayPlan) {
    match (plan, day_of(plan).0) {
        (DayPlan::Real(d), _) => put(grid, row, column, Value::Day(*d)),
        (_, Some(words)) => text(grid, row, column, &words),
        (_, None) => {}
    }
}

/// The runs of 4 to 6 digits.
fn endings(words: Option<&str>) -> Vec<String> {
    let runs = words.unwrap_or_default().split(|c: char| !c.is_ascii_digit());
    runs.filter(|r| (4..=6).contains(&r.len())).map(str::to_owned).collect()
}

/// A column of names tells whom only if it holds three different ones.
fn tells_whom<A>(rows: &[RowPlan<A>]) -> bool {
    rows.iter().filter_map(|r| r.name.as_ref()).collect::<BTreeSet<_>>().len() >= 3
}

struct Flags {
    turned: bool,
    shared: bool,
    grand: bool,
    merged: bool,
    styled: bool,
    top_only: bool,
    note: bool,
    title_total: bool,
    no_results: bool,
    errors: bool,
}

impl Flags {
    fn stored(&self, cents: i64) -> i64 {
        if self.turned {
            -cents
        } else {
            cents
        }
    }
}

/// One sheet drawn, and what is true of it before the sheets are compared with each other.
struct Drawn {
    grid: Grid,
    /// Cells merged into one.
    merged: Option<String>,
    rows: Vec<TruthRow>,
    totals: Vec<TruthTotal>,
    outside: Vec<At>,
    headings: Vec<String>,
}

impl Drawn {
    fn new() -> Drawn {
        let (grid, merged, rows, totals) = (Grid::new(), None, Vec::new(), Vec::new());
        Drawn { grid, merged, rows, totals, outside: Vec::new(), headings: Vec::new() }
    }

    fn title(&mut self, flags: &Flags, words: &str) {
        text(&mut self.grid, 1, 1, words);
        self.merged = flags.merged.then(|| "A1:D1".to_owned());
    }

    /// Error values where they change one day and nothing else; rows that hold a style and no content.
    fn extras(&mut self, flags: &Flags, first: u32, day_column: u32) {
        if flags.errors {
            put(&mut self.grid, first, day_column, Value::Error);
            put(&mut self.grid, first, 40, Value::Error);
            if let Some(row) = self.rows.iter_mut().find(|r| r.at.top == first) {
                (row.day, row.day_text) = (None, None);
            }
        }
        if flags.styled {
            let last = self.grid.keys().map(|k| k.0).max().unwrap_or(0);
            for row in last + 2..last + 8 {
                for column in 1..4 {
                    put(&mut self.grid, row, column, Value::Styled);
                }
            }
        }
    }
}

/// A row is refunded money if it goes against the sign of all its sheet's amounts together.
fn mark_refunds(rows: &mut [TruthRow], together: i64) {
    for r in rows.iter_mut().filter(|r| r.sort == Sort::Payment) {
        if r.cents.signum() == -together.signum() {
            r.sort = Sort::Refund;
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn columns_sheet(
    flags: &Flags,
    page: u32,
    year: i32,
    total: Place,
    names: Names,
    headings: &[String],
    rows: &[RowPlan<InColumn>],
    outside: Option<(usize, i64)>,
    linked_to: &str,
) -> Drawn {
    let mut out = Drawn::new();
    out.headings = headings.to_vec();
    let count = headings.len() as u32;
    let first_category = if names == Names::Left { 4 } else { 2 };
    let category = |column: usize| first_category + column as u32;
    // Left: day, name, paid with, categories. Right: day, categories, grand total, name, paid with.
    let (name_column, paid_column) = match names {
        Names::Left => (2, 3),
        Names::Right => (first_category + count + 1, first_category + count + 2),
    };
    out.title(flags, &format!("Costs of {year}"));
    text(&mut out.grid, 3, 1, "Day");
    text(&mut out.grid, 3, name_column, "Paid to");
    text(&mut out.grid, 3, paid_column, "With");
    for (i, heading) in headings.iter().enumerate() {
        text(&mut out.grid, 3, category(i), heading);
    }
    let first = if total == Place::Above { 5 } else { 4 };
    let length = rows.len().max(1) as u32;
    let last = first + length - 1;
    let total_row = if total == Place::Above { 4 } else { last + 1 };
    let named = tells_whom(rows);
    let mut adds = vec![0i64; headings.len()];
    let mut helper = 1;
    for (i, r) in rows.iter().enumerate() {
        let row = first + i as u32;
        put_day(&mut out.grid, row, 1, &r.day);
        if let Some(name) = &r.name {
            text(&mut out.grid, row, name_column, name);
        }
        if let Some(with) = &r.paid_with {
            text(&mut out.grid, row, paid_column, with);
        }
        // The column, the amount, the sort it has whatever the sheet, and whether it has a value.
        let (column, cents, sort) = match r.amount {
            InColumn::One { column, cents } => {
                put(&mut out.grid, row, category(column), Value::Number(flags.stored(cents)));
                adds[column] += cents;
                (column, cents, if cents == 0 { Sort::Empty } else { Sort::Payment })
            }
            InColumn::Two { columns, cents } => {
                for (column, cents) in columns.into_iter().zip(cents) {
                    put(&mut out.grid, row, category(column), Value::Number(flags.stored(cents)));
                    adds[column] += cents;
                }
                let left = usize::from(columns[1] < columns[0]);
                (columns[left], cents[left], Sort::Several)
            }
            InColumn::Added { column, parts } => {
                // The two parts stand one over the other, far to the right.
                for (n, part) in parts.into_iter().enumerate() {
                    put(&mut out.grid, helper + n as u32, 30, Value::Number(flags.stored(part)));
                }
                let sum = parts[0] + parts[1];
                let formula = Formula::Own(format!("{}+{}", a1(helper, 30), a1(helper + 1, 30)));
                out.grid.insert((row, category(column)), (Value::Number(flags.stored(sum)), formula));
                helper += 2;
                adds[column] += if flags.no_results { 0 } else { sum };
                (column, sum, Sort::Sum)
            }
            InColumn::Linked { column, cents } => {
                let formula = Formula::Own(format!("'{linked_to}'!B2"));
                out.grid.insert((row, category(column)), (Value::Number(flags.stored(cents)), formula));
                adds[column] += if flags.no_results { 0 } else { cents };
                (column, cents, Sort::Sum)
            }
        };
        let (day_text, day) = day_of(&r.day);
        out.rows.push(TruthRow {
            at: At { page, left: category(column), top: row },
            name: r.name.clone().filter(|_| named),
            day,
            day_text,
            paid_with: endings(r.paid_with.as_deref()),
            heading: headings[column].clone(),
            cents,
            times: 1,
            sort,
        });
    }
    mark_refunds(&mut out.rows, adds.iter().sum());

    let range = |column: u32| format!("SUM({}:{})", a1(first, column), a1(last, column));
    for (i, heading) in headings.iter().enumerate() {
        let column = category(i);
        let formula = match (flags.shared, i) {
            (false, _) => Formula::Own(range(column)),
            (true, 0) => {
                let covered = format!("{}:{}", a1(total_row, column), a1(total_row, category(headings.len() - 1)));
                Formula::Anchor(0, covered, range(column))
            }
            (true, _) => Formula::Derived(0),
        };
        out.grid.insert((total_row, column), (Value::Number(flags.stored(adds[i])), formula));
        if total == Place::Below && !flags.top_only {
            text(&mut out.grid, total_row + 1, column, if flags.note { "checked" } else { heading });
        }
        let at = At { page, left: column, top: total_row };
        out.totals.push(TruthTotal { at, heading: heading.clone(), says: adds[i], adds: adds[i] });
    }
    if flags.grand {
        let along = format!("SUM({}:{})", a1(total_row, first_category), a1(total_row, category(headings.len() - 1)));
        let all = Value::Number(flags.stored(adds.iter().sum()));
        out.grid.insert((total_row, first_category + count), (all, Formula::Own(along)));
    }
    if let Some((column, cents)) = outside {
        let row = last + 4;
        put(&mut out.grid, row, category(column), Value::Number(flags.stored(cents)));
        out.outside.push(At { page, left: category(column), top: row });
    }
    out.extras(flags, first, 1);
    out
}

/// What a price times how often gives, to the cent.
fn product(t: Times) -> i64 {
    (t.price * t.times + 50 * (t.price * t.times).signum()) / 100
}

fn lines_sheet(
    flags: &Flags,
    page: u32,
    total: Place,
    title: Option<&String>,
    heading: &str,
    rows: &[RowPlan<Times>],
) -> Drawn {
    let mut out = Drawn::new();
    if let Some(words) = title {
        out.title(flags, words);
    }
    for (column, words) in ["What", "When", "Price", "Times", "Total", "With"].into_iter().enumerate() {
        text(&mut out.grid, 2, column as u32 + 1, words);
    }
    let first = if total == Place::Above { 4 } else { 3 };
    let length = rows.len().max(1) as u32;
    let last = first + length - 1;
    let total_row = if total == Place::Above { 3 } else { last + 1 };
    let named = tells_whom(rows);
    let mut carried: Option<String> = None;
    let mut adds = 0;
    for (i, r) in rows.iter().enumerate() {
        let row = first + i as u32;
        put_day(&mut out.grid, row, 2, &r.day);
        if let Some(name) = &r.name {
            text(&mut out.grid, row, 1, name);
            carried = Some(name.clone());
        }
        if let Some(with) = &r.paid_with {
            text(&mut out.grid, row, 6, with);
        }
        let Times { price, times } = r.amount;
        put(&mut out.grid, row, 3, Value::Number(flags.stored(price)));
        if times != 0 {
            put(&mut out.grid, row, 4, Value::Number(times));
        }
        let counted = product(r.amount);
        let own = format!("{}*{}", a1(row, 3), a1(row, 4));
        let formula = match (flags.shared, i) {
            (false, _) => Formula::Own(own),
            (true, 0) => Formula::Anchor(0, format!("{}:{}", a1(first, 5), a1(last, 5)), own),
            (true, _) => Formula::Derived(0),
        };
        out.grid.insert((row, 5), (Value::Number(flags.stored(counted)), formula));
        adds += counted;
        let whole = times % 100 == 0;
        let (cents, times, sort) = match times {
            _ if counted == 0 => (0, 1, Sort::Empty),
            1..100 => (counted, 1, Sort::Shared),
            _ if !whole => (counted, 1, Sort::Estimate),
            _ => (price, (times / 100) as u32, Sort::Payment),
        };
        let (day_text, day) = day_of(&r.day);
        out.rows.push(TruthRow {
            at: At { page, left: 5, top: row },
            name: carried.clone().filter(|_| named),
            day,
            day_text,
            paid_with: endings(r.paid_with.as_deref()),
            heading: heading.to_owned(),
            cents,
            times,
            sort,
        });
    }
    mark_refunds(&mut out.rows, adds);
    let sum = Formula::Own(format!("SUM({}:{})", a1(first, 5), a1(last, 5)));
    out.grid.insert((total_row, 5), (Value::Number(flags.stored(adds)), sum));
    text(&mut out.grid, total_row, 1, "All");
    if flags.title_total && title.is_some() {
        text(&mut out.grid, 1, 7, "Total:");
        put(&mut out.grid, 1, 8, Value::Number(flags.stored(adds)));
    }
    let at = At { page, left: 5, top: total_row };
    out.totals.push(TruthTotal { at, heading: heading.to_owned(), says: adds, adds });
    out.extras(flags, first, 2);
    out
}

const MONTH_NAMES: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// `others`: each total of the other sheets, as the sheet's name, the cell and the value.
fn summary_sheet(flags: &Flags, kind: SummaryKind, others: &[(String, String, i64)], rng: &mut SplitMix) -> Drawn {
    let mut out = Drawn::new();
    out.title(flags, "Overview");
    match kind {
        SummaryKind::Links => {
            for (i, (sheet, cell, value)) in others.iter().enumerate() {
                let row = i as u32 + 3;
                text(&mut out.grid, row, 1, sheet);
                let link = Formula::Own(format!("'{sheet}'!{cell}"));
                out.grid.insert((row, 2), (Value::Number(flags.stored(*value)), link));
            }
        }
        SummaryKind::TypedCopy => {
            for (i, (sheet, _, value)) in others.iter().enumerate() {
                let row = i as u32 + 3;
                text(&mut out.grid, row, 1, sheet);
                put(&mut out.grid, row, 2, Value::Number(flags.stored(*value)));
            }
            let last = others.len().max(1) as u32 + 2;
            let all = Value::Number(flags.stored(others.iter().map(|o| o.2).sum()));
            out.grid.insert((last + 1, 2), (all, Formula::Own(format!("SUM(B3:B{last})"))));
        }
        SummaryKind::AlongRows => {
            for (i, month) in MONTH_NAMES.iter().enumerate() {
                text(&mut out.grid, 2, i as u32 + 2, month);
            }
            for (i, words) in ["Money in", "Money out", "Kept"].into_iter().enumerate() {
                let row = i as u32 + 3;
                text(&mut out.grid, row, 1, words);
                let mut all = 0;
                for column in 2..14 {
                    let cents = 10_000 + rng.below(90_000) as i64;
                    all += cents;
                    put(&mut out.grid, row, column, Value::Number(flags.stored(cents)));
                }
                let along = Formula::Own(format!("SUM(B{row}:M{row})"));
                out.grid.insert((row, 14), (Value::Number(flags.stored(all)), along));
            }
        }
    }
    out
}

fn blocks_sheet(flags: &Flags, months: usize, rng: &mut SplitMix) -> Drawn {
    let mut out = Drawn::new();
    out.title(flags, "By month");
    for month in 0..months {
        let column = month as u32 * 3 + 1;
        text(&mut out.grid, 2, column, MONTH_NAMES[month % 12]);
        for row in 3..8 {
            text(&mut out.grid, row, column, OWN_WORDS[rng.below(OWN_WORDS.len() as u64) as usize]);
            put(&mut out.grid, row, column + 1, Value::Number(flags.stored(100 + rng.below(50_000) as i64)));
        }
    }
    out
}

fn escaped(words: &str) -> String {
    words.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const RELATIONS: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const PACKAGE: &str = "http://schemas.openxmlformats.org/package/2006";
const KIND: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";
const XML: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// The number a day is stored as.
fn serial(day: Day, d1904: bool) -> i64 {
    days(day) - days(if d1904 { (1904, 1, 1) } else { (1899, 12, 30) })
}

fn cell_xml(at: &str, value: &Value, formula: &Formula, d1904: bool, no_results: bool) -> String {
    let f = match formula {
        Formula::None => String::new(),
        Formula::Own(words) => format!("<f>{}</f>", escaped(words)),
        Formula::Anchor(si, covered, words) => {
            format!("<f t=\"shared\" ref=\"{covered}\" si=\"{si}\">{}</f>", escaped(words))
        }
        Formula::Derived(si) => format!("<f t=\"shared\" si=\"{si}\"/>"),
    };
    let dropped = no_results && !f.is_empty();
    match value {
        _ if dropped => format!("<c r=\"{at}\">{f}</c>"),
        Value::Text(words) => {
            format!("<c r=\"{at}\" t=\"inlineStr\"><is><t xml:space=\"preserve\">{}</t></is></c>", escaped(words))
        }
        Value::Number(n) => format!("<c r=\"{at}\">{f}<v>{}</v></c>", number(*n)),
        Value::Day(day) => format!("<c r=\"{at}\" s=\"1\"><v>{}</v></c>", serial(*day, d1904)),
        Value::Error => format!("<c r=\"{at}\" t=\"e\"><v>#REF!</v></c>"),
        Value::Styled => format!("<c r=\"{at}\" s=\"2\"/>"),
    }
}

fn sheet_xml(grid: &Grid, merged: Option<&str>, d1904: bool, no_results: bool) -> String {
    let mut out = format!("{XML}<worksheet xmlns=\"{MAIN}\"><sheetData>");
    let mut open = 0;
    for (&(row, column), (value, formula)) in grid {
        if row != open {
            if open != 0 {
                out += "</row>";
            }
            out += &format!("<row r=\"{row}\">");
            open = row;
        }
        out += &cell_xml(&a1(row, column), value, formula, d1904, no_results);
    }
    if open != 0 {
        out += "</row>";
    }
    out += "</sheetData>";
    if let Some(cells) = merged {
        out += &format!("<mergeCells count=\"1\"><mergeCell ref=\"{cells}\"/></mergeCells>");
    }
    out + "</worksheet>"
}

/// The sheet of a flaw that only adds cells.
fn flaw_sheet(flaw: BookFlaw) -> Option<(&'static str, String)> {
    let mut rows = String::new();
    let name = match flaw {
        BookFlaw::TooManyCells => {
            // 300,001 cells with content.
            let full = format!("<row>{}</row>", "<c><v>1</v></c>".repeat(100));
            rows = full.repeat(3_000) + "<row><c><v>1</v></c></row>";
            "Many"
        }
        BookFlaw::LongCell => {
            rows = format!("<row><c t=\"inlineStr\"><is><t>{}</t></is></c></row>", "a".repeat(32_768));
            "Long"
        }
        BookFlaw::WideSums => {
            // 600 sums of 10,000 cells: 6,000,000 cells added.
            for row in 1..=10_000 {
                let sum = if row <= 600 { "<c><f>SUM(A1:A10000)</f><v>10000</v></c>" } else { "" };
                rows += &format!("<row r=\"{row}\"><c><v>1</v></c>{sum}</row>");
            }
            "Wide"
        }
        BookFlaw::ManyFormulas => {
            // A shared text of 8,000 characters on 6,125 cells, 49,000,000, and 200 formulas of
            // 8,000 characters, 1,600,000.
            let text = escaped(&format!("LEN(\"{}\")+A1", "a".repeat(7_990)));
            for row in 1..=6_125 {
                let formula = if row == 1 {
                    format!("<f t=\"shared\" ref=\"B1:B6125\" si=\"0\">{text}</f>")
                } else {
                    "<f t=\"shared\" si=\"0\"/>".to_owned()
                };
                let own = if row <= 200 { format!("<c><f>{text}</f><v>1</v></c>") } else { String::new() };
                rows += &format!("<row r=\"{row}\"><c><v>1</v></c><c>{formula}<v>1</v></c>{own}</row>");
            }
            "Formulas"
        }
        BookFlaw::WideShared => {
            // A text of 8,000 characters written out for 7,000 cells: 56,000,000 characters. The
            // long part stands between quotes, so that writing it out is quick.
            let text = format!("LEN(\"{}\")+A1", "a".repeat(7_990));
            for row in 1..=7_000 {
                let formula = if row == 1 {
                    format!("<f t=\"shared\" ref=\"B1:B7000\" si=\"0\">{}</f>", escaped(&text))
                } else {
                    "<f t=\"shared\" si=\"0\"/>".to_owned()
                };
                rows += &format!("<row r=\"{row}\"><c><v>1</v></c><c>{formula}<v>1</v></c></row>");
            }
            "Shared"
        }
        _ => return None,
    };
    Some((name, format!("{XML}<worksheet xmlns=\"{MAIN}\"><sheetData>{rows}</sheetData></worksheet>")))
}

struct Part {
    name: String,
    data: Vec<u8>,
    deflated: bool,
}

struct SheetXml {
    name: String,
    hidden: bool,
    xml: String,
}

fn parts(sheets: Vec<SheetXml>, d1904: bool) -> Vec<Part> {
    let part = |name: &str, body: String| Part { name: name.to_owned(), data: body.into_bytes(), deflated: false };
    let mut types = format!(
        "{XML}<Types xmlns=\"{PACKAGE}/content-types\">\
         <Default Extension=\"rels\" ContentType=\"application/vnd.openxmlformats-package.relationships+xml\"/>\
         <Default Extension=\"xml\" ContentType=\"application/xml\"/>\
         <Default Extension=\"bin\" ContentType=\"application/octet-stream\"/>\
         <Override PartName=\"/xl/workbook.xml\" ContentType=\"{KIND}.sheet.main+xml\"/>\
         <Override PartName=\"/xl/styles.xml\" ContentType=\"{KIND}.styles+xml\"/>"
    );
    let mut listed = String::new();
    let mut relations = String::new();
    let mut out = Vec::new();
    for (i, sheet) in sheets.iter().enumerate() {
        let n = i + 1;
        types += &format!("<Override PartName=\"/xl/worksheets/sheet{n}.xml\" ContentType=\"{KIND}.worksheet+xml\"/>");
        let state = if sheet.hidden { " state=\"hidden\"" } else { "" };
        listed += &format!("<sheet name=\"{}\" sheetId=\"{n}\"{state} r:id=\"rId{n}\"/>", escaped(&sheet.name));
        relations += &format!(
            "<Relationship Id=\"rId{n}\" Type=\"{RELATIONS}/worksheet\" Target=\"worksheets/sheet{n}.xml\"/>"
        );
    }
    types += "</Types>";
    relations += &format!("<Relationship Id=\"rIdS\" Type=\"{RELATIONS}/styles\" Target=\"styles.xml\"/>");
    let date1904 = if d1904 { "<workbookPr date1904=\"1\"/>" } else { "" };
    out.push(part("[Content_Types].xml", types));
    out.push(part(
        "_rels/.rels",
        format!(
            "{XML}<Relationships xmlns=\"{PACKAGE}/relationships\"><Relationship Id=\"rId1\" \
             Type=\"{RELATIONS}/officeDocument\" Target=\"xl/workbook.xml\"/></Relationships>"
        ),
    ));
    out.push(part(
        "xl/workbook.xml",
        format!("{XML}<workbook xmlns=\"{MAIN}\" xmlns:r=\"{RELATIONS}\">{date1904}<sheets>{listed}</sheets></workbook>"),
    ));
    out.push(part(
        "xl/_rels/workbook.xml.rels",
        format!("{XML}<Relationships xmlns=\"{PACKAGE}/relationships\">{relations}</Relationships>"),
    ));
    // Style 1 is a date; style 2 is bold, for cells without content.
    out.push(part(
        "xl/styles.xml",
        format!(
            "{XML}<styleSheet xmlns=\"{MAIN}\"><fonts count=\"2\"><font/><font><b/></font></fonts>\
             <fills count=\"2\"><fill><patternFill patternType=\"none\"/></fill>\
             <fill><patternFill patternType=\"gray125\"/></fill></fills>\
             <borders count=\"1\"><border/></borders><cellStyleXfs count=\"1\"><xf/></cellStyleXfs>\
             <cellXfs count=\"3\"><xf/><xf numFmtId=\"14\" applyNumberFormat=\"1\"/>\
             <xf fontId=\"1\" applyFont=\"1\"/></cellXfs></styleSheet>"
        ),
    ));
    for (i, sheet) in sheets.into_iter().enumerate() {
        let deflated = sheet.xml.len() > 100_000;
        let name = format!("xl/worksheets/sheet{}.xml", i + 1);
        out.push(Part { name, data: sheet.xml.into_bytes(), deflated });
    }
    out
}

/// The same bytes on every system: no time, and one system named as the maker.
fn container(parts: &[Part]) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for part in parts {
        let method = if part.deflated { CompressionMethod::Deflated } else { CompressionMethod::Stored };
        let options = SimpleFileOptions::default()
            .compression_method(method)
            .last_modified_time(DateTime::DEFAULT)
            .unix_permissions(0o644)
            .system(System::Dos);
        zip.start_file(part.name.as_str(), options).expect("a part of a new name");
        zip.write_all(&part.data).expect("memory takes it");
    }
    zip.finish().expect("memory takes it").into_inner()
}

/// Where `what` begins in `bytes`, each time.
fn found(bytes: &[u8], what: &[u8]) -> Vec<usize> {
    bytes.windows(what.len()).enumerate().filter(|(_, w)| *w == what).map(|(i, _)| i).collect()
}

/// Writes `size` as what the part `name` unpacks to, in its own header and in the list of parts.
fn declare_size(bytes: &mut [u8], name: &str, size: u32) {
    for at in found(bytes, name.as_bytes()) {
        // The signature, how far before the name it stands, and where the size is from there.
        for (signature, before, field) in [(b"PK\x03\x04", 30, 22), (b"PK\x01\x02", 46, 24)] {
            if at >= before && &bytes[at - before..at - before + 4] == signature {
                let from = at - before + field;
                bytes[from..from + 4].copy_from_slice(&size.to_le_bytes());
            }
        }
    }
}

const PADDING: &str = "xl/media/padding.bin";
/// One byte more than the reader unpacks.
const TOO_MUCH: usize = 50_000_001;

/// An old Office file and one with a password begin alike.
fn compound(stream: &str) -> Vec<u8> {
    let mut out = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    out.resize(512, 0);
    out.extend(stream.encode_utf16().flat_map(u16::to_le_bytes));
    out.resize(1_536, 0);
    out
}

/// A bank's list, as a spreadsheet would save it again.
fn resaved(seed: u64) -> Vec<u8> {
    let plan = TablePlan { shape: TableShape::BankList, seed, lines: 6, traits: vec![], flaws: vec![] };
    let mut grid = Grid::new();
    for (r, row) in make_table(&plan).truth.cells.iter().enumerate() {
        for (c, words) in row.iter().enumerate() {
            text(&mut grid, r as u32 + 1, c as u32 + 1, words);
        }
    }
    let xml = sheet_xml(&grid, None, false, false);
    container(&parts(vec![SheetXml { name: "Sheet1".into(), hidden: false, xml }], false))
}

/// The heading of each sheet of one category.
fn headings_of(sheets: &[SheetPlan]) -> Vec<String> {
    let title = |s: &SheetPlan| match &s.kind {
        SheetKind::Lines { title: Some(t), .. } => Some(t.to_lowercase()),
        _ => None,
    };
    sheets
        .iter()
        .map(|s| match &s.kind {
            SheetKind::Lines { title: Some(t), .. } if sheets.iter().filter(|o| !o.hidden && title(o) == title(s)).count() == 1 => {
                t.clone()
            }
            _ => s.name.clone(),
        })
        .collect()
}

fn draw(plan: &BookPlan, flags: &Flags) -> Vec<Drawn> {
    let mut rng = SplitMix(plan.seed);
    let headings = headings_of(&plan.sheets);
    let mut sheets: Vec<Option<Drawn>> = plan
        .sheets
        .iter()
        .enumerate()
        .map(|(i, sheet)| {
            let page = i as u32 + 1;
            let other = plan.sheets.iter().find(|s| s.name != sheet.name).map_or("Rates", |s| &s.name);
            match &sheet.kind {
                SheetKind::Columns { total, names, headings, rows, outside } => Some(columns_sheet(
                    flags, page, plan.year, *total, *names, headings, rows, *outside, other,
                )),
                SheetKind::Lines { total, title, rows } => {
                    Some(lines_sheet(flags, page, *total, title.as_ref(), &headings[i], rows))
                }
                SheetKind::Blocks { months } => Some(blocks_sheet(flags, *months, &mut rng)),
                SheetKind::Summary(_) => None,
            }
        })
        .collect();
    if plan.flaws.contains(&BookFlaw::TotalWrong) {
        let first = sheets
            .iter_mut()
            .zip(&plan.sheets)
            .filter(|(_, s)| !s.hidden)
            .filter_map(|(d, _)| d.as_mut())
            .find(|d| d.totals.iter().any(|t| t.says != 0));
        if let Some(drawn) = first {
            let total = drawn.totals.iter_mut().find(|t| t.says != 0).expect("found by it");
            total.says += 100;
            let cell = drawn.grid.get_mut(&(total.at.top, total.at.left)).expect("the total is drawn");
            cell.0 = Value::Number(flags.stored(total.says));
        }
    }
    let others: Vec<(String, String, i64)> = sheets
        .iter()
        .zip(&plan.sheets)
        .filter(|(_, s)| !s.hidden)
        .filter_map(|(d, s)| Some((d.as_ref()?, s)))
        .flat_map(|(d, s)| {
            let each = d.totals.iter().filter(|t| t.says != 0);
            each.map(|t| (s.name.clone(), a1(t.at.top, t.at.left), t.says))
        })
        .collect();
    for (drawn, sheet) in sheets.iter_mut().zip(&plan.sheets) {
        if let SheetKind::Summary(kind) = sheet.kind {
            *drawn = Some(summary_sheet(flags, kind, &others, &mut rng));
        }
    }
    sheets.into_iter().map(|d| d.expect("every sheet is drawn")).collect()
}

/// The sums of a sheet that are not zero, and how many of them fit.
fn fitting(totals: &[TruthTotal], no_results: bool) -> (usize, usize) {
    let fits = |t: &&TruthTotal| !no_results && t.says == t.adds;
    let nonzero = totals.iter().filter(|t| t.says != 0);
    (nonzero.clone().count(), nonzero.filter(fits).count())
}

/// What each sheet is, which needs the others: one sheet of columns vouches for those like it.
fn shapes(plan: &BookPlan, drawn: &[Drawn], no_results: bool) -> Vec<Shape> {
    let strong = |d: &Drawn| {
        let (nonzero, fit) = fitting(&d.totals, no_results);
        d.headings.len() >= 5 && fit >= 3 && 2 * fit >= nonzero
    };
    let vouched: Vec<&Vec<String>> = drawn
        .iter()
        .zip(&plan.sheets)
        .filter(|(d, s)| !s.hidden && strong(d))
        .map(|(d, _)| &d.headings)
        .collect();
    let empty = |d: &Drawn| d.rows.iter().all(|r| r.sort == Sort::Empty);
    let others_total = drawn.iter().zip(&plan.sheets).any(|(d, s)| !s.hidden && d.totals.iter().any(|t| t.says != 0));
    drawn
        .iter()
        .zip(&plan.sheets)
        .map(|(d, s)| match &s.kind {
            _ if s.hidden => Shape::Hidden,
            SheetKind::Summary(SummaryKind::TypedCopy) if no_results || !others_total => Shape::NoTotals,
            SheetKind::Summary(_) => Shape::Summary,
            SheetKind::Blocks { .. } => Shape::NoTotals,
            SheetKind::Columns { .. } => {
                let (nonzero, fit) = fitting(&d.totals, no_results);
                let like = vouched.contains(&&d.headings) && fit >= 1 && fit == nonzero;
                match () {
                    () if empty(d) => Shape::NoAmounts,
                    () if strong(d) || like => Shape::Columns,
                    () => Shape::NoTotals,
                }
            }
            // A product without its result is an empty amount.
            SheetKind::Lines { .. } if d.rows.len() < 3 => Shape::NoTotals,
            SheetKind::Lines { .. } if no_results || empty(d) => Shape::NoAmounts,
            SheetKind::Lines { .. } => Shape::Lines,
        })
        .collect()
}

fn outcome_of(sheets: &[TruthSheet]) -> Outcome {
    let count = |shape| sheets.iter().filter(|s| s.shape == shape).count();
    match () {
        () if count(Shape::Columns) >= 1 || count(Shape::Lines) >= 2 => Outcome::Past,
        () if count(Shape::NoAmounts) >= 1 => Outcome::Blank,
        () => Outcome::Other,
    }
}

fn file_name(plan: &BookPlan) -> String {
    match plan.name_year {
        NameYear::Right => format!("costs-{}.xlsx", plan.year),
        NameYear::Wrong => format!("costs-{}.xlsx", plan.year - 3),
        NameYear::None => "costs-old.xlsx".to_owned(),
    }
}

/// The text of each cell with content.
fn contents(page: u32, grid: &Grid, no_results: bool) -> impl Iterator<Item = (At, String)> + '_ {
    grid.iter().filter_map(move |(&(top, left), (value, formula))| {
        if no_results && !matches!(formula, Formula::None) {
            return None;
        }
        let words = match value {
            Value::Text(words) => words.clone(),
            Value::Number(n) => number(*n),
            Value::Day(day) => iso(*day),
            Value::Error | Value::Styled => return None,
        };
        Some((At { page, left, top }, words))
    })
}

/// A book of two cells at opposite corners.
fn far_corner(name: String) -> MadeBook {
    let mut grid = Grid::new();
    put(&mut grid, 1, 1, Value::Number(100));
    put(&mut grid, 1_048_576, 16_384, Value::Number(100));
    let cells = contents(1, &grid, false).collect();
    let xml = sheet_xml(&grid, None, false, false);
    let bytes = container(&parts(vec![SheetXml { name: "Far".into(), hidden: false, xml }], false));
    let sheet = TruthSheet {
        number: 1,
        name: "Far".into(),
        shape: Shape::NoTotals,
        rows: vec![],
        totals: vec![],
        outside: vec![],
    };
    MadeBook { bytes, name, outcome: Outcome::Other, sheets: vec![sheet], cells }
}

/// A file that gives no book.
fn refused(bytes: Vec<u8>, name: String, outcome: Outcome) -> MadeBook {
    MadeBook { bytes, name, outcome, sheets: vec![], cells: vec![] }
}

/// Makes the workbook a plan describes.
///
/// # Panics
/// If two sheets have one name, or a column is not among the headings.
pub fn make(plan: &BookPlan) -> MadeBook {
    let has = |f: BookFlaw| plan.flaws.contains(&f);
    let name = file_name(plan);
    if has(BookFlaw::Password) {
        return refused(compound("EncryptedPackage"), name, Outcome::Old);
    }
    if has(BookFlaw::OldForm) {
        return refused(compound("Workbook"), name, Outcome::Old);
    }
    if has(BookFlaw::ResavedExport) {
        return refused(resaved(plan.seed), name, Outcome::Resaved);
    }
    if has(BookFlaw::FarCorner) {
        return far_corner(name);
    }
    let on = |t| plan.traits.contains(&t);
    let flags = Flags {
        turned: on(BookTrait::SignsTurned),
        shared: on(BookTrait::SharedFormulas),
        grand: on(BookTrait::GrandTotal),
        merged: on(BookTrait::MergedTitles),
        styled: on(BookTrait::StyledEmptyRows),
        top_only: on(BookTrait::HeadingsOnTop),
        note: on(BookTrait::NoteUnder),
        title_total: on(BookTrait::TitleTotal),
        no_results: has(BookFlaw::NoResults),
        errors: has(BookFlaw::ErrorCells),
    };
    let d1904 = on(BookTrait::Dates1904);
    let drawn = draw(plan, &flags);
    let shapes = shapes(plan, &drawn, flags.no_results);
    let mut sheets = Vec::new();
    let mut cells = Vec::new();
    let mut xml = Vec::new();
    for (i, ((d, sheet), shape)) in drawn.into_iter().zip(&plan.sheets).zip(shapes).enumerate() {
        let number = i as u32 + 1;
        cells.extend(contents(number, &d.grid, flags.no_results));
        let body = sheet_xml(&d.grid, d.merged.as_deref(), d1904, flags.no_results);
        xml.push(SheetXml { name: sheet.name.clone(), hidden: sheet.hidden, xml: body });
        let used = matches!(shape, Shape::Columns | Shape::Lines);
        sheets.push(TruthSheet {
            number,
            name: sheet.name.clone(),
            shape,
            rows: if used { d.rows } else { vec![] },
            totals: if used { d.totals } else { vec![] },
            outside: if used { d.outside } else { vec![] },
        });
    }
    for &flaw in &plan.flaws {
        if let Some((name, body)) = flaw_sheet(flaw) {
            xml.push(SheetXml { name: name.into(), hidden: false, xml: body });
        }
    }
    let mut parts = parts(xml, d1904);
    if has(BookFlaw::SharedPart) {
        for part in parts.iter_mut().filter(|p| p.name == "xl/workbook.xml") {
            let again = "<sheet name=\"Again\" sheetId=\"99\" r:id=\"rId1\"/></sheets>";
            part.data = String::from_utf8_lossy(&part.data).replace("</sheets>", again).into_bytes();
        }
    }
    if has(BookFlaw::NoWorkbookPart) {
        parts.retain(|p| p.name != "xl/workbook.xml");
    }
    if has(BookFlaw::PartTwice) {
        // The writer refuses a name twice, so the second is renamed in the bytes afterwards.
        parts.push(Part { name: "xl/styles.xmX".into(), data: b"<a/>".to_vec(), deflated: false });
    }
    if has(BookFlaw::UnpacksTooLarge) || has(BookFlaw::SizesLie) {
        parts.push(Part { name: PADDING.into(), data: vec![0; TOO_MUCH], deflated: true });
    }
    let mut bytes = container(&parts);
    if has(BookFlaw::PartTwice) {
        for at in found(&bytes, b"xl/styles.xmX") {
            bytes[at + 12] = b'l';
        }
    }
    if has(BookFlaw::SizesLie) {
        declare_size(&mut bytes, PADDING, 1_000);
    }
    if has(BookFlaw::CutFile) {
        bytes.truncate(bytes.len() * 2 / 3);
    }
    let outcome = match () {
        () if has(BookFlaw::CutFile) || has(BookFlaw::PartTwice) || has(BookFlaw::NoWorkbookPart) => Outcome::Damaged,
        () if has(BookFlaw::SharedPart) => Outcome::Damaged,
        () if has(BookFlaw::SizesLie) || has(BookFlaw::UnpacksTooLarge) => Outcome::TooLarge,
        () if plan.flaws.iter().any(|&f| flaw_sheet(f).is_some()) => Outcome::TooLarge,
        () => outcome_of(&sheets),
    };
    if matches!(outcome, Outcome::Damaged | Outcome::TooLarge) {
        return refused(bytes, name, outcome);
    }
    MadeBook { bytes, name, outcome, sheets, cells }
}

const HEADINGS: [&str; 16] = [
    "Timber", "Fasteners", "Paint", "Haulage", "Tool hire", "Fuel", "Printing", "Postage", "Phone", "Insurance",
    "Software", "Cleaning", "Meals", "Lodging", "Permits", "Sundries",
];
const BANK_TEXTS: [&str; 6] = [
    "SQ *TIN LANTERN", "HOLLYFIELD SUPPLY #042", "MERROW & DAUGHTERS", "GLASSWING PRINT CO", "OTTERBURN FUEL",
    "TST* JUNIPER TABLE",
];
const OWN_WORDS: [&str; 6] =
    ["Gravel for the yard", "Flyers", "Van wash", "Lunch with a client", "Ladder", "Stamps"];
const SHEET_WORDS: [&str; 2] = ["Glazing", "Scaffolding"];

fn some_day(rng: &mut SplitMix, year: i32) -> Day {
    civil(days((year, 1, 1)) + rng.below(365) as i64)
}

/// Each way a day can stand, by the place of the row.
fn day_plan(rng: &mut SplitMix, year: i32, i: usize) -> DayPlan {
    let day = some_day(rng, year);
    match i % 10 {
        1 => DayPlan::Iso(day),
        2 => DayPlan::Short(day),
        3 => DayPlan::Slashed(day),
        4 => DayPlan::Words(if rng.below(2) == 0 { "monthly" } else { "yearly" }.into()),
        5 => DayPlan::None,
        6 => DayPlan::Real(some_day(rng, year - 1)),
        7 => DayPlan::Real(some_day(rng, year + 1)),
        _ => DayPlan::Real(day),
    }
}

fn a_name(rng: &mut SplitMix) -> String {
    let all: Vec<&str> = BANK_TEXTS.iter().chain(&OWN_WORDS).copied().collect();
    all[rng.below(all.len() as u64) as usize].to_owned()
}

fn a_card(rng: &mut SplitMix) -> Option<String> {
    match rng.below(3) {
        0 => Some(format!("card {}", ENDINGS[CARD_A].expect("card A has digits"))),
        1 => Some(format!("bank {}", ENDINGS[CHECKING].expect("checking has digits"))),
        _ => None,
    }
}

fn column_rows(rng: &mut SplitMix, year: i32, columns: usize, lines: usize) -> Vec<RowPlan<InColumn>> {
    (0..lines)
        .map(|i| {
            // The first four lines fill four columns, so that the sums are sure to tell.
            let column = if i < 4 { i } else { rng.below(columns as u64) as usize };
            let cents = 100 + rng.below(90_000) as i64;
            let amount = match i {
                10 => InColumn::One { column, cents: -cents },
                11 => InColumn::Two { columns: [column, (column + 1) % columns], cents: [cents, 250] },
                12 => InColumn::Added { column, parts: [cents, 1_000] },
                13 => InColumn::Linked { column, cents },
                14 => InColumn::One { column, cents: 0 },
                _ => InColumn::One { column, cents },
            };
            // The first three are named apart; the fourth has no name.
            let name = match i {
                0..3 => Some(BANK_TEXTS[i].to_owned()),
                3 => None,
                _ => Some(a_name(rng)),
            };
            RowPlan { name, day: day_plan(rng, year, i), paid_with: a_card(rng), amount }
        })
        .collect()
}

/// A name carried down over a block of 8, then others; how often 1 to 12 and 2.5, a shared bill, a
/// refund and a line not yet filled in.
fn line_rows(rng: &mut SplitMix, year: i32) -> Vec<RowPlan<Times>> {
    (0..16)
        .map(|i| {
            let name = match i {
                0 => Some(OWN_WORDS[0].to_owned()),
                1..8 => None,
                _ => Some(OWN_WORDS[1 + i % 5].to_owned()),
            };
            let price = 6_100 + 2 * rng.below(20_000) as i64;
            let (price, times) = match i {
                8 => (price, 250),
                9 => (price, 50),
                10 => (-price, 100),
                11 => (price, 0),
                // The twelve other lines: how often 1 to 12.
                _ => (price, 100 * if i < 8 { i as i64 + 1 } else { i as i64 - 3 }),
            };
            RowPlan { name, day: day_plan(rng, year, i), paid_with: a_card(rng), amount: Times { price, times } }
        })
        .collect()
}

impl BookPlan {
    /// A workbook with every shape and every kind of row, its layout chosen by the seed.
    pub fn seeded(seed: u64, year: i32) -> BookPlan {
        let mut rng = SplitMix(seed ^ 0xB00C);
        let count = 5 + rng.below(12) as usize;
        let headings: Vec<String> = HEADINGS[..count].iter().map(|h| (*h).to_owned()).collect();
        let place = |rng: &mut SplitMix| if rng.below(2) == 0 { Place::Above } else { Place::Below };
        let names = if rng.below(4) == 0 { Names::Right } else { Names::Left };
        let sheet = |name: &str, kind| SheetPlan { name: name.to_owned(), hidden: false, kind };
        let columns = |total, rows, outside| SheetKind::Columns { total, names, headings: headings.clone(), rows, outside };
        let mut sheets = Vec::new();
        let total = place(&mut rng);
        sheets.push(sheet("Costs", columns(total, column_rows(&mut rng, year, count, 40), Some((1, 4_321)))));
        // One amount only: it is read because of the sheet before it.
        let one = RowPlan {
            name: None,
            day: DayPlan::Real(some_day(&mut rng, year)),
            paid_with: None,
            amount: InColumn::One { column: count - 1, cents: 7_777 },
        };
        sheets.push(sheet("Once", columns(place(&mut rng), vec![one], None)));
        let mut again: Option<RowPlan<Times>> = None;
        for words in SHEET_WORDS {
            let title = Some(format!("{words} work"));
            let mut rows = line_rows(&mut rng, year);
            // One payment written on two sheets.
            match &again {
                Some(row) => rows[14] = row.clone(),
                None => again = Some(rows[14].clone()),
            }
            sheets.push(sheet(words, SheetKind::Lines { total: place(&mut rng), title, rows }));
        }
        let summary = [SummaryKind::Links, SummaryKind::AlongRows, SummaryKind::TypedCopy][(seed % 3) as usize];
        sheets.push(sheet("Overview", SheetKind::Summary(summary)));
        sheets.push(sheet("Months", SheetKind::Blocks { months: 4 }));
        let old = columns(Place::Above, column_rows(&mut rng, year - 1, count, 6), None);
        sheets.push(SheetPlan { name: "Old".into(), hidden: true, kind: old });
        let all = [
            BookTrait::SignsTurned,
            BookTrait::Dates1904,
            BookTrait::SharedFormulas,
            BookTrait::GrandTotal,
            BookTrait::MergedTitles,
            BookTrait::StyledEmptyRows,
        ];
        let traits = all.into_iter().filter(|_| rng.below(2) == 0).collect();
        let name_year = [NameYear::Right, NameYear::Wrong, NameYear::None][(rng.below(3)) as usize];
        BookPlan { seed, year, name_year, sheets, traits, flaws: vec![] }
    }

    /// Only the sheets of these names.
    pub fn only(mut self, names: &[&str]) -> BookPlan {
        self.sheets.retain(|s| names.contains(&s.name.as_str()));
        self
    }
}

/// The files kept in `fixtures/synthetic/`.
pub fn committed_books() -> Vec<(&'static str, BookPlan)> {
    use BookTrait as T;
    let plan = |seed, year, sheets: &[&str], traits: &[T]| {
        let made = BookPlan::seeded(seed, year).only(sheets);
        BookPlan { traits: traits.to_vec(), ..made }
    };
    vec![
        (
            "workbook-columns.xlsx",
            plan(21, 2024, &["Costs", "Once", "Overview", "Old"], &[T::SharedFormulas, T::GrandTotal, T::MergedTitles]),
        ),
        (
            "workbook-lines.xlsx",
            plan(23, 2023, &["Glazing", "Scaffolding", "Overview", "Months"], &[T::SignsTurned, T::Dates1904]),
        ),
    ]
}

/// What a row of a family's workbook truly paid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Join {
    /// Which of the books, from 0.
    pub book: usize,
    pub at: At,
    /// Places in the rows of [`Years::papers`]; none where the paper is missing or there never was one.
    pub paid: Vec<usize>,
    /// Left over from the workbook of the year before.
    pub carried: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Years {
    /// The year and the workbook, oldest first.
    pub books: Vec<(i32, MadeBook)>,
    /// The papers of the last two years, two statements left out.
    pub papers: Household,
    /// One for each row of each book.
    pub joins: Vec<Join>,
}

/// The invented shops of the family, what his workbooks call them, and the column of each.
const SHOPS_OF: [(&str, &str, usize); 4] = [
    ("SHOP ALDER", "CEDARBROOK MARKET", 0),
    // His own words; they share five letters with the shop above.
    ("SHOP BIRCH", "Cedar bread", 1),
    ("SHOP CEDAR", "BLUE KETTLE CAFE", 2),
    ("SHOP MAPLE", "Northstar paper", 3),
];
const BAKERY: &str = "CEDAR HILL BAKERY";
const STATIONER: &str = "NORTHSTAR PAPER GOODS";
/// The third way the bank writes a shop: so short that no word of it is a word of his name.
pub const MARKET_SHORT: &str = "CBRK MKT 41";
/// The same for the stationer, in the few months where his rows cannot prove it.
pub const STATIONER_SHORT: &str = "NSTAR PPR 17";
/// The second way the bank writes the cafe.
const CAFE_TOWN: &str = "BLUE KETTLE CAFE DOWNTOWN";
/// Names of his that have one word in common with a shop on the bank's papers and no other.
pub const COMMON_WORDS: [&str; 4] = ["Hill Road Rent", "Bakery Tools Inc", "Pump", "Insurance"];
const YEAR_HEADINGS: [&str; 6] = ["Supplies", "Repairs", "Meals", "Office", "Travel", "Postage"];

/// A line of a family's workbook and what it paid.
struct Entry {
    row: RowPlan<InColumn>,
    paid: Vec<usize>,
    carried: bool,
}

/// Three workbooks and the papers of the last two years. Each workbook after the first was begun as a
/// copy of the one before and still holds a few of its rows.
pub fn years(seed: u64, last: i32) -> Years {
    let mut rng = SplitMix(seed ^ 0xFA11);
    let mut all = household(seed, last - 1, 24, 1);
    // Which row of the household is at which of his shops.
    let mut shop_of: Vec<Option<usize>> = Vec::new();
    for r in &mut all.rows {
        let shop = SHOPS_OF.iter().position(|s| s.0 == r.text);
        shop_of.push(shop);
        if let Some(shop) = shop {
            r.text = match shop {
                1 => BAKERY,
                2 if r.account != CARD_A => CAFE_TOWN,
                // The stationer's too, for two months of one year only: too few rows to prove the name.
                3 if r.account == CARD_B && r.day.0 == last - 1 && r.day.1 <= 2 => STATIONER_SHORT,
                3 => STATIONER,
                // The bank shortens the market's name to nothing his row shares a word with.
                0 if r.account == CHECKING => MARKET_SHORT,
                _ => SHOPS_OF[shop].1,
            }
            .to_owned();
        }
    }
    let gone: Vec<usize> = [(CARD_A, last - 1, 3), (CARD_B, last, 5)]
        .into_iter()
        .filter_map(|(account, year, month)| {
            all.papers.iter().position(|p| p.account == account && (p.first.0, p.first.1) == (year, month))
        })
        .collect();
    // Where each row stands once those statements are taken out.
    let lost: Vec<bool> = all.rows.iter().map(|r| gone.iter().any(|&p| all.papers[p] == all.papers[r.paper])).collect();
    let mut kept = 0;
    let place: Vec<Option<usize>> = lost
        .iter()
        .map(|&lost| {
            (!lost).then(|| {
                kept += 1;
                kept - 1
            })
        })
        .collect();
    // The later paper first, so that the earlier keeps its place.
    let papers = all.without(gone[1]).without(gone[0]);

    let mut books = Vec::new();
    let mut joins = Vec::new();
    let mut before: Vec<RowPlan<InColumn>> = Vec::new();
    for (n, year) in [last - 2, last - 1, last].into_iter().enumerate() {
        let entry = |row, paid| Entry { row, paid, carried: false };
        let listed = |shop: usize, day: Day, cents: i64| RowPlan {
            name: Some(SHOPS_OF[shop].1.to_owned()),
            day: DayPlan::Real(day),
            paid_with: None,
            amount: InColumn::One { column: SHOPS_OF[shop].2, cents },
        };
        let charges: Vec<(usize, usize)> = all
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| r.day.0 == year && r.cents > 0 && matches!(r.kind, Type::Paid | Type::Purchase))
            .filter(|(_, r)| [CHECKING, CARD_A, CARD_B].contains(&r.account) && all.events[r.event].meaning == Meaning::Real)
            .filter_map(|(i, _)| Some((i, shop_of[i]?)))
            .collect();
        // A row whose payment is on no paper has an amount no paper of the year shows, so that
        // nothing can rightly be joined to it.
        let shown: BTreeSet<i64> = charges.iter().filter(|c| place[c.0].is_some()).map(|c| all.rows[c.0].cents).collect();
        let mut entries: Vec<Entry> = charges
            .iter()
            .filter(|&&(i, _)| place[i].is_some() || !shown.contains(&all.rows[i].cents))
            .map(|&(i, shop)| entry(listed(shop, all.rows[i].day, all.rows[i].cents), place[i].into_iter().collect()))
            .collect();
        // Paid in cash: on no paper. The oldest year has nothing else.
        // No two of these have one amount: a row without a day and a payment of its amount that is
        // another row's would be a coincidence of the generator's, not of his.
        let mut cash: BTreeSet<i64> = BTreeSet::new();
        for i in 0..if n == 0 { 24 } else { 3 } {
            let day = some_day(&mut rng, year);
            let mut cents = 100 + rng.below(30_000) as i64;
            while shown.contains(&cents) || !cash.insert(cents) {
                cents += 1;
            }
            entries.push(entry(listed(i % 4, day, cents), vec![]));
        }
        // Names that share one common word with a shop of the bank's that he never meant (`HILL` of
        // the bakery, `BAKERY`): no payment of his is theirs, and no word of theirs is a shop.
        for (i, name) in COMMON_WORDS.iter().enumerate() {
            let day = some_day(&mut rng, year);
            let mut cents = 7_000 + 13 * i as i64 + rng.below(1_000) as i64;
            while shown.contains(&cents) || !cash.insert(cents) {
                cents += 1;
            }
            let amount = InColumn::One { column: 4, cents };
            entries.push(entry(RowPlan { name: Some((*name).to_owned()), day: DayPlan::Real(day), paid_with: None, amount }, vec![]));
        }
        // Left over from the copy: rows of the columns whose headings do not change.
        let new = |r: &&RowPlan<InColumn>| {
            matches!(r.amount, InColumn::One { column: 0..3, cents } if !shown.contains(&cents))
        };
        let copied = before.iter().filter(new).take(3);
        entries.extend(copied.cloned().map(|row| Entry { row, paid: vec![], carried: true }));
        // He did not write a day on every line: one in six has none, whoever it paid.
        for e in &mut entries {
            if rng.below(6) == 0 {
                e.row.day = DayPlan::None;
            }
        }
        before = entries.iter().filter(|e| !e.carried).map(|e| e.row.clone()).collect();

        let mut headings: Vec<String> = YEAR_HEADINGS.iter().map(|h| (*h).to_owned()).collect();
        if year == last {
            headings[3] = "Office costs".to_owned();
        }
        let rows: Vec<_> = entries.iter().map(|e| e.row.clone()).collect();
        let kind = SheetKind::Columns { total: Place::Below, names: Names::Left, headings, rows, outside: None };
        let sheets = vec![SheetPlan { name: "Costs".into(), hidden: false, kind }];
        let plan = BookPlan { seed, year, name_year: NameYear::Right, sheets, traits: vec![], flaws: vec![] };
        let made = make(&plan);
        let rows = made.sheets.iter().flat_map(|s| &s.rows);
        joins.extend(rows.zip(entries).map(|(row, e)| Join { book: n, at: row.at, paid: e.paid, carried: e.carried }));
        books.push((year, made));
    }
    Years { books, papers, joins }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    use BookFlaw as F;
    use BookTrait as T;

    fn line(name: &str, day: DayPlan, column: usize, cents: i64) -> RowPlan<InColumn> {
        let name = (!name.is_empty()).then(|| name.to_owned());
        RowPlan { name, day, paid_with: None, amount: InColumn::One { column, cents } }
    }

    fn times(name: Option<&str>, price: i64, times: i64) -> RowPlan<Times> {
        let amount = Times { price, times };
        RowPlan { name: name.map(str::to_owned), day: DayPlan::None, paid_with: None, amount }
    }

    fn columns(rows: Vec<RowPlan<InColumn>>) -> SheetKind {
        let headings = ["Clay", "Glaze", "Kiln", "Crates", "Fares"].map(str::to_owned).to_vec();
        SheetKind::Columns { total: Place::Below, names: Names::Left, headings, rows, outside: Some((4, 999)) }
    }

    fn sheet(name: &str, kind: SheetKind) -> SheetPlan {
        SheetPlan { name: name.into(), hidden: false, kind }
    }

    fn book(sheets: Vec<SheetPlan>) -> BookPlan {
        BookPlan { seed: 1, year: 2024, name_year: NameYear::Right, sheets, traits: vec![], flaws: vec![] }
    }

    fn lines(title: Option<&str>, rows: Vec<RowPlan<Times>>) -> SheetKind {
        SheetKind::Lines { total: Place::Above, title: title.map(str::to_owned), rows }
    }

    /// A workbook written by hand: one sheet of columns.
    fn by_hand() -> BookPlan {
        let mut first = line("ALPHA KILNS", DayPlan::Real((2024, 3, 4)), 0, 1_340);
        first.paid_with = Some("card 2020 no 12".into());
        let two = InColumn::Two { columns: [2, 1], cents: [500, 700] };
        book(vec![sheet(
            "Pots",
            columns(vec![
                first,
                line("Beta clay", DayPlan::Short((2024, 3, 4)), 1, 2_000),
                line("Gamma", DayPlan::Words("monthly".into()), 2, 3_000),
                line("", DayPlan::None, 3, -250),
                RowPlan { name: None, day: DayPlan::Slashed((2025, 1, 2)), paid_with: None, amount: two },
                line("Gamma", DayPlan::Iso((2023, 12, 31)), 0, 0),
                RowPlan { amount: InColumn::Added { column: 0, parts: [100, 50] }, ..line("Delta", DayPlan::None, 0, 0) },
                RowPlan { amount: InColumn::Linked { column: 1, cents: 80 }, ..line("Delta", DayPlan::None, 0, 0) },
            ]),
        )])
    }

    fn row(
        (left, top): (u32, u32),
        name: &str,
        (day_text, day): (&str, Option<Day>),
        heading: &str,
        cents: i64,
        sort: Sort,
    ) -> TruthRow {
        TruthRow {
            at: At { page: 1, left, top },
            name: (!name.is_empty()).then(|| name.to_owned()),
            day,
            day_text: (!day_text.is_empty()).then(|| day_text.to_owned()),
            paid_with: vec![],
            heading: heading.into(),
            cents,
            times: 1,
            sort,
        }
    }

    #[test]
    fn the_generator_is_seeded() {
        for seed in 0..12 {
            let plan = BookPlan::seeded(seed, 2024);
            assert_eq!(plan, BookPlan::seeded(seed, 2024));
            let made = make(&plan);
            assert_eq!(made, make(&plan), "seed {seed}");
            assert_eq!(made.outcome, Outcome::Past);
        }
        assert_ne!(make(&BookPlan::seeded(1, 2024)).bytes, make(&BookPlan::seeded(2, 2024)).bytes);

        let made = make(&by_hand());
        assert_eq!((made.outcome, made.name.as_str()), (Outcome::Past, "costs-2024.xlsx"));
        let mut first = row((4, 4), "ALPHA KILNS", ("2024-03-04", Some((2024, 3, 4))), "Clay", 1_340, Sort::Payment);
        first.paid_with = vec!["2020".into()];
        let expected = vec![
            first,
            row((5, 5), "Beta clay", ("3/4/24", Some((2024, 3, 4))), "Glaze", 2_000, Sort::Payment),
            row((6, 6), "Gamma", ("monthly", None), "Kiln", 3_000, Sort::Payment),
            row((7, 7), "", ("", None), "Crates", -250, Sort::Refund),
            row((5, 8), "", ("01/02/2025", Some((2025, 1, 2))), "Glaze", 700, Sort::Several),
            row((4, 9), "Gamma", ("2023-12-31", Some((2023, 12, 31))), "Clay", 0, Sort::Empty),
            row((4, 10), "Delta", ("", None), "Clay", 150, Sort::Sum),
            row((5, 11), "Delta", ("", None), "Glaze", 80, Sort::Sum),
        ];
        let sheet = &made.sheets[0];
        assert_eq!((sheet.shape, &sheet.rows), (Shape::Columns, &expected));
        let totals: Vec<_> = sheet.totals.iter().map(|t| (t.at.left, t.at.top, t.says, t.adds)).collect();
        assert_eq!(totals, [(4, 12, 1_490, 1_490), (5, 12, 2_780, 2_780), (6, 12, 3_500, 3_500), (7, 12, -250, -250), (8, 12, 0, 0)]);
        assert_eq!(sheet.outside, [At { page: 1, left: 8, top: 15 }]);
        let text = |left, top| made.cells.iter().find(|c| c.0 == At { page: 1, left, top }).map(|c| c.1.as_str());
        assert_eq!((text(4, 4), text(1, 4), text(5, 13), text(4, 12)), (Some("13.40"), Some("2024-03-04"), Some("Glaze"), Some("14.90")));
    }

    #[test]
    fn lines_are_products_with_names_carried_down() {
        let rows = vec![
            times(None, 7_000, 100),
            times(Some("Ox"), 1_340, 500),
            times(None, 8_000, 250),
            times(Some("Ewe"), 9_000, 50),
            times(Some("Ram"), -6_200, 100),
            times(None, 6_300, 0),
        ];
        let plan = book(vec![sheet("One", lines(Some("Kilns"), rows.clone())), sheet("Two", lines(None, rows.clone()))]);
        let made = make(&plan);
        assert_eq!(made.outcome, Outcome::Past);
        let seen: Vec<_> = made.sheets[0].rows.iter().map(|r| (r.name.as_deref(), r.cents, r.times, r.sort)).collect();
        assert_eq!(
            seen,
            [
                (None, 7_000, 1, Sort::Payment),
                (Some("Ox"), 1_340, 5, Sort::Payment),
                (Some("Ox"), 20_000, 1, Sort::Estimate),
                (Some("Ewe"), 4_500, 1, Sort::Shared),
                (Some("Ram"), -6_200, 1, Sort::Refund),
                (Some("Ram"), 0, 1, Sort::Empty),
            ]
        );
        assert_eq!(made.sheets[0].rows[0].heading, "Kilns");
        assert_eq!(made.sheets[1].rows[0].heading, "Two");
        assert_eq!(made.sheets[0].totals[0].says, 7_000 + 6_700 + 20_000 + 4_500 - 6_200);
        // One title on two sheets: each is called by its own name.
        let plan = book(vec![sheet("One", lines(Some("Kilns"), rows.clone())), sheet("Two", lines(Some("KILNS"), rows.clone()))]);
        assert_eq!(make(&plan).sheets.iter().map(|s| s.rows[0].heading.as_str()).collect::<Vec<_>>(), ["One", "Two"]);
        // One such sheet alone is no workbook of a year; two sheets without names tell no one.
        let alone = make(&book(vec![sheet("One", lines(None, rows.clone()))]));
        assert_eq!((alone.outcome, alone.sheets[0].shape), (Outcome::Other, Shape::Lines));
        let few = make(&book(vec![sheet("One", lines(None, rows[..2].to_vec()))]));
        assert_eq!(few.sheets[0].shape, Shape::NoTotals);
        let unnamed = make(&book(vec![sheet("One", lines(None, rows[..3].to_vec()))]));
        assert_eq!(unnamed.sheets[0].rows.iter().filter(|r| r.name.is_some()).count(), 0);
    }

    #[test]
    fn sheets_are_told_apart() {
        let shapes = |made: &MadeBook| made.sheets.iter().map(|s| s.shape).collect::<Vec<_>>();
        for (kind, seed) in [(SummaryKind::Links, 0), (SummaryKind::AlongRows, 1), (SummaryKind::TypedCopy, 2)] {
            let made = make(&BookPlan { traits: vec![], ..BookPlan::seeded(seed, 2024) });
            use Shape as S;
            assert_eq!(shapes(&made), [S::Columns, S::Columns, S::Lines, S::Lines, S::Summary, S::NoTotals, S::Hidden]);
            assert_eq!(made.sheets[1].rows.len(), 1, "{kind:?}");
            assert_eq!(made.sheets[1].rows[0].name, None);
            assert!(made.sheets[6].rows.is_empty() && made.sheets[4].totals.is_empty());
        }
        // One amount alone is not enough to know a sheet by.
        let once = make(&BookPlan::seeded(3, 2024).only(&["Once"]));
        assert_eq!((once.outcome, shapes(&once)), (Outcome::Other, vec![Shape::NoTotals]));
        // A typed copy with nothing to copy.
        let copy = make(&book(vec![sheet("All", SheetKind::Summary(SummaryKind::TypedCopy))]));
        assert_eq!(shapes(&copy), [Shape::NoTotals]);
        let blank_lines = lines(None, vec![times(Some("Ox"), 100, 0); 3]);
        for kind in [columns(vec![]), blank_lines] {
            let blank = make(&book(vec![sheet("New", kind)]));
            assert_eq!((blank.outcome, shapes(&blank)), (Outcome::Blank, vec![Shape::NoAmounts]));
        }
        for (name_year, name) in [(NameYear::Wrong, "costs-2021.xlsx"), (NameYear::None, "costs-old.xlsx")] {
            assert_eq!(make(&BookPlan { name_year, ..by_hand() }).name, name);
        }
    }

    fn unpacked(bytes: &[u8], name: &str) -> String {
        let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).expect("a whole container");
        let mut out = String::new();
        zip.by_name(name).expect("the part").read_to_string(&mut out).expect("words");
        out
    }

    #[test]
    fn traits_change_the_file_and_not_the_truth() {
        let plain = make(&by_hand());
        let all = [T::SignsTurned, T::Dates1904, T::SharedFormulas, T::GrandTotal, T::MergedTitles, T::StyledEmptyRows];
        let made = make(&BookPlan { traits: all.to_vec(), ..by_hand() });
        assert_eq!(made.sheets, plain.sheets);
        let (sheet, before) = (unpacked(&made.bytes, "xl/worksheets/sheet1.xml"), unpacked(&plain.bytes, "xl/worksheets/sheet1.xml"));
        // 4 March 2024, counted from 1900 and from 1904.
        assert!(before.contains("<c r=\"A4\" s=\"1\"><v>45355</v>") && sheet.contains("<c r=\"A4\" s=\"1\"><v>43893</v>"));
        assert!(unpacked(&made.bytes, "xl/workbook.xml").contains("date1904=\"1\""));
        assert!(sheet.contains("<v>-13.40</v>") && before.contains("<v>13.40</v>"));
        assert!(sheet.contains("<f t=\"shared\" ref=\"D12:H12\" si=\"0\">SUM(D4:D11)</f>"));
        assert!(sheet.contains("<c r=\"E12\"><f t=\"shared\" si=\"0\"/>"));
        assert!(sheet.contains("<f>SUM(D12:H12)</f><v>-75.20</v>") && !before.contains("SUM(D12:H12)"));
        assert!(sheet.contains("<mergeCell ref=\"A1:D1\"/>") && sheet.contains("s=\"2\"/>"));
        let shared = make(&BookPlan { traits: vec![T::SharedFormulas], ..BookPlan::seeded(4, 2024) });
        let down = unpacked(&shared.bytes, "xl/worksheets/sheet3.xml");
        assert!(down.contains("ref=\"E") && down.contains("si=\"0\"/>"));
    }

    #[test]
    fn each_flaw_makes_its_file() {
        let made = |flaw| make(&BookPlan { flaws: vec![flaw], ..by_hand() });
        let open = |bytes: &[u8]| zip::ZipArchive::new(Cursor::new(bytes.to_vec())).map(|z| z.len());
        let whole = open(&make(&by_hand()).bytes).unwrap();
        for flaw in [F::Password, F::OldForm] {
            let old = made(flaw);
            assert_eq!((old.outcome, &old.bytes[..4]), (Outcome::Old, &[0xD0, 0xCF, 0x11, 0xE0][..]));
        }
        assert!(open(&made(F::CutFile).bytes).is_err());
        let twice = made(F::PartTwice);
        assert_eq!((twice.outcome, found(&twice.bytes, b"xl/styles.xml").len()), (Outcome::Damaged, found(&make(&by_hand()).bytes, b"xl/styles.xml").len() + 2));
        let bare = made(F::NoWorkbookPart);
        assert_eq!((bare.outcome, open(&bare.bytes).unwrap()), (Outcome::Damaged, whole - 1));
        for (flaw, says) in [(F::UnpacksTooLarge, TOO_MUCH as u64), (F::SizesLie, 1_000)] {
            let large = made(flaw);
            assert!(large.outcome == Outcome::TooLarge && large.bytes.len() < 1_000_000 && large.sheets.is_empty());
            let mut zip = zip::ZipArchive::new(Cursor::new(large.bytes)).unwrap();
            assert_eq!(zip.by_name(PADDING).unwrap().size(), says);
        }
        let many = made(F::TooManyCells);
        assert_eq!(unpacked(&many.bytes, "xl/worksheets/sheet2.xml").matches("<v>").count(), 300_001);
        let long = made(F::LongCell);
        assert!(unpacked(&long.bytes, "xl/worksheets/sheet2.xml").contains(&"a".repeat(32_768)));
        let wide = made(F::WideSums);
        assert_eq!(unpacked(&wide.bytes, "xl/worksheets/sheet2.xml").matches("SUM(A1:A10000)").count(), 600);
        let shared = made(F::WideShared);
        let xml = unpacked(&shared.bytes, "xl/worksheets/sheet2.xml");
        assert_eq!((xml.matches("si=\"0\"").count(), xml.matches("LEN(").count()), (7_000, 1));
        let formulas = made(F::ManyFormulas);
        let xml = unpacked(&formulas.bytes, "xl/worksheets/sheet2.xml");
        assert_eq!((xml.matches("si=\"0\"").count(), xml.matches("LEN(").count()), (6_125, 201));
        let part = made(F::SharedPart);
        assert_eq!(part.outcome, Outcome::Damaged);
        assert_eq!(unpacked(&part.bytes, "xl/workbook.xml").matches("r:id=\"rId1\"").count(), 2);
        for large in [many, long, wide, shared, formulas] {
            assert_eq!(large.outcome, Outcome::TooLarge);
        }
        let export = made(F::ResavedExport);
        assert_eq!(export.outcome, Outcome::Resaved);
        assert!(unpacked(&export.bytes, "xl/worksheets/sheet1.xml").contains("inlineStr"));
        let far = made(F::FarCorner);
        assert_eq!(far.outcome, Outcome::Other);
        assert_eq!(far.cells.iter().map(|c| c.0.top).collect::<Vec<_>>(), [1, 1_048_576]);
        assert!(unpacked(&far.bytes, "xl/worksheets/sheet1.xml").contains("r=\"XFD1048576\""));
    }

    #[test]
    fn flaws_that_are_no_error_change_the_truth() {
        let plain = make(&by_hand());
        let made = |flaw| make(&BookPlan { flaws: vec![flaw], ..by_hand() });
        let wrong = made(F::TotalWrong);
        let totals: Vec<_> = wrong.sheets[0].totals.iter().map(|t| (t.says, t.adds)).collect();
        assert_eq!(totals[..2], [(1_590, 1_490), (2_780, 2_780)]);
        assert_eq!((wrong.sheets[0].shape, &wrong.sheets[0].rows), (Shape::Columns, &plain.sheets[0].rows));
        let none = made(F::NoResults);
        assert_eq!((none.outcome, none.sheets[0].shape), (Outcome::Other, Shape::NoTotals));
        let drawn = unpacked(&none.bytes, "xl/worksheets/sheet1.xml");
        assert!(drawn.contains("<f>SUM(D4:D11)</f></c>"));
        let errors = made(F::ErrorCells);
        assert_eq!((errors.sheets[0].rows[0].day, errors.sheets[0].rows[0].day_text.clone()), (None, None));
        assert_eq!(errors.sheets[0].rows[1..], plain.sheets[0].rows[1..]);
        assert!(unpacked(&errors.bytes, "xl/worksheets/sheet1.xml").contains("t=\"e\""));
        // Lines without their results have no amounts.
        let blank = make(&BookPlan { flaws: vec![F::NoResults], ..BookPlan::seeded(1, 2024).only(&["Glazing", "Scaffolding"]) });
        assert_eq!(blank.outcome, Outcome::Blank);
        // A sheet known only by the sheet like it is not known once one of its sums fails.
        let other = book(vec![sheet_of_one("One"), sheet("Full", by_hand().sheets[0].kind.clone())]);
        let both = make(&BookPlan { flaws: vec![F::TotalWrong], ..other.clone() });
        assert_eq!((make(&other).sheets[0].shape, both.sheets[0].shape), (Shape::Columns, Shape::NoTotals));
    }

    fn sheet_of_one(name: &str) -> SheetPlan {
        sheet(name, columns(vec![line("", DayPlan::None, 0, 5)]))
    }

    #[test]
    fn names_may_stand_to_the_right_of_the_amounts() {
        let mut plan = by_hand();
        let SheetKind::Columns { names, rows, .. } = &mut plan.sheets[0].kind else { unreachable!() };
        *names = Names::Right;
        rows[0].paid_with = Some("card 2020".into());
        let made = make(&BookPlan { traits: vec![T::GrandTotal], ..plan });
        let first = &made.sheets[0].rows[0];
        assert_eq!((first.at.left, first.name.as_deref()), (2, Some("ALPHA KILNS")));
        let text = |left| made.cells.iter().find(|c| c.0 == At { page: 1, left, top: 4 }).map(|c| c.1.as_str());
        // The grand total on the row of totals, then whom and with what.
        assert_eq!((text(8), text(9)), (Some("ALPHA KILNS"), Some("card 2020")));
        assert!(made.cells.contains(&(At { page: 1, left: 7, top: 12 }, "75.20".into())));
        // One payment written on two sheets is a row of each.
        let both = make(&BookPlan::seeded(0, 2024));
        let again = |sheet: usize| {
            let r = &both.sheets[sheet].rows[14];
            (r.name.clone(), r.day, r.cents, r.times)
        };
        assert_eq!(again(2), again(3));
        let often: BTreeSet<u32> = both.sheets[2].rows.iter().filter(|r| r.sort == Sort::Payment).map(|r| r.times).collect();
        assert_eq!(often, (1..=12).collect());
    }

    #[test]
    fn committed_books_are_what_the_generator_makes() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/synthetic");
        let books = committed_books();
        assert_eq!(books.len(), 2);
        for (name, plan) in books {
            let made = make(&plan);
            assert_eq!(made.outcome, Outcome::Past, "{name}");
            let kept = std::fs::read(folder.join(name)).unwrap_or_default();
            assert!(kept == made.bytes, "{name} is not what the generator makes");
        }
    }

    #[test]
    fn the_truth_of_a_family_holds_together() {
        for seed in 0..30 {
            let family = years(seed, 2025);
            assert_eq!(family.books.iter().map(|b| b.0).collect::<Vec<_>>(), [2023, 2024, 2025]);
            let papers = &family.papers;
            assert_eq!(papers.rows.iter().filter(|r| r.text.starts_with("SHOP ")).count(), 0);
            let rows: usize = family.books.iter().flat_map(|b| &b.1.sheets).map(|s| s.rows.len()).sum();
            assert_eq!(rows, family.joins.len());
            let mut taken = BTreeSet::new();
            for join in &family.joins {
                let (year, book) = &family.books[join.book];
                let row = book.sheets[0].rows.iter().find(|r| r.at == join.at).expect("a row");
                assert!(!join.carried || join.paid.is_empty() && row.day.map(|d| d.0) != Some(*year));
                for &paid in &join.paid {
                    let paper = &papers.rows[paid];
                    assert!(taken.insert(paid), "one payment, one row");
                    assert_eq!(paper.cents, row.cents, "seed {seed}");
                    // One line in six has no day; the others have the day of the paper.
                    assert!(row.day.is_none_or(|d| d == paper.day), "seed {seed}");
                    assert_eq!(paper.day.0, *year);
                }
                // No paper of the year shows the amount of a row that paid nothing on them.
                if join.paid.is_empty() {
                    let like = |r: &&crate::household::Row| r.day.0 == *year && r.cents == row.cents;
                    let shops = [SHOPS_OF[0].1, BAKERY, SHOPS_OF[2].1, CAFE_TOWN, STATIONER];
                    let same = papers.rows.iter().filter(like).filter(|r| shops.contains(&r.text.as_str()));
                    assert_eq!(same.filter(|r| matches!(r.kind, Type::Paid | Type::Purchase)).count(), 0, "seed {seed}");
                }
            }
            let count = |book: usize, f: &dyn Fn(&Join) -> bool| family.joins.iter().filter(|j| j.book == book && f(j)).count();
            assert_eq!(count(0, &|j| !j.paid.is_empty()), 0);
            for book in 1..3 {
                assert_eq!(count(book, &|j| j.carried), 3);
                assert!(count(book, &|j| !j.paid.is_empty()) > 20);
                // Three in cash, and those of the statement left out.
                assert!(count(book, &|j| !j.carried && j.paid.is_empty()) >= 3);
            }
        }
        let family = years(1, 2025);
        let texts: BTreeSet<&str> = family.papers.rows.iter().map(|r| r.text.as_str()).collect();
        for shop in ["CEDARBROOK MARKET", BAKERY, "BLUE KETTLE CAFE", CAFE_TOWN] {
            assert!(texts.contains(shop), "{shop}");
        }
        assert_eq!(family, years(1, 2025));
    }
}
