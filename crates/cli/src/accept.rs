//! `harvest-cli accept` (W4-release, task T6): the parts that need no records, apart from the command so
//! that tests reach them. It is run by the maintainer on his own Mac, over the real papers of three
//! years, and says check by check whether the program may be shown to the owner. A yes has to be true:
//! each check has the fault it is there for, and a check that had nothing to look at says so and is not a
//! yes. Counts, and yes or no, leave on the screen and nothing else: no name, amount, day, account or file
//! name, also not in an error. What the maintainer has to read goes to one table for each check in the
//! output folder, and each row leads him to the place: which file, page or row, what was expected and
//! what was found.
pub mod books;

use crate::past_check::{day_number, day_text, plain};
use harvest_core::{
    export::{At, Cell, From as Src, Plan},
    money::Money,
    read::{printed, Cell as Printed, Date},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fmt,
    path::{Path, PathBuf},
    str::FromStr,
};

pub const USAGE: &str = "usage: harvest-cli accept --folder <folder> [--pdfium <library>]

Runs the papers and the workbooks of three years (2023, 2024, 2025) through the program's own reading,
records, ledger and plan, on this Mac and without a network, and says check by check yes or no. It ends
with 0 only if every line says yes; with 1 if one says no; with 2 if it could not run. Nothing but counts
and the words yes and no reaches the screen: no name, amount, day or file name, also not in an error.

The folder is outside every repository and is laid out like this:
  papers/      every statement (PDF) and list (CSV) of the three years, in any folders. It is never written to.
  books.tsv    his workbooks and what his headings mean, tabs between the columns, as for past-check:
                 book<TAB>path<TAB>year            one for each year; a path that is not absolute is below this folder
                 heading<TAB>heading<TAB>category  a heading and his category; a category left empty says the
                                                   heading is no cost of the business
  targets.txt  written before the run: decisions<TAB>year<TAB>most, one to a year; the decisions that sort 90%
               of that year's money, as `harvest-cli effort` counts them, may not be more.
  signed.tsv   the exceptions you have signed, one to a line, tabs between the columns:
                 paper<TAB>sha256 of the file<TAB>reason     a paper that is refused, unknown or not filed
                 chain<TAB>sha256 of the statement after the break<TAB>reason     a break in the balances
                 line<TAB>mark<TAB>reason      a line of his workbook that no payment is joined to
                 payment<TAB>mark<TAB>reason   a payment HARVEST counts as his cost that his workbook has no line for
                 class<TAB>year<TAB>class<TAB>count<TAB>cents<TAB>reason   all the lines of a class of a year that are left once
                                               those signed one by one are taken off (class: missing, unsure,
                                               carried, open or typed): exactly that many, of exactly that sum in
                                               cents; stale when either changes. Never for a payment or a total.
                 nothing<TAB>overlap<TAB>reason   that no month is covered by both statements and lists (only
                                               for `overlap`, once; it is stale, and a no, as soon as one is)
               Empty lines and lines that begin with # are skipped. The reason is never empty. The hashes and
               the marks are in the tables; a mark changes when the line or the payment changes. A line that
               fits nothing that is wrong now is a no, so that the list only shrinks.
  out/         empty, in a folder only you can use, in none that is copied elsewhere, and in no repository.
               One table for each check is written there, sorted, tabs between the columns: <check>.tsv.

