//! `harvest-cli read <path> [--pdfium <library>]` reads statements and exports and prints counts and
//! pass or fail, and nothing else: no
//! file name, path, date, amount, account or text reaches either stream.
//!
//! `harvest-cli effort --year <year> --answers <file> --papers <folder> [--pdfium <library>]`
//! files the papers into records of its own, which it removes again, and prints the effort figures.
//!
//! `harvest-cli export --year <year> --papers <folder> --out <folder> --now <seconds>` files the papers
//! into records of its own, makes the accountant's workbook from them, reads it back against its plan and
//! writes it to the folder; it prints counts. `harvest-cli book-totals <file>` prints the total cells of a
//! workbook that HARVEST made, and refuses any other.
//!
//! `harvest-cli past-check --year <year> --papers <folder> --books <file> --out <folder>` (macOS only)
//! does the same with the papers, reads the past workbooks the books file names, and prints counts of
//! what they taught; `pairs.tsv` in the output folder is for the maintainer's eyes alone.
//!
//! `harvest-cli accept --folder <folder> [--pdfium <library>]` (macOS only) runs the papers of three years
//! through the program's own reading, records, ledger and plan and says, check by check, yes or no: see
//! [`harvest_cli::accept`]; the usage text holds the layout of the folder. The screen holds counts only.
//!
//! `harvest-cli suggest-check <file.tsv> --log <file.jsonl>`: see [`suggest_check`].
#[cfg(target_os = "macos")]
mod accept_run;
mod suggest_check;

use harvest_cli::{accounts::first_accepted, effort, export};
use harvest_core::{
    file::ledger::Books,
    graph::Records,
    journal::{DataKey, Journal},
    model::{
        self, answer_change, ids::{AccountId, DocumentId}, lit::Time, statement_change, Account, Answer, BuildError, Context, Decision,
        Listing, Mint, Model, Owner, Random, UsedFor, Whose,
    },
    money::Money,
    pdf::Engine,
    read::{layout_of, read, read_table, Date, Proof, Reading, Refusal},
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

const USAGE: &str = "usage: harvest-cli read <path> [--pdfium <library>]
       harvest-cli effort --year <year> --answers <file> --papers <folder> [--pdfium <library>]
       harvest-cli export --year <year> --papers <folder> --out <folder> --now <seconds> [--pdfium <library>]
       harvest-cli book-totals <file>
       harvest-cli past-check --year <year> --papers <folder> --books <file> --out <folder> [--pdfium <library>]
       harvest-cli accept --folder <folder> [--pdfium <library>]
       harvest-cli suggest-check <file.tsv of one account> --log <file.jsonl>";
/// A larger PDF is not taken into memory.
const MAX_BYTES: u64 = 200 * 1024 * 1024;
/// A larger table is refused by the reader, so it is not taken into memory either.
const MAX_TABLE_BYTES: u64 = 20_000_000;

/// The figures of a command on the one stream, or why there are none on the other.
fn told(done: Result<String, String>) -> ExitCode {
    match done {
        Ok(figures) => {
            print!("{figures}");
            ExitCode::SUCCESS
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(2)
        }
    }
}

fn main() -> ExitCode {
    // A panic message may carry text from a document.
    std::panic::set_hook(Box::new(|_| {}));
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "effort") {
        return told(effort_run(&args[1..]));
    }
    if args.first().is_some_and(|a| a == "export") {
        return told(export_run(&args[1..]));
    }
    if args.first().is_some_and(|a| a == "book-totals") {
        return told(totals_run(&args[1..]));
    }
    if args.first().is_some_and(|a| a == "past-check") {
        return told(past_check_run(&args[1..]));
    }
    if args.first().is_some_and(|a| a == "accept") {
        return accepted(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "suggest-check") {
        return told(suggest_check::run(&args[1..]));
    }
    match run(&args) {
        Ok(tally) => {
            print!("{}", tally.report());
            ExitCode::from(u8::from(!tally.passed()))
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(2)
        }
    }
}

/// The screen of the acceptance, and 0 only if every line of it says yes.
#[cfg(target_os = "macos")]
fn accepted(args: &[OsString]) -> ExitCode {
    match accept_run::run(args) {
        Ok((screen, yes)) => {
            print!("{screen}");
            ExitCode::from(u8::from(!yes))
        }
        Err(why) => {
            eprintln!("{why}");
            ExitCode::from(2)
        }
    }
}

#[cfg(not(target_os = "macos"))]
fn accepted(_args: &[OsString]) -> ExitCode {
    eprintln!("accept runs on macOS only");
    ExitCode::from(2)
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

/// The value after a flag, each flag given once.
fn flag<'a>(args: &'a [OsString], name: &str) -> Option<&'a OsString> {
    args.chunks(2).find(|pair| pair[0] == name).and_then(|pair| pair.get(1))
}

