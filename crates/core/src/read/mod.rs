//! The reader contract and the choice of layout. A reader is a list of what its layout prints; the
//! walk over the rows in `walk.rs` is the same for all of them.
mod card_year_report;
mod dates;
mod one_date_card;
mod prove;
mod two_date_card;
mod walk;

pub use dates::Date;
pub use prove::prove;

use crate::{
    money::Money,
    pdf::Page,
    rows::{rows, Region, Row, Traced},
};
use std::fmt;

/// How files are read. It goes up whenever a layout may read a file differently.
pub const VERSION: u32 = 1;

pub trait Layout: Sync {
    fn id(&self) -> &'static str;
    fn rules(&self) -> Rules;
    fn recognises(&self, pages: &[Vec<Row>]) -> bool;
    /// # Errors
    /// The first problem in page and row order.
    fn read(&self, pages: &[Vec<Row>]) -> Result<Draft, Refusal>;
}

pub struct Rules {
    pub proof: Proof,
    pub required: &'static [Label],
    pub signed_totals: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Proof {
    Balanced,
    TotalOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Purchase,
    CashAdvance,
    BalanceTransfer,
    Fee,
    Interest,
    Payment,
    Credit,
    PaymentOrCredit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Label {
    PreviousBalance,
    NewBalance,
    Opening,
    Closing,
    Account,
    Total(Kind),
    ReportTotal,
}

#[derive(Debug, Clone)]
pub struct Line {
    pub kind: Kind,
    pub made: Option<Traced<Date>>,
    pub posted: Option<Traced<Date>>,
    pub description: Vec<Traced<String>>,
    pub amount: Traced<Money>,
    pub reference: Option<Traced<String>>,
    pub merchant_code: Option<Traced<String>>,
    pub card: Option<Traced<String>>,
}

#[derive(Debug, Clone, Default)]
pub struct Draft {
    pub lines: Vec<Line>,
    pub totals: Vec<(Kind, Traced<Money>)>,
    pub report_total: Option<Traced<Money>>,
    pub previous: Option<Traced<Money>>,
    pub new: Option<Traced<Money>>,
    pub opening: Option<Traced<Date>>,
    pub closing: Option<Traced<Date>>,
    pub account: Option<Traced<String>>,
    /// Rows of tables that are not part of the balance, such as purchases paid with points.
    pub set_aside: Vec<Region>,
}

/// A statement whose lines reproduce its printed totals. Only [`prove`] makes one.
#[derive(Debug)]
pub struct Reading {
    layout: &'static str,
    proof: Proof,
    period: [Date; 2],
    draft: Draft,
}

impl Reading {
    pub fn layout(&self) -> &'static str {
        self.layout
    }
    pub fn proof(&self) -> Proof {
        self.proof
    }
    pub fn period(&self) -> [Date; 2] {
        self.period
    }
    pub fn lines(&self) -> &[Line] {
        &self.draft.lines
    }
    pub fn totals(&self) -> &[(Kind, Traced<Money>)] {
        &self.draft.totals
    }
    pub fn report_total(&self) -> Option<&Traced<Money>> {
        self.draft.report_total.as_ref()
    }
    pub fn previous(&self) -> Option<&Traced<Money>> {
        self.draft.previous.as_ref()
    }
    pub fn new_balance(&self) -> Option<&Traced<Money>> {
        self.draft.new.as_ref()
    }
    pub fn opening(&self) -> Option<&Traced<Date>> {
        self.draft.opening.as_ref()
    }
    pub fn closing(&self) -> Option<&Traced<Date>> {
        self.draft.closing.as_ref()
    }
    pub fn set_aside(&self) -> &[Region] {
        &self.draft.set_aside
    }
    pub fn account(&self) -> Option<&Traced<String>> {
        self.draft.account.as_ref()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    UnknownLayout,
    AmbiguousLayout,
    MissingLabel(Label),
    LabelConflict(Label),
    BadDate(Region),
    DateOutsidePeriod(Region),
    BadAmount(Region),
    UnreadRow(Region),
    SectionTotal(Kind),
    Total,
    Balance,
    Overflow,
}

impl Refusal {
    /// Lower case with hyphens.
    pub fn name(&self) -> &'static str {
        match self {
            Refusal::UnknownLayout => "unknown-layout",
            Refusal::AmbiguousLayout => "ambiguous-layout",
            Refusal::MissingLabel(_) => "missing-label",
            Refusal::LabelConflict(_) => "label-conflict",
            Refusal::BadDate(_) => "bad-date",
            Refusal::DateOutsidePeriod(_) => "date-outside-period",
            Refusal::BadAmount(_) => "bad-amount",
            Refusal::UnreadRow(_) => "unread-row",
            Refusal::SectionTotal(_) => "section-total",
            Refusal::Total => "total",
            Refusal::Balance => "balance",
            Refusal::Overflow => "overflow",
        }
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

impl std::error::Error for Refusal {}

const LAYOUTS: [&dyn Layout; 3] =
    [&two_date_card::TwoDateCard, &one_date_card::OneDateCard, &card_year_report::CardYearReport];

/// # Errors
/// Why the pages are not a statement that proves.
pub fn read(pages: &[Page]) -> Result<Reading, Refusal> {
    let pages: Vec<Vec<Row>> = pages.iter().map(rows).collect();
    let mut matching = LAYOUTS.iter().filter(|layout| layout.recognises(&pages));
    let layout = matching.next().ok_or(Refusal::UnknownLayout)?;
    if matching.next().is_some() {
        return Err(Refusal::AmbiguousLayout);
    }
    prove(layout.id(), &layout.rules(), layout.read(&pages)?)
}
