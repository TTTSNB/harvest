//! `harvest-cli accept`, the second half (W4-release task T7): his workbooks against HARVEST's. That a yes is
//! true, whatever fault is made: a cent, a line counted twice, a line in another category, a refund with the
//! wrong sign, a payment split over two of his lines, two payments on one line, a payment in one year and
//! his line in the next, a line that fits two payments. Every shop, category, day and amount is invented.
#![cfg(target_os = "macos")]
use harvest_cli::{
    accept::{
        books::{canonical, class_mark, nearest, Cand, class_of, effort, judge, line_mark, payment_mark, resolved, BadTarget, Category, Class, His, Line, Near, Output, Pay, Said, Targets, Year},
        signed_with, Check, Sign, Signed,
    },
    effort::Figures,
    past_check::Plan,
};
use harvest_core::read::{book::Sort, Date};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

fn date(year: i32, month: u8, day: u8) -> Date {
    Date { year, month, day }
}

/// A line of the workbook, in the cell B<row> of the first sheet.
fn line(row: u32, category: &str, cents: i64, said: Said) -> Line {
    Line {
        sheet: 1,
        column: 2,
        row,
        heading: format!("{category} heading"),
        category: Category::Cost(category.to_owned()),
        name: format!("Corner shop {row}"),
        day: String::new(),
        cents,
        times: 1,
        sort: Sort::Payment,
        said,
        near: vec![],
    }
}

/// A line that no payment can be joined to.
fn typed(row: u32, category: &str, cents: i64, sort: Sort) -> Line {
    Line { sort, ..line(row, category, cents, Said::Unmatched) }
}

fn pay(number: u64, category: &str, cents: i64) -> Pay {
    Pay { number, category: category.to_owned(), cents, day: date(2024, 3, u8::try_from(number).unwrap()), shop: format!("CORNER SHOP {number}"), paper: format!("Birch/statement-{number}.pdf"), page: "page 2".to_owned() }
}

/// A year in which his totals are what his lines add up to and the plan's are what the payments add up to.
fn year(lines: Vec<Line>, pays: Vec<Pay>) -> Year {
    let mut his: BTreeMap<String, i64> = BTreeMap::new();
    for l in &lines {
        if let Category::Cost(c) = &l.category {
            *his.entry(c.clone()).or_default() += l.cents;
        }
    }
    let totals = his.iter().map(|(c, says)| His { sheet: 1, column: 2, row: 1, heading: format!("{c} heading"), category: Category::Cost(c.clone()), says: *says, adds: *says }).collect();
    let mut plan: BTreeMap<String, i64> = BTreeMap::new();
    for p in &pays {
        *plan.entry(p.category.clone()).or_default() += p.cents;
    }
    Year { year: 2024, lines, totals, empty: 0, outside: 0, unused: vec![], pays, plan: Some(plan), elsewhere: BTreeMap::new(), until: None, refused: vec![] }
}

/// Two payments joined, one line of money paid with no paper, two typed (an estimate and a refund), and a
/// payment HARVEST has that his workbook has no line for: 160.00 of his, 132.00 of HARVEST's.
fn base() -> Year {
    year(
        vec![
            line(1, "Clay", 10_000, Said::To(vec![1])),
            line(2, "Clay", 2_500, Said::To(vec![2])),
            line(3, "Clay", 4_000, Said::Unmatched),
            typed(4, "Clay", 500, Sort::Estimate),
            typed(5, "Clay", -1_000, Sort::Refund),
        ],
        vec![pay(1, "Clay", 10_000), pay(2, "Clay", 2_500), pay(3, "Clay", 700)],
    )
}

fn judged(y: Year) -> Output {
    judge(&[y], &[2024], &Signed::default())
}

fn find<'a>(o: &'a Output, name: &str) -> &'a Check {
    o.checks.iter().find(|c| c.name == name).unwrap()
}

fn said(o: &Output) -> Vec<String> {
    o.checks.iter().map(Check::line).collect()
}

fn table<'a>(o: &'a Output, name: &str) -> &'a str {
    let more = o.tables.iter().find(|t| t.0 == name).map(|t| t.1.as_str());
    more.or_else(|| o.checks.iter().find(|c| c.name == name).map(|c| c.table.as_str())).unwrap()
}

/// The rows of a table below its heading, each cut at the tabs.
fn rows(text: &str) -> Vec<Vec<&str>> {
    text.lines().skip(1).map(|l| l.split('\t').collect()).collect()
}

/// Everything that may be signed, signed.
fn all_signed(o: &Output) -> Signed {
    Signed(o.marks.iter().filter(|m| m.0 != Sign::Class).map(|(sign, mark)| (*sign, *mark, "he looked".to_owned())).collect())
}

