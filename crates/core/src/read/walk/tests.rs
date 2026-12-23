//! The rules of the walk, on rows built by hand with an invented list.
use super::*;

const LIST: List = List {
    header: &[("When", Some(Column::Made)), ("What", Some(Column::Description)), ("Sum", Some(Column::Amount))],
    recognise: &["Invented Paper", "Closing"],
    labels: &[
        right(Label::Closing, "Closing"),
        right(Label::Account, "Account"),
        right(Label::ReportTotal, "Total"),
        LabelAt { label: Label::PreviousBalance, words: "Before", place: Place::Below, pick: 0 },
    ],
    headings: &[("FEES", Kind::Fee)],
    ends: &["The End"],
    page_ends: &["Turn over"],
    card: Some("Card"),
    sub_headings: &["Holder"],
    fixed: &["Subtotal"],
    aside: &["POINTS"],
    aside_header: &["Bonus"],
    code: Some("MCC:"),
    code_rest: "ZIP:",
    indent: 200,
    total: Some("Sum up"),
    year: Some("Annual"),
    marks: &["&"],
    dates: Dates::MonthDay,
    kinds: Kinds::Terms {
        payment: &["PAID"],
        fee: &["FEE"],
        interest: &["INTEREST"],
        combined: false,
        account_first: false,
    },
    offset: 600,
    description_lead: 600,
    amount_lead: 4_000,
};

/// A row at height `y` of words placed at the given left edges, each character 500 wide.
fn row(page: u32, y: i32, words: &[(i32, &str)]) -> Row {
    let words: Vec<Word> = words
        .iter()
        .map(|&(x, text)| {
            let right = x + 500 * i32::try_from(text.chars().count()).unwrap();
            Word { text: text.to_owned(), region: Region { page, left: x, top: y, right, bottom: y + 1_000 } }
        })
        .collect();
    let region = span(&words.iter().collect::<Vec<_>>()).unwrap();
    Row { words, region }
}

const WHEN: i32 = 1_000;
const WHAT: i32 = 10_000;
const SUM: i32 = 50_000;

/// The closing date and column header, then these rows, 1,400 apart.
fn pages(rows: &[&[(i32, &str)]]) -> Vec<Vec<Row>> {
    let mut page = vec![
        row(1, 1_000, &[(WHEN, "Closing"), (WHAT, "06/20/25")]),
        row(1, 3_000, &[(WHEN, "When"), (WHAT, "What"), (SUM, "Sum")]),
    ];
    page.extend(rows.iter().enumerate().map(|(n, words)| row(1, 4_400 + 1_400 * i32::try_from(n).unwrap(), words)));
    vec![page]
}

fn drafted(rows: &[&[(i32, &str)]]) -> Result<Draft, Refusal> {
    walk(&LIST, &pages(rows))
}

fn refused(rows: &[&[(i32, &str)]]) -> &'static str {
    drafted(rows).map_or_else(|why| why.name(), |_| "read")
}

const LINE: &[(i32, &str)] = &[(WHEN, "06/01"), (WHAT, "SHOP"), (SUM, "1.00")];

#[test]
fn a_line_has_one_amount_and_nothing_outside_its_columns() {
    let draft = drafted(&[LINE, &[(WHEN, "06/02"), (4_000, "&"), (WHAT, "SHOP"), (SUM, "2.00")]]).unwrap();
    assert_eq!(draft.lines.len(), 2);
    assert_eq!(refused(&[&[(WHEN, "06/01"), (WHAT, "SHOP")]]), "bad-amount");
    assert_eq!(refused(&[&[(WHEN, "06/01"), (WHAT, "SHOP"), (SUM, "1.00"), (60_000, "2.00")]]), "unread-row");
    assert_eq!(refused(&[&[(100, "x"), (WHEN, "06/01"), (WHAT, "SHOP"), (SUM, "1.00")]]), "unread-row");
    assert_eq!(refused(&[&[(WHEN, "06/01"), (4_000, "x"), (WHAT, "SHOP"), (SUM, "1.00")]]), "unread-row");
}

