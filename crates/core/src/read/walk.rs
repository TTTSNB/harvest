//! One pass over the rows in page and row order, driven by a reader's [`List`]. Inside an activity
//! area every row that holds a date or a money value is accounted for, or the statement is refused.
use super::{
    dates::{month_day, month_name, slashed, written},
    Date, Draft, Kind, Label, Line, Refusal,
};
use crate::{
    money::Money,
    rows::{union, Region, Row, Traced, Word},
};

/// Everything a reader knows about its layout.
pub(super) struct List {
    /// The words of the column header row, in order. A column starts at the word that names it.
    pub header: &'static [(&'static str, Option<Column>)],
    /// The layout is recognised by its header and any two of these.
    pub recognise: &'static [&'static str],
    pub labels: &'static [LabelAt],
    /// A row that is exactly one of these starts a section.
    pub headings: &'static [(&'static str, Kind)],
    /// A row holding one of these closes the activity area.
    pub ends: &'static [&'static str],
    /// The same at the foot of a page: the last line may go on below the next page's header.
    pub page_ends: &'static [&'static str],
    /// A row holding this names the card of the lines below it, in its last word.
    pub card: Option<&'static str>,
    /// Rows starting with one of these are neither lines nor continuations.
    pub sub_headings: &'static [&'static str],
    /// Rows starting with one of these may hold money without being a line.
    pub fixed: &'static [&'static str],
    /// Tables under one of these headings are not part of the balance. Their rows are set aside, and
    /// the draft says which.
    pub aside: &'static [&'static str],
    /// A column header row holding one of these is the table's own, and does not end it.
    pub aside_header: &'static [&'static str],
    /// A row starting with this holds the merchant code of the line above.
    pub code: Option<&'static str>,
    /// What may follow the merchant code on its row.
    pub code_rest: &'static str,
    /// How far a continuation may start from the left edge of the description above it.
    pub indent: i32,
    /// A row starting with this totals the lines since the last such row, with its sign, without
    /// fees and interest.
    pub total: Option<&'static str>,
    /// A title beside which the report's calendar year is printed, where no range is.
    pub year: Option<&'static str>,
    /// Marks that may stand between a date and the description.
    pub marks: &'static [&'static str],
    pub dates: Dates,
    pub kinds: Kinds,
    /// How far left of its header word a date, reference or description column starts.
    pub offset: i32,
    /// The same for the description, where its heading is centred over it.
    pub description_lead: i32,
    /// How far left of its header word the amount band starts.
    pub amount_lead: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Column {
    Made,
    Posted,
    Reference,
    Description,
    Amount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Dates {
    /// `MM/DD`; the year comes from the closing date.
    MonthDay,
    /// `Jan 05, 2024`.
    Written,
}

#[derive(Clone, Copy)]
pub(super) enum Kinds {
    /// From the heading; without one, from the sign and these statement terms.
    Terms {
        payment: &'static [&'static str],
        fee: &'static [&'static str],
        interest: &'static [&'static str],
        /// Payments and credits share one total.
        combined: bool,
        /// Account lines stand before the first card's heading; a negative one there is a payment.
        account_first: bool,
    },
    /// From the sign alone: negative is a payment or credit, the rest a purchase.
    Sign,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Place {
    /// On the same row, to the right.
    Right,
    /// On the row below, under the label.
    #[cfg_attr(not(test), allow(dead_code))] // No label on today's lists is printed this way.
    Below,
}

pub(super) struct LabelAt {
    pub label: Label,
    pub words: &'static str,
    pub place: Place,
    /// Which of the values there: 0 for the first.
    pub pick: usize,
}

/// A label whose value is the first one to its right.
pub(super) const fn right(label: Label, words: &'static str) -> LabelAt {
    LabelAt { label, words, place: Place::Right, pick: 0 }
}

/// Where `words` stand in `row`, as consecutive words; a colon after a word is ignored.
fn find(row: &Row, words: &str) -> Option<usize> {
    let wanted: Vec<&str> = words.split(' ').map(|w| w.trim_end_matches(':')).collect();
    row.words.windows(wanted.len()).position(|w| w.iter().zip(&wanted).all(|(a, b)| a.text.trim_end_matches(':') == *b))
}

