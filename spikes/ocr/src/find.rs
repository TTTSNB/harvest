//! The one finder every engine shares: text pieces with boxes in, a total and a date out.
//! It uses labels and position only, and returns nothing when two candidates are equally good.
use harvest_core::money::Money;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// A piece of text on a segment from the middle of its left edge to the middle of its right edge.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub text: String,
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
    pub h: f32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub total: Option<Money>,
    pub date: Option<String>,
}

/// Split every piece at spaces, sharing its segment by character count.
pub fn split_words(pieces: &[Piece]) -> Vec<Piece> {
    let mut out = Vec::new();
    for p in pieces {
        let chars: Vec<char> = p.text.chars().collect();
        let n = chars.len() as f32;
        let at = |i: usize| (p.x0 + (p.x1 - p.x0) * i as f32 / n, p.y0 + (p.y1 - p.y0) * i as f32 / n);
        let mut start = 0;
        for end in 0..=chars.len() {
            if end == chars.len() || chars[end].is_whitespace() {
                if end > start {
                    let ((x0, y0), (x1, y1)) = (at(start), at(end));
                    out.push(Piece { text: chars[start..end].iter().collect(), x0, y0, x1, y1, h: p.h });
                }
                start = end + 1;
            }
        }
    }
    out
}

fn median(mut values: Vec<(f32, f32)>) -> f32 {
    values.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = values.iter().map(|v| v.1).sum::<f32>() / 2.0;
    let mut seen = 0.0;
    for (value, weight) in values {
        seen += weight;
        if seen >= half {
            return value;
        }
    }
    0.0
}

/// The words as rows from top to bottom, each from left to right, with the page's slant taken out.
/// The slant is the middle angle of the pieces' own segments, the longer ones counting for more.
fn rows(pieces: &[Piece]) -> Vec<Vec<String>> {
    let angle = median(pieces.iter().map(|p| ((p.y1 - p.y0).atan2(p.x1 - p.x0), (p.x1 - p.x0).hypot(p.y1 - p.y0))).collect());
    let (sin, cos) = angle.sin_cos();
    let words = split_words(pieces);
    let height = median(words.iter().map(|w| (w.h, 1.0)).collect());
    let mut placed: Vec<(f32, f32, String)> = words
        .into_iter()
        .map(|w| {
            let (cx, cy) = ((w.x0 + w.x1) / 2.0, (w.y0 + w.y1) / 2.0);
            (cy * cos - cx * sin, cx * cos + cy * sin, w.text)
        })
        .collect();
    placed.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut rows: Vec<(f32, Vec<(f32, String)>)> = Vec::new();
    for (v, u, text) in placed {
        match rows.last_mut() {
            Some((mean, row)) if v - *mean <= 0.6 * height => {
                *mean += (v - *mean) / (row.len() + 1) as f32;
                row.push((u, text));
            }
            _ => rows.push((v, vec![(u, text)])),
        }
    }
    rows.into_iter()
        .map(|(_, mut row)| {
            row.sort_by(|a, b| a.0.total_cmp(&b.0));
            row.into_iter().map(|w| w.1).collect()
        })
        .collect()
}

/// A row's words cut apart at a colon or before a dollar sign, which engines often glue on.
fn tokens(row: &[String]) -> Vec<String> {
    row.iter()
        .flat_map(|w| w.replace(':', ": ").replace('$', " $").split_whitespace().map(str::to_owned).collect::<Vec<_>>())
        .collect()
}

fn money(token: &str) -> Option<Money> {
    token.trim_matches(|c| matches!(c, ':' | '*' | '=' | ';')).trim_end_matches(['.', ',']).parse().ok()
}

/// A token as a label word: lower case letters, with the digits engines take for letters put back.
fn word(token: &str) -> Option<String> {
    let t = token.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
    if t.chars().filter(|c| c.is_alphabetic()).count() < 2 {
        return None;
    }
    let t: String = t.chars().map(|c| match c { '0' => 'o', '1' => 'l', '5' => 's', c => c }).collect();
    t.chars().all(char::is_alphabetic).then_some(t)
}

const NOT_THE_TOTAL: [&str; 8] = ["subtotal", "tax", "savings", "saved", "items", "discount", "points", "sub"];
const LABEL_WORDS: [&str; 16] = [
    "total", "subtotal", "amount", "due", "balance", "grand", "tax", "change", "cash", "tip", "saved", "savings", "date", "visa", "thank", "you",
];

/// 2 for a label that can only mean the final total, 1 for a plain one, 0 for any other row.
fn rank(words: &[String]) -> u8 {
    let has = |x: &str| words.iter().any(|w| w == x);
    let joined = words.concat();
    if NOT_THE_TOTAL.iter().any(|x| has(x)) || joined.contains("subtotal") {
        0
    } else if ["grandtotal", "totaldue", "amountdue", "balancedue"].iter().any(|x| joined.contains(x)) {
        2
    } else {
        u8::from(has("total") || has("balance"))
    }
}

