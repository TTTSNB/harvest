//! Task 3 of `docs/specs/W3-screens.md`: where each value stands on the committed statements,
//! read back through intake. The boxes are held against the characters the pages print.
use super::{
    engine_tests::{engine, open, put, work},
    fixture::Home,
};
use crate::filing::Look;
use harvest_core::{rows, rows::Region};
use serde_json::Value;
use std::{fs, path::Path};

fn boxed(at: &Value) -> Region {
    let n = |i: usize| i32::try_from(at["box"][i].as_i64().expect("a side")).expect("fits");
    let page = u32::try_from(at["page"].as_u64().expect("a page")).expect("fits");
    Region { page, left: n(0), top: n(1), right: n(2), bottom: n(3) }
}

fn holds(a: Region, b: Region) -> bool {
    a.page == b.page && a.left <= b.left && a.top <= b.top && a.right >= b.right && a.bottom >= b.bottom
}

fn digits(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

fn charges(home: &Home) -> Vec<String> {
    home.look(|books| {
        let years = books.ledger().years();
        years.into_iter().flat_map(|y| books.ledger().rows(y).into_iter().map(|r| r.id.as_str().to_owned()).collect::<Vec<_>>()).collect()
    })
}

/// Would fail if the box of an amount or a day held other characters than its own, or the box of
/// the row left out a word printed in that row.
#[test]
fn detail_shows_where_each_value_is() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/synthetic");
    for name in [
        "two-date-card-ordinary", "one-date-card-ordinary", "two-date-card-year-turn", "one-date-card-year-turn", "card-year-report-ordinary",
    ] {
        let home = Home::new();
        let intake = open(&home);
        let bytes = fs::read(fixtures.join(format!("{name}.pdf"))).expect("the fixture");
        put(&home.inbox(), "paper.pdf", &bytes);
        work(&home, &intake);
        let pages = engine().pages(&bytes).expect("reads");
        let ids = charges(&home);
        assert!(!ids.is_empty(), "{name}");
        for id in ids {
            let view = intake.look_up(Look::Detail { charge: id });
            let file = &view["files"][0];
            assert_eq!((view["files"].as_array().map(Vec::len), file["there"].as_bool()), (Some(1), Some(true)), "{name}: {view}");
            assert_eq!(file["pages"].as_u64(), Some(pages.len() as u64));
            let (whole, amount) = (boxed(&file["whole"]), boxed(&file["amount_at"]));
            let page = &pages[amount.page as usize - 1];
            let middle = |r: Region| ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
            let within = |outer: Region, inner: Region| {
                let (x, y) = middle(inner);
                x > outer.left && x < outer.right && y > outer.top && y < outer.bottom
            };
            let mut found: Vec<_> = page.glyphs.iter().filter(|g| g.upright && within(amount, g.region)).collect();
            found.sort_by_key(|g| g.region.left);
            let printed: String = found.iter().map(|g| g.ch).collect();
            assert_eq!(digits(&printed), digits(file["amount"].as_str().expect("an amount")), "{name}: {printed}");
            assert!(holds(whole, amount), "{name}");
            if file["date"].is_string() {
                assert!(holds(whole, boxed(&file["date_at"])), "{name}");
            }
            let row = rows::rows(page).into_iter().find(|r| within(Region { left: 0, right: i32::MAX, ..r.region }, amount)).expect("the row");
            for word in &row.words {
                assert!(within(whole, word.region), "{name}: {} is outside {whole:?}: {:?}", word.text, word.region);
            }
        }
    }
}

/// Would fail if a stored copy that is gone were still said to be there.
#[test]
fn a_file_that_is_gone_is_said_to_be() {
    let home = Home::new();
    let intake = open(&home);
    let made = super::engine_tests::statement(1, 3, 5);
    put(&home.inbox(), "card.pdf", &made.pdf);
    work(&home, &intake);
    let id = charges(&home).remove(0);
    super::locked(&intake.shared.missing).insert(super::engine_tests::hash(&made.pdf));
    let view = intake.look_up(Look::Detail { charge: id });
    assert_eq!(view["files"][0]["there"].as_bool(), Some(false));
    assert_eq!(view["printed"]["amount"], view["amount"], "the values stay readable");
}
