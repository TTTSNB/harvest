//! `harvest-cli past-check` (W2-workbooks section 8): the parts that need no records, apart from the
//! command so that tests reach them. It is run by the maintainer on his own Mac, over his real papers
//! and workbooks, to see before anything is shown to the owner whether a line was joined to the wrong
//! payment. Counts leave on the screen and nothing else: no name, amount, heading, day, path or file
//! name, also not in an error. `pairs.tsv` goes into a folder that has been checked first.
use harvest_core::{
    file::past::{compared, How, Joined, LabelId, Labels, RowId},
    model::{ids::TransactionId, Spot},
    money::Money,
    read::{
        book::{Book, BookError, Outcome, PastRow, Sort},
        Date,
    },
};
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fmt,
    path::{Path, PathBuf},
    sync::Arc,
};

pub const USAGE: &str = "usage: harvest-cli past-check --year <year> --papers <folder> --books <file> --out <folder> [--pdfium <library>]";

/// Days within which a row and a payment are joined by day and name (section 5).
const NEAR: i64 = 5;

/// The arguments, each given once.
#[derive(Debug)]
pub struct Args {
    pub year: i32,
    pub papers: PathBuf,
    pub books: PathBuf,
    pub out: PathBuf,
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
        let name = pair[0].to_str().filter(|n| ["--year", "--papers", "--books", "--out", "--pdfium"].contains(n)).ok_or_else(usage)?;
        if found.insert(name, &pair[1]).is_some() {
            return Err(usage());
        }
    }
    let year = found.get("--year").and_then(|y| y.to_str()?.parse().ok()).ok_or_else(usage)?;
    let path = |name: &str| found.get(name).map(PathBuf::from).ok_or_else(usage);
    Ok(Args { year, papers: path("--papers")?, books: path("--books")?, out: path("--out")?, pdfium: found.get("--pdfium").map(|p| (*p).clone()) })
}

/// The number of the line, and nothing of what it says.
#[derive(Debug, PartialEq, Eq)]
pub struct BadLine(pub usize);

impl fmt::Display for BadLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {} of the books file is not in its form", self.0)
    }
}

/// What the books file says: each workbook's path and year, and what each heading means. It stands in
/// for the clicks of the owner.
#[derive(Debug, PartialEq, Eq)]
pub struct Plan {
    pub books: Vec<(PathBuf, i32)>,
    /// A heading and the category of his, or none: no cost of the business.
    pub headings: Vec<(String, Option<String>)>,
}

/// Lines `book<TAB>path<TAB>year` and `heading<TAB>heading<TAB>category`; a category left empty says
/// the heading is no cost of the business. Empty lines and lines that begin with `#` are skipped. A
/// heading said twice (as headings are compared) keeps the last word.
///
/// # Errors
/// The first line that is not in its form.
pub fn read_plan(text: &str) -> Result<Plan, BadLine> {
    let mut plan = Plan { books: vec![], headings: vec![] };
    let mut keys: Vec<String> = vec![];
    let lines = text.strip_prefix('\u{feff}').unwrap_or(text).lines().enumerate();
    for (n, line) in lines.filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
        let fields: Vec<&str> = line.split('\t').collect();
        match fields[..] {
            ["book", path, year] if !path.is_empty() && year.len() == 4 && year.bytes().all(|b| b.is_ascii_digit()) => {
                plan.books.push((path.into(), year.parse().map_err(|_| BadLine(n + 1))?));
            }
            ["heading", heading, category] if !compared(heading).is_empty() => {
                let said = (heading.to_owned(), Some(category.to_owned()).filter(|c| !c.is_empty()));
                match keys.iter().position(|k| *k == compared(heading)) {
                    Some(at) => plan.headings[at] = said,
                    None => {
                        keys.push(compared(heading));
                        plan.headings.push(said);
                    }
                }
            }
            _ => return Err(BadLine(n + 1)),
        }
    }
    Ok(plan)
}

/// Why the folder for `pairs.tsv` may not be used. The words hold no path.
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// Not there, or no folder.
    Unusable,
    NotEmpty,
    /// Others of this Mac can read it.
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