#[test]
fn a_difference_that_is_a_line_or_a_payment_to_the_cent_is_yes_once_each_is_signed() {
    let first = judged(base());
    assert_eq!(
        said(&first),
        [
            "workbooks years 1 without 0 lines 5 empty 0 outside 0 unsaid 0 unused 0 refused 0 unplanned 0 yes",
            "lines lines 5 joined 2 missing 1 unsure 0 carried 0 typed 2 open 0 payments 1 signed 0 left 4 no",
            "totals years 1 categories 1 equal 0 explained 1 wrong 0 yes",
        ]
    );
    // The table of the category says what each side has and what the lines make up.
    assert_eq!(rows(&first.checks[2].table), [["2024", "Clay", "160.00", "132.00", "'-28.00", "'-28.00", "0.00", "yes"]]);
    // What is not joined, both ways: three lines and a payment, with the place of each.
    let listed = rows(table(&first, "lines-2024"));
    assert_eq!(listed.len(), 4);
    let payment = listed.iter().find(|r| r[0] == "payment").unwrap();
    assert_eq!((payment[3], payment[4], payment[8], payment[9], payment[10], payment[12]), ("CORNER SHOP 3", "2024-03-03", "7.00", "Birch/statement-3.pdf", "page 2", "no"));
    assert_eq!(rows(table(&first, "spots")), Vec::<Vec<&str>>::new());

    let signed = all_signed(&first);
    assert_eq!(signed.0.len(), 4);
    let second = judge(&[base()], &[2024], &signed);
    assert_eq!(find(&second, "lines").line(), "lines lines 5 joined 2 missing 1 unsure 0 carried 0 typed 2 open 0 payments 1 signed 4 left 0 yes");
    assert!(rows(table(&second, "lines-2024")).iter().all(|r| r[12] == "yes"));
    assert_eq!(signed_with(&[], &signed, &BTreeSet::new(), &second.marks).line(), "signed lines 4 fit 4 stale 0 yes");
    // A signature that fits nothing now is stale.
    let stale = signed_with(&[], &signed, &BTreeSet::new(), &BTreeSet::new());
    assert_eq!(stale.line(), "signed lines 4 fit 0 stale 4 no");
}

#[test]
fn a_cent_that_no_line_explains_is_a_no_and_the_table_leads_to_it() {
    let mut y = base();
    y.plan.as_mut().unwrap().insert("Clay".to_owned(), 13_201);
    let o = judged(y);
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 0 wrong 1 no");
    assert!(table(&o, "totals").contains("\t0.01\tno\n"), "{}", table(&o, "totals"));
    let spots = table(&o, "spots");
    assert!(spots.contains("a difference that no line and no payment explains\t1\tB1\t'-27.99\t'-28.00\t'-0.01\t"), "{spots}");
    assert!(spots.contains("the plan's total of the category is not what its payments add up to"), "{spots}");

    // His own figure is a cent more than his lines.
    let mut y = base();
    y.totals[0].says += 1;
    y.totals[0].adds += 1;
    let o = judged(y);
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 0 wrong 1 no");
    assert!(table(&o, "spots").contains("his total is not what his lines add up to"));
    assert!(table(&o, "totals").contains("\t'-0.01\tno\n"), "{}", table(&o, "totals"));
}

#[test]
fn a_total_that_is_not_what_its_own_cells_add_up_to_is_a_no() {
    let mut y = base();
    y.totals[0].adds -= 100;
    let o = judged(y);
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 0 wrong 1 no");
    assert!(table(&o, "spots").contains("his total is not what its own cells add up to\t1\tB1\t160.00\t159.00"), "{}", table(&o, "spots"));
}

#[test]
fn a_line_counted_twice_is_a_no() {
    // The reader gave a line twice, and his total has it once.
    let mut y = base();
    y.lines.push(y.lines[0].clone());
    let o = judged(y);
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 0 wrong 1 no");
    let spots = table(&o, "spots");
    assert!(spots.contains("this payment is joined to more than one line"), "{spots}");
    assert!(spots.contains("his total is not what his lines add up to"), "{spots}");

    // The line is twice in his sheet, and his total has both: HARVEST has one payment.
    let twice = year(
        vec![line(1, "Clay", 10_000, Said::To(vec![1])), line(2, "Clay", 10_000, Said::To(vec![1]))],
        vec![pay(1, "Clay", 10_000)],
    );
    let o = judged(twice);
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 0 wrong 1 no");
    assert!(table(&o, "spots").contains("this payment is joined to more than one line\t1\tB1\t100.00\t200.00"), "{}", table(&o, "spots"));
}

#[test]
fn a_line_in_another_category_than_its_payment_is_a_no_in_both() {
    let o = judged(year(
        vec![line(1, "Clay", 10_000, Said::To(vec![1])), line(2, "Glaze", 2_500, Said::To(vec![2]))],
        vec![pay(1, "Clay", 10_000), pay(2, "Clay", 2_500)],
    ));
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 2 equal 0 explained 1 wrong 1 no");
    assert!(table(&o, "spots").contains("this line has a payment, which HARVEST counts elsewhere or not at all\t1\tB2\t25.00\t0.00"), "{}", table(&o, "spots"));
    // The payment HARVEST counts under Clay is one his workbook has no line for there.
    assert_eq!(find(&o, "lines").line(), "lines lines 2 joined 2 missing 0 unsure 0 carried 0 typed 0 open 0 payments 1 signed 0 left 1 no");
}

