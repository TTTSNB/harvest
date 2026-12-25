//! What goes to the accountant (`docs/specs/W3-export.md`): the plan of an export, the workbook
//! written from it, and the types the later tasks share. No clock, no network, no file of its own:
//! files only through what the caller gives.
//!
//! The plan is made once, in memory, from the records; the workbook and the packet are two writers
//! over it, so the screen, the files and the tests read one thing.
//!
//! No type here shows a text, a name, an amount or an id in its `Debug`: counts and places only.
// Each later task writes its own file and none edits this one: A4 `open`, A5 `plan`, `start` and
// `builtin`, A6 `prove`, A7 `packet`. They are `pub`, so a task reaches the others by path.
pub mod builtin;
pub mod open;
pub mod packet;
pub mod plan;
pub mod prove;
pub mod start;
pub mod xlsx;

pub use open::seen;
pub use plan::{changed_since, plan};
pub use prove::prove;

use crate::{
    docs::DocError,
    file::ledger::{Complete, OutIn, Place, Totals, Year},
    model::{ids::*, lit::Time, CategoryKind, Spot},
    money::Money,
    read::Date,
};
use std::{collections::BTreeSet, fmt};

// ---- what the caller gives ----

/// What an export is asked for. The clock is read by the app, never here.
#[derive(Clone, PartialEq, Eq)]
pub struct Asked {
    pub year: i32,
    /// The time of the click: the creation time of the files.
    pub now: Time,
    /// His local day.
    pub today: Date,
    /// "Send only their number and sum" for what is not sorted.
    pub only_sums: bool,
    pub mark: Mark,
    /// Stored copies known to be missing.
    pub gone: BTreeSet<DocumentId>,
}

impl fmt::Debug for Asked {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Asked({}, {} gone)", self.year, self.gone.len())
    }
}

/// "HARVEST export 2025-3, 9f3a21c7": the year, the number of the export in that year, and the first
/// eight hex digits of a hash of the store (section 6.3). It stands on every sheet HARVEST writes.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    pub year: i32,
    pub number: u32,
    pub check: u32,
}

impl Mark {
    const WORDS: &'static str = "HARVEST export ";

    /// The words that stand in the file.
    pub fn text(&self) -> String {
        format!("{}{}-{}, {:08x}", Self::WORDS, self.year, self.number, self.check)
    }

    /// The mark in a text, if the text is exactly one.
    pub fn parse(text: &str) -> Option<Mark> {
        let (year, rest) = text.strip_prefix(Self::WORDS)?.split_once('-')?;
        let (number, check) = rest.split_once(", ")?;
        // One text for one mark: no leading zero.
        let whole = |s: &str| !s.is_empty() && !s.starts_with('0') && s.bytes().all(|b| b.is_ascii_digit());
        let (year, number) = (whole(year).then(|| year.parse().ok())??, whole(number).then(|| number.parse().ok())??);
        let lower_hex = check.len() == 8 && check.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
        let check = lower_hex.then(|| u32::from_str_radix(check, 16).ok())??;
        Some(Mark { year, number, check })
    }
}

impl fmt::Debug for Mark {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Mark({}-{})", self.year, self.number)
    }
}

/// Which past workbook gives the layout. Stage A knows HARVEST's own only; `B1` makes this the layout
/// read from the workbook of an earlier year.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Layout {
    #[default]
    Own,
}

/// Everything the plan is made of, from one pass over the records (`Books::export_rows`, task A4).
#[derive(Clone, PartialEq, Eq)]
pub struct ExportRows {
    /// The year of the rows: "2025 is not over yet" names it.
    pub for_year: i32,
    pub pieces: Vec<Piece>,
    pub papers: Vec<YearPaper>,
    pub accounts: Vec<YearAccount>,
    /// In the order of his list.
    pub categories: Vec<(CategoryId, String, CategoryKind)>,
    pub year: Year,
    pub totals: Totals,
    pub complete: Complete,
    pub quiet: Vec<QuietGap>,
    /// For each account used for the business: the last day its list shows.
    pub ends: Vec<(AccountId, Date)>,
    /// `Answers::own_tax_return`.
    pub own_return: Option<bool>,
    pub last: Option<PastExport>,
}

impl fmt::Debug for ExportRows {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "ExportRows({} pieces, {} papers, {} accounts, {} categories, {} quiet)",
            self.pieces.len(),
            self.papers.len(),
            self.accounts.len(),
            self.categories.len(),
            self.quiet.len()
        )
    }
}

