//! Bytes to rows of cells. Nothing here knows about money.
use crate::{read::Refusal, rows::Region};
use std::fmt;

/// One row of a table, numbered as a spreadsheet shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct Record {
    pub number: u32,
    pub cells: Vec<String>,
}

impl fmt::Debug for Record {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Record({}: {} cells)", self.number, self.cells.len())
    }
}

const MAX_BYTES: usize = 20_000_000;
const MAX_ROWS: usize = 200_000;
pub(crate) const MARK: &str = "\u{FEFF}";

/// The region of a cell: page 1, `left` the column and `top` the row, both from 1.
pub(crate) fn cell_region(column: usize, row: u32) -> Region {
    let column = i32::try_from(column).unwrap_or(i32::MAX - 1);
    let row = i32::try_from(row).unwrap_or(i32::MAX - 1);
    Region { page: 1, left: column, top: row, right: column.saturating_add(1), bottom: row.saturating_add(1) }
}

/// # Errors
/// Why the bytes are not a table that can be read without guessing.
pub fn rows(bytes: &[u8]) -> Result<Vec<Record>, Refusal> {
    if bytes.len() > MAX_BYTES {
        return Err(Refusal::TooLarge);
    }
    // Every exporter read here writes UTF-8; a spreadsheet program may not.
    let text = std::str::from_utf8(bytes).map_err(|_| Refusal::Resaved)?;
    parse(text.strip_prefix(MARK).unwrap_or(text), ',', MAX_ROWS)
}

/// At most `limit` rows are kept: one more is `TooLarge`, unless only the head is asked for.
fn parse(text: &str, separator: char, limit: usize) -> Result<Vec<Record>, Refusal> {
    walk(text, separator, limit, false)
}

/// The first `limit` rows, whatever follows them.
fn parse_first(text: &str, separator: char, limit: usize) -> Result<Vec<Record>, Refusal> {
    walk(text, separator, limit, true)
}

fn walk(text: &str, separator: char, limit: usize, stop: bool) -> Result<Vec<Record>, Refusal> {
    let mut records = Vec::new();
    let mut chars = text.chars().peekable();
    let mut number = 0u32;
    while chars.peek().is_some() {
        if records.len() >= limit {
            if stop {
                break;
            }
            return Err(Refusal::TooLarge);
        }
        number += 1;
        let mut cells = Vec::new();
        loop {
            let bad = Refusal::BadTable(cell_region(cells.len() + 1, number));
            let mut cell = String::new();
            let quoted = chars.next_if_eq(&'"').is_some();
            if quoted {
                loop {
                    match chars.next() {
                        None => return Err(Refusal::CutShort),
                        Some('"') if chars.next_if_eq(&'"').is_none() => break,
                        Some(c) => cell.push(c),
                    }
                }
            } else {
                while let Some(c) = chars.next_if(|c| *c != separator && !matches!(c, '\r' | '\n')) {
                    if c == '"' {
                        return Err(bad);
                    }
                    cell.push(c);
                }
            }
            cells.push(cell);
            match chars.next() {
                None | Some('\n') => break,
                Some('\r') if chars.next_if_eq(&'\n').is_some() => break,
                Some(c) if c == separator => {
                    // A separator at the very end has one more, empty, cell after it.
                    if chars.peek().is_none() {
                        cells.push(String::new());
                        break;
                    }
                }
                Some(_) => return Err(bad),
            }
        }
        records.push(Record { number, cells });
    }
    Ok(records)
}

/// The first `count` rows with `separator`, as far as they read. For telling what a file is.
pub(crate) fn head(bytes: &[u8], separator: char, count: usize) -> Vec<Record> {
    let text = String::from_utf8_lossy(&bytes[..bytes.len().min(65_536)]);
    let text = text.strip_prefix(MARK).unwrap_or(&text);
    let mut records = Vec::new();
    // Each pass reads one row more, so a later row that cannot be read hides none before it.
    for limit in 1..=count {
        match parse_first(text, separator, limit) {
            Ok(found) => records = found,
            Err(_) => break,
        }
    }
    records
}

/// No zero byte, and not a PDF.
pub fn looks_like_text(bytes: &[u8]) -> bool {
    !bytes.contains(&0) && !bytes[..bytes.len().min(1_024)].windows(5).any(|w| w == b"%PDF-")
}
