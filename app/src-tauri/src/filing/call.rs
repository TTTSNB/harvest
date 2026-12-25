//! What the page sends. The commands build these from their parameters, so that a name the page
//! gets wrong is found by the test that reads its samples.
use super::{Accepted, Ask, Owns, Split, Used};
use serde::{Deserialize, Serialize};

/// The year he is sorting, and the other years' figures he has read.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sorting {
    pub year: i32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub seen: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sources {
    pub charge: String,
    pub only_this: bool,
    pub to: Vec<String>,
    pub not_from: Vec<String>,
}

/// What he says a workbook is: the year, or `null` for "not a workbook of mine".
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BookChoice {
    pub document: String,
    pub year: Option<i32>,
}

/// What he says a heading means.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Meaning {
    /// One of his categories.
    Category(String),
    /// A new category of this name.
    New(String),
}

/// One heading of the screen, and what it means; `null`: no cost of the business.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HeadingChoice {
    pub heading: String,
    pub to: Option<Meaning>,
}

/// A command that changes something: its name and its parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", content = "args", rename_all = "snake_case")]
pub enum Call {
    Accept { groups: Vec<Accepted>, on: Sorting },
    CategoryKind { category: String, kind: String, on: Sorting },
    SetCertainty { at_least: u8, on: Sorting },
    File {
        charges: Vec<String>,
        used: Used,
        #[serde(skip_serializing_if = "Option::is_none")]
        payee: Option<String>,
        offered: bool,
        on: Sorting,
    },
    Split {
        charges: Vec<String>,
        split: Split,
        reason: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        payee: Option<String>,
        on: Sorting,
    },
    Own { accounts: Vec<Owns>, on: Sorting },
    OwnReturn { says: bool, on: Sorting },
    PaidFrom { source: Sources, on: Sorting },
    Always { charge: String, used: Used, on: Sorting },
    Join { a: String, b: String, same: bool, on: Sorting },
    SameMoney { a: String, b: String, on: Sorting },
    NotSame { pairs: Vec<[String; 2]>, on: Sorting },
    NoStatement { account: String, from: String, to: Option<String>, on: Sorting },
    Rename { id: String, name: String, on: Sorting },
    Category { name: String, kind: String, on: Sorting },
    TakeBack { answers: Vec<String>, on: Sorting },
    /// A value that was read wrongly.
    Correct {
        charge: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        amount: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        date: Option<String>,
        reason: String,
        /// He has said that money paid out was received, or the other way round.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        turned: bool,
        on: Sorting,
    },
    /// Which year each past workbook is. `last`: the one he picked of each year that has two.
    ChooseBooks { books: Vec<BookChoice>, last: Vec<String> },
    /// What the headings of his workbooks mean, all or none.
    SetHeadings { headings: Vec<HeadingChoice> },
    /// What to do with payments his workbooks list as costs. It sorts no year of its own.
    SayAgain {
        year: i32,
        charges: Vec<String>,
        ask: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        seen: Option<String>,
    },
    /// The Documents screen sorts no year.
    ThatPayment {
        charge: String,
        with: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        year: Option<i32>,
        #[serde(skip_serializing_if = "Option::is_none")]
        seen: Option<String>,
    },
}

impl Call {
    /// What it asks, the year he is sorting and what he has read.
    pub fn asked(self) -> (Ask, Option<i32>, Option<String>) {
        let sorted = |ask, on: Sorting| (ask, Some(on.year), on.seen);
        match self {
            Call::Accept { groups, on } => sorted(Ask::Accept { groups }, on),
            Call::CategoryKind { category, kind, on } => sorted(Ask::CategoryKind { category, kind }, on),
            Call::SetCertainty { at_least, on } => sorted(Ask::Certainty { at_least }, on),
            Call::File { charges, used, payee, offered, on } => sorted(Ask::File { charges, used, payee, offered }, on),
            Call::Split { charges, split, reason, payee, on } => sorted(Ask::Split { charges, split, reason, payee }, on),
            Call::Own { accounts, on } => sorted(Ask::Own { accounts }, on),
            Call::OwnReturn { says, on } => sorted(Ask::OwnReturn { says }, on),
            Call::PaidFrom { source: Sources { charge, only_this, to, not_from }, on } => {
                sorted(Ask::PaidFrom { charge, only_this, to, not_from }, on)
            }
            Call::Always { charge, used, on } => sorted(Ask::Always { charge, used }, on),
            Call::Join { a, b, same, on } => sorted(Ask::Join { a, b, same }, on),
            Call::SameMoney { a, b, on } => sorted(Ask::SameMoney { a, b }, on),
            Call::NotSame { pairs, on } => sorted(Ask::NotSame { pairs }, on),
            Call::NoStatement { account, from, to, on } => sorted(Ask::NoStatement { account, from, to }, on),
            Call::Rename { id, name, on } => sorted(Ask::Rename { id, name }, on),
            Call::Category { name, kind, on } => sorted(Ask::Category { name, kind }, on),
            Call::TakeBack { answers, on } => sorted(Ask::TakeBack { answers }, on),
            Call::Correct { charge, amount, date, reason, turned, on } => {
                sorted(Ask::Correct { charge, amount, date, reason, turned }, on)
            }
            Call::ThatPayment { charge, with, year, seen } => (Ask::ThatPayment { charge, with }, year, seen),
            Call::ChooseBooks { books, last } => (Ask::ChooseBooks { books, last }, None, None),
            Call::SetHeadings { headings } => (Ask::SetHeadings { headings }, None, None),
            Call::SayAgain { year, charges, ask, seen } => (Ask::SayAgain { year, charges, ask }, None, seen),
        }
    }
}

/// A command that only reads.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "cmd", content = "args", rename_all = "snake_case")]
pub enum Look {
    Year { year: i32 },
    Todo { year: i32 },
    Transactions { year: i32 },
    Coverage { year: i32 },
    Rules {},
    Would { charge: String, used: Used, year: i32 },
    Answers {},
    Years {},
    Detail { charge: String },
    Certainty {},
    Past {},
    PastYear { year: i32 },
}
