//! `harvest-cli read <path> [--pdfium <library>]` reads statements and exports and prints counts and
//! pass or fail, and nothing else: no
//! file name, path, date, amount, account or text reaches either stream.
//! `harvest-cli suggest-check`: see [`suggest_check`].
mod suggest_check;

use harvest_core::{
    pdf::Engine,
    read::{layout_of, read, read_table, Proof, Refusal},
    table::looks_like_text,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsString,
    io::{self, Read},
    panic::{catch_unwind, AssertUnwindSafe},
    path::{Path, PathBuf},
    process::ExitCode,
};

const USAGE: &str = "usage: harvest-cli read <path> [--pdfium <library>]\n       harvest-cli suggest-check <file.tsv> --log <file.jsonl>";
/// A larger PDF is not taken into memory.
const MAX_BYTES: u64 = 200 * 1024 * 1024;
/// A larger table is refused by the reader, so it is not taken into memory either.
const MAX_TABLE_BYTES: u64 = 20_000_000;

fn main() -> ExitCode {
    // A panic message may carry text from a document.
    std::panic::set_hook(Box::new(|_| {}));
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let ran = match args.split_first() {
        Some((command, args)) if command == "suggest-check" => suggest_check::run(args).map(|report| (report, true)),
        _ => run(&args).map(|tally| (tally.report(), tally.passed())),
    };
    match ran {
        Ok((report, passed)) => {
            print!("{report}");
            ExitCode::from(u8::from(!passed))
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(2)
        }
    }
}

#[derive(Default)]
struct Tally {
    files: usize,
    repeated: usize,
    not_pdf: usize,
    unreadable: usize,
    not_recognised: usize,
    statements: usize,
    reports: usize,
    exports: usize,
    listed: usize,
    refused: usize,
    lines: usize,
    reasons: BTreeMap<&'static str, usize>,
}

impl Tally {
    fn refuse(&mut self, reason: &'static str) {
        self.refused += 1;
        *self.reasons.entry(reason).or_default() += 1;
    }

    /// A file or folder that cannot be opened.
    fn unopened(&mut self) {
        self.files += 1;
        self.unreadable += 1;
    }

    fn passed(&self) -> bool {
        self.statements + self.reports + self.exports + self.listed > 0 && self.refused + self.unreadable + self.not_recognised == 0
    }

    fn report(&self) -> String {
        let counts = [
            ("files", self.files),
            ("repeated", self.repeated),
            ("not-pdf", self.not_pdf),
            ("unreadable", self.unreadable),
            ("not-recognised", self.not_recognised),
            ("statements-passed", self.statements),
            ("reports-passed", self.reports),
            ("exports-passed", self.exports),
            ("exports-listed", self.listed),
            ("refused", self.refused),
            ("lines", self.lines),
        ];
        let mut out: String = counts.iter().map(|(name, n)| format!("{name} {n}\n")).collect();
        out.extend(self.reasons.iter().map(|(reason, n)| format!("refused-{reason} {n}\n")));
        out + if self.passed() { "result pass\n" } else { "result fail\n" }
    }
}

fn run(args: &[OsString]) -> Result<Tally, String> {
    let (path, library) = match args {
        [command, path] if command == "read" => (path, None),
        [command, path, flag, library] if command == "read" && flag == "--pdfium" => (path, Some(library)),
        _ => return Err(USAGE.to_owned()),
    };
    let engine = Engine::load(&self::library(library)).map_err(|e| e.to_string())?;
    let path = Path::new(path);
    let found = std::fs::metadata(path).map_err(|_| "the path cannot be read".to_owned())?;
    let mut tally = Tally::default();
    let mut seen = HashSet::new();
    if found.is_dir() {
        folder(&engine, path, &mut seen, &mut tally);
    } else {
        file(&engine, path, &mut seen, &mut tally);
    }
    Ok(tally)
}

/// The first source that is set is the only one tried.
fn library(given: Option<&OsString>) -> PathBuf {
    if let Some(path) = given.cloned().or_else(|| std::env::var_os("HARVEST_PDFIUM")) {
        return path.into();
    }
    let name = if cfg!(windows) { "pdfium.dll" } else { "libpdfium.dylib" };
    let beside = std::env::current_exe().ok().and_then(|exe| Some(exe.parent()?.join(name)));
    if let Some(path) = beside.as_ref().filter(|path| path.exists()) {
        return path.clone();
    }
    #[cfg(debug_assertions)]
    {
        let target = if cfg!(windows) { "x86_64-pc-windows-msvc" } else { "aarch64-apple-darwin" };
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name)
    }
    #[cfg(not(debug_assertions))]
    {
        beside.unwrap_or_default()
    }
}

/// Every file below `path`, in name order. Links are neither followed nor counted.
fn folder(engine: &Engine, path: &Path, seen: &mut HashSet<Vec<u8>>, tally: &mut Tally) {
    let entries = std::fs::read_dir(path).and_then(Iterator::collect::<Result<Vec<_>, _>>);
    let Ok(mut entries) = entries else { return tally.unopened() };
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        match entry.file_type() {
            Ok(kind) if kind.is_symlink() => {}
            Ok(kind) if kind.is_dir() => folder(engine, &entry.path(), seen, tally),
            // A pipe or a socket would never finish being read.
            Ok(kind) if kind.is_file() => file(engine, &entry.path(), seen, tally),
            _ => tally.unopened(),
        }
    }
}

