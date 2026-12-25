//! Tables: what a layout prints is a [`Sheet`], and the walk over the rows is the same for all of them.
//! Money that leaves him is positive, so every amount here turns its printed sign.
use super::{
    app_list, app_month, app_running, bank_list, card_list, pay_list, prove, Date, Draft, Kind, Label, Line, Proof,
    Reading, Refusal, Step,
};
use crate::{
    money::Money,
    rows::{Region, Traced},
    table::{self, cell_region, Record},
};
use std::collections::HashMap;

/// Which money cell of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    Amount,
    Fee,
    Net,
    Balance,
}

/// How an amount is printed. Commas may group by three in every form.
#[derive(Debug, Clone, Copy)]
pub(super) enum Form {
    /// `+ $1,250.00`, `- $40.00`
    Spaced,
    /// `$1,250.00`, `-$40.00`
    Dollar,
    /// `40.00`, `-40.00`
    Plain,
    /// `$1.31`, a fee printed without a sign that always lowers the net.
    Lowering,
    /// `- $40.5`, `$40`: zeros at the end are dropped.
    Short,
    /// `-40.000000`
    Micro,
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Dates {
    /// `2025-03-04T10:15:00`
    IsoClock,
    /// `03/04/2025`
    Slashed,
    /// `2025-03-04 10:15:00 EST`
    IsoZone,
    /// `2025-03-04`
    Iso,
    /// `March 4, 2025`
    Written,
}

/// What a word in the type column means. A word ending in `…` is a beginning.
#[derive(Debug, Clone, Copy)]
pub(super) enum Word {
    /// A payment, made or received by its sign.
    Payment,
    Transfer,
    Hold,
    /// What a foreign purchase cost him, if its other half is found.
    Conversion,
    Is(Kind),
}

/// The headings of one set of money cells.
pub(super) struct Columns {
    pub amount: &'static str,
    pub fee: Option<&'static str>,
    pub net: Option<&'static str>,
    /// Headings that mean another set is printed, so this one is not.
    pub without: &'static [&'static str],
}

/// Everything a reader knows about one layout.
pub(super) struct Sheet {
    pub id: &'static str,
    pub proof: Proof,
    /// Each stands exactly once. `""` is a blank first cell; `…` stands for a service's name.
    pub needed: &'static [&'static str],
    /// Set where no balance would notice a column too many.
    pub width: Option<usize>,
    /// The sets of money cells; exactly one must be printed.
    pub money: &'static [Columns],
    pub amount: Form,
    pub fee: Option<Form>,
    pub net: Option<Form>,
    pub balance: Option<Form>,
    pub dates: Dates,
    pub date: &'static str,
    pub posted: Option<&'static str>,
    pub reference: Option<&'static str>,
    pub kind: Option<&'static str>,
    pub words: &'static [(&'static str, Word)],
    /// The heading and the statuses known.
    pub status: Option<(&'static str, &'static [&'static str])>,
    pub currency: Option<&'static str>,
    /// The heading of the account that paid, where it ends in four digits. A monthly export names
    /// it elsewhere.
    pub account: Option<&'static str>,
    /// The cells of the description, in order. A heading ending in `…` is a beginning.
    pub describe: &'static [&'static str],
    /// Only the first of them that is not blank.
    pub first_only: bool,
}

const SHEETS: [&Sheet; 6] =
    [&app_month::SHEET, &app_running::SHEET, &app_list::SHEET, &bank_list::SHEET, &card_list::SHEET, &pay_list::SHEET];

const CARDS: &[&str] = &["card-list", "two-date-card", "one-date-card", "card-year-report"];

/// The layouts whose accounts a paper of this layout may belong to.
pub fn kin(layout: &str) -> &'static [&'static str] {
    if CARDS.contains(&layout) {
        return CARDS;
    }
    SHEETS.iter().find(|s| s.id == layout).map_or(&[], |s| std::slice::from_ref(&s.id))
}

/// The amount in a cell as printed, its sign not turned. `None` for any other form, or a cell the
/// layout does not have.
pub fn printed(layout: &str, cell: Cell, text: &str) -> Option<Money> {
    let sheet = SHEETS.iter().find(|s| s.id == layout)?;
    let form = match cell {
        Cell::Amount => Some(sheet.amount),
        Cell::Fee => sheet.fee,
        Cell::Net => sheet.net,
        Cell::Balance => sheet.balance,
    };
    number(form?, text)
}