The screen has a line for each check: its name, its counts, and yes or no; where it had nothing to look at
it says `nothing 1` and is no. Then the verdict, `result yes` or `result no`. How far it is goes to the
other stream, in counts: `reading 25 of 400`, `filing 2 of 4`, `exporting 1 of 3`, `answering 1 of 90`.
  statements  PDFs that read: files, proved, refused, signed, open. Open is a no.
  exports     lists and exports that read, the same.
  layouts     files that no layout of ours fits (unknown or ambiguous) are refused: files, unknown, signed, open.
  filing      papers that read and that the records took: proved, filed, left, signed, open. The table says what
              the records answered of each they did not take: asks-which-account, asks-something-else, refused.
  chain       each statement opens with what the one before it closed with: statements, accounts, pairs, again,
              broken, signed, open. A statement that is missing is a break. The same statement saved twice (one
              account, closing day and both balances) is counted as `again` and is no break.
  overlap     each account and month that statements and lists both cover has one total from the statements, from
              the lists and from both: accounts, months, both, differ.
  trace       every number of the workbook of 2023, 2024 and 2025 has a source, and the text at the place it leads
              to reads as that number (a list's amount as the reader of that layout reads it): years, planned,
              numbers, places, wrong.
  repeat      the workbook of each year, made twice from records made twice, is the same bytes: years, made, same.
  workbooks   his workbooks, read: years, without, lines, empty, outside, unsaid, unused, refused, unplanned. Every
              year has one; every heading has a word of yours; every sheet with amounts has a total of his that
              fits, or is signed (as a line, by the mark in the table); the records took every answer made.
  lines       each line of his is in one class (joined; missing, where no payment of its amount is on any paper of
              the year or the month beside it that no line is joined to; unsure, where one is, and the table gives up
              to three, the same day first, with day, name, paper and place; carried over; typed by hand; open) and
              each payment HARVEST counts as his cost that his workbook lacks is listed: lines, joined, missing,
              unsure, carried, typed, open, payments, signed, left. Left is a no: what is not joined is signed,
              by line or by class of a year, and a payment by its mark.
  totals      for each of his categories in each year, HARVEST's total is his, or the lines and payments of the
              classes above make up the difference to the cent: years, categories, equal, explained, wrong.
              The year 2025 is held to the lines entered in it: later payments are not asked for.
  effort      the decisions that sort 90% of each year's money, with the year's own workbook held out, are no more
              than targets.txt says: years, targets, decisions, over.
  signed      every line of signed.tsv fits something that is wrong now: lines, fit, stale.

The tables lead to the spot: the file below papers/, its sha256, the page and the height on it (or the sheet
and the cell), what was expected and what was found. `lines-<year>.tsv` holds what is not joined, both ways,
and `spots.tsv` each place where a total, a line or a payment is not as it should be, the largest first.";

/// The years whose workbooks are made and followed back to the papers.
pub const YEARS: [i32; 3] = [2023, 2024, 2025];

/// The arguments, each given once.
#[derive(Debug)]
pub struct Args {
    pub folder: PathBuf,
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
        let name = pair[0].to_str().filter(|n| ["--folder", "--pdfium"].contains(n)).ok_or_else(usage)?;
        if found.insert(name, &pair[1]).is_some() {
            return Err(usage());
        }
    }
    let folder = found.get("--folder").map(PathBuf::from).ok_or_else(usage)?;
    Ok(Args { folder, pdfium: found.get("--pdfium").map(|p| (*p).clone()) })
}

/// The places of the folder the command works in.
#[derive(Debug, PartialEq, Eq)]
pub struct Folder {
    pub dir: PathBuf,
    pub papers: PathBuf,
    pub signed: PathBuf,
    /// His workbooks and headings, and what he wants of the effort: read by the run, so that a missing
    /// one is said there, in words, as `signed.tsv` is.
    pub books: PathBuf,
    pub targets: PathBuf,
    /// Checked by the rules of `refuse_out`, links followed.
    pub out: PathBuf,
}

/// What the folder must hold: `papers/` and `signed.tsv`, and an empty `out/` that is fit for what is
/// written there. `books.tsv` and `targets.txt` are read by the run.
///
/// # Errors
/// Fixed words, never a path.
pub fn folder(dir: &Path, home: Option<&Path>) -> Result<Folder, String> {
    let (papers, signed) = (dir.join("papers"), dir.join("signed.tsv"));
    let is = |path: &Path, dir: bool| std::fs::metadata(path).is_ok_and(|m| if dir { m.is_dir() } else { m.is_file() });
    if !is(&papers, true) || !is(&signed, false) {
        return Err("the folder does not hold papers and signed.tsv".to_owned());
    }
    let out = crate::past_check::refuse_out(&dir.join("out"), home).map_err(|why| why.to_string())?;
    Ok(Folder { dir: dir.to_owned(), papers, signed, books: dir.join("books.tsv"), targets: dir.join("targets.txt"), out })
}

/// The number of the line, and nothing of what it says.
#[derive(Debug, PartialEq, Eq)]
pub struct BadLine(pub usize);

impl fmt::Display for BadLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {} of signed.tsv is not in its form", self.0)
    }
}

/// What an exception is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Sign {
    /// A paper by the hash of its file.
    Paper,
    /// A break in the chain of balances, by the hash of the statement that opens after it.
    Chain,
    /// A line of his workbook, by its mark.
    Line,
    /// A payment his workbook has no line for, by its mark.
    Payment,
    /// A class of lines of a year, by how many and what sum: held to exactly those.
    Class,
    /// That there is nothing for `overlap` to look at: no month that statements and lists both cover.
    Nothing,
}

/// The exceptions he has signed, each with the reason.
#[derive(Debug, PartialEq, Eq, Default)]
pub struct Signed(pub Vec<(Sign, [u8; 32], String)>);