#[test]
fn a_payment_that_is_elsewhere_in_harvest_is_told_where() {
    let mut y = year(vec![line(1, "Clay", 10_000, Said::To(vec![1]))], vec![]);
    y.elsewhere.insert(1, "personal".to_owned());
    let o = judged(y);
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 0 wrong 1 no");
    assert!(table(&o, "spots").contains("\tpersonal\t"), "{}", table(&o, "spots"));
}

#[test]
fn a_refund_with_the_wrong_sign_is_a_no_and_with_the_right_one_is_explained() {
    let refund = typed(2, "Clay", -1_000, Sort::Refund);
    let right = year(vec![line(1, "Clay", 10_000, Said::To(vec![1])), refund], vec![pay(1, "Clay", 10_000)]);
    let o = judged(right.clone());
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 1 wrong 0 yes");
    // The refund is a line that no payment is joined to, and is told so.
    assert_eq!(rows(table(&o, "lines-2024")).len(), 1);
    assert_eq!(rows(table(&o, "lines-2024"))[0][..3], ["typed", "1", "B2"]);

    let mut wrong = right;
    wrong.lines[1].cents = 1_000;
    let o = judged(wrong);
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 0 wrong 1 no");
    assert!(table(&o, "spots").contains("his total is not what his lines add up to"), "{}", table(&o, "spots"));
}

#[test]
fn a_payment_split_over_two_of_his_lines_is_explained_only_by_all_three() {
    // HARVEST counts the payment as his cost; his workbook has two lines for it, with no paper joined.
    let both = year(vec![line(1, "Clay", 6_000, Said::Unmatched), line(2, "Clay", 4_000, Said::Unmatched)], vec![pay(1, "Clay", 10_000)]);
    let first = judged(both.clone());
    assert_eq!(find(&first, "totals").line(), "totals years 1 categories 1 equal 1 explained 0 wrong 0 yes");
    assert_eq!(find(&first, "lines").line(), "lines lines 2 joined 0 missing 2 unsure 0 carried 0 typed 0 open 0 payments 1 signed 0 left 3 no");
    let signed = all_signed(&first);
    assert_eq!(signed.0.len(), 3);
    assert!(judge(std::slice::from_ref(&both), &[2024], &signed).checks.iter().all(|c| c.yes));
    // One of the three left out, and it is still a no.
    let part = Signed(signed.0[..2].to_vec());
    assert_eq!(find(&judge(&[both], &[2024], &part), "lines").line(), "lines lines 2 joined 0 missing 2 unsure 0 carried 0 typed 0 open 0 payments 1 signed 2 left 1 no");

    // HARVEST has the payment under no category of his: the two lines explain all of the difference.
    let none = year(vec![line(1, "Clay", 6_000, Said::Unmatched), line(2, "Clay", 4_000, Said::Unmatched)], vec![]);
    let o = judged(none);
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 1 wrong 0 yes");
    assert_eq!(find(&o, "lines").line(), "lines lines 2 joined 0 missing 2 unsure 0 carried 0 typed 0 open 0 payments 0 signed 0 left 2 no");
}

#[test]
fn two_payments_on_one_line_are_its_two_payments_and_one_of_them_is_a_no() {
    let mut twice = line(1, "Clay", 10_000, Said::To(vec![1, 2]));
    twice.times = 2;
    let both = year(vec![twice.clone()], vec![pay(1, "Clay", 5_000), pay(2, "Clay", 5_000)]);
    let o = judged(both);
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 1 explained 0 wrong 0 yes");
    assert_eq!(find(&o, "lines").line(), "lines lines 1 joined 1 missing 0 unsure 0 carried 0 typed 0 open 0 payments 0 signed 0 left 0 yes");

    // HARVEST has only one of the two.
    let o = judged(year(vec![twice], vec![pay(1, "Clay", 5_000)]));
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 0 wrong 1 no");
    assert!(table(&o, "spots").contains("this line is not what its payments are\t1\tB1\t100.00\t50.00"), "{}", table(&o, "spots"));
}

#[test]
fn a_payment_in_one_year_and_his_line_in_the_next_are_both_told() {
    let december = Pay { day: date(2024, 12, 30), ..pay(2, "Clay", 5_000) };
    let mut one = year(vec![line(1, "Clay", 10_000, Said::To(vec![1]))], vec![pay(1, "Clay", 10_000), december]);
    one.year = 2024;
    let mut january = typed(1, "Clay", 5_000, Sort::Payment);
    january.day = "2025-01-02".to_owned();
    let mut next = year(vec![january], vec![]);
    next.year = 2025;
    let first = judge(&[one.clone(), next.clone()], &[2024, 2025], &Signed::default());
    assert_eq!(find(&first, "totals").line(), "totals years 2 categories 2 equal 0 explained 2 wrong 0 yes");
    assert_eq!(find(&first, "lines").line(), "lines lines 2 joined 1 missing 1 unsure 0 carried 0 typed 0 open 0 payments 1 signed 0 left 2 no");
    assert_eq!(rows(table(&first, "lines-2024")).len(), 1);
    assert_eq!(rows(table(&first, "lines-2025")).len(), 1);
    let second = judge(&[one, next], &[2024, 2025], &all_signed(&first));
    assert!(second.checks.iter().all(|c| c.yes), "{:?}", said(&second));
}

