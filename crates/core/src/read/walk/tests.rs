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
    card: Some("Card"),
    sub_headings: &["Holder"],
    fixed: &["Subtotal"],
    code: Some("MCC:"),
    marks: &["&"],
    dates: Dates::MonthDay,
    kinds: Kinds::Terms { payment: &["PAID"], fee: &["FEE"], interest: &["INTEREST"], combined: false },
    offset: 600,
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
        &[(WHEN, "Total"), (WHAT, "of"), (14_000, "3"), (SUM, "2.00")],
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
