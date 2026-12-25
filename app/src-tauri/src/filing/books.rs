//! What HARVEST asks the owner about his past workbooks (`docs/specs/W2-workbooks.md` sections 2, 6
//! and 7): which year each workbook is, what each heading means today, and what to do with
//! payments his workbooks list as costs on a card he called only personal. A workbook brings
//! labels, never amounts: no amount of a row and no path leaves here, and long numbers in a name
//! are cut as elsewhere.
use super::*;
use harvest_core::{
    cut::long_numbers,
    file::past::compared,
    model::{ids::{DocumentId, TransactionId}, CategoryKind, State},
    read::book::{Book, Outcome, Shape, Sort},
};
use std::collections::{BTreeMap, BTreeSet};

/// A sheet left out, and why: `no_totals`, `summary`, `no_amounts` or `hidden`.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NotUsed {
    #[serde(serialize_with = "cut_paper")]
    pub sheet: String,
    pub why: &'static str,
}

/// One workbook of a past year.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BookLine {
    pub document: String,
    #[serde(serialize_with = "cut_paper")]
    pub name: String,
    /// When it was added, in seconds.
    pub added: i64,
    /// His word, where he has given one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    /// Where he has not: the year the name says, else the one most of its days are in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposed: Option<i32>,
    /// Where the name and the days say different years: the days'.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dates_say: Option<i32>,
    /// Where `proposed` comes from: `name` or `dates`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposed_from: Option<&'static str>,
    pub rows: u32,
    pub not_used: Vec<NotUsed>,
    /// It is the workbook of its year that counts.
    pub in_use: bool,
    /// He said it is not a workbook of his.
    pub not_mine: bool,
}

/// What a heading is proposed to mean.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Proposal {
    Category { category: String },
    /// Another heading on this screen.
    As { r#as: String },
    New {
        #[serde(serialize_with = "cut_paper")]
        new: String,
    },
}

/// One heading of the workbooks in use that has a row and no answer yet.
/// What he said a heading means.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum HeadingSays {
    Category { category: String },
    /// No cost of the business.
    NoCost { no_cost: bool },
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HeadingLine {
    /// What `set_headings` sends back: the compared text, with long numbers cut.
    pub heading: String,
    #[serde(serialize_with = "cut_paper")]
    pub name: String,
    pub years: Vec<i32>,
    pub rows: u32,
    #[serde(serialize_with = "cut_paper")]
    pub shops: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposed: Option<Proposal>,
    /// His word, where he has given one. The unanswered come first, and are the only questions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub said: Option<HeadingSays>,
}

/// A year with payments his workbooks list as costs, on a card he said is only personal, which are
/// asked about before anything is stored: he has begun the year, or has looked at it. Without the
/// figures: `past` is read after every click, and the figures cost a preview. `past_year` has them.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Again {
    pub year: i32,
    pub count: u32,
}

/// The question of one year, with the figures it would change and what `say_again` must send back.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AgainYear {
    pub year: i32,
    pub charges: Vec<String>,
    pub changes: Vec<Change>,
    pub seen: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PastView {
    /// Workbooks still to be read.
    pub reading: u32,
    pub books: Vec<BookLine>,
    pub headings: Vec<HeadingLine>,
    pub again: Vec<Again>,
}

/// A workbook given a year that has more than one, and the rows it alone has.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OnlyIn {
    pub document: String,
    pub year: i32,
    pub rows: u32,
}

fn is_past(state: &State) -> bool {
    matches!(state, State::Refused { name, .. } if name == Outcome::Past.name())
}

/// His latest word about each document: a year, or `None` for "not a workbook of mine".
pub(super) fn said_of(books: &Books) -> BTreeMap<DocumentId, Option<i32>> {
    let mut best: BTreeMap<DocumentId, (u32, Option<i32>)> = BTreeMap::new();
    for word in &books.ledger().answers().past_books {
        let slot = best.entry(word.document.clone()).or_insert((0, None));
        if word.number >= slot.0 {
            *slot = (word.number, word.year);
        }
    }
    best.into_iter().map(|(d, (_, year))| (d, year)).collect()
}

