//! The first sheet, "Start here" (`W3-export` 7.2; task A5): what this is, which year, made when,
//! what is open, and what is not in the totals, in plain sentences for someone who has never seen
//! HARVEST. Every line is made from the rows; none is said that the rows do not make true. No tax
//! advice and no blame.
use super::{
    builtin::{Block, TOTAL},
    open::{self, dollars, day_year},
    plan::{out_in, pieces_of, sum, Ctx, Page, START},
    Area, At, Cell, CellAt, ExportError, Figure, From as Trace, Layout, Of, Piece, PlaceKind, PlanSheet,
};
use crate::{model::{ids::CategoryId, CategoryKind}, money::Money};
use std::collections::BTreeMap;

/// What is not in the totals, and the words for it, in the order they are listed.
const APART: [(PlaceKind, &str); 5] = [
    (PlaceKind::Personal, "Personal"),
    (PlaceKind::SetAside, "Not counted again"),
    (PlaceKind::NotFinal, "Not final yet"),
    (PlaceKind::OtherBooks, "Another company's"),
    (PlaceKind::Moved, "Moved between accounts"),
];

/// Rows, one after the other.
struct Writer {
    page: Page,
    row: u32,
}

impl Writer {
    fn line(&mut self, text: impl Into<String>) -> u32 {
        self.page.text(self.row, 1, text);
        self.row += 1;
        self.row - 1
    }

    fn gap(&mut self) {
        self.row += 1;
    }

    fn header(&mut self, words: &[&str]) {
        for (i, w) in words.iter().enumerate() {
            self.page.text(self.row, u32::try_from(i + 1).unwrap_or(1), *w);
        }
        self.row += 1;
    }
}

/// A figure of a category as a sentence has it: a minus where the total is below zero.
fn signed(m: Money) -> String {
    if m.cents() < 0 { format!("-{}", dollars(m)) } else { dollars(m) }
}