#[test]
fn money_or_a_date_that_is_not_a_line_is_unread() {
    let written: &[(i32, &str)] = &[(WHAT, "Jan"), (13_000, "05,"), (16_000, "2025")];
    for stray in [&[(SUM, "1.00")][..], &[(WHAT, "1.00")], &[(WHAT, "06/01/25")], written] {
        assert_eq!(refused(&[stray]), "unread-row");
    }
    // A sub-heading holding money is not passed over.
    assert_eq!(refused(&[&[(WHEN, "Holder"), (SUM, "1.00")]]), "unread-row");
    // Not under a fee heading unless the amount stands alone in its band.
    assert_eq!(refused(&[&[(WHEN, "FEES")], &[(WHAT, "1.00")]]), "unread-row");
    assert_eq!(refused(&[&[(WHEN, "FEES")], &[(WHAT, "X"), (SUM, "1.00"), (54_000, "1.00")]]), "unread-row");
    let draft = drafted(&[&[(WHEN, "FEES")], &[(WHAT, "CHARGE"), (SUM, "1.00")]]).unwrap();
    assert!(draft.lines[0].kind == Kind::Fee && draft.lines[0].made.is_none());
}

#[test]
fn kinds_come_from_terms_without_a_heading() {
    let kinds: Vec<Kind> = drafted(&[
        &[(WHEN, "06/01"), (WHAT, "PAID"), (SUM, "1.00")],
        &[(WHEN, "06/01"), (WHAT, "FEE"), (SUM, "-1.00")],
        &[(WHEN, "06/01"), (WHAT, "FEE"), (SUM, "1.00")],
        &[(WHEN, "06/01"), (WHAT, "INTEREST"), (SUM, "1.00")],
        &[(WHEN, "06/01"), (WHAT, "COFFEE"), (SUM, "1.00")],
    ])
    .unwrap()
    .lines
    .iter()
    .map(|l| l.kind)
    .collect();
    assert_eq!(kinds, [Kind::Payment, Kind::Credit, Kind::Fee, Kind::Interest, Kind::Purchase]);
}

#[test]
fn only_a_row_close_below_and_aligned_continues() {
    let described = |rows: &[&[(i32, &str)]]| drafted(rows).unwrap().lines[0].description.len();
    assert_eq!(described(&[LINE, &[(WHAT, "MORE")], &[(WHAT + 200, "MORE")]]), 3);
    assert_eq!(described(&[LINE, &[(WHAT + 201, "ASIDE")]]), 1);
    assert_eq!(described(&[LINE, &[(WHEN, "Holder"), (WHAT, "NAME")], &[(WHAT, "MORE")]]), 1);
    assert_eq!(described(&[LINE, &[(WHEN, "note")], &[(WHAT, "MORE")]]), 1);
    // Two line heights at most.
    let mut far = pages(&[LINE]);
    far[0].push(row(1, 6_401, &[(WHAT, "MORE")]));
    assert_eq!(walk(&LIST, &far).unwrap().lines[0].description.len(), 1);
}

#[test]
fn a_page_without_a_header_ends_the_chain() {
    let header: &[(i32, &str)] = &[(WHEN, "When"), (WHAT, "What"), (SUM, "Sum")];
    let next = vec![row(3, 1_000, header), row(3, 2_400, &[(WHAT, "LATE")])];
    let mut two = pages(&[LINE]);
    two.push(next.clone());
    assert_eq!(walk(&LIST, &two).unwrap().lines[0].description.len(), 2);
    two.insert(1, vec![row(2, 1_000, &[(WHEN, "footer")])]);
    assert_eq!(walk(&LIST, &two).unwrap().lines[0].description.len(), 1);
}

#[test]
fn a_card_or_code_row_must_give_four_digits() {
    let draft = drafted(&[&[(WHEN, "Card"), (WHAT, "1234")], LINE, &[(WHAT, "MCC:"), (14_000, "5411")]]).unwrap();
    assert_eq!(draft.lines[0].card.as_ref().map(|c| c.value.as_str()), Some("1234"));
    assert_eq!(draft.lines[0].merchant_code.as_ref().map(|c| c.value.as_str()), Some("5411"));
    assert_eq!(refused(&[&[(WHEN, "Card"), (WHAT, "12")]]), "unread-row");
    let joined = drafted(&[LINE, &[(WHAT, "MCC:5411")]]).unwrap();
    assert_eq!(joined.lines[0].merchant_code.as_ref().map(|c| c.value.as_str()), Some("5411"));
    // Without four digits it is only more description.
    for odd in ["abcd", "54110"] {
        let odd = drafted(&[LINE, &[(WHAT, "MCC:"), (14_000, odd)]]).unwrap();
        assert!(odd.lines[0].merchant_code.is_none() && odd.lines[0].description.len() == 2);
    }
}