#[test]
fn a_line_that_fits_two_payments_is_open_and_the_payments_are_listed() {
    let o = judged(year(vec![Line { said: Said::Open, ..line(1, "Clay", 5_000, Said::Open) }], vec![pay(1, "Clay", 5_000), pay(2, "Clay", 5_000)]));
    assert_eq!(find(&o, "lines").line(), "lines lines 1 joined 0 missing 0 unsure 0 carried 0 typed 0 open 1 payments 2 signed 0 left 3 no");
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 1 wrong 0 yes");
    let classes: Vec<&str> = rows(table(&o, "lines-2024")).iter().map(|r| r[0]).collect();
    assert_eq!(classes.iter().filter(|c| **c == "payment").count(), 2);
    assert_eq!(classes.iter().filter(|c| **c == "open").count(), 1);
}

#[test]
fn every_line_is_in_exactly_one_class() {
    let mut carried = line(1, "Clay", 100, Said::Carried);
    assert_eq!(class_of(&carried), Class::Carried);
    assert_eq!(class_of(&line(1, "Clay", 100, Said::To(vec![1]))), Class::Joined);
    assert_eq!(class_of(&line(1, "Clay", 100, Said::Open)), Class::Open);
    assert_eq!(class_of(&line(1, "Clay", 100, Said::Unmatched)), Class::Missing);
    for sort in [Sort::Several, Sort::Sum, Sort::Shared, Sort::Estimate, Sort::Refund] {
        assert_eq!(class_of(&typed(1, "Clay", 100, sort)), Class::Typed, "{sort:?}");
    }
    // What a carried line is does not depend on its sort.
    carried.sort = Sort::Estimate;
    assert_eq!(class_of(&carried), Class::Carried);
    let names: BTreeSet<&str> = [Class::Joined, Class::Missing, Class::Carried, Class::Typed, Class::Open].iter().map(|c| c.name()).collect();
    assert_eq!(names.len(), 5);
}

#[test]
fn a_line_under_a_heading_that_is_no_cost_is_listed_and_needs_no_signature() {
    let mut personal = line(2, "Clay", 3_000, Said::Unmatched);
    personal.category = Category::NoCost;
    let o = judged(year(vec![line(1, "Clay", 10_000, Said::To(vec![1])), personal], vec![pay(1, "Clay", 10_000)]));
    assert_eq!(find(&o, "lines").line(), "lines lines 2 joined 1 missing 1 unsure 0 carried 0 typed 0 open 0 payments 0 signed 0 left 0 yes");
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 1 explained 0 wrong 0 yes");
    let listed = rows(table(&o, "lines-2024"));
    assert_eq!((listed.len(), listed[0][6], listed[0][12]), (1, "no cost of the business", "not needed"));
    assert!(o.marks.is_empty());
}

#[test]
fn a_heading_without_a_word_of_his_a_refused_answer_and_a_plan_that_failed_are_each_a_no() {
    let mut unsaid = line(1, "Clay", 100, Said::Unmatched);
    unsaid.category = Category::Unsaid;
    let o = judged(year(vec![unsaid, line(2, "Clay", 10_000, Said::To(vec![1]))], vec![pay(1, "Clay", 10_000)]));
    assert_eq!(find(&o, "workbooks").line(), "workbooks years 1 without 0 lines 2 empty 0 outside 0 unsaid 1 unused 0 refused 0 unplanned 0 no");
    assert!(table(&o, "workbooks").contains("books.tsv has no word for this heading (1 lines)\t1\tB1\tClay heading"), "{}", table(&o, "workbooks"));

    let mut refused = base();
    refused.refused = vec![(1, 2, 7)];
    let o = judged(refused);
    assert_eq!(find(&o, "workbooks").line(), "workbooks years 1 without 0 lines 5 empty 0 outside 0 unsaid 0 unused 0 refused 1 unplanned 0 no");
    assert!(table(&o, "workbooks").contains("the records did not take the answer made from this line\t1\tB7"));

    let mut broken = base();
    broken.plan = None;
    let o = judged(broken);
    assert_eq!(find(&o, "workbooks").line(), "workbooks years 1 without 0 lines 5 empty 0 outside 0 unsaid 0 unused 0 refused 0 unplanned 1 no");
    assert!(!find(&o, "totals").yes);
}

#[test]
fn a_sheet_that_no_total_of_his_fits_is_not_compared_and_so_is_a_no_until_he_signs_it() {
    let mut y = base();
    y.unused = vec![(3, "Notes".to_owned())];
    let first = judged(y.clone());
    assert_eq!(find(&first, "workbooks").line(), "workbooks years 1 without 0 lines 5 empty 0 outside 0 unsaid 0 unused 1 refused 0 unplanned 0 no");
    let row = rows(table(&first, "workbooks")).remove(0);
    assert_eq!((row[1], row[2], row[4], row[5].len()), ("no total of his fits this sheet, so what is on it is not compared", "3", "Notes", 64));
    // The three lines and the payment, and the sheet.
    let signed = all_signed(&first);
    assert_eq!(signed.0.len(), 5);
    assert!(judge(&[y], &[2024], &signed).checks[0].yes);
}

