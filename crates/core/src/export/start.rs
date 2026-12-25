//! The first sheet, "Start here" (`W3-export` 7.2; task A5): what this is, which year, made when,
//! what is open, and what is not in the totals, in plain sentences for someone who has never seen
//! HARVEST. Every line is made from the rows; none is said that the rows do not make true. No tax
//! advice and no blame.
use super::{
    builtin::{Block, TOTAL},
    open::{self, dollars, day_year},
    plan::{out_in, pieces_of, sum, Ctx, Page},
    Area, At, Cell, CellAt, ExportError, Figure, From as Trace, Layout, Look, Of, Piece, PlaceKind, PlanSheet,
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

/// Rows, one after the other, each with the look it is given.
struct Writer {
    page: Page,
    row: u32,
    looks: Vec<(u32, Look)>,
}

impl Writer {
    fn line(&mut self, text: impl Into<String>) -> u32 {
        self.page.text(self.row, 1, text);
        self.row += 1;
        self.row - 1
    }

    fn looked(&mut self, look: Look, text: impl Into<String>) -> u32 {
        self.looks.push((self.row, look));
        self.line(text)
    }

    fn gap(&mut self) {
        self.row += 1;
    }

    /// The headings of a table, the first in the first column.
    fn header(&mut self, words: &[&str]) {
        self.looks.push((self.row, Look::Head));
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

/// "1 line", "3 lines": a payment split over two categories is one payment and two lines.
fn lines_of(n: u32) -> String {
    if n == 1 { "1 line".to_owned() } else { format!("{n} lines") }
}

/// A table of the categories of one kind: each with its lines and its total as a link to its sheet,
/// and the sum of them. A sentence under it says if a total is below zero, in the words of its kind.
fn table(w: &mut Writer, title: &str, none: &str, all: &str, below: &str, blocks: &[&Block<'_>]) -> Result<(), ExportError> {
    if blocks.is_empty() {
        w.line(none);
        return Ok(());
    }
    w.header(&[title, "Lines", "Total"]);
    let first = w.row;
    for b in blocks {
        let row = w.row;
        // The name of its sheet: two categories of one name are two lines that can be told apart.
        w.page.text(row, 1, b.sheet_name.clone());
        w.page.number(row, 2, Cell::Count(count(b.pieces.len())?), pieces_of(&b.pieces));
        w.page.number(row, 3, Cell::Link { sheet: b.index, at: TOTAL, is: b.total }, Trace::Cells(vec![CellAt { sheet: b.index, at: TOTAL }]));
        w.row += 1;
    }
    let row = w.row;
    let every: Vec<&Piece> = blocks.iter().flat_map(|b| b.pieces.iter().copied()).collect();
    w.looks.push((row, Look::Total));
    w.page.text(row, 1, all);
    w.page.number(row, 2, Cell::Count(count(every.len())?), pieces_of(&every));
    let cells = (first..row).map(|r| CellAt { sheet: 0, at: At { row: r, column: 3 } }).collect();
    let area = Area { from: At { row: first, column: 3 }, to: At { row: row - 1, column: 3 } };
    w.page.number(row, 3, Cell::Sum { areas: vec![area], is: sum(blocks.iter().map(|b| b.total))? }, Trace::Cells(cells));
    w.row += 1;
    if blocks.iter().any(|b| b.total.cents() < 0) {
        w.line(below);
    }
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
pub(super) fn what_changed(cx: &Ctx<'_>, blocks: &[Block<'_>], now: &[Figure]) -> Vec<String> {
    let Some(last) = &cx.rows.last else { return Vec::new() };
    // Never a day the records do not know: else the number of the export says which it is.
    let lead = match last.day {
        Some(day) => format!("the export of {}", day_year(day)),
        None => format!("the last export (number {})", last.number),
    };
    let figure = |of: &[Figure], target: &Of| of.iter().find(|f| f.of == *target).map(|f| (f.count, f.amount));
    let mut lines = Vec::new();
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
        // As its sheet is called where it has one, so that two of one name are told apart.
        let name = match (blocks.iter().find(|b| b.id == c), cx.rows.categories.iter().find(|x| x.0 == *c)) {
            (Some(b), _) => b.sheet_name.as_str(),
            (None, Some(x)) => x.1.as_str(),
            (None, None) => "A category that is no longer in the list",
        };
        match (figure(&last.figures, &of), figure(now, &of)) {
            (Some(was), Some(is)) if was != is => lines.push(format!("{name} was {} ({}), is {} ({}).", signed(was.1), lines_of(was.0), signed(is.1), is.0)),
            (Some(was), None) => lines.push(format!("{name} had {} ({}) and has none now.", signed(was.1), lines_of(was.0))),
            (None, Some(is)) => lines.push(format!("{name} is new: {} ({}).", signed(is.1), lines_of(is.0))),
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
            lines.push(format!("{label}: {} {word}.", if n == 1 { "1 payment".to_owned() } else { format!("{n} payments") }));
        } else if was.1 != is.1 {
            lines.push(format!("{label}: the same number of payments, but the sum is different."));
        }
    }
    if lines.is_empty() {
        vec![format!("No figure has changed since {lead}.")]
    } else {
        std::iter::once(format!("Since {lead}:")).chain(lines).collect()
    }
}

/// The one line that says whether the figures are final: how many things are open, counted as the
/// dialog of section 9 counts them, and how many payments are in no total for want of a sorting.
fn status(cx: &Ctx<'_>, unsorted: usize) -> String {
    let open = open::open_count(cx.rows);
    if open == 0 {
        return "Nothing is open for the accounts listed below.".to_owned();
    }
    let things = if open == 1 { "1 thing is open. It is".to_owned() } else { format!("{open} things are open. They are") };
    let mut out = format!("Not final: {things} listed below under \"What is open\".");
    match unsorted {
        0 => {}
        1 => out.push_str(" 1 payment is not sorted and is in no total."),
        n => out.push_str(&format!(" {n} payments are not sorted and are in no total.")),
    }
    out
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
    unsorted: usize,
    papers: bool,
    figures: &[Figure],
) -> Result<PlanSheet, ExportError> {
    let mark = cx.asked.mark.text();
    let mut w = Writer { page: Page::default(), row: 1, looks: Vec::new() };
    w.looked(Look::Title, format!("{} payments by category, for the accountant", cx.asked.year));
    w.page.text(1, 5, mark.clone());
    w.line(format!("Made on {} with HARVEST, a program the owner uses to sort bank and card statements.", day_year(cx.asked.today)));
    w.looked(Look::Status, status(cx, unsorted));
    w.gap();

    w.looked(Look::Section, "Totals");
    let of_kind = |kind: CategoryKind| blocks.iter().filter(|b| b.kind == kind).collect::<Vec<_>>();
    table(&mut w, "Income", "No payment is sorted as income.", "All income", "A total below zero: more was paid back than came in.", &of_kind(CategoryKind::Income))?;
    w.gap();
    table(&mut w, "Costs", "No payment is sorted as a cost.", "All costs", "A total below zero: more came back than was paid.", &of_kind(CategoryKind::Expense))?;
    w.gap();

    let own = of_kind(CategoryKind::NotCounted);
    if !own.is_empty() {
        w.header(&["Kept apart: not in income or costs", "Lines", "Paid out", "Received"]);
        let first = w.row;
        for b in &own {
            w.page.text(w.row, 1, b.sheet_name.clone());
            let row = w.row;
            out_in_cells(&mut w, row, &b.pieces)?;
            w.row += 1;
        }
        let row = w.row;
        let every: Vec<&Piece> = own.iter().flat_map(|b| b.pieces.iter().copied()).collect();
        w.looks.push((row, Look::Total));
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
    w.looked(Look::Section, "What is open");
    for item in open::open_items(cx.rows) {
        w.line(match item.touches {
            Some(touches) => format!("{} {touches}", item.says),
            None => item.says,
        });
    }
    w.gap();

    let listed: Vec<(PlaceKind, &str)> = APART.iter().copied().filter(|(k, _)| apart.contains_key(k)).collect();
    w.looked(Look::Section, "Not in these totals");
    if listed.is_empty() {
        w.line("No payment was left out of the totals for these reasons.");
    } else {
        w.header(&["Why", "Lines", "Paid out", "Received"]);
        for (kind, label) in listed {
            w.page.text(w.row, 1, label);
            let row = w.row;
            out_in_cells(&mut w, row, &apart[&kind])?;
            w.row += 1;
            if kind == PlaceKind::Moved {
                // Part of the moved payments: the rows do not say which, so each leads to all of them.
                // A line of nothing is not said; the others stand on their own side.
                let all = pieces_of(&apart[&kind]);
                for (text, money) in [("of these, between the owner and the business", cx.rows.year.you_and_business), ("on the way at the end of the year", cx.rows.year.on_the_way)] {
                    if money.cents() == 0 {
                        continue;
                    }
                    let row = w.row;
                    w.page.text(row, 1, text);
                    let (column, size) = if money.cents() < 0 { (4, -money) } else { (3, money) };
                    w.page.number(row, column, Cell::Money(size), all.clone());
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

    let changed = what_changed(cx, blocks, figures);
    if !changed.is_empty() {
        w.looked(Look::Section, "What changed since the last export");
        for line in changed {
            w.line(line);
        }
        w.gap();
    }
    w.looked(Look::Section, "How to read this workbook");
    if !blocks.is_empty() {
        w.line("Each category has a sheet: one line for each payment, its total at the top.");
        w.line("A payment shared between categories has a line on each sheet, with the whole payment beside it.");
    }
    if unsorted > 0 {
        w.line(if cx.asked.only_sums {
            "The sheet \"Not sorted\" gives only their number and sum. The owner has the list."
        } else {
            "The sheet \"Not sorted\" lists the payments that are not sorted yet."
        });
    }
    if papers {
        w.line("The sheet \"Papers\" lists the files behind the figures.");
    }
    w.line("P12, page 2 means: the file whose name begins with P12 in the packet of papers, page 2.");
    w.line(match Layout::Own {
        Layout::Own => "Layout: HARVEST's own.",
    });
    w.gap();
    w.line(mark);
    Ok(PlanSheet {
        name: name.to_owned(),
        cells: w.page.cells,
        headings: 1,
        widths: vec![62, 10, 14, 14, 4],
        wrap: vec![1],
        numbers: vec![2, 3, 4],
        looks: w.looks,
        print_columns: 4,
        ..Default::default()
    })
}