/// The four digits 20xx in a name, if it has exactly one such number.
pub(super) fn year_in_name(name: &str) -> Option<i32> {
    let mut found = BTreeSet::new();
    let mut run = String::new();
    for c in name.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            run.push(c);
            continue;
        }
        if run.len() == 4 && run.starts_with("20") {
            found.extend(run.parse::<i32>().ok());
        }
        run.clear();
    }
    let mut years = found.into_iter();
    years.next().filter(|_| years.next().is_none())
}

/// The year more than half of the days are in.
fn year_of_days(days: &[i32]) -> Option<i32> {
    let mut by_year: BTreeMap<i32, usize> = BTreeMap::new();
    for year in days {
        *by_year.entry(*year).or_default() += 1;
    }
    by_year.into_iter().find(|(_, n)| n * 2 > days.len()).map(|(year, _)| year)
}

/// What a workbook is proposed to be the workbook of, and, where the name and the days differ, the
/// year the days say.
fn proposed_year(name: &str, days: &[i32]) -> (Option<i32>, Option<i32>, Option<&'static str>) {
    let by_days = year_of_days(days);
    match year_in_name(name) {
        Some(by_name) => (Some(by_name), by_days.filter(|d| *d != by_name), Some("name")),
        None => (by_days, None, by_days.map(|_| "dates")),
    }
}

/// The rows of the sheets in use.
fn rows_of(book: &Book) -> impl Iterator<Item = &harvest_core::read::book::PastRow> {
    book.sheets.iter().flat_map(|s| s.rows.iter())
}

fn book_line(row: &harvest_core::model::Queued, book: Option<&Book>, said: Option<Option<i32>>, in_use: bool) -> BookLine {
    let not_used = book.map_or_else(Vec::new, |b| {
        let why = |shape| match shape {
            Shape::NoTotals => Some("no_totals"),
            Shape::Summary => Some("summary"),
            Shape::NoAmounts => Some("no_amounts"),
            Shape::Hidden => Some("hidden"),
            Shape::Columns | Shape::Lines => None,
        };
        b.sheets.iter().filter_map(|s| Some(NotUsed { sheet: s.name.clone(), why: why(s.shape)? })).collect()
    });
    let days: Vec<i32> = book.map(|b| rows_of(b).filter_map(|r| r.day.map(|d| d.year)).collect()).unwrap_or_default();
    let (proposed, dates_say, proposed_from) = match said {
        Some(_) => (None, None, None),
        None => proposed_year(&row.name, &days),
    };
    BookLine {
        document: row.id.as_str().to_owned(),
        name: row.name.clone(),
        added: row.added.0,
        year: said.flatten(),
        proposed,
        dates_say,
        proposed_from,
        rows: book.map_or(0, |b| u32::try_from(rows_of(b).count()).unwrap_or(u32::MAX)),
        not_used,
        in_use,
        not_mine: said == Some(None),
    }
}

/// The workbooks of past years, newest added first.
fn book_lines(books: &Books) -> Vec<BookLine> {
    let said = said_of(books);
    let in_use: BTreeSet<&DocumentId> = books.ledger().answers().books_in_use().into_iter().map(|b| &b.document).collect();
    let mut out: Vec<BookLine> = books
        .queue()
        .iter()
        .filter(|d| is_past(&d.state))
        .map(|d| book_line(d, books.ledger().books_read().get(&d.id).map(|b| &**b), said.get(&d.id).copied(), in_use.contains(&d.id)))
        .collect();
    out.sort_by(|a, b| b.added.cmp(&a.added).then_with(|| a.name.cmp(&b.name)));
    out
}

// ---- headings ----

/// A shop of a heading, by its name in his rows.
#[derive(Default)]
pub(super) struct ShopRows {
    rows: u32,
    spellings: BTreeMap<String, u32>,
}

/// A heading as the workbooks in use have it.
pub(super) struct Heading {
    /// The compared text.
    key: String,
    /// As the newest workbook that has it writes it.
    name: String,
    years: BTreeSet<i32>,
    /// Rows of payments.
    rows: u32,
    shops: BTreeMap<String, ShopRows>,
}

