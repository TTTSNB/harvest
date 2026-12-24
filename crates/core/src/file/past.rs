//! Rows of past workbooks against payments, and what they teach (`docs/specs/W2-workbooks.md`
//! section 5). Pure: plain structs in, plain structs out, the same whatever order they come in.
//!
//! A wrong pair teaches a wrong category for every payment of a shop, while a missed one costs one
//! suggestion. So wherever two answers are possible, the row stays open.
//!
//! No type here shows a text or an amount in its `Debug`.
use super::{
    history::{Past, Side},
    merchant::{self, Key},
};
use crate::{
    model::ids::{AccountId, CategoryId, DocumentId, TransactionId},
    money::Money,
    read::{
        book::{PastRow, Sort},
        Date,
    },
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fmt,
};

/// How far a charge may be from the day of its row.
const DAYS: i64 = 5;
/// A word that agrees with so many merchants, or stands in so many names, says nothing.
const EVERYWHERE: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RowId {
    pub document: DocumentId,
    pub sheet: u32,
    pub row: u32,
    pub column: u32,
}

/// A row of a workbook in use. `year` is the one he gave the workbook.
#[derive(Clone)]
pub struct Row<'a> {
    pub id: RowId,
    pub year: i32,
    pub row: &'a PastRow,
}

/// A charge a row may be. `texts` are all that its papers print of it and `keys` the
/// [`merchant::key`] of each that has one, which the ledger has read already: reading 12,000 texts
/// again would take longer than all of the join may. `merchant` is the ledger's.
pub struct Payment {
    pub id: TransactionId,
    pub account: AccountId,
    pub day: Date,
    pub amount: Money,
    pub texts: Vec<String>,
    pub keys: Vec<Key>,
    pub merchant: u32,
}