fn hash_of(text: &str) -> Option<[u8; 32]> {
    let digits = text.as_bytes();
    if digits.len() != 64 || !digits.iter().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(b)) {
        return None;
    }
    Some(std::array::from_fn(|i| u8::from_str_radix(&text[2 * i..2 * i + 2], 16).unwrap_or_default()))
}

pub fn hex(hash: &[u8; 32]) -> String {
    hash.iter().map(|b| format!("{b:02x}")).collect()
}

impl Signed {
    /// Lines `paper<TAB>sha256 of the file in lower case<TAB>reason`, or `chain` and the hash of the
    /// statement after the break. Empty lines and lines that begin with `#` are skipped. The reason is
    /// not empty, and a thing is signed once.
    ///
    /// # Errors
    /// The first line that is not in its form.
    pub fn read(text: &str) -> Result<Signed, BadLine> {
        let mut out: Vec<(Sign, [u8; 32], String)> = vec![];
        let lines = text.strip_prefix('\u{feff}').unwrap_or(text).lines().enumerate();
        for (n, line) in lines.filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
            let fields: Vec<&str> = line.split('\t').collect();
            // The one thing signed by words and not by a hash, and for this one check only.
            if let ["nothing", "overlap", reason] = fields[..] {
                if reason.trim().is_empty() || out.iter().any(|(s, _, _)| *s == Sign::Nothing) {
                    return Err(BadLine(n + 1));
                }
                out.push((Sign::Nothing, [0; 32], reason.to_owned()));
                continue;
            }
            if let ["class", year, kind, count, cents, reason] = fields[..] {
                let numbers = (year.len() == 4).then(|| year.parse::<i32>().ok()).flatten().zip(count.parse::<u64>().ok()).zip(cents.parse::<i64>().ok());
                let (Some(((year, count), cents)), true) = (numbers, books::SIGNABLE.contains(&kind) && !reason.trim().is_empty()) else { return Err(BadLine(n + 1)) };
                // A class of a year once: a second word about it would be another sum.
                if out.iter().any(|(s, _, r)| *s == Sign::Class && r.starts_with(&format!("{year} {kind}: "))) {
                    return Err(BadLine(n + 1));
                }
                out.push((Sign::Class, books::class_mark(year, kind, count, cents), format!("{year} {kind}: {reason}")));
                continue;
            }
            let sign = match fields[..] {
                ["paper", ..] => Sign::Paper,
                ["chain", ..] => Sign::Chain,
                ["line", ..] => Sign::Line,
                ["payment", ..] => Sign::Payment,
                _ => return Err(BadLine(n + 1)),
            };
            let [_, hash, reason] = fields[..] else { return Err(BadLine(n + 1)) };
            let hash = hash_of(hash).filter(|h| out.iter().all(|(s, o, _)| (*s, o) != (sign, h))).ok_or(BadLine(n + 1))?;
            if reason.trim().is_empty() {
                return Err(BadLine(n + 1));
            }
            out.push((sign, hash, reason.to_owned()));
        }
        Ok(Signed(out))
    }

    pub(crate) fn has(&self, sign: Sign, hash: &[u8; 32]) -> bool {
        self.0.iter().any(|(s, h, _)| *s == sign && h == hash)
    }
}

