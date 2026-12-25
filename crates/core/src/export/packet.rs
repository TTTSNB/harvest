//! The complete packet of papers (`docs/specs/W3-export.md` section 5, task A7): one zip with every
//! paper of a year, in folders, each with the number the workbook gives it.
//!
//! The bytes are his: a paper goes in as the hash it was stored under says, or not at all. A name is
//! made for Windows, not for the PC that writes it (5.3). A packet that fails, or is stopped, is
//! emptied again, so that nothing is left that opens as a zip. The same plan gives the same bytes: no
//! clock, no user name, no path of this PC.
use super::{Entry, ExportError, LeftOut, Packet, Papers, Plan, PlanPaper};
use crate::{docs::DocError, model::{ids::DocumentId, lit::Time}};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs::File,
    io::{self, Cursor, Read, Seek, SeekFrom, Write},
    mem::ManuallyDrop,
};
use zip::{result::ZipError, write::SimpleFileOptions, CompressionMethod, DateTime, System, ZipArchive, ZipWriter};

/// Papers are written, and Stop is looked at, in pieces of this size.
const PIECE: usize = 1 << 20;
/// The first entry: the mark of section 6.3, and nothing else.
const MARK_NAME: &str = "harvest-export.txt";
/// The last entry: what really went in.
const INDEX_NAME: &str = "Index of papers.txt";
/// What Windows can unpack: the part of a name before its ending, a folder, the whole path.
const STEM_CHARS: usize = 80;
const FOLDER_CHARS: usize = 40;
const PATH_UNITS: usize = 160;
/// A shorter folder name, for a path that would else leave the paper no room.
const SHORT_FOLDER_CHARS: usize = 12;
/// Room kept for " (12)" behind a name, and for " (2)" behind a folder.
const TWIN_ROOM: usize = 7;
const FOLDER_TWIN_ROOM: usize = 4;
/// The first and the last second a zip can say.
const FIRST_SECOND: i64 = 315_532_800;
const LAST_SECOND: i64 = 4_354_819_198;

/// Where the packet is written: a file (opened for reading and writing, and empty), or in the tests
/// something that can fail.
pub trait Sink: Read + Write + Seek {
    /// Takes back everything written, so that nothing is left that opens as a zip.
    ///
    /// # Errors
    /// Why it could not be emptied.
    fn wipe(&mut self) -> io::Result<()>;
}

impl Sink for File {
    fn wipe(&mut self) -> io::Result<()> {
        self.set_len(0)?;
        self.rewind()
    }
}

impl Sink for Cursor<Vec<u8>> {
    fn wipe(&mut self) -> io::Result<()> {
        *self = Cursor::new(Vec::new());
        Ok(())
    }
}

/// Writes the complete packet into `out`, which must be opened for reading and writing: the zip is
/// read again to its end before this says it is whole. `leave_out` names papers that stay out
/// although the plan has them in; `step(done, of)` is asked before every piece and answers `false`
/// to stop.
///
/// # Errors
/// `Stopped`, `Full` (no room left), `Place` (the file cannot be written or read), `Check` (what was
/// written does not read back), `Fault` (the zip writer refused an entry). Whatever the error, `out`
/// is emptied first.
pub fn write(
    plan: &Plan,
    leave_out: &BTreeSet<DocumentId>,
    from: &dyn Papers,
    mut out: File,
    step: &dyn Fn(u32, u32) -> bool,
) -> Result<Packet, ExportError> {
    write_to(plan, leave_out, from, &mut out, step)
}

/// `write`, into any `Sink`.
///
/// # Errors
/// As `write`.
pub fn write_to<W: Sink>(
    plan: &Plan,
    leave_out: &BTreeSet<DocumentId>,
    from: &dyn Papers,
    out: &mut W,
    step: &dyn Fn(u32, u32) -> bool,
) -> Result<Packet, ExportError> {
    let made = assemble(plan, leave_out, from, out, step);
    if made.is_err() {
        // If even this fails the end of the zip is not there, or the disk is gone: nothing opens.
        let _ = out.wipe();
    }
    made
}

/// What an entry of the zip must read back as.
struct Expect {
    name: String,
    size: u64,
}