/// Endings of accounts and of cards.
pub struct Known {
    pub endings: Vec<(String, AccountId)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Joined {
    /// The charges it paid: one, or as many as the row says times.
    To(Vec<TransactionId>),
    Open { two_headings: bool },
    /// Left over from the workbook of the year before.
    Carried,
    Unmatched,
}

/// A text in capitals without accents and apostrophes, as words are compared.
fn folded(text: &str) -> String {
    let capitals = text.to_uppercase();
    let kept = capitals.chars().filter(|c| !matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{2bc}'));
    kept.filter_map(merchant::plain).collect()
}

/// The form in which two headings, or two names, are the same: without capitals, accents, spaces
/// and punctuation, with `&` read as `and`.
pub fn compared(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_uppercase).filter_map(merchant::plain) {
        match c {
            '&' => out.push_str("AND"),
            c if c.is_alphanumeric() => out.push(c),
            _ => {}
        }
    }
    out
}

/// The first five letters of each word of four or more, all four of a shorter one.
fn stems(text: &str) -> BTreeSet<String> {
    let text = folded(text);
    let words = text.split(|c: char| !c.is_alphabetic()).filter(|w| w.chars().count() >= 4);
    words.map(|w| w.chars().take(5).collect()).collect()
}

/// A stem as one number: five characters of 21 bits each, at most.
fn packed(stem: impl Iterator<Item = char>) -> u128 {
    stem.fold(0, |all, c| all << 21 | u128::from(u32::from(c)))
}

/// Adds which of the `wanted` stems stand in a text at the beginning of one of its words, read on
/// from there without its spaces. `chars` is only a buffer.
fn stems_in(text: &str, wanted: &[(u128, u32)], chars: &mut Vec<char>, found: &mut Vec<u32>) {
    chars.clear();
    for c in text.chars() {
        // Most of a bank text needs no table.
        if c.is_ascii() {
            chars.extend((c != '\'').then(|| c.to_ascii_uppercase()));
        } else {
            let capitals = c.to_uppercase().filter(|c| !matches!(c, '\u{2018}' | '\u{2019}' | '\u{2bc}'));
            chars.extend(capitals.filter_map(merchant::plain));
        }
    }
    for start in 0..chars.len() {
        if !chars[start].is_alphanumeric() || start > 0 && chars[start - 1].is_alphanumeric() {
            continue;
        }
        let mut stem = 0;
        for (n, c) in chars[start..].iter().filter(|c| !c.is_whitespace()).take(5).enumerate() {
            stem = stem << 21 | u128::from(u32::from(*c));
            if n >= 3 {
                found.extend(wanted.binary_search_by_key(&stem, |w| w.0).ok().map(|i| wanted[i].1));
            }
        }
    }
}

/// One payment as a workbook writes it: a row, or the same row on several sheets.
struct Unit {
    /// Places in the rows given, the lowest id first.
    rows: Vec<usize>,
    two_headings: bool,
}

/// The rows that are payments with a name. Rows of one workbook with the same name, amount and day
/// on different sheets are one; the lines of one sheet are as many payments as they are. The units
/// come in no order: nothing that follows may depend on it.
fn units(rows: &[Row<'_>]) -> Vec<Unit> {
    // Names and headings repeat, so each is brought to its compared form once.
    let mut plain: HashMap<&str, String> = HashMap::new();
    let mut groups: HashMap<_, Vec<usize>> = HashMap::new();
    for (i, r) in rows.iter().enumerate() {
        let Some(name) = r.row.name.as_deref().filter(|_| r.row.sort == Sort::Payment) else { continue };
        let name = plain.entry(name).or_insert_with(|| compared(name)).clone();
        let day = r.row.day.map(|d| (d.year, d.month, d.day));
        groups.entry((&r.id.document, name, r.row.amount, day)).or_default().push(i);
    }
    let mut out = Vec::with_capacity(rows.len());
    for mut group in groups.into_values() {
        if let [only] = group[..] {
            out.push(Unit { rows: vec![only], two_headings: false });
            continue;
        }
        group.sort_by(|&a, &b| rows[a].id.cmp(&rows[b].id));
        let sheets: BTreeSet<u32> = group.iter().map(|&i| rows[i].id.sheet).collect();
        let headings: BTreeSet<String> = group.iter().map(|&i| compared(&rows[i].row.heading)).collect();
        let two_headings = sheets.len() > 1 && headings.len() > 1;
        // The n-th such line of each sheet is the n-th payment.
        let mut on_sheet: BTreeMap<_, usize> = BTreeMap::new();
        let mut merged: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for i in group {
            let r = rows[i].row;
            let like = (r.times, &r.paid_with, &r.day_text);
            let n = on_sheet.entry((rows[i].id.sheet, like)).or_default();
            merged.entry((like, *n)).or_default().push(i);
            *n += 1;
        }
        out.extend(merged.into_values().map(|rows| Unit { rows, two_headings }));
    }
    out
}

/// What the text of a row and a charge can agree in: a key on one account, or the stem of a word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Token {
    Key(u32),
    Stem(u32),
}

/// Whether a text can only be the bank's: a star, or a number of three digits or more.
fn looks_like_bank(text: &str) -> bool {
    let mut digits = 0;
    text.chars().any(|c| {
        digits = if c.is_ascii_digit() { digits + 1 } else { 0 };
        c == '*' || digits == 3
    })
}

/// What each unit's name can agree in, and what each charge holds. Bank text agrees by its key
/// only, his own words by a word only.
fn tokens(rows: &[Row<'_>], units: &[Unit], charges: &[Payment]) -> (Vec<Vec<Token>>, Vec<Vec<Token>>) {
    // The words of each workbook's names, and in how many different names each stands.
    let mut in_names: HashMap<(&DocumentId, u32), usize> = HashMap::new();
    // Names repeat from line to line and from year to year: each is read once.
    let mut words: HashMap<&str, (String, Vec<u32>)> = HashMap::new();
    let mut seen = HashSet::new();
    let mut wanted: HashMap<u128, u32> = HashMap::new();
    for r in rows {
        let Some(name) = r.row.name.as_deref() else { continue };
        let (plain, ids) = words.entry(name).or_insert_with(|| {
            let ids = stems(name).into_iter().map(|stem| {
                let next = wanted.len() as u32;
                *wanted.entry(packed(stem.chars())).or_insert(next)
            });
            (compared(name), ids.collect())
        });
        for &id in ids.iter() {
            if seen.insert((&r.id.document, id, plain.clone())) {
                *in_names.entry((&r.id.document, id)).or_default() += 1;
            }
        }
    }

    // Each key once for each account.
    let mut keys: Vec<(&AccountId, &Key)> = Vec::new();
    let mut ids: HashMap<(&AccountId, &Key), u32> = HashMap::new();
    let mut merchants: Vec<HashSet<u32>> = vec![HashSet::new(); wanted.len()];
    let mut sorted: Vec<(u128, u32)> = wanted.iter().map(|(&stem, &id)| (stem, id)).collect();
    sorted.sort_unstable();
    let (mut chars, mut found) = (Vec::new(), Vec::new());
    let held: Vec<Vec<Token>> = charges
        .iter()
        .map(|c| {
            found.clear();
            for text in &c.texts {
                stems_in(text, &sorted, &mut chars, &mut found);
            }
            found.sort_unstable();
            found.dedup();
            for &s in &found {
                if merchants[s as usize].len() < EVERYWHERE {
                    merchants[s as usize].insert(c.merchant);
                }
            }
            let mut of: Vec<Token> = found.iter().map(|&s| Token::Stem(s)).collect();
            for key in &c.keys {
                let next = keys.len() as u32;
                let id = *ids.entry((&c.account, key)).or_insert_with(|| {
                    keys.push((&c.account, key));
                    next
                });
                if !of.contains(&Token::Key(id)) {
                    of.push(Token::Key(id));
                }
            }
            of
        })
        .collect();

    // Two keys that are alike share a word, so only those are compared.
    let mut with_word: HashMap<&str, Vec<u32>> = HashMap::new();
    let mut of_account: HashMap<&AccountId, Vec<Key>> = HashMap::new();
    for (id, &(account, key)) in keys.iter().enumerate() {
        for word in key.as_str().split(' ') {
            with_word.entry(word).or_default().push(id as u32);
        }
        of_account.entry(account).or_default().push(key.clone());
    }
    let common: HashMap<&AccountId, Vec<Vec<String>>> =
        of_account.into_iter().map(|(account, keys)| (account, merchant::common(&keys))).collect();
    let matches = |mine: &Key| -> Vec<Token> {
        // What stands before a star took the card and is no part of a name: `SQ` alone would
        // bring every shop of one processor.
        let words: Vec<&str> = mine.as_str().split(' ').collect();
        let star = words.iter().position(|w| *w == "*").filter(|s| s + 1 < words.len());
        let named = &words[star.map_or(0, |s| s + 1)..];
        let near: HashSet<u32> =
            named.iter().filter(|w| **w != "*").filter_map(|w| with_word.get(w)).flatten().copied().collect();
        let alike = |id: &u32| {
            let (account, key) = keys[*id as usize];
            mine == key || merchant::alike(mine, key, &common[account])
        };
        near.into_iter().filter(alike).map(Token::Key).collect()
    };

    let mut of_name: HashMap<(&DocumentId, &str), Vec<Token>> = HashMap::new();
    let mut bank: HashMap<&str, Vec<Token>> = HashMap::new();
    let names = units
        .iter()
        .map(|u| {
            let r = &rows[u.rows[0]];
            let name = r.row.name.as_deref().unwrap_or_default();
            if let Some(known) = of_name.get(&(&r.id.document, name)) {
                return known.clone();
            }
            let found = bank.entry(name).or_insert_with(|| merchant::key(name).map(|k| matches(&k)).unwrap_or_default());
            if !found.is_empty() || looks_like_bank(name) {
                return found.clone();
            }
            let ids = words.get(name).map(|w| w.1.as_slice()).unwrap_or_default();
            let told = ids.iter().filter_map(|&id| {
                let few_names = in_names.get(&(&r.id.document, id)).is_none_or(|&n| n < EVERYWHERE);
                (few_names && merchants[id as usize].len() < EVERYWHERE).then_some(Token::Stem(id))
            });
            let told: Vec<Token> = told.collect();
            of_name.insert((&r.id.document, name), told.clone());
            told
        })
        .collect();
    (names, held)
}

/// The day of each unit as its workbook's year takes it, where it lies in that year. In a workbook
/// whose days are mostly of its year, a day of the year after is a slip of the pen.
fn days_of(rows: &[Row<'_>], units: &[Unit]) -> Vec<Option<i64>> {
    let mut days: HashMap<&DocumentId, (usize, usize)> = HashMap::new();
    for r in rows {
        if let Some(day) = r.row.day {
            let count = days.entry(&r.id.document).or_default();
            count.0 += usize::from(day.year == r.year);
            count.1 += 1;
        }
    }
    units
        .iter()
        .map(|u| {
            let r = &rows[u.rows[0]];
            let mut day = r.row.day?;
            let mostly = days.get(&r.id.document).is_some_and(|&(own, all)| 2 * own > all);
            if mostly && day.year == r.year + 1 {
                // 29 February has none.
                day = Date::new(r.year, day.month, day.day).unwrap_or(day);
            }
            (day.year == r.year).then(|| day.number())
        })
        .collect()
}

/// How many of `claims` want each charge.
fn wanted_by<'a>(charges: usize, claims: impl Iterator<Item = &'a Vec<usize>>) -> Vec<u32> {
    let mut out = vec![0; charges];
    for &c in claims.flatten() {
        out[c] += 1;
    }
    out
}

/// The rules of the plan, each over all units: by day, by year, n times. A unit with two headings
/// claims its charges like any other and never gets one.
fn pair(rows: &[Row<'_>], units: &[Unit], charges: &[Payment], known: &Known) -> Vec<(Vec<usize>, bool)> {
    let (names, held) = tokens(rows, units, charges);
    let days = days_of(rows, units);
    // Which charges of a year hold an amount and a token: sorted, to be searched.
    let mut with: Vec<((i32, Money, Token), usize)> = Vec::new();
    for (n, (c, tokens)) in charges.iter().zip(held).enumerate() {
        with.extend(tokens.into_iter().map(|token| ((c.day.year, c.amount, token), n)));
    }
    with.sort_unstable();
    let mut accounts: HashMap<&str, Vec<&AccountId>> = HashMap::new();
    for (ending, account) in &known.endings {
        accounts.entry(ending).or_default().push(account);
    }
    // Every charge of the year that could be the unit's by amount, account and name.
    let matches: Vec<Vec<usize>> = units
        .iter()
        .zip(&names)
        .map(|(u, tokens)| {
            let r = &rows[u.rows[0]];
            let named: Vec<&AccountId> =
                r.row.paid_with.iter().filter_map(|e| accounts.get(e.as_str())).flatten().copied().collect();
            let mut found: Vec<usize> = Vec::new();
            for &token in tokens {
                let key = (r.year, r.row.amount, token);
                let from = with.partition_point(|w| w.0 < key);
                found.extend(with[from..].iter().take_while(|w| w.0 == key).map(|w| w.1));
            }
            found.sort_unstable();
            found.dedup();
            found.retain(|&c| named.is_empty() || named.contains(&&charges[c].account));
            found
        })
        .collect();
    let once: Vec<bool> = units.iter().map(|u| rows[u.rows[0]].row.times == 1).collect();
    // What each unit's own rule looks at.
    let own: Vec<Vec<usize>> = (0..units.len())
        .map(|u| match days[u] {
            Some(day) if once[u] => {
                let near = |c: &usize| (charges[*c].day.number() - day).abs() <= DAYS;
                matches[u].iter().copied().filter(near).collect()
            }
            _ => matches[u].clone(),
        })
        .collect();

    let mut joined: Vec<Vec<usize>> = vec![Vec::new(); units.len()];
    let mut taken = vec![false; charges.len()];
    let dated = |u: usize| once[u] && days[u].is_some();
    // By day, then by year. In the second turn the dated rows that are still open claim too.
    for by_day in [true, false] {
        let open: Vec<Vec<usize>> = (0..units.len())
            .map(|u| {
                let claims = once[u] && joined[u].is_empty() && (dated(u) || !by_day);
                if claims { own[u].iter().copied().filter(|&c| !taken[c]).collect() } else { Vec::new() }
            })
            .collect();
        let claims = wanted_by(charges.len(), open.iter());
        for u in 0..units.len() {
            if units[u].two_headings || dated(u) != by_day {
                continue;
            }
            if let [c] = open[u][..] {
                if claims[c] == 1 {
                    joined[u] = vec![c];
                    taken[c] = true;
                }
            }
        }
    }
    // n times: exactly n such charges in the year, all free, and no other row for any of them.
    let open: Vec<Vec<usize>> = (0..units.len())
        .map(|u| if joined[u].is_empty() { matches[u].iter().copied().filter(|&c| !taken[c]).collect() } else { Vec::new() })
        .collect();
    let claims = wanted_by(charges.len(), open.iter());
    for u in 0..units.len() {
        let times = rows[units[u].rows[0]].row.times as usize;
        let all_free = open[u].len() == times && matches[u].len() == times;
        if !once[u] && !units[u].two_headings && all_free && open[u].iter().all(|&c| claims[c] == 1) {
            joined[u] = open[u].clone();
        }
    }
    joined.into_iter().zip(own).map(|(j, o)| (j, !o.is_empty())).collect()
}

/// Marks the rows that the workbook of the year before has too: the same heading, name, amount,
/// how often and day text.
fn carried(rows: &[Row<'_>], out: &mut [Joined]) {
    // Few rows share the numbers, so the texts are compared only then.
    let mut like: HashMap<(i32, Money, u32, Option<&str>), Vec<&PastRow>> = HashMap::new();
    for r in rows {
        like.entry((r.year, r.row.amount, r.row.times, r.row.day_text.as_deref())).or_default().push(r.row);
    }
    let texts = |r: &PastRow| (compared(&r.heading), r.name.as_deref().map(compared));
    for (r, answer) in rows.iter().zip(out) {
        if r.row.sort != Sort::Payment || matches!(answer, Joined::To(_)) {
            continue;
        }
        let before = like.get(&(r.year - 1, r.row.amount, r.row.times, r.row.day_text.as_deref()));
        let Some(before) = before else { continue };
        let mine = texts(r.row);
        if before.iter().any(|b| texts(b) == mine) {
            *answer = Joined::Carried;
        }
    }
}

/// One answer for each row, in the order given. `charges` are those a row may be, of all years;
/// a row that is no payment is `Unmatched`.
pub fn join(rows: &[Row<'_>], charges: &[Payment], known: &Known) -> Vec<Joined> {
    let units = units(rows);
    let mut out = vec![Joined::Unmatched; rows.len()];
    for (u, (paid, had_one)) in units.iter().zip(pair(rows, &units, charges, known)) {
        let answer = if !paid.is_empty() {
            let mut ids: Vec<TransactionId> = paid.into_iter().map(|c| charges[c].id.clone()).collect();
            ids.sort();
            Joined::To(ids)
        } else if u.two_headings {
            Joined::Open { two_headings: true }
        } else if had_one {
            Joined::Open { two_headings: false }
        } else {
            continue;
        };
        for &i in &u.rows {
            out[i] = answer.clone();
        }
    }
    carried(rows, &mut out);
    out
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum LabelId {
    /// A joined payment.
    Charge(TransactionId),
    /// A row that only has the merchant key of a shop on his papers.
    Row(RowId),
}

/// What one payment of a workbook says of a shop. It has no amount, so none can reach a figure.
#[derive(Clone, PartialEq, Eq)]
pub struct Label {
    pub id: LabelId,
    pub merchant: u32,
    pub year: i32,
    pub text: String,
    pub category: CategoryId,
}

impl fmt::Debug for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Label({:?}, merchant {}, {})", self.id, self.merchant, self.year)
    }
}

/// A shop his workbooks file.
#[derive(Clone, PartialEq, Eq)]
pub struct Shop {
    pub merchant: u32,
    /// The text most of its labels have.
    pub name: String,
    /// With the number of labels, the most first.
    pub business: Vec<(CategoryId, u32)>,
    pub years: Vec<i32>,
}

impl fmt::Debug for Shop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Shop(merchant {}, {} categories)", self.merchant, self.business.len())
    }
}

/// The labels of all workbooks in use.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Labels {
    /// By id.
    all: Vec<Label>,
    of_merchant: HashMap<u32, Vec<usize>>,
    shops: Vec<Shop>,
}

impl fmt::Debug for Labels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Labels({} labels, {} shops)", self.all.len(), self.shops.len())
    }
}