fn all_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

fn number(form: Form, text: &str) -> Option<Money> {
    let after = |mark: &str| text.strip_prefix(mark);
    let (minus, rest) = match form {
        Form::Spaced => after("- $").map(|r| (true, r)).or_else(|| after("+ $").map(|r| (false, r)))?,
        Form::Dollar => after("-$").map(|r| (true, r)).or_else(|| after("$").map(|r| (false, r)))?,
        Form::Plain | Form::Micro => after("-").map_or((false, text), |r| (true, r)),
        Form::Lowering => (true, after("$")?),
        Form::Short => after("- $")
            .map(|r| (true, r))
            .or_else(|| after("+ $").or_else(|| after("$")).map(|r| (false, r)))?,
    };
    let (whole, part) = match rest.split_once('.') {
        Some((whole, part)) if all_digits(part) => (whole, part),
        None => (rest, ""),
        Some(_) => return None,
    };
    let cents = match form {
        Form::Micro => part.strip_suffix("0000").filter(|p| p.len() == 2)?.to_owned(),
        Form::Short if part.len() <= 2 => format!("{part:0<2}"),
        _ if part.len() == 2 => part.to_owned(),
        _ => return None,
    };
    let mut all = String::new();
    for (n, group) in whole.split(',').enumerate() {
        let sized = if n == 0 { !whole.contains(',') || group.len() <= 3 } else { group.len() == 3 };
        if !sized || !all_digits(group) {
            return None;
        }
        all += group;
    }
    all += &cents;
    let value: i64 = all.parse().ok()?;
    Some(Money::from_cents(if minus { -value } else { value }))
}

/// Digits of exactly this length.
fn fixed(text: &str, length: usize) -> Option<u32> {
    (text.len() == length && all_digits(text)).then(|| text.parse().ok())?
}

fn date(year: &str, month: &str, day: &str) -> Option<Date> {
    let year = i32::try_from(fixed(year, 4)?).ok()?;
    Date::new(year, u8::try_from(fixed(month, 2)?).ok()?, u8::try_from(fixed(day, 2)?).ok()?)
}

fn iso(text: &str) -> Option<Date> {
    let mut parts = text.split('-');
    let found = date(parts.next()?, parts.next()?, parts.next()?);
    parts.next().is_none().then_some(found)?
}

