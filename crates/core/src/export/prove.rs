//! Reading the files back against the plan (task A6; `docs/specs/W3-export.md` section 11).
//!
//! The finished bytes are opened with `read::book::open`, the reader of past workbooks, which reads
//! with a library other than the writer's; every cell is then compared with the plan to the cent.
//! Nothing here is shared with `xlsx.rs`: what the writer does to a text, how it names a cell and what
//! it writes for a formula are written out again, so that a mistake of the writer is not repeated by
//! the proof. A refusal says which kind of cell was wrong and never what it held.
//!
//! The reader gives each cell its value, its text and its formula, not how it is shown, so what this
//! cannot see is the looks: number formats, widths, wrapping, freezing and printing, and whether a
//! day was stored as a number or as the text of the same day.
use super::{At, Cell, ExportError, Mark, Plan, PlanCell};
use crate::read::book::{open, Cell as Read, Value, Work};
use std::{collections::BTreeMap, io::Cursor, io::Read as _};

/// The cells of one sheet as the file has them, by row and column.
type Index<'a> = BTreeMap<(u32, u32), &'a Read>;

/// The longest the properties of a workbook are: it holds the mark and little else.
const MAX_PROPERTIES: u64 = 65_536;
/// What a cell holds at most, and what a longer text is cut to (with "…").
const MAX_TEXT: usize = 1_000;

fn no<T>(why: &'static str) -> Result<T, ExportError> {
    Err(ExportError::Check(why))
}

/// Proves that `bytes` are the workbook of `plan`: the sheets, in their order and with their names; the
/// mark on every sheet and in the properties; and every cell, to the cent: its kind, its text or
/// amount or day, and for a product, a sum or a link its formula, its stored result and what the cells
/// it names come to when added again.
///
/// # Errors
/// [`ExportError::Check`], with the kind of the first thing that differs and nothing of what it holds.
pub fn prove(plan: &Plan, bytes: &[u8]) -> Result<(), ExportError> {
    let grids = open(bytes, &mut Work::default()).or_else(|_| no("the file cannot be opened"))?;
    let same = grids.len() == plan.sheets.len() && grids.iter().zip(&plan.sheets).all(|(g, s)| g.name == s.name && !g.hidden);
    if plan.sheets.is_empty() || !same {
        return no("the sheets");
    }
    // The mark first: a file without it is no export of this plan whatever else is right.
    if !grids.iter().all(|g| g.cells.iter().any(|c| Mark::parse(&c.text) == Some(plan.mark))) || !property_holds(bytes, plan.mark) {
        return no("the mark");
    }
    let mut indexes = Vec::with_capacity(grids.len());
    for grid in &grids {
        // A place held twice leaves a cell more than the plan has, and that is refused below.
        indexes.push(grid.cells.iter().map(|c| ((c.row, c.column), c)).collect::<Index<'_>>());
    }
    // Every cell as itself first, so that a refusal names the cell that is wrong and not the total that
    // is wrong because of it; then the formulas, added again from what the file holds.
    let mut content = vec![0; plan.sheets.len()];
    for (number, sheet) in plan.sheets.iter().enumerate() {
        for planned in &sheet.cells {
            content[number] += usize::from(cell(plan, planned, number, &indexes)?);
        }
    }
    // What the file holds that the plan does not: a row too many, or one cell.
    if content.iter().zip(&grids).any(|(planned, grid)| *planned != grid.cells.len()) {
        return no("a cell too many");
    }
    // A product, then the sums of products, then the links to them: the first wrong one is named.
    for rank in 0..3 {
        for (number, sheet) in plan.sheets.iter().enumerate() {
            for planned in sheet.cells.iter().filter(|c| rank_of(&c.cell) == rank) {
                added_again(planned, number, &indexes)?;
            }
        }
    }
    Ok(())
}

fn rank_of(cell: &Cell) -> u8 {
    match cell {
        Cell::Link { .. } => 2,
        Cell::Sum { .. } => 1,
        _ => 0,
    }
}

/// Whether the property of the file that holds the mark holds this one. A zip that cannot be read
/// again holds nothing.
fn property_holds(bytes: &[u8], mark: Mark) -> bool {
    let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(bytes)) else { return false };
    let Ok(part) = zip.by_name("docProps/custom.xml") else { return false };
    let mut text = Vec::new();
    // A part cut at the limit has not the whole mark, or it does not close.
    part.take(MAX_PROPERTIES).read_to_end(&mut text).is_ok() && String::from_utf8_lossy(&text).contains(&format!(">{}<", mark.text()))
}