impl Heading {
    /// The three shops with most rows, written as most rows write them.
    fn most_frequent(&self) -> Vec<String> {
        let mut shops: Vec<(&u32, String)> = self
            .shops
            .values()
            .map(|s| (&s.rows, s.spellings.iter().max_by(|a, b| a.1.cmp(b.1).then_with(|| b.0.cmp(a.0))).map(|s| s.0.clone()).unwrap_or_default()))
            .collect();
        shops.sort_by(|a, b| b.0.cmp(a.0).then_with(|| a.1.cmp(&b.1)));
        shops.into_iter().take(3).map(|s| s.1).collect()
    }
}

/// The headings of the books given (year, book), by compared text. Only a row of a payment counts.
pub(super) fn headings_in<'a>(books: impl IntoIterator<Item = (i32, &'a Book)>) -> BTreeMap<String, Heading> {
    let mut out: BTreeMap<String, Heading> = BTreeMap::new();
    let mut newest: BTreeMap<String, i32> = BTreeMap::new();
    for (year, book) in books {
        for row in rows_of(book).filter(|r| r.sort == Sort::Payment) {
            let key = compared(&row.heading);
            if key.is_empty() {
                continue;
            }
            let of = out.entry(key.clone()).or_insert_with(|| Heading { key, name: String::new(), years: BTreeSet::new(), rows: 0, shops: BTreeMap::new() });
            // The newest workbook that has it names it.
            if of.name.is_empty() || newest.get(&of.key).is_some_and(|y| year > *y) {
                of.name.clone_from(&row.heading);
                newest.insert(of.key.clone(), year);
            }
            of.years.insert(year);
            of.rows += 1;
            if let Some(name) = row.name.as_deref().filter(|n| !compared(n).is_empty()) {
                let shop = of.shops.entry(compared(name)).or_default();
                shop.rows += 1;
                *shop.spellings.entry(name.to_owned()).or_default() += 1;
            }
        }
    }
    out
}

/// The workbooks in use that have been read, with the year he gave each.
fn in_use(books: &Books) -> Vec<(i32, &Book)> {
    let answers = books.ledger().answers();
    answers
        .books_in_use()
        .into_iter()
        .filter_map(|b| Some((b.year?, &**books.ledger().books_read().get(&b.document)?)))
        .collect()
}

/// What a heading may be proposed to mean.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Target {
    Category(CategoryId),
    /// The compared text of a heading that is on this screen.
    As(String),
}