/// What one check says: its counts, and the table of what is to be read. `looked` is how many things it
/// had to look at; with none it says so, and it is not a yes.
#[derive(Debug, PartialEq, Eq)]
pub struct Check {
    pub name: &'static str,
    pub counts: Vec<(&'static str, u64)>,
    pub looked: u64,
    pub yes: bool,
    pub table: String,
}

impl Check {
    /// The line of the screen: the name, each count, and the word. Names are fixed, so that no text of a
    /// paper can reach it.
    pub fn line(&self) -> String {
        let mut out = self.name.to_owned();
        for (name, n) in &self.counts {
            out += &format!(" {name} {n}");
        }
        if self.looked == 0 {
            out += " nothing 1";
        }
        out + if self.yes { " yes" } else { " no" }
    }
}

/// A table: the heading, then the rows sorted, tabs between the columns, a text made harmless to a
/// spreadsheet program.
fn tsv(heading: &[&str], mut rows: Vec<Vec<String>>) -> String {
    rows.sort();
    let mut out = heading.join("\t") + "\n";
    for row in rows {
        out += &row.iter().map(|c| plain(c)).collect::<Vec<_>>().join("\t");
        out.push('\n');
    }
    out
}

/// The whole of the screen: a line for each check, then the verdict. The second is whether every line
/// says yes.
pub fn screen(checks: &[Check]) -> (String, bool) {
    let all = checks.iter().all(|c| c.yes);
    let mut out: String = checks.iter().map(|c| c.line() + "\n").collect();
    out += if all { "result yes\n" } else { "result no\n" };
    (out, all)
}

// ---- the papers ----

/// What came of reading a file, as far as the checks of the papers need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Class {
    Proved,
    /// A refusal by its fixed name, and where on the page it was found.
    Refused(&'static str, Option<(u32, i32)>),
    /// No layout of ours: unknown or ambiguous.
    Unknown(&'static str),
    /// The file cannot be opened.
    Unopened,
    /// Neither a statement nor a list: a picture, a note without a layout.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Judged {
    pub sha: [u8; 32],
    /// Below the papers' folder.
    pub path: String,
    /// A table, not a statement.
    pub list: bool,
    pub class: Class,
    /// Whether the records took it, of a paper that proves.
    pub filed: bool,
    /// What the records answered of a paper they did not take: `asks-which-account`, `asks-something-else`
    /// or `refused`; empty where it is not known.
    pub why: &'static str,
}

impl Judged {
    /// Why the paper is an exception that needs his signature, if it is.
    fn problem(&self) -> Option<&'static str> {
        match self.class {
            Class::Proved if self.filed => None,
            Class::Proved if self.why.is_empty() => Some("not-filed"),
            Class::Proved => Some(self.why),
            Class::Refused(name, _) | Class::Unknown(name) => Some(name),
            Class::Unopened => Some("unopened"),
            Class::Other => None,
        }
    }
}

/// The four checks of the papers: statements, exports, layouts and filing.
pub fn papers(judged: &[Judged], signed: &Signed) -> [Check; 4] {
    let count = |keep: &dyn Fn(&Judged) -> bool| judged.iter().filter(|j| keep(j)).count() as u64;
    // A file that cannot be opened has no hash to sign.
    let sorted = |j: &Judged| j.class != Class::Unopened && signed.has(Sign::Paper, &j.sha);
    let heading = ["file", "sha256", "problem", "page", "top", "signed"];
    let rows = |keep: &dyn Fn(&Judged) -> bool| -> String {
        let rows = judged
            .iter()
            .filter_map(|j| keep(j).then(|| j.problem()).flatten().map(|problem| (j, problem)))
            .map(|(j, problem)| {
                let (page, top) = if let Class::Refused(_, Some((page, top))) = j.class { (page.to_string(), top.to_string()) } else { (String::new(), String::new()) };
                vec![j.path.clone(), if j.class == Class::Unopened { String::new() } else { hex(&j.sha) }, problem.to_owned(), page, top, if sorted(j) { "yes" } else { "no" }.to_owned()]
            })
            .collect();
        tsv(&heading, rows)
    };
    // A paper that is read with a refusal, or cannot be opened, belongs to the check of its kind; one that
    // no layout fits to the check of layouts.
    let of_kind = |list: bool| move |j: &Judged| j.list == list && matches!(j.class, Class::Proved | Class::Refused(..) | Class::Unopened);
    let kind = |name: &'static str, list: bool| {
        let mine = of_kind(list);
        let (files, proved) = (count(&mine), count(&|j| mine(j) && j.class == Class::Proved));
        let refused = files - proved;
        let signed_n = count(&|j| mine(j) && j.class != Class::Proved && sorted(j));
        let open = refused - signed_n;
        Check {
            name,
            counts: vec![("files", files), ("proved", proved), ("refused", refused), ("signed", signed_n), ("open", open)],
            looked: files,
            yes: files > 0 && open == 0,
            table: rows(&|j| mine(j) && j.class != Class::Proved),
        }
    };
    let unknown = |j: &Judged| matches!(j.class, Class::Unknown(_));
    let seen = count(&|j| j.class != Class::Other && j.class != Class::Unopened);
    let (unknown_n, unknown_signed) = (count(&unknown), count(&|j| unknown(j) && sorted(j)));
    let layouts = Check {
        name: "layouts",
        counts: vec![("files", seen), ("unknown", unknown_n), ("signed", unknown_signed), ("open", unknown_n - unknown_signed)],
        looked: seen,
        yes: seen > 0 && unknown_n == unknown_signed,
        table: rows(&unknown),
    };
    let proved = count(&|j| j.class == Class::Proved);
    let left = count(&|j| j.class == Class::Proved && !j.filed);
    let left_signed = count(&|j| j.class == Class::Proved && !j.filed && sorted(j));
    let filing = Check {
        name: "filing",
        counts: vec![("proved", proved), ("filed", proved - left), ("left", left), ("signed", left_signed), ("open", left - left_signed)],
        looked: proved,
        yes: proved > 0 && left == left_signed,
        table: rows(&|j| j.class == Class::Proved),
    };
    [kind("statements", false), kind("exports", true), layouts, filing]
}

