//! HARVEST's own layout of a category sheet (`W3-export` 2.1 and 4; task A5): one row for each piece
//! of a payment, with the price, how often, the total, and what the accountant needs to follow a
//! number to its paper.
use super::{
    plan::{day_source, sum, Ctx, Page},
    Area, At, Cell, CellAt, ExportError, From as Trace, Look, Piece, PlanSheet,
};
use crate::{cut::long_numbers, file::ledger::Place, model::{ids::CategoryId, CategoryKind}, money::Money};

/// The total of a sheet: row 1, in the column of the totals.
pub(super) const TOTAL: At = At { row: 1, column: 6 };
const PRICE: u32 = 4;
const TIMES: u32 = 5;
const NOTE: u32 = 7;

/// A category that has a payment, and its sheet.
pub(super) struct Block<'a> {
    pub id: &'a CategoryId,
    /// His name for it.
    pub title: String,
    /// The name of its sheet, which the plan has made different from all others.
    pub sheet_name: String,
    /// Its number in the plan.
    pub index: usize,
    pub kind: CategoryKind,
    pub pieces: Vec<&'a Piece>,
    /// What its sheet adds up to: money received is positive on a sheet of income.
    pub total: Money,
}

/// The money of a piece, or the sum of a sheet, as the sheet shows it: money received is positive on a
/// sheet of income. The Export screen shows each sheet's sum through this, so that it is the workbook's.
#[must_use]
pub fn shown(kind: CategoryKind, amount: Money) -> Money {
    if kind == CategoryKind::Income { -amount } else { amount }
}

/// "50% for the business", or "10.00 of 61.24" where the share does not come out in whole hundredths
/// of a percent. A piece is only a share if it is part of the whole, on the same side of zero.
fn share(piece: Money, whole: Money, alone: bool) -> String {
    let (a, w) = (u128::from(piece.cents().unsigned_abs()), u128::from(whole.cents().unsigned_abs()));
    let same_side = piece.cents().signum() == whole.cents().signum() && w > 0 && a <= w;
    if same_side && (a * 10_000) % w == 0 {
        let hundredths = a * 10_000 / w;
        let percent = match (hundredths / 100, hundredths % 100) {
            (p, 0) => p.to_string(),
            (p, h) if h % 10 == 0 => format!("{p}.{}", h / 10),
            (p, h) => format!("{p}.{h:02}"),
        };
        return if alone { format!("{percent}% for the business") } else { format!("{percent}% of the payment, on this sheet") };
    }
    format!("{piece} of {whole}")
}

/// What became of the rest of a payment that is split: each other piece of it, in the words of "Start
/// here" for where it went, with its amount. Without it two rows of a split do not add up to the whole.
fn rest(cx: &Ctx<'_>, piece: &Piece, kind: CategoryKind, names: &dyn Fn(&CategoryId) -> String) -> Vec<String> {
    cx.others(piece)
        .map(|q| {
            let (words, money) = match &q.place {
                Place::Business(c) => (names(c), shown(cx.kind(c).unwrap_or(kind), q.amount)),
                Place::Personal => ("not for the business".to_owned(), shown(kind, q.amount)),
                Place::SetAside => ("Not counted again".to_owned(), shown(kind, q.amount)),
                Place::OtherBooks => ("Another company's".to_owned(), shown(kind, q.amount)),
                Place::NotFinal => ("Not final yet".to_owned(), shown(kind, q.amount)),
                Place::Moved => ("Moved between accounts".to_owned(), shown(kind, q.amount)),
                Place::Twin => ("Rows on another list".to_owned(), shown(kind, q.amount)),
                // Only a sum: the shop of what is not sorted is not on this row.
                Place::NotFiled | Place::Held(_) | Place::Waiting(_) => ("Not sorted".to_owned(), shown(kind, q.amount)),
            };
            format!("{words} {money}")
        })
        .collect()
}