fn assemble<W: Sink>(
    plan: &Plan,
    leave_out: &BTreeSet<DocumentId>,
    from: &dyn Papers,
    out: &mut W,
    step: &dyn Fn(u32, u32) -> bool,
) -> Result<Packet, ExportError> {
    // A `ZipWriter` that is dropped writes the end of the zip, and so makes a stopped or failed packet
    // look whole for a moment. On an error it is left as it is (a few bytes of memory), and `out` is
    // emptied by the caller.
    let mut zip = ManuallyDrop::new(ZipWriter::new(Gate { inner: &mut *out, dead: false }));
    let (expect, missing) = fill(&mut zip, plan, leave_out, from, step)?;
    ManuallyDrop::into_inner(zip).finish().map_err(zip_error)?;
    let (bytes, hash) = read_back(out, &expect)?;
    Ok(Packet { entries: u32::try_from(expect.len()).unwrap_or(u32::MAX), bytes, hash, missing })
}

/// A paper that went in.
struct Written {
    number: u32,
    path: String,
    size: usize,
    hash: [u8; 32],
}

/// What the zip writer writes to. After the first error it takes in what it is given and keeps none of
/// it: when the end of the zip cannot be written the writer tries once more as it is dropped, and
/// prints the failure to the error output, which says nothing the caller has not been told.
struct Gate<'a, W: Write + Seek> {
    inner: &'a mut W,
    dead: bool,
}

impl<W: Write + Seek> Write for Gate<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if self.dead {
            return Ok(buf.len());
        }
        self.inner.write(buf).inspect_err(|_| self.dead = true)
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.dead { Ok(()) } else { self.inner.flush() }
    }
}

impl<W: Write + Seek> Seek for Gate<'_, W> {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        if self.dead {
            return Ok(0);
        }
        self.inner.seek(to).inspect_err(|_| self.dead = true)
    }
}

fn fill<W: Write + Seek>(
    zip: &mut ZipWriter<Gate<'_, W>>,
    plan: &Plan,
    leave_out: &BTreeSet<DocumentId>,
    from: &dyn Papers,
    step: &dyn Fn(u32, u32) -> bool,
) -> Result<(Vec<Expect>, Vec<DocumentId>), ExportError> {
    let made = zip_time(plan.made);
    let total = count(plan.papers.iter().filter(|p| matches!(p.entry, Entry::In(_)) && !leave_out.contains(&p.document)).count());
    let mut expect = Vec::new();
    let mut put = |zip: &mut ZipWriter<Gate<'_, W>>, name: &str, packed: bool, body: &[u8], done: u32| -> Result<(), ExportError> {
        let large = u64::try_from(body.len()).map_or(true, |n| n >= u64::from(u32::MAX));
        let options = SimpleFileOptions::default()
            .compression_method(if packed { CompressionMethod::Deflated } else { CompressionMethod::Stored })
            .last_modified_time(made)
            // One system and one mode, or the bytes would say which PC wrote them.
            .system(System::Unix)
            .unix_permissions(0o644)
            .large_file(large);
        zip.start_file(name, options).map_err(zip_error)?;
        if body.is_empty() && !step(done, total) {
            return Err(ExportError::Stopped);
        }
        for piece in body.chunks(PIECE) {
            if !step(done, total) {
                return Err(ExportError::Stopped);
            }
            zip.write_all(piece).map_err(|e| io_error(&e))?;
        }
        expect.push(Expect { name: name.to_owned(), size: body.len() as u64 });
        Ok(())
    };
    let mark = plan.mark.text();
    put(zip, MARK_NAME, false, mark.as_bytes(), 0)?;
    let mut names = Names::new();
    let (mut done, mut written, mut not_in, mut missing) = (0, Vec::new(), Vec::new(), Vec::new());
    for p in &plan.papers {
        let number = match p.entry {
            Entry::Out { why, number } => {
                let who = number.map_or_else(|| "A paper without a number".to_owned(), |n| format!("P{n}"));
                not_in.push(format!("{who}: \"{}\". {}", scrub(&p.name), left_out(why)));
                continue;
            }
            Entry::In(n) if leave_out.contains(&p.document) => {
                not_in.push(format!("A paper left out, P{n}."));
                continue;
            }
            Entry::In(n) => n,
        };
        // Stop is asked before the paper too, so that a paper that is lost does not hide it.
        if !step(done, total) {
            return Err(ExportError::Stopped);
        }
        match open(from, p) {
            Err(why) => {
                not_in.push(format!("P{number}: \"{}\". The stored copy could not be opened: {why}.", scrub(&p.name)));
                missing.push(p.document.clone());
            }
            Ok((bytes, hash)) => {
                let path = names.paper(&p.folder, number, &p.name, &p.media);
                put(zip, &path, packs(&p.media), &bytes, done)?;
                written.push(Written { number, path, size: bytes.len(), hash });
            }
        }
        done += 1;
    }
    if !step(total, total) {
        return Err(ExportError::Stopped);
    }
    let index = index_text(plan, &written, &not_in);
    put(zip, INDEX_NAME, false, index.as_bytes(), total)?;
    Ok((expect, missing))
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// One paper, from the shelf, and only if it is the one that was stored. It is dropped by the caller
/// before the next is asked for.
fn open(from: &dyn Papers, p: &PlanPaper) -> Result<(Vec<u8>, [u8; 32]), &'static str> {
    let bytes = from.get(&p.document).map_err(|e| match e {
        DocError::Missing => "it is not there",
        DocError::Damaged => "it is damaged",
        DocError::TooBig => "it is too large",
        DocError::Full | DocError::Io => "it could not be read",
    })?;
    let hash: [u8; 32] = Sha256::digest(&bytes).into();
    (stored_hash(&p.document) == Some(hash)).then_some((bytes, hash)).ok_or("it is not the file that was stored")
}

