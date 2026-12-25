//! A past yearly workbook (`docs/specs/W2-workbooks.md`): its cells, and the types of what is read
//! from them. [`open`] is the only door to the file.
//!
//! No type here shows a text, a name or an amount in its `Debug`: counts and places only.
pub mod mark;
pub mod open;
mod shape;
mod sums;

pub use open::{cell, open};

use super::Date;
use crate::{money::Money, rows::Region, table::cell_region};
use std::fmt;

/// What a spreadsheet file turned out to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Past,
    Blank,
    Other,
    Old,
    Damaged,
    TooLarge,
}

impl Outcome {
    /// The name it is stored under.
    pub fn name(&self) -> &'static str {
        match self {
            Outcome::Past => "past-workbook",
            Outcome::Blank => "blank-workbook",
            Outcome::Other => "other-spreadsheet",
            Outcome::Old => "old-workbook",
            Outcome::Damaged => "damaged",
            Outcome::TooLarge => "workbook-too-large",
        }
    }
}

/// Why a file gives no book. It carries nothing from the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BookError {
    #[error("an old Office file, or one with a password")]
    Old,
    #[error("not a whole workbook")]
    Damaged,
    #[error("a workbook over a limit")]
    TooLarge,
    #[error("an export saved as a workbook")]
    Resaved,
    #[error("a workbook HARVEST made")]
    Own,
}

/// The rows of a past workbook, as far as its own sums prove them (section 4).
///
/// # Errors
/// Why there is no book.
pub fn read(bytes: &[u8]) -> Result<Book, BookError> {
    read_counted(bytes, &mut Work::default())
}

/// [`read`], saying in `work` how much was done, also when the file is refused.
///
/// # Errors
/// Why there is no book.
pub fn read_counted(bytes: &[u8], work: &mut Work) -> Result<Book, BookError> {
    let grids = open(bytes, work)?;
    // Before anything is read from the sheets: an export is never a past workbook, so nothing in it is
    // read for rows, names or layout, however it has been saved again.
    if mark::mark(&grids).is_some() {
        return Err(BookError::Own);
    }
    shape::book(&grids, work)
}

/// What one cell holds. `number` is the stored fraction, for the two factors of a product only.
#[derive(Clone, Copy, PartialEq)]
pub enum Value {
    /// `rough`: it was more than a millionth away from a whole cent.
    Money { cents: Money, rough: bool, number: f64 },
    Day(Date),
    Words,
    /// Empty, an error, or a formula without a stored result.
    Nothing,
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Value::Money { .. } => "Money",
            Value::Day(_) => "Day",
            Value::Words => "Words",
            Value::Nothing => "Nothing",
        })
    }
}

/// A cell with content. Column and row count from 1.
#[derive(Clone, PartialEq)]
pub struct Cell {
    pub column: u32,
    pub row: u32,
    pub value: Value,
    /// Empty where the value is nothing.
    pub text: String,
    /// The formula, a shared one written out for this cell.
    pub formula: Option<String>,
}

impl Cell {
    /// Where it is (G5): the page is the sheet, `left` the column, `top` the row.
    pub fn region(&self, sheet: u32) -> Region {
        Region { page: sheet, ..cell_region(self.column as usize, self.row) }
    }
}

impl fmt::Debug for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Cell(column {}, row {}, {:?})", self.column, self.row, self.value)
    }
}

/// The cells of one worksheet, in the order of the file. `number` is its place in the workbook,
/// from 1.
#[derive(Clone, PartialEq)]
pub struct Grid {
    pub number: u32,
    pub name: String,
    pub hidden: bool,
    pub cells: Vec<Cell>,
}

impl fmt::Debug for Grid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Grid(sheet {}, {} cells)", self.number, self.cells.len())
    }
}

/// How much was done for one file. Work is counted, never timed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Work {
    pub parts: usize,
    /// Bytes unpacked before the reader saw the file.
    pub unpacked: u64,
    /// Whether the file came as far as the spreadsheet library.
    pub handed_over: bool,
    /// Cells visited, those without content too.
    pub cells: usize,
    /// Cells with content.
    pub content: usize,
    pub text_chars: usize,
    /// Characters of the formula texts kept, those written out for shared formulas too.
    pub formula_chars: usize,
    /// Cells added for all the sum checks together.
    pub added: usize,
}

/// `outcome` is `Past`, `Blank` or `Other`.
#[derive(Clone, PartialEq, Eq)]
pub struct Book {
    pub outcome: Outcome,
    pub sheets: Vec<Sheet>,
}

impl fmt::Debug for Book {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Book({:?}, {} sheets)", self.outcome, self.sheets.len())
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Sheet {
    pub number: u32,
    pub name: String,
    pub shape: Shape,
    pub rows: Vec<PastRow>,
    pub totals: Vec<Total>,
    /// Numbers in a category column that no sum covers: "not in your total".
    pub outside: Vec<Region>,
}

impl fmt::Debug for Sheet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (rows, totals, outside) = (self.rows.len(), self.totals.len(), self.outside.len());
        write!(f, "Sheet({}, {:?}, {rows} rows, {totals} totals, {outside} outside)", self.number, self.shape)
    }
}

/// The last four are not used and have no rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Columns,
    Lines,
    NoTotals,
    Summary,
    NoAmounts,
    Hidden,
}

#[derive(Clone, PartialEq, Eq)]
pub struct PastRow {
    /// The cell of the amount.
    pub at: Region,
    pub name: Option<String>,
    pub day: Option<Date>,
    pub day_text: Option<String>,
    /// Runs of 4 to 6 digits.
    pub paid_with: Vec<String>,
    pub heading: String,
    /// Of one payment; money out is positive.
    pub amount: Money,
    /// 1 or more.
    pub times: u32,
    pub sort: Sort,
}

impl fmt::Debug for PastRow {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PastRow({:?}, {:?})", self.at, self.sort)
    }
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

#[derive(Clone, PartialEq, Eq)]
pub struct Total {
    pub at: Region,
    pub heading: String,
    pub says: Money,
    pub adds: Money,
}

impl fmt::Debug for Total {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Total({:?}, fits {})", self.at, self.says == self.adds)
    }
}
