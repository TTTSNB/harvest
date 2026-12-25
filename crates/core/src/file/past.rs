//! Rows of past workbooks against payments, and what they teach (`docs/specs/W2-workbooks.md`
//! section 5). Pure: plain structs in, plain structs out, the same whatever order they come in.
//!
//! A wrong pair teaches a wrong category for every payment of a shop, while a missed one costs one
//! suggestion. So wherever two answers are possible, the row stays open, and where a rule is a
//! guess it is the narrow one.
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
    hash::{BuildHasherDefault, Hasher},
};

/// How far a charge may be from the day of its row.
const DAYS: i64 = 5;
/// A word that agrees with so many merchants, or stands in so many names, says nothing.
const EVERYWHERE: usize = 10;
/// More rows than this in the workbooks, or more charges: nothing is joined. The plan's budget is
/// 6,000 rows and 12,000 charges; this is about eight times that.
const MOST_ROWS: usize = 50_000;
const MOST_CHARGES: usize = 100_000;
/// A row that could be this many charges, or more, is open and keeps none of them.
const CROWD: usize = 64;
/// His words shorter than this say nothing, and longer ones are not looked for.
const SHORTEST: usize = 4;
const LONGEST: usize = 40;
/// Rounds in which refused picks may take their excuses with them; what is not settled by then is Open.
const ROUNDS: usize = 16;
/// How many words of a charge are read on as one.
const RUN: usize = 3;

/// For maps whose keys are numbers of our own making: nothing a file chooses reaches them.
#[derive(Default)]
struct Numbers(u64);