/// A table of the categories of one kind: each with its payments and its total as a link to its
/// sheet, and the sum of them.
fn table(w: &mut Writer, title: &str, none: &str, all: &str, blocks: &[&Block<'_>]) -> Result<(), ExportError> {
    if blocks.is_empty() {
        w.line(none);
        return Ok(());
    }
    w.header(&[title, "Payments", "Total"]);
    let first = w.row;
    for b in blocks {
        let row = w.row;
        w.page.text(row, 1, b.title.clone());
        w.page.number(row, 2, Cell::Count(count(b.pieces.len())?), pieces_of(&b.pieces));
        w.page.number(row, 3, Cell::Link { sheet: b.index, at: TOTAL, is: b.total }, Trace::Cells(vec![CellAt { sheet: b.index, at: TOTAL }]));
        w.row += 1;
    }
    let row = w.row;
    let every: Vec<&Piece> = blocks.iter().flat_map(|b| b.pieces.iter().copied()).collect();
    w.page.text(row, 1, all);
    w.page.number(row, 2, Cell::Count(count(every.len())?), pieces_of(&every));
    let cells = (first..row).map(|r| CellAt { sheet: 0, at: At { row: r, column: 3 } }).collect();
    let area = Area { from: At { row: first, column: 3 }, to: At { row: row - 1, column: 3 } };
    w.page.number(row, 3, Cell::Sum { areas: vec![area], is: sum(blocks.iter().map(|b| b.total))? }, Trace::Cells(cells));
    w.row += 1;
    Ok(())
}

fn count(n: usize) -> Result<u32, ExportError> {
    u32::try_from(n).map_err(|_| ExportError::TooLarge)
}

/// What was paid out and what came in, as two cells of a row.
fn out_in_cells(w: &mut Writer, row: u32, pieces: &[&Piece]) -> Result<(), ExportError> {
    let (out, into) = out_in(pieces)?;
    w.page.number(row, 2, Cell::Count(count(pieces.len())?), pieces_of(pieces));
    w.page.number(row, 3, Cell::Money(out), pieces_of(pieces));
    w.page.number(row, 4, Cell::Money(into), pieces_of(pieces));
    Ok(())
}

/// What the kept figures of the last export say against today's, in words, one line each; none if
/// no export was made before. Which single payments changed is left for later.
fn what_changed(cx: &Ctx<'_>, now: &[Figure]) -> Result<Vec<String>, ExportError> {
    let Some(last) = &cx.rows.last else { return Ok(Vec::new()) };
    // Never a day the records do not know: else the number of the export says which it is.
    let lead = match last.day {
        Some(day) => format!("the export of {}", day_year(day)),
        None => format!("the last export (number {})", last.number),
    };
    let figure = |of: &[Figure], target: &Of| of.iter().find(|f| f.of == *target).map(|f| (f.count, f.amount));
    let mut lines = Vec::new();
    let phrase = |n: u32| if n == 1 { "1 payment".to_owned() } else { format!("{n} payments") };
    let mut seen: Vec<&CategoryId> = cx.rows.categories.iter().map(|c| &c.0).collect();
    // A category that was in the last export and is not in his list now, once each.
    for f in &last.figures {
        if let Of::Category(c) = &f.of {
            if !seen.contains(&c) {
                seen.push(c);
            }
        }
    }
    for c in seen {
        let of = Of::Category(c.clone());
        let name = cx.rows.categories.iter().find(|x| x.0 == *c).map_or("A category that is no longer in the list", |x| x.1.as_str());
        match (figure(&last.figures, &of), figure(now, &of)) {
            (Some(was), Some(is)) if was != is => lines.push(format!("{name} was {} ({}), is {} ({}).", signed(was.1), phrase(was.0), signed(is.1), is.0)),
            (Some(was), None) => lines.push(format!("{name} had {} ({}) and has none now.", signed(was.1), phrase(was.0))),
            (None, Some(is)) => lines.push(format!("{name} is new: {} ({}).", signed(is.1), phrase(is.0))),
            (Some(_), Some(_)) | (None, None) => {}
        }
    }
    // What is not in a category, by the words the sheet uses; all that is not sorted together.
    let groups: [(&str, &[PlaceKind]); 7] = [
        ("Not sorted", &[PlaceKind::NotFiled, PlaceKind::Held, PlaceKind::Waiting]),
        ("Personal", &[PlaceKind::Personal]),
        ("Not counted again", &[PlaceKind::SetAside]),
        ("Not final yet", &[PlaceKind::NotFinal]),
        ("Another company's", &[PlaceKind::OtherBooks]),
        ("Moved between accounts", &[PlaceKind::Moved]),
        ("Rows that are on another list", &[PlaceKind::Twin]),
    ];
    let total = |of: &[Figure], kinds: &[PlaceKind]| {
        kinds.iter().filter_map(|k| figure(of, &Of::Place(*k))).fold((0u32, 0i64), |a, f| (a.0.saturating_add(f.0), a.1.saturating_add(f.1.cents())))
    };
    for (label, kinds) in groups {
        let (was, is) = (total(&last.figures, kinds), total(now, kinds));
        if was.0 != is.0 {
            let (n, word) = if is.0 > was.0 { (is.0 - was.0, "more") } else { (was.0 - is.0, "fewer") };
            lines.push(format!("{label}: {} {word}.", phrase(n)));
        } else if was.1 != is.1 {
            lines.push(format!("{label}: the same number of payments, but the sum is different."));
        }
    }
    Ok(if lines.is_empty() {
        vec![format!("No figure has changed since {lead}.")]
    } else {
        std::iter::once(format!("Since {lead}:")).chain(lines).collect()
    })
}

/// "Start here": the first sheet of the workbook.
///
/// # Errors
/// A count or a sum that does not fit.
pub(super) fn sheet(
    cx: &Ctx<'_>,
    name: &str,
    blocks: &[Block<'_>],
    apart: &BTreeMap<PlaceKind, Vec<&Piece>>,
    not_sorted: bool,
    papers: bool,
    figures: &[Figure],
) -> Result<PlanSheet, ExportError> {
    let mark = cx.asked.mark.text();
    let mut w = Writer { page: Page::default(), row: 1 };
    w.line(START);
    w.page.text(1, 5, mark.clone());
    w.gap();
    w.line("What this is");
    w.line(
        "A list of the payments of one business, sorted by category, made by HARVEST, a program the owner uses to sort bank and card statements. \
         It was made for the owner's accountant.",
    );
    let mut how = if blocks.is_empty() {
        "No payment is sorted into a category yet, so there is no sheet for a category.".to_owned()
    } else {
        "Each sheet after this one is one category, with a line for each payment and its total at the top. \
         A payment shared between categories stands once on each, with its whole amount beside it."
            .to_owned()
    };
    if not_sorted {
        how.push_str(" The sheet \"Not sorted\" lists what the owner has not looked at yet.");
    }
    if papers {
        how.push_str(" The sheet \"Papers\" lists the files behind the figures.");
    }
    w.line(how);
    w.line(format!("Year: {}.", cx.asked.year));
    w.line(format!("Made on: {}.", day_year(cx.asked.today)));
    w.line(match Layout::Own {
        Layout::Own => "Layout: HARVEST's own.",
    });
    w.gap();

    let of_kind = |kind: CategoryKind| blocks.iter().filter(|b| b.kind == kind).collect::<Vec<_>>();
    table(&mut w, "Income", "No payment is sorted as income.", "All income", &of_kind(CategoryKind::Income))?;
    w.gap();
    table(&mut w, "Costs", "No payment is sorted as a cost.", "All costs", &of_kind(CategoryKind::Expense))?;
    if blocks.iter().any(|b| b.total.cents() < 0) {
        w.line("A total below zero means that more came back than was paid.");
    }
    w.gap();

    let own = of_kind(CategoryKind::NotCounted);
    if !own.is_empty() {
        w.header(&["Kept apart: not in income or costs", "Payments", "Paid out", "Received"]);
        let first = w.row;
        for b in &own {
            w.page.text(w.row, 1, b.title.clone());
            let row = w.row;
            out_in_cells(&mut w, row, &b.pieces)?;
            w.row += 1;
        }
        let row = w.row;
        let every: Vec<&Piece> = own.iter().flat_map(|b| b.pieces.iter().copied()).collect();
        w.page.text(row, 1, "All kept apart");
        w.page.number(row, 2, Cell::Count(count(every.len())?), pieces_of(&every));
        let (out, into) = out_in(&every)?;
        for (column, total) in [(3, out), (4, into)] {
            let area = Area { from: At { row: first, column }, to: At { row: row - 1, column } };
            let cells = (first..row).map(|r| CellAt { sheet: 0, at: At { row: r, column } }).collect();
            w.page.number(row, column, Cell::Sum { areas: vec![area], is: total }, Trace::Cells(cells));
        }
        w.row += 1;
        w.gap();
    }

    // What is open, in the words of 7.1, then the accounts the workbook rests on.
    w.line("What is open");
    for item in open::open_items(cx.rows) {
        w.line(match item.touches {
            Some(touches) => format!("{} {touches}", item.says),
            None => item.says,
        });
    }
    w.gap();

    let listed: Vec<(PlaceKind, &str)> = APART.iter().copied().filter(|(k, _)| apart.contains_key(k)).collect();
    if listed.is_empty() {
        w.line("No payment was left out of the totals for these reasons.");
    } else {
        w.header(&["Not in these totals", "Payments", "Paid out", "Received"]);
        for (kind, label) in listed {
            w.page.text(w.row, 1, label);
            let row = w.row;
            out_in_cells(&mut w, row, &apart[&kind])?;
            w.row += 1;
            if kind == PlaceKind::Moved {
                // Part of the moved payments: the rows do not say which, so each leads to all of them.
                let all = pieces_of(&apart[&kind]);
                for (text, money) in [("of these, between the owner and the business", cx.rows.year.you_and_business), ("on the way at the end of the year", cx.rows.year.on_the_way)] {
                    let row = w.row;
                    w.page.text(row, 1, text);
                    // Said without a sign: which way the money went is not what these lines are about.
                    w.page.number(row, 3, Cell::Money(Money::from_cents(money.cents().saturating_abs())), all.clone());
                    w.row += 1;
                }
            }
        }
    }
    if let Some(twins) = apart.get(&PlaceKind::Twin) {
        let n = twins.len();
        w.line(if n == 1 {
            "1 row is the same payment as a row on another list. It is counted there.".to_owned()
        } else {
            format!("{n} rows are the same payment as a row on another list. They are counted there.")
        });
    }
    w.gap();

    let changed = what_changed(cx, figures)?;
    if !changed.is_empty() {
        w.line("What changed");
        for line in changed {
            w.line(line);
        }
        w.gap();
    }
    w.line("Finding a paper");
    w.line("P12, page 2 means: the file whose name begins with P12 in the packet, page 2.");
    w.gap();
    w.line(mark);
    Ok(PlanSheet { name: name.to_owned(), cells: w.page.cells, headings: 1, widths: vec![60, 14, 16, 16, 34] })
}
