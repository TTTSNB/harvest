//! `harvest-cli export` and `harvest-cli book-totals` (`docs/specs/W3-export.md` section 12, task A6):
//! the parts that need no records, apart from the commands so that tests reach them. The export makes
//! the accountant's workbook from a folder of papers, so that a whole year can be checked by hand; the
//! other prints the total cells of a workbook that HARVEST made, so that they can be set against the
//! figures of the screen. Counts leave on the screen and nothing else: no shop, amount, account, file
//! name or path, also not in an error.
use harvest_core::{
    export::{plan, prove, workbook, Asked, ExportError, ExportRows, Layout, Mark, Plan},
    file::ledger::Books,
    journal,
    model::{ids::DocumentId, lit::Time, numbers_change, Context, Mint},
    read::{
        book::{open, Cell, Value, Work},
        Date,
    },
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fmt,
    path::{Path, PathBuf},
};

pub const USAGE: &str = "usage: harvest-cli export --year <year> --papers <folder> --out <folder> --now <seconds> [--pdfium <library>]";
pub const USAGE_TOTALS: &str = "usage: harvest-cli book-totals <file>";

/// What the file is called in the output folder.
pub fn file_name(year: i32) -> String {
    format!("export-{year}.xlsx")
}

/// The arguments, each given once.
#[derive(Debug)]
pub struct Args {
    pub year: i32,
    pub papers: PathBuf,
    pub out: PathBuf,
    /// The time of the click, in seconds since 1970: the clock is the caller's, so that the same papers
    /// and the same time give the same bytes.
    pub now: i64,
    pub pdfium: Option<OsString>,
}

/// # Errors
/// The usage line: a flag that is missing, unknown, twice, or without its value.
pub fn parse(args: &[OsString]) -> Result<Args, String> {
    let usage = || USAGE.to_owned();
    if !args.len().is_multiple_of(2) {
        return Err(usage());
    }
    let mut found: BTreeMap<&str, &OsString> = BTreeMap::new();
    for pair in args.chunks(2) {
        let name = pair[0].to_str().filter(|n| ["--year", "--papers", "--out", "--now", "--pdfium"].contains(n)).ok_or_else(usage)?;
        if found.insert(name, &pair[1]).is_some() {
            return Err(usage());
        }
    }
    let number = |name: &str| found.get(name).and_then(|v| v.to_str()?.parse::<i64>().ok());
    let year = number("--year").and_then(|y| i32::try_from(y).ok()).ok_or_else(usage)?;
    let now = number("--now").filter(|n| *n >= 0).ok_or_else(usage)?;
    let path = |name: &str| found.get(name).map(PathBuf::from).ok_or_else(usage);
    Ok(Args { year, papers: path("--papers")?, out: path("--out")?, now, pdfium: found.get("--pdfium").map(|p| (*p).clone()) })
}

/// Why the folder for the workbook may not be used. The words hold no path.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not there, or no folder.
    Unusable,
    NotEmpty,
    /// Others of this computer can read it (a system with file modes only).
    Readable,
    /// A `.git` in it or in a folder above it.
    Git,
    /// In a folder that is copied to other places.
    Synced,
    /// Without his home folder the last cannot be told.
    Home,
}

impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Refused::Unusable => "the output folder cannot be used",
            Refused::NotEmpty => "the output folder is not empty",
            Refused::Readable => "the output folder can be read by others",
            Refused::Git => "the output folder is in a repository",
            Refused::Synced => "the output folder is in a folder that is copied to other places",
            Refused::Home => "the output folder cannot be checked without a home folder",
        })
    }
}

/// Folders of the home folder that are copied to other places.
const SYNCED: [&str; 7] = ["Desktop", "Documents", "Library/Mobile Documents", "Library/CloudStorage", "Dropbox", "Google Drive", "OneDrive"];