impl Hasher for Numbers {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.write_u64(u64::from(b));
        }
    }
    fn write_u32(&mut self, n: u32) {
        self.write_u64(u64::from(n));
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

type Quick<K, V> = HashMap<K, V, BuildHasherDefault<Numbers>>;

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

/// One text a charge's papers print, with its [`merchant::key`]. The key is made with the text or
/// handed over with it, so that a text with words cannot be left without one by mistake.
#[derive(Clone, PartialEq, Eq)]
pub struct Text {
    text: String,
    key: Option<Key>,
}

impl Text {
    /// Reads the key itself.
    pub fn new(text: impl Into<String>) -> Text {
        let text = text.into();
        let key = merchant::key(&text);
        Text { text, key }
    }

    /// The ledger has read the key already (`None` where the text has no word): reading 12,000 texts
    /// again would take longer than all of the join may.
    pub fn known(text: impl Into<String>, key: Option<Key>) -> Text {
        Text { text: text.into(), key }
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    pub fn key(&self) -> Option<&Key> {
        self.key.as_ref()
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Text(..)")
    }
}

/// A charge a row may be. `texts` are all that its papers print of it. `merchant` is the ledger's.
pub struct Payment {
    pub id: TransactionId,
    pub account: AccountId,
    pub day: Date,
    pub amount: Money,
    pub texts: Vec<Text>,
    pub merchant: u32,
    /// `false`: seen only. A payment that is held, pending, a side of a pair or another company's
    /// cannot be a row's, but it can lie nearer to a row than the payment that is, and it can stand
    /// on the day and amount of a payment that would prove a name. It is never joined.
    pub may_be: bool,
}

/// Endings of accounts and of cards.
pub struct Known {
    pub endings: Vec<(String, AccountId)>,
}

/// What [`join`] says of one row. A row on two sheets that is one payment gets the same answer twice:
/// equal answers of one unit are one payment, which a caller that counts must know.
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

/// His words that can agree with a charge: the whole of each word of four letters or more.
fn whole_words(text: &str) -> Vec<String> {
    let text = folded(text);
    let words = text.split(|c: char| !c.is_alphabetic());
    let mut all: Vec<&str> = words.filter(|w| (SHORTEST..=LONGEST).contains(&w.chars().count())).collect();
    all.sort_unstable();
    all.dedup();
    all.into_iter().map(str::to_owned).collect()
}

/// The words of one text of a charge, in capitals without accents or apostrophes, and where two of
/// them are only a space apart.
#[derive(Default)]
struct Scan {
    text: String,
    /// Each word: where it stands in `text`, and whether only spaces separate it from the next.
    words: Vec<(usize, usize, bool)>,
    run: String,
}

impl Scan {
    fn read(&mut self, text: &str) {
        self.text.clear();
        self.words.clear();
        let mut open: Option<usize> = None;
        let mut spaces = true;
        for c in text.chars() {
            if c.is_ascii() {
                if c != '\'' {
                    self.step(c.to_ascii_uppercase(), c.is_ascii_alphanumeric(), &mut open, &mut spaces);
                }
            } else {
                let capitals = c.to_uppercase().filter(|c| !matches!(c, '\u{2018}' | '\u{2019}' | '\u{2bc}'));
                for f in capitals.filter_map(merchant::plain) {
                    self.step(f, f.is_alphanumeric(), &mut open, &mut spaces);
                }
            }
        }
        if let Some(from) = open {
            self.words.push((from, self.text.len(), false));
        }
    }

    /// One character of the folded text: it is part of a word, or it ends one.
    fn step(&mut self, c: char, in_word: bool, open: &mut Option<usize>, spaces: &mut bool) {
        match (in_word, *open) {
            (true, None) => {
                if let Some(last) = self.words.last_mut() {
                    last.2 = *spaces;
                }
                *open = Some(self.text.len());
            }
            (false, Some(from)) => {
                self.words.push((from, self.text.len(), false));
                *open = None;
                *spaces = c.is_whitespace();
            }
            (false, None) => *spaces &= c.is_whitespace(),
            (true, Some(_)) => {}
        }
        self.text.push(c);
    }

    /// Adds which of the `wanted` words this text holds whole: one word, or up to three that only
    /// spaces separate, read as one. A final S of the charge's word is no part of his (`O'BRIEN'S`).
    fn find(&mut self, wanted: &Wanted, found: &mut Vec<u32>) {
        for from in 0..self.words.len() {
            self.run.clear();
            for at in (from..self.words.len()).take(RUN) {
                let (start, end, joins) = self.words[at];
                self.run.push_str(&self.text[start..end]);
                if self.run.len() > wanted.longest {
                    break;
                }
                wanted.look(&self.run, found);
                if !joins {
                    break;
                }
            }
        }
    }
}

/// The words of his names that a charge can hold, each with a number.
struct Wanted {
    ids: HashMap<String, u32>,
    /// For each first letter, which lengths a word has: most runs are never looked up.
    lengths: [u64; 128],
    longest: usize,
}

impl Default for Wanted {
    fn default() -> Wanted {
        Wanted { ids: HashMap::new(), lengths: [0; 128], longest: 0 }
    }
}

/// A word's place in the table of first letters: the letters of other alphabets share one.
fn first(word: &str) -> usize {
    word.as_bytes().first().map_or(127, |&b| usize::from(b).min(127))
}

impl Wanted {
    fn add(&mut self, word: String) -> u32 {
        let next = self.ids.len() as u32;
        let (len, first) = (word.len(), first(&word));
        let id = *self.ids.entry(word).or_insert(next);
        self.lengths[first] |= 1 << len.min(63);
        self.longest = self.longest.max(len + 1);
        id
    }

    fn may(&self, run: &str) -> bool {
        self.lengths[first(run)] >> run.len().min(63) & 1 == 1
    }

    fn look(&self, run: &str, found: &mut Vec<u32>) {
        if run.len() >= SHORTEST && self.may(run) {
            found.extend(self.ids.get(run));
        }
        if let Some(own) = run.strip_suffix('S') {
            if own.len() >= SHORTEST && self.may(own) {
                found.extend(self.ids.get(own));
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

/// Names and headings repeat, so each is brought to its compared form once and has a number.
struct Forms {
    /// For each row: its name, if it has one, and its heading.
    name: Vec<Option<u32>>,
    heading: Vec<u32>,
    /// Which workbook it is of, numbered from 0 in the order first met.
    document: Vec<u32>,
    documents: usize,
}

impl Forms {
    fn of(rows: &[Row<'_>]) -> Forms {
        let mut numbers: HashMap<String, u32> = HashMap::new();
        let mut seen: HashMap<&str, u32> = HashMap::new();
        let mut number = |text: &'_ str| -> u32 {
            let next = numbers.len() as u32;
            *numbers.entry(compared(text)).or_insert(next)
        };
        let mut name = Vec::with_capacity(rows.len());
        let mut heading = Vec::with_capacity(rows.len());
        let mut document = Vec::with_capacity(rows.len());
        let mut of_document: HashMap<&DocumentId, u32> = HashMap::new();
        let mut last: Option<(&DocumentId, u32)> = None;
        for r in rows {
            document.push(match last {
                Some((d, n)) if d == &r.id.document => n,
                _ => {
                    let next = of_document.len() as u32;
                    let n = *of_document.entry(&r.id.document).or_insert(next);
                    last = Some((&r.id.document, n));
                    n
                }
            });
            name.push(r.row.name.as_deref().map(|n| *seen.entry(n).or_insert_with(|| number(n))));
            heading.push(*seen.entry(r.row.heading.as_str()).or_insert_with(|| number(&r.row.heading)));
        }
        Forms { name, heading, document, documents: of_document.len() }
    }
}

/// The rows that are payments with a name. Rows of one workbook with the same name, amount and day
/// on different sheets are one; the lines of one sheet are as many payments as they are. The units
/// come in no order: nothing that follows may depend on it.
fn units(rows: &[Row<'_>], forms: &Forms) -> Vec<Unit> {
    let mut groups: Quick<_, Vec<usize>> = Quick::default();
    for (i, r) in rows.iter().enumerate() {
        let Some(name) = forms.name[i].filter(|_| r.row.sort == Sort::Payment && r.row.name.is_some()) else { continue };
        let day = r.row.day.map(|d| (d.year, d.month, d.day));
        groups.entry((forms.document[i], name, r.row.amount, day)).or_default().push(i);
    }
    let mut out = Vec::with_capacity(groups.len());
    for mut group in groups.into_values() {
        if let [only] = group[..] {
            out.push(Unit { rows: vec![only], two_headings: false });
            continue;
        }
        group.sort_by(|&a, &b| rows[a].id.cmp(&rows[b].id));
        let sheets: BTreeSet<u32> = group.iter().map(|&i| rows[i].id.sheet).collect();
        let headings: BTreeSet<u32> = group.iter().map(|&i| forms.heading[i]).collect();
        let two_headings = sheets.len() > 1 && headings.len() > 1;
        // The n-th such line of each sheet is the n-th payment. A day written two ways is still one
        // day: its text only tells rows apart that have no day.
        let mut on_sheet: BTreeMap<_, usize> = BTreeMap::new();
        let mut merged: BTreeMap<_, Vec<usize>> = BTreeMap::new();
        for i in group {
            let r = rows[i].row;
            let like = (r.times, &r.paid_with, r.day.is_none().then_some(&r.day_text));
            let n = on_sheet.entry((rows[i].id.sheet, like)).or_default();
            merged.entry((like, *n)).or_default().push(i);
            *n += 1;
        }
        out.extend(merged.into_values().map(|rows| Unit { rows, two_headings }));
    }
    out
}

/// What the text of a row and a charge can agree in: a key on one account, or a whole word.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Token {
    Key(u32),
    Word(u32),
    /// A merchant whose payments his rows proved this name to mean.
    Proved(u32),
}

/// Whether a text can only be the bank's: a star, a number of three digits or more, or several
/// words and no small letter, as it stands on the papers. His own words are written as he writes.
fn looks_like_bank(text: &str) -> bool {
    let (mut letters, mut small) = (0, false);
    let words = text.split(|c: char| !c.is_alphabetic()).filter(|w| !w.is_empty()).count();
    for c in text.chars().filter(|c| c.is_alphabetic()) {
        letters += 1;
        small |= c.is_lowercase();
    }
    if letters > 0 && words >= 2 && !small {
        return true;
    }
    let mut digits = 0;
    text.chars().any(|c| {
        digits = if c.is_ascii_digit() { digits + 1 } else { 0 };
        c == '*' || digits == 3
    })
}

/// The keys of the charges of one account, to find those that a bank text leads or follows.
#[derive(Default)]
struct Account {
    common: Vec<Vec<String>>,
    /// The ids of the keys by the words of their names, all of them.
    whole: HashMap<String, Vec<u32>>,
    /// The same by each leading part of their names that is not the whole.
    leading: HashMap<String, Vec<u32>>,
}

/// A word alone leads only if it is long enough to be a name.
fn long_enough(word: &str) -> bool {
    word.chars().count() >= 6
}

impl Account {
    /// The keys a bank text agrees with: its name and theirs are equal, or the shorter holds all the
    /// words that begin the longer. One word alone only if it has six letters or more.
    fn find(&self, mine: &Key, found: &mut Vec<u32>) {
        let words = merchant::named(mine, &self.common);
        let Some(first) = words.first() else { return };
        let all = words.join(" ");
        found.extend(self.whole.get(&all).into_iter().flatten());
        if words.len() > 1 || long_enough(first) {
            found.extend(self.leading.get(&all).into_iter().flatten());
        }
        let mut part = String::new();
        for (n, word) in words[..words.len() - 1].iter().enumerate() {
            if n > 0 {
                part.push(' ');
            }
            part.push_str(word);
            if n > 0 || long_enough(word) {
                found.extend(self.whole.get(&part).into_iter().flatten());
            }
        }
    }
}

/// What the names of the units and the charges can agree in.
struct Tokens {
    /// For each unit, which of `lists` its name can agree in.
    names: Vec<usize>,
    lists: Vec<Vec<Token>>,
    /// Which token each charge holds, for the charges of an amount and a year that some row has.
    held: Vec<(Token, u32)>,
    /// For each unit: the one merchant its name agrees with over all charges of all years, if there
    /// is exactly one. Only a label comes of it.
    agrees: Vec<Option<u32>>,
}

/// A key, a charge's amount and year, and a token, in one number to be sorted and looked up.
fn code(year: i32, amount: Money, token: Token) -> u128 {
    let (kind, id) = match token {
        Token::Key(id) => (0u128, id),
        Token::Word(id) => (1, id),
        Token::Proved(id) => (2, id),
    };
    // 16 bits of year, 64 of amount, 2 of kind and 32 of number: the amount is turned so that the
    // order of the numbers is that of the amounts.
    let amount = (amount.cents() as u64) ^ (1 << 63);
    u128::from(year as u16) << 98 | u128::from(amount) << 34 | kind << 32 | u128::from(id)
}

/// What each unit's name can agree in, and what each charge holds. Bank text agrees by its key
/// only, his own words by a word only. `keyed` gets, for each name, the merchant its key names: the
/// one merchant of all charges that have that key, on any account.
fn tokens<'r>(
    rows: &[Row<'r>],
    forms: &Forms,
    units: &[Unit],
    charges: &[Payment],
    wanted_by: &Quick<(i32, Money), ()>,
    proved: &Quick<u32, Vec<u32>>,
    keyed: &mut HashMap<&'r str, Option<u32>>,
) -> Tokens {
    // His words, each once for each name, and in how many different names of a workbook each stands.
    let mut wanted = Wanted::default();
    let mut words: HashMap<&str, Vec<u32>> = HashMap::new();
    let mut in_names: Quick<(u32, u32), usize> = Quick::default();
    let mut counted: HashSet<(u32, u32, u32), BuildHasherDefault<Numbers>> = HashSet::default();
    for (i, r) in rows.iter().enumerate() {
        let (Some(name), Some(form)) = (r.row.name.as_deref(), forms.name[i]) else { continue };
        let document = forms.document[i];
        let ids = words.entry(name).or_insert_with(|| whole_words(name).into_iter().map(|w| wanted.add(w)).collect());
        for &id in ids.iter() {
            if counted.insert((document, id, form)) {
                *in_names.entry((document, id)).or_default() += 1;
            }
        }
    }

    // Each key once for each account, and the one merchant of its charges, if it has one.
    let mut keys: Vec<(u32, &Key)> = Vec::new();
    let mut key_merchant: Vec<Option<u32>> = Vec::new();
    let mut ids: HashMap<(u32, &Key), u32> = HashMap::new();
    let mut numbers: HashMap<&AccountId, u32> = HashMap::new();
    let mut last: Option<(&AccountId, u32)> = None;
    // Up to ten merchants of each word, which is as many as it takes to say nothing.
    let mut merchants: Vec<Vec<u32>> = vec![Vec::new(); wanted.ids.len()];
    let mut scan = Scan::default();
    let mut found = Vec::new();
    let mut held: Vec<(Token, u32)> = Vec::new();
    let proved_merchants: HashSet<u32> = proved.values().flatten().copied().collect();
    for (n, c) in charges.iter().enumerate().filter(|(_, c)| c.may_be) {
        found.clear();
        if !wanted.ids.is_empty() {
            for text in &c.texts {
                scan.read(text.as_str());
                scan.find(&wanted, &mut found);
            }
        }
        found.sort_unstable();
        found.dedup();
        for &w in &found {
            let of = &mut merchants[w as usize];
            if of.len() < EVERYWHERE && !of.contains(&c.merchant) {
                of.push(c.merchant);
            }
        }
        let wanted_here = wanted_by.contains_key(&(c.day.year, c.amount));
        if wanted_here {
            held.extend(found.iter().map(|&w| (Token::Word(w), n as u32)));
            if proved_merchants.contains(&c.merchant) {
                held.push((Token::Proved(c.merchant), n as u32));
            }
        }
        let account = match last {
            Some((a, n)) if a == &c.account => n,
            _ => {
                let next = numbers.len() as u32;
                let n = *numbers.entry(&c.account).or_insert(next);
                last = Some((&c.account, n));
                n
            }
        };
        let before = held.len();
        for key in c.texts.iter().filter_map(Text::key) {
            let next = keys.len() as u32;
            let id = *ids.entry((account, key)).or_insert_with(|| {
                keys.push((account, key));
                key_merchant.push(Some(c.merchant));
                next
            });
            // None: a key of two merchants names neither.
            let only = &mut key_merchant[id as usize];
            *only = only.filter(|&m| m == c.merchant);
            if wanted_here && !held[before..].iter().any(|h| h.0 == Token::Key(id)) {
                held.push((Token::Key(id), n as u32));
            }
        }
    }

    let mut of_account: HashMap<u32, Vec<&Key>> = HashMap::new();
    for &(account, key) in &keys {
        of_account.entry(account).or_default().push(key);
    }
    let accounts: Vec<(u32, Account)> = of_account
        .into_iter()
        .map(|(account, of)| {
            let own: Vec<Key> = of.iter().map(|k| (*k).clone()).collect();
            let mut index = Account { common: merchant::common(&own), ..Account::default() };
            for key in of {
                let id = ids[&(account, key)];
                let words = merchant::named(key, &index.common);
                for n in 1..=words.len() {
                    let part = words[..n].join(" ");
                    let table = if n == words.len() { &mut index.whole } else { &mut index.leading };
                    table.entry(part).or_default().push(id);
                }
            }
            (account, index)
        })
        .collect();

    // What a name's own words can agree in: the same for every unit of that name in that workbook.
    let mut lists: Vec<Vec<Token>> = Vec::new();
    // The bank's reading of a name does not depend on the workbook.
    let mut bank: HashMap<&str, usize> = HashMap::new();
    let mut of_name: HashMap<(u32, &str), usize> = HashMap::new();
    let names: Vec<usize> = units
        .iter()
        .map(|u| {
            let r = &rows[u.rows[0]];
            let name = r.row.name.as_deref().unwrap_or_default();
            let document = forms.document[u.rows[0]];
            if let Some(&known) = of_name.get(&(document, name)) {
                return known;
            }
            let strict = *bank.entry(name).or_insert_with(|| {
                let key = merchant::key(name);
                // Of all accounts: the merchant that every charge with this key has.
                let mut of = (0..numbers.len() as u32).filter_map(|a| ids.get(&(a, key.as_ref()?)));
                let first = of.next().map(|&id| key_merchant[id as usize]);
                keyed.insert(name, first.filter(|m| of.all(|&id| key_merchant[id as usize] == *m)).flatten());
                let mut told: Vec<u32> = Vec::new();
                for (account, index) in &accounts {
                    told.extend(key.as_ref().and_then(|k| ids.get(&(*account, k))));
                    if let Some(k) = &key {
                        index.find(k, &mut told);
                    }
                }
                told.sort_unstable();
                told.dedup();
                let told: Vec<Token> = told.into_iter().map(Token::Key).collect();
                lists.push(told);
                lists.len() - 1
            });
            let chosen = if !lists[strict].is_empty() || looks_like_bank(name) {
                strict
            } else {
                let ids = words.get(name).map(Vec::as_slice).unwrap_or_default();
                let told = ids.iter().filter_map(|&id| {
                    let few_names = in_names.get(&(document, id)).is_none_or(|&n| n < EVERYWHERE);
                    (few_names && merchants[id as usize].len() < EVERYWHERE).then_some(Token::Word(id))
                });
                let told: Vec<Token> = told.collect();
                lists.push(told);
                lists.len() - 1
            };
            // What his rows proved the name means agrees too, whichever way the rest was chosen.
            let chosen = match forms.name[u.rows[0]].and_then(|f| proved.get(&f)) {
                Some(merchants) => {
                    let mut list = lists[chosen].clone();
                    list.extend(merchants.iter().map(|&m| Token::Proved(m)));
                    lists.push(list);
                    lists.len() - 1
                }
                None => chosen,
            };
            of_name.insert((document, name), chosen);
            chosen
        })
        .collect();
    // His word, for a label: his name leads the shop's, or the shop's leads his, as bank text has it
    // (one word alone only with six letters, on either side), and every shop that does is one
    // merchant; or his rows proved the name. One common word is no shop.
    let agrees = units
        .iter()
        .map(|u| {
            let name = rows[u.rows[0]].row.name.as_deref().unwrap_or_default();
            let by_text = bank.get(name).and_then(|&list| one_shop(&lists[list], &key_merchant));
            let proved_to = forms.name[u.rows[0]].and_then(|f| proved.get(&f));
            by_text.or_else(|| proved_to.and_then(|m| if let [one] = m[..] { Some(one) } else { None }))
        })
        .collect();
    Tokens { names, lists, held, agrees }
}

/// The one merchant that every key of a list is of, if there is exactly one.
fn one_shop(list: &[Token], key_merchant: &[Option<u32>]) -> Option<u32> {
    let mut one: Option<u32> = None;
    for token in list {
        let Token::Key(id) = token else { continue };
        let m = key_merchant[*id as usize]?;
        if one.is_some_and(|o| o != m) {
            return None;
        }
        one = Some(m);
    }
    one
}

/// The names that his rows prove to mean a merchant (W2-workbooks section 5): at least three of his
/// rows with that name, each with the exact day and amount of a payment of that merchant, which is
/// the only payment of that day and amount he may mean, whatever its name, and the row the only
/// row of that day and amount; the three of at least two amounts; and they are at least half of
/// the dated rows of the name that could be any payment at all, by day and amount: a row whose
/// payment is on no paper counts neither way, so that a missing statement unproves nothing. A row
/// copied from the workbook of the year before counts for nothing. By the number of the name.
/// Nothing the rules do enters: it is worked out once, before them.
fn proof(rows: &[Row<'_>], forms: &Forms, units: &[Unit], charges: &[Payment], named: &[Vec<&AccountId>], steps: &mut usize) -> Quick<u32, Vec<u32>> {
    // More payments than this of one day and amount are too many to be told apart.
    const MANY: usize = 8;
    let copied = copies(rows, forms);
    let mut rows_of: Quick<(Money, i64), u32> = Quick::default();
    let nameless = (0..rows.len()).filter(|&i| rows[i].row.name.is_none() && rows[i].row.sort == Sort::Payment);
    let named_rows = units.iter().map(|u| u.rows[0]);
    for i in named_rows.chain(nameless).filter(|&i| !copied[i]) {
        let r = &rows[i];
        if let Some(day) = r.row.day {
            *rows_of.entry((r.row.amount, day.number())).or_default() += 1;
        }
    }
    let amounts: Quick<Money, ()> = rows_of.keys().map(|k| (k.0, ())).collect();
    let mut paid: Quick<(Money, i64), Vec<usize>> = Quick::default();
    for (n, c) in charges.iter().enumerate().filter(|(_, c)| amounts.contains_key(&c.amount)) {
        let on_day = paid.entry((c.amount, c.day.number())).or_default();
        if on_day.len() < MANY {
            on_day.push(n);
        }
    }
    *steps += units.len() + charges.len();
    let mut by_merchant: BTreeMap<(u32, u32), (u32, BTreeSet<i64>)> = BTreeMap::new();
    // The dated rows of a name that could be any payment at all.
    let mut possible: Quick<u32, u32> = Quick::default();
    for (i, u) in units.iter().enumerate() {
        let r = &rows[u.rows[0]];
        let (Some(day), Some(name), 1, false) = (r.row.day, forms.name[u.rows[0]], r.row.times, copied[u.rows[0]]) else { continue };
        let key = (r.row.amount, day.number());
        let Some(on_day) = paid.get(&key) else { continue };
        let mut mine = on_day.iter().filter(|&&c| named[i].is_empty() || named[i].contains(&&charges[c].account));
        let (first, second) = (mine.next(), mine.next());
        let Some(&c) = first else { continue };
        *possible.entry(name).or_default() += 1;
        if second.is_none() && on_day.len() < MANY && rows_of.get(&key) == Some(&1) && charges[c].may_be {
            let seen = by_merchant.entry((name, charges[c].merchant)).or_default();
            seen.0 += 1;
            seen.1.insert(r.row.amount.cents());
        }
    }
    // The rows that prove, whichever merchant they prove: a shop the bank writes two ways has its rows
    // split between them, and still they are the name's rows.
    let mut proving: Quick<u32, u32> = Quick::default();
    for ((name, _), (count, _)) in &by_merchant {
        *proving.entry(*name).or_default() += count;
    }
    let mut out: Quick<u32, Vec<u32>> = Quick::default();
    for ((name, merchant), (count, amounts)) in by_merchant {
        let share = 2 * proving.get(&name).copied().unwrap_or(0) >= possible.get(&name).copied().unwrap_or(0);
        if count >= 3 && amounts.len() >= 2 && share {
            out.entry(name).or_default().push(merchant);
        }
    }
    out
}

/// The day of each unit as its workbook's year takes it, where it lies in that year. In a workbook
/// whose days are mostly of its year, a day of the year after is a slip of the pen.
fn days_of(rows: &[Row<'_>], forms: &Forms, units: &[Unit]) -> Vec<Option<i64>> {
    let mut days = vec![(0usize, 0usize); forms.documents];
    for (i, r) in rows.iter().enumerate() {
        if let Some(day) = r.row.day {
            let count = &mut days[forms.document[i] as usize];
            count.0 += usize::from(day.year == r.year);
            count.1 += 1;
        }
    }
    units
        .iter()
        .map(|u| {
            let r = &rows[u.rows[0]];
            let mut day = r.row.day?;
            let (own, all) = days[forms.document[u.rows[0]] as usize];
            let mostly = 2 * own > all;
            if mostly && day.year == r.year + 1 {
                // 29 February has none.
                day = Date::new(r.year, day.month, day.day).unwrap_or(day);
            }
            (day.year == r.year).then(|| day.number())
        })
        .collect()
}

/// How many of `claims` want each charge; a charge that a crowded row could be is wanted twice, and
/// so no row gets it.
fn wanted_by<'a>(crowded: &[bool], claims: impl Iterator<Item = &'a Vec<usize>>) -> Vec<u32> {
    let mut out: Vec<u32> = crowded.iter().map(|&c| if c { 2 } else { 0 }).collect();
    for &c in claims.flatten() {
        out[c] += 1;
    }
    out
}

/// What the rules decided, and how much was done to decide it.
struct Paired {
    /// For each unit: the charges it paid, and whether a charge could have been it.
    units: Vec<(Vec<usize>, bool)>,
    /// For each unit: the rule that joined it.
    how: Vec<How>,
    /// For each unit: the one merchant its name agrees with, over all charges.
    agrees: Vec<Option<u32>>,
    steps: usize,
}

/// The rules of the plan, each over all units: by day, by year, n times. A unit with two headings
/// claims its charges like any other and never gets one.
fn pair<'r>(
    rows: &[Row<'r>],
    forms: &Forms,
    units: &[Unit],
    charges: &[Payment],
    known: &Known,
    keyed: &mut HashMap<&'r str, Option<u32>>,
) -> Paired {
    let mut steps = 0;
    // The accounts a row says it was paid with.
    let mut accounts: HashMap<&str, Vec<&AccountId>> = HashMap::new();
    for (ending, account) in &known.endings {
        accounts.entry(ending).or_default().push(account);
    }
    let named: Vec<Vec<&AccountId>> = units
        .iter()
        .map(|u| rows[u.rows[0]].row.paid_with.iter().filter_map(|e| accounts.get(e.as_str())).flatten().copied().collect())
        .collect();
    // Only a charge of an amount and a year that a row has can be a row's.
    let wanted_by_rows: Quick<(i32, Money), ()> =
        units.iter().map(|u| ((rows[u.rows[0]].year, rows[u.rows[0]].row.amount), ())).collect();
    let proved = proof(rows, forms, units, charges, &named, &mut steps);
    let Tokens { names, lists, held, agrees } = tokens(rows, forms, units, charges, &wanted_by_rows, &proved, keyed);
    let days = days_of(rows, forms, units);
    // What the units look for: an amount, a year and a token.
    let looked: HashSet<u128, BuildHasherDefault<Numbers>> = units
        .iter()
        .zip(&names)
        .flat_map(|(u, &list)| lists[list].iter().map(move |&t| code(rows[u.rows[0]].year, rows[u.rows[0]].row.amount, t)))
        .collect();
    // Which charges of a year hold an amount and a token a unit looks for: sorted, to be searched.
    let mut with: Vec<(u128, usize)> = held
        .into_iter()
        .map(|(token, n)| (code(charges[n as usize].day.year, charges[n as usize].amount, token), n as usize))
        .filter(|w| looked.contains(&w.0))
        .collect();
    with.sort_unstable();
    steps += with.len();
    // Every charge of the year that could be the unit's by amount, account and name. A unit that
    // could be a crowd of them is not asked about them one by one: they are marked, and it keeps none.
    let mut crowded = vec![false; units.len()];
    let mut marks = vec![0i32; with.len() + 1];
    let matches: Vec<Vec<usize>> = units
        .iter()
        .zip(&names)
        .enumerate()
        .map(|(u, (unit, &list))| {
            let r = &rows[unit.rows[0]];
            let ranges: Vec<(usize, usize)> = lists[list]
                .iter()
                .map(|&token| {
                    let key = code(r.year, r.row.amount, token);
                    (with.partition_point(|w| w.0 < key), with.partition_point(|w| w.0 <= key))
                })
                .collect();
            steps += ranges.len();
            if ranges.iter().map(|r| r.1 - r.0).sum::<usize>() > CROWD {
                crowded[u] = true;
                for (from, to) in ranges {
                    marks[from] += 1;
                    marks[to] -= 1;
                }
                return Vec::new();
            }
            let named = &named[u];
            let mut found: Vec<usize> = ranges.into_iter().flat_map(|(from, to)| with[from..to].iter().map(|w| w.1)).collect();
            steps += found.len();
            found.sort_unstable();
            found.dedup();
            found.retain(|&c| named.is_empty() || named.contains(&&charges[c].account));
            found
        })
        .collect();
    let mut contested = vec![false; charges.len()];
    let mut inside = 0;
    for (n, w) in with.iter().enumerate() {
        inside += marks[n];
        contested[w.1] |= inside > 0;
    }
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

    // Every payment of an amount that a row has, of any year, by day: to see what lies nearer to a
    // row than the payment its name agrees with. Held, pending and paired payments are there too.
    let row_amounts: Quick<Money, ()> = units.iter().map(|u| (rows[u.rows[0]].row.amount, ())).collect();
    let mut by_amount: Quick<Money, Vec<(i64, usize)>> = Quick::default();
    for (n, c) in charges.iter().enumerate().filter(|(_, c)| row_amounts.contains_key(&c.amount)) {
        by_amount.entry(c.amount).or_default().push((c.day.number(), n));
    }
    for list in by_amount.values_mut() {
        list.sort_unstable();
        steps += list.len();
    }
    // Whether a payment of the row's amount, of any name, that is not `skip` lies within `reach` days
    // of `centre`, and no other row has it. A crowd of them is too many to look at: it says yes.
    let nearer = |u: usize, centre: i64, reach: i64, skip: usize, other_has: &dyn Fn(usize) -> bool, steps: &mut usize| -> bool {
        let r = &rows[units[u].rows[0]];
        let Some(list) = by_amount.get(&r.row.amount) else { return false };
        let from = list.partition_point(|e| e.0 < centre - reach);
        let to = list.partition_point(|e| e.0 <= centre + reach);
        *steps += 2 + (to - from).min(CROWD + 1);
        if to - from > CROWD + 1 {
            return true;
        }
        let may_be = |c: usize| named[u].is_empty() || named[u].contains(&&charges[c].account);
        list[from..to].iter().any(|&(_, c)| c != skip && may_be(c) && !other_has(c))
    };

    let mut joined: Vec<Vec<usize>> = vec![Vec::new(); units.len()];
    let mut how = vec![How::NameAlone; units.len()];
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
        let claims = wanted_by(&contested, open.iter());
        let mut picks: Vec<(usize, usize)> = Vec::new();
        for u in 0..units.len() {
            if units[u].two_headings || crowded[u] || dated(u) != by_day {
                continue;
            }
            if let [c] = open[u][..] {
                if claims[c] == 1 {
                    picks.push((u, c));
                }
            }
        }
        // A payment is taken only if no other of the same amount that the row may be lies nearer to
        // its day, whatever its name, unless that one is another row's: a pick that is kept. By year
        // the same is asked of the row's own day read in the year of the workbook. A pick that is
        // refused owns nothing, so the refusals are made again, all together each round, until none
        // changes; picks that need no excuse are never asked twice. The result depends on no order.
        const NOBODY: u32 = u32::MAX;
        let blocked = |u: usize, c: usize, other_has: &dyn Fn(usize) -> bool, steps: &mut usize| -> bool {
            let r = &rows[units[u].rows[0]];
            // Strictly nearer: an equal distance is no reason to pass a payment over.
            let apart = |day: i64| (charges[c].day.number() - day).abs();
            match days[u] {
                Some(day) => apart(day) > 0 && nearer(u, day, apart(day) - 1, c, other_has, steps),
                None => match r.row.day.and_then(|d| Date::new(r.year, d.month, d.day)) {
                    Some(day) => apart(day.number()) > 0 && nearer(u, day.number(), 0, c, other_has, steps),
                    None => false,
                },
            }
        };
        let mut kept = vec![true; picks.len()];
        let mut owner = vec![NOBODY; charges.len()];
        for &(u, c) in &picks {
            owner[c] = u as u32;
        }
        let mut shaky: Vec<usize> = (0..picks.len()).filter(|&i| blocked(picks[i].0, picks[i].1, &|p| taken[p], &mut steps)).collect();
        let mut rounds = 0;
        while !shaky.is_empty() {
            let refused: Vec<usize> = shaky
                .iter()
                .copied()
                .filter(|&i| {
                    let u = picks[i].0;
                    blocked(u, picks[i].1, &|p| taken[p] || (owner[p] != NOBODY && owner[p] != u as u32), &mut steps)
                })
                .collect();
            if refused.is_empty() {
                break;
            }
            rounds += 1;
            // Not settled in time: every pick that needs an excuse is Open, never a guess.
            let unsettled = rounds >= ROUNDS;
            let drop = if unsettled { shaky.clone() } else { refused };
            for &i in &drop {
                kept[i] = false;
                owner[picks[i].1] = NOBODY;
            }
            if unsettled {
                break;
            }
            shaky.retain(|&i| kept[i]);
        }
        for &(u, c) in picks.iter().zip(&kept).filter(|(_, k)| **k).map(|(p, _)| p) {
            joined[u] = vec![c];
            how[u] = if by_day { How::DayAndName } else { How::NameAlone };
            taken[c] = true;
        }
    }
    // n times: exactly n such charges in the year, all free, of one merchant, and no other row for
    // any of them.
    let open: Vec<Vec<usize>> = (0..units.len())
        .map(|u| if joined[u].is_empty() { matches[u].iter().copied().filter(|&c| !taken[c]).collect() } else { Vec::new() })
        .collect();
    let claims = wanted_by(&contested, open.iter());
    for u in 0..units.len() {
        let times = rows[units[u].rows[0]].row.times as usize;
        let all_free = open[u].len() == times && matches[u].len() == times;
        let one_shop = open[u].windows(2).all(|w| charges[w[0]].merchant == charges[w[1]].merchant);
        if !once[u] && !units[u].two_headings && !crowded[u] && all_free && one_shop && open[u].iter().all(|&c| claims[c] == 1) {
            joined[u] = open[u].clone();
            how[u] = How::Times;
        }
    }
    let units = joined.into_iter().zip(own).zip(crowded).map(|((j, o), crowd)| (j, crowd || !o.is_empty())).collect();
    Paired { units, how, agrees, steps }
}

/// The rows that the workbook of the year before has too: the same heading, name, amount, how often
/// and day text.
fn copies(rows: &[Row<'_>], forms: &Forms) -> Vec<bool> {
    let like = |i: usize, year: i32| (year, rows[i].row.amount, rows[i].row.times, rows[i].row.day_text.as_deref(), forms.heading[i], forms.name[i]);
    let all: HashSet<_> = (0..rows.len()).map(|i| like(i, rows[i].year)).collect();
    (0..rows.len()).map(|i| rows[i].row.sort == Sort::Payment && all.contains(&like(i, rows[i].year - 1))).collect()
}

/// Marks the rows that the workbook of the year before has too.
fn carried(rows: &[Row<'_>], forms: &Forms, out: &mut [Joined]) {
    let copied = copies(rows, forms);
    for (answer, copy) in out.iter_mut().zip(copied) {
        if copy && !matches!(answer, Joined::To(_)) {
            *answer = Joined::Carried;
        }
    }
}

/// What a run knows: the rows in units, their answers, and the merchant each name's key names.
struct Run<'r> {
    units: Vec<Unit>,
    joined: Vec<Joined>,
    /// For each unit, the merchant of each charge it paid, in the order of the ids in its answer.
    paid: Vec<Vec<u32>>,
    /// For each unit: the rule that joined it (meaningless for one that is not joined).
    how: Vec<How>,
    /// For each unit: the one merchant its name agrees with, over all charges of all years.
    agrees: Vec<Option<u32>>,
    keyed: HashMap<&'r str, Option<u32>>,
    steps: usize,
    /// Too much was given: nothing was joined, and no label is made.
    refused: bool,
}

fn run<'r>(rows: &[Row<'r>], charges: &[Payment], known: &Known) -> Run<'r> {
    let forms = Forms::of(rows);
    let units = units(rows, &forms);
    let mut out = vec![Joined::Unmatched; rows.len()];
    let mut keyed = HashMap::new();
    let mut paid = vec![Vec::new(); units.len()];
    if rows.len() > MOST_ROWS || charges.len() > MOST_CHARGES {
        let how = vec![How::NameAlone; units.len()];
        let agrees = vec![None; units.len()];
        return Run { units, joined: out, paid, how, agrees, keyed, steps: 0, refused: true };
    }
    let paired = pair(rows, &forms, &units, charges, known, &mut keyed);
    for (n, (u, (found, had_one))) in units.iter().zip(paired.units).enumerate() {
        let answer = if !found.is_empty() {
            let mut both: Vec<(TransactionId, u32)> = found.into_iter().map(|c| (charges[c].id.clone(), charges[c].merchant)).collect();
            both.sort();
            paid[n] = both.iter().map(|b| b.1).collect();
            Joined::To(both.into_iter().map(|b| b.0).collect())
        } else if u.two_headings {
            Joined::Open { two_headings: true }
        } else if had_one {
            Joined::Open { two_headings: false }
        } else {
            continue;
        };
        if let [only] = u.rows[..] {
            out[only] = answer;
        } else {
            for &i in &u.rows {
                out[i] = answer.clone();
            }
        }
    }
    carried(rows, &forms, &mut out);
    Run { units, joined: out, paid, how: paired.how, agrees: paired.agrees, keyed, steps: paired.steps, refused: false }
}

/// One answer for each row, in the order given. `charges` are those a row may be, of all years: not
/// held, not pending, no side of a pair; `join` trusts the caller. `Payment.amount` is positive for
/// money out, as `PastRow.amount` is, and every `Row.year` is a year he gave. A row that is no
/// payment is `Unmatched`. More than 50,000 rows or 100,000 charges are not joined.
pub fn join(rows: &[Row<'_>], charges: &[Payment], known: &Known) -> Vec<Joined> {
    run(rows, charges, known).joined
}

/// [`join`], and how many things it looked at: a count of work, never of time.
pub fn join_counted(rows: &[Row<'_>], charges: &[Payment], known: &Known) -> (Vec<Joined>, usize) {
    let run = run(rows, charges, known);
    (run.joined, run.steps)
}

/// What the rows say, in one go: their answers and the labels they give. The rows given to both are
/// the same by construction. A heading he said is no cost of the business must be absent from
/// `headings`.
pub fn learn(
    rows: &[Row<'_>],
    charges: &[Payment],
    known: &Known,
    headings: &BTreeMap<String, CategoryId>,
) -> (Vec<Joined>, Labels) {
    let run = run(rows, charges, known);
    let labels = Labels::from_run(rows, &run, headings);
    (run.joined, labels)
}

/// By which rule a label was made, so that each kind can be counted and a suggestion can later
/// be held to the stronger ones. Nothing here decides anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum How {
    /// A row with a day, joined to a payment by day and name.
    DayAndName,
    /// A row without a day, or with one outside the year, joined by name alone.
    NameAlone,
    /// A row that says n times, joined to its n payments.
    Times,
    /// Not joined: its text has the merchant key of a shop on his papers.
    Key,
    /// Not joined: his name agrees with the charges of one merchant, by its words or because his
    /// rows proved it. It teaches the shop only.
    Word,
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
    pub how: How,
}

impl fmt::Debug for Label {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Label({:?}, merchant {}, {}, {:?})", self.id, self.merchant, self.year, self.how)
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
    /// Made by [`learn`] from the run that joined these rows. `headings` holds the category of each
    /// heading he has answered, by its [`compared`] form.
    fn from_run(rows: &[Row<'_>], run: &Run<'_>, headings: &BTreeMap<String, CategoryId>) -> Labels {
        if run.refused {
            return Labels::default();
        }
        let mut all = Vec::new();
        let mut of_heading: HashMap<&str, Option<&CategoryId>> = HashMap::new();
        for (n, u) in run.units.iter().enumerate() {
            let r = &rows[u.rows[0]];
            let heading = r.row.heading.as_str();
            let answered = of_heading.entry(heading).or_insert_with(|| headings.get(&compared(heading)));
            let Some(category) = *answered else { continue };
            let text = r.row.name.clone().unwrap_or_default();
            let label = |id, merchant, how| Label { id, merchant, year: r.year, text: text.clone(), category: category.clone(), how };
            match &run.joined[u.rows[0]] {
                Joined::To(ids) => {
                    all.extend(ids.iter().zip(&run.paid[n]).map(|(t, &m)| label(LabelId::Charge(t.clone()), m, run.how[n])));
                }
                Joined::Open { two_headings: false } | Joined::Unmatched => {
                    let name = r.row.name.as_deref().unwrap_or_default();
                    // By the key of his text; else by his word: the name agrees with the charges of one
                    // merchant over all years.
                    let (merchant, how) = match run.keyed.get(name).copied().flatten() {
                        Some(m) => (Some(m), How::Key),
                        None => (run.agrees[n], How::Word),
                    };
                    all.extend(merchant.map(|m| label(LabelId::Row(r.id.clone()), m, how)));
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
