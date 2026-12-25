//! Merchant names. Knows no shop or bank; only a few words that say how money moved.
use regex::Regex;
use std::{
    collections::{BTreeSet, HashMap},
    fmt,
    sync::LazyLock,
};

/// `12/23` or `12/23/26` anywhere.
static SLASHED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[0-9]{2}/[0-9]{2}(/[0-9]{2}([0-9]{2})?)?").expect("a pattern"));
/// `12-23` with two digits on each side.
static DASHED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(^|[^0-9])[0-9]{2}-[0-9]{2}($|[^0-9])").expect("a pattern"));
const STATES: &str = "AL AK AZ AR CA CO CT DC DE FL GA HI ID IL IN IA KS KY LA ME MD MA MI MN MS MO MT NE NV NH NJ NM NY NC ND OH OK OR PA RI SC SD TN TX UT VT VA WA WV WI WY";

/// Words that say how money moved and name nobody; the key is what follows them.
const LEADS: [&str; 16] = [
    "ACH DEBIT", "ACH CREDIT", "ACH PAYMENT", "CHECKCARD", "DEBIT CARD PURCHASE", "PAYPAL", "POS DEBIT", "POS PURCHASE",
    "PURCHASE AUTHORIZED ON", "VENMO", "ZELLE PAYMENT FROM", "ZELLE PAYMENT TO", "ZELLE FROM", "ZELLE TO", "ZELLE", "ACH",
];

/// A capital without its accent, so that composed and decomposed letters are one; `None` for a
/// combining mark.
pub(super) fn plain(c: char) -> Option<char> {
    Some(match c {
        '\u{300}'..='\u{36f}' => return None,
        'À'..='Å' | 'Ā' | 'Ă' | 'Ą' => 'A',
        'Ç' | 'Ć' | 'Č' => 'C',
        'È'..='Ë' | 'Ē' | 'Ė' | 'Ę' | 'Ě' => 'E',
        'Ì'..='Ï' | 'Ī' | 'Į' => 'I',
        'Ñ' | 'Ń' | 'Ň' => 'N',
        'Ò'..='Ö' | 'Ø' | 'Ō' | 'Ő' => 'O',
        'Ŕ' | 'Ř' => 'R',
        'Ś' | 'Š' => 'S',
        'Ù'..='Ü' | 'Ū' | 'Ů' | 'Ű' | 'Ų' => 'U',
        'Ý' | 'Ÿ' => 'Y',
        'Ź' | 'Ż' | 'Ž' => 'Z',
        other => other,
    })
}

fn is_state(word: &str) -> bool {
    STATES.split(' ').any(|s| s == word)
}

fn has_digit(word: &str) -> bool {
    word.chars().any(|c| c.is_ascii_digit())
}

/// What a description says of who was paid: words in capitals with one space between.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Key(String);
impl Key {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Key(..)")
    }
}

/// The words of a text as they are compared: capitals without accents, dates out, stars apart.
fn normal(text: &str) -> String {
    let capitals = text.to_uppercase();
    let text: String = capitals.chars().filter(|c| !matches!(c, '\'' | '\u{2018}' | '\u{2019}' | '\u{2bc}')).filter_map(plain).collect();
    // Most texts hold no date: the patterns are asked only where a date could stand.
    let text = if text.contains('/') { SLASHED.replace_all(&text, " ").into_owned() } else { text };
    let spaced = if text.contains('-') { DASHED.replace_all(&text, "$1 $2").into_owned() } else { text };
    spaced.replace('*', " * ")
}

fn split(text: &str) -> Vec<&str> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '&' || c == '*')).filter(|w| !w.is_empty()).collect()
}

/// The words after the opening words that `leads` takes, and the codes that follow them.
fn after<'a, 'w>(mut words: &'a [&'w str], leads: impl Fn(&str) -> bool) -> &'a [&'w str] {
    while let Some(lead) = LEADS
        .iter()
        .filter(|lead| leads(lead))
        .find(|lead| words.len() >= lead.split(' ').count() && lead.split(' ').zip(words).all(|(a, b)| a == *b))
    {
        words = &words[lead.split(' ').count()..];
        // What follows may begin with a code.
        while words.first().is_some_and(|w| *w == "*" || has_digit(w)) {
            words = &words[1..];
        }
    }
    words
}

/// The apps that name themselves before whom they paid. Not ZELLE: it pays people from the bank
/// itself and has no list, so his word about one payee must not speak for the others.
fn is_app(word: &str) -> bool {
    matches!(word, "PAYPAL" | "VENMO")
}