fn clock(text: &str) -> bool {
    let parts: Vec<&str> = text.split(':').collect();
    let below = |at: usize, limit: u32| parts.get(at).and_then(|p| fixed(p, 2)).is_some_and(|n| n < limit);
    parts.len() == 3 && below(0, 24) && below(1, 60) && below(2, 60)
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn day_of(dates: Dates, text: &str) -> Option<Date> {
    match dates {
        Dates::Iso => iso(text),
        Dates::IsoClock => text.split_once('T').filter(|(_, time)| clock(time)).and_then(|(day, _)| iso(day)),
        Dates::IsoZone => {
            let mut parts = text.split(' ');
            let (day, time, zone) = (parts.next()?, parts.next()?, parts.next()?);
            let zoned = (2..=5).contains(&zone.len()) && zone.bytes().all(|b| b.is_ascii_uppercase());
            (parts.next().is_none() && clock(time) && zoned).then(|| iso(day))?
        }
        Dates::Slashed => {
            let mut parts = text.split('/');
            let (month, day, year) = (parts.next()?, parts.next()?, parts.next()?);
            parts.next().is_none().then(|| date(year, month, day))?
        }
        Dates::Written => {
            let (month, rest) = text.split_once(' ')?;
            let (day, year) = rest.split_once(", ")?;
            let month = MONTHS.iter().position(|m| *m == month)? + 1;
            Date::new(i32::try_from(fixed(year, 4)?).ok()?, u8::try_from(month).ok()?, u8::try_from(fixed(day, 2)?).ok()?)
        }
    }
}

/// Whether a heading or a word is the one named; `…` stands for any words.
fn is(found: &str, name: &str) -> bool {
    match name.split_once('…') {
        Some((start, end)) => found.len() >= start.len() + end.len() && found.starts_with(start) && found.ends_with(end),
        None => found == name,
    }
}

/// Where the columns with this heading are.
fn places(heading: &[String], name: &str) -> Vec<usize> {
    if name.is_empty() {
        return heading.first().filter(|cell| cell.trim().is_empty()).map(|_| 0).into_iter().collect();
    }
    (0..heading.len()).filter(|at| is(heading[*at].trim(), name)).collect()
}

/// The sets of money cells this heading row prints, if it is this sheet's heading row at all.
fn sets(sheet: &'static Sheet, heading: &[String]) -> Vec<&'static Columns> {
    let once = |name: &str| places(heading, name).len() == 1;
    if !sheet.needed.iter().all(|name| once(name)) || sheet.width.is_some_and(|width| width != heading.len()) {
        return Vec::new();
    }
    sheet
        .money
        .iter()
        .filter(|set| {
            [Some(set.amount), set.fee, set.net].into_iter().flatten().all(once)
                && set.without.iter().all(|name| places(heading, name).is_empty())
        })
        .collect()
}

struct Found {
    sheet: &'static Sheet,
    money: &'static Columns,
    /// The place of the heading row in the records.
    at: usize,
}

/// The one layout whose headings stand in one of the first five rows.
fn recognise(records: &[Record]) -> Result<Found, Refusal> {
    let mut found: Vec<Found> = Vec::new();
    for (at, record) in records.iter().take(5).enumerate() {
        for sheet in SHEETS {
            if found.iter().any(|f| f.sheet.id == sheet.id && f.at != at) {
                continue;
            }
            found.extend(sets(sheet, &record.cells).into_iter().map(|money| Found { sheet, money, at }));
        }
    }
    let first = found.pop().ok_or(Refusal::UnknownLayout)?;
    if found.is_empty() {
        Ok(first)
    } else {
        Err(Refusal::AmbiguousLayout)
    }
}

/// Which of these rows holds the headings, counted from 0, if they are those of a known export.
pub fn heading_row(records: &[Record]) -> Option<usize> {
    recognise(records).ok().map(|f| f.at)
}

/// The layout of a table, by its headings alone.
pub fn layout_of(bytes: &[u8]) -> Option<&'static str> {
    recognise(&table::head(bytes, ',', 5)).ok().map(|f| f.sheet.id)
}

/// # Errors
/// Why the bytes are not an export that reads and proves.
pub fn read_table(bytes: &[u8]) -> Result<Reading, Refusal> {
    // A table of one tab of an export, or its index: kept, and never read for payments.
    if super::book::mark::in_table(bytes).is_some() {
        return Err(Refusal::OwnExport);
    }
    let looks = |separator| recognise(&table::head(bytes, separator, 5));
    // What is no export is never told what is wrong with it.
    if matches!(looks(','), Err(Refusal::UnknownLayout)) {
        // A spreadsheet program may have saved it with another separator.
        let other = [';', '\t'].into_iter().any(|s| looks(s).is_ok());
        return Err(if other { Refusal::Resaved } else { Refusal::UnknownLayout });
    }
    let records = table::rows(bytes)?;
    let found = recognise(&records)?;
    prove::table(found.sheet.id, found.sheet.proof, walk(&found, records)?)
}

fn blank(record: &Record) -> bool {
    record.cells.iter().all(String::is_empty)
}

fn whole_row(record: &Record, width: usize) -> Region {
    let mut region = cell_region(1, record.number);
    region.right = cell_region(width, record.number).right;
    region
}

/// One row under the heading, its width already checked.
struct Row<'a> {
    heading: &'a [String],
    record: &'a Record,
}

impl Row<'_> {
    /// Where the column is. A heading used here and printed twice says nothing about which is meant.
    fn place(&self, name: &str) -> Result<Option<usize>, Refusal> {
        match places(self.heading, name)[..] {
            [] => Ok(None),
            [at] => Ok(Some(at)),
            [_, again, ..] => Err(Refusal::BadTable(cell_region(again + 1, self.record.number))),
        }
    }

    fn traced<T>(&self, at: usize, value: T) -> Traced<T> {
        Traced { value, text: self.record.cells[at].clone(), region: cell_region(at + 1, self.record.number) }
    }

    fn text(&self, at: usize) -> Traced<String> {
        self.traced(at, self.record.cells[at].clone())
    }

    /// The cell under this heading; blank where there is no such column.
    fn get(&self, name: &str) -> &str {
        places(self.heading, name).first().map_or("", |at| &self.record.cells[*at])
    }

    fn filled(&self, name: &str) -> Result<Option<Traced<String>>, Refusal> {
        Ok(self.place(name)?.filter(|at| !self.record.cells[*at].trim().is_empty()).map(|at| self.text(at)))
    }

    fn day(&self, dates: Dates, name: &str) -> Result<Traced<Date>, Refusal> {
        let at = self.place(name)?.ok_or(Refusal::UnreadRow(whole_row(self.record, self.heading.len())))?;
        let day = day_of(dates, &self.record.cells[at]).ok_or(Refusal::BadDate(cell_region(at + 1, self.record.number)))?;
        Ok(self.traced(at, day))
    }

    fn money(&self, form: Form, name: &str) -> Result<Traced<Money>, Refusal> {
        let at = self.place(name)?.ok_or(Refusal::UnreadRow(whole_row(self.record, self.heading.len())))?;
        let amount = number(form, &self.record.cells[at]).ok_or(Refusal::BadAmount(cell_region(at + 1, self.record.number)))?;
        Ok(self.traced(at, amount))
    }

    /// Refused unless each of these cells is blank.
    fn empty(&self, names: &[&str]) -> Result<(), Refusal> {
        if names.iter().all(|name| self.get(name).is_empty()) {
            Ok(())
        } else {
            Err(Refusal::UnreadRow(whole_row(self.record, self.heading.len())))
        }
    }
}

