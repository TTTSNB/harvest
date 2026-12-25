//! The printed page beside a payment (`docs/specs/W3-screens.md` section 11): a picture of one
//! page of a PDF, or the rows around one row of a table. Made off the records' thread, which is
//! only asked whether the records name the document. Nothing is written to the disk or a log.
use super::{engine::Intake, pack, take};
use harvest_core::{
    docs::DocError,
    model::{ids::DocumentId, QueryError, State},
    pdf::PdfError,
    read, table,
};
use serde::Serialize;
use serde_json::{json, Value};
use std::panic::{catch_unwind, AssertUnwindSafe};
use tauri::ipc::{InvokeResponseBody, Response};

/// Why there is no picture and no rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum No {
    /// No such document, page or row, or the document is not of this kind.
    NotThere,
    /// The records are closed for an update.
    WrongState,
    DocumentMissing,
    DamagedFile,
    Locked,
    TooBig,
    /// Reading it stopped HARVEST once, so it is not opened again.
    ReaderStopped,
    /// The PDF library did not load.
    PartStopped,
    Io,
    Fault,
}

/// The rows shown to each side of the one asked for.
const AROUND: u32 = 6;
/// What is handed out of a table is bounded, however wide it is or long its cells are.
const COLUMNS: usize = 64;
const CELL: usize = 200;

/// Part of a table: its headings, the number of the first row given (as a spreadsheet counts)
/// and the rows.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Rows {
    pub head: Vec<String>,
    pub first: u32,
    pub rows: Vec<Vec<String>>,
}

impl Intake {
    /// The stored bytes of a document that the records name, and what kind of file it is.
    fn stored(&self, document: &str) -> Result<(&'static str, Vec<u8>), No> {
        let id = DocumentId::parse(document).ok_or(No::NotThere)?;
        let desk = &self.shared.desk;
        let closed = || if desk.shut() { No::WrongState } else { No::Fault };
        if desk.shut() {
            return Err(No::WrongState);
        }
        let asked = id.clone();
        match desk.his(move |m| m.document(&asked)).ok_or_else(closed)? {
            // It may be what crashed the reader, and drawing runs the same library.
            Ok(State::Refused { name, .. }) if name == "reader-stopped" => return Err(No::ReaderStopped),
            Ok(_) => {}
            Err(QueryError::Unknown) => return Err(No::NotThere),
            Err(_) => return Err(No::Fault),
        }
        let sealed = self.shared.docs.get(&id.sha256()).map_err(|e| match e {
            DocError::Missing => No::DocumentMissing,
            DocError::Damaged => No::DamagedFile,
            DocError::TooBig => No::TooBig,
            DocError::Full | DocError::Io => No::Io,
        })?;
        Ok((take::media_type(&sealed.name, &sealed.bytes), sealed.bytes))
    }

    /// The bytes of `Engine::picture` for this page.
    pub fn page_image(&self, document: &str, page: u32, width: u32) -> Result<Vec<u8>, No> {
        let (media, bytes) = self.stored(document)?;
        if media != "application/pdf" {
            return Err(No::NotThere);
        }
        if !self.pages.works() {
            return Err(No::PartStopped);
        }
        let drawn = catch_unwind(AssertUnwindSafe(|| self.pages.picture(&bytes, page, width))).map_err(|_| No::Fault)?;
        match drawn {
            Ok(picture) => picture.ok_or(No::NotThere),
            Err(PdfError::Locked) => Err(No::Locked),
            Err(PdfError::TooLarge) => Err(No::TooBig),
            Err(PdfError::Damaged | PdfError::NoText | PdfError::HiddenText) => Err(No::DamagedFile),
        }
    }

    /// Row `row` of a table and those around it, with no whole account number.
    pub fn table_rows(&self, document: &str, row: u32) -> Result<Rows, No> {
        let (media, bytes) = self.stored(document)?;
        if media != "text/csv" {
            return Err(No::NotThere);
        }
        let records = table::rows(&bytes).map_err(|e| match e {
            read::Refusal::TooLarge => No::TooBig,
            _ => No::DamagedFile,
        })?;
        // A table of no known layout: its first row stands for the headings.
        let at = read::heading_row(&records).unwrap_or(0);
        let head = records.get(at).ok_or(No::NotThere)?;
        let under = &records[at + 1..];
        if !under.iter().any(|r| r.number == row) {
            return Err(No::NotThere);
        }
        let near: Vec<&table::Record> = under.iter().filter(|r| r.number.abs_diff(row) <= AROUND).collect();
        let shown = |cells: &[String]| cells.iter().take(COLUMNS).map(|c| cut(c)).collect();
        Ok(Rows {
            head: shown(&head.cells),
            first: near.first().map_or(row, |r| r.number),
            rows: near.iter().map(|r| shown(&r.cells)).collect(),
        })
    }
}

/// What may stand between the digits of one printed number, up to three of them in a row.
fn is_mark(c: char) -> bool {
    c.is_whitespace() || matches!(c, '-' | '.' | '/' | '_' | '*' | '\u{2010}'..='\u{2015}')
}

/// A cell as the page may have it: what the core cuts everywhere, and before it more, since a cell is
/// any text of a file nobody has read: twelve digits or more with up to three marks between them,
/// in groups of any length. A date and a time are fewer.
pub(super) fn cut(cell: &str) -> String {
    let chars: Vec<char> = cell.chars().collect();
    let digit = |at: usize| chars.get(at).is_some_and(|c| c.is_numeric());
    let mark = |at: usize| chars.get(at).is_some_and(|&c| is_mark(c));
    let mut out = String::new();
    let mut at = 0;
    while at < chars.len() && out.len() <= CELL * 4 {
        if !digit(at) {
            out.push(chars[at]);
            at += 1;
            continue;
        }
        // To the end of the digits and the marks between them.
        let mut end = at + 1;
        loop {
            let marks = (0..3).take_while(|n| mark(end + n)).count();
            if !digit(end + marks) {
                break;
            }
            end += marks + 1;
        }
        let digits: Vec<char> = chars[at..end].iter().copied().filter(|c| c.is_numeric()).collect();
        if digits.len() >= 12 {
            out.push('\u{2026}');
            out.extend(&digits[digits.len() - 4..]);
        } else {
            for part in chars[at..end].split_inclusive(|c| !c.is_numeric()) {
                let mark = part.last().filter(|c| !c.is_numeric());
                let run = &part[..part.len() - usize::from(mark.is_some())];
                if run.len() >= 7 {
                    out.push('\u{2026}');
                    out.extend(&run[run.len() - 4..]);
                } else {
                    out.extend(run);
                }
                out.extend(mark);
            }
        }
        at = end;
    }
    harvest_core::cut::long_numbers(&out).chars().take(CELL).collect()
}

/// A picture goes to the page packed, as one JSON string (`pack.rs`); why there is none, as `{ "code": … }`.
pub fn picture_answer(picture: Result<Vec<u8>, No>) -> Response {
    let text = match picture.and_then(|bytes| pack::answer(&bytes).ok_or(No::Fault)) {
        Ok(packed) => packed,
        Err(code) => json!({ "code": code }).to_string(),
    };
    Response::new(InvokeResponseBody::Json(text))
}

pub fn rows_answer(rows: Result<Rows, No>) -> Value {
    // Text and numbers only: writing them cannot fail.
    match rows {
        Ok(rows) => serde_json::to_value(rows).unwrap_or_default(),
        Err(code) => json!({ "code": code }),
    }
}