/// Every line of `signed.tsv` fits something that is wrong now: a paper that is an exception, or a break
/// of the chain. A line that fits nothing says what he signed is no more, and the list only shrinks. An
/// empty list has nothing wrong in it.
pub fn signed(judged: &[Judged], signed: &Signed, breaks: &BTreeSet<[u8; 32]>) -> Check {
    signed_with(judged, signed, breaks, &BTreeSet::new())
}

/// [`signed`], with the lines of his workbooks and the payments that are left without a line, by their
/// marks, as things that may be signed too.
pub fn signed_with(judged: &[Judged], signed: &Signed, breaks: &BTreeSet<[u8; 32]>, marks: &BTreeSet<(Sign, [u8; 32])>) -> Check {
    let papers: BTreeSet<[u8; 32]> = judged.iter().filter(|j| j.problem().is_some() && j.class != Class::Unopened).map(|j| j.sha).collect();
    let fits = |sign: Sign, h: &[u8; 32]| match sign {
        Sign::Paper => papers.contains(h),
        Sign::Chain => breaks.contains(h),
        Sign::Line | Sign::Payment | Sign::Class | Sign::Nothing => marks.contains(&(sign, *h)),
    };
    let stale: Vec<&(Sign, [u8; 32], String)> = signed.0.iter().filter(|(sign, h, _)| !fits(*sign, h)).collect();
    let kind = |sign: Sign| match sign {
        Sign::Paper => "paper",
        Sign::Chain => "chain",
        Sign::Line => "line",
        Sign::Payment => "payment",
        Sign::Class => "class",
        Sign::Nothing => "nothing",
    };
    Check {
        name: "signed",
        counts: vec![("lines", signed.0.len() as u64), ("fit", (signed.0.len() - stale.len()) as u64), ("stale", stale.len() as u64)],
        looked: 1,
        yes: stale.is_empty(),
        table: tsv(&["kind", "sha256", "reason"], stale.iter().map(|(k, h, r)| vec![kind(*k).to_owned(), if *k == Sign::Nothing { "overlap".to_owned() } else { hex(h) }, r.clone()]).collect()),
    }
}

// ---- the balances ----

/// A statement that prints both balances and the account they are of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stub {
    pub path: String,
    pub sha: [u8; 32],
    /// What the account is called by what the statement prints.
    pub account: String,
    pub closing: Date,
    pub previous: Money,
    pub new: Money,
    /// The page of the previous balance.
    pub page: u32,
}

/// The balances of each account chain: where one statement follows another, it opens with what the one
/// before closed with. A statement that is missing shows as a break; he signs a break by the hash of the
/// statement after it. Returns those hashes too.
pub fn chain(stubs: &[Stub], signed: &Signed) -> (Check, BTreeSet<[u8; 32]>) {
    let mut by_account: BTreeMap<&str, Vec<&Stub>> = BTreeMap::new();
    for stub in stubs {
        by_account.entry(&stub.account).or_default().push(stub);
    }
    let (mut pairs, mut again, mut rows, mut breaks) = (0u64, 0u64, vec![], BTreeSet::new());
    for list in by_account.values_mut() {
        list.sort_by_key(|s| (day_number(&s.closing), s.path.clone()));
        // The same statement saved twice, in files of other bytes, is one: it is counted and goes on.
        let mut kept: Vec<&Stub> = vec![];
        for stub in list.iter().copied() {
            let same = |k: &&Stub| day_number(&k.closing) == day_number(&stub.closing) && k.previous == stub.previous && k.new == stub.new;
            if kept.last().is_some_and(same) {
                again += 1;
            } else {
                kept.push(stub);
            }
        }
        for two in kept.windows(2) {
            pairs += 1;
            if two[0].new != two[1].previous {
                let (this, before) = (two[1], two[0]);
                breaks.insert(this.sha);
                let how = if signed.has(Sign::Chain, &this.sha) { "yes" } else { "no" };
                rows.push(vec![this.path.clone(), this.page.to_string(), before.new.to_string(), this.previous.to_string(), day_text(&this.closing), before.path.clone(), hex(&this.sha), how.to_owned()]);
            }
        }
    }
    let broken = rows.len() as u64;
    let signed_n = breaks.iter().filter(|h| signed.has(Sign::Chain, h)).count() as u64;
    let check = Check {
        name: "chain",
        counts: vec![("statements", stubs.len() as u64), ("accounts", by_account.len() as u64), ("pairs", pairs), ("again", again), ("broken", broken), ("signed", signed_n), ("open", broken - signed_n)],
        looked: pairs,
        yes: pairs > 0 && broken == signed_n,
        table: tsv(&["file", "page", "expected", "found", "closing", "after", "sha256", "signed"], rows),
    };
    (check, breaks)
}