#[test]
fn a_year_without_a_workbook_or_a_book_without_lines_has_nothing_to_look_at() {
    let o = judge(&[base()], &[2023, 2024, 2025], &Signed::default());
    assert_eq!(find(&o, "workbooks").line(), "workbooks years 1 without 2 lines 5 empty 0 outside 0 unsaid 0 unused 0 refused 0 unplanned 0 no");
    assert!(table(&o, "workbooks").contains("2023\tno workbook of this year in books.tsv"));
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 1 wrong 0 no");

    let o = judge(&[], &[2024], &Signed::default());
    assert_eq!(said(&o), [
        "workbooks years 0 without 1 lines 0 empty 0 outside 0 unsaid 0 unused 0 refused 0 unplanned 0 nothing 1 no",
        "lines lines 0 joined 0 missing 0 unsure 0 carried 0 typed 0 open 0 payments 0 signed 0 left 0 nothing 1 no",
        "totals years 0 categories 0 equal 0 explained 0 wrong 0 nothing 1 no",
    ]);
}

#[test]
fn what_is_counted_and_not_in_a_total_is_counted_and_told() {
    let mut y = base();
    y.empty = 3;
    y.outside = 2;
    let o = judged(y);
    assert_eq!(find(&o, "workbooks").line(), "workbooks years 1 without 0 lines 5 empty 3 outside 2 unsaid 0 unused 0 refused 0 unplanned 0 yes");
    assert!(table(&o, "workbooks").contains("numbers in his category columns that no total adds, which no total counts\t\t\t2"));
}

#[test]
fn the_last_year_is_held_to_the_lines_entered_in_it() {
    let joined = line(1, "Clay", 10_000, Said::To(vec![1]));
    let mut pays = vec![pay(1, "Clay", 10_000), pay(2, "Clay", 3_000), pay(3, "Clay", 4_000)];
    pays[0].day = date(2025, 2, 1);
    pays[1].day = date(2025, 2, 2);
    pays[2].day = date(2025, 9, 1);
    let mut y = year(vec![joined], pays);
    y.year = 2025;
    // Without a last day, every payment is asked for.
    let all = judge(&[y.clone()], &[2025], &Signed::default());
    assert_eq!(find(&all, "lines").line(), "lines lines 1 joined 1 missing 0 unsure 0 carried 0 typed 0 open 0 payments 2 signed 0 left 2 no");
    assert_eq!(find(&all, "totals").line(), "totals years 1 categories 1 equal 0 explained 1 wrong 0 yes");
    // With one, what comes after it is told and not asked for, and is no part of the difference.
    y.until = Some(date(2025, 6, 30));
    let held = judge(&[y], &[2025], &Signed::default());
    assert_eq!(find(&held, "lines").line(), "lines lines 1 joined 1 missing 0 unsure 0 carried 0 typed 0 open 0 payments 1 signed 0 left 1 no");
    assert_eq!(find(&held, "totals").line(), "totals years 1 categories 1 equal 0 explained 1 wrong 0 yes");
    let later = rows(table(&held, "lines-2025")).into_iter().find(|r| r[0] == "later").unwrap().len();
    assert_eq!(later, 14);
    assert_eq!(held.marks.len(), 1);
}

#[test]
fn a_mark_changes_when_the_line_or_the_payment_does_and_alike_payments_are_two() {
    let a = line(1, "Clay", 100, Said::Unmatched);
    let (b, c) = (Line { cents: 101, ..a.clone() }, Line { name: "Corner shop 9".to_owned(), ..a.clone() });
    let d = Line { said: Said::Open, ..a.clone() };
    let marks: BTreeSet<[u8; 32]> = [&a, &b, &c, &d].iter().map(|l| line_mark(2024, l)).collect();
    assert_eq!(marks.len(), 4);
    assert_ne!(line_mark(2024, &a), line_mark(2023, &a));
    assert_eq!(line_mark(2024, &a), line_mark(2024, &a.clone()));
    let day = date(2024, 3, 3);
    let one = payment_mark(2024, &day, 700, "SHOP", "Clay", 1);
    assert_ne!(one, payment_mark(2024, &day, 700, "SHOP", "Clay", 2));
    assert_ne!(one, payment_mark(2024, &day, 701, "SHOP", "Clay", 1));
    assert_ne!(one, payment_mark(2024, &day, 700, "SHOP", "Glaze", 1));

    // Two payments that are alike in everything but their number are signed one by one.
    let twin = |n| Pay { shop: "CORNER SHOP".to_owned(), day: date(2024, 3, 3), ..pay(n, "Clay", 700) };
    let y = year(vec![], vec![twin(1), twin(2)]);
    let o = judged(y.clone());
    assert_eq!(o.marks.len(), 2);
    let one = Signed(all_signed(&o).0[..1].to_vec());
    assert_eq!(find(&judge(&[y], &[2024], &one), "lines").line(), "lines lines 0 joined 0 missing 0 unsure 0 carried 0 typed 0 open 0 payments 2 signed 1 left 1 nothing 1 no");
}