/// What a file holds, as far as it is taken into memory.
enum Content {
    Pdf(Vec<u8>),
    /// No zero byte and not a PDF: it may be an export.
    Text(Vec<u8>),
    /// Text too large to be read as a table, by its first bytes.
    LargeText(Vec<u8>),
    Other,
}

/// The hash of a whole file, and what it holds. Only a regular file is opened.
fn contents(path: &Path) -> io::Result<(Vec<u8>, Content)> {
    // A pipe or a device would never finish being read.
    let found = std::fs::metadata(path).ok().filter(std::fs::Metadata::is_file).ok_or(io::ErrorKind::Unsupported)?;
    let mut file = std::fs::File::open(path)?;
    let mut bytes = Vec::new();
    (&mut file).take(1_024).read_to_end(&mut bytes)?;
    let mut hash = Sha256::new();
    if bytes.windows(5).any(|w| w == b"%PDF-") {
        if found.len() > MAX_BYTES {
            return Err(io::ErrorKind::FileTooLarge.into());
        }
        file.take(MAX_BYTES).read_to_end(&mut bytes)?;
        hash.update(&bytes);
        return Ok((hash.finalize().to_vec(), Content::Pdf(bytes)));
    }
    // One byte more than a table may have tells a larger file apart.
    let rest = (MAX_TABLE_BYTES + 1).saturating_sub(bytes.len() as u64);
    // Room taken once: a buffer that grows holds the file twice over.
    bytes.reserve_exact(usize::try_from(found.len().min(rest)).unwrap_or(0));
    (&mut file).take(rest).read_to_end(&mut bytes)?;
    hash.update(&bytes);
    let mut text = looks_like_text(&bytes);
    let large = bytes.len() as u64 > MAX_TABLE_BYTES;
    if large {
        let mut piece = vec![0; 65_536];
        loop {
            let read = file.read(&mut piece)?;
            if read == 0 {
                break;
            }
            text &= !piece[..read].contains(&0);
            hash.update(&piece[..read]);
        }
        bytes.truncate(65_536);
    }
    let content = match (text, large) {
        (false, _) => Content::Other,
        (true, false) => Content::Text(bytes),
        (true, true) => Content::LargeText(bytes),
    };
    Ok((hash.finalize().to_vec(), content))
}

fn file(engine: &Engine, path: &Path, seen: &mut HashSet<Vec<u8>>, tally: &mut Tally) {
    let Ok((hash, content)) = contents(path) else { return tally.unopened() };
    tally.files += 1;
    if !seen.insert(hash) {
        tally.repeated += 1;
        return;
    }
    let read = catch_unwind(AssertUnwindSafe(|| match content {
        Content::Pdf(bytes) => statement(engine, &bytes, tally),
        Content::Text(bytes) => export(&bytes, tally),
        // A large log is no more an export than a small note is.
        Content::LargeText(head) if layout_of(&head).is_some() => tally.refuse(Refusal::TooLarge.name()),
        Content::LargeText(_) | Content::Other => tally.not_pdf += 1,
    }));
    if read.is_err() {
        tally.refuse("internal");
    }
}

fn export(bytes: &[u8], tally: &mut Tally) {
    // The variable is looked at first, so that no copy of the file is made without it.
    #[cfg(debug_assertions)]
    if std::env::var_os("HARVEST_TEST_PANIC").is_some() {
        panic_if_marked(&String::from_utf8_lossy(bytes).lines().map(str::to_owned).collect::<Vec<_>>());
    }
    match read_table(bytes) {
        Ok(reading) => {
            match reading.proof() {
                Proof::Listed => tally.listed += 1,
                _ => tally.exports += 1,
            }
            tally.lines += reading.lines().len();
        }
        // Folders hold many texts.
        Err(Refusal::UnknownLayout) => tally.not_pdf += 1,
        Err(refusal) => tally.refuse(refusal.name()),
    }
}

fn statement(engine: &Engine, bytes: &[u8], tally: &mut Tally) {
    let Ok(pages) = engine.pages(bytes) else {
        tally.unreadable += 1;
        return;
    };
    #[cfg(debug_assertions)]
    panic_if_asked(&pages);
    match read(&pages) {
        Ok(reading) => {
            match reading.proof() {
                Proof::Balanced => tally.statements += 1,
                Proof::TotalOnly => tally.reports += 1,
                Proof::Running | Proof::Listed => unreachable!("a proof of tables"),
            }
            tally.lines += reading.lines().len();
        }
        Err(Refusal::UnknownLayout) => tally.not_recognised += 1,
        Err(refusal) => tally.refuse(refusal.name()),
    }
}

/// For the tests: a panic whose message is text from the document.
#[cfg(debug_assertions)]
fn panic_if_asked(pages: &[harvest_core::pdf::Page]) {
    let rows: Vec<String> = pages
        .iter()
        .flat_map(harvest_core::rows::rows)
        .map(|row| row.words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "))
        .collect();
    panic_if_marked(&rows);
}

#[cfg(debug_assertions)]
fn panic_if_marked(rows: &[String]) {
    let Ok(marker) = std::env::var("HARVEST_TEST_PANIC") else { return };
    assert!(!rows.iter().any(|row| row.contains(&marker)), "{}", rows[0]);
}