// ---- the overlap ----

/// An account, by something that is the same in every set of records.
pub type Key = String;

/// One set of records: what it counts for each account and month (the payments and their sum in
/// cents), and the days each account has papers for.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Side {
    pub totals: BTreeMap<(Key, i32, u8), (u32, i64)>,
    pub covered: Vec<(Key, Date, Date)>,
}

impl Side {
    /// Whether every day of the month is inside the papers of the account, which are joined where they
    /// meet.
    fn covers(&self, key: &str, year: i32, month: u8) -> bool {
        let first = day_number(&Date { year, month, day: 1 });
        let next = if month == 12 { Date { year: year + 1, month: 1, day: 1 } } else { Date { year, month: month + 1, day: 1 } };
        let last = day_number(&next) - 1;
        let mut ranges: Vec<(i64, i64)> = self.covered.iter().filter(|c| c.0 == key).map(|c| (day_number(&c.1), day_number(&c.2))).collect();
        ranges.sort_unstable();
        let mut joined: Vec<(i64, i64)> = vec![];
        for (from, to) in ranges {
            match joined.last_mut() {
                Some(end) if from <= end.1 + 1 => end.1 = end.1.max(to),
                _ => joined.push((from, to)),
            }
        }
        joined.iter().any(|(from, to)| *from <= first && last <= *to)
    }

    fn total(&self, key: &str, year: i32, month: u8) -> (u32, i64) {
        self.totals.get(&(key.to_owned(), year, month)).copied().unwrap_or_default()
    }
}

fn said((count, cents): (u32, i64)) -> String {
    format!("{count} payments {}", Money::from_cents(cents))
}

/// Each account and month that statements and lists both cover has one total from the statements, from
/// the lists and from both together; one that only one of them covers has what that one says. `paper`
/// gives a paper of the account, for the table.
pub fn overlap(statements: &Side, lists: &Side, both: &Side, paper: &dyn Fn(&str) -> String) -> Check {
    overlap_with(statements, lists, both, paper, &Signed::default())
}

/// [`overlap`], where `nothing<TAB>overlap<TAB>reason` in `signed.tsv` makes it a yes while there is truly
/// nothing to look at (no month that both cover) and nothing differs. Once there is something, the line is
/// stale (see [`signed_with`]) and the check is what it finds.
pub fn overlap_with(statements: &Side, lists: &Side, both: &Side, paper: &dyn Fn(&str) -> String, signed: &Signed) -> Check {
    let months: BTreeSet<&(Key, i32, u8)> = [statements, lists, both].into_iter().flat_map(|s| s.totals.keys()).collect();
    let (mut accounts, mut compared, mut together, mut rows) = (BTreeSet::new(), 0u64, 0u64, vec![]);
    for (key, year, month) in months {
        let (in_s, in_l) = (statements.covers(key, *year, *month), lists.covers(key, *year, *month));
        let (s, l, b) = (statements.total(key, *year, *month), lists.total(key, *year, *month), both.total(key, *year, *month));
        let same = match (in_s, in_l) {
            (false, false) => continue,
            (true, true) => s == l && l == b,
            (true, false) => s == b,
            (false, true) => l == b,
        };
        accounts.insert(key);
        compared += 1;
        together += u64::from(in_s && in_l);
        if !same {
            let shown = |covered: bool, total| if covered { said(total) } else { "not covered".to_owned() };
            rows.push(vec![paper(key), format!("{year:04}-{month:02}"), shown(in_s, s), shown(in_l, l), said(b)]);
        }
    }
    let differ = rows.len() as u64;
    Check {
        name: "overlap",
        counts: vec![("accounts", accounts.len() as u64), ("months", compared), ("both", together), ("differ", differ)],
        looked: together,
        yes: differ == 0 && (together > 0 || signed.0.iter().any(|s| s.0 == Sign::Nothing)),
        table: tsv(&["paper", "month", "statements", "lists", "both"], rows),
    }
}

// ---- the trace ----

/// Where a number is not what it should be, for the table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub year: i32,
    pub what: &'static str,
    /// The paper and where on it, or the sheet and the cell.
    pub file: String,
    pub at: String,
    pub expected: String,
    pub found: String,
}

/// What stands where a payment's amount is from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Seen {
    /// The text printed there.
    Printed(String),
    /// His own answer, with its reason.
    Answer(Option<String>),
    Nowhere,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Look {
    pub file: String,
    pub at: String,
    /// What the place has to read as; money that leaves is positive and the sign is not looked at.
    pub expected: Money,
    pub seen: Seen,
}