#[test]
fn what_he_signs_for_a_line_or_a_payment_is_read_back() {
    let (a, b) = ("ab".repeat(32), "01".repeat(32));
    let signed = Signed::read(&format!("line\t{a}\tno paper\npayment\t{b}\tcash\nline\t{b}\tthe same hash, another kind\n")).unwrap();
    assert_eq!(signed.0.iter().map(|s| s.0).collect::<Vec<_>>(), [Sign::Line, Sign::Payment, Sign::Line]);
    assert!(Signed::read(&format!("line\t{a}\tr\nline\t{a}\tagain\n")).is_err());
    assert!(Signed::read(&format!("lines\t{a}\tr\n")).is_err());
}

#[test]
fn the_spots_are_sorted_by_the_size_of_the_difference() {
    // Two lines whose payments are not theirs: one by a euro, one by a cent.
    let o = judged(year(
        vec![line(1, "Clay", 5_000, Said::To(vec![1])), line(2, "Clay", 10_000, Said::To(vec![2]))],
        vec![pay(1, "Clay", 4_999), pay(2, "Clay", 9_000)],
    ));
    let spots: Vec<Vec<&str>> = rows(table(&o, "spots")).into_iter().filter(|r| r[2] == "this line is not what its payments are").collect();
    assert_eq!(spots.iter().map(|r| r[3..5].join("/")).collect::<Vec<_>>(), ["1/B2", "1/B1"]);
}

#[test]
fn the_screen_holds_counts_and_words_and_nothing_of_his() {
    let o = judged(base());
    for line in said(&o) {
        assert!(line.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b' '), "{line}");
        for private in ["Clay", "Corner", "CORNER", "Birch", "2024-03"] {
            assert!(!line.contains(private), "{line}");
        }
    }
}

#[test]
fn the_effort_is_held_to_what_was_written_down_before_the_run() {
    let targets = Targets::read("# written first\n\ndecisions\t2023\t30\ndecisions\t2024\t25\ndecisions\t2025\t40\n").unwrap();
    assert_eq!(targets.0.len(), 3);
    let figures = |decisions| Figures { decisions, clicks: decisions, after: [40, 70, 95], held: 2, answers_for_held: 1, without_charge: 0 };
    let years = [2023, 2024, 2025];
    let good = effort(&[(2023, figures(30)), (2024, figures(12)), (2025, figures(1))], &years, &targets);
    assert_eq!(good.line(), "effort years 3 targets 3 decisions 43 over 0 yes");
    assert_eq!(rows(&good.table)[0], ["2023", "30", "30", "30", "40", "70", "95", "2", "1", "0", "yes"]);
    // One decision more than the target, a year left out, a year without a target, a stray answer.
    let over = effort(&[(2023, figures(31)), (2024, figures(12)), (2025, figures(1))], &years, &targets);
    assert_eq!(over.line(), "effort years 3 targets 3 decisions 44 over 1 no");
    assert_eq!(rows(&over.table)[0][0], "2023");
    assert_eq!(effort(&[(2023, figures(30)), (2024, figures(12))], &years, &targets).line(), "effort years 2 targets 3 decisions 42 over 1 no");
    assert_eq!(effort(&[(2024, figures(1))], &[2024], &Targets::default()).line(), "effort years 1 targets 0 decisions 1 over 1 no");
    let stray = Figures { without_charge: 1, ..figures(1) };
    assert_eq!(effort(&[(2024, stray)], &[2024], &targets).line(), "effort years 1 targets 1 decisions 1 over 1 no");
    assert_eq!(effort(&[], &[], &targets).line(), "effort years 0 targets 0 decisions 0 over 0 nothing 1 no");
}

#[test]
fn the_targets_file_is_read_line_by_line() {
    assert_eq!(Targets::read("\u{feff}decisions\t2024\t25\r\n").unwrap().0.get(&2024), Some(&25));
    for (n, bad) in ["decisions\t2024", "decisions\t24\t25", "decisions\t2024\tmany", "decisions\t2024\t-1", "targets\t2024\t25", "decisions\t2024\t25\tmore", "decisions\t2024\t25\ndecisions\t2024\t26"].iter().enumerate() {
        let want = if bad.contains("26") { 2 } else { 1 };
        assert_eq!(Targets::read(bad), Err(BadTarget(want)), "{n}: {bad}");
    }
    assert_eq!(BadTarget(3).to_string(), "line 3 of targets.txt is not in its form");
}

#[test]
fn a_category_written_two_ways_is_one_and_a_path_is_below_the_folder() {
    let plan = Plan {
        books: vec![("a.xlsx".into(), 2023), ("/elsewhere/b.xlsx".into(), 2024)],
        headings: vec![("Pottery".into(), Some("Clay Supplies".into())), ("Pottery 2".into(), Some("clay supplies".into())), ("Rent".into(), None), ("Glazes".into(), Some("Glaze & more".into()))],
    };
    let one = canonical(&plan);
    assert_eq!(one.headings.iter().map(|h| h.1.as_deref()).collect::<Vec<_>>(), [Some("Clay Supplies"), Some("Clay Supplies"), None, Some("Glaze & more")]);
    let whole = resolved(one, Path::new("/dir"));
    assert_eq!(whole.books, vec![("/dir/a.xlsx".into(), 2023), ("/elsewhere/b.xlsx".into(), 2024)]);
}