/// The value with its printed sign turned.
fn turned(amount: Traced<Money>) -> Traced<Money> {
    Traced { value: -amount.value, ..amount }
}

/// The rows under the heading that hold anything, each checked to be as wide as it.
fn body(mut rows: Vec<Record>, width: usize) -> Result<Vec<Record>, Refusal> {
    // An empty line holds nothing and is only counted.
    rows.retain(|r| !(r.cells.len() == 1 && r.cells[0].is_empty()));
    for (n, record) in rows.iter().enumerate() {
        let found = record.cells.len();
        if found != width {
            let short = found < width && n + 1 == rows.len();
            let at = cell_region(found.min(width) + 1, record.number);
            return Err(if short { Refusal::CutShort } else { Refusal::BadTable(at) });
        }
    }
    rows.retain(|r| !blank(r));
    Ok(rows)
}

/// Ids a spreadsheet program has rounded: `3.5E+18`, or every long id ending in zeros.
fn rounded(heading: &[String], rows: &[Record], name: &str) -> bool {
    let rows = || rows.iter().map(|record| Row { heading, record });
    let exponent = |id: &str| {
        id.split_once("E+").is_some_and(|(number, power)| {
            let (whole, part) = number.split_once('.').unwrap_or((number, "0"));
            all_digits(whole) && all_digits(part) && all_digits(power)
        })
    };
    let id = places(heading, name).first().copied();
    let ids = || rows().filter_map(|r| id.map(|at| r.record.cells[at].as_str()));
    let long: Vec<&str> = ids().filter(|id| id.len() >= 16 && all_digits(id)).collect();
    ids().any(exponent) || (!long.is_empty() && long.iter().all(|id| id[15..].bytes().all(|b| b == b'0')))
}

/// His name in the app, from the title rows. Nothing else may stand above the heading.
fn holder(records: &[Record]) -> Result<Traced<String>, Refusal> {
    let mut holder: Option<Traced<String>> = None;
    for record in records.iter().filter(|r| !blank(r)) {
        if record.cells.iter().skip(1).any(|c| !c.is_empty()) {
            return Err(Refusal::UnreadRow(whole_row(record, record.cells.len())));
        }
        let title = &record.cells[0];
        let Some((_, after)) = title.split_once("(@") else { continue };
        let name = after.split_once(')').map(|(name, _)| name).filter(|name| !name.is_empty());
        let name = name.ok_or(Refusal::MissingLabel(Label::Account))?;
        if holder.as_ref().is_some_and(|h| h.value != name) {
            return Err(Refusal::LabelConflict(Label::Account));
        }
        holder = Some(Traced { value: name.to_owned(), text: title.clone(), region: cell_region(1, record.number) });
    }
    holder.ok_or(Refusal::MissingLabel(Label::Account))
}

const BEGINNING: &str = "Beginning Balance";
const ENDING: &str = "Ending Balance";

/// The first and last rows of a monthly export hold its balances and nothing of a transaction.
fn balance(row: &Row, sheet: &Sheet, name: &str, other: &str, label: Label) -> Result<Traced<Money>, Refusal> {
    if row.get(name).is_empty() {
        return Err(Refusal::MissingLabel(label));
    }
    row.empty(&["ID", "Datetime", "Type", "Status", "Amount (total)", "Amount (tip)", "Amount (fee)", other])?;
    Ok(turned(row.money(sheet.balance.unwrap_or(sheet.amount), name)?))
}