/// Every regular file below `path`, in name order. Links are not followed.
fn papers_below(path: &Path, out: &mut Vec<PathBuf>) {
    let entries = std::fs::read_dir(path).and_then(Iterator::collect::<Result<Vec<_>, _>>);
    let Ok(mut entries) = entries else { return };
    entries.sort_by_key(std::fs::DirEntry::file_name);
    for entry in entries {
        match entry.file_type() {
            Ok(kind) if kind.is_dir() => papers_below(&entry.path(), out),
            Ok(kind) if kind.is_file() => out.push(entry.path()),
            _ => {}
        }
    }
}

/// A list without a total, with the word that it is complete: the figures of its own rows.
fn listing(reading: &Reading) -> Option<Listing> {
    let sum = |sign: i64| {
        let cents = reading.lines().iter().map(|l| l.amount.value.cents() * sign).filter(|c| *c > 0);
        Money::from_cents(cents.sum())
    };
    let rows = u32::try_from(reading.lines().len()).ok()?;
    Some(Listing { rows, out: sum(1), into: sum(-1), ends: [1, rows] })
}

/// Files one paper; `None`: it is taken, else the words for what the records answer. Where it fits several
/// accounts by rule, the account whose papers came first that the records accept takes it (`came`: when
/// each account's first paper was filed), never the first of the list, whose order is that of random ids.
fn take(model: &mut Model, sha256: [u8; 32], bytes: u64, reading: &Reading, now: Time, came: &BTreeMap<AccountId, usize>, mint: &mut dyn Mint) -> Option<&'static str> {
    let file = model::File { sha256, name: "paper", bytes, media_type: "application/octet-stream", pages: None };
    let mut try_with = |model: &Model, account: Account| {
        let intake = model::Intake { file, reading, account, pairs: &[], accepted: listing(reading), click: None };
        statement_change(model, &intake, &mut Context { now, mint: &mut *mint })
    };
    let account = match try_with(model, Account::ByRule) {
        Err(BuildError::WhichAccount(fit)) if fit.is_empty() => Account::New,
        Err(BuildError::WhichAccount(fit)) => {
            let accepts = |a: &AccountId| try_with(model, Account::Existing(a.clone())).is_ok();
            match first_accepted(fit, |a| came.get(a).copied().unwrap_or(usize::MAX), accepts) {
                Some(account) => Account::Existing(account),
                None => return Some(ASKS_WHICH),
            }
        }
        _ => Account::ByRule,
    };
    match try_with(model, account) {
        Ok(Some(built)) => model.commit(built).err().map(|_| REFUSED),
        Ok(None) => None,
        Err(why) => Some(words_for(&why)),
    }
}

/// What the records answer of a paper they do not take, as the tables say it.
const ASKS_WHICH: &str = "asks-which-account";
const ASKS_ELSE: &str = "asks-something-else";
const REFUSED: &str = "refused";

fn words_for(why: &BuildError) -> &'static str {
    match why {
        BuildError::WhichAccount(_) => ASKS_WHICH,
        BuildError::MayRepeat(_) | BuildError::ReportDisagrees(_) | BuildError::Replaces(_) | BuildError::Overlaps(_) => ASKS_ELSE,
        BuildError::WouldConflict(_) | BuildError::NotProven(_) | BuildError::OtherAccount => ASKS_ELSE,
        _ => REFUSED,
    }
}

