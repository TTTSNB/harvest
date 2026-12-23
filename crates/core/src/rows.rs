//! Characters to words and rows. Nothing here relies on the order PDFium returns.
use crate::pdf::{Glyph, Page};
use std::fmt;

/// Hundredths of a point on the page as shown: origin top left, y down, after rotation and crop.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Region {
    pub page: u32,
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// A value read from the page, with the characters as printed and where they are.
#[derive(Clone, PartialEq, Eq)]
pub struct Traced<T> {
    pub value: T,
    pub text: String,
    pub region: Region,
}

impl<T> fmt::Debug for Traced<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Traced({} characters at {:?})", self.text.chars().count(), self.region)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    pub region: Region,
}

impl fmt::Debug for Word {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Word({} characters)", self.text.chars().count())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub words: Vec<Word>,
    pub region: Region,
}

/// The upright characters as rows of words, top to bottom and left to right.
pub fn rows(page: &Page) -> Vec<Row> {
    let mut glyphs: Vec<&Glyph> = page.glyphs.iter().filter(|g| g.upright).collect();
    let mut heights: Vec<i32> =
        glyphs.iter().filter(|g| !g.ch.is_whitespace()).map(|g| g.region.bottom - g.region.top).collect();
    heights.sort_unstable();
    let tolerance = heights.get(heights.len() / 2).map_or(0, |h| h * 3 / 10);
    glyphs.sort_by_key(|g| (g.baseline, g.region.left));

    let mut grouped: Vec<Vec<&Glyph>> = Vec::new();
    for glyph in glyphs {
        match grouped.last_mut() {
            Some(row) if glyph.baseline - row[0].baseline <= tolerance => row.push(glyph),
            _ => grouped.push(vec![glyph]),
        }
    }
    grouped.into_iter().filter_map(row).collect()
}

fn row(mut glyphs: Vec<&Glyph>) -> Option<Row> {
    glyphs.sort_by_key(|g| g.region.left);
    let mut words: Vec<Word> = Vec::new();
    let mut kept: Vec<&Glyph> = Vec::new();
    let mut apart = true;
    for glyph in glyphs {
        // A bold faked by printing twice: the same character in nearly the same place.
        let near = |k: &&&Glyph| glyph.region.left - k.region.left <= (glyph.region.bottom - glyph.region.top) * 3 / 20;
        if kept.iter().rev().take_while(near).any(|k| k.ch == glyph.ch) {
            continue;
        }
        kept.push(glyph);
        if glyph.ch.is_whitespace() {
            apart = true;
            continue;
        }
        // Measured on real statements: almost no gap lies between 0.12 and 0.15 of the height.
        let gap = (glyph.region.bottom - glyph.region.top) * 3 / 20;
        match words.last_mut() {
            Some(word) if !apart && glyph.region.left - word.region.right <= gap => {
                word.text.push(glyph.ch);
                word.region = union(word.region, glyph.region);
            }
            _ => words.push(Word { text: glyph.ch.to_string(), region: glyph.region }),
        }
        apart = false;
    }
    join_dollars(&mut words);
    join_minuses(&mut words);
    let region = words.iter().map(|w| w.region).reduce(union)?;
    Some(Row { words, region })
}

/// The smallest region on `a`'s page holding both.
pub(crate) fn union(a: Region, b: Region) -> Region {
    Region {
        page: a.page,
        left: a.left.min(b.left),
        top: a.top.min(b.top),
        right: a.right.max(b.right),
        bottom: a.bottom.max(b.bottom),
    }
}

fn is_number(text: &str) -> bool {
    text.chars().any(|c| c.is_ascii_digit()) && text.chars().all(|c| c.is_ascii_digit() || ".,$+-()\u{2212}".contains(c))
}

/// Puts the word at `at + 1` onto the word at `at`.
fn merge(words: &mut Vec<Word>, at: usize) {
    let next = words.remove(at + 1);
    words[at].text += &next.text;
    words[at].region = union(words[at].region, next.region);
}

fn join_dollars(words: &mut Vec<Word>) {
    for at in (0..words.len().saturating_sub(1)).rev() {
        if words[at].text == "$" && is_number(&words[at + 1].text) {
            merge(words, at);
        }
    }
}

fn join_minuses(words: &mut Vec<Word>) {
    let mut at = 0;
    while at < words.len() {
        let this = &words[at];
        if this.text == "-" || this.text == "\u{2212}" {
            let height = this.region.bottom - this.region.top;
            let before = at.checked_sub(1).map(|i| &words[i]).filter(|w| is_number(&w.text));
            let after = words.get(at + 1).filter(|w| is_number(&w.text));
            match (before, after) {
                (Some(w), None) if this.region.left - w.region.right < height => {
                    merge(words, at - 1);
                    continue;
                }
                (None, Some(w)) if w.region.left - this.region.right < height => merge(words, at),
                _ => {}
            }
        }
        at += 1;
    }
}