/// What a place of a list prints, as the reader of the layout of that paper reads it (`read::printed`: the
/// form of the layout, with or without decimals, sign and space); a text the reader does not take is told as
/// it is. No second parser: the amount of a list is read in one place only.
pub fn printed_as_read(layout: Option<&str>, text: &str) -> String {
    let read = layout.and_then(|layout| [Printed::Amount, Printed::Net, Printed::Fee].into_iter().find_map(|cell| printed(layout, cell, text)));
    read.map_or_else(|| text.to_owned(), |money| money.to_string())
}

/// Whether the printed text reads as the value.
fn reads_as(text: &str, expected: Money) -> Result<(), String> {
    let squeezed: String = text.chars().filter(|c| !c.is_whitespace()).collect();
    match Money::from_str(&squeezed) {
        Ok(read) if read.cents().abs() == expected.cents().abs() => Ok(()),
        Ok(read) => Err(read.to_string()),
        Err(_) => Err("no amount".to_owned()),
    }
}

/// Every place a number leads to has a text that reads as that number, or an answer that says why.
pub fn places(year: i32, looks: &[Look]) -> Vec<Finding> {
    let mut out = vec![];
    for look in looks {
        let mut find = |what, found: String| {
            out.push(Finding { year, what, file: look.file.clone(), at: look.at.clone(), expected: look.expected.to_string(), found });
        };
        match &look.seen {
            Seen::Printed(text) => {
                if let Err(found) = reads_as(text, look.expected) {
                    find("the place reads as another value", found);
                }
            }
            Seen::Answer(reason) if reason.as_deref().is_none_or(|r| r.trim().is_empty()) => find("an answer without a reason", String::new()),
            Seen::Answer(_) => {}
            Seen::Nowhere => find("a number without a place", String::new()),
        }
    }
    out
}

/// The cells of a plan by place.
struct Grid<'a> {
    cells: Vec<BTreeMap<At, &'a Cell>>,
}

impl<'a> Grid<'a> {
    fn new(plan: &'a Plan) -> Grid<'a> {
        Grid { cells: plan.sheets.iter().map(|s| s.cells.iter().map(|c| (c.at, &c.cell)).collect()).collect() }
    }

    fn cell(&self, sheet: usize, at: At) -> Option<&'a Cell> {
        self.cells.get(sheet)?.get(&at).copied()
    }

    fn text(&self, sheet: usize, row: u32, column: u32) -> Option<&'a str> {
        match self.cell(sheet, At { row, column })? {
            Cell::Text(t) => Some(t),
            _ => None,
        }
    }

    fn money(&self, sheet: usize, at: At) -> Option<i64> {
        match self.cell(sheet, at)? {
            Cell::Money(m) => Some(m.cents()),
            Cell::Product { is, .. } | Cell::Sum { is, .. } | Cell::Link { is, .. } => Some(is.cents()),
            _ => None,
        }
    }
}

fn address(at: At) -> String {
    format!("{}{}", crate::past_check::column_letters(at.column), at.row)
}