fn near(day: Date, shop: &str, same_day: bool) -> Near {
    Near { day, shop: shop.to_owned(), paper: "Birch/statement-9.pdf".to_owned(), page: "page 3".to_owned(), same_day }
}

#[test]
fn a_line_is_missing_only_if_no_payment_of_its_amount_is_on_the_papers() {
    let mut unsure = line(3, "Clay", 4_000, Said::Unmatched);
    unsure.near = vec![near(date(2024, 3, 3), "OTHER SHOP", true), near(date(2024, 3, 9), "THIRD SHOP", false)];
    assert_eq!(class_of(&unsure), Class::Unsure);
    assert_eq!(class_of(&line(3, "Clay", 4_000, Said::Unmatched)), Class::Missing);
    // Only a line of money paid is unsure: a typed one has no payment to be joined to, and a carried one no wish to be.
    assert_eq!(class_of(&Line { sort: Sort::Estimate, ..unsure.clone() }), Class::Typed);
    assert_eq!(class_of(&Line { said: Said::Carried, ..unsure.clone() }), Class::Carried);
    let o = judged(year(vec![line(1, "Clay", 10_000, Said::To(vec![1])), unsure.clone(), line(4, "Clay", 500, Said::Unmatched)], vec![pay(1, "Clay", 10_000)]));
    assert_eq!(find(&o, "lines").line(), "lines lines 3 joined 1 missing 1 unsure 1 carried 0 typed 0 open 0 payments 0 signed 0 left 2 no");
    // The table gives the payments, the same day first, with day, name, paper and place.
    let listed = rows(table(&o, "lines-2024"));
    let row = listed.iter().find(|r| r[0] == "unsure").unwrap();
    assert_eq!(row[13], "2024-03-03 OTHER SHOP Birch/statement-9.pdf page 3 (same day) | 2024-03-09 THIRD SHOP Birch/statement-9.pdf page 3");
    assert_eq!(listed.iter().find(|r| r[0] == "missing").unwrap()[13], "");
    // The mark of a line changes with its class.
    assert_ne!(line_mark(2024, &unsure), line_mark(2024, &Line { near: vec![], ..unsure }));
}

#[test]
fn a_class_of_a_year_is_signed_by_how_many_lines_and_what_sum_and_by_nothing_else() {
    let lines = || vec![line(1, "Clay", 10_000, Said::To(vec![1])), line(2, "Clay", 4_000, Said::Unmatched), line(3, "Clay", 2_500, Said::Unmatched), typed(4, "Clay", 500, Sort::Estimate)];
    let y = || year(lines(), vec![pay(1, "Clay", 10_000)]);
    let judge_with = |text: &str| judge(&[y()], &[2024], &Signed::read(text).unwrap());
    let said = |o: &Output| find(o, "lines").line();
    assert_eq!(said(&judge_with("")), "lines lines 4 joined 1 missing 2 unsure 0 carried 0 typed 1 open 0 payments 0 signed 0 left 3 no");
    // Exactly two lines of 65.00 cover the two missing ones, and the table says so.
    let both = judge_with("class\t2024\tmissing\t2\t6500\tthe papers of those months are lost\n");
    assert_eq!(said(&both), "lines lines 4 joined 1 missing 2 unsure 0 carried 0 typed 1 open 0 payments 0 signed 2 left 1 no");
    assert_eq!(rows(table(&both, "lines-2024")).iter().filter(|r| r[12] == "class").count(), 2);
    assert_eq!(rows(&both.checks[1].table).iter().find(|r| r[1] == "missing").map(|r| (r[4], r[5])), Some(("2", "6500")));
    // Another count, another sum, another class, another year: stale, and nothing is signed.
    for stale in ["class\t2024\tmissing\t3\t6500\tr", "class\t2024\tmissing\t2\t6501\tr", "class\t2024\tunsure\t2\t6500\tr", "class\t2023\tmissing\t2\t6500\tr"] {
        let signed = Signed::read(&format!("{stale}\n")).unwrap();
        let o = judge(&[y()], &[2024], &signed);
        assert_eq!(said(&o), "lines lines 4 joined 1 missing 2 unsure 0 carried 0 typed 1 open 0 payments 0 signed 0 left 3 no", "{stale}");
        assert_eq!(signed_with(&[], &signed, &BTreeSet::new(), &o.marks).line(), "signed lines 1 fit 0 stale 1 no", "{stale}");
    }
    let o = judge_with("class\t2024\tmissing\t2\t6500\tr\nclass\t2024\ttyped\t1\t500\tr\n");
    assert_eq!(said(&o), "lines lines 4 joined 1 missing 2 unsure 0 carried 0 typed 1 open 0 payments 0 signed 3 left 0 yes");
    let signed = Signed::read("class\t2024\tmissing\t2\t6500\tr\n").unwrap();
    assert_eq!(signed_with(&[], &signed, &BTreeSet::new(), &judge(&[y()], &[2024], &signed).marks).line(), "signed lines 1 fit 1 stale 0 yes");
    assert_eq!(class_mark(2024, "missing", 2, 6_500), class_mark(2024, "missing", 2, 6_500));
}