fn total(rows: &[Vec<String>]) -> Option<Money> {
    let mut best: (u8, BTreeSet<Money>) = (0, BTreeSet::new());
    for (i, row) in rows.iter().enumerate() {
        let t = tokens(row);
        let words: Vec<String> = t.iter().filter_map(|t| word(t)).collect();
        let r = rank(&words);
        if r == 0 || r < best.0 {
            continue;
        }
        let amount = t.iter().rev().find_map(|t| money(t)).or_else(|| {
            // A label above its amount: the next row holds that amount and nothing else.
            let next = tokens(rows.get(i + 1)?);
            let bare = next.iter().all(|t| money(t).is_some() || t == "$" || t.eq_ignore_ascii_case("usd"));
            next.iter().rev().find_map(|t| money(t)).filter(|_| bare)
        });
        if let Some(amount) = amount {
            if r > best.0 {
                best = (r, BTreeSet::new());
            }
            best.1.insert(amount);
        }
    }
    (best.1.len() == 1).then(|| *best.1.first().unwrap())
}

fn month_name(token: &str) -> Option<u32> {
    let t = token.trim_end_matches(['.', ',']).to_lowercase();
    const NAMES: [&str; 12] = [
        "january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december",
    ];
    NAMES.iter().position(|n| t == *n || (t.len() == 3 && n.starts_with(&t))).map(|i| i as u32 + 1)
}

fn iso(month: u32, day: u32, year: &str) -> Option<String> {
    if !year.bytes().all(|b| b.is_ascii_digit()) || !matches!(year.len(), 2 | 4) {
        return None;
    }
    let y: u32 = year.parse::<u32>().ok()? + if year.len() == 2 { 2000 } else { 0 };
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let days = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => 28 + u32::from(leap),
        _ => return None,
    };
    (day >= 1 && day <= days && (2000..2100).contains(&y)).then(|| format!("{y:04}-{month:02}-{day:02}"))
}

fn numeric_date(token: &str) -> Option<String> {
    let t = token.trim_matches(|c: char| !c.is_ascii_digit());
    let sep = t.chars().find(|c| matches!(c, '/' | '-'))?;
    let parts: Vec<&str> = t.split(sep).collect();
    let [m, d, y] = parts[..] else { return None };
    if m.len() > 2 || d.len() > 2 {
        return None;
    }
    iso(m.parse().ok()?, d.parse().ok()?, y)
}

/// US-order dates in one row: `03/14/2026`, `3-4-26`, `Mar 14, 2026`.
fn dates(row: &[String]) -> Vec<String> {
    let t: Vec<String> = tokens(row).iter().flat_map(|t| t.replace(',', ", ").split_whitespace().map(str::to_owned).collect::<Vec<_>>()).collect();
    let mut out: Vec<String> = t.iter().filter_map(|t| numeric_date(t)).collect();
    for w in t.windows(3) {
        if let (Some(m), Ok(d), 4) = (month_name(&w[0]), w[1].trim_end_matches(['.', ',']).parse(), w[2].trim_end_matches(['.', ',']).len()) {
            out.extend(iso(m, d, w[2].trim_end_matches(['.', ','])));
        }
    }
    out
}

fn has_time(row: &[String]) -> bool {
    row.iter().any(|w| {
        w.split_once(':').is_some_and(|(h, m)| (1..=2).contains(&h.len()) && h.bytes().all(|b| b.is_ascii_digit()) && m.len() >= 2 && m.bytes().take(2).all(|b| b.is_ascii_digit()))
    })
}

/// Words that mark a date other than the day of the sale.
const OTHER_DATE: [&str; 10] = ["return", "until", "thru", "through", "since", "ends", "expires", "exp", "before", "valid"];

fn date(rows: &[Vec<String>]) -> Option<String> {
    let (mut all, mut marked) = (BTreeSet::new(), BTreeSet::new());
    for row in rows {
        let words: Vec<String> = tokens(row).iter().filter_map(|t| word(t)).collect();
        if words.iter().any(|w| OTHER_DATE.contains(&w.as_str())) {
            continue;
        }
        let found = dates(row);
        if words.iter().any(|w| w == "date") || has_time(row) {
            marked.extend(found.iter().cloned());
        }
        all.extend(found);
    }
    let pick = if all.len() == 1 { all } else { marked };
    (pick.len() == 1).then(|| pick.into_iter().next().unwrap())
}

pub fn find(pieces: &[Piece]) -> Found {
    let rows = rows(pieces);
    Found { total: total(&rows), date: date(&rows) }
}

/// How many words a reading has that receipts print, for choosing between the four turns.
pub fn label_words(pieces: &[Piece]) -> usize {
    rows(pieces).iter().flat_map(|r| tokens(r)).filter_map(|t| word(&t)).filter(|w| LABEL_WORDS.contains(&w.as_str())).count()
}

/// Every amount of money anywhere in the text, in reading order.
pub fn amounts(pieces: &[Piece]) -> Vec<Money> {
    rows(pieces).iter().flat_map(|r| tokens(r)).filter_map(|t| money(&t)).collect()
}