/// One piece of a payment (`W2-filing` section 6); a payment that is not split is one piece.
#[derive(Clone, PartialEq, Eq)]
pub struct Piece {
    pub charge: TransactionId,
    pub place: Place,
    /// The piece, money out positive.
    pub amount: Money,
    /// The whole payment.
    pub whole: Money,
    pub day: Date,
    /// The first text of the newest line; for a check the payee he typed.
    pub shop: String,
    pub account: AccountId,
    /// His reason, for a split or a change.
    pub reason: Option<String>,
    /// Only if he changed it: the amount the statement prints.
    pub printed: Option<Money>,
    pub sent_back: bool,
    /// Every file that shows it, and where.
    pub on: Vec<(DocumentId, Spot)>,
    /// The answer that filed it.
    pub answer: Option<AnswerId>,
    /// The other categories a split payment also stands in.
    pub also: Vec<CategoryId>,
}

impl fmt::Debug for Piece {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Piece({:?}, {} papers)", self.place, self.on.len())
    }
}

/// What he is told of a stored file, and which of the groups of section 7.1 it is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    /// Read, and its payments are in the totals.
    Counted,
    NotCounted,
    NeedsAnswer,
    /// A list that prints no total and that he has not said is complete (`not-proven`). It needs
    /// an answer like the others of its group; the first sheet words it in a line of its own.
    NotProven,
    Empty,
    NotRead,
}

/// Why a stored file is never in the packet (section 5.2 point 3). The index of the complete packet
/// lists it with this reason.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftOut {
    PastWorkbook,
    OwnExport,
    TakenOut,
    Replaced,
    /// Its stored copy is known to be missing (`Asked.gone`).
    Gone,
}

/// A stored file that belongs to the year (section 5.2).
#[derive(Clone, PartialEq, Eq)]
pub struct YearPaper {
    pub document: DocumentId,
    /// Its paper number (section 5.1), if an export has given it one. The line of 7.1 that names a
    /// file says "P7 april.pdf" only then; a file with none is named by its own name.
    pub number: Option<u32>,
    /// His file name.
    pub name: String,
    pub group: Group,
    /// What it is, in words: "Statement", "List", "Not read by HARVEST".
    pub what: String,
    /// The stored media type: it gives the ending a name lacks, and how the packet stores the bytes.
    pub media: String,
    /// Why it never goes into the packet (5.2 point 3); `None`: it may.
    pub left_out: Option<LeftOut>,
    pub account: Option<AccountId>,
    pub first: Option<Date>,
    pub last: Option<Date>,
    /// How many payments of this workbook stand on it.
    pub payments: u32,
    /// All its accounts are only personal and no payment of the workbook stands on it.
    pub personal_only: bool,
}

impl fmt::Debug for YearPaper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "YearPaper({:?}, {} payments)", self.group, self.payments)
    }
}

/// An account the workbook rests on ("This workbook rests on: Checking 4417, ...").
#[derive(Clone, PartialEq, Eq)]
pub struct YearAccount {
    pub account: AccountId,
    /// "Checking".
    pub name: String,
    /// "4417".
    pub ending: String,
    pub personal_only: bool,
    /// The days of the year its statements cover, as runs from a first to a last day.
    pub covered: Vec<(Date, Date)>,
}

impl fmt::Debug for YearAccount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "YearAccount({} runs)", self.covered.len())
    }
}

/// An account with business money on it, or with no word of his about it, and something open that
/// nobody asks about (`Ledger::quiet_gaps`, task A3). Everything that is open on it is here, so
/// that a year does not read complete with its costs missing.
#[derive(Clone, PartialEq, Eq)]
pub struct QuietGap {
    pub account: AccountId,
    /// Whether the question what the account is used for is still open: he has said nothing of it
    /// (`Open::Whose`). `false`: he said it is only personal, and HARVEST does not ask for its
    /// statements.
    pub whose_open: bool,
    /// The payments on it that are sorted as costs (categories of costs): how many, what was paid
    /// out and what came back.
    pub costs: OutIn,
    /// The payments on it that are sorted as income: how many, what was received and what was
    /// paid back (`out`).
    pub income: OutIn,
    /// Its missing days, as runs from a first to a last day.
    pub missing: Vec<(Date, Date)>,
    /// Where its balance does not carry over: the closing day of one statement and the day the next
    /// one opens.
    pub breaks: Vec<(Date, Date)>,
    /// The last day of each of its lists that ends where HARVEST cannot tell whether the account
    /// was used after it.
    pub list_ends: Vec<Date>,
}