#[test]
fn lines_signed_one_by_one_are_taken_off_before_the_class_is_counted() {
    let y = year(vec![line(2, "Clay", 4_000, Said::Unmatched), line(3, "Clay", 2_500, Said::Unmatched)], vec![]);
    let first = judge(std::slice::from_ref(&y), &[2024], &Signed::default());
    let one = Signed(first.marks.iter().filter(|m| m.0 == Sign::Line).take(1).map(|(s, m)| (*s, *m, "looked".to_owned())).collect());
    // Which one was signed: the other is what is left, by its count and its sum.
    let left = rows(table(&judge(std::slice::from_ref(&y), &[2024], &one), "lines-2024")).into_iter().find(|r| r[12] == "no").unwrap()[7].to_owned();
    let cents = if left == "40.00" { 4_000 } else { 2_500 };
    let text = |count: u32, cents: i64| format!("class\t2024\tmissing\t{count}\t{cents}\tr\n");
    let covered = |text: &str| {
        let mut all = one.0.clone();
        all.extend(Signed::read(text).unwrap().0);
        find(&judge(std::slice::from_ref(&y), &[2024], &Signed(all)), "lines").line()
    };
    assert_eq!(covered(&text(1, cents)), "lines lines 2 joined 0 missing 2 unsure 0 carried 0 typed 0 open 0 payments 0 signed 2 left 0 yes");
    // The class as it was before the one was signed is stale.
    assert_eq!(covered(&text(2, 6_500)), "lines lines 2 joined 0 missing 2 unsure 0 carried 0 typed 0 open 0 payments 0 signed 1 left 1 no");
}

#[test]
fn a_payment_and_a_total_are_never_signed_by_class() {
    for text in ["class\t2024\tpayment\t1\t700\tr", "class\t2024\ttotals\t1\t700\tr", "class\t2024\tjoined\t1\t700\tr", "class\t2024\tmissing\t1\t700\t ", "class\t24\tmissing\t1\t700\tr", "class\t2024\tmissing\tmany\t700\tr", "class\t2024\tmissing\t1\tr", "class\t2024\tmissing\t1\t700\tr\nclass\t2024\tmissing\t2\t800\tr"] {
        assert!(Signed::read(text).is_err(), "{text}");
    }
    // A class that covers every line leaves a payment HARVEST counts and a wrong total as they are.
    let mut y = base();
    y.plan.as_mut().unwrap().insert("Clay".to_owned(), 13_201);
    let text = "class\t2024\tmissing\t1\t4000\tr\nclass\t2024\ttyped\t2\t-500\tr\n";
    let o = judge(&[y], &[2024], &Signed::read(text).unwrap());
    assert_eq!(find(&o, "lines").line(), "lines lines 5 joined 2 missing 1 unsure 0 carried 0 typed 2 open 0 payments 1 signed 3 left 1 no");
    assert_eq!(find(&o, "totals").line(), "totals years 1 categories 1 equal 0 explained 0 wrong 1 no");
}

#[test]
fn the_payments_a_line_may_be_are_of_its_amount_not_taken_not_held_and_near_its_year() {
    let cand = |day: Date, cents: i64| Cand { day, cents, taken: false, held: false };
    let pool = [
        cand(date(2024, 5, 9), 4_000),
        cand(date(2024, 5, 3), 4_000),
        cand(date(2024, 5, 3), -4_000),
        Cand { taken: true, ..cand(date(2024, 5, 3), 4_000) },
        Cand { held: true, ..cand(date(2024, 5, 3), 4_000) },
        cand(date(2024, 5, 3), 4_001),
        cand(date(2023, 12, 1), 4_000),
        cand(date(2023, 11, 30), 4_000),
        cand(date(2025, 1, 31), 4_000),
        cand(date(2025, 2, 1), 4_000),
        cand(date(2024, 6, 1), 8_000),
    ];
    // His day first (the same day, then the nearest); the amount either of one payment or of all, either sign.
    assert_eq!(nearest(2024, Some(date(2024, 5, 3)), 4_000, 4_000, &pool), vec![(1, true), (2, true), (0, false)]);
    assert_eq!(nearest(2024, Some(date(2024, 6, 1)), 2_000, 8_000, &pool), vec![(10, true)]);
    // Without a day: all the same, the earliest first; never more than three, and none of the second month
    // before the year or after it.
    assert_eq!(nearest(2024, None, 4_000, 4_000, &pool), vec![(6, false), (1, false), (2, false)]);
    assert_eq!(nearest(2024, None, 4_000, 4_000, &pool[7..]), vec![(1, false)]);
    assert_eq!(nearest(2024, None, 4_000, 4_000, &pool[9..10]), vec![]);
}