fn starts(row: &Row, words: &str) -> bool {
    find(row, words) == Some(0)
}

fn says(row: &Row, words: &str) -> bool {
    row.words.iter().map(|w| w.text.as_str()).eq(words.split(' '))
}

fn money(text: &str) -> Option<Money> {
    text.replace('\u{2212}', "-").parse().ok()
}

fn span(words: &[&Word]) -> Option<Region> {
    words.iter().map(|w| w.region).reduce(union)
}

fn traced<T>(value: T, word: &Word) -> Traced<T> {
    Traced { value, text: word.text.clone(), region: word.region }
}

/// The words as one value, joined by spaces.
fn phrase(words: &[&Word]) -> Option<Traced<String>> {
    let text = words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" ");
    span(words).map(|region| Traced { value: text.clone(), text, region })
}

/// A header row's columns.
#[derive(Clone)]
struct Columns {
    /// The left edge of each column's band, in the order of the header.
    edges: Vec<(Column, i32)>,
    amount: (i32, i32),
    /// Where the description's header word stands, to compare indents across pages.
    description: i32,
    header: Region,
}

fn columns(list: &List, row: &Row) -> Option<Columns> {
    let mut words = row.words.iter();
    let mut edges = Vec::new();
    let mut amount = (0, 0);
    let mut description = 0;
    for (name, column) in list.header {
        let word = words.find(|w| w.text == *name)?;
        match column {
            Some(Column::Amount) => {
                let height = word.region.bottom - word.region.top;
                amount = (word.region.left - list.amount_lead, word.region.right + height);
            }
            Some(column) => {
                if *column == Column::Description {
                    description = word.region.left;
                }
                let lead = if *column == Column::Description { list.description_lead } else { list.offset };
                edges.push((*column, word.region.left - lead));
            }
            None => {}
        }
    }
    Some(Columns { edges, amount, description, header: row.region })
}

/// A row's words by column.
#[derive(Default)]
struct Cells<'a> {
    made: Vec<&'a Word>,
    posted: Vec<&'a Word>,
    reference: Vec<&'a Word>,
    description: Vec<&'a Word>,
    amount: Vec<&'a Word>,
    /// Some word is in no column at all.
    stray: bool,
}

/// A word with any part in the amount band is in it; otherwise its left edge decides.
fn cells<'a>(columns: &Columns, row: &'a Row) -> Cells<'a> {
    let mut out = Cells::default();
    for word in &row.words {
        if word.region.right > columns.amount.0 && word.region.left < columns.amount.1 {
            out.amount.push(word);
            continue;
        }
        let column = columns.edges.iter().rev().find(|(_, edge)| word.region.left >= *edge);
        match column.filter(|_| word.region.left < columns.amount.0) {
            Some((Column::Made, _)) => out.made.push(word),
            Some((Column::Posted, _)) => out.posted.push(word),
            Some((Column::Reference, _)) => out.reference.push(word),
            Some((Column::Description, _)) => out.description.push(word),
            _ => out.stray = true,
        }
    }
    out
}

/// A date as printed, before its year is known.
struct RawDate {
    year: Option<i32>,
    month: u8,
    day: u8,
    text: String,
    region: Region,
}

/// The date at the start of these words, and how many words it takes.
fn date(dates: Dates, words: &[&Word]) -> Option<(RawDate, usize)> {
    match dates {
        Dates::MonthDay => {
            let word = words.first()?;
            let (month, day) = month_day(&word.text)?;
            Some((RawDate { year: None, month, day, text: word.text.clone(), region: word.region }, 1))
        }
        Dates::Written => {
            let three = words.get(..3)?;
            let (year, month, day) = written(&three[0].text, &three[1].text, &three[2].text)?;
            let shown = phrase(three)?;
            Some((RawDate { year: Some(year), month, day, text: shown.text, region: shown.region }, 3))
        }
    }
}