impl Labels {
    /// `joined` is what [`join`] said of these rows; `headings` holds the category of each heading
    /// he has answered, by its [`compared`] form.
    pub fn new(rows: &[Row<'_>], joined: &[Joined], charges: &[Payment], headings: &BTreeMap<String, CategoryId>) -> Labels {
        let mut of_key: HashMap<&Key, Option<u32>> = HashMap::new();
        let mut merchant_of: HashMap<&TransactionId, u32> = HashMap::new();
        for c in charges {
            merchant_of.insert(&c.id, c.merchant);
            for key in &c.keys {
                // None: a key of two merchants names neither.
                let only = of_key.entry(key).or_insert(Some(c.merchant));
                *only = only.filter(|&m| m == c.merchant);
            }
        }
        let mut all = Vec::new();
        let mut of_name: HashMap<&str, Option<u32>> = HashMap::new();
        let mut of_heading: HashMap<&str, Option<&CategoryId>> = HashMap::new();
        for u in units(rows) {
            let r = &rows[u.rows[0]];
            let heading = r.row.heading.as_str();
            let answered = of_heading.entry(heading).or_insert_with(|| headings.get(&compared(heading)));
            let Some(category) = *answered else { continue };
            let text = r.row.name.clone().unwrap_or_default();
            let label = |id, merchant| Label { id, merchant, year: r.year, text: text.clone(), category: category.clone() };
            match &joined[u.rows[0]] {
                Joined::To(ids) => {
                    let each = ids.iter().filter_map(|t| Some(label(LabelId::Charge(t.clone()), *merchant_of.get(t)?)));
                    all.extend(each);
                }
                Joined::Open { two_headings: false } | Joined::Unmatched => {
                    let name = r.row.name.as_deref().unwrap_or_default();
                    let merchant = *of_name
                        .entry(name)
                        .or_insert_with(|| merchant::key(name).and_then(|k| of_key.get(&k).copied().flatten()));
                    all.extend(merchant.map(|m| label(LabelId::Row(r.id.clone()), m)));
                }
                Joined::Open { two_headings: true } | Joined::Carried => {}
            }
        }
        all.sort_by(|a, b| a.id.cmp(&b.id));
        let mut of_merchant: HashMap<u32, Vec<usize>> = HashMap::new();
        for (n, l) in all.iter().enumerate() {
            of_merchant.entry(l.merchant).or_default().push(n);
        }
        let mut shops: Vec<(usize, Shop)> = of_merchant
            .iter()
            .map(|(&merchant, of)| (of.len(), shop(merchant, of.iter().map(|&n| &all[n]))))
            .collect();
        shops.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| (&a.1.name, a.1.merchant).cmp(&(&b.1.name, b.1.merchant))));
        let shops = shops.into_iter().map(|s| s.1).collect();
        Labels { all, of_merchant, shops }
    }

    pub fn all(&self) -> &[Label] {
        &self.all
    }

    /// What a suggestion for this merchant takes from the workbooks, without the charges he has
    /// filed himself: one purchase would count twice.
    pub fn of(&self, merchant: u32, filed: &dyn Fn(&TransactionId) -> bool) -> Vec<Past> {
        let of = self.of_merchant.get(&merchant).map(Vec::as_slice).unwrap_or_default();
        of.iter()
            .map(|&n| &self.all[n])
            .filter(|l| !matches!(&l.id, LabelId::Charge(t) if filed(t)))
            .map(|l| Past { year: l.year, text: l.text.clone(), side: Side::Business(l.category.clone()) })
            .collect()
    }

    /// The shop with the most labels first.
    pub fn shops(&self) -> &[Shop] {
        &self.shops
    }
}

fn shop<'a>(merchant: u32, labels: impl Iterator<Item = &'a Label>) -> Shop {
    let mut names: BTreeMap<&str, u32> = BTreeMap::new();
    let mut categories: BTreeMap<&CategoryId, u32> = BTreeMap::new();
    let mut years = BTreeSet::new();
    for l in labels {
        *names.entry(&l.text).or_default() += 1;
        *categories.entry(&l.category).or_default() += 1;
        years.insert(l.year);
    }
    // Of texts as frequent, the first in order.
    let name = names.iter().rev().max_by_key(|n| n.1).map(|n| (*n.0).to_owned()).unwrap_or_default();
    let mut business: Vec<(CategoryId, u32)> = categories.into_iter().map(|(c, n)| (c.clone(), n)).collect();
    business.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    Shop { merchant, name, business, years: years.into_iter().collect() }
}
