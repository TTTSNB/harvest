//! Merchant names. Knows no shop, bank or service.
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

/// `None` if no word without a digit is left.
pub fn key(text: &str) -> Option<Key> {
    let text = text.to_uppercase().replace(['\'', '\u{2019}'], "");
    let text = SLASHED.replace_all(&text, " ");
    let text = DASHED.replace_all(&text, "$1 $2").replace('*', " * ");
    let words: Vec<&str> = text.split(|c: char| !(c.is_alphanumeric() || c == '&' || c == '*')).filter(|w| !w.is_empty()).collect();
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
    if kept.len() > 2 && kept.last().is_some_and(|w| STATES.split(' ').any(|s| s == *w)) {
        kept.pop();
    }
    Some(Key(kept.join(" ")))
}

/// Each check stands alone.
pub fn is_check(k: &Key) -> bool {
    let mut words: Vec<&str> = k.0.split(' ').collect();
    while words.last().is_some_and(|w| w.bytes().all(|b| b.is_ascii_digit())) {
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

/// Whether to ask "Same shop?".
pub fn alike(a: &Key, b: &Key, common: &[Vec<String>]) -> bool {
    let rest = |k: &Key| {
        let words: Vec<String> = k.0.split(' ').map(str::to_owned).collect();
        let lead = common.iter().filter(|c| words.starts_with(c)).map(Vec::len).max().unwrap_or(0);
        words[lead..].to_vec()
    };
    let (a, b) = (rest(a), rest(b));
    let two = a.len() >= 2 && b.len() >= 2 && a[..2] == b[..2];
    two || a.first().is_some_and(|w| w.chars().count() >= 6 && b.first() == Some(w))
}