#[test]
fn after_the_end_label_only_a_line_like_row_is_refused() {
    let end: &[(i32, &str)] = &[(WHEN, "The"), (4_000, "End")];
    assert_eq!(refused(&[LINE, end, &[(WHAT, "1.00")], &[(WHAT, "06/01")]]), "read");
    assert_eq!(refused(&[LINE, end, &[(WHEN, "06/01"), (WHAT, "1.00")]]), "unread-row");
}

#[test]
fn a_label_value_is_beside_it_or_below_it() {
    let mut page = pages(&[
        &[(WHEN, "Subtotal"), (SUM, "1.00")],
        // A plain number or a rate first: a table or running text, passed over.
        &[(WHEN, "Total"), (WHAT, "of"), (14_000, "3"), (SUM, "7.00")],
        &[(WHEN, "Total"), (WHAT, "15.240%"), (SUM, "8.00")],
        &[(WHEN, "Total"), (WHAT, "on"), (14_000, "06/01/25"), (SUM, "2.00")],
        &[(WHEN, "Account"), (WHAT, "XXXX-1234")],
        &[(WHEN, "Account"), (WHAT, "matters")],
    ]);
    page[0].insert(0, row(1, 100, &[(WHEN, "Before")]));
    page[0].insert(1, row(1, 500, &[(WHEN, "9.00")]));
    let draft = walk(&LIST, &page).unwrap();
    assert_eq!(draft.previous.map(|m| m.value), Some(Money::from_cents(900)));
    assert_eq!(draft.report_total.map(|m| m.value), Some(Money::from_cents(200)));
    assert_eq!(draft.account.map(|a| a.value), Some("1234".to_owned()));
    assert!(draft.lines.is_empty());
    // Nothing below the label: no value.
    assert!(drafted(&[&[(WHEN, "Before")]]).unwrap().previous.is_none());
}

#[test]
fn a_label_that_cannot_be_parsed_is_refused() {
    assert_eq!(refused(&[&[(WHEN, "Total"), (SUM, "1O.00")]]), "bad-amount");
    assert_eq!(refused(&[&[(WHEN, "Account"), (WHAT, "XXXX")]]), "bad-amount");
    assert_eq!(refused(&[&[(WHEN, "Closing"), (WHAT, "02/30/25")]]), "bad-date");
    assert_eq!(refused(&[&[(WHEN, "Total"), (SUM, "1.00")], &[(WHEN, "Total"), (SUM, "2.00")]]), "label-conflict");
}

#[test]
fn without_a_closing_date_no_line_has_a_year() {
    let mut open = pages(&[LINE]);
    open[0].remove(0);
    assert_eq!(walk(&LIST, &open).map(|_| ()), Err(Refusal::MissingLabel(Label::Closing)));
    // What stopped the walk is still the answer when the year is unknown.
    open[0].push(row(1, 9_000, &[(SUM, "1.00")]));
    assert_eq!(walk(&LIST, &open).map(|_| ()).map_err(|e| e.name()), Err("unread-row"));
}

#[test]
fn recognition_needs_the_header_and_two_known_labels() {
    let mut pages = pages(&[LINE]);
    assert!(!recognises(&LIST, &pages));
    pages[0].push(row(1, 9_000, &[(WHEN, "Invented"), (6_000, "Paper")]));
    assert!(recognises(&LIST, &pages));
    pages[0].remove(1);
    assert!(!recognises(&LIST, &pages));
}

#[test]
fn a_block_total_is_the_lines_since_the_last_one_without_charges() {
    let total: &[(i32, &str)] = &[(WHEN, "Sum"), (3_000, "up"), (SUM, "1.00")];
    let fee: &[(i32, &str)] = &[(WHEN, "06/01"), (WHAT, "FEE"), (SUM, "9.00")];
    let interest: &[(i32, &str)] = &[(WHEN, "06/01"), (WHAT, "INTEREST"), (SUM, "7.00")];
    assert_eq!(refused(&[LINE, fee, interest, total, LINE, total]), "read");
    assert_eq!(refused(&[LINE, LINE, total]), "total");
    // The second total must not count the first block again.
    assert_eq!(refused(&[LINE, total, total]), "total");
    assert_eq!(refused(&[LINE, &[(WHEN, "Sum"), (3_000, "up")]]), "unread-row");
    assert_eq!(refused(&[LINE, &[(WHEN, "Sum"), (3_000, "up"), (WHAT, "1.00"), (SUM, "1.00")]]), "unread-row");
    // Nothing continues a line past a total.
    assert_eq!(drafted(&[LINE, total, &[(WHAT, "MORE")]]).unwrap().lines[0].description.len(), 1);
}

