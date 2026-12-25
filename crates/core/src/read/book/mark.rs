//! The mark of an export HARVEST made (`docs/specs/W3-export.md` section 6.3), found again in whatever
//! came back: a workbook, a table of one tab, a text, or a packet.
//!
//! What counts as the mark, and why it cannot be met by accident:
//! - the whole text of a cell is the line, spaces around it aside: `HARVEST export 2025-3, 9f3a21c7`,
//!   with the year, the number of the export without a leading zero, and eight hex digits in lower case
//!   (`Mark::parse`). A sentence that quotes it is no mark, and neither is a formula or a number;
//! - the cell is in the first [`ROWS`] rows of its sheet, where HARVEST writes it (the last heading,
//!   which is never far down) and where a quotation of his own would not be;
//! - on any sheet, hidden or not, since a file of one or two copied tabs must be known as well, and a
//!   program that saves the file again keeps the cells (Excel, LibreOffice and Google do).
//!
//! The eight digits are a hash HARVEST made of its records, so the line is not one a person types.
//! They cannot be checked here: a file from other records, or from another PC, is known by the line
//! alone, and that is what is wanted. Nothing else of the file is looked at, so no name, no property and
//! no date decides.
use super::{Grid, Value};
use crate::{export::Mark, table};
use std::io::Read;

/// The rows of a sheet, or of a table, in which the mark is looked for.
pub const ROWS: u32 = 10;
/// The start of a file that tells a packet: the first entry is always in it, and the rest of the file is
/// never looked at.
pub const HEAD: usize = 4_096;
/// How much of a text is looked at, as for any table (`table::head`).
const TEXT_HEAD: usize = 65_536;
/// The mark in a packet is one line; a longer first entry is not it.
const MARK_BYTES: u64 = 128;

/// The mark in the cells of a workbook.
pub fn mark(grids: &[Grid]) -> Option<Mark> {
    grids.iter().flat_map(|g| &g.cells).filter(|c| c.row <= ROWS && c.value == Value::Words && c.formula.is_none()).find_map(|c| Mark::parse(c.text.trim()))
}

/// The mark in a table of one tab saved as a text (`,`, `;` or tab between its cells), or in a text of
/// which a line is the mark, such as the index of a packet.
pub fn in_table(bytes: &[u8]) -> Option<Mark> {
    let rows = usize::try_from(ROWS).unwrap_or(usize::MAX);
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(TEXT_HEAD)]);
    // A comma is in the line itself, so a plain text is read by its lines before it is read as cells.
    let line = |l: &str| Mark::parse(l.trim().trim_start_matches('\u{feff}'));
    head.lines().take(rows).find_map(line).or_else(|| {
        [',', ';', '\t'].into_iter().find_map(|separator| table::head(bytes, separator, rows).iter().flat_map(|r| &r.cells).find_map(|c| Mark::parse(c.trim())))
    })
}

/// The mark in the first entry of a zip: a packet of HARVEST. Only the first [`HEAD`] bytes are used, so
/// that a zip of any size costs what its first header costs: a header that claims a long name, a long
/// entry, an unknown way of packing or a password is no packet, and nothing it claims is ever unpacked.
pub fn made_by_harvest(zip: &[u8]) -> Option<Mark> {
    let mut head = zip.get(..zip.len().min(HEAD))?;
    let mut entry = zip::read::read_zipfile_from_stream(&mut head).ok()??;
    if entry.name_raw() != crate::export::packet::MARK_NAME.as_bytes() || entry.encrypted() || entry.size() > MARK_BYTES {
        return None;
    }
    let mut line = Vec::new();
    // What it says it is: one more byte than the mark may be shows that it is longer.
    entry.by_ref().take(MARK_BYTES + 1).read_to_end(&mut line).ok()?;
    Mark::parse(std::str::from_utf8(&line).ok()?.trim_end())
}