/// The hash a document is stored under: its id ends in it.
fn stored_hash(d: &DocumentId) -> Option<[u8; 32]> {
    let hex = d.as_str().rsplit('/').next()?;
    let digit = |b: u8| char::from(b).to_digit(16).and_then(|d| u8::try_from(d).ok());
    let mut out = [0; 32];
    // An id of another length cannot be read, and so is never the hash of the bytes.
    for (o, pair) in out.iter_mut().zip(hex.as_bytes().chunks(2)) {
        let [high, low] = pair else { return None };
        *o = digit(*high)? << 4 | digit(*low)?;
    }
    Some(out)
}

/// Text is packed small; PDF, pictures and Office files already are.
fn packs(media: &str) -> bool {
    media.starts_with("text/") || media == "application/json" || media == "application/xml" || media.ends_with("+xml") || media.ends_with("+json")
}

// ---- errors ----

fn io_error(e: &io::Error) -> ExportError {
    match e.kind() {
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => ExportError::Full,
        _ => ExportError::Place,
    }
}

fn zip_error(e: ZipError) -> ExportError {
    match e {
        ZipError::Io(e) => io_error(&e),
        _ => ExportError::Fault("the zip writer refused an entry"),
    }
}

// ---- reading it again ----

/// The finished zip, read to its end: the hash of the whole file, and every entry opened, named,
/// counted and checked against its checksum.
fn read_back<W: Sink>(out: &mut W, expect: &[Expect]) -> Result<(u64, [u8; 32]), ExportError> {
    let mut buf = vec![0; PIECE];
    out.seek(SeekFrom::Start(0)).map_err(|e| io_error(&e))?;
    let (mut hash, mut bytes) = (Sha256::new(), 0u64);
    loop {
        let n = out.read(&mut buf).map_err(|e| io_error(&e))?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        bytes += n as u64;
    }
    out.seek(SeekFrom::Start(0)).map_err(|e| io_error(&e))?;
    let mut zip = ZipArchive::new(&mut *out).map_err(|_| ExportError::Check("the packet does not open as a zip"))?;
    if zip.len() != expect.len() {
        return Err(ExportError::Check("the packet has other entries than planned"));
    }
    for (i, want) in expect.iter().enumerate() {
        let mut entry = zip.by_index(i).map_err(|_| ExportError::Check("an entry of the packet does not open"))?;
        if entry.name().as_deref().ok() != Some(&*want.name) {
            return Err(ExportError::Check("an entry of the packet has another name than planned"));
        }
        let mut size = 0u64;
        loop {
            // The checksum is checked when the entry ends.
            let n = entry.read(&mut buf).map_err(|_| ExportError::Check("an entry of the packet does not read to its end"))?;
            if n == 0 {
                break;
            }
            size += n as u64;
        }
        if size != want.size {
            return Err(ExportError::Check("an entry of the packet has another length than planned"));
        }
    }
    Ok((bytes, hash.finalize().into()))
}

// ---- the time ----

/// The time of the plan in UTC, as a zip says it: from 1980 to 2107, in steps of two seconds. Never the
/// time or the zone of this PC.
fn zip_time(t: Time) -> DateTime {
    let secs = t.0.clamp(FIRST_SECOND, LAST_SECOND);
    let (days, rest) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // The day of the calendar from the day number, as in the usual algorithm for the proleptic Gregorian calendar.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let small = |n: i64| u8::try_from(n).unwrap_or(0);
    DateTime::from_date_and_time(u16::try_from(year).unwrap_or(1980), small(month), small(day), small(rest / 3600), small(rest % 3600 / 60), small(rest % 60))
        .unwrap_or_default()
}

