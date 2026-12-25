//! `harvest-cli suggest-check <file.tsv> --log <file.jsonl>` replays past charges year by year and prints how
//! good the percentages, the automatic filing and the tax categories would have been: totals only. No
//! description, id, path, amount or category reaches the output or the log.
//!
//! The file has no header and tab-separated columns: id, date (`2025-03-04`), amount, `business` or
//! `personal`, description, and the tax category of a business charge. The last may be blank or left out;
//! further columns are ignored.
//!
//! One file is one account. The command cannot tell accounts apart: with two in a file, shops of
//! the same name would share their answers.
//!
//! The file must leave out what the app will leave out too: checks, transfers, refunds, money coming in and
//! split charges. The command cannot tell them from other charges, and would count them.
//!
//! Each year is replayed with every label of the earlier years learned, also of charges that were filed without
//! asking him or filed wrongly. So the figures are those of a business whose books are completed every year.
//! The app learns from a charge it filed itself only once he has corrected it or said to keep it, so its own figures
//! can be better or worse than these.
use harvest_core::{
    money::Money,
    suggest::{merchant_key, Categories, FilingRule, Given, Past, PastCategory, Side, Source, Suggester, LEAST_CATEGORY_HISTORY, LEAST_HISTORY},
};
use std::{
    collections::{BTreeMap, HashSet},
    ffi::OsString,
    fs::File,
    io::{self, Write},
    panic::{catch_unwind, AssertUnwindSafe},
    path::Path,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const USAGE: &str = "usage: harvest-cli suggest-check <file.tsv of one account> --log <file.jsonl>";

/// Why a run fails. It names nothing from the file.
#[derive(Debug, PartialEq)]
enum Failure {
    Log,
    File,
    /// With the number of lines skipped.
    NoLine(usize),
    Internal,
}

impl Failure {
    fn code(&self) -> &'static str {
        match self {
            Failure::Log => "log-unwritable",
            Failure::File => "file-unreadable",
            Failure::NoLine(_) => "no-readable-line",
            Failure::Internal => "internal",
        }
    }
    fn message(&self) -> String {
        match self {
            Failure::Log => "the log cannot be written, or it exists already".to_owned(),
            Failure::File => "the file cannot be read".to_owned(),
            Failure::NoLine(skipped) => format!("no line can be read, skipped lines {skipped}"),
            Failure::Internal => "the check failed inside".to_owned(),
        }
    }
}

/// The report, or what to say instead.
pub fn run(args: &[OsString]) -> Result<String, String> {
    let [file, flag, log] = args else { return Err(USAGE.to_owned()) };
    if flag != "--log" {
        return Err(USAGE.to_owned());
    }
    check_file(Path::new(file), Path::new(log)).map_err(|failure| failure.message())
}

fn check_file(file: &Path, log: &Path) -> Result<String, Failure> {
    // Only a new file: a slip in the arguments must not empty the file with the charges.
    let mut log = Log::new(File::options().write(true).create_new(true).open(log).map_err(|_| Failure::Log)?);
    let began = Instant::now();
    let input = contents(file).ok();
    let loaded = began.elapsed();
    let rule = FilingRule::proposed();
    logged(&mut log, (input.as_deref(), loaded), &rule, |log, input| check(log, input, &rule))
}

fn contents(path: &Path) -> io::Result<Vec<u8>> {
    // A pipe or a device would never finish being read.
    if !std::fs::metadata(path)?.is_file() {
        return Err(io::ErrorKind::Unsupported.into());
    }
    std::fs::read(path)
}