fn proposal_of(target: &Target, on_screen: &BTreeMap<String, &Heading>, forms: &BTreeMap<String, String>) -> Option<Proposal> {
    Some(match target {
        Target::Category(id) => Proposal::Category { category: id.as_str().to_owned() },
        Target::As(key) => Proposal::As { r#as: forms.get(&on_screen.get(key)?.key)?.clone() },
    })
}

/// The first word of a text, in the compared form, if it has 4 letters or more.
fn first_word(text: &str) -> Option<String> {
    let word = text.split(|c: char| !c.is_alphanumeric()).find(|w| !w.is_empty())?;
    let word = compared(word);
    (word.chars().count() >= 4).then_some(word)
}

/// One text begins with the first word of the other.
fn leads(a: &str, b: &str) -> bool {
    let begins = |long: &str, short: &str| first_word(short).is_some_and(|w| compared(long).starts_with(&w));
    begins(a, b) || begins(b, a)
}

/// Section 6, in this order. `None`: nothing of that, so a new category of the heading's name.
/// `Some(None)`: two at one step, so no proposal: he picks.
fn propose(
    heading: &Heading,
    categories: &[(CategoryId, String)],
    newest: &BTreeMap<String, Heading>,
    answered: &BTreeMap<String, Option<CategoryId>>,
) -> Option<Option<Target>> {
    // The other headings of the newest workbook, as what they would mean.
    let others: Vec<(&Heading, Target)> = newest
        .values()
        .filter(|n| n.key != heading.key)
        .filter_map(|n| match answered.get(&n.key) {
            // "No cost of the business" is never proposed.
            Some(None) => None,
            Some(Some(category)) => Some((n, Target::Category(category.clone()))),
            None => Some((n, Target::As(n.key.clone()))),
        })
        .collect();
    let step = |found: BTreeSet<Target>| match found.len() {
        0 => None,
        1 => Some(found.into_iter().next()),
        _ => Some(None),
    };
    let by_name = categories.iter().filter(|c| compared(&c.1) == heading.key).map(|c| Target::Category(c.0.clone())).collect();
    let by_word = categories
        .iter()
        .filter(|c| leads(&c.1, &heading.name))
        .map(|c| Target::Category(c.0.clone()))
        .chain(others.iter().filter(|(n, _)| leads(&n.name, &heading.name)).map(|(_, t)| t.clone()))
        .collect();
    let by_shops = others
        .iter()
        .filter(|(n, _)| {
            let common: Vec<&String> = heading.shops.keys().filter(|k| n.shops.contains_key(*k)).collect();
            let rows: u32 = common.iter().map(|k| heading.shops[*k].rows).sum();
            common.len() >= 3 && rows * 2 >= heading.rows
        })
        .map(|(_, t)| t.clone())
        .collect();
    step(by_name).or_else(|| step(by_word)).or_else(|| step(by_shops))
}

/// The headings of the workbooks in use with a row and no answer yet, newest workbook first.
fn heading_lines(books: &Books, categories: &[(CategoryId, String)]) -> Vec<HeadingLine> {
    let used = in_use(books);
    let all = headings_in(used.iter().copied());
    let forms = sent_forms(books);
    let newest_year = used.iter().map(|b| b.0).max();
    let newest = headings_in(used.iter().copied().filter(|b| Some(b.0) == newest_year));
    let answers = books.ledger().answers();
    let answered: BTreeMap<String, Option<CategoryId>> = answers.headings.iter().map(|h| (h.text.clone(), h.category.clone())).collect();
    let on_screen: BTreeMap<String, &Heading> = all.iter().filter(|h| !answered.contains_key(h.0)).map(|h| (h.0.clone(), h.1)).collect();
    // The unanswered, then what he has answered; each the newest workbook first. A heading no workbook
    // in use has any more is last, and named as it was kept.
    let gone: BTreeMap<String, Heading> = answered
        .keys()
        .filter(|k| !all.contains_key(*k))
        .map(|k| (k.clone(), Heading { key: k.clone(), name: k.clone(), years: BTreeSet::new(), rows: 0, shops: BTreeMap::new() }))
        .collect();
    let newest_of = |h: &Heading| h.years.iter().next_back().copied().unwrap_or_default();
    let mut lines: Vec<(bool, &Heading)> = on_screen.values().map(|h| (false, *h)).collect();
    lines.extend(all.values().filter(|h| answered.contains_key(&h.key)).map(|h| (true, h)));
    lines.extend(gone.values().map(|h| (true, h)));
    lines.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| newest_of(b.1).cmp(&newest_of(a.1))).then_with(|| a.1.name.cmp(&b.1.name)));
    lines
        .into_iter()
        .map(|(is_answered, h)| {
            let (proposed, said) = if is_answered {
                let said = match &answered[&h.key] {
                    Some(category) => HeadingSays::Category { category: category.as_str().to_owned() },
                    None => HeadingSays::NoCost { no_cost: true },
                };
                (None, Some(said))
            } else {
                let proposed = match propose(h, categories, &newest, &answered) {
                    None => Some(Proposal::New { new: h.name.clone() }),
                    Some(target) => target.and_then(|t| proposal_of(&t, &on_screen, &forms)),
                };
                (proposed, None)
            };
            HeadingLine {
                heading: forms.get(&h.key).cloned().unwrap_or_default(),
                name: h.name.clone(),
                years: h.years.iter().copied().collect(),
                rows: h.rows,
                shops: h.most_frequent(),
                proposed,
                said,
            }
        })
        .collect()
}

/// Every expense category with its name: what a heading may be said to mean.
fn expense_categories(books: &Books) -> Result<Vec<(CategoryId, String)>, Code> {
    let all = books.categories().map_err(|_| Code::Io)?;
    Ok(all.into_iter().filter(|c| c.2 == CategoryKind::Expense).map(|c| (c.0, c.1)).collect())
}

// ---- the payments his workbooks list as costs ----

/// The years that are asked about: begun, or looked at. The others the reader stores by itself.
fn asked_years(books: &Books, looked: &BTreeSet<i32>) -> Result<Vec<harvest_core::file::ledger::PastDue>, Code> {
    let due = books.past_due(&BTreeSet::new()).map_err(|_| Code::Io)?;
    Ok(due.into_iter().filter(|d| books.ledger().begun(d.year) || looked.contains(&d.year)).collect())
}