/// Whether a file may be written into `out`, with links followed and before anything is written: an
/// existing folder that is empty, that nobody else can use (where the system has modes to say so), with
/// no `.git` in it or above it, and in none of [`SYNCED`] below `home`. Returns the folder with its links
/// followed. The same for every command that writes into a folder of the maintainer's.
///
/// # Errors
/// The first reason that applies.
pub fn refuse_out(out: &Path, home: Option<&Path>) -> Result<PathBuf, Refused> {
    let real = out.canonicalize().map_err(|_| Refused::Unusable)?;
    let meta = std::fs::metadata(&real).ok().filter(std::fs::Metadata::is_dir).ok_or(Refused::Unusable)?;
    let home = home.ok_or(Refused::Home)?;
    let home_real = home.canonicalize().map_err(|_| Refused::Home)?;
    for name in SYNCED {
        // The folder as it stands under the real home, and where it leads if it is a link.
        let under = [Some(home_real.join(name)), home.join(name).canonicalize().ok()];
        if under.iter().flatten().any(|folder| real.starts_with(folder)) {
            return Err(Refused::Synced);
        }
    }
    if real.ancestors().any(|folder| folder.join(".git").symlink_metadata().is_ok()) {
        return Err(Refused::Git);
    }
    if readable_by_others(&meta) {
        return Err(Refused::Readable);
    }
    let mut entries = std::fs::read_dir(&real).map_err(|_| Refused::Unusable)?;
    if entries.next().is_some() {
        return Err(Refused::NotEmpty);
    }
    Ok(real)
}

/// Whether others can use a folder. Only a system with file modes can say; elsewhere the folder of a
/// user is his own.
#[cfg(unix)]
fn readable_by_others(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.permissions().mode() & 0o077 != 0
}

#[cfg(not(unix))]
fn readable_by_others(_: &std::fs::Metadata) -> bool {
    false
}

/// The ids of a run: counted from 1, so that the same papers in the same order are given the same ids,
/// and the order of what is sorted by id is the same in every run.
#[derive(Default)]
pub struct Counted(u128);

impl Mint for Counted {
    fn id(&mut self) -> Result<[u8; 16], journal::Error> {
        self.0 += 1;
        Ok(self.0.to_be_bytes())
    }
}

/// The mark of the export of a year. The app takes the first eight hex digits of a hash of its store's
/// id; a run of this command has no store, so a word of its own stands where the id would.
pub fn mark(year: i32, number: u32) -> Mark {
    let hash = Sha256::new().chain_update(b"harvest-export-1").chain_update(b"harvest-cli").chain_update(year.to_be_bytes()).chain_update(number.to_be_bytes()).finalize();
    Mark { year, number, check: u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]) }
}

/// What was made, as counts.
#[derive(Debug, PartialEq, Eq)]
pub struct Made {
    pub bytes: Vec<u8>,
    pub sheets: usize,
    pub cells: usize,
    pub pieces: usize,
    pub papers: usize,
    pub open: usize,
}

impl Made {
    /// The counts, one to a line, in a fixed order. The file has been read back and proved before this
    /// is made, so that "proved" is always said.
    pub fn report(&self) -> String {
        let lines = [
            ("sheets", self.sheets),
            ("cells", self.cells),
            ("payments", self.pieces),
            ("papers", self.papers),
            ("open-items", self.open),
            ("workbook-bytes", self.bytes.len()),
        ];
        let mut out: String = lines.iter().map(|(name, n)| format!("{name} {n}\n")).collect();
        out.push_str("proved yes\n");
        out
    }
}

/// The words for a refusal of the export: the code the screen would read, and nothing of the records.
pub fn said(why: ExportError) -> String {
    format!("the export was refused: {}", why.code())
}

/// The plan of the workbook of a year, with the rows it is made from. The papers are given their
/// numbers first, as the app does, then the rows are read once.
///
/// # Errors
/// The records cannot be read, or the plan is refused: fixed words, never a name or amount.
pub fn planned(books: &mut Books, year: i32, now: Time, today: Date, mint: &mut dyn Mint) -> Result<(ExportRows, Plan), String> {
    let unread = |_| "the records could not be read".to_owned();
    let rows = books.export_rows(year).map_err(unread)?;
    let todo: Vec<DocumentId> = rows.papers.iter().filter(|p| p.number.is_none()).map(|p| p.document.clone()).collect();
    if !todo.is_empty() {
        let unnumbered = || "the papers could not be numbered".to_owned();
        // Some papers have no number, so the change is never none.
        let built = numbers_change(books.model(), &todo, &mut Context { now, mint }).map_err(|_| unnumbered())?.ok_or_else(unnumbered)?;
        books.commit(built).map_err(|_| unnumbered())?;
    }
    let rows = books.export_rows(year).map_err(unread)?;
    let asked = Asked { year, now, today, only_sums: false, mark: mark(year, rows.last.as_ref().map_or(1, |l| l.number + 1)), gone: BTreeSet::new() };
    let made = plan(&rows, &Layout::Own, &asked).map_err(said)?;
    Ok((rows, made))
}