/// The names of rows in other currencies that are not conversions, by date and time.
fn partners(heading: &[String], rows: &[Record], sheet: &Sheet) -> HashMap<(String, String), Vec<Option<Traced<String>>>> {
    let mut found: HashMap<_, Vec<_>> = HashMap::new();
    let Some(conversion) = sheet.words.iter().find(|w| matches!(w.1, Word::Conversion)).map(|w| w.0) else {
        return found;
    };
    let abroad = |r: &Row| foreign(r.get("Currency")) && r.get("Type") != conversion;
    for row in rows.iter().map(|record| Row { heading, record }).filter(abroad) {
        let at = (row.get("Date").to_owned(), row.get("Time").to_owned());
        found.entry(at).or_default().push(row.filled("Name").ok().flatten());
    }
    found
}

fn foreign(currency: &str) -> bool {
    currency != "USD" && currency.len() == 3 && currency.bytes().all(|b| b.is_ascii_uppercase())
}

/// Each row is let go as soon as it is read: a large file is not held twice.
fn walk(found: &Found, mut records: Vec<Record>) -> Result<Draft, Refusal> {
    let sheet = found.sheet;
    let month = sheet.proof == Proof::Balanced;
    let mut draft = Draft::default();
    let below = records.split_off(found.at + 1);
    let heading = records.pop().ok_or(Refusal::UnknownLayout)?.cells;
    let mut rows = body(below, heading.len())?;
    let above = &records[..];
    if month {
        draft.holder = Some(holder(above)?);
    } else if let Some(record) = above.iter().find(|r| !blank(r)) {
        return Err(Refusal::UnreadRow(whole_row(record, record.cells.len())));
    }
    if sheet.reference.is_some_and(|name| rounded(&heading, &rows, name)) {
        return Err(Refusal::Resaved);
    }
    let mut closing = None;
    if month {
        if rows.is_empty() {
            return Err(Refusal::MissingLabel(Label::PreviousBalance));
        }
        let first = rows.remove(0);
        let first = Row { heading: &heading, record: &first };
        draft.previous = Some(balance(&first, sheet, BEGINNING, ENDING, Label::PreviousBalance)?);
        closing = Some(rows.pop().ok_or(Refusal::MissingLabel(Label::NewBalance))?);
    }
    let partners = partners(&heading, &rows, sheet);
    // Room for a fee line each, taken once: a list that grows holds itself twice over.
    let each = if found.money.fee.is_some() && !month { 2 } else { 1 };
    draft.lines.reserve_exact(rows.len() * each);
    for record in rows {
        line(&Row { heading: &heading, record: &record }, found, &partners, &mut draft)?;
    }
    if let Some(record) = closing {
        let last = Row { heading: &heading, record: &record };
        draft.new = Some(balance(&last, sheet, ENDING, BEGINNING, Label::NewBalance)?);
    }
    Ok(draft)
}