/// Who carried the money, as a bank text begins: the app or the processor, whoever was paid. The
/// words of an app, or those before a star; else the merchant key.
pub fn carrier(text: &str) -> Option<Key> {
    let normal = normal(text);
    let all = split(&normal);
    let words = after(&all, |lead| !lead.split(' ').next().is_some_and(is_app));
    if let Some(app) = words.first().filter(|w| is_app(w)) {
        return Some(Key((*app).to_owned()));
    }
    let star = words.iter().position(|w| *w == "*").unwrap_or(0);
    let before: Vec<&str> = words[..star].iter().copied().filter(|w| !has_digit(w)).collect();
    if before.is_empty() {
        key(text)
    } else {
        Some(Key(before.join(" ")))
    }
}

/// `None` if no word without a digit is left.
pub fn key(text: &str) -> Option<Key> {
    let text = normal(text);
    let all = split(&text);
    let words = after(&all, |_| true);
    let first = words.iter().position(|w| !has_digit(w) && w.chars().any(char::is_alphabetic))?;
    // Numbers after the first word are store numbers and codes; a short one directly after it stays.
    let mut kept: Vec<&str> = words
        .iter()
        .enumerate()
        .filter(|(i, w)| *i <= first || !has_digit(w) || (*i == first + 1 && w.len() <= 2 && w.bytes().all(|b| b.is_ascii_digit())))
        .map(|(_, w)| *w)
        .collect();
    while kept.last() == Some(&"*") {
        kept.pop();
    }
    // Two words must remain, `&` and `*` not counted: `SMITH & CO` is no shop in Colorado.
    let remain = kept.iter().filter(|w| !matches!(**w, "&" | "*")).count().saturating_sub(1);
    if remain >= 2 && kept.last().is_some_and(|w| is_state(w)) {
        kept.pop();
    }
    Some(Key(kept.join(" ")))
}

/// Each check stands alone.
pub fn is_check(k: &Key) -> bool {
    let mut words: Vec<&str> = k.0.split(' ').collect();
    while words.last().is_some_and(|w| w.bytes().all(|b| b.is_ascii_digit()) || is_state(w)) {
        words.pop();
    }
    matches!(words[..], ["CHECK"] | ["CHECK", "PAID" | "NO"])
}

/// The leading words that begin 10 or more different keys; `keys` are those of one account.
pub fn common(keys: &[Key]) -> Vec<Vec<String>> {
    let mut counts: HashMap<Vec<&str>, usize> = HashMap::new();
    for k in keys.iter().collect::<BTreeSet<_>>() {
        let words: Vec<&str> = k.0.split(' ').collect();
        for n in 1..=words.len() {
            *counts.entry(words[..n].to_vec()).or_default() += 1;
        }
    }
    let mut out: Vec<Vec<String>> =
        counts.into_iter().filter(|c| c.1 >= 10).map(|c| c.0.into_iter().map(str::to_owned).collect()).collect();
    out.sort();
    out
}

/// Words that name nobody inside a name.
const SMALL: [&str; 10] = ["THE", "OF", "AT", "AND", "&", "A", "ON", "IN", "FOR", "*"];

/// What is left of a key to compare: without the opening words of its bank, without who took the
/// card, and without small words.
pub fn named<'a>(k: &'a Key, common: &[Vec<String>]) -> Vec<&'a str> {
    let words: Vec<&str> = k.0.split(' ').collect();
    let opens = |lead: &&Vec<String>| lead.len() <= words.len() && lead.iter().zip(&words).all(|(a, b)| a == b);
    let lead = common.iter().filter(opens).map(Vec::len).max().unwrap_or(0);
    let mut rest = &words[lead..];
    // A star before the last word: what stands before it took the card.
    if let Some(star) = rest.iter().position(|w| *w == "*").filter(|star| star + 1 < rest.len()) {
        rest = &rest[star + 1..];
    }
    rest.iter().copied().filter(|w| !SMALL.contains(w)).collect()
}

/// Whether to ask "Same shop?". It is a question, so it leans wide: two shops of one street may be
/// `alike`. A join that files decides by `named` and whole leading words instead (`file::past`).
pub fn alike(a: &Key, b: &Key, common: &[Vec<String>]) -> bool {
    let (a, b) = (named(a, common), named(b, common));
    let two = a.len() >= 2 && b.len() >= 2 && a[..2] == b[..2];
    let begins = |one: &[&str], other: &[&str]| matches!(one, [w] if w.chars().count() >= 6 && other.first() == Some(w));
    two || begins(&a, &b) || begins(&b, &a)
}
