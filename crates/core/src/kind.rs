//! What a file is, from its bytes. It only sorts and labels: every reader decides again from the bytes.
use crate::read::book::mark;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kind {
    pub media_type: &'static str,
    pub class: Class,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Stored and read.
    ReadNow,
    /// Stored; waits for its reader.
    Later,
    /// Stored and shown as not readable: nothing is dropped.
    Unknown,
    /// Stays where it is, listed with the reason.
    NotTaken(NotTaken),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotTaken { Empty, Archive, Program, Shortcut, GoogleLink, OwnPacket }

/// A workbook: told by its parts, and read for the labels of a past year.
pub const WORKBOOK: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
/// The old Office form, which a password-protected workbook shares. It is read only to say what to do.
pub const OLD_OFFICE: &str = "application/x-ole-storage";

pub fn of(bytes: &[u8]) -> Kind {
    use Class::{Later, ReadNow, Unknown};
    let kind = |class, media_type| Kind { class, media_type };
    let not = |why, media_type| kind(Class::NotTaken(why), media_type);
    let starts = |magic: &[u8]| bytes.starts_with(magic);
    if bytes.is_empty() {
        return not(NotTaken::Empty, "application/octet-stream");
    }
    // What says so at its first byte, before the search for a PDF: a picture may carry that text.
    if starts(b"\xff\xd8\xff") {
        kind(Later, "image/jpeg")
    } else if starts(b"\x89PNG\r\n\x1a\n") {
        kind(Later, "image/png")
    } else if starts(b"II*\0") || starts(b"MM\0*") {
        kind(Later, "image/tiff")
    } else if starts(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        kind(Later, "image/webp")
    } else if starts(b"GIF87a") || starts(b"GIF89a") {
        kind(Later, "image/gif")
    } else if heif(bytes) {
        kind(Later, "image/heic")
    } else if starts(b"\xd0\xcf\x11\xe0") {
        kind(ReadNow, OLD_OFFICE)
    } else if starts(b"PK\x03\x04") || starts(b"PK\x05\x06") || starts(b"PK\x07\x08") {
        // By its first entry alone: the rest of a packet is never looked at (`read::book::mark`).
        if mark::made_by_harvest(bytes).is_some() {
            return not(NotTaken::OwnPacket, "application/zip");
        }
        match office(bytes) {
            Some(media_type) => kind(if media_type == WORKBOOK { ReadNow } else { Later }, media_type),
            None => not(NotTaken::Archive, "application/zip"),
        }
    } else if starts(b"Rar!\x1a\x07") {
        not(NotTaken::Archive, "application/vnd.rar")
    } else if starts(b"7z\xbc\xaf\x27\x1c") {
        not(NotTaken::Archive, "application/x-7z-compressed")
    } else if starts(b"MZ") {
        not(NotTaken::Program, "application/x-msdownload")
    } else if starts(&SHORTCUT) {
        not(NotTaken::Shortcut, "application/x-ms-shortcut")
    } else if bytes[..bytes.len().min(1_024)].windows(5).any(|w| w == b"%PDF-") {
        kind(ReadNow, "application/pdf")
    } else if !bytes.contains(&0) {
        kind(Later, "text/plain")
    } else {
        kind(Unknown, "application/octet-stream")
    }
}

/// The first 20 bytes of a Windows link: its length and its class identifier.
const SHORTCUT: [u8; 20] = [0x4c, 0, 0, 0, 1, 0x14, 2, 0, 0, 0, 0, 0, 0xc0, 0, 0, 0, 0, 0, 0, 0x46];

/// A `ftyp` box naming a still or moving picture, as its main brand or a compatible one.
fn heif(bytes: &[u8]) -> bool {
    let Some(size) = bytes.first_chunk::<4>().map(|b| u32::from_be_bytes(*b) as usize) else { return false };
    if bytes.get(4..8) != Some(b"ftyp") {
        return false;
    }
    let brands = bytes.get(8..size.min(bytes.len())).unwrap_or_default();
    // The second group of four is a version number, not a brand.
    brands.as_chunks::<4>().0.iter().enumerate().any(|(i, b)| i != 1 && matches!(b, b"heic" | b"heix" | b"hevc" | b"mif1" | b"msf1"))
}

fn number(bytes: &[u8], at: usize, width: usize) -> Option<usize> {
    let field = bytes.get(at..at.checked_add(width)?)?;
    Some(field.iter().rev().fold(0, |n, b| n << 8 | usize::from(*b)))
}

/// A workbook or a document, told by the names in the zip's central directory.
fn office(bytes: &[u8]) -> Option<&'static str> {
    // The end record is 22 bytes and may be followed by a comment of at most 65,535.
    let lowest = bytes.len().saturating_sub(22 + 0xffff);
    let end = (lowest..bytes.len().saturating_sub(21)).rev().find(|at| bytes[*at..].starts_with(b"PK\x05\x06"))?;
    let (count, mut at) = (number(bytes, end + 10, 2)?, number(bytes, end + 16, 4)?);
    let (mut types, mut sheet, mut document) = (false, false, false);
    for _ in 0..count {
        if !bytes.get(at..)?.starts_with(b"PK\x01\x02") {
            return None;
        }
        let (name, extra, comment) = (number(bytes, at + 28, 2)?, number(bytes, at + 30, 2)?, number(bytes, at + 32, 2)?);
        let text = bytes.get(at + 46..at + 46 + name)?;
        types |= text == b"[Content_Types].xml";
        sheet |= text.starts_with(b"xl/");
        document |= text.starts_with(b"word/");
        at = at.checked_add(46 + name + extra + comment)?;
    }
    match (types, sheet, document) {
        (true, true, _) => Some(WORKBOOK),
        (true, _, true) => Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document"),
        _ => None,
    }
}

/// The one kind decided by name, before the file is opened: it holds only a link, and opening it
/// on Google's drive may fail.
pub fn of_name(name: &str) -> Option<Kind> {
    let (_, ending) = name.rsplit_once('.')?;
    let link = ["gsheet", "gdoc", "gslides", "gform", "gdraw"].iter().any(|e| ending.eq_ignore_ascii_case(e));
    link.then_some(Kind { media_type: "application/octet-stream", class: Class::NotTaken(NotTaken::GoogleLink) })
}