/// Runs `work` between `run_start` and `run_end`, whatever becomes of it. `input`: what the file
/// holds, `None` when it cannot be read, and the time it took to load.
fn logged<W: Write>(
    log: &mut Log<W>, (input, loaded): (Option<&[u8]>, Duration), rule: &FilingRule,
    work: impl FnOnce(&mut Log<W>, &[u8]) -> Result<String, Failure>,
) -> Result<String, Failure> {
    log.event("run_start", &settings(input, loaded, rule))?;
    let result = match input {
        Some(input) => catch_unwind(AssertUnwindSafe(|| work(log, input))).unwrap_or(Err(Failure::Internal)),
        None => Err(Failure::File),
    };
    let outcome = match &result {
        Ok(_) => "ok",
        Err(failure) => {
            log.event("error", &format!(r#","lvl":"error","reason":"{}""#, failure.code()))?;
            "failed"
        }
    };
    let seconds = log.began.elapsed().as_secs_f64();
    log.event("run_end", &format!(r#","outcome":"{outcome}","s":{seconds:.6}"#))?;
    result
}

fn settings(input: Option<&[u8]>, loaded: Duration, rule: &FilingRule) -> String {
    let or_null = |number: Option<String>| number.unwrap_or_else(|| "null".to_owned());
    let FilingRule { business, personal, min_answers, min_own, floor, max_below } = rule;
    format!(
        r#","version":"{}","filing":{{"business":{},"personal":{},"min_answers":{min_answers},"min_own":{min_own},"floor":{floor},"max_below":{max_below}}},"least_history":{LEAST_HISTORY},"bytes":{},"lines":{},"load_s":{:.6}"#,
        env!("CARGO_PKG_VERSION"),
        or_null(business.map(|cutoff| cutoff.to_string())),
        or_null(personal.map(|cutoff| cutoff.to_string())),
        or_null(input.map(|input| input.len().to_string())),
        or_null(input.map(|input| lines(input).count().to_string())),
        loaded.as_secs_f64(),
    )
}

/// The whole check on what the file holds.
fn check<W: Write>(log: &mut Log<W>, input: &[u8], rule: &FilingRule) -> Result<String, Failure> {
    let (Input { charges, skipped }, _) = log.stage("read", None, lines(input).count(), || {
        let input = read(input);
        let charges = input.charges.len();
        (input, charges, String::new())
    })?;
    if !skipped.is_empty() {
        let reasons: String = skipped.iter().map(|(reason, lines)| format!(r#","{reason}":{lines}"#)).collect();
        log.event("branch", &format!(r#","took":"lines-skipped"{reasons}"#))?;
    }
    let skipped = skipped.values().sum();
    if charges.is_empty() {
        return Err(Failure::NoLine(skipped));
    }
    let mut report = format!("charges {}\nskipped lines {skipped}\n", charges.len());
    let mut answered = Answered::default();
    // Without a category in the whole file there is nothing to say about them.
    let categories = charges.iter().any(|charge| charge.category.is_some());
    let (mut start, mut years) = (0, 0);
    for year in charges.chunk_by(|a, b| a.year() == b.year()) {
        let earlier = &charges[..start];
        start += year.len();
        if !earlier.is_empty() {
            let (text, scored) = check_year(log, earlier, year, rule, &mut answered)?;
            report += &text;
            years += usize::from(scored);
            if categories {
                report += &check_categories(log, earlier, year, rule, &mut answered.categories)?;
            }
        }
    }
    Ok(report + &format!("years scored {years}\n"))
}

/// The ids of the charges he answered in the years replayed so far, for each version of the replay, and of those
/// whose category was scored.
#[derive(Default)]
struct Answered<'a> {
    left: HashSet<&'a str>,
    corrected: HashSet<&'a str>,
    categories: HashSet<&'a str>,
}

/// Business or personal: learns from the `earlier` charges, then scores and replays those of one year. Returns
/// what to print, and whether the year was scored.
fn check_year<'a, W: Write>(
    log: &mut Log<W>, earlier: &[Charge], year: &[Charge<'a>], rule: &FilingRule, answered: &mut Answered<'a>,
) -> Result<(String, bool), Failure> {
    let name = year[0].year();
    let (suggester, seconds) = log.stage("learn", Some(name), earlier.len(), || {
        let suggester = Suggester::learn(earlier.iter().map(|charge| charge.past(Source::Workbook)));
        let used = if suggester.is_some() { earlier.len() } else { 0 };
        (suggester, used, String::new())
    })?;
    let business = earlier.iter().filter(|charge| charge.business).count();
    let Some(suggester) = suggester else {
        let personal = earlier.len() - business;
        log.event("branch", &format!(r#","took":"year-skipped","year":{name},"business":{business},"personal":{personal},"needed":{LEAST_HISTORY}"#))?;
        return Ok((format!("year {name} skipped too-little-history business {business} personal {personal} needed {LEAST_HISTORY}\n"), false));
    };
    let average = business as f64 / earlier.len() as f64;
    let ([all, one_way], _) = log.stage("score", Some(name), year.len(), || {
        let scores = score(&suggester, year, average);
        let figures = format!(r#","all":{},"without_both_ways":{}"#, scores[0].json(), scores[1].json());
        (scores, year.len(), figures)
    })?;
    let ([left, corrected], _) = log.stage("replay", Some(name), year.len(), || {
        let filed = [replay(earlier, year, rule, false, &mut answered.left), replay(earlier, year, rule, true, &mut answered.corrected)];
        let figures = format!(r#","mistakes_left":{},"mistakes_corrected":{}"#, filed[0].json(), filed[1].json());
        (filed, year.len(), figures)
    })?;
    let text = [
        format!("year {name}\nlearned from {} charges\nseconds to learn {seconds:.6}\n", earlier.len()),
        all.text("all"),
        one_way.text("without-both-ways"),
        left.text("mistakes-left"),
        corrected.text("mistakes-corrected"),
    ]
    .concat();
    Ok((text, true))
}

/// The tax category: learns from the `earlier` charges, then scores those of one year. Returns what to print.
fn check_categories<'a, W: Write>(
    log: &mut Log<W>, earlier: &[Charge<'a>], year: &[Charge<'a>], rule: &FilingRule, answered: &mut HashSet<&'a str>,
) -> Result<String, Failure> {
    let name = year[0].year();
    let learned = earlier.iter().filter(|charge| charge.category.is_some()).count();
    let (score, _) = log.stage("categories", Some(name), year.len(), || {
        let score = score_categories(earlier, year, rule, answered);
        let (rows, figures) = score.as_ref().map_or((0, String::new()), |score| (score.all.rows, score.json()));
        (score, rows, format!(r#","learned_from":{learned}{figures}"#))
    })?;
    let Some(score) = score else {
        log.event("branch", &format!(r#","took":"categories-skipped","year":{name},"charges":{learned},"needed":{LEAST_CATEGORY_HISTORY}"#))?;
        return Ok(format!("categories skipped too-little-history charges {learned} needed {LEAST_CATEGORY_HISTORY}\n"));
    };
    Ok(format!("categories learned from {learned} charges\n") + &score.text())
}

struct Charge<'a> {
    id: &'a str,
    /// `2025-03-04`, so that the order of the texts is the order of the days.
    day: &'a str,
    business: bool,
    text: &'a str,
    /// Of a business charge, when the file gives one.
    category: Option<&'a str>,
}

impl<'a> Charge<'a> {
    fn year(&self) -> &'a str { &self.day[..4] }
    /// The file names no merchant, so it is read out of the description.
    fn merchant(&self) -> Option<String> { merchant_key(self.text) }
    fn past(&self, source: Source) -> Past {
        Past { id: self.id.to_owned(), merchant: self.merchant(), business: self.business, source }
    }
}

struct Input<'a> {
    /// By date; those of one day in the order of the file.
    charges: Vec<Charge<'a>>,
    /// Lines that cannot be read, by the reason.
    skipped: BTreeMap<&'static str, usize>,
}

fn read(input: &[u8]) -> Input<'_> {
    let (mut charges, mut skipped, mut seen) = (Vec::new(), BTreeMap::new(), HashSet::new());
    for line in lines(input) {
        match charge(line, &mut seen) {
            Ok(charge) => charges.push(charge),
            Err(reason) => *skipped.entry(reason).or_default() += 1,
        }
    }
    charges.sort_by_key(|charge| charge.day);
    Input { charges, skipped }
}

/// The lines without their ends; the last one may have none. A byte order mark before the first is left out.
fn lines(input: &[u8]) -> impl Iterator<Item = &[u8]> {
    input.strip_prefix(b"\xef\xbb\xbf").unwrap_or(input).split_inclusive(|byte| *byte == b'\n').map(|line| {
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        line.strip_suffix(b"\r").unwrap_or(line)
    })
}

/// The charge of one line, or why there is none. `seen`: the ids of the lines before, skipped ones too.
fn charge<'a>(line: &'a [u8], seen: &mut HashSet<&'a [u8]>) -> Result<Charge<'a>, &'static str> {
    // A second charge with the same id would silently take the place of the first.
    let repeated = !seen.insert(line.split(|byte| *byte == b'\t').next().unwrap_or(line));
    let line = std::str::from_utf8(line).map_err(|_| "not-utf-8")?;
    // Lines that end in CR alone: what follows would be taken for further columns, and ignored.
    if line.contains('\r') {
        return Err("columns");
    }
    let columns: Vec<&str> = line.split('\t').collect();
    let [id, day, amount, label, text, ..] = columns[..] else { return Err("columns") };
    if repeated {
        return Err("repeated-id");
    }
    if !is_day(day) {
        return Err("date");
    }
    amount.parse::<Money>().map_err(|_| "amount")?;
    let business = match label {
        "business" => true,
        "personal" => false,
        _ => return Err("label"),
    };
    let category = columns.get(5).copied().filter(|category| business && !category.trim().is_empty());
    Ok(Charge { id, day, business, text, category })
}

/// Whether this is a day of the calendar, written `2025-03-04`, in the years 1900 to 2999, as `harvest-core` reads dates.
fn is_day(text: &str) -> bool {
    let number = |part: &str, digits| (part.len() == digits && part.bytes().all(|b| b.is_ascii_digit())).then(|| part.parse::<u32>().ok())?;
    let parts: Vec<&str> = text.split('-').collect();
    let [year, month, day] = parts[..] else { return false };
    let (Some(year), Some(month), Some(day)) = (number(year, 4), number(month, 2), number(day, 2)) else { return false };
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let last = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + u32::from(leap),
        _ => return false,
    };
    (1900..=2999).contains(&year) && (1..=last).contains(&day)
}

/// The names of the bands of the chance of business, and where each but the first starts.
const BANDS: [&str; 6] = ["0-10", "10-30", "30-50", "50-70", "70-90", "90-100"];
const STARTS: [f64; 5] = [0.1, 0.3, 0.5, 0.7, 0.9];

/// How good the chances of some charges were. `None`: there was no charge.
struct Score {
    rows: usize,
    /// The mean squared error, and the same for always giving the average of the earlier years.
    error: Option<f64>,
    average_error: Option<f64>,
    right: usize,
    accuracy: Option<f64>,
    /// The average chance of business, and the share that was business.
    chance: Option<f64>,
    share: Option<f64>,
    bands: [Band; 6],
}

struct Band {
    rows: usize,
    chance: Option<f64>,
    share: Option<f64>,
}

/// All charges of the year, then those of merchants not answered both ways in the earlier years. Nothing is
/// learned in between.
fn score(suggester: &Suggester, year: &[Charge], average: f64) -> [Score; 2] {
    let (mut all, mut one_way) = (Vec::new(), Vec::new());
    for charge in year {
        let suggestion = suggester.suggest(charge.merchant().as_deref());
        let row = (suggestion.business, charge.business);
        all.push(row);
        if !suggestion.answered_both_ways() {
            one_way.push(row);
        }
    }
    [Score::of(&all, average), Score::of(&one_way, average)]
}

impl Score {
    /// `rows`: the chance of business shown, and whether the charge was business.
    fn of(rows: &[(f64, bool)], average: f64) -> Score {
        let right = rows.iter().filter(|(chance, business)| (*chance >= 0.5) == *business).count();
        Score {
            rows: rows.len(),
            error: mean(rows, |chance, was| (chance - was).powi(2)),
            average_error: mean(rows, |_, was| (average - was).powi(2)),
            right,
            accuracy: (!rows.is_empty()).then(|| right as f64 / rows.len() as f64),
            chance: mean(rows, |chance, _| chance),
            share: mean(rows, |_, was| was),
            bands: bands(rows),
        }
    }
    fn text(&self, part: &str) -> String {
        let show = |number| shown(number, "none");
        let mut text = format!(
            "{part} rows {}\n{part} mean-squared-error {}\n{part} error-of-the-average {}\n{part} accuracy {} correct {}\n{part} average-chance {}\n{part} business-share {}\n",
            self.rows, show(self.error), show(self.average_error), show(self.accuracy), self.right, show(self.chance), show(self.share),
        );
        for (name, band) in BANDS.iter().zip(&self.bands) {
            text += &format!("{part} band {name} rows {} average-chance {} business-share {}\n", band.rows, show(band.chance), show(band.share));
        }
        text
    }
    fn json(&self) -> String {
        let show = |number| shown(number, "null");
        let bands: Vec<String> = BANDS.iter().zip(&self.bands).map(|(name, band)| {
            format!(r#"{{"band":"{name}","rows":{},"average_chance":{},"business_share":{}}}"#, band.rows, show(band.chance), show(band.share))
        }).collect();
        format!(
            r#"{{"rows":{},"mean_squared_error":{},"error_of_the_average":{},"accuracy":{},"correct":{},"average_chance":{},"business_share":{},"bands":[{}]}}"#,
            self.rows, show(self.error), show(self.average_error), show(self.accuracy), self.right, show(self.chance), show(self.share), bands.join(","),
        )
    }
}

/// `rows`: the chance shown, and whether it came true.
fn bands(rows: &[(f64, bool)]) -> [Band; 6] {
    std::array::from_fn(|i| {
        let band: Vec<_> = rows.iter().copied().filter(|(chance, _)| STARTS.iter().filter(|start| chance >= *start).count() == i).collect();
        Band { rows: band.len(), chance: mean(&band, |chance, _| chance), share: mean(&band, |_, was| was) }
    })
}

/// The mean of `value`, which gets the chance, and 1 where it came true or 0.
fn mean(rows: &[(f64, bool)], value: impl Fn(f64, f64) -> f64) -> Option<f64> {
    let sum: f64 = rows.iter().map(|&(chance, business)| value(chance, f64::from(u8::from(business)))).sum();
    (!rows.is_empty()).then(|| sum / rows.len() as f64)
}

fn shown(number: Option<f64>, none: &str) -> String {
    number.map_or_else(|| none.to_owned(), |number| format!("{number:.6}"))
}

/// Charges filed without asking him, or that would be, and how many of them wrongly.
#[derive(Default)]
struct Count {
    filed: usize,
    wrong: usize,
}

#[derive(Default)]
struct Filed {
    business: Count,
    personal: Count,
}

/// `answered`: the ids of the charges he answered himself. All other labels are as from a workbook.
fn source(charge: &Charge, answered: &HashSet<&str>) -> Source {
    if answered.contains(charge.id) { Source::Own } else { Source::Workbook }
}

/// One year in date order: what the rule files is filed, all else he answers. `answered` holds the ids he
/// answered in the years before, and gets those of this year. `corrected`: he answers a wrong filing at once.
fn replay<'a>(earlier: &[Charge], year: &[Charge<'a>], rule: &FilingRule, corrected: bool, answered: &mut HashSet<&'a str>) -> Filed {
    let past = earlier.iter().map(|charge| charge.past(source(charge, answered)));
    let mut suggester = Suggester::learn(past).expect("the same charges were enough for the score");
    let mut filed = Filed::default();
    for charge in year {
        let merchant = charge.merchant();
        if let Some(side) = suggester.suggest(merchant.as_deref()).file_as(rule) {
            let wrong = (side == Side::Business) != charge.business;
            let count = match side {
                Side::Business => &mut filed.business,
                Side::Personal => &mut filed.personal,
            };
            count.filed += 1;
            count.wrong += usize::from(wrong);
            if !(wrong && corrected) {
                continue;
            }
        }
        suggester.answer(charge.id, merchant.as_deref(), charge.business, Given::Own);
        answered.insert(charge.id);
    }
    filed
}

impl Filed {
    fn text(&self, version: &str) -> String {
        let line = |side, count: &Count| format!("replay {version} {side} filed {} wrong {}\n", count.filed, count.wrong);
        line("business", &self.business) + &line("personal", &self.personal)
    }
    fn json(&self) -> String {
        let side = |count: &Count| format!(r#"{{"filed":{},"wrong":{}}}"#, count.filed, count.wrong);
        format!(r#"{{"business":{},"personal":{}}}"#, side(&self.business), side(&self.personal))
    }
}

/// How good the suggested categories of some business charges were.
struct CategoryScore {
    all: Hits,
    /// At merchants with an answer before, in the earlier years or this one.
    seen: Hits,
    /// Of the charges that got a suggestion: its chance is never below 50%.
    bands: [Band; 6],
    /// The suggestions that were enough to file by.
    enough: Count,
}

/// How often the suggested category was the right one, and the most common one of the earlier years.
#[derive(Default)]
struct Hits {
    rows: usize,
    likeliest: usize,
    most_common: usize,
}

/// One year in date order. Once a charge is scored, its category is his own answer; `answered` holds the ids of
/// those of the years before, and gets those of this year. `None`: too few categories in the earlier years.
fn score_categories<'a>(earlier: &[Charge<'a>], year: &[Charge<'a>], rule: &FilingRule, answered: &mut HashSet<&'a str>) -> Option<CategoryScore> {
    let past = earlier.iter().filter_map(|charge| {
        Some(PastCategory { id: charge.id.to_owned(), merchant: charge.merchant(), category: charge.category?, source: source(charge, answered) })
    });
    // The file has no list of his categories. One that is new this year stays unknown until it is an answer.
    let mut categories = Categories::learn(&[], past)?;
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    let mut merchants = HashSet::new();
    for charge in earlier {
        let Some(category) = charge.category else { continue };
        *counts.entry(category).or_default() += 1;
        merchants.extend(charge.merchant());
    }
    // Of two as common, the first by name: `max_by_key` takes the last.
    let most_common = counts.iter().rev().max_by_key(|(_, count)| **count).map(|(category, _)| *category);

    let (mut all, mut seen, mut enough) = (Hits::default(), Hits::default(), Count::default());
    let mut shown = Vec::new();
    for charge in year {
        let Some(category) = charge.category else { continue };
        let merchant = charge.merchant();
        let suggestion = categories.suggest(merchant.as_deref());
        let right = suggestion.as_ref().is_some_and(|suggestion| suggestion.category == category);
        let common = most_common == Some(category);
        all.count(right, common);
        if merchant.as_ref().is_some_and(|merchant| merchants.contains(merchant)) {
            seen.count(right, common);
        }
        if let Some(suggestion) = suggestion {
            shown.push((suggestion.chance, right));
            if suggestion.enough(rule) {
                enough.filed += 1;
                enough.wrong += usize::from(!right);
            }
        }
        categories.answer(charge.id, merchant.as_deref(), category, Given::Own);
        answered.insert(charge.id);
        merchants.extend(merchant);
    }
    Some(CategoryScore { all, seen, bands: bands(&shown), enough })
}

impl Hits {
    fn count(&mut self, likeliest: bool, most_common: bool) {
        self.rows += 1;
        self.likeliest += usize::from(likeliest);
        self.most_common += usize::from(most_common);
    }
    fn text(&self, part: &str) -> String {
        let Hits { rows, likeliest, most_common } = *self;
        let share = |right: usize| shown((rows > 0).then(|| right as f64 / rows as f64), "none");
        format!("categories {part} rows {rows} likeliest-right {likeliest} share {} most-common-right {most_common} share {}\n", share(likeliest), share(most_common))
    }
    fn json(&self) -> String {
        format!(r#"{{"rows":{},"likeliest_right":{},"most_common_right":{}}}"#, self.rows, self.likeliest, self.most_common)
    }
}

impl CategoryScore {
    /// The bands from 50% on, with their names.
    fn upper_bands(&self) -> impl Iterator<Item = (&str, &Band)> { BANDS.into_iter().zip(&self.bands).skip(3) }
    fn text(&self) -> String {
        let show = |number| shown(number, "none");
        let mut text = self.all.text("all") + &self.seen.text("already-seen");
        for (name, band) in self.upper_bands() {
            text += &format!("categories band {name} rows {} average-chance {} share-right {}\n", band.rows, show(band.chance), show(band.share));
        }
        text + &format!("categories enough passed {} wrong {}\n", self.enough.filed, self.enough.wrong)
    }
    fn json(&self) -> String {
        let show = |number| shown(number, "null");
        let bands: Vec<String> = self.upper_bands().map(|(name, band)| {
            format!(r#"{{"band":"{name}","rows":{},"average_chance":{},"share_right":{}}}"#, band.rows, show(band.chance), show(band.share))
        }).collect();
        format!(
            r#","all":{},"already_seen":{},"bands":[{}],"enough":{{"passed":{},"wrong":{}}}"#,
            self.all.json(), self.seen.json(), bands.join(","), self.enough.filed, self.enough.wrong,
        )
    }
}

/// The event log: one JSON line per event, on disk as soon as it is written.
struct Log<W: Write> {
    out: W,
    run: String,
    began: Instant,
}

impl<W: Write> Log<W> {
    fn new(out: W) -> Log<W> {
        Log { out, run: format!("{}-{}", utc(now()), std::process::id()), began: Instant::now() }
    }
    /// `fields`: JSON fields, each with a comma before it. They hold fixed words and numbers only.
    fn event(&mut self, name: &str, fields: &str) -> Result<(), Failure> {
        let line = format!("{{\"t\":\"{}\",\"run\":\"{}\",\"ev\":\"{name}\"{fields}}}\n", utc(now()), self.run);
        self.out.write_all(line.as_bytes()).and_then(|()| self.out.flush()).map_err(|_| Failure::Log)
    }
    /// Runs and times one stage. `work` gives its result, the number of charges that come out, and the
    /// fields of its figures. Returns the result and the seconds.
    fn stage<T>(&mut self, name: &str, year: Option<&str>, charges: usize, work: impl FnOnce() -> (T, usize, String)) -> Result<(T, f64), Failure> {
        let stage = format!(r#","stage":"{name}"{}"#, year.map(|year| format!(r#","year":{year}"#)).unwrap_or_default());
        self.event("stage_start", &stage)?;
        let began = Instant::now();
        let (result, out, figures) = work();
        let seconds = began.elapsed().as_secs_f64();
        self.event("stage_end", &format!(r#"{stage},"s":{seconds:.6},"in":{charges},"out":{out}{figures}"#))?;
        Ok((result, seconds))
    }
}

/// Since 1970, by the clock of the system.
fn now() -> Duration { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default() }

/// `2025-03-04T05:06:07.089Z`
fn utc(since_1970: Duration) -> String {
    let seconds = since_1970.as_secs();
    // The calendar of `harvest-core`, which keeps it to itself: years start in March, so a leap day comes last.
    let days = seconds / 86_400 + 719_468;
    let (era, of_era) = (days / 146_097, days % 146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * of_year + 2) / 153;
    let (day, month) = (of_year - (153 * shifted + 2) / 5 + 1, if shifted < 10 { shifted + 3 } else { shifted - 9 });
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    let (hour, minute, second) = (seconds / 3_600 % 24, seconds / 60 % 60, seconds % 60);
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}.{:03}Z", since_1970.subsec_millis())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, io::BufWriter, rc::Rc};

    /// What has come through to the disk, as it were.
    #[derive(Clone, Default)]
    struct Disk(Rc<RefCell<Vec<u8>>>);
    impl Write for Disk {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.borrow_mut().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> { Ok(()) }
    }
    impl Disk {
        fn text(&self) -> String { String::from_utf8(self.0.borrow().clone()).unwrap() }
    }

    /// Takes so many bytes, then fails like a disk that is full.
    struct Full(usize);
    impl Write for Full {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0 = self.0.checked_sub(bytes.len()).ok_or(io::ErrorKind::StorageFull)?;
            Ok(bytes.len())
        }
        fn flush(&mut self) -> io::Result<()> { Ok(()) }
    }

    #[test]
    fn score_by_hand() {
        let score = Score::of(&[(0.75, true), (0.25, true), (0.5, false), (0.0, false)], 0.25);
        // Errors 1/16, 9/16, 1/4 and 0; for the average 9/16, 9/16, 1/16 and 1/16.
        assert_eq!((score.rows, score.error, score.average_error), (4, Some(0.21875), Some(0.3125)));
        // A chance of exactly 1/2 is called business, so the third is wrong too.
        assert_eq!((score.right, score.accuracy), (2, Some(0.5)));
        assert_eq!((score.chance, score.share), (Some(0.375), Some(0.5)));
        // Three charges whose figures all differ, as printed and as logged.
        let score = Score::of(&[(0.75, true), (0.25, true), (0.5, false)], 0.25);
        let text = "x rows 3\nx mean-squared-error 0.291667\nx error-of-the-average 0.395833\nx accuracy 0.333333 correct 1\nx average-chance 0.500000\nx business-share 0.666667\nx band 0-10 rows 0 average-chance none business-share none\nx band 10-30 rows 1 average-chance 0.250000 business-share 1.000000\n";
        assert!(score.text("x").starts_with(text), "{}", score.text("x"));
        let json = r#"{"rows":3,"mean_squared_error":0.291667,"error_of_the_average":0.395833,"accuracy":0.333333,"correct":1,"average_chance":0.500000,"business_share":0.666667,"bands":[{"band":"0-10","rows":0,"average_chance":null,"business_share":null},{"band":"10-30","rows":1,"average_chance":0.250000,"business_share":1.000000},"#;
        assert!(score.json().starts_with(json), "{}", score.json());
    }
    #[test]
    fn a_band_holds_its_lower_end() {
        for (chance, band) in [
            (0.0, 0), (0.0999, 0), (0.1, 1), (0.2999, 1), (0.3, 2), (0.4999, 2), (0.5, 3), (0.6999, 3), (0.7, 4), (0.8999, 4), (0.9, 5), (1.0, 5),
        ] {
            let bands = Score::of(&[(chance, true)], 0.5).bands;
            for (i, found) in bands.iter().enumerate() {
                let want = if i == band { (1, Some(chance), Some(1.0)) } else { (0, None, None) };
                assert_eq!((found.rows, found.chance, found.share), want, "{chance}, band {i}");
            }
        }
    }
    #[test]
    fn a_line_ends_with_lf_or_crlf() {
        assert_eq!(lines(b"a\t1\r\nb\n\nc").collect::<Vec<_>>(), [&b"a\t1"[..], b"b", b"", b"c"]);
        assert_eq!(lines(b"a\n").count(), 1);
        assert_eq!(lines(b"").count(), 0);
    }
    /// The year of `replay_by_hand`: what is filed is not his answer, and a corrected mistake is. No printed
    /// figure tells these apart, as a shop files only when enough of his answers are carried already.
    #[test]
    fn each_version_carries_what_he_answered() {
        let mut input = String::new();
        for i in 0..25 {
            input += &format!("a{i}\t2024-01-01\t1.00\tbusiness\tMARLOW HARDWARE\nb{i}\t2024-01-01\t1.00\tpersonal\tCORNER BEAN CAFE\n");
        }
        for (i, business) in [true, true, true, true, false, false, false, true, false].into_iter().enumerate() {
            let (label, text) = (if business { "business" } else { "personal" }, if i < 4 { "MARLOW HARDWARE" } else { "CORNER BEAN CAFE" });
            input += &format!("{i}\t2025-01-01\t1.00\t{label}\t{text}\n");
        }
        let Input { charges, .. } = read(input.as_bytes());
        let mut answered = Answered::default();
        check_year(&mut Log::new(Disk::default()), &charges[..50], &charges[50..], &FilingRule::proposed(), &mut answered).unwrap();
        assert_eq!(answered.left, HashSet::from(["0", "1", "4", "5"]));
        assert_eq!(answered.corrected, HashSet::from(["0", "1", "4", "5", "7", "8"]));
    }
    #[test]
    fn times_are_utc() {
        for (millis, want) in [
            (0, "1970-01-01T00:00:00.000Z"), (951_782_399_999, "2000-02-28T23:59:59.999Z"), (951_782_400_000, "2000-02-29T00:00:00.000Z"),
            (1_709_210_096_789, "2024-02-29T12:34:56.789Z"), (1_709_251_200_000, "2024-03-01T00:00:00.000Z"), (1_767_225_599_000, "2025-12-31T23:59:59.000Z"),
        ] {
            assert_eq!(utc(Duration::from_millis(millis)), want);
        }
    }
    #[test]
    fn each_event_is_on_disk_at_once() {
        let disk = Disk::default();
        // Holds back everything until it is flushed.
        let mut log = Log::new(BufWriter::with_capacity(1 << 20, disk.clone()));
        log.event("branch", "").unwrap();
        assert_eq!(disk.text().lines().count(), 1);
        log.stage("read", None, 3, || {
            assert!(disk.text().lines().last().unwrap().ends_with(r#""ev":"stage_start","stage":"read"}"#));
            ((), 2, String::new())
        })
        .unwrap();
        assert_eq!(disk.text().lines().count(), 3);
        assert!(disk.text().ends_with("\"in\":3,\"out\":2}\n"));
    }
    #[test]
    fn seconds_are_measured() {
        let disk = Disk::default();
        let nap = Duration::from_millis(5);
        let mut stage = 0.0;
        logged(&mut Log::new(disk.clone()), (Some(b""), nap), &FilingRule::proposed(), |log, _| {
            stage = log.stage("read", None, 0, || {
                std::thread::sleep(nap);
                ((), 0, String::new())
            })?.1;
            Ok(String::new())
        })
        .unwrap();
        assert!(stage >= nap.as_secs_f64(), "{stage}");
        let logged: Vec<f64> = disk.text().split(r#""s":"#).skip(1).map(|rest| rest.split([',', '}']).next().unwrap().parse().unwrap()).collect();
        assert!(disk.text().lines().next().unwrap().ends_with(r#","load_s":0.005000}"#), "{}", disk.text());
        assert_eq!(logged.len(), 2);
        assert!(logged.iter().all(|seconds| *seconds >= nap.as_secs_f64()), "{logged:?}");
    }
    #[test]
    fn a_panic_still_ends_the_run() {
        let disk = Disk::default();
        let got = logged(&mut Log::new(disk.clone()), (Some(b"MARLOW"), Duration::ZERO), &FilingRule::proposed(), |_, _| panic!("MARLOW HARDWARE"));
        assert_eq!(got, Err(Failure::Internal));
        let text = disk.text();
        assert!(!text.contains("MARLOW"), "{text}");
        let events: Vec<&str> = text.lines().map(|line| line.split(r#""ev":""#).nth(1).unwrap().split('"').next().unwrap()).collect();
        assert_eq!(events, ["run_start", "error", "run_end"]);
        assert!(text.contains(r#""reason":"internal""#) && text.contains(r#""outcome":"failed""#), "{text}");
    }
    /// Wherever the log fails, the run does.
    #[test]
    fn a_log_that_fills_the_disk_is_an_error() {
        let mut input = String::new();
        for i in 0..60 {
            let (label, text) = if i % 2 == 0 { ("business", "MARLOW HARDWARE") } else { ("personal", "CORNER BEAN CAFE") };
            input += &format!("{i}\t{}-01-01\t1.00\t{label}\t{text}\n", if i < 50 { 2024 } else { 2025 });
        }
        let run = |log: &mut Log<_>| logged(log, (Some(input.as_bytes()), Duration::ZERO), &FilingRule::proposed(), |log, bytes| check(log, bytes, &FilingRule::proposed()));
        let mut whole = Log::new(Full(1 << 20));
        assert!(run(&mut whole).is_ok());
        let written = (1 << 20) - whole.out.0;
        for room in (0..written - 40).step_by(100) {
            assert_eq!(run(&mut Log::new(Full(room))), Err(Failure::Log), "{room} of {written}");
        }
    }
}
