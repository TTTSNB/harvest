//! Everything about one payment (`docs/specs/W3-screens.md` section 7, A4).
use super::{
    views::{shown, tx_view},
    *,
};
use harvest_core::{
    file::ledger::Books,
    model::{ids::TransactionId, Did, OnPaper, Other, Past, Spot},
};
use serde::Serialize;
use std::collections::HashSet;

/// Where a printed value stands: a box on a page, or a cell of a table.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum At {
    /// Left, top, right, bottom in hundredths of a point from the top left of the page as shown.
    Page { page: u32, r#box: [i32; 4] },
    Cell { row: u32, column: u32 },
}

/// One file that shows the payment.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OnFile {
    pub document: String,
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub name: String,
    /// Whether the stored copy is there.
    pub there: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub whole: Option<At>,
    pub amount: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount_at: Option<At>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_at: Option<At>,
    /// Seconds since 1970.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub read: Option<i64>,
}

/// One answer of his about the payment.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Answered {
    pub answer: String,
    /// `filed`, `amount`, `date`, `same_file_payment`, `same_money`, `not_same` or `paid_from`.
    pub kind: &'static str,
    /// When the click was stored, in seconds since 1970.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub at: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filed: Option<FiledAs>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub amount: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub other: Option<Shown>,
    /// When it was taken back.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gone: Option<Option<i64>>,
    /// Whether it is what holds now.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub holds: bool,
}

/// What the statement prints of the payment, whatever he has changed since.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Printed {
    pub amount: String,
    pub date: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DetailView {
    #[serde(flatten)]
    pub tx: TxView,
    pub printed: Printed,
    /// The file the values are taken from first.
    pub files: Vec<OnFile>,
    /// The newest first.
    pub history: Vec<Answered>,
}

fn spot(spot: Spot) -> At {
    match spot {
        Spot::Page(r) => At::Page { page: r.page, r#box: [r.left, r.top, r.right, r.bottom] },
        Spot::Cell { row, column } => At::Cell { row, column },
    }
}

fn on_file(found: OnPaper, missing: &HashSet<[u8; 32]>) -> OnFile {
    OnFile {
        there: !missing.contains(&found.document.sha256()),
        document: found.document.as_str().to_owned(),
        name: found.name,
        pages: found.pages,
        whole: found.whole.map(spot),
        amount: found.amount.to_string(),
        amount_at: found.amount_at.map(spot),
        date: found.date.map(day_text),
        date_at: found.date_at.map(spot),
        read: found.read.map(|t| t.0),
    }
}

/// The other payment as it stands, or as the line that was moved shows it. None where nothing
/// shows it any more.
fn other(books: &Books, other: Other) -> Option<Shown> {
    match other {
        Other::Charge(t) => books.ledger().row(&t).map(shown),
        Other::Line { charge, date, amount, account, text } => Some(Shown {
            id: charge.as_str().to_owned(),
            date: day_text(date),
            amount: amount.to_string(),
            account: account.as_str().to_owned(),
            text,
            filed: None,
            notes: Vec::new(),
        }),
    }
}

fn answered(books: &Books, past: Past) -> Answered {
    let mut out = Answered {
        answer: past.answer.as_str().to_owned(),
        kind: "paid_from",
        at: past.at.map(|t| t.0),
        reason: past.reason,
        filed: None,
        amount: None,
        date: None,
        other: None,
        gone: past.gone.map(|t| t.map(|t| t.0)),
        holds: past.holds,
    };
    match past.did {
        Did::Filed(filing) => (out.kind, out.filed) = ("filed", Some(filed_as(&filing))),
        Did::Amount(amount) => (out.kind, out.amount) = ("amount", Some(amount.to_string())),
        Did::Date(date) => (out.kind, out.date) = ("date", Some(day_text(date))),
        Did::SamePayment(with) => (out.kind, out.other) = ("same_file_payment", with.and_then(|o| other(books, o))),
        Did::SameMoney(with) => (out.kind, out.other) = ("same_money", other(books, Other::Charge(with))),
        Did::NotSame(with) => (out.kind, out.other) = ("not_same", with.and_then(|t| other(books, Other::Charge(t)))),
        Did::PaidFrom => {}
    }
    out
}

/// `missing`: the stored files that are not there.
///
/// # Errors
/// `not_there`: there is no such payment.
pub fn detail(books: &Books, charge: &str, missing: &HashSet<[u8; 32]>) -> Result<DetailView, Code> {
    let row = TransactionId::parse(charge).and_then(|t| books.ledger().row(&t)).ok_or(Code::NotThere)?;
    let tx = tx_view(books, &Names::of(books)?, row);
    let printed = Printed { amount: row.printed.to_string(), date: row.made.or(row.posted).map(day_text) };
    let files = books.on_paper(&row.id).map_err(|_| Code::Io)?;
    let history = books.history(&row.id).map_err(|_| Code::Io)?;
    Ok(DetailView {
        tx,
        printed,
        files: files.into_iter().map(|f| on_file(f, missing)).collect(),
        history: history.into_iter().map(|p| answered(books, p)).collect(),
    })
}