// ---- the index ----

fn left_out(why: LeftOut) -> &'static str {
    match why {
        LeftOut::PastWorkbook => "It is an earlier workbook of yours, not a paper.",
        LeftOut::OwnExport => "It is a file HARVEST made itself.",
        LeftOut::TakenOut => "You took this paper out.",
        LeftOut::Replaced => "You replaced this paper with another.",
        LeftOut::Gone => "The stored copy could not be found.",
    }
}

/// A name of his in the index: what would break a line or turn the writing is an underscore.
fn scrub(name: &str) -> String {
    name.chars().map(|c| if forbidden_in_text(c) { '_' } else { c }).collect()
}

fn index_text(plan: &Plan, written: &[Written], not_in: &[String]) -> String {
    let mut lines = vec![plan.mark.text(), String::new(), format!("Index of papers for {}", plan.year), String::new()];
    lines.push(match written.len() {
        0 => "No paper is in this packet.".to_owned(),
        1 => "1 paper is in this packet. It is the stored file, byte for byte.".to_owned(),
        n => format!("{n} papers are in this packet. Each one is the stored file, byte for byte."),
    });
    match not_in.len() {
        0 => {}
        1 => lines.push("1 paper is not in this packet; the reason is below.".to_owned()),
        n => lines.push(format!("{n} papers are not in this packet; the reasons are below.")),
    }
    if !written.is_empty() {
        lines.extend([String::new(), "In this packet:".to_owned()]);
        for w in written {
            let hex: String = w.hash.iter().map(|b| format!("{b:02x}")).collect();
            lines.push(format!("P{}: {}, {} bytes, SHA-256 {hex}", w.number, w.path, w.size));
        }
    }
    if !not_in.is_empty() {
        lines.extend([String::new(), "Not in this packet:".to_owned()]);
        lines.extend(not_in.iter().cloned());
    }
    // Windows' own Notepad has not always read a bare line feed.
    lines.iter().fold(String::new(), |mut all, l| {
        all.push_str(l);
        all.push_str("\r\n");
        all
    })
}

// ---- names (section 5.3) ----

/// A mark that turns the direction of writing.
fn turns_writing(c: char) -> bool {
    matches!(c, '\u{61C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

fn forbidden_in_text(c: char) -> bool {
    c.is_control() || turns_writing(c) || matches!(c, '\u{2028}' | '\u{2029}')
}

/// What Windows takes out of a name, and a slash of either kind: an underscore. Dots and spaces at the
/// end go, as Windows would take them away on its own.
fn plain(s: &str) -> String {
    let swapped: String = s.chars().map(|c| if forbidden_in_text(c) || "<>:\"/\\|?*".contains(c) { '_' } else { c }).collect();
    swapped.trim_end_matches(['.', ' ']).to_owned()
}

fn units(s: &str) -> usize {
    s.encode_utf16().count()
}

/// The start of `s`: at most `chars` characters and `limit` UTF-16 units (what Windows counts), never
/// inside a character. What is cut off does not leave a dot or a space at the end.
fn cut(s: &str, chars: usize, limit: usize) -> String {
    let mut used = 0;
    let kept: String = s
        .chars()
        .take(chars)
        .take_while(|c| {
            used += c.len_utf16();
            used <= limit
        })
        .collect();
    if kept.len() == s.len() {
        kept
    } else {
        kept.trim_end_matches(['.', ' ']).to_owned()
    }
}

/// The name of a device, which Windows opens whatever follows a dot, and in any case.
fn is_device(part: &str) -> bool {
    let base = part.split('.').next().unwrap_or_default().trim_end().to_uppercase();
    let numbered = |prefix: &str| base.strip_prefix(prefix).is_some_and(|d| d.chars().count() == 1 && "0123456789¹²³".contains(d));
    matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$" | "CLOCK$") || numbered("COM") || numbered("LPT")
}

/// Endings Windows would run when they are opened.
const RUNS: [&str; 17] =
    ["exe", "js", "vbs", "bat", "cmd", "ps1", "hta", "scr", "lnk", "msi", "com", "pif", "jar", "vbe", "jse", "wsf", "reg"];

/// Whether the text after the last dot is an ending: a few letters or digits, with a letter among
/// them, so that "3.14.2025" has none.
fn is_ending(s: &str) -> bool {
    (1..=5).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_alphanumeric()) && s.bytes().any(|b| b.is_ascii_alphabetic())
}

/// The ending of a stored type, for a name that has none.
fn type_ending(media: &str) -> &'static str {
    match media {
        "application/pdf" => ".pdf",
        "image/jpeg" => ".jpg",
        "image/png" => ".png",
        "image/gif" => ".gif",
        "image/tiff" => ".tif",
        "image/webp" => ".webp",
        "image/heic" => ".heic",
        "text/plain" => ".txt",
        "text/csv" => ".csv",
        "application/zip" => ".zip",
        "application/msword" => ".doc",
        "application/vnd.ms-excel" => ".xls",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet" => ".xlsx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document" => ".docx",
        _ => "",
    }
}