/// The sheet of a category in HARVEST's own layout. Row 1: the category, and at the right "Total" with
/// the sum; row 2 the headings; the lines from row 3.
///
/// # Errors
/// A paper of a payment has no number.
pub(super) fn category_sheet(cx: &Ctx<'_>, block: &Block<'_>, names: &dyn Fn(&CategoryId) -> String) -> Result<PlanSheet, ExportError> {
    let kind = block.kind;
    let mut pieces = block.pieces.clone();
    pieces.sort_by(|a, b| (a.day, &a.shop, &a.charge).cmp(&(b.day, &b.shop, &b.charge)));
    // HARVEST's own columns come after the last headed one, in this order.
    let mut next = NOTE;
    let mut column = || {
        next += 1;
        next
    };
    let (whole, share_at) = if pieces.iter().any(|p| p.amount != p.whole) { (Some(column()), Some(column())) } else { (None, None) };
    let changed = pieces.iter().any(|p| p.printed.is_some()).then(&mut column);
    let (paper, where_at) = (column(), column());
    let also = pieces.iter().any(|p| p.on.len() > 1).then(&mut column);
    let mark = column();

    let mut page = Page::default();
    page.text(1, 1, block.title.clone());
    page.text(1, TOTAL.column - 1, "Total");
    let headings = [(1, "Shop or person"), (2, "Day"), (3, "Paid with"), (PRICE, "Amount"), (TIMES, "How often"), (6, "Total"), (NOTE, "Note")];
    for (column, text) in headings {
        page.text(2, column, text);
    }
    for (column, text) in [(whole, "Whole payment"), (share_at, "Share"), (changed, "Changed"), (Some(paper), "Paper"), (Some(where_at), "Where"), (also, "Also on")] {
        if let Some(column) = column {
            page.text(2, column, text);
        }
    }
    page.text(2, mark, cx.asked.mark.text());

    let mut totals = Vec::with_capacity(pieces.len());
    for (i, p) in pieces.iter().enumerate() {
        let row = u32::try_from(i + 3).map_err(|_| ExportError::TooLarge)?;
        let amount = shown(kind, p.amount);
        let this = |column| CellAt { sheet: block.index, at: At { row, column } };
        let once = Trace::Pieces(vec![(p.charge.clone(), p.amount)]);
        page.text(row, 1, long_numbers(&p.shop));
        page.number(row, 2, Cell::Day(p.day), day_source(p));
        page.text(row, 3, cx.account(&p.account));
        // His own word is the source of an amount he changed or split; else the paper that prints it.
        let by_him = p.amount != p.whole || p.printed.is_some();
        let source = |figure: Money| match (&p.answer, by_him) {
            (Some(id), true) => Trace::Answer {
                id: id.clone(),
                reason: p.reason.clone().unwrap_or_else(|| "The owner's answer.".to_owned()),
                paper: p.on.first().cloned(),
            },
            _ if !p.on.is_empty() => Trace::Paper(p.on.clone()),
            _ => Trace::Pieces(vec![(p.charge.clone(), figure)]),
        };
        page.number(row, PRICE, Cell::Money(amount), source(p.amount));
        // The form in which a reader of past workbooks knows a sheet: a price, how often, a total.
        page.number(row, TIMES, Cell::Count(1), once);
        let price = At { row, column: PRICE };
        let times = At { row, column: TIMES };
        page.number(row, 6, Cell::Product { price, times, is: amount }, Trace::Cells(vec![this(PRICE), this(TIMES)]));
        totals.push(this(6));

        let mut notes: Vec<String> = Vec::new();
        notes.extend(p.reason.iter().map(|r| long_numbers(r)));
        if amount.cents() < 0 {
            // On a sheet of income it is money he paid back, not money that came back to him.
            notes.push(if kind == CategoryKind::Income { "Paid back" } else { "Money back" }.to_owned());
        }
        notes.extend(rest(cx, p, kind, names));
        // Where it is printed: the first file in the columns, the others in a column of their own.
        let mut on = p.on.iter();
        if let Some(first) = on.next() {
            let (number, at) = cx.paper(first)?;
            page.text(row, paper, number);
            page.text(row, where_at, at);
        }
        let others = on.map(|o| cx.paper(o).map(|(number, at)| format!("{number}, {at}"))).collect::<Result<Vec<_>, _>>()?;
        if let (Some(column), false) = (also, others.is_empty()) {
            page.text(row, column, others.join("; "));
        }
        if !notes.is_empty() {
            page.text(row, NOTE, notes.join("; "));
        }
        if let Some(column) = whole.filter(|_| p.amount != p.whole) {
            page.number(row, column, Cell::Money(shown(kind, p.whole)), source(p.whole));
            if let Some(at) = share_at {
                page.text(row, at, share(amount, shown(kind, p.whole), cx.others(p).all(|q| !matches!(q.place, Place::Business(_)))));
            }
        }
        if let (Some(column), Some(printed)) = (changed, p.printed) {
            page.text(row, column, format!("The statement says {}. Changed by the owner.", shown(kind, printed)));
        }
    }
    // The total above: a plain SUM over the column of totals, from the first line to the last.
    let last = u32::try_from(pieces.len() + 2).map_err(|_| ExportError::TooLarge)?;
    let area = Area { from: At { row: 3, column: 6 }, to: At { row: last, column: 6 } };
    let all = sum(pieces.iter().map(|p| shown(kind, p.amount)))?;
    page.number(TOTAL.row, TOTAL.column, Cell::Sum { areas: vec![area], is: all }, Trace::Cells(totals));
    // The page: across, with the headings and the first column kept in view, everything but the mark
    // printed, and the long words wrapped.
    let mut widths = vec![30, 12, 16, 13, 9, 13, 36];
    let mut numbers = vec![2, PRICE, TIMES, 6];
    // "Paid with" is set in from the day beside it.
    let mut wrap = vec![3, NOTE];
    for (column, width, wraps) in [(whole, 13, false), (share_at, 20, true), (changed, 22, true), (Some(paper), 7, false), (Some(where_at), 10, false), (also, 14, true)] {
        if let Some(column) = column {
            if Some(column) == whole {
                numbers.push(column);
            }
            widths.push(width);
            if wraps {
                wrap.push(column);
            }
        }
    }
    widths.push(4);
    Ok(PlanSheet {
        name: block.sheet_name.clone(),
        cells: page.cells,
        headings: 2,
        widths,
        landscape: true,
        wrap,
        numbers,
        looks: vec![(1, Look::Title), (2, Look::Head)],
        print_columns: mark - 1,
        frozen_columns: 1,
    })
}