/// Whether `pairs.tsv` may be written into `out`, with links followed and before anything is
/// written: an existing folder that is empty, that nobody else can use, with no `.git` in it or above
/// it, and in none of [`SYNCED`] below `home`. Returns the folder with its links followed.
///
/// # Errors
/// The first reason that applies.
pub fn refuse_out(out: &Path, home: Option<&Path>) -> Result<PathBuf, Refused> {
    use std::os::unix::fs::PermissionsExt;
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
    if meta.permissions().mode() & 0o077 != 0 {
        return Err(Refused::Readable);
    }
    let mut entries = std::fs::read_dir(&real).map_err(|_| Refused::Unusable)?;
    if entries.next().is_some() {
        return Err(Refused::NotEmpty);
    }
    Ok(real)
}

/// Days since 1970 of a date: for how far apart two days are.
fn day_number(d: &Date) -> i64 {
    let year = i64::from(d.year) - i64::from(d.month <= 2);
    let era = year.div_euclid(400);
    let yoe = year - era * 400;
    let month = i64::from(d.month);
    let doy = (153 * (month + if month > 2 { -3 } else { 9 }) + 2) / 5 + i64::from(d.day) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The rule that joined a row to its payments. A label knows it; a row whose heading has no answer
/// has no label, and then it is read from the row: several times, a day within 5 days of a payment, or
/// the name alone. The count of the ones that have a label is therefore the rule's own.
pub fn rule_of(row: &PastRow, labelled: Option<How>, charge_days: &[Date]) -> How {
    if let Some(how) = labelled {
        return how;
    }
    if row.times > 1 {
        return How::Times;
    }
    let near = row.day.is_some_and(|day| charge_days.iter().any(|c| (day_number(c) - day_number(&day)).abs() <= NEAR));
    if near { How::DayAndName } else { How::NameAlone }
}

/// `part` of `whole` in whole per cent, rounded down; none of nothing is 0.
pub fn percent(part: u128, whole: u128) -> u32 {
    (part * 100).checked_div(whole).map_or(0, |p| u32::try_from(p).unwrap_or(u32::MAX))
}

/// What a workbook of the books file turned out to be.
pub enum Opened {
    /// The file cannot be read at all.
    Unreadable,
    /// The same file as an earlier line.
    Repeated,
    Book(Result<Arc<Book>, BookError>),
}

/// The payments of the year that ask what they were for, and how many are at a shop that a workbook
/// of an earlier year has a label for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Reach {
    pub asked: u32,
    pub reached: u32,
    pub asked_cents: u128,
    pub reached_cents: u128,
}

impl Reach {
    pub fn add(&mut self, reached: bool, cents: u128) {
        self.asked += 1;
        self.asked_cents += cents;
        if reached {
            self.reached += 1;
            self.reached_cents += cents;
        }
    }
}

/// Everything the screen counts.
pub struct Run<'a> {
    pub opened: &'a [Opened],
    /// The rows of the workbooks in use, as `Books::past_rows` gives them.
    pub rows: &'a [(RowId, i32, PastRow, Joined)],
    pub labels: &'a Labels,
    /// The day of a payment.
    pub charge_days: &'a dyn Fn(&TransactionId) -> Option<Date>,
    pub reach: Reach,
}