#[test]
fn rows_of_a_table_set_aside_are_kept_and_are_not_lines() {
    let heading: &[(i32, &str)] = &[(WHEN, "POINTS")];
    let end: &[(i32, &str)] = &[(WHEN, "The"), (4_000, "End")];
    let draft = drafted(&[LINE, heading, TABLE_LINE, &[(WHAT, "1.00")], end]).unwrap();
    assert_eq!((draft.lines.len(), draft.set_aside.len()), (1, 1));
    assert_eq!(draft.set_aside[0].top, 7_200);
    // It ends with its page: the next one is read again.
    let mut two = pages(&[LINE, heading, TABLE_LINE]);
    let mut next = pages(&[LINE]).remove(0);
    next.iter_mut().for_each(|r| r.region.page = 2);
    two.push(next);
    let draft = walk(&LIST, &two).unwrap();
    assert_eq!((draft.lines.len(), draft.set_aside.len()), (2, 1));
    // And at an end label, after which a line-like row is refused again.
    assert_eq!(refused(&[heading, end, LINE]), "unread-row");
}

#[test]
fn a_title_gives_the_years_of_a_report() {
    let mut page = pages(&[LINE]);
    page[0].insert(0, row(1, 100, &[(WHEN, "Annual"), (WHAT, "2025")]));
    page[0].remove(1);
    let draft = walk(&LIST, &page).unwrap();
    assert_eq!(draft.opening.map(|d| (d.value.month, d.value.day)), Some((1, 1)));
    assert_eq!(draft.closing.map(|d| (d.value.year, d.value.month)), Some((2025, 12)));
    page[0].insert(1, row(1, 300, &[(WHEN, "Annual"), (WHAT, "2024")]));
    assert_eq!(walk(&LIST, &page).map(|_| ()), Err(Refusal::LabelConflict(Label::Opening)));
}

#[test]
fn a_merchant_code_may_be_followed_only_by_the_listed_words() {
    let code = |rest: &[(i32, &str)]| {
        let mut words = vec![(WHAT, "MCC:"), (13_000, "5411")];
        words.extend_from_slice(rest);
        drafted(&[LINE, &words]).unwrap().lines[0].merchant_code.is_some()
    };
    assert!(code(&[(16_000, "ZIP:"), (19_000, "00000")]) && code(&[]));
    assert!(!code(&[(16_000, "AREA:"), (19_000, "00000")]));
}

#[test]
fn a_page_end_closes_the_area_and_the_last_line_goes_on_overleaf() {
    let turn: &[(i32, &str)] = &[(WHEN, "Turn"), (4_000, "over")];
    let header: &[(i32, &str)] = &[(WHEN, "When"), (WHAT, "What"), (SUM, "Sum")];
    let mut two = pages(&[LINE, turn, &[(WHAT, "1.00")]]);
    two.push(vec![row(2, 1_000, header), row(2, 2_400, &[(WHAT, "MCC:"), (14_000, "5411")])]);
    let draft = walk(&LIST, &two).unwrap();
    assert_eq!(draft.lines.len(), 1);
    assert!(draft.lines[0].merchant_code.as_ref().is_some_and(|c| c.region.page == 2));
}

/// A row of a table set aside: a third number stands right of the amount.
const TABLE_LINE: &[(i32, &str)] = &[(WHEN, "06/02"), (WHAT, "GIFT"), (SUM, "-9.99"), (60_000, "999")];
const HEADER: &[(i32, &str)] = &[(WHEN, "When"), (WHAT, "What"), (SUM, "Sum")];
const END: &[(i32, &str)] = &[(WHEN, "The"), (4_000, "End")];