/// `P<number> <his name>` as its part before the ending and its ending.
fn split_name(number: u32, name: &str, media: &str) -> (String, String) {
    let full = plain(&format!("P{number} {name}"));
    match full.rsplit_once('.') {
        Some((stem, ending)) if is_ending(ending) => {
            // An ending Windows would run is not hidden and not run: it gets one more.
            let runs = RUNS.contains(&ending.to_ascii_lowercase().as_str());
            (stem.to_owned(), format!(".{ending}{}", if runs { ".txt" } else { "" }))
        }
        _ => (full, type_ending(media).to_owned()),
    }
}

/// The names of one packet. Windows tells two names apart only when they differ in more than the case
/// of their letters, so that is the way they are compared; and a folder is spelled as it was spelled
/// first, as Windows would keep it.
struct Names {
    /// Every file and folder so far, folded.
    taken: HashSet<String>,
    /// A folder as asked for, folded, and as it is spelled in the packet.
    folders: HashMap<String, String>,
}

fn fold(s: &str) -> String {
    s.to_uppercase().to_lowercase()
}

impl Names {
    fn new() -> Names {
        Names { taken: [MARK_NAME, INDEX_NAME].iter().map(|n| fold(n)).collect(), folders: HashMap::new() }
    }

    /// The path of a paper in the zip.
    fn paper(&mut self, folder: &str, number: u32, name: &str, media: &str) -> String {
        let (stem, ending) = split_name(number, name, media);
        let least = units(&format!("P{number}")) + units(&ending) + TWIN_ROOM;
        let parts = |chars| -> Vec<String> {
            folder
                .split('/')
                .filter(|c| !c.is_empty())
                .map(|c| {
                    let part = cut(&plain(c), chars, usize::MAX);
                    let part = if part.is_empty() { "_".to_owned() } else { part };
                    if is_device(&part) { format!("_{part}") } else { part }
                })
                .collect()
        };
        let room = |p: &[String]| p.iter().map(|c| units(c) + 1 + FOLDER_TWIN_ROOM).sum::<usize>() + least <= PATH_UNITS;
        // A folder too deep to leave the paper room gets shorter names, and at the last the paper is at the top.
        let parts = [FOLDER_CHARS, SHORT_FOLDER_CHARS].into_iter().map(parts).find(|p| room(p)).unwrap_or_default();
        let dir = self.folder(&parts);
        let prefix = if dir.is_empty() { String::new() } else { format!("{dir}/") };
        let room = PATH_UNITS - units(&prefix);
        let mut twin = 1;
        loop {
            let tag = if twin == 1 { String::new() } else { format!(" ({twin})") };
            let stem = cut(&stem, STEM_CHARS - tag.len(), room.saturating_sub(units(&ending) + tag.len()));
            let path = format!("{prefix}{stem}{tag}{ending}");
            if self.taken.insert(fold(&path)) {
                return path;
            }
            twin += 1;
        }
    }

    /// The folder as it is spelled in the packet: the spelling of the first that was the same to Windows.
    fn folder(&mut self, parts: &[String]) -> String {
        let mut dir = String::new();
        for part in parts {
            let asked = fold(&format!("{dir}/{part}"));
            if let Some(spelt) = self.folders.get(&asked) {
                dir.clone_from(spelt);
                continue;
            }
            let mut twin = 1;
            dir = loop {
                let chosen = if twin == 1 { part.clone() } else { format!("{part} ({twin})") };
                let path = if dir.is_empty() { chosen } else { format!("{dir}/{chosen}") };
                if self.taken.insert(fold(&path)) {
                    self.folders.insert(asked.clone(), path.clone());
                    break path;
                }
                twin += 1;
            };
        }
        dir
    }
}