/// Whether a row holds a date of any form, or a money value.
fn holds_date_or_money(row: &Row) -> bool {
    row.words.iter().any(|w| money(&w.text).is_some() || month_day(&w.text).is_some() || slashed(&w.text).is_some())
        || row.words.windows(3).any(|w| written(&w[0].text, &w[1].text, &w[2].text).is_some())
}

/// Whether a word is shaped like an amount and does not parse: a digit, and after the last point or
/// comma two characters that could be cents, with at most a short mark behind them.
fn unreadable_amount(text: &str) -> bool {
    let Some((_, cents)) = text.rsplit_once(['.', ',']) else { return false };
    let cents: Vec<char> = cents.chars().collect();
    money(text).is_none()
        && !text.contains(['%', '/'])
        && text.chars().any(|c| c.is_ascii_digit())
        && (2..=4).contains(&cents.len())
        && cents[..2].iter().all(|&c| c.is_alphanumeric() || c == '\u{FFFD}')
        && !cents[2..].iter().any(char::is_ascii_digit)
}

/// A row of a table set aside: a number of its own stands right of the amount.
fn third_number(row: &Row) -> bool {
    let plain = |text: &str| {
        text.chars().any(|c| c.is_ascii_digit()) && text.chars().all(|c| c.is_ascii_digit() || ",+-".contains(c))
    };
    matches!(&row.words[..], [.., amount, last] if money(&amount.text).is_some() && plain(&last.text))
}

/// Outside every area, a date in the layout's line format beside an amount, read or not, looks like a
/// line.
fn looks_like_a_line(dates: Dates, row: &Row) -> bool {
    let words: Vec<&Word> = row.words.iter().collect();
    (0..words.len()).any(|at| date(dates, &words[at..]).is_some()) && words.iter().any(|w| money(&w.text).is_some() || unreadable_amount(&w.text))
}

/// A line whose dates have no year yet.
struct RawLine {
    kind: Kind,
    made: Option<RawDate>,
    posted: Option<RawDate>,
    description: Vec<Traced<String>>,
    amount: Traced<Money>,
    reference: Option<Traced<String>>,
    merchant_code: Option<Traced<String>>,
    card: Option<Traced<String>>,
}

/// What a continuation must sit under.
#[derive(Clone, Copy)]
struct Chain {
    above: Region,
    /// Indent of the line's description from its header word.
    indent: Option<i32>,
}

struct Walk<'a> {
    list: &'a List,
    lines: Vec<RawLine>,
    draft: Draft,
    heading: Option<Kind>,
    card: Option<Traced<String>>,
    chain: Option<Chain>,
    /// The indent a continuation on the next page must have: that of the last line, unless a row
    /// with a meaning of its own has come since. A page footer has none.
    carry: Option<i32>,
    /// The sum of the lines since the last section total.
    since: Money,
}

fn four_digits(text: &str) -> Option<String> {
    let tail: String = text.chars().rev().take(4).collect::<Vec<_>>().into_iter().rev().collect();
    (tail.chars().count() == 4 && tail.bytes().all(|b| b.is_ascii_digit())).then_some(tail)
}

/// The account ending, and which word of the run holds it. `at` is the first word with a digit: the
/// first after the groups that are only mask.
fn ending(run: &[&Word], at: usize) -> Option<(String, usize)> {
    let masked = |text: &str| text.contains(['X', 'x', '*']);
    let four = |text: &str| text.len() == 4 && text.bytes().all(|b| b.is_ascii_digit());
    let text = run[at].text.as_str();
    let groups: Vec<&str> = text.split(|c: char| !c.is_ascii_digit()).filter(|g| !g.is_empty()).collect();
    if masked(text) {
        // Mask and ending printed as one word.
        let only = matches!(groups[..], [group] if four(group) && text.ends_with(group));
        return only.then(|| (groups[0].to_owned(), at));
    }
    if run[..at].iter().any(|w| masked(&w.text)) {
        return four(text).then(|| (text.to_owned(), at));
    }
    // Printed in full: four groups of four, apart or joined. Or the ending alone.
    if let Some(full) = run.get(at..at + 4).filter(|full| full.iter().all(|w| four(&w.text))) {
        return Some((full[3].text.clone(), at + 3));
    }
    let joined = groups.len() == 4 && groups.iter().all(|g| four(g));
    (four(text) || joined).then(|| (groups[groups.len() - 1].to_owned(), at))
}

