//! The words of a statement line: cleaning it, and reading the merchant's name out of it.

use std::sync::LazyLock;

use regex::Regex;

/// Words that say how a charge was paid, not where.
const PAYMENT_WORDS: [&str; 13] = [
    "ACH", "WEB", "TEL", "DEBIT", "CARD", "PURCHASE", "POS", "RECURRING", "RECUR", "SINGLE", "CORPORATE", "DEBITS",
    "PAYMENT",
];

/// Three or more X, then anything up to the next space.
static MASKED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"X{3,}\S*").unwrap());

/// Punctuation and symbols, except `&` and `'`.
static PUNCTUATION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[[\p{P}\p{S}]--[&']]").unwrap());

/// Upper case, one space between words.
pub(super) fn clean(raw: &str) -> String {
    let upper = raw.to_uppercase();
    let unmasked = MASKED.replace_all(&upper, "");
    let kept = unmasked.split_whitespace().filter(|w| {
        let four_digits = w.chars().count() == 4 && w.chars().all(char::is_numeric);
        !four_digits && !PAYMENT_WORDS.contains(w)
    });
    kept.collect::<Vec<_>>().join(" ")
}

/// The words of `text` that can name a merchant: none with a digit or one character long. Empty when no word
/// left holds a letter, as `&&` alone names nobody.
fn name_words(text: &str) -> Vec<String> {
    let spaced = PUNCTUATION.replace_all(text, " ");
    let words: Vec<String> = spaced
        .split_whitespace()
        .filter(|w| !w.chars().any(char::is_numeric) && w.chars().count() > 1)
        .map(str::to_owned)
        .collect();
    if words.iter().any(|w| w.chars().any(char::is_alphabetic)) { words } else { Vec::new() }
}

/// `text` without a payment processor's prefix: 2 to 7 letters and a star, with a name of its own after it.
fn without_processor(text: &str) -> &str {
    let Some((prefix, rest)) = text.split_once('*') else { return text };
    let prefix = prefix.strip_suffix(' ').unwrap_or(prefix);
    let short = (2..=7).contains(&prefix.chars().count()) && prefix.chars().all(char::is_alphabetic);
    let named = !name_words(rest.split('*').next().unwrap_or_default()).is_empty();
    if short && named { rest } else { text }
}

/// The name a charge's merchant is known by; `None`: no readable name.
pub fn merchant_key(raw: &str) -> Option<String> {
    let text = clean(raw);
    let words = name_words(without_processor(&text).split('*').next().unwrap_or_default());
    if !words.is_empty() {
        return Some(words[..words.len().min(3)].join(" "));
    }
    text.chars().any(char::is_alphanumeric).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_merchant_names() {
        for (raw, key) in [
            ("MARLOW HARDWARE #204", Some("MARLOW HARDWARE")), ("QX *CORNER BEAN CAFE", Some("CORNER BEAN CAFE")),
            ("PIXEL PARCEL CO*7KQ2", Some("PIXEL PARCEL CO")), ("MARLOW*7KQ2", Some("MARLOW")),
            ("POS PURCHASE Tidewell Linen Supply Co 0042", Some("TIDEWELL LINEN SUPPLY")),
            ("88231", Some("88231")), ("面馆", Some("面馆")), ("", None), ("POS DEBIT 0042", None),
        ] { assert_eq!(merchant_key(raw).as_deref(), key, "{raw}"); }
    }

    #[test]
    fn cleans_whole_words_and_masked_numbers() {
        assert_eq!(clean("  ach web\tPosh   Cardamom XXXXXX1234 12345 ref#XXX9 xx "), "POSH CARDAMOM 12345 REF# XX");
        assert_eq!(clean("TEL DEBIT CARD PURCHASE POS RECURRING RECUR SINGLE CORPORATE DEBITS PAYMENT"), "");
    }

    #[test]
    fn keeps_and_and_apostrophes_in_names() {
        for (raw, key) in [
            ("Pim's Bread & Co, Oakfield", Some("PIM'S BREAD CO")),
            ("A&B TOOLS", Some("A&B TOOLS")), ("SMITH & SONS HARDWARE", Some("SMITH SONS HARDWARE")),
            ("J. Marlow-Tidewell B Supply", Some("MARLOW TIDEWELL SUPPLY")),
            // No name word holds a letter: the whole cleaned text, if it holds a letter or digit.
            ("Q & Z", Some("Q & Z")), ("&", None), ("&& ''", None), ("* # *", None),
        ] { assert_eq!(merchant_key(raw).as_deref(), key, "{raw}"); }
    }

    #[test]
    fn holds_the_star_digit_and_symbol_rules() {
        for (raw, key) in [
            // A processor's prefix is 2 to 7 letters, with or without a space before the star.
            ("MARLOWE*CORNER BEAN", Some("CORNER BEAN")), ("TIDEWELL*CORNER BEAN", Some("TIDEWELL")),
            ("Q *CORNER BEAN", Some("Q *CORNER BEAN")), ("Q7 *CORNER BEAN", Some("Q7 *CORNER BEAN")),
            // The name ends at the next star, and must come before it for the prefix to be dropped.
            ("QX *CORNER*BEAN", Some("CORNER")), ("QX *7KQ2*BEAN", Some("QX")),
            ("204", Some("204")), ("MARLOW+TIDEWELL", Some("MARLOW TIDEWELL")),
        ] { assert_eq!(merchant_key(raw).as_deref(), key, "{raw}"); }
    }
}
