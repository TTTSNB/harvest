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

/// Would fail if the cell the detail names were not the cell of the rows the page draws.
#[test]
fn a_cell_of_the_detail_is_that_cell_of_the_table() {
    use super::{exports_tests::{card_list, click, drop_in, one_question, reply}, Code};
    let home = Home::new();
    let intake = open(&home);
    let list = card_list(&[(6, 2, 1_200, "RIVER HARDWARE"), (6, 9, 500, "PRAIRIE GAS")]);
    drop_in(&home, &intake, &[("june.csv", &list)]);
    let q = one_question(&intake, Code::NotProven);
    click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    work(&home, &intake);
    let rows = intake.look_up(Look::Transactions { year: 2025 });
    assert_eq!(rows.as_array().expect("rows").len(), 2);
    for row in rows.as_array().expect("rows") {
        let found = intake.look_up(Look::Detail { charge: row["id"].as_str().expect("an id").to_owned() });
        let file = &found["files"][0];
        let cell = |at: &str| {
            let n = |key: &str| u32::try_from(file[at][key].as_u64().expect("a number")).expect("fits");
            let table = intake.table_rows(file["document"].as_str().expect("an id"), n("row")).expect("the rows");
            table.rows[(n("row") - table.first) as usize][n("column") as usize - 1].clone()
        };
        let amount: f64 = cell("amount_at").parse().expect("an amount");
        assert_eq!(format!("{:.2}", -amount), found["amount"].as_str().expect("an amount"));
        let day = found["date"].as_str().expect("a day");
        assert_eq!(cell("date_at"), format!("{}/{}/{}", &day[5..7], &day[8..], &day[..4]));
    }
}

/// Every string of an answer that is no id and no token, and has seven digits in a row.
fn long_numbers(value: &serde_json::Value, key: &str, out: &mut Vec<(String, String)>) {
    match value {
        serde_json::Value::String(s) => {
            let run = s.split(|c: char| !c.is_ascii_digit()).any(|run| run.len() >= 7);
            if run && !s.starts_with("https://") && !s.starts_with("same:https://") && key != "ask" {
                out.push((key.to_owned(), s.clone()));
            }
        }
        serde_json::Value::Array(all) => all.iter().for_each(|v| long_numbers(v, key, out)),
        serde_json::Value::Object(all) => all.iter().for_each(|(k, v)| long_numbers(v, k, out)),
        _ => {}
    }
}

/// Would fail if a number of seven digits or more left in the name of a file or a text of a paper,
/// in any answer the page gets.
#[test]
fn no_answer_sends_a_long_number_of_a_paper() {
    use super::{exports_tests::{card_list, click, drop_in, one_question, reply}, Code};
    let home = Home::new();
    let intake = open(&home);
    let written = |value: &dyn erased::Written| {
        let mut out = Vec::new();
        long_numbers(&value.written(), "", &mut out);
        assert_eq!(out, Vec::<(String, String)>::new());
    };
    let first = card_list(&[(6, 2, 1_200, "PAY 123456789012"), (6, 9, 500, "PRAIRIE GAS 123456789012")]);
    drop_in(&home, &intake, &[("list 123456789012.csv", &first)]);
    // Asked about, with both ends of the list and its names.
    written(&intake.questions());
    written(&intake.documents());
    let q = one_question(&intake, Code::NotProven);
    click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    let again = "Transaction Date,Transaction Description,Amount\n2025-06-02,PAY 123456789012,- $12.00\n2025-06-09,PRAIRIE GAS 123456789012,- $5.00\n2025-06-25,COPPER 123456789012,- $3.00\n";
    drop_in(&home, &intake, &[("again 123456789012.csv", again.as_bytes())]);
    let q = one_question(&intake, Code::NotProven);
    click(intake.answer(&q.id, &q.ask, reply(&q, None, true)));
    work(&home, &intake);
    // Two accounts that look like one: names of files and examples of rows.
    let q = one_question(&intake, Code::SameAccount);
    written(&q);
    written(&intake.documents());
    let looks = [
        Look::Year { year: 2025 }, Look::Todo { year: 2025 }, Look::Transactions { year: 2025 }, Look::Coverage { year: 2025 },
        Look::Rules {}, Look::Answers {}, Look::Years {},
    ];
    for look in looks {
        written(&intake.look_up(look));
    }
    let rows = intake.look_up(Look::Transactions { year: 2025 });
    let charge = rows.as_array().expect("rows")[0]["id"].as_str().expect("an id").to_owned();
    written(&intake.look_up(Look::Detail { charge }));
}

/// What the page is sent for a value.
mod erased {
    pub trait Written {
        fn written(&self) -> serde_json::Value;
    }
    impl<T: serde::Serialize> Written for T {
        fn written(&self) -> serde_json::Value {
            serde_json::to_value(self).expect("writes")
        }
    }
}