/// What he is asked about his workbooks. `reading`: how many of them are still to be read, while
/// which nothing is asked about payments: their labels are not all there.
///
/// # Errors
/// The records are damaged.
pub fn past(books: &Books, reading: u32, looked: &BTreeSet<i32>) -> Result<PastView, Code> {
    let categories = expense_categories(books)?;
    let again = if reading == 0 {
        asked_years(books, looked)?.into_iter().map(|d| Again { year: d.year, count: u32::try_from(d.charges.len()).unwrap_or(u32::MAX) }).collect()
    } else {
        Vec::new()
    };
    Ok(PastView { reading, books: book_lines(books), headings: heading_lines(books, &categories), again })
}

/// The question of one year, with its figures: `None` where none is asked, as while a workbook waits.
///
/// # Errors
/// The records are damaged.
pub fn past_year(books: &Books, reading: u32, looked: &BTreeSet<i32>, year: i32) -> Result<Option<AgainYear>, Code> {
    if reading > 0 {
        return Ok(None);
    }
    let Some(due) = asked_years(books, looked)?.into_iter().find(|d| d.year == year) else { return Ok(None) };
    let (changes, seen) = again_changes(books, year, &due.charges).map_err(|_| Code::Io)?;
    let mut charges: Vec<String> = due.charges.iter().map(|c| c.0.as_str().to_owned()).collect();
    charges.sort();
    Ok(Some(AgainYear { year, charges, changes, seen }))
}

// ---- what a click about them says ----

/// Every heading he knows, workbooks' and answered, as the text it is sent as: the compared text with
/// long numbers cut. Where two share one cut form each also carries its place among them, so that
/// neither can take the other's answer and the long number is never sent.
fn sent_forms(books: &Books) -> BTreeMap<String, String> {
    let used = in_use(books);
    let mut keys: BTreeSet<String> = headings_in(used.iter().copied()).into_keys().collect();
    keys.extend(books.ledger().answers().headings.iter().map(|h| h.text.clone()));
    let mut by_cut: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for key in keys {
        by_cut.entry(long_numbers(&key)).or_default().push(key);
    }
    let mut out = BTreeMap::new();
    for (cut, keys) in by_cut {
        let shared = keys.len() > 1;
        for (n, key) in keys.into_iter().enumerate() {
            out.insert(key, if shared { format!("{cut} #{}", n + 1) } else { cut.clone() });
        }
    }
    out
}

/// The heading a text sent by the page stands for.
pub(super) fn heading_by_key(books: &Books, sent: &str) -> Option<String> {
    sent_forms(books).into_iter().find(|(_, form)| form == sent).map(|(key, _)| key)
}

/// A key for a row, to tell the rows two workbooks have both from those only one has.
type RowKey = (String, String, i64, u32, Option<String>);

fn row_keys(book: &Book) -> BTreeSet<RowKey> {
    rows_of(book)
        .map(|r| (compared(&r.heading), compared(r.name.as_deref().unwrap_or_default()), r.amount.cents(), r.times, r.day_text.clone()))
        .collect()
}

/// For each of these workbooks, how many of its rows no other of them has.
pub(super) fn only_in(books: &Books, year: i32, documents: &[DocumentId]) -> Vec<OnlyIn> {
    let keys: Vec<BTreeSet<RowKey>> = documents.iter().map(|d| books.ledger().books_read().get(d).map(|b| row_keys(b)).unwrap_or_default()).collect();
    documents
        .iter()
        .enumerate()
        .map(|(at, d)| {
            let alone = keys[at].iter().filter(|k| keys.iter().enumerate().all(|(o, other)| o == at || !other.contains(*k))).count();
            OnlyIn { document: d.as_str().to_owned(), year, rows: u32::try_from(alone).unwrap_or(u32::MAX) }
        })
        .collect()
}

/// Whether the document is a workbook of a past year.
pub(super) fn is_a_workbook(books: &Books, document: &DocumentId) -> bool {
    books.document(document).is_ok_and(|state| is_past(&state))
}

pub(super) fn charges_of(ids: &[String]) -> Option<Vec<TransactionId>> {
    ids.iter().map(|c| TransactionId::parse(c)).collect()
}