/// One transaction: a line, with its fee as a second line where the layout says so, or set aside.
fn line(
    row: &Row,
    found: &Found,
    partners: &HashMap<(String, String), Vec<Option<Traced<String>>>>,
    draft: &mut Draft,
) -> Result<(), Refusal> {
    let sheet = found.sheet;
    let month = sheet.proof == Proof::Balanced;
    let whole = whole_row(row.record, row.heading.len());
    if month {
        // A row without an id is nothing this layout prints here.
        if row.get("ID").is_empty() {
            return Err(Refusal::UnreadRow(whole));
        }
        row.empty(&[BEGINNING, ENDING])?;
    }
    let made = row.day(sheet.dates, sheet.date)?;
    let posted = sheet.posted.map(|name| row.day(sheet.dates, name)).transpose()?;
    let word_at = |at: usize| Refusal::UnknownWord(cell_region(at + 1, row.record.number));
    let mut pending = false;
    if let Some((name, known)) = sheet.status {
        let at = row.place(name)?.ok_or(Refusal::UnreadRow(whole))?;
        let status = &row.record.cells[at];
        if !known.contains(&status.as_str()) {
            return Err(word_at(at));
        }
        pending = status == "Pending";
    }
    let mut abroad = None;
    if let Some(name) = sheet.currency {
        let at = row.place(name)?.ok_or(Refusal::UnreadRow(whole))?;
        let currency = &row.record.cells[at];
        // Only a running export proves the rows of another currency that it sets aside.
        if currency != "USD" {
            if sheet.proof != Proof::Running || !foreign(currency) {
                return Err(word_at(at));
            }
            abroad = Some(currency.clone());
        }
    }

    let amount = row.money(sheet.amount, found.money.amount)?;
    let fee = match (found.money.fee, sheet.fee) {
        // Left blank where there is none, except where the running balance has every cell filled.
        (Some(name), Some(form)) if sheet.proof == Proof::Running || !row.get(name).is_empty() => Some(row.money(form, name)?),
        _ => None,
    };
    let fee = fee.filter(|f| f.value != Money::ZERO);
    let fee_value = fee.as_ref().map_or(Money::ZERO, |f| f.value);
    let mut net = amount.value;
    if let (Some(name), Some(form)) = (found.money.net, sheet.net) {
        let total = row.money(form, name)?;
        if amount.value.checked_add(fee_value).ok_or(Refusal::Overflow)? != total.value {
            return Err(Refusal::RowSum(total.region));
        }
        net = total.value;
    }
    if sheet.proof == Proof::Running {
        let balance = row.money(sheet.balance.unwrap_or(sheet.amount), "Balance")?;
        draft.steps.push(Step { currency: abroad.clone().unwrap_or_else(|| "USD".to_owned()), net, balance });
    }
    if abroad.is_some() || (amount.value == Money::ZERO && fee_value == Money::ZERO) {
        draft.set_aside.push(whole);
        return Ok(());
    }

    let printed = amount.value;
    let amount = turned(amount);
    let by_sign = if amount.value < Money::ZERO { Kind::Received } else { Kind::Paid };
    let kind_word = sheet.kind.map_or("", |name| row.get(name));
    let word = sheet.words.iter().find(|w| is(kind_word, w.0)).map(|w| w.1);
    let partner = match word {
        Some(Word::Conversion) => partners
            .get(&(row.get("Date").to_owned(), row.get("Time").to_owned()))
            .filter(|found| found.len() == 1)
            .map(|found| found[0].clone()),
        _ => None,
    };
    let kind = match (sheet.kind, word) {
        (None, _) => by_sign,
        (_, Some(Word::Transfer)) => Kind::Transfer,
        (_, Some(Word::Hold)) => Kind::Hold,
        _ if pending => Kind::Pending,
        (_, Some(Word::Payment)) => by_sign,
        (_, Some(Word::Conversion)) if partner.is_some() => by_sign,
        (_, Some(Word::Is(kind))) => kind,
        _ => Kind::Other,
    };

    let mut description = Vec::new();
    let goes_out = printed < Money::ZERO;
    let describe: &[&str] = match (month, kind, goes_out) {
        (false, _, _) => sheet.describe,
        (true, Kind::Transfer, _) => &["Type", "Destination"],
        (true, _, true) => &["To", "Note"],
        (true, _, false) => &["From", "Note"],
    };
    let mut partner = partner.flatten();
    for name in describe {
        description.extend(row.filled(name)?);
        // The other half's name stands after the row's own.
        description.extend(partner.take());
        if sheet.first_only && !description.is_empty() {
            break;
        }
    }
    // The cell that names who paid: the source when money goes out, the destination when it comes in.
    let through = if month {
        let cell = row.filled(if goes_out { "Funding Source" } else { "Destination" })?;
        cell.filter(|c| !c.value.trim_end().ends_with(" balance"))
    } else {
        let ending = |c: &Traced<String>| {
            c.value.rsplit_once(' ').is_some_and(|(_, last)| fixed(last, 4).is_some())
        };
        match sheet.account {
            Some(name) => row.filled(name)?.filter(ending),
            None => None,
        }
    };
    let reference = match sheet.reference {
        Some(name) => row.filled(name)?,
        None => None,
    };
    let (fee_line, inside) = if month { (None, fee.map(turned)) } else { (fee.map(turned), None) };
    let line = Line {
        kind,
        made: Some(made),
        posted,
        description,
        amount,
        reference,
        merchant_code: None,
        card: None,
        through,
        fee: inside,
    };
    draft.lines.push(line.clone());
    if let Some(amount) = fee_line {
        // Money that has not moved, or is only held, has no fee that has.
        let kind = if matches!(line.kind, Kind::Pending | Kind::Hold) { line.kind } else { Kind::Fee };
        draft.lines.push(Line { kind, amount, ..line });
    }
    Ok(())
}