/// The plan of a year, number by number: each number has its source and a text has none; a total is its
/// cells added, a product its two cells, a link its one; a count is the length of its list of payments,
/// and a sum of payments is one of their sides. How many numbers there are is returned with what is
/// wrong.
pub fn numbers(year: i32, plan: &Plan) -> (u64, Vec<Finding>) {
    let grid = Grid::new(plan);
    let (mut counted, mut out) = (0u64, vec![]);
    for (n, sheet) in plan.sheets.iter().enumerate() {
        for cell in &sheet.cells {
            let number = matches!(cell.cell, Cell::Money(_) | Cell::Count(_) | Cell::Product { .. } | Cell::Sum { .. } | Cell::Link { .. } | Cell::Day(_));
            counted += u64::from(number);
            let mut wrong = |what, expected: String, found: String| {
                out.push(Finding { year, what, file: format!("sheet {}", n + 1), at: address(cell.at), expected, found });
            };
            if cell.from.is_some() != number {
                wrong(if number { "a number without a source" } else { "a text with a source" }, String::new(), String::new());
                continue;
            }
            match (&cell.cell, &cell.from) {
                (Cell::Sum { areas, is }, Some(Src::Cells(cells))) => {
                    let inside = |c: &harvest_core::export::CellAt| areas.iter().any(|a| (a.from.row..=a.to.row).contains(&c.at.row) && (a.from.column..=a.to.column).contains(&c.at.column));
                    let added: Option<i64> = cells.iter().map(|c| grid.money(c.sheet, c.at)).sum();
                    if !cells.iter().all(inside) || added != Some(is.cents()) {
                        wrong("a total that is not its cells", is.to_string(), added.map(|c| Money::from_cents(c).to_string()).unwrap_or_default());
                    }
                }
                (Cell::Product { price, times, .. }, Some(Src::Cells(cells))) if cells.iter().map(|c| c.at).collect::<Vec<_>>() != [*price, *times] => {
                    wrong("a product that is not its two cells", String::new(), String::new());
                }
                (Cell::Link { sheet: other, at, .. }, Some(Src::Cells(cells))) if cells.iter().map(|c| (c.sheet, c.at)).collect::<Vec<_>>() != [(*other, *at)] => {
                    wrong("a link that is not its one cell", String::new(), String::new());
                }
                (Cell::Count(c), Some(Src::Pieces(list))) if *c as usize != list.len() => wrong("a count that is not its payments", c.to_string(), list.len().to_string()),
                (Cell::Money(m), Some(Src::Pieces(list))) => {
                    let (out_of, into) = list.iter().fold((0i64, 0i64), |a, x| if x.1.cents() < 0 { (a.0, a.1 - x.1.cents()) } else { (a.0 + x.1.cents(), a.1) });
                    let net = out_of - into;
                    // What went between the owner and the business, and what is on the way, are a part of
                    // the moved payments, and the rows do not say which: they lead to all of them.
                    let part = sheet.name == "Start here" && cell.at.column == 3 && grid.text(n, cell.at.row, 1).is_some_and(|t| t.starts_with("of these") || t.starts_with("on the way"));
                    if !part && ![out_of, into, net, -net, 0].contains(&m.cents()) {
                        wrong("a sum that is not its payments", m.to_string(), String::new());
                    }
                }
                (Cell::Day(_), Some(Src::Paper(regions))) if regions.is_empty() => wrong("a day without a paper", String::new(), String::new()),
                (Cell::Day(_), Some(Src::Pieces(list))) if list.len() != 1 => wrong("a day of other than one payment", String::new(), String::new()),
                _ => {}
            }
        }
    }
    (counted, out)
}

/// What the trace of the plan of one year came to; `None`: no plan could be made.
pub struct Traced {
    pub year: i32,
    pub numbers: u64,
    pub places: u64,
    pub findings: Vec<Finding>,
}

/// Every number of the plans leads to a place whose text reads as that value, and the plans are
/// there.
pub fn trace(years: &[Option<Traced>]) -> Check {
    let made: Vec<&Traced> = years.iter().flatten().collect();
    let (numbers, places): (u64, u64) = made.iter().fold((0, 0), |a, t| (a.0 + t.numbers, a.1 + t.places));
    let wrong: u64 = made.iter().map(|t| t.findings.len() as u64).sum();
    let rows = made
        .iter()
        .flat_map(|t| &t.findings)
        .map(|f| vec![f.year.to_string(), f.what.to_owned(), f.file.clone(), f.at.clone(), f.expected.clone(), f.found.clone()])
        .collect();
    Check {
        name: "trace",
        counts: vec![("years", years.len() as u64), ("planned", made.len() as u64), ("numbers", numbers), ("places", places), ("wrong", wrong)],
        looked: numbers.min(places),
        yes: made.len() == years.len() && numbers > 0 && places > 0 && wrong == 0,
        table: tsv(&["year", "what", "file", "at", "expected", "found"], rows),
    }
}

// ---- the same bytes ----

/// The workbook of a year made twice, from records made twice: `None` where none could be made.
pub struct Twice {
    pub year: i32,
    pub first: Option<Vec<u8>>,
    pub second: Option<Vec<u8>>,
}

pub fn repeat(runs: &[Twice]) -> Check {
    let made = runs.iter().filter(|r| r.first.is_some() && r.second.is_some()).count() as u64;
    let same = runs.iter().filter(|r| r.first.is_some() && r.first == r.second).count() as u64;
    let rows = runs
        .iter()
        .filter(|r| r.first.is_none() || r.first != r.second)
        .map(|r| {
            let size = |b: &Option<Vec<u8>>| b.as_ref().map_or("none".to_owned(), |b| b.len().to_string());
            let at = match (&r.first, &r.second) {
                (Some(a), Some(b)) => a.iter().zip(b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len())).to_string(),
                _ => String::new(),
            };
            vec![r.year.to_string(), size(&r.first), size(&r.second), at]
        })
        .collect();
    Check {
        name: "repeat",
        counts: vec![("years", runs.len() as u64), ("made", made), ("same", same)],
        looked: made,
        yes: !runs.is_empty() && same == runs.len() as u64,
        table: tsv(&["year", "bytes", "again", "first-difference"], rows),
    }
}