#[test]
fn a_table_set_aside_ends_at_a_heading_or_the_column_header() {
    let table: &[(i32, &str)] = &[(WHEN, "POINTS")];
    let own: &[(i32, &str)] = &[(WHEN, "When"), (WHAT, "What"), (SUM, "Sum"), (60_000, "Bonus")];
    let fees: &[(i32, &str)] = &[(WHEN, "FEES")];
    let zero: &[(i32, &str)] = &[(WHEN, "06/03"), (WHAT, "SHOP"), (SUM, "0.00")];
    for after in [fees, HEADER] {
        let draft = drafted(&[LINE, table, own, TABLE_LINE, after, zero]).unwrap();
        assert_eq!((draft.lines.len(), draft.set_aside.len()), (2, 1));
    }
    // Without one, only a row with the third number is the table's.
    assert_eq!(refused(&[LINE, table, TABLE_LINE, LINE]), "unread-row");
    let unreadable: &[(i32, &str)] = &[(WHEN, "06/03"), (WHAT, "SHOP"), (SUM, "-5.O0")];
    assert_eq!(refused(&[table, unreadable]), "unread-row");
    let no_amount: &[(i32, &str)] = &[(WHEN, "06/03"), (WHAT, "SHOP"), (SUM, "-5.O0"), (60_000, "999")];
    assert_eq!(refused(&[table, no_amount]), "unread-row");
}

#[test]
fn the_account_ending_is_the_first_group_of_four_after_the_mask() {
    let account = |printed: &str| {
        let mut words = vec![(WHEN, "Account")];
        words.extend(printed.split(' ').enumerate().map(|(n, w)| (WHAT + 8_000 * i32::try_from(n).unwrap(), w)));
        match drafted(&[&words]) {
            Ok(draft) => Ok(draft.account.map(|a| a.value)),
            Err(why) => Err(why.name()),
        }
    };
    for printed in ["XXXX XXXX XXXX 1234", "XXXX-1234", "0000 0000 0000 1234", "1234", "**** 1234 06/20/25", "1234 Page 2"] {
        assert_eq!(account(printed), Ok(Some("1234".to_owned())), "{printed}");
    }
    for printed in [
        "XXXX XXXX XXXX 1234 03755",
        "XXXX XXXX XXXX 1234 1-800-555-0100",
        "XXXX-1234 03755",
        "0000 0000 0000 1234 03755",
        "1234 03755",
        "XXXX 12345",
        "XXXX 12 1234",
        "0000 1234",
    ] {
        assert_eq!(account(printed), Err("bad-amount"), "{printed}");
    }
}

#[test]
fn an_amount_that_cannot_be_read_is_not_passed_over_outside_the_area() {
    let dated = |text: &'static str| refused(&[LINE, END, &[(WHEN, "06/03"), (WHAT, "PAID"), (SUM, text)]]);
    for text in ["-50.O0", "50.O0", "1O.00", "50.00\u{FFFD}", "\u{FFFD}50.0O", "50.00CR", "12,50", "$l2.OO"] {
        assert!(unreadable_amount(text), "{text}");
        assert_eq!(dated(text), "unread-row", "{text}");
    }
    for text in ["1,234", "999", "15.240%", "05,", "e.g.", "2025", "$100", "page", "No.7"] {
        assert!(!unreadable_amount(text), "{text}");
        assert_eq!(dated(text), "read", "{text}");
    }
}

#[test]
fn a_card_row_outside_the_area_names_the_card_of_the_lines_below() {
    let first: &[(i32, &str)] = &[(WHEN, "Card"), (WHAT, "1111")];
    let second: &[(i32, &str)] = &[(WHEN, "Card"), (WHAT, "2222")];
    let mut two = pages(&[first, LINE]);
    two.push([second, HEADER, &[(WHAT, "MORE")], LINE].iter().enumerate()
        .map(|(n, words)| row(2, 1_000 + 1_400 * i32::try_from(n).unwrap(), words))
        .collect());
    let draft = walk(&LIST, &two).unwrap();
    let cards: Vec<&str> = draft.lines.iter().filter_map(|l| l.card.as_ref()).map(|c| c.value.as_str()).collect();
    assert_eq!(cards, ["1111", "2222"]);
    // It ends the line above: nothing continues it.
    assert_eq!(draft.lines[0].description.len(), 1);
    assert_eq!(refused(&[END, &[(WHEN, "Card"), (WHAT, "12")]]), "unread-row");
    // A number behind the masked one, or more than four digits, does not name a card.
    assert_eq!(refused(&[&[(WHEN, "Card"), (WHAT, "XXXX"), (WHAT + 3_000, "1234"), (WHAT + 6_000, "03755")]]), "unread-row");
    assert_eq!(refused(&[&[(WHEN, "Card"), (WHAT, "03755")]]), "unread-row");
}