/// Keeps a label's value; the same label printed with another value is refused.
fn keep<T: PartialEq>(slot: &mut Option<Traced<T>>, found: Traced<T>, label: Label) -> Result<(), Refusal> {
    match slot {
        Some(kept) if kept.value != found.value => Err(Refusal::LabelConflict(label)),
        Some(_) => Ok(()),
        None => {
            *slot = Some(found);
            Ok(())
        }
    }
}

impl Walk<'_> {
    /// The words that may hold the value of a label found at `at`.
    fn value_words<'r>(&self, at: usize, found: &LabelAt, row: &'r Row, below: Option<&'r Row>) -> Vec<&'r Word> {
        let count = found.words.split(' ').count();
        match found.place {
            Place::Right => {
                let rest = &row.words[at + count..];
                // Up to the next label.
                let end = (0..rest.len())
                    .find(|&i| self.list.labels.iter().any(|l| find(row, l.words) == Some(at + count + i)))
                    .unwrap_or(rest.len());
                rest[..end].iter().collect()
            }
            Place::Below => {
                let (left, right) = (row.words[at].region.left, row.words[at + count - 1].region.right);
                let under = |w: &&Word| w.region.right > left && w.region.left < right;
                below.map_or_else(Vec::new, |b| b.words.iter().filter(under).collect())
            }
        }
    }

    /// Reads the value beside each label this row carries. A label with no value here is passed over;
    /// if it never has one, the draft lacks it and `prove` refuses.
    fn labels(&mut self, row: &Row, below: Option<&Row>) -> Result<(), Refusal> {
        for found in self.list.labels {
            let Some(at) = find(row, found.words) else { continue };
            let words = self.value_words(at, found, row, below);
            match found.label {
                Label::Account => self.account(&words)?,
                Label::Opening | Label::Closing => self.date_value(&words, found)?,
                _ => self.money_value(&words, found)?,
            }
        }
        Ok(())
    }

    fn account(&mut self, words: &[&Word]) -> Result<(), Refusal> {
        let masked = |w: &&&Word| w.text.chars().all(|c| c.is_ascii_digit() || "Xx*-".contains(c));
        let run: Vec<&Word> = words.iter().take_while(masked).copied().collect();
        let Some(last) = run.last() else { return Ok(()) };
        let digits = |w: &&Word| w.text.chars().any(|c| c.is_ascii_digit());
        let at = run.iter().position(digits).ok_or(Refusal::BadAmount(last.region))?;
        let (ending, end) = ending(&run, at).ok_or(Refusal::BadAmount(run[at].region))?;
        // Another number behind it: which of the two ends the account would be a guess.
        if let Some(more) = run[end + 1..].iter().find(|w| digits(w)) {
            return Err(Refusal::BadAmount(more.region));
        }
        keep(&mut self.draft.account, traced(ending, run[end]), Label::Account)
    }

    fn date_value(&mut self, words: &[&Word], found: &LabelAt) -> Result<(), Refusal> {
        let value = match self.list.dates {
            Dates::MonthDay => words.iter().filter(|w| w.text.contains('/')).nth(found.pick).map(|w| {
                slashed(&w.text).map(|d| traced(d, w)).ok_or(Refusal::BadDate(w.region))
            }),
            Dates::Written => (0..words.len()).filter(|&at| month_name(&words[at].text).is_some()).nth(found.pick).map(
                |at| match date(Dates::Written, &words[at..]) {
                    Some((raw, _)) => full(&raw),
                    None => Err(Refusal::BadDate(words[at].region)),
                },
            ),
        };
        let Some(value) = value.transpose()? else { return Ok(()) };
        let slot = if found.label == Label::Opening { &mut self.draft.opening } else { &mut self.draft.closing };
        keep(slot, value, found.label)
    }

    fn money_value(&mut self, words: &[&Word], found: &LabelAt) -> Result<(), Refusal> {
        // The first number after the label, dates aside. A rate or a plain number there means that
        // this row is a table or running text, and not the label's value.
        let number = |w: &&&Word| w.text.chars().any(|c| c.is_ascii_digit()) && !w.text.contains('/');
        let Some(word) = words.iter().filter(number).nth(found.pick) else { return Ok(()) };
        if !word.text.contains(['.', ',', '$']) || word.text.contains('%') {
            return Ok(());
        }
        let value = traced(money(&word.text).ok_or(Refusal::BadAmount(word.region))?, word);
        let slot = match found.label {
            Label::PreviousBalance => &mut self.draft.previous,
            Label::NewBalance => &mut self.draft.new,
            Label::Total(kind) => {
                return match self.draft.totals.iter().find(|t| t.0 == kind) {
                    Some((_, kept)) if kept.value != value.value => Err(Refusal::LabelConflict(found.label)),
                    Some(_) => Ok(()),
                    None => {
                        self.draft.totals.push((kind, value));
                        Ok(())
                    }
                }
            }
            _ => &mut self.draft.report_total,
        };
        keep(slot, value, found.label)
    }

    fn kind(&self, description: &[&Word], amount: Money) -> Kind {
        let Kinds::Terms { payment, fee, interest, combined, account_first } = self.list.kinds else {
            return if amount < Money::ZERO { Kind::PaymentOrCredit } else { Kind::Purchase };
        };
        if let Some(kind) = self.heading {
            return kind;
        }
        let words: Vec<&str> = description.iter().map(|w| w.text.as_str()).collect();
        let said = |terms: &[&str]| {
            terms.iter().any(|term| {
                let wanted: Vec<&str> = term.split(' ').collect();
                words.windows(wanted.len()).any(|w| w == wanted)
            })
        };
        let kind = if said(payment) || (account_first && self.card.is_none() && amount < Money::ZERO) {
            Kind::Payment
        } else if amount < Money::ZERO {
            Kind::Credit
        } else if said(interest) {
            Kind::Interest
        } else if said(fee) {
            Kind::Fee
        } else {
            Kind::Purchase
        };
        match kind {
            Kind::Payment | Kind::Credit if combined => Kind::PaymentOrCredit,
            other => other,
        }
    }

    /// The one money value in the amount band, with nothing beside it.
    fn amount(cells: &Cells, row: &Row) -> Result<Traced<Money>, Refusal> {
        let region = span(&cells.amount).unwrap_or(row.region);
        match cells.amount[..] {
            [word] => money(&word.text).map(|value| traced(value, word)).ok_or(Refusal::BadAmount(region)),
            _ => Err(Refusal::BadAmount(region)),
        }
    }

    fn push(
        &mut self,
        columns: &Columns,
        cells: &Cells,
        row: &Row,
        amount: Traced<Money>,
        dates: [Option<RawDate>; 2],
    ) -> Result<(), Refusal> {
        let description = phrase(&cells.description);
        let indent = description.as_ref().map(|d| d.region.left - columns.description);
        let [made, posted] = dates;
        let kind = self.kind(&cells.description, amount.value);
        // Section totals leave out what the bank itself charges.
        if !matches!(kind, Kind::Fee | Kind::Interest) {
            self.since = self.since.checked_add(amount.value).ok_or(Refusal::Overflow)?;
        }
        self.lines.push(RawLine {
            kind,
            made,
            posted,
            description: description.into_iter().collect(),
            amount,
            reference: phrase(&cells.reference),
            merchant_code: None,
            card: self.card.clone(),
        });
        self.chain = Some(Chain { above: row.region, indent });
        self.carry = indent;
        Ok(())
    }

    /// A row that totals the lines above it.
    fn section_total(&mut self, row: &Row) -> Result<(), Refusal> {
        let mut amounts = row.words.iter().filter_map(|w| money(&w.text));
        let (Some(total), None) = (amounts.next(), amounts.next()) else { return Err(Refusal::UnreadRow(row.region)) };
        self.ends_line();
        if std::mem::replace(&mut self.since, Money::ZERO) == total { Ok(()) } else { Err(Refusal::Total) }
    }

    /// A row after which nothing continues the line above.
    fn ends_line(&mut self) {
        self.chain = None;
        self.carry = None;
    }

    /// A row with a date where a line has one.
    fn line(&mut self, columns: &Columns, mut cells: Cells, row: &Row) -> Result<(), Refusal> {
        let unread = Refusal::UnreadRow(row.region);
        let dates = self.list.dates;
        let (made, used) = date(dates, &cells.made).ok_or(unread)?;
        if cells.stray || !cells.made[used..].iter().all(|w| self.list.marks.contains(&w.text.as_str())) {
            return Err(unread);
        }
        let posted = if columns.edges.iter().any(|e| e.0 == Column::Posted) {
            let whole = date(dates, &cells.posted).filter(|(_, used)| *used == cells.posted.len());
            Some(whole.ok_or(unread)?.0)
        } else {
            None
        };
        // Anything else in the reference column is a description that starts early.
        let reference = |word: &Word| word.text.len() == 17 && word.text.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit());
        if !matches!(cells.reference[..], [word] if reference(word)) {
            let description = std::mem::take(&mut cells.description);
            cells.description = std::mem::take(&mut cells.reference);
            cells.description.extend(description);
        }
        // A mark between the date and the description may stand in either column.
        if cells.description.len() > 1 && self.list.marks.contains(&cells.description[0].text.as_str()) {
            cells.description.remove(0);
        }
        let amount = Self::amount(&cells, row)?;
        self.push(columns, &cells, row, amount, [Some(made), posted])
    }

    /// A further row of the description above: nothing in the date and amount bands, close below, and
    /// starting where that description starts.
    fn continues(&mut self, columns: &Columns, cells: &Cells, row: &Row) -> bool {
        let empty = cells.made.is_empty() && cells.posted.is_empty() && cells.reference.is_empty();
        if !empty || !cells.amount.is_empty() || cells.stray {
            return false;
        }
        let Some(Chain { above, indent: Some(indent) }) = self.chain else { return false };
        let (Some(text), Some(line)) = (phrase(&cells.description), self.lines.last_mut()) else { return false };
        // Across a page break `above` is the new column header.
        let below = row.region.top - above.top;
        let near = below >= 0 && below <= 2 * (above.bottom - above.top);
        if !near || (text.region.left - columns.description - indent).abs() > self.list.indent {
            return false;
        }
        line.description.push(text);
        self.chain = Some(Chain { above: row.region, indent: Some(indent) });
        true
    }

    /// Takes a merchant-code row: the code word and four digits, printed together or apart, below a line.
    fn merchant_code(&mut self, row: &Row) -> bool {
        let (Some(code), Some(chain), Some(line)) = (self.list.code, self.chain, self.lines.last_mut()) else {
            return false;
        };
        let (digits, word) = match &row.words[..] {
            [mark, word, rest @ ..] if mark.text == code => {
                let words: Vec<&str> = self.list.code_rest.split(' ').collect();
                let known = rest.len() >= words.len() && rest.iter().zip(&words).all(|(w, said)| w.text == *said);
                if !rest.is_empty() && !known {
                    return false;
                }
                (word.text.as_str(), word)
            }
            [word] => match word.text.strip_prefix(code) {
                Some(digits) => (digits, word),
                None => return false,
            },
            _ => return false,
        };
        let Some(four) = four_digits(digits).filter(|four| four == digits) else { return false };
        line.merchant_code = Some(traced(four, word));
        self.chain = Some(Chain { above: row.region, ..chain });
        true
    }

    /// A row naming the card of the lines below it.
    fn card_row(&mut self, row: &Row) -> Result<(), Refusal> {
        let words: Vec<&Word> = row.words.iter().collect();
        let first = words.iter().position(|w| w.text.chars().any(|c| c.is_ascii_digit()));
        // The number ends the row: with more behind it, which one names the card would be a guess.
        let found = first.and_then(|at| ending(&words, at)).filter(|(_, end)| end + 1 == words.len());
        let (four, end) = found.ok_or(Refusal::UnreadRow(row.region))?;
        self.card = Some(traced(four, words[end]));
        self.ends_line();
        Ok(())
    }

    /// A row inside an activity area.
    fn inside(&mut self, columns: &Columns, row: &Row, below: Option<&Row>) -> Result<(), Refusal> {
        let list = self.list;
        let cells = cells(columns, row);
        let dated = |words: &[&Word]| date(list.dates, words).is_some();
        if dated(&cells.made) || dated(&cells.posted) {
            return self.line(columns, cells, row);
        }
        if let Some(&(_, kind)) = list.headings.iter().find(|(name, _)| says(row, name)) {
            self.heading = Some(kind);
            self.ends_line();
            return Ok(());
        }
        if list.card.is_some_and(|words| find(row, words).is_some()) {
            return self.card_row(row);
        }
        if list.sub_headings.iter().any(|words| starts(row, words)) && !holds_date_or_money(row) {
            self.ends_line();
            return Ok(());
        }
        if self.merchant_code(row) {
            return Ok(());
        }
        if list.total.is_some_and(|words| starts(row, words)) {
            return self.section_total(row);
        }
        // A total or a fixed row because of its label, never because its amount equals one.
        let labelled = list.labels.iter().any(|l| starts(row, l.words));
        if labelled || list.fixed.iter().any(|words| starts(row, words)) {
            self.ends_line();
            return self.labels(row, below);
        }
        if self.continues(columns, &cells, row) {
            return Ok(());
        }
        if !holds_date_or_money(row) {
            self.chain = None;
            return Ok(());
        }
        // Only a fee or interest may be printed without a date.
        let undated = matches!(self.heading, Some(Kind::Fee | Kind::Interest))
            && cells.made.is_empty()
            && cells.posted.is_empty()
            && cells.reference.is_empty()
            && !cells.stray;
        let amount = Self::amount(&cells, row).ok().filter(|_| undated).ok_or(Refusal::UnreadRow(row.region))?;
        self.push(columns, &cells, row, amount, [None, None])
    }

    /// The calendar year in the title of a report.
    fn year(&mut self, row: &Row) -> Result<(), Refusal> {
        let years = row.words.iter().filter_map(|w| {
            let year = (w.text.len() == 4 && w.text.bytes().all(|b| b.is_ascii_digit())).then(|| w.text.parse().ok())??;
            Some((w, Date::new(year, 1, 1)?, Date::new(year, 12, 31)?))
        });
        for (word, first, last) in years {
            keep(&mut self.draft.opening, traced(first, word), Label::Opening)?;
            keep(&mut self.draft.closing, traced(last, word), Label::Closing)?;
        }
        Ok(())
    }

    /// A row before the column header or after the end label.
    fn outside(&mut self, row: &Row, below: Option<&Row>) -> Result<(), Refusal> {
        let list = self.list;
        if list.year.is_some_and(|title| find(row, title).is_some()) {
            return self.year(row);
        }
        if list.card.is_some_and(|words| find(row, words).is_some()) {
            self.card_row(row)?;
        }
        let listed = list.labels.iter().map(|l| l.words).chain(list.fixed.iter().copied());
        let listed = listed.chain(list.recognise.iter().copied()).chain(list.ends.iter().copied());
        if listed.into_iter().any(|words| find(row, words).is_some()) {
            return self.labels(row, below);
        }
        if looks_like_a_line(list.dates, row) {
            return Err(Refusal::UnreadRow(row.region));
        }
        Ok(())
    }

    fn pages(&mut self, pages: &[Vec<Row>]) -> Result<(), Refusal> {
        for page in pages {
            let mut open: Option<Columns> = None;
            let mut had_header = false;
            let mut aside = false;
            let mut carried = self.carry.take();
            self.chain = None;
            for (at, row) in page.iter().enumerate() {
                let below = page.get(at + 1);
                if self.list.aside.iter().any(|words| starts(row, words)) {
                    aside = true;
                    self.ends_line();
                }
                if aside {
                    // The table ends at an end label, a section heading or a column header that is not
                    // its own, and that row is read as usual.
                    let holds = |list: &[&str]| list.iter().any(|words| find(row, words).is_some());
                    aside = !(holds(self.list.ends)
                        || self.list.headings.iter().any(|(name, _)| says(row, name))
                        || (columns(self.list, row).is_some() && !holds(self.list.aside_header)));
                    if aside {
                        if looks_like_a_line(self.list.dates, row) {
                            if !third_number(row) {
                                return Err(Refusal::UnreadRow(row.region));
                            }
                            self.draft.set_aside.push(row.region);
                        }
                        continue;
                    }
                }
                if let Some(columns) = columns(self.list, row) {
                    // The first rows below this header may continue the last line of the page before.
                    if !had_header {
                        self.chain = carried.map(|indent| Chain { above: columns.header, indent: Some(indent) });
                        self.carry = carried;
                    }
                    open = Some(columns);
                    had_header = true;
                    continue;
                }
                if let Some(columns) = &open {
                    let dated = date(self.list.dates, &cells(columns, row).made).is_some();
                    let holds = |list: &[&str]| !dated && list.iter().any(|words| find(row, words).is_some());
                    if holds(self.list.ends) {
                        open = None;
                        self.ends_line();
                    } else if holds(self.list.page_ends) {
                        open = None;
                        self.chain = None;
                    }
                }
                match &open {
                    Some(columns) => self.inside(columns, row, below)?,
                    None => {
                        let before = self.card.as_ref().map(|card| card.value.clone());
                        self.outside(row, below)?;
                        // Nothing of another card continues the last line of the page before.
                        if before != self.card.as_ref().map(|card| card.value.clone()) {
                            carried = None;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

fn full(raw: &RawDate) -> Result<Traced<Date>, Refusal> {
    let value = raw.year.and_then(|year| Date::new(year, raw.month, raw.day));
    let value = value.ok_or(Refusal::BadDate(raw.region))?;
    Ok(Traced { value, text: raw.text.clone(), region: raw.region })
}

/// A printed `MM/DD` takes the closing year, or the year before when its month is later.
fn resolve(raw: Option<RawDate>, closing: Option<Date>) -> Result<Option<Traced<Date>>, Refusal> {
    let Some(mut raw) = raw else { return Ok(None) };
    if raw.year.is_none() {
        let closing = closing.ok_or(Refusal::MissingLabel(Label::Closing))?;
        raw.year = Some(closing.year - i32::from(raw.month > closing.month));
    }
    full(&raw).map(Some)
}

/// Reads the pages by a reader's list.
pub(super) fn walk(list: &List, pages: &[Vec<Row>]) -> Result<Draft, Refusal> {
    let mut walk = Walk { list, lines: Vec::new(), draft: Draft::default(), heading: None, card: None, chain: None, carry: None, since: Money::ZERO };
    let walked = walk.pages(pages);
    let Walk { lines, mut draft, .. } = walk;
    let closing = draft.closing.as_ref().map(|d| d.value);
    // The lines all stand before whatever stopped the walk, so their dates are judged first.
    if walked.is_ok() || closing.is_some() {
        for line in lines {
            draft.lines.push(Line {
                kind: line.kind,
                made: resolve(line.made, closing)?,
                posted: resolve(line.posted, closing)?,
                description: line.description,
                amount: line.amount,
                reference: line.reference,
                merchant_code: line.merchant_code,
                card: line.card,
                through: None,
                fee: None,
            });
        }
    }
    walked.map(|()| draft)
}

/// The header row, and two of the labels the layout is known by.
pub(super) fn recognises(list: &List, pages: &[Vec<Row>]) -> bool {
    let rows = || pages.iter().flatten();
    let known = list.recognise.iter().filter(|words| rows().any(|row| find(row, words).is_some())).count();
    known >= 2 && rows().any(|row| columns(list, row).is_some())
}

#[cfg(test)]
mod tests;