/// What a text is when a cell holds it: what XML cannot hold and the marks that turn the writing are
/// gone, a line end is one character, and over 1,000 characters it is cut, the last being "…".
fn text_as_held(text: &str) -> String {
    let forbidden = |c: char| {
        (c < ' ' && !matches!(c, '\t' | '\n' | '\r'))
            || matches!(c, '\u{fffe}' | '\u{ffff}' | '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
    };
    let kept: String = text.chars().filter(|&c| !forbidden(c)).collect::<String>().replace("\r\n", "\n").replace('\r', "\n");
    if kept.chars().count() <= MAX_TEXT {
        return kept;
    }
    let mut cut: String = kept.chars().take(MAX_TEXT - 1).collect();
    cut.push('\u{2026}');
    cut
}

/// `A1`, `AB12`.
fn address(at: At) -> String {
    let mut letters = Vec::new();
    let mut n = at.column;
    while n > 0 {
        letters.push(char::from(b'A' + u8::try_from((n - 1) % 26).unwrap_or(0)));
        n = (n - 1) / 26;
    }
    letters.reverse();
    format!("{}{}", letters.into_iter().collect::<String>(), at.row)
}

/// The cents of a cell that holds an amount that is whole to the cent.
fn cents_of(cell: &Read) -> Option<i64> {
    match cell.value {
        Value::Money { cents, rough: false, .. } => Some(cents.cents()),
        _ => None,
    }
}

/// Compares one cell of the plan with the file. Returns whether the file must hold a cell there: a
/// text that is only blank is held as none.
fn cell(plan: &Plan, planned: &PlanCell, number: usize, indexes: &[Index<'_>]) -> Result<bool, ExportError> {
    let index = &indexes[number];
    let found = index.get(&(planned.at.row, planned.at.column)).copied();
    let present = || found.map_or_else(|| no("a cell is missing"), Ok);
    match &planned.cell {
        Cell::Text(text) => return text_cell(found, text),
        Cell::Money(m) => plain(present()?, cents_of(present()?) == Some(m.cents()), "an amount")?,
        Cell::Count(n) => plain(present()?, cents_of(present()?) == Some(i64::from(*n) * 100), "a count")?,
        Cell::Day(d) => plain(present()?, present()?.value == Value::Day(*d), "a day")?,
        Cell::Product { price, times, is } => {
            formula(present()?, &format!("{}*{}", address(*price), address(*times)), is.cents(), "a product's formula", "a product's result")?
        }
        Cell::Sum { areas, is } => {
            let named: Vec<String> = areas.iter().map(|a| format!("{}:{}", address(a.from), address(a.to))).collect();
            formula(present()?, &format!("SUM({})", named.join(",")), is.cents(), "a sum's formula", "a sum's result")?
        }
        Cell::Link { sheet, at, is } => {
            let Some(other) = plan.sheets.get(*sheet) else { return no("a link's formula") };
            formula(present()?, &format!("'{}'!{}", other.name.replace('\'', "''"), address(*at)), is.cents(), "a link's formula", "a link's result")?;
        }
    }
    Ok(true)
}

/// A text: held as the writer holds it, and no formula. A text that is only blank is held as none.
fn text_cell(found: Option<&Read>, text: &str) -> Result<bool, ExportError> {
    let wanted = text_as_held(text);
    if wanted.trim().is_empty() {
        return if found.is_some() { no("a cell too many") } else { Ok(false) };
    }
    let found = found.map_or_else(|| no("a cell is missing"), Ok)?;
    if found.formula.is_some() {
        return no("a text that is a formula");
    }
    // A day written as words reads as a day, with the same text; the words are what is compared.
    if !matches!(found.value, Value::Words | Value::Day(_)) || found.text != wanted {
        return no("a text");
    }
    Ok(true)
}

/// A number or a day: no formula, and the value the plan has.
fn plain(found: &Read, right: bool, kind: &'static str) -> Result<(), ExportError> {
    if found.formula.is_some() {
        return no("a figure that is a formula");
    }
    if right { Ok(()) } else { no(kind) }
}

/// A formula as the file has it: its text, and the result it stores.
fn formula(found: &Read, text: &str, is: i64, wrong_formula: &'static str, wrong_result: &'static str) -> Result<(), ExportError> {
    if found.formula.as_deref() != Some(text) {
        return no(wrong_formula);
    }
    if cents_of(found) == Some(is) { Ok(()) } else { no(wrong_result) }
}

/// What a formula comes to when the cells it names are added again from the file, as a program that
/// opens it would.
fn added_again(planned: &PlanCell, number: usize, indexes: &[Index<'_>]) -> Result<(), ExportError> {
    let index = &indexes[number];
    match &planned.cell {
        Cell::Product { price, times, is } => {
            let held = |at: At| index.get(&(at.row, at.column)).copied().and_then(cents_of);
            let (Some(price), Some(times)) = (held(*price), held(*times)) else { return no("a product added again") };
            // Cents times a count in hundredths, to the nearest cent, half away from zero.
            let whole = i128::from(price) * i128::from(times);
            let again = (whole.abs() + 50) / 100 * whole.signum();
            if again == i128::from(is.cents()) { Ok(()) } else { no("a product added again") }
        }
        Cell::Sum { areas, is } => {
            let mut again: i64 = 0;
            for area in areas {
                let rows = (area.from.row, 0)..=(area.to.row, u32::MAX);
                for held in index.range(rows).filter(|(&(_, c), _)| (area.from.column..=area.to.column).contains(&c)).map(|(_, held)| held) {
                    // A text is not added, as in the program that opens the file; a day or a figure that
                    // is not whole to the cent is no amount.
                    match (held.value, cents_of(held)) {
                        (Value::Words, _) => {}
                        (_, Some(cents)) => again = again.checked_add(cents).map_or_else(|| no("a sum added again"), Ok)?,
                        _ => return no("a sum added again"),
                    }
                }
            }
            if again == is.cents() { Ok(()) } else { no("a sum added again") }
        }
        Cell::Link { sheet, at, is } => {
            // The total it points to, as the file holds it.
            let target = indexes.get(*sheet).and_then(|i| i.get(&(at.row, at.column)).copied()).and_then(cents_of);
            if target == Some(is.cents()) { Ok(()) } else { no("a link's total") }
        }
        Cell::Text(_) | Cell::Money(_) | Cell::Count(_) | Cell::Day(_) => Ok(()),
    }
}