impl fmt::Debug for QuietGap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "QuietGap({} runs)", self.missing.len())
    }
}

/// The last export of the year that is in force (section 7.3). It holds what `model::ExportKept`
/// keeps, with the answer and the day it was made on, so that one is made from the other with
/// nothing lost.
#[derive(Clone, PartialEq, Eq)]
pub struct PastExport {
    pub answer: AnswerId,
    pub year: i32,
    /// 1, 2, 3 of that year.
    pub number: u32,
    /// His local day of it, where the name of the workbook or the stored time says one: never a
    /// day that is made up.
    pub day: Option<Date>,
    /// What the two files hashed to.
    pub workbook: [u8; 32],
    pub packet: [u8; 32],
    /// The names he saw: `.xlsx` and `.zip`. They may hold his business's.
    pub workbook_name: String,
    pub packet_name: String,
    /// The tick of "only sums".
    pub only_sums: bool,
    pub figures: Vec<Figure>,
}

impl fmt::Debug for PastExport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PastExport({}, {} figures)", self.number, self.figures.len())
    }
}

/// The places a figure can stand for that are no category of the business: the names `h:place`
/// is stored under.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlaceKind {
    Personal,
    SetAside,
    Moved,
    Twin,
    OtherBooks,
    NotFinal,
    Waiting,
    Held,
    NotFiled,
}

impl PlaceKind {
    pub const ALL: [(PlaceKind, &'static str); 9] = [
        (PlaceKind::Personal, "personal"),
        (PlaceKind::SetAside, "set-aside"),
        (PlaceKind::Moved, "moved"),
        (PlaceKind::Twin, "twin"),
        (PlaceKind::OtherBooks, "other-books"),
        (PlaceKind::NotFinal, "not-final"),
        (PlaceKind::Waiting, "waiting"),
        (PlaceKind::Held, "held"),
        (PlaceKind::NotFiled, "not-filed"),
    ];

    /// The stored name.
    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|(kind, _)| *kind == self).map_or("", |(_, name)| name)
    }

    pub fn from_name(name: &str) -> Option<PlaceKind> {
        Self::ALL.iter().find(|(_, n)| *n == name).map(|(kind, _)| *kind)
    }

    /// What a place is counted under; `None` for a place of a category.
    pub fn of(place: &Place) -> Option<PlaceKind> {
        Some(match place {
            Place::Business(_) => return None,
            Place::Personal => PlaceKind::Personal,
            Place::SetAside => PlaceKind::SetAside,
            Place::Moved => PlaceKind::Moved,
            Place::Twin => PlaceKind::Twin,
            Place::OtherBooks => PlaceKind::OtherBooks,
            Place::NotFinal => PlaceKind::NotFinal,
            Place::Waiting(_) => PlaceKind::Waiting,
            Place::Held(_) => PlaceKind::Held,
            Place::NotFiled => PlaceKind::NotFiled,
        })
    }
}

/// What a figure is of: a category, or a place that is none.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Of {
    Category(CategoryId),
    Place(PlaceKind),
}

/// How many payments, and what sum, stand under one heading: what `h:Export` stores to say what
/// changed since.
#[derive(Clone, PartialEq, Eq)]
pub struct Figure {
    pub of: Of,
    pub count: u32,
    pub amount: Money,
}

impl fmt::Debug for Figure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Figure({} payments)", self.count)
    }
}

// ---- the plan ----

/// A cell, counted from 1: the way `read::book::Cell` counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct At {
    pub row: u32,
    pub column: u32,
}

/// From a cell to a cell, both included, on one sheet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Area {
    pub from: At,
    pub to: At,
}

/// One cell of one sheet, by its number in the plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CellAt {
    pub sheet: usize,
    pub at: At,
}

/// What a cell holds. A text is never a formula. `is` is what the formula comes to: the file stores
/// it, because a program that reads the file does not add again.
#[derive(Clone, PartialEq, Eq)]
pub enum Cell {
    Text(String),
    Money(Money),
    Count(u32),
    Day(Date),
    /// `price x times`, two cells of its own row.
    Product { price: At, times: At, is: Money },
    /// `SUM` over areas of its own sheet.
    Sum { areas: Vec<Area>, is: Money },
    /// The total cell of another sheet, by the number of the sheet in the plan.
    Link { sheet: usize, at: At, is: Money },
}