/// The file of a plan, read back against it.
///
/// # Errors
/// The plan or the file is refused: fixed words.
pub fn proved(made: &Plan) -> Result<Vec<u8>, String> {
    let bytes = workbook(made).map_err(said)?;
    prove(made, &bytes).map_err(said)?;
    Ok(bytes)
}

/// The workbook of a year, made from records that hold the papers, read back and proved.
///
/// # Errors
/// The records cannot be read, or the plan or the file is refused: fixed words, never a name or amount.
pub fn make(books: &mut Books, year: i32, now: Time, today: Date, mint: &mut dyn Mint) -> Result<Made, String> {
    let (rows, made) = planned(books, year, now, today, mint)?;
    let bytes = proved(&made)?;
    Ok(Made {
        bytes,
        sheets: made.sheets.len(),
        cells: made.sheets.iter().map(|s| s.cells.len()).sum(),
        pieces: rows.pieces.len(),
        papers: rows.papers.len(),
        open: made.open.len(),
    })
}

/// Writes the workbook into the folder that was checked, under a name that is not there yet.
///
/// # Errors
/// Fixed words.
pub fn write(out: &Path, year: i32, bytes: &[u8]) -> Result<(), String> {
    use std::io::Write;
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let failed = |_| "the workbook could not be written".to_owned();
    let mut file = options.open(out.join(file_name(year))).map_err(failed)?;
    file.write_all(bytes).and_then(|()| file.sync_all()).map_err(failed)
}

/// The largest workbook the reader takes; a larger file is not taken into memory.
const MAX_WORKBOOK: u64 = 51_000_000;

/// [`totals`] of a file. A file that is too large or cannot be read says so in fixed words.
///
/// # Errors
/// Fixed words.
pub fn totals_of(path: &Path) -> Result<String, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    let read = std::fs::File::open(path).and_then(|file| file.take(MAX_WORKBOOK + 1).read_to_end(&mut bytes));
    read.map_err(|_| "the file cannot be read".to_owned())?;
    totals(&bytes)
}

/// `A1`, `AB12`.
fn address(cell: &Cell) -> String {
    let mut letters = Vec::new();
    let mut n = cell.column;
    while n > 0 {
        letters.push(char::from(b'A' + u8::try_from((n - 1) % 26).unwrap_or(0)));
        n = (n - 1) / 26;
    }
    letters.reverse();
    format!("{}{}", letters.into_iter().collect::<String>(), cell.row)
}

/// The total cells of a workbook that HARVEST made, one to a line: the number of the sheet, the cell and
/// the figure it holds. Of a file without the mark of an export on every sheet, nothing: it is not
/// HARVEST's, and what it holds is nobody's business here.
///
/// # Errors
/// Fixed words; the same for a file that is no workbook and one that has no mark.
pub fn totals(bytes: &[u8]) -> Result<String, String> {
    let refused = || "this is not a workbook made by HARVEST".to_owned();
    let grids = open(bytes, &mut Work::default()).map_err(|_| refused())?;
    let marks: Vec<Option<Mark>> = grids.iter().map(|g| g.cells.iter().find_map(|c| Mark::parse(&c.text))).collect();
    if marks.is_empty() || marks.iter().any(|m| m.is_none() || *m != marks[0]) {
        return Err(refused());
    }
    let mut out = String::new();
    for grid in &grids {
        let mut sums: Vec<&Cell> = grid.cells.iter().filter(|c| c.formula.as_deref().is_some_and(|f| f.starts_with("SUM("))).collect();
        sums.sort_by_key(|c| (c.row, c.column));
        for cell in sums {
            if let Value::Money { cents, .. } = cell.value {
                out.push_str(&format!("sheet {} {} {cents}\n", grid.number, address(cell)));
            }
        }
    }
    Ok(out)
}
