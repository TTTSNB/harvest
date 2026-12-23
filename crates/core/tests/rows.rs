//! Words and rows from hand-placed characters.
use harvest_core::{
    pdf::{Glyph, Page},
    rows::{rows, Region},
};

const H: i32 = 1_000;

/// Characters 500 wide, starting at `x` on `baseline`. A space is a real space character.
fn run(x: i32, baseline: i32, text: &str) -> Vec<Glyph> {
    text.chars()
        .enumerate()
        .map(|(i, ch)| {
            let left = x + 500 * i as i32;
            let region = Region { page: 1, left, top: baseline - 800, right: left + 500, bottom: baseline + 200 };
            Glyph { ch, region, baseline, upright: true }
        })
        .collect()
}

fn words(runs: &[Vec<Glyph>]) -> Vec<Vec<String>> {
    let glyphs = runs.concat();
    let page = Page { number: 1, width: 61_200, height: 79_200, glyphs };
    rows(&page).iter().map(|r| r.words.iter().map(|w| w.text.clone()).collect()).collect()
}

fn one(runs: &[Vec<Glyph>]) -> Vec<String> {
    let mut all = words(runs);
    assert_eq!(all.len(), 1, "{all:?}");
    all.pop().unwrap()
}

#[test]
fn rows_and_words_come_from_positions_not_order() {
    let got = words(&[run(5_000, 3_000, "cd"), run(100, 1_000, "ab"), run(100, 3_000 + H * 3 / 10, "ef")]);
    assert_eq!(got, [vec!["ab".to_owned()], vec!["ef".to_owned(), "cd".to_owned()]]);
}

#[test]
fn a_baseline_beyond_the_tolerance_starts_a_row() {
    assert_eq!(words(&[run(100, 3_000, "ab"), run(2_000, 3_000 + H * 3 / 10 + 1, "cd")]).len(), 2);
}

#[test]
fn a_space_or_a_wide_gap_starts_a_word() {
    assert_eq!(one(&[run(100, 1_000, "ab cd")]), ["ab", "cd"]);
    // A gap of 0.12 of the height stays inside a word; up to 0.15 does.
    for gap in [H * 12 / 100, H * 15 / 100] {
        assert_eq!(one(&[run(100, 1_000, "ab"), run(1_100 + gap, 1_000, "cd")]), ["abcd"], "{gap}");
    }
    for gap in [H * 15 / 100 + 1, H / 5] {
        assert_eq!(one(&[run(100, 1_000, "ab"), run(1_100 + gap, 1_000, "cd")]), ["ab", "cd"], "{gap}");
    }
}

#[test]
fn a_region_covers_its_characters() {
    let page = Page { number: 1, width: 61_200, height: 79_200, glyphs: run(100, 1_000, "ab cd") };
    let got = rows(&page);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].region, Region { page: 1, left: 100, top: 200, right: 2_600, bottom: 1_200 });
    assert_eq!(got[0].words[1].region, Region { page: 1, left: 1_600, top: 200, right: 2_600, bottom: 1_200 });
}

#[test]
fn a_lone_dollar_joins_the_number_after_it() {
    assert_eq!(one(&[run(100, 1_000, "$"), run(3_000, 1_000, "12.00")]), ["$12.00"]);
    assert_eq!(one(&[run(100, 1_000, "$ Amount")]), ["$", "Amount"]);
}

#[test]
fn a_lone_minus_joins_the_number_beside_it() {
    assert_eq!(one(&[run(100, 1_000, "12.00"), run(3_000, 1_000, "-")]), ["12.00-"]);
    assert_eq!(one(&[run(100, 1_000, "-"), run(900, 1_000, "12.00")]), ["-12.00"]);
    assert_eq!(one(&[run(100, 1_000, "\u{2212}"), run(900, 1_000, "12.00")]), ["\u{2212}12.00"]);
    assert_eq!(one(&[run(100, 1_000, "-"), run(900, 1_000, "$"), run(2_000, 1_000, "5.00")]), ["-$5.00"]);
}

#[test]
fn a_minus_is_left_alone_when_far_or_between_numbers() {
    assert_eq!(one(&[run(100, 1_000, "-"), run(1_600, 1_000, "12.00")]), ["-", "12.00"]);
    assert_eq!(one(&[run(100, 1_000, "1.00 - 2.00")]), ["1.00", "-", "2.00"]);
    assert_eq!(one(&[run(100, 1_000, "STORE - SIDE")]), ["STORE", "-", "SIDE"]);
}

#[test]
fn a_copy_printed_over_a_character_is_one_character() {
    assert_eq!(one(&[run(100, 1_000, "1.11"), run(130, 1_000, "1.11")]), ["1.11"]);
}

#[test]
fn sideways_text_forms_no_row() {
    let mut side = run(100, 5_000, "12.00");
    side.iter_mut().for_each(|g| g.upright = false);
    assert_eq!(words(&[run(100, 1_000, "ab"), side]), [["ab"]]);
    assert!(words(&[]).is_empty());
}