#[cfg(test)]
mod words_tests {
    use super::{words_for, BuildError, ASKS_ELSE, ASKS_WHICH, REFUSED};

    /// Would fail if a question of the records were told as a refusal, or a refusal as a question: the
    /// tables would then ask the maintainer to sign what the owner only has to answer.
    #[test]
    fn a_question_is_told_from_a_refusal() {
        assert_eq!(words_for(&BuildError::WhichAccount(vec![])), ASKS_WHICH);
        for asks in [BuildError::MayRepeat(vec![]), BuildError::OtherAccount] {
            assert_eq!(words_for(&asks), ASKS_ELSE, "{asks:?}");
        }
        assert_eq!(words_for(&BuildError::TooLarge), REFUSED);
    }
}

/// Each paper that was taken, with its place below the folder.
type Taken = Vec<(DocumentId, String)>;

/// A file of the papers' folder as it was read.
struct Paper {
    path: PathBuf,
    sha256: [u8; 32],
    bytes: u64,
    /// A table, not a PDF.
    #[cfg_attr(not(target_os = "macos"), expect(dead_code, reason = "read by the acceptance only, which runs on macOS"))]
    table: bool,
    what: What,
}

/// What came of reading a file.
enum What {
    /// A statement or a list that proves.
    Read(Box<Reading>),
    Refused(#[cfg_attr(not(target_os = "macos"), expect(dead_code, reason = "read by the acceptance only, which runs on macOS"))] Refusal),
    /// The file cannot be opened at all, so that it has no hash.
    Unopened,
    /// A PDF that PDFium does not open.
    Unreadable,
    /// Text too large to be read as a table, whose first bytes are one's.
    TooLarge,
    /// Neither a PDF nor a table.
    Other,
}

/// Every file below `folder` read once. With `by_hash` they come in the order of their contents and
/// not of their names, so that the same papers in another order of the folder are filed the same way.
/// `progress` is told how many files are read of how many.
fn read_papers(engine: &Engine, folder: &Path, by_hash: bool, progress: &mut dyn FnMut(usize, usize)) -> Vec<Paper> {
    let mut paths = vec![];
    papers_below(folder, &mut paths);
    let total = paths.len();
    let mut papers = Vec::with_capacity(total);
    for (n, path) in paths.into_iter().enumerate() {
        progress(n + 1, total);
        let Ok((hash, content)) = contents(&path) else {
            papers.push(Paper { path, sha256: [0; 32], bytes: 0, table: false, what: What::Unopened });
            continue;
        };
        let Ok(sha256) = <[u8; 32]>::try_from(hash) else { continue };
        let table = matches!(content, Content::Text(_) | Content::LargeText(_));
        let (bytes, what) = match content {
            Content::Pdf(bytes) => {
                let what = match engine.pages(&bytes) {
                    Ok(pages) => {
                        #[cfg(debug_assertions)]
                        panic_if_asked(&pages);
                        read(&pages).map_or_else(What::Refused, |reading| What::Read(Box::new(reading)))
                    }
                    Err(_) => What::Unreadable,
                };
                (bytes.len(), what)
            }
            Content::Text(bytes) => (bytes.len(), match read_table(&bytes) {
                Ok(reading) => What::Read(Box::new(reading)),
                Err(refusal) => What::Refused(refusal),
            }),
            // A large log is no more an export than a small note is.
            Content::LargeText(head) if layout_of(&head).is_some() => (0, What::TooLarge),
            Content::LargeText(_) | Content::Other => (0, What::Other),
        };
        papers.push(Paper { path, sha256, bytes: bytes as u64, table, what });
    }
    if by_hash {
        papers.sort_by_key(|paper| paper.sha256);
    }
    papers
}

/// Papers filed into records, how many were not taken, where each that was is, and which of the
/// papers given were not taken.
struct Filed {
    model: Model,
    left: usize,
    places: Taken,
    taken: usize,
    /// The places, in the slice given, of the papers that read and that the records did not take, with what
    /// the records answered.
    #[cfg_attr(not(target_os = "macos"), expect(dead_code, reason = "read by the acceptance only, which runs on macOS"))]
    refused: Vec<(usize, &'static str)>,
}

/// Files the papers that read into records of their own, in the order given. With a counted `mint` the
/// records are the same for the same papers.
fn file_papers(papers: &[&Paper], folder: &Path, journal: &Path, now: Time, mint: &mut dyn Mint) -> Result<Filed, String> {
    let failed = || "the records could not be made".to_owned();
    let mut key = [0; 32];
    for half in key.chunks_mut(16) {
        half.copy_from_slice(&Random.id().map_err(|_| failed())?);
    }
    let journal = Journal::open(journal, &DataKey::from_bytes(key)).map_err(|_| failed())?;
    let mut model = Model::open(Records::load(journal).map_err(|_| failed())?).map_err(|_| failed())?;
    let (mut left, mut taken, mut places, mut refused) = (0, 0, Taken::new(), vec![]);
    // When each account's first paper was filed: what tells accounts apart that nothing else does.
    let mut came: BTreeMap<AccountId, usize> = BTreeMap::new();
    for (n, paper) in papers.iter().enumerate() {
        let reading = match &paper.what {
            What::Read(reading) => reading,
            What::Refused(_) | What::Unreadable => {
                left += 1;
                continue;
            }
            What::Unopened | What::TooLarge | What::Other => continue,
        };
        let answer = take(&mut model, paper.sha256, paper.bytes, reading, now, &came, &mut *mint);
        if answer.is_none() {
            taken += 1;
            let account = model.documents().into_iter().find(|d| d.id == DocumentId::of(&paper.sha256)).and_then(|d| d.account);
            let next = came.len();
            if let Some(account) = account {
                came.entry(account).or_insert(next);
            }
            let below = paper.path.strip_prefix(folder).unwrap_or(&paper.path);
            let named: Vec<_> = below.components().map(|c| c.as_os_str().to_string_lossy()).collect();
            places.push((DocumentId::of(&paper.sha256), named.join("/")));
        } else {
            left += 1;
            refused.push((n, answer.unwrap_or(REFUSED)));
        }
    }
    Ok(Filed { model, left, places, taken, refused })
}

/// The papers of a folder in records of their own, how many were not taken, and where each one that
/// was is. With `by_hash` they are filed in the order of their contents and not of their names, so that
/// the same papers in another order of the folder are filed the same way, and with a counted `mint`
/// the records are the same.
fn filed_papers(engine: &Engine, folder: &Path, journal: &Path, now: Time, mint: &mut dyn Mint, by_hash: bool) -> Result<(Model, usize, Taken), String> {
    let papers = read_papers(engine, folder, by_hash, &mut |_, _| {});
    let all: Vec<&Paper> = papers.iter().collect();
    let filed = file_papers(&all, folder, journal, now, mint)?;
    if filed.taken == 0 {
        return Err("no paper could be filed".to_owned());
    }
    Ok((filed.model, filed.left, filed.places))
}

/// The day, in whole days since 1970.
fn day_of(seconds: i64) -> Date {
    let z = seconds.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    Date { year: year as i32, month: month as u8, day: (doy - (153 * mp + 2) / 5 + 1) as u8 }
}

/// Set-up in one click: every account for both uses, his own.
fn set_up(books: &mut Books, year: i32, now: Time, mint: &mut dyn Mint) -> Result<(), String> {
    let whose = books.ledger().todo(year).whose;
    let answers: Vec<Answer> = whose
        .into_iter()
        .map(|(account, card)| {
            let owner = Owner { whose: Whose::Own(UsedFor::Both), card, since: None };
            Answer { decision: Decision::Owner(account, owner), reason: None }
        })
        .collect();
    if answers.is_empty() {
        return Ok(());
    }
    let failed = |_| "the accounts could not be set up".to_owned();
    let built = answer_change(books.model(), &answers, &mut Context { now, mint }).map_err(failed)?;
    books.commit(built).map(drop).map_err(|_| "the accounts could not be set up".to_owned())
}

fn effort_run(args: &[OsString]) -> Result<String, String> {
    let usage = || USAGE.to_owned();
    if !args.len().is_multiple_of(2) {
        return Err(usage());
    }
    let year: i32 = flag(args, "--year").and_then(|y| y.to_str()?.parse().ok()).ok_or_else(usage)?;
    let answers = flag(args, "--answers").ok_or_else(usage)?;
    let folder = flag(args, "--papers").ok_or_else(usage)?;
    let text = std::fs::read_to_string(answers).map_err(|_| "the answers file cannot be read".to_owned())?;
    let lines = effort::read(&text).map_err(|bad| bad.to_string())?;
    let engine = Engine::load(&library(flag(args, "--pdfium"))).map_err(|e| e.to_string())?;
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let now = Time(i64::try_from(since.as_secs()).unwrap_or(0));
    let scratch = std::env::temp_dir().join(format!("harvest-effort-{}", std::process::id()));
    std::fs::create_dir(&scratch).map_err(|_| "no room for the records".to_owned())?;
    let figures = figures(&engine, Path::new(folder), &scratch.join("journal"), &lines, year, now);
    // Removed whether or not it worked: the records hold the papers' lines.
    let removed = std::fs::remove_dir_all(&scratch);
    let out = figures?;
    removed.map_err(|_| "the records made for this could not be removed".to_owned())?;
    Ok(out)
}

fn figures(
    engine: &Engine, folder: &Path, journal: &Path, lines: &[effort::Line], year: i32, now: Time,
) -> Result<String, String> {
    let (model, left, _) = filed_papers(engine, folder, journal, now, &mut Random, false)?;
    let mut books = Books::open(model, day_of(now.0)).map_err(|_| "the records could not be read".to_owned())?;
    let asked = books.ledger().todo(year);
    let setting_up = usize::from(!asked.whose.is_empty()) + usize::from(asked.own_return);
    set_up(&mut books, year, now, &mut Random)?;
    let mut list = effort::list(books.ledger(), lines, year, &|_| String::new());
    // The owner's question is still in the list; the accounts are answered.
    for _ in list.questions.iter().take_while(|q| **q == 0).count()..setting_up {
        list.questions.insert(0, 0);
    }
    if left > 0 {
        eprintln!("papers-not-filed {left}");
    }
    Ok(effort::count(&list, lines, year).report())
}

/// The workbook of a year from a folder of papers, written to a folder that was checked first.
fn export_run(args: &[OsString]) -> Result<String, String> {
    let args = export::parse(args)?;
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
    // Before anything is read that matters, and long before anything is written.
    let out = export::refuse_out(&args.out, home.as_deref()).map_err(|why| why.to_string())?;
    let engine = Engine::load(&library(args.pdfium.as_ref())).map_err(|_| "PDFium could not be loaded".to_owned())?;
    let scratch = std::env::temp_dir().join(format!("harvest-export-{}", std::process::id()));
    // The records hold the lines of the papers: his alone.
    #[cfg(unix)]
    let made = std::os::unix::fs::DirBuilderExt::mode(&mut std::fs::DirBuilder::new(), 0o700).create(&scratch);
    // The folder for such files is the user's own there.
    #[cfg(not(unix))]
    let made = std::fs::create_dir(&scratch);
    made.map_err(|_| "no room for the records".to_owned())?;
    let done = catch_unwind(AssertUnwindSafe(|| exported(&engine, &args, &scratch.join("journal"))));
    // Removed whether or not it worked, and whether or not it stopped.
    let removed = std::fs::remove_dir_all(&scratch);
    let (made, left) = done.map_err(|_| "the export stopped".to_owned())??;
    removed.map_err(|_| "the records made for this could not be removed".to_owned())?;
    export::write(&out, args.year, &made.bytes)?;
    if left > 0 {
        eprintln!("papers-not-filed {left}");
    }
    Ok(made.report())
}

fn exported(engine: &Engine, args: &export::Args, journal: &Path) -> Result<(export::Made, usize), String> {
    let now = Time(args.now);
    let mut mint = export::Counted::default();
    let (model, left, _) = filed_papers(engine, &args.papers, journal, now, &mut mint, true)?;
    let today = day_of(now.0);
    let mut books = Books::open(model, today).map_err(|_| "the records could not be read".to_owned())?;
    set_up(&mut books, args.year, now, &mut mint)?;
    Ok((export::make(&mut books, args.year, now, today, &mut mint)?, left))
}

/// The total cells of a workbook that HARVEST made.
fn totals_run(args: &[OsString]) -> Result<String, String> {
    let [path] = args else { return Err(export::USAGE_TOTALS.to_owned()) };
    export::totals_of(Path::new(path))
}

/// The words for what went wrong and never what was in it: one function, not a closure at each place.
#[cfg(target_os = "macos")]
fn or_say<T, E>(result: Result<T, E>, words: &str) -> Result<T, String> {
    match result {
        Ok(value) => Ok(value),
        Err(_) => Err(words.to_owned()),
    }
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

#[cfg(not(target_os = "macos"))]
fn past_check_run(_args: &[OsString]) -> Result<String, String> {
    Err("past-check runs on macOS only".to_owned())
}

#[cfg(target_os = "macos")]
fn past_check_run(args: &[OsString]) -> Result<String, String> {
    past::run(args)
}

/// The check of the past workbooks over his real files: everything before any file is written is a
/// refusal or a count, and what is left of the records is removed also after an error.
#[cfg(target_os = "macos")]
mod past {
    use super::{day_of, filed_papers, library, or_say, set_up, Taken};
    use harvest_cli::past_check::{self as check, Args, Labelled, Opened, Pair, Plan, Reach};
    use harvest_core::{
        file::{history::Suggestion, ledger::Books, past::compared},
        model::{
            answer_change, category_change,
            ids::{CategoryId, DocumentId},
            refused_change, File, Refused,
            lit::Time,
            Answer, CategoryKind, Context, Decision, Random,
        },
        pdf::Engine,
        read::book::{self, Book, Outcome},
    };
    use sha2::{Digest, Sha256};
    use std::{
        collections::{BTreeMap, HashSet},
        io::{Read, Write},
        os::unix::fs::{DirBuilderExt, OpenOptionsExt},
        panic::{catch_unwind, AssertUnwindSafe},
        path::Path,
        sync::Arc,
    };

    const SETUP: &str = "the workbooks could not be set up";

    const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
    /// A larger file is not taken into memory.
    const MAX_BOOK: u64 = 200 * 1024 * 1024;

    /// A workbook that is his workbook of a year.
    pub struct InUse {
        pub document: DocumentId,
        pub year: i32,
        pub book: Arc<Book>,
        sha256: [u8; 32],
        bytes: u64,
    }

    /// The workbooks of the books file: what each is, and those in use with the year he gave.
    pub struct Opening {
        opened: Vec<Opened>,
        pub in_use: Vec<InUse>,
    }

    pub fn open_books(plan: &Plan) -> Opening {
        let mut out = Opening { opened: vec![], in_use: vec![] };
        let mut seen = HashSet::new();
        for (path, year) in &plan.books {
            let bytes = std::fs::File::open(path).ok().and_then(|f| {
                let mut bytes = Vec::new();
                (&f).take(MAX_BOOK + 1).read_to_end(&mut bytes).ok().filter(|_| bytes.len() as u64 <= MAX_BOOK).map(|_| bytes)
            });
            let Some(bytes) = bytes else {
                out.opened.push(Opened::Unreadable);
                continue;
            };
            let sha256: [u8; 32] = Sha256::digest(&bytes).into();
            if !seen.insert(sha256) {
                out.opened.push(Opened::Repeated);
                continue;
            }
            let read = book::read(&bytes).map(Arc::new);
            if let Some(book) = read.as_ref().ok().filter(|b| b.outcome == Outcome::Past) {
                out.in_use.push(InUse { document: DocumentId::of(&sha256), year: *year, book: Arc::clone(book), sha256, bytes: bytes.len() as u64 });
            }
            out.opened.push(Opened::Book(read));
        }
        out
    }

    /// The answers that stand in for his clicks: each workbook's year, and what each heading means.
    pub fn said(books: &mut Books, plan: &Plan, opening: &Opening, now: Time) -> Result<(), String> {
        let mut made: BTreeMap<&str, CategoryId> = BTreeMap::new();
        for name in plan.headings.iter().filter_map(|h| h.1.as_deref()) {
            if !made.contains_key(name) {
                let (id, built) = or_say(category_change(books.model(), name, CategoryKind::Expense, &mut Context { now, mint: &mut Random }), SETUP)?;
                or_say(books.commit(built), SETUP)?;
                made.insert(name, id);
            }
        }
        let mut answers = vec![];
        for w in &opening.in_use {
            // The document stands in the records, as the app stores a workbook: what it is, no more.
            let file = File { sha256: w.sha256, name: "workbook", bytes: w.bytes, media_type: XLSX, pages: None };
            let mut cx = Context { now, mint: &mut Random };
            if let Some(built) = or_say(refused_change(books.model(), &file, Refused::Book(Outcome::Past), &mut cx), SETUP)? {
                or_say(books.commit(built), SETUP)?;
            }
            or_say(books.set_book(w.document.clone(), Some(Arc::clone(&w.book))), SETUP)?;
            answers.push(Answer { decision: Decision::PastBook(w.document.clone(), Some(w.year)), reason: None });
        }
        for (heading, category) in &plan.headings {
            let category = category.as_deref().and_then(|c| made.get(c)).cloned();
            answers.push(Answer { decision: Decision::Heading(compared(heading), category), reason: None });
        }
        if answers.is_empty() {
            return Ok(());
        }
        let built = or_say(answer_change(books.model(), &answers, &mut Context { now, mint: &mut Random }), SETUP)?;
        or_say(books.commit(built), SETUP).map(drop)
    }

    /// The counts, `pairs.tsv`, and how many papers were left.
    fn check(engine: &Engine, args: &Args, plan: &Plan, journal: &Path, now: Time) -> Result<(String, String, usize), String> {
        let opening = open_books(plan);
        let (model, left, places) = filed_papers(engine, &args.papers, journal, now, &mut Random, false)?;
        let mut books = or_say(Books::open(model, day_of(now.0)), "the records could not be read")?;
        set_up(&mut books, args.year, now, &mut Random)?;
        said(&mut books, plan, &opening, now)?;
        let (rows, labels) = (books.past_rows(), books.ledger().labels().clone());
        // The reach counts what an earlier year taught, so the workbook of the year itself, and any
        // later one, is left out.
        for w in opening.in_use.iter().filter(|w| w.year >= args.year) {
            or_say(books.set_book(w.document.clone(), None), SETUP)?;
        }
        let ledger = books.ledger();
        let todo = ledger.todo(args.year);
        let mut reach = Reach::default();
        for (t, money) in todo.suggested.iter().chain(&todo.groups).flat_map(|g| &g.charges) {
            reach.add(ledger.suggestion(t) != Suggestion::New, u128::from(money.cents().unsigned_abs()));
        }
        let day = |t: &harvest_core::model::ids::TransactionId| ledger.row(t).map(|r| r.date);
        let run = check::Run { opened: &opening.opened, rows: &rows, labels: &labels, charge_days: &day, reach };
        let (pairs, labelled) = pairs(&books, &rows, &labels, &places);
        Ok((run.report(), check::pairs_tsv(pairs, labelled), left))
    }

    fn pairs(
        books: &Books, rows: &[(harvest_core::file::past::RowId, i32, harvest_core::read::book::PastRow, harvest_core::file::past::Joined)],
        labels: &harvest_core::file::past::Labels, places: &Taken,
    ) -> (Vec<Pair>, Vec<Labelled>) {
        use harvest_core::file::past::{Joined, LabelId};
        let ledger = books.ledger();
        let paper: BTreeMap<&DocumentId, &str> = places.iter().map(|(d, p)| (d, p.as_str())).collect();
        let how: BTreeMap<_, _> = labels.all().iter().filter_map(|l| if let LabelId::Charge(t) = &l.id { Some((t, l.how)) } else { None }).collect();
        let mut out = vec![];
        for (_, year, row, joined) in rows {
            let Joined::To(ids) = joined else { continue };
            let charges: Vec<_> = ids.iter().filter_map(|t| ledger.row(t)).collect();
            let days: Vec<_> = charges.iter().map(|c| c.date).collect();
            let (mut papers, mut pages) = (vec![], vec![]);
            for t in ids {
                let on = books.model().on_paper(t).unwrap_or_default();
                let first = on.first();
                papers.push(first.and_then(|o| paper.get(&o.document)).copied().unwrap_or_default().to_owned());
                pages.push(check::where_on_paper(first.and_then(|o| o.whole)));
            }
            out.push(Pair {
                year: *year,
                rule: check::rule_of(row, ids.first().and_then(|t| how.get(t)).copied(), &days),
                sheet: row.at.page,
                cell: (u32::try_from(row.at.left).unwrap_or(0), u32::try_from(row.at.top).unwrap_or(0)),
                text: row.name.clone().unwrap_or_default(),
                day: row.day,
                amount: row.amount,
                times: row.times,
                charge_text: charges.first().and_then(|c| c.texts.first()).cloned().unwrap_or_default(),
                charge_days: days,
                charge_amounts: charges.iter().map(|c| c.amount).collect(),
                paper: papers.join(";"),
                page: pages.join(";"),
            });
        }
        // The labels no join stands behind: by the key of a text, or by his word.
        let shops = books.shop_texts();
        let at: BTreeMap<_, _> = rows.iter().map(|r| (&r.0, (r.1, &r.2))).collect();
        let mut labelled = vec![];
        for l in labels.all() {
            let LabelId::Row(id) = &l.id else { continue };
            let Some(&(year, row)) = at.get(id) else { continue };
            let cell = (u32::try_from(row.at.left).unwrap_or(0), u32::try_from(row.at.top).unwrap_or(0));
            let shop = shops.get(&l.merchant).cloned().unwrap_or_default();
            labelled.push(Labelled { rule: l.how, year, sheet: row.at.page, cell, text: row.name.clone().unwrap_or_default(), shop });
        }
        (out, labelled)
    }

    pub fn run(args: &[std::ffi::OsString]) -> Result<String, String> {
        let args = check::parse(args)?;
        let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
        // Before anything is read that matters, and long before anything is written.
        let out = check::refuse_out(&args.out, home.as_deref()).map_err(|why| why.to_string())?;
        let text = or_say(std::fs::read_to_string(&args.books), "the books file cannot be read")?;
        let plan = check::read_plan(&text).map_err(|bad| bad.to_string())?;
        let engine = or_say(Engine::load(&library(args.pdfium.as_ref())), "PDFium could not be loaded")?;
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
        let now = Time(i64::try_from(since.as_secs()).unwrap_or(0));
        let scratch = std::env::temp_dir().join(format!("harvest-past-check-{}", std::process::id()));
        // The records hold the lines of the papers: his alone.
        or_say(std::fs::DirBuilder::new().mode(0o700).create(&scratch), "no room for the records")?;
        let done = catch_unwind(AssertUnwindSafe(|| check(&engine, &args, &plan, &scratch.join("journal"), now)));
        // Removed whether or not it worked, and whether or not it stopped.
        let removed = std::fs::remove_dir_all(&scratch);
        let (counts, pairs, left) = or_say(done, "the check stopped")??;
        or_say(removed, "the records made for this could not be removed")?;
        let opened = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(out.join("pairs.tsv"));
        let mut file = or_say(opened, "pairs.tsv could not be written")?;
        or_say(file.write_all(pairs.as_bytes()), "pairs.tsv could not be written")?;
        if left > 0 {
            eprintln!("papers-not-filed {left}");
        }
        Ok(counts)
    }
}
