//! The bridge from the page to the ledger (`docs/specs/W2-filing.md`, part D): what the reading
//! and the changing commands answer. The page holds the wording. No text of a charge goes into a
//! log or an error.
mod books;
mod call;
mod change;
mod detail;
mod paper;
mod views;
#[cfg(test)]
mod contract;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod command_tests;
#[cfg(test)]
mod todo_tests;
#[cfg(test)]
mod sorting_tests;
#[cfg(test)]
mod speed_tests;
#[cfg(test)]
mod detail_tests;
#[cfg(test)]
mod certainty_tests;
#[cfg(test)]
mod books_tests;

pub use books::*;
pub use call::*;
pub use change::*;
pub use detail::*;
pub use paper::*;
pub use views::*;

use harvest_core::{file::ledger::Books, model::ids::{AccountId, CategoryId}, money::Money, read::Date};
use serde::Serialize;

/// The questions, and why a command was not carried out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Code {
    // The table of section 11.
    WhoseAccount, WhoseCard, OwnReturn, PayOrMoved, WhichSource, Route, WhichPayment, FiledTwice, FiledButMoved,
    NotMine, NotShown, WaitingPaper, NoPaper, RulesDiffer, SameShop, Payee, SplitZero, ListEnds, NoMorePapers,
    Closed, AlsoChanges, AlsoChanged,
    /// A charge whose papers do not agree.
    Held,
    // Why nothing was done.
    CountedElsewhere, ZeroAmount, Turned, DayNotPossible,
    NotThere, NameTaken, NotEqual, SameOne, TwoPayments, DaysReversed, ReasonNeeded, SplitSum, OutOfRange, NotOffered,
    RuleThere, EmptyYear, NotStored,
    /// Two past workbooks of one year, and no word which is the last.
    TwoOfAYear,
    /// A year of a workbook that no year can be.
    YearOutOfRange,
    /// A workbook still waits to be read: what he is asked about it is not final.
    ReadingBooks,
    NameBlank, NameLong, PayeeLong, ReasonLong, NotOnePayment, SuggestionChanged, NotPossible,
    /// A part of HARVEST stopped on the way: the one step is refused.
    Fault,
    /// Who carries an app's payments at a bank: a question of its own list.
    AppName,
    /// A charge the bank gives no name for.
    NoName,
    /// A note: only an equal amount says that another was paid.
    OtherPartyPerhaps,
    /// A charge that waits for a question about its file.
    FileQuestion,
    /// A charge that a question of another year asks about.
    WaitingAnswer,
    /// The records are closed while HARVEST is updated.
    Updating,
    // With the words the rest of the app has for them.
    WrongState, DiskFull, Io,
}

/// What a reading command answers: what was asked for, or why there is none.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Read<T> { Answer(T), Code { code: Code } }

impl<T> From<Result<T, Code>> for Read<T> {
    fn from(result: Result<T, Code>) -> Read<T> { result.map_or_else(|code| Read::Code { code }, Read::Answer) }
}

pub fn day_text(d: Date) -> String { format!("{:04}-{:02}-{:02}", d.year, d.month, d.day) }

/// `YYYY-MM-DD`; whether the day exists is the builder's to say.
pub fn day_of(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    let day = Date { year: year.parse().ok()?, month: month.parse().ok()?, day: day.parse().ok()? };
    (parts.next().is_none() && (1900..=2999).contains(&day.year) && (1..=12).contains(&day.month) && (1..=31).contains(&day.day))
        .then_some(day)
}

/// How many pieces, and their sum.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sum { pub count: u32, pub amount: String }

impl Sum {
    fn of((count, amount): (u32, Money)) -> Sum { Sum { count, amount: amount.to_string() } }
}

/// Where money stands, or one of the two figures beside the places.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PlaceRef {
    pub kind: &'static str,
    /// The category, or the account waited for or not shown.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<&'static str>,
}

/// The names he gave.
pub struct Names {
    categories: Vec<(CategoryId, String)>,
    accounts: Vec<(AccountId, Option<String>)>,
}

impl Names {
    /// # Errors
    /// The records are damaged.
    pub fn of(books: &Books) -> Result<Names, Code> {
        let categories = books.categories().map_err(|_| Code::Io)?;
        Ok(Names {
            categories: categories.into_iter().map(|c| (c.0, c.1)).collect(),
            accounts: books.account_names().map_err(|_| Code::Io)?,
        })
    }
    fn category(&self, id: &CategoryId) -> Option<String> {
        self.categories.iter().find(|c| c.0 == *id).map(|c| c.1.clone())
    }
    fn account(&self, id: &AccountId) -> Option<String> {
        self.accounts.iter().find(|a| a.0 == *id).and_then(|a| a.1.clone())
    }
}