impl fmt::Debug for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Cell::Text(_) => "Text",
            Cell::Money(_) => "Money",
            Cell::Count(_) => "Count",
            Cell::Day(_) => "Day",
            Cell::Product { .. } => "Product",
            Cell::Sum { .. } => "Sum",
            Cell::Link { .. } => "Link",
        })
    }
}

/// Where a number of the plan is from (G5).
#[derive(Clone, PartialEq)]
pub enum From {
    /// Regions of the papers that print it.
    Paper(Vec<(DocumentId, Spot)>),
    /// His answer, with its reason and the paper beside it.
    Answer { id: AnswerId, reason: String, paper: Option<(DocumentId, Spot)> },
    /// The pieces it is made of, for a figure without a list in the workbook.
    Pieces(Vec<(TransactionId, Money)>),
    /// A total: the cells it adds.
    Cells(Vec<CellAt>),
}

impl fmt::Debug for From {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            From::Paper(p) => write!(f, "From::Paper({} regions)", p.len()),
            From::Answer { paper, .. } => write!(f, "From::Answer({})", if paper.is_some() { "with a paper" } else { "alone" }),
            From::Pieces(p) => write!(f, "From::Pieces({})", p.len()),
            From::Cells(c) => write!(f, "From::Cells({})", c.len()),
        }
    }
}

/// A cell of a sheet, with where it is from if it is a number of the records.
#[derive(Clone, PartialEq)]
pub struct PlanCell {
    pub at: At,
    pub cell: Cell,
    pub from: Option<From>,
}

impl fmt::Debug for PlanCell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PlanCell(row {}, column {}, {:?})", self.at.row, self.at.column, self.cell)
    }
}

/// How a row looks: one dark accent on the font, thin lines,
/// never a fill, so that it prints the same in black and white.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Look {
    /// Bold, larger, in the accent.
    Title,
    /// Bold: the one line that says whether the figures are final.
    Status,
    /// Bold, in the accent, with a thin line below.
    Section,
    /// Bold, with a thin line below.
    Head,
    /// Bold, with a thin line above.
    Total,
}

/// One sheet of the workbook. The name must be one `xlsx::sheet_name` gives.
#[derive(Clone, PartialEq, Default)]
pub struct PlanSheet {
    pub name: String,
    pub cells: Vec<PlanCell>,
    /// Rows of headings at the top: frozen and repeated on each printed page. 0: none.
    pub headings: u32,
    /// Widths of the columns from the first, in characters. Those not given keep the default.
    pub widths: Vec<u16>,
    /// Printed across the page, not down it.
    pub landscape: bool,
    /// Columns (from 1) whose texts below the headings wrap, and the headings of the last heading row
    /// where there are two or more. No row height is set: the program that opens the file sizes it.
    pub wrap: Vec<u32>,
    /// How a row looks, by row. A sheet that gives none has its heading rows bold.
    pub looks: Vec<(u32, Look)>,
    /// Columns that hold numbers: their headings stand to the right, over the figures.
    pub numbers: Vec<u32>,
    /// How many columns from the left are printed; 0: all. The mark may stand to the right of them.
    pub print_columns: u32,
    /// Columns from the left that stay in view when the sheet is scrolled.
    pub frozen_columns: u32,
}

impl fmt::Debug for PlanSheet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PlanSheet({} cells)", self.cells.len())
    }
}

/// Whether a paper goes into the complete packet. "In, with a reason" cannot be said.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Entry {
    /// With its number: "P12" is 12 (section 5.1).
    In(u32),
    /// Never in (5.2) or not to be had; the index names it with the reason. A paper that once had a
    /// number keeps it.
    Out { why: LeftOut, number: Option<u32> },
}

/// A paper of the packet, as the sheet "Papers", the zip and its index name it.
#[derive(Clone, PartialEq, Eq)]
pub struct PlanPaper {
    pub document: DocumentId,
    pub entry: Entry,
    /// His file name, as he gave it: the packet names the file by it.
    pub name: String,
    /// Whether the sheet "Papers" may show `name`. A paper HARVEST has not read, or that he marked,
    /// is only named by its number there, since the name may say whose it is (section 4).
    pub named_in_workbook: bool,
    /// The stored media type: the ending of a name that has none, and how the bytes are stored.
    pub media: String,
    pub what: String,
    pub account: Option<String>,
    pub first: Option<Date>,
    pub last: Option<Date>,
    pub payments: u32,
    /// The folder of the complete packet.
    pub folder: String,
}