impl Run<'_> {
    /// The counts, one to a line, in a fixed order. A row that has a label made from its text alone
    /// (`rows-key`) is not counted again as open or unmatched.
    pub fn report(&self) -> String {
        let mut c: BTreeMap<&'static str, u64> = BTreeMap::new();
        let mut add = |name: &'static str| *c.entry(name).or_default() += 1;
        for opened in self.opened {
            add("workbooks");
            match opened {
                Opened::Unreadable => add("workbooks-unreadable"),
                Opened::Repeated => add("workbooks-repeated"),
                Opened::Book(Err(why)) => add(match why {
                    BookError::Old => "workbooks-old",
                    BookError::Damaged => "workbooks-damaged",
                    BookError::TooLarge => "workbooks-too-large",
                    BookError::Resaved => "workbooks-resaved",
                }),
                Opened::Book(Ok(book)) => {
                    add(match book.outcome {
                        Outcome::Past => "workbooks-past",
                        Outcome::Blank => "workbooks-blank",
                        // The rest are no book: `read` gives them as errors.
                        _ => "workbooks-other",
                    });
                    for sheet in &book.sheets {
                        add(SHAPES[sheet.shape as usize]);
                        sheet.rows.iter().for_each(|r| add(SORTS[r.sort as usize]));
                        for total in &sheet.totals {
                            add(if total.says == total.adds { "totals-fit" } else { "totals-differ" });
                        }
                    }
                }
            }
        }
        self.join_counts(&mut add);
        for label in self.labels.all() {
            add("labels");
            add(LABELS[label.how as usize]);
        }
        let shops = self.labels.shops();
        (0..shops.len()).for_each(|_| add("shops"));
        shops.iter().filter(|s| s.business.len() > 1).for_each(|_| add("shops-mixed"));
        let r = &self.reach;
        let counted = ORDER.iter().map(|name| (*name, c.get(name).copied().unwrap_or(0)));
        let mut out: String = counted.map(|(name, n)| format!("{name} {n}\n")).collect();
        let tail = [
            ("payments-asked", u64::from(r.asked)),
            ("payments-reached", u64::from(r.reached)),
            ("reach-by-number", u64::from(percent(u128::from(r.reached), u128::from(r.asked)))),
            ("reach-by-money", u64::from(percent(r.reached_cents, r.asked_cents))),
        ];
        out.extend(tail.iter().map(|(name, n)| format!("{name} {n}\n")));
        out
    }

    fn join_counts(&self, add: &mut impl FnMut(&'static str)) {
        let by_charge: BTreeMap<&TransactionId, How> = self
            .labels
            .all()
            .iter()
            .filter_map(|l| match &l.id {
                LabelId::Charge(t) => Some((t, l.how)),
                LabelId::Row(_) => None,
            })
            .collect();
        // A row that is not joined but gives a label: by the key of its text, or by his word.
        let by_text: BTreeMap<&RowId, How> =
            self.labels.all().iter().filter_map(|l| if let LabelId::Row(id) = &l.id { Some((id, l.how)) } else { None }).collect();
        for (id, _, row, joined) in self.rows.iter().filter(|r| r.2.sort == Sort::Payment) {
            add(match joined {
                Joined::To(ids) => {
                    let days: Vec<Date> = ids.iter().filter_map(self.charge_days).collect();
                    ROWS[rule_of(row, ids.first().and_then(|t| by_charge.get(t)).copied(), &days) as usize]
                }
                _ if by_text.contains_key(id) => ROWS[by_text[id] as usize],
                Joined::Open { .. } => "rows-open",
                Joined::Carried => "rows-carried-over",
                Joined::Unmatched => "rows-unmatched",
            });
        }
    }
}

/// The lines of the report that come from the workbooks and the join, in the order they are told.
const ORDER: &[&str] = &[
    "workbooks",
    "workbooks-unreadable",
    "workbooks-repeated",
    "workbooks-past",
    "workbooks-blank",
    "workbooks-other",
    "workbooks-old",
    "workbooks-damaged",
    "workbooks-too-large",
    "workbooks-resaved",
    "sheets-columns",
    "sheets-lines",
    "sheets-no-totals",
    "sheets-summary",
    "sheets-no-amounts",
    "sheets-hidden",
    "rows-payment",
    "rows-several",
    "rows-empty",
    "rows-sum",
    "rows-shared",
    "rows-estimate",
    "rows-refund",
    "totals-fit",
    "totals-differ",
    "rows-joined-day-and-name",
    "rows-joined-name-alone",
    "rows-joined-times",
    "rows-key",
    "rows-word",
    "rows-open",
    "rows-carried-over",
    "rows-unmatched",
    "labels",
    "labels-day-and-name",
    "labels-name-alone",
    "labels-times",
    "labels-key",
    "labels-word",
    "shops",
    "shops-mixed",
];

/// The names of the lines, in the order the kinds are declared: a test holds each to its own line.
const SHAPES: [&str; 6] = ["sheets-columns", "sheets-lines", "sheets-no-totals", "sheets-summary", "sheets-no-amounts", "sheets-hidden"];
const SORTS: [&str; 7] =
    ["rows-payment", "rows-several", "rows-empty", "rows-sum", "rows-shared", "rows-estimate", "rows-refund"];
/// By `How`: day and name, name alone, times, key, word. A joined row is never `Key` or `Word`: those
/// are rows that were not joined and give a label from their text alone.
const ROWS: [&str; 5] = ["rows-joined-day-and-name", "rows-joined-name-alone", "rows-joined-times", "rows-key", "rows-word"];
const LABELS: [&str; 5] = ["labels-day-and-name", "labels-name-alone", "labels-times", "labels-key", "labels-word"];
const RULES: [&str; 5] = ["day-and-name", "name-alone", "times", "key", "word"];

/// Where in its paper a payment stands, as the person reading `pairs.tsv` finds it.
pub fn where_on_paper(spot: Option<Spot>) -> String {
    match spot {
        Some(Spot::Cell { row, .. }) => format!("row {row}"),
        Some(Spot::Page(region)) => format!("page {}", region.page),
        None => String::new(),
    }
}