impl fmt::Debug for PlanPaper {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PlanPaper({:?}, {} payments)", self.entry, self.payments)
    }
}

/// What the screen links an open line to (section 9).
#[derive(Clone, PartialEq, Eq)]
pub enum About {
    /// The list of payments that are not sorted.
    Unsorted,
    Account(AccountId),
    Documents(Vec<DocumentId>),
    /// The year as a whole: "2025 is not over yet".
    Year,
    /// The payments that were still pending on their list.
    Pending,
    Nothing,
}

impl fmt::Debug for About {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            About::Unsorted => f.write_str("About::Unsorted"),
            About::Account(_) => f.write_str("About::Account"),
            About::Documents(d) => write!(f, "About::Documents({})", d.len()),
            About::Year => f.write_str("About::Year"),
            About::Pending => f.write_str("About::Pending"),
            About::Nothing => f.write_str("About::Nothing"),
        }
    }
}

/// One line of "what is open" (section 7.1).
#[derive(Clone, PartialEq, Eq)]
pub struct OpenItem {
    /// What he and his accountant read.
    pub says: String,
    /// What it touches.
    pub touches: Option<String>,
    pub about: About,
}

impl fmt::Debug for OpenItem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "OpenItem({:?})", self.about)
    }
}

/// The whole export, in memory (section 1): a pure function of the records, the layout and the day.
#[derive(Clone, PartialEq)]
pub struct Plan {
    pub year: i32,
    /// The time of the click. The spec's `Plan` has no field for it, and the creation time of the
    /// files must be the same for the same plan and time, so it stands here.
    pub made: Time,
    pub sheets: Vec<PlanSheet>,
    pub papers: Vec<PlanPaper>,
    pub open: Vec<OpenItem>,
    pub figures: Vec<Figure>,
    pub mark: Mark,
}

impl fmt::Debug for Plan {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Plan({}, {} sheets, {} papers, {} open, {} figures)",
            self.year,
            self.sheets.len(),
            self.papers.len(),
            self.open.len(),
            self.figures.len()
        )
    }
}

// ---- the packet ----

/// Where the packet gets the bytes of a paper: the app gives `Docs::get`.
pub trait Papers {
    /// # Errors
    /// Why the stored copy cannot be had.
    fn get(&self, d: &DocumentId) -> Result<Vec<u8>, DocError>;
}

/// What was written of the complete packet (task A7).
#[derive(Clone, PartialEq, Eq)]
pub struct Packet {
    /// Entries in the zip, the mark and the index among them.
    pub entries: u32,
    pub bytes: u64,
    pub hash: [u8; 32],
    /// Papers that could not be opened: left out, and said so in the index.
    pub missing: Vec<DocumentId>,
}

impl fmt::Debug for Packet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Packet({} entries, {} missing)", self.entries, self.missing.len())
    }
}

/// Why there is no export. None carries anything from the records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ExportError {
    /// Over 60 sheets or 300,000 cells with content.
    #[error("the export is too large for one workbook")]
    TooLarge,
    /// The figures of the plan do not fit together.
    #[error("the figures do not fit together: {0}")]
    Fault(&'static str),
    /// A file read back is not the plan.
    #[error("a file read back is not what was planned: {0}")]
    Check(&'static str),
    /// He pressed Stop.
    #[error("stopped")]
    Stopped,
    /// No room left on the disk (`export_full`).
    #[error("there is no room left on the disk")]
    Full,
    /// The folder cannot be written to (`export_place`).
    #[error("the folder cannot be written to")]
    Place,
}

impl ExportError {
    /// The `Code` the screen reads (section 9).
    pub fn code(&self) -> &'static str {
        match self {
            ExportError::TooLarge => "export_too_large",
            ExportError::Fault(_) => "export_fault",
            ExportError::Check(_) => "export_check",
            ExportError::Stopped => "export_stopped",
            ExportError::Full => "export_full",
            ExportError::Place => "export_place",
        }
    }
}

/// The workbook, as the bytes of the file.
///
/// # Errors
/// Why the plan cannot be a workbook.
pub fn workbook(plan: &Plan) -> Result<Vec<u8>, ExportError> {
    xlsx::write(plan)
}