/// A row of a workbook with the payment it was joined to, for a person to read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pair {
    pub rule: How,
    /// The year he gave the workbook.
    pub year: i32,
    pub sheet: u32,
    /// Column and row, each from 1.
    pub cell: (u32, u32),
    pub text: String,
    pub day: Option<Date>,
    pub amount: Money,
    pub times: u32,
    /// The text of the first payment; the days, amounts, papers and pages are of all of them.
    pub charge_text: String,
    pub charge_days: Vec<Date>,
    pub charge_amounts: Vec<Money>,
    pub paper: String,
    pub page: String,
}

/// How far the days of a row and of its payments lie apart; a row without a day is the furthest.
fn apart(p: &Pair) -> i64 {
    match p.day {
        Some(day) if !p.charge_days.is_empty() => p.charge_days.iter().map(|c| (day_number(c) - day_number(&day)).abs()).max().unwrap_or(0),
        _ => i64::MAX,
    }
}

fn column_letters(mut column: u32) -> String {
    let mut letters = Vec::new();
    while column > 0 {
        column -= 1;
        letters.push(b'A' + u8::try_from(column % 26).unwrap_or(0));
        column /= 26;
    }
    letters.iter().rev().map(|&b| char::from(b)).collect()
}

fn day_text(d: &Date) -> String {
    format!("{:04}-{:02}-{:02}", d.year, d.month, d.day)
}

/// A text cannot move a column, start a line, or be a formula when the file is opened in a
/// spreadsheet program: a `'` stands before a leading `=`, `+`, `-` or `@`.
fn plain(text: &str) -> String {
    let flat: String = text.chars().map(|c| if matches!(c, '\t' | '\r' | '\n') { ' ' } else { c }).collect();
    if flat.starts_with(['=', '+', '-', '@']) { format!("'{flat}") } else { flat }
}

/// A label that no join stands behind: a row whose text has a shop's key, or whose name agrees with
/// one shop's payments, with the first text of that shop's payments, so that a person can see whether
/// the two are one shop.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labelled {
    pub rule: How,
    pub year: i32,
    pub sheet: u32,
    /// Column and row, each from 1.
    pub cell: (u32, u32),
    pub text: String,
    pub shop: String,
}

/// `pairs.tsv`: a line for each joined row, the doubtful first: name alone, then the days furthest
/// apart, then by shop. At its end a line for each label by key or word: its rule, sheet, cell and
/// text, and the shop's first text where the payment would stand.
pub fn pairs_tsv(mut pairs: Vec<Pair>, mut labelled: Vec<Labelled>) -> String {
    pairs.sort_by(|a, b| {
        let key = |p: &Pair| (p.rule != How::NameAlone, std::cmp::Reverse(apart(p)), p.text.clone(), p.day, p.amount.cents(), p.sheet, p.cell);
        key(a).cmp(&key(b))
    });
    let mut out = String::from("rule\tyear\tsheet\tcell\ttext\tday\tamount\ttimes\tpayment\tpayment-day\tpayment-amount\tpaper\tpage\n");
    for p in &pairs {
        let days: Vec<String> = p.charge_days.iter().map(day_text).collect();
        let amounts: Vec<String> = p.charge_amounts.iter().map(ToString::to_string).collect();
        let fields = [
            RULES[p.rule as usize].to_owned(),
            p.year.to_string(),
            p.sheet.to_string(),
            format!("{}{}", column_letters(p.cell.0), p.cell.1),
            plain(&p.text),
            p.day.as_ref().map(day_text).unwrap_or_default(),
            p.amount.to_string(),
            p.times.to_string(),
            plain(&p.charge_text),
            days.join(";"),
            amounts.join(";"),
            plain(&p.paper),
            plain(&p.page),
        ];
        out += &fields.join("\t");
        out.push('\n');
    }
    labelled.sort_by(|a, b| (a.rule as usize, &a.text, a.sheet, a.cell).cmp(&(b.rule as usize, &b.text, b.sheet, b.cell)));
    for l in &labelled {
        let (rule, year, sheet, cell, text, shop) = (RULES[l.rule as usize], l.year.to_string(), l.sheet.to_string(), format!("{}{}", column_letters(l.cell.0), l.cell.1), plain(&l.text), plain(&l.shop));
        out += &format!("{rule}\t{year}\t{sheet}\t{cell}\t{text}\t\t\t\t{shop}\t\t\t\t\n");
    }
    out
}
