//! Invented statements in, proven readings or named refusals out. The truth comes from the generator,
//! which does not depend on the reader.
use harvest_core::{
    money::Money,
    pdf::{Engine, Page, PdfError},
    read::{read, Date, Kind, Label, Proof, Reading, Refusal},
    rows::{Region, Traced},
};
use harvest_synth::{fits, make, Drawn, Flaw, Hiding, Made, Plan, Printed, Shape, Trait, Truth};
use std::path::{Path, PathBuf};

const SHAPES: [Shape; 3] = [Shape::TwoDateCard, Shape::OneDateCard, Shape::CardYearReport];
const CARDS: [Shape; 2] = [Shape::TwoDateCard, Shape::OneDateCard];

fn engine() -> Engine {
    let path = std::env::var_os("HARVEST_PDFIUM").map(PathBuf::from).unwrap_or_else(|| {
        let (target, name) = if cfg!(windows) {
            ("x86_64-pc-windows-msvc", "pdfium.dll")
        } else {
            ("aarch64-apple-darwin", "libpdfium.dylib")
        };
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name)
    });
    assert!(path.is_file(), "PDFium is missing; run: python3 tools/fetch_pdfium.py");
    Engine::load(&path).expect("the pinned library loads")
}

#[derive(Debug, PartialEq)]
enum Refused {
    Pdf(PdfError),
    Read(Refusal),
}

fn outcome(pdf: &[u8]) -> Result<Reading, Refused> {
    let pages = engine().pages(pdf).map_err(Refused::Pdf)?;
    read(&pages).map_err(Refused::Read)
}

fn plan(shape: Shape, seed: u64) -> Plan {
    let lines = 4 + (seed % 7) as usize * 9;
    Plan { shape, seed, closing: (2025, 6, 20), lines, flaws: vec![], traits: vec![] }
}

fn with(shape: Shape, seed: u64, lines: usize, traits: &[Trait]) -> Plan {
    Plan { lines, traits: traits.to_vec(), ..plan(shape, seed) }
}

fn passes(plan: &Plan) -> (Made, Reading) {
    let made = make(plan);
    match outcome(&made.pdf) {
        Ok(reading) => (made, reading),
        Err(why) => panic!("{plan:?} was refused: {why:?}"),
    }
}

type Day = (i32, u8, u8);

fn day(d: Date) -> Day {
    (d.year, d.month, d.day)
}

/// Everything a reading or a truth says, without regions and printed text.
#[derive(Debug, PartialEq)]
struct Said {
    lines: Vec<SaidLine>,
    totals: Vec<(String, i64)>,
    report_total: Option<i64>,
    previous: Option<i64>,
    new: Option<i64>,
    period: [Day; 2],
    account: Option<String>,
}

#[derive(Debug, PartialEq)]
struct SaidLine {
    kind: String,
    made: Option<Day>,
    posted: Option<Day>,
    description: Vec<String>,
    cents: i64,
    reference: Option<String>,
    merchant_code: Option<String>,
    card: Option<String>,
}

fn said(r: &Reading) -> Said {
    let text = |t: &Option<Traced<String>>| t.as_ref().map(|t| t.value.clone());
    let cents = |t: Option<&Traced<Money>>| t.map(|t| t.value.cents());
    let mut totals: Vec<(String, i64)> = r.totals().iter().map(|(k, t)| (format!("{k:?}"), t.value.cents())).collect();
    totals.sort();
    Said {
        lines: r
            .lines()
            .iter()
            .map(|l| SaidLine {
                kind: format!("{:?}", l.kind),
                made: l.made.as_ref().map(|d| day(d.value)),
                posted: l.posted.as_ref().map(|d| day(d.value)),
                description: l.description.iter().map(|d| d.value.clone()).collect(),
                cents: l.amount.value.cents(),
                reference: text(&l.reference),
                merchant_code: text(&l.merchant_code),
                card: text(&l.card),
            })
            .collect(),
        totals,
        report_total: cents(r.report_total()),
        previous: cents(r.previous()),
        new: cents(r.new_balance()),
        period: r.period().map(day),
        account: r.account().map(|a| a.value.clone()),
    }
}

fn truth(t: &Truth) -> Said {
    let text = |d: &Option<Drawn<String>>| d.as_ref().map(|d| d.value.clone());
    let cents = |d: &Option<Drawn<i64>>| d.as_ref().map(|d| d.value);
    let mut totals: Vec<(String, i64)> = t.totals.iter().map(|(k, d)| ((*k).to_owned(), d.value)).collect();
    totals.sort();
    Said {
        lines: t
            .lines
            .iter()
            .map(|l| SaidLine {
                kind: l.kind.to_owned(),
                made: l.made.as_ref().map(|d| d.value),
                posted: l.posted.as_ref().map(|d| d.value),
                description: l.description.iter().map(|d| d.value.clone()).collect(),
                cents: l.cents.value,
                reference: text(&l.reference),
                merchant_code: text(&l.merchant_code),
                card: text(&l.card),
            })
            .collect(),
        totals,
        report_total: cents(&t.report_total),
        previous: cents(&t.previous),
        new: cents(&t.new),
        period: t.period,
        account: text(&t.account),
    }
}

fn exact(plan: &Plan) -> (Made, Reading) {
    let (made, reading) = passes(plan);
    assert_eq!(said(&reading), truth(&made.truth), "{plan:?}");
    (made, reading)
}

#[test]
fn each_shape_reads_back_exactly() {
    for shape in SHAPES {
        for seed in 0..50 {
            let (_, reading) = exact(&plan(shape, seed));
            let id = match shape {
                Shape::TwoDateCard => "two-date-card",
                Shape::OneDateCard => "one-date-card",
                Shape::CardYearReport => "card-year-report",
            };
            assert_eq!(reading.layout(), id);
        }
    }
}

/// The characters on the page whose middle lies in `region`, left to right.
fn inside(pages: &[Page], region: Region) -> String {
    let page = &pages[region.page as usize - 1];
    let mut found: Vec<(i32, char)> = page
        .glyphs
        .iter()
        .filter(|g| {
            let x = (g.region.left + g.region.right) / 2;
            let y = (g.region.top + g.region.bottom) / 2;
            g.upright && x > region.left && x < region.right && y > region.top && y < region.bottom
        })
        .map(|g| (g.region.left, g.ch))
        .collect();
    found.sort_by_key(|f| f.0);
    found.into_iter().map(|f| f.1).filter(|c| !c.is_whitespace()).collect()
}

fn points_at<T, U>(pages: &[Page], got: &Traced<T>, drawn: &Drawn<U>) {
    let [left, top, right, bottom] = drawn.area;
    let r = got.region;
    assert_eq!(r.page, drawn.page, "page of {}", drawn.text);
    for (have, want) in [(r.left, left), (r.top, top), (r.right, right), (r.bottom, bottom)] {
        assert!((have - want).abs() <= 200, "{}: {r:?} against {:?}", drawn.text, drawn.area);
    }
    let strip = |s: &str| s.chars().filter(|c| !c.is_whitespace()).collect::<String>();
    assert_eq!(strip(&got.text), strip(&drawn.text));
    assert_eq!(inside(pages, r), strip(&got.text));
}

#[test]
fn every_value_points_at_where_it_was_drawn() {
    for shape in SHAPES {
        for traits in [
            &[][..],
            &[Trait::Rotated(90), Trait::CropBox, Trait::Wrapped, Trait::MerchantCode, Trait::CardHeading],
            &[Trait::Rotated(270), Trait::SpacedDollar, Trait::HangingMinus, Trait::MinusSign],
        ] {
            let (made, reading) = exact(&with(shape, 3, 40, traits));
            let pages = engine().pages(&made.pdf).unwrap();
            let t = &made.truth;
            for (got, want) in reading.lines().iter().zip(&t.lines) {
                for (g, w) in [(&got.made, &want.made), (&got.posted, &want.posted)] {
                    if let (Some(g), Some(w)) = (g, w) {
                        points_at(&pages, g, w);
                    }
                }
                for (g, w) in [(&got.reference, &want.reference), (&got.merchant_code, &want.merchant_code), (&got.card, &want.card)] {
                    if let (Some(g), Some(w)) = (g, w) {
                        points_at(&pages, g, w);
                    }
                }
                assert_eq!(got.description.len(), want.description.len());
                for (g, w) in got.description.iter().zip(&want.description) {
                    points_at(&pages, g, w);
                }
                points_at(&pages, &got.amount, &want.cents);
            }
            for (kind, got) in reading.totals() {
                let (_, want) = t.totals.iter().find(|(k, _)| *k == format!("{kind:?}")).unwrap();
                points_at(&pages, got, want);
            }
            for (g, w) in [(reading.previous(), &t.previous), (reading.new_balance(), &t.new), (reading.report_total(), &t.report_total)] {
                assert_eq!(g.is_some(), w.is_some());
                if let (Some(g), Some(w)) = (g, w) {
                    points_at(&pages, g, w);
                }
            }
            if let (Some(g), Some(w)) = (reading.account(), &t.account) {
                points_at(&pages, g, w);
            }
        }
    }
}

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/synthetic")
}

#[test]
fn committed_files_are_what_the_generator_makes() {
    for (name, plan) in harvest_synth::committed() {
        let kept = std::fs::read(fixtures().join(name)).unwrap_or_default();
        assert!(kept == make(&plan).pdf, "{name} is not what the generator makes");
        let (_, reading) = exact(&plan);
        if name.ends_with("year-turn.pdf") {
            let last = reading.lines().iter().map(|l| l.amount.region.page).max();
            assert_eq!(last, Some(3), "{name}");
        }
    }
}

#[test]
fn committed_values_are_single_literal_strings() {
    for (name, plan) in harvest_synth::committed() {
        let kept = std::fs::read(fixtures().join(name)).unwrap_or_default();
        let kept = String::from_utf8_lossy(&kept);
        let t = make(&plan).truth;
        let mut texts: Vec<&str> = Vec::new();
        for l in &t.lines {
            texts.extend([&l.made, &l.posted].into_iter().flatten().map(|d| d.text.as_str()));
            texts.extend([&l.reference, &l.merchant_code, &l.card].into_iter().flatten().map(|d| d.text.as_str()));
            texts.extend(l.description.iter().map(|d| d.text.as_str()));
            texts.push(&l.cents.text);
        }
        texts.extend(t.totals.iter().map(|(_, d)| d.text.as_str()));
        texts.extend([&t.previous, &t.new, &t.report_total].into_iter().flatten().map(|d| d.text.as_str()));
        texts.extend(t.account.iter().map(|d| d.text.as_str()));
        assert!(!texts.is_empty());
        for text in texts {
            assert!(kept.contains(&format!("({text}) Tj")), "{name}: {text}");
        }
    }
}

#[test]
fn year_turn_dates_go_to_the_right_year() {
    for shape in CARDS {
        let plan = Plan { closing: (2025, 1, 10), ..with(shape, 7, 12, &[Trait::YearTurn]) };
        let (_, reading) = exact(&plan);
        let years: Vec<(u8, i32)> =
            reading.lines().iter().filter_map(|l| l.made.as_ref()).map(|d| (d.value.month, d.value.year)).collect();
        assert!(years.contains(&(12, 2024)), "{years:?}");
        assert!(years.iter().all(|&(m, y)| y == if m == 1 { 2025 } else { 2024 }), "{years:?}");
    }
}

#[test]
fn leap_day_is_read_only_in_a_leap_year() {
    for shape in CARDS {
        let leap = Plan { closing: (2024, 3, 10), ..with(shape, 1, 4, &[Trait::LeapDay]) };
        let (_, reading) = exact(&leap);
        assert!(reading.lines().iter().any(|l| l.made.as_ref().is_some_and(|d| day(d.value) == (2024, 2, 29))));
        let plain_year = Plan { closing: (2025, 3, 10), ..leap };
        let got = outcome(&make(&plain_year).pdf).map(|_| ());
        assert!(matches!(got, Err(Refused::Read(Refusal::BadDate(_)))), "{got:?}");
    }
}

/// Replaces the `nth` literal string `old` with one of the same length, so no offset moves.
fn reprint(pdf: &mut [u8], old: &str, nth: usize, new: &str) {
    let needle = format!("({old}) Tj");
    let replacement = format!("({new}) Tj");
    assert_eq!(needle.len(), replacement.len());
    let at = pdf.windows(needle.len()).enumerate().filter(|(_, w)| *w == needle.as_bytes()).nth(nth).unwrap().0;
    pdf[at..at + needle.len()].copy_from_slice(replacement.as_bytes());
}

/// A one-line statement with its made date, and on a two-date card its posted date, printed anew.
fn redated(shape: Shape, closing: Day, made: Option<&str>, posted: Option<&str>) -> Result<Reading, Refused> {
    let mut statement = make(&Plan { closing, ..with(shape, 2, 1, &[]) });
    let line = &statement.truth.lines[0];
    let old_made = line.made.as_ref().unwrap().text.clone();
    let old_posted = line.posted.as_ref().map(|p| p.text.clone());
    // The posted date first, while the made date is still the first of its kind.
    if let (Some(new), Some(old)) = (posted, &old_posted) {
        reprint(&mut statement.pdf, old, usize::from(*old == old_made), new);
    }
    if let Some(new) = made {
        reprint(&mut statement.pdf, &old_made, 0, new);
    }
    outcome(&statement.pdf)
}

fn outside(got: Result<Reading, Refused>) {
    let got = got.map(|_| ());
    assert!(matches!(got, Err(Refused::Read(Refusal::DateOutsidePeriod(_)))), "{got:?}");
}

#[test]
fn period_without_an_opening_date_is_45_days() {
    let closing = (2025, 6, 20);
    let read = redated(Shape::TwoDateCard, closing, Some("05/06"), Some("05/06")).expect("45 days before closing");
    assert_eq!(day(read.lines()[0].posted.as_ref().unwrap().value), (2025, 5, 6));
    assert_eq!(read.period().map(day), [(2025, 5, 6), closing]);
    outside(redated(Shape::TwoDateCard, closing, Some("05/05"), Some("05/05")));
}

#[test]
fn a_date_almost_a_year_old_is_refused() {
    let closing = (2025, 1, 20);
    for shape in CARDS {
        outside(redated(shape, closing, Some("02/01"), None));
    }
    // Two-date: the period starts 2024-12-06. One-date: its opening date is 2024-12-21.
    for (shape, last_read, first_refused) in
        [(Shape::TwoDateCard, "10/07", "10/06"), (Shape::OneDateCard, "10/22", "10/21")]
    {
        let read = redated(shape, closing, Some(last_read), None).expect("60 days before the period");
        assert_eq!(read.lines()[0].made.as_ref().unwrap().value.year, 2024);
        outside(redated(shape, closing, Some(first_refused), None));
    }
}

#[test]
fn credits_and_payments_reduce_the_balance() {
    for shape in CARDS {
        let (_, reading) = exact(&with(shape, 4, 1, &[Trait::Credits]));
        let cents: Vec<i64> = reading.lines().iter().map(|l| l.amount.value.cents()).collect();
        assert_eq!((cents.len(), cents.iter().filter(|c| **c < 0).count()), (3, 2), "{cents:?}");
        let previous = reading.previous().unwrap().value.cents();
        assert_eq!(reading.new_balance().unwrap().value.cents(), previous + cents.iter().sum::<i64>());
    }
}

#[test]
fn returned_payment_raises_the_balance() {
    for shape in CARDS {
        let (_, reading) = exact(&with(shape, 4, 0, &[Trait::ReturnedPayment]));
        assert_eq!(reading.previous().unwrap().value.to_string(), "100.00");
        assert_eq!(reading.new_balance().unwrap().value.to_string(), "150.00");
        assert_eq!(reading.lines()[0].amount.value.to_string(), "50.00");
        let kind = if shape == Shape::TwoDateCard { Kind::Payment } else { Kind::PaymentOrCredit };
        assert_eq!(reading.lines()[0].kind, kind);
    }
}

/// The trait changes how the page is drawn and nothing it says.
fn same_as_plain(shape: Shape, seed: u64, lines: usize, t: Trait) {
    let plain = with(shape, seed, lines, &[Trait::Credits]);
    let odd = Plan { traits: vec![Trait::Credits, t], ..plain.clone() };
    assert!(make(&plain).pdf != make(&odd).pdf, "{t:?} changes nothing on {shape:?}");
    let (_, first) = exact(&plain);
    let (_, second) = exact(&odd);
    assert_eq!(said(&first), said(&second), "{t:?} {shape:?}");
}

#[test]
fn hanging_minus_minus_sign_and_spaced_dollar_read_the_same() {
    for shape in SHAPES {
        for t in [Trait::HangingMinus, Trait::MinusSign, Trait::SpacedDollar] {
            for seed in 0..5 {
                same_as_plain(shape, seed, 8, t);
            }
        }
        same_as_plain(shape, 1, 8, Trait::HangingMinus);
    }
}

#[test]
fn fee_without_reference_is_a_fee() {
    let (_, reading) = exact(&with(Shape::TwoDateCard, 1, 2, &[Trait::FeeNoReference, Trait::Interest]));
    let fee = reading.lines().iter().find(|l| l.kind == Kind::Fee).unwrap();
    assert!(fee.reference.is_none() && fee.made.is_some());
    assert!(reading.lines().iter().any(|l| l.kind == Kind::Interest));
}

#[test]
fn undated_fee_is_a_line() {
    let (_, reading) = exact(&with(Shape::OneDateCard, 1, 5, &[Trait::UndatedFee, Trait::Interest]));
    let undated: Vec<_> = reading.lines().iter().filter(|l| l.made.is_none()).collect();
    assert_eq!(undated.len(), 1);
    assert!(undated[0].kind == Kind::Fee && undated[0].posted.is_none() && undated[0].reference.is_none());
}

#[test]
fn wrapped_description_keeps_its_rows() {
    for shape in SHAPES {
        let (_, reading) = exact(&with(shape, 1, 6, &[Trait::Wrapped]));
        let wrapped = reading.lines().iter().find(|l| l.description.len() == 2).unwrap();
        assert!(wrapped.description[0].region.top < wrapped.description[1].region.top);
    }
}

#[test]
fn wrap_across_pages_joins() {
    for shape in SHAPES {
        let (_, reading) = exact(&with(shape, 1, 6, &[Trait::WrapAcrossPages]));
        let wrapped = reading.lines().iter().find(|l| l.description.len() == 2).unwrap();
        assert_eq!(wrapped.description[0].region.page + 1, wrapped.description[1].region.page);
    }
}

#[test]
fn hyphen_at_line_end_is_kept() {
    for shape in SHAPES {
        let (_, reading) = exact(&with(shape, 1, 6, &[Trait::LineEndHyphen]));
        assert!(reading.lines().iter().any(|l| l.description[0].value.ends_with('-')));
    }
}

#[test]
fn merchant_code_is_not_description() {
    // Only the two-date card prints one, followed by `MERCHANT ZIP:`.
    let (_, reading) = exact(&with(Shape::TwoDateCard, 1, 8, &[Trait::MerchantCode, Trait::Wrapped]));
    let coded: Vec<_> = reading.lines().iter().filter(|l| l.merchant_code.is_some()).collect();
    assert!(coded.iter().any(|l| l.description.len() == 2) && coded.len() > 1);
    let words = |d: &Traced<String>| d.value.contains("MCC") || d.value.contains("ZIP");
    assert!(!reading.lines().iter().flat_map(|l| &l.description).any(words));
}

#[test]
fn a_merchant_code_over_a_page_break_stays_with_its_line() {
    for lines in [1, 6] {
        let (_, reading) = exact(&with(Shape::TwoDateCard, 1, lines, &[Trait::CodeAcrossPages]));
        let split = reading.lines().iter().filter(|l| {
            l.merchant_code.as_ref().is_some_and(|c| c.region.page == l.amount.region.page + 1)
        });
        assert!(split.count() > 0);
    }
}

#[test]
fn several_cards_have_their_own_totals_and_endings() {
    let (_, reading) = exact(&with(Shape::TwoDateCard, 1, 12, &[Trait::SeveralCards, Trait::Credits]));
    let endings = reading.lines().iter().filter_map(|l| l.card.as_ref());
    let mut cards: Vec<&str> = endings.map(|c| c.value.as_str()).collect();
    cards.dedup();
    assert_eq!(cards, ["7788", "3152", "6094"]);
}

#[test]
fn block_totals_leave_out_fees_and_finance_charges() {
    let plan = with(Shape::TwoDateCard, 1, 4, &[Trait::Interest, Trait::FeeNoReference]);
    let (made, reading) = exact(&plan);
    let account: Vec<_> =
        reading.lines().iter().filter(|l| l.card.is_none()).map(|l| (l.kind, l.amount.value.cents())).collect();
    let payments: i64 = account.iter().filter(|l| l.0 == Kind::Payment).map(|l| l.1).sum();
    assert!(account.iter().any(|l| l.0 == Kind::Fee) && account.iter().any(|l| l.0 == Kind::Interest));
    // The account block's total is its payments alone.
    let printed = format!("({}.{:02}-) Tj", -payments / 100, -payments % 100);
    let file = String::from_utf8_lossy(&made.pdf).replace(',', "").replace("($", "(");
    assert!(file.contains("(Total) Tj") && file.contains(&printed), "{printed}");
}

#[test]
fn no_one_and_several_payments_read() {
    for (traits, payments, words) in [
        (&[Trait::NoPayment][..], 0, None),
        (&[], 1, Some("(Payment received on ")),
        (&[Trait::SeveralPayments], 3, Some("(Total payments received - thank you) Tj")),
    ] {
        let (made, reading) = exact(&with(Shape::TwoDateCard, 1, 4, traits));
        assert_eq!(reading.lines().iter().filter(|l| l.kind == Kind::Payment).count(), payments);
        assert_eq!(reading.totals().iter().any(|t| t.0 == Kind::Payment), words.is_some());
        let file = String::from_utf8_lossy(&made.pdf);
        match words {
            Some(words) => assert!(file.contains(words), "{words}"),
            None => assert!(!file.contains("payment received") && !file.contains("Payment received")),
        }
    }
}

#[test]
fn a_negative_account_line_is_a_payment() {
    let (_, reading) = exact(&with(Shape::TwoDateCard, 1, 4, &[Trait::AccountAdjustment]));
    let adjusted = reading.lines().iter().find(|l| l.description[0].value.contains("ADJUSTMENT")).unwrap();
    assert!(adjusted.kind == Kind::Payment && adjusted.card.is_none() && adjusted.amount.value.cents() < 0);
}

#[test]
fn a_rate_table_is_not_a_total() {
    for shape in CARDS {
        let (made, reading) = exact(&with(shape, 1, 4, &[]));
        let file = String::from_utf8_lossy(&made.pdf);
        for words in ["(Purchases) Tj", "(Cash advances) Tj", "(15.240% V .04175% 30) Tj", "($1,234.56) Tj"] {
            assert!(file.contains(words), "{words}");
        }
        assert!(reading.totals().iter().all(|t| t.1.value.cents() != 123_456));
    }
}

#[test]
fn text_set_apart_by_position_reads_the_same() {
    for shape in SHAPES {
        for t in [Trait::Tight, Trait::Tracked] {
            for seed in [1, 3, 6] {
                same_as_plain(shape, seed, 12, t);
            }
        }
    }
}

#[test]
fn order_numbers_and_exchange_rates_continue_their_line() {
    for (traits, rows) in [(&[Trait::OrderNumber][..], 2), (&[Trait::ExchangeRate], 3)] {
        for split in [false, true] {
            let mut traits = traits.to_vec();
            if split {
                traits.push(Trait::WrapAcrossPages);
            }
            let (_, reading) = exact(&with(Shape::OneDateCard, 1, 6, &traits));
            let line = reading.lines().iter().find(|l| l.description.len() > 1).unwrap();
            // `WrapAcrossPages` adds its own row to the line.
            assert_eq!(line.description.len(), rows + usize::from(split));
            let pages: Vec<u32> = line.description.iter().map(|d| d.region.page).collect();
            assert_eq!(pages.first() != pages.last(), split, "{pages:?}");
            assert!(line.description[1..].iter().any(|d| d.region.left > line.description[0].region.left));
        }
    }
}

#[test]
fn a_mark_before_the_description_is_dropped() {
    for seed in [1, 2] {
        same_as_plain(Shape::OneDateCard, seed, 8, Trait::Mark);
    }
}

#[test]
fn a_points_table_is_set_aside_and_hides_nothing_after_it() {
    let (made, reading) = exact(&with(Shape::OneDateCard, 1, 60, &[Trait::Points]));
    let pages = reading.lines().iter().map(|l| l.amount.region.page).max().unwrap();
    assert!(pages >= 3 && reading.set_aside().len() == 2 * pages as usize, "{pages} pages");
    assert_eq!(reading.set_aside().len(), made.truth.set_aside.len());
    for (got, drawn) in reading.set_aside().iter().zip(&made.truth.set_aside) {
        assert_eq!(got.page, drawn.page);
        for (have, want) in [got.left, got.top, got.right, got.bottom].into_iter().zip(drawn.area) {
            assert!((have - want).abs() <= 200, "{got:?} against {:?}", drawn.area);
        }
    }
    // A wrong amount in the table changes nothing: it is in no total.
    let mut wrong = made.pdf.clone();
    reprint(&mut wrong, "-9.99", 0, "-7.11");
    let again = outcome(&wrong).expect("the table is not part of the balance");
    assert_eq!(said(&reading), said(&again));
}

#[test]
fn a_points_table_ends_at_a_section_heading() {
    for seed in [1, 2] {
        let (made, reading) = exact(&with(Shape::OneDateCard, seed, 12, &[Trait::PointsAbove]));
        assert_eq!(reading.set_aside().len(), made.truth.set_aside.len());
        assert_eq!(reading.set_aside().len(), 2);
    }
}

#[test]
fn a_card_heading_above_the_column_header_names_the_lines_below() {
    let (_, reading) = exact(&with(Shape::TwoDateCard, 1, 12, &[Trait::SeveralCards, Trait::CardAbove]));
    let pages = reading.lines().iter().map(|l| l.amount.region.page).max();
    assert!(pages >= Some(3), "{pages:?}");
}

#[test]
fn notes_under_an_image_are_an_empty_page() {
    for shape in SHAPES {
        same_as_plain(shape, 2, 8, Trait::NotesPage);
    }
}

#[test]
fn report_lines_may_cross_either_year_end() {
    for seed in [1, 2, 3] {
        let (_, reading) = exact(&with(Shape::CardYearReport, seed, 8, &[Trait::YearEnds]));
        let years: Vec<(i32, i32)> = reading
            .lines()
            .iter()
            .map(|l| (l.made.as_ref().unwrap().value.year, l.posted.as_ref().unwrap().value.year))
            .collect();
        assert!(years.contains(&(2024, 2025)) && years.contains(&(2025, 2026)), "{years:?}");
    }
}

#[test]
fn card_heading_is_not_description() {
    // A two-date card always prints headings: its account lines have no card, every other line one.
    let (_, reading) = exact(&with(Shape::TwoDateCard, 1, 8, &[]));
    for line in reading.lines() {
        let account = matches!(line.kind, Kind::Payment | Kind::Fee | Kind::Interest);
        assert_eq!(line.card.as_ref().map(|c| c.value.as_str()), (!account).then_some("7788"));
        assert_eq!(line.description.len(), 1);
    }
    for shape in [Shape::OneDateCard, Shape::CardYearReport] {
        let (_, reading) = exact(&with(shape, 1, 8, &[Trait::CardHeading]));
        let first = reading.lines().iter().position(|l| l.kind == Kind::Purchase).unwrap();
        assert_eq!(reading.lines()[first].description.len(), 1);
        assert!(reading.lines()[first].card.is_none());
        assert!(reading.lines()[first + 1..].iter().all(|l| l.card.as_ref().is_some_and(|c| c.value == "7788")));
    }
}

#[test]
fn repeated_identical_charges_are_all_kept() {
    for shape in SHAPES {
        let (_, reading) = exact(&with(shape, 1, 5, &[Trait::RepeatedCharge]));
        let first = &reading.lines()[reading.lines().iter().position(|l| l.kind == Kind::Purchase).unwrap()];
        let same: Vec<_> = reading
            .lines()
            .iter()
            .filter(|l| l.amount.value == first.amount.value && l.description[0].value == first.description[0].value)
            .collect();
        assert_eq!(same.len(), 2);
        assert_ne!(same[0].amount.region, same[1].amount.region);
    }
}

#[test]
fn overprinted_bold_is_one_charge() {
    for shape in SHAPES {
        for seed in 0..6 {
            same_as_plain(shape, seed, 8, Trait::Overprint);
        }
    }
}

#[test]
fn odd_pages_read_the_same() {
    let odd = [
        Trait::SplitRuns,
        Trait::OutOfOrderText,
        Trait::CropBox,
        Trait::Rotated(90),
        Trait::Rotated(180),
        Trait::Rotated(270),
        Trait::BackgroundImage,
    ];
    for shape in SHAPES {
        for t in odd {
            for seed in [1, 6] {
                same_as_plain(shape, seed, 40, t);
            }
        }
    }
}

#[test]
fn hidden_copy_is_dropped() {
    for shape in SHAPES {
        same_as_plain(shape, 2, 8, Trait::HiddenCopy);
    }
}

#[test]
fn side_text_is_not_a_line() {
    for shape in SHAPES {
        same_as_plain(shape, 2, 8, Trait::SideText);
    }
}

#[test]
fn no_activity_and_credit_balance_pass() {
    for shape in CARDS {
        let (_, empty) = exact(&with(shape, 1, 9, &[Trait::NoActivity]));
        assert!(empty.lines().is_empty());
        let (_, credit) = exact(&with(shape, 1, 2, &[Trait::NoActivity, Trait::CreditBalance]));
        assert_eq!(credit.new_balance().unwrap().value.to_string(), "-50.00");
        let (_, active) = exact(&with(shape, 1, 9, &[Trait::CreditBalance]));
        assert_eq!(active.previous().unwrap().value.to_string(), "-50.00");
    }
}

fn flaws() -> Vec<Flaw> {
    let mut all = vec![
        Flaw::LineOffByCent(0),
        Flaw::LineDropped(0),
        Flaw::SectionTotalWrong,
        Flaw::NewBalanceWrong,
        Flaw::MinusMissing,
        Flaw::KindSwapped,
        Flaw::DateEarly,
        Flaw::DateLate,
        Flaw::BadDate,
        Flaw::AmountUnreadable,
        Flaw::AmountTwice,
        Flaw::GuessedCharacter,
        Flaw::StrayAmount,
        Flaw::PageWithoutHeader,
        Flaw::NoText,
        Flaw::Truncated,
        Flaw::TwoLayouts,
        Flaw::UnknownLayout,
        Flaw::BlockTotalWrong,
        Flaw::NeitherYear,
        Flaw::HiddenNotes,
        Flaw::NumberAfterAccount,
    ];
    for p in [Printed::PreviousBalance, Printed::NewBalance, Printed::Closing, Printed::Account, Printed::Total] {
        all.extend([Flaw::LabelMissing(p), Flaw::LabelConflict(p)]);
    }
    for h in [Hiding::Invisible, Hiding::ClipOnly, Hiding::OutsidePage, Hiding::UnderImage] {
        all.push(Flaw::HiddenText(h));
    }
    all
}

fn kind(name: &str) -> Kind {
    [
        Kind::Purchase,
        Kind::CashAdvance,
        Kind::BalanceTransfer,
        Kind::Fee,
        Kind::Interest,
        Kind::Payment,
        Kind::Credit,
        Kind::PaymentOrCredit,
    ]
    .into_iter()
    .find(|k| format!("{k:?}") == name)
    .unwrap()
}

fn label(shape: Shape, p: Printed) -> Label {
    match p {
        Printed::PreviousBalance => Label::PreviousBalance,
        Printed::NewBalance => Label::NewBalance,
        Printed::Closing => Label::Closing,
        Printed::Account => Label::Account,
        Printed::Total if shape == Shape::CardYearReport => Label::ReportTotal,
        Printed::Total => Label::Total(Kind::Purchase),
    }
}

/// Section 5.3 of the spec: the one error each flaw must give.
fn is_the_expected_refusal(shape: Shape, flaw: Flaw, t: &Truth, got: &Refused) -> bool {
    use Refusal as R;
    let report = shape == Shape::CardYearReport;
    let Refused::Read(refusal) = got else {
        return match flaw {
            Flaw::HiddenText(_) => *got == Refused::Pdf(PdfError::HiddenText),
            Flaw::HiddenNotes => *got == Refused::Pdf(PdfError::HiddenText),
            Flaw::NoText => *got == Refused::Pdf(PdfError::NoText),
            Flaw::Truncated => *got == Refused::Pdf(PdfError::Damaged),
            _ => false,
        };
    };
    let refusal = *refusal;
    match flaw {
        // A block's own total catches it first; a two-date block total leaves out what the bank charges.
        Flaw::LineOffByCent(i) | Flaw::LineDropped(i) => match (shape, kind(t.lines[i].kind)) {
            (Shape::CardYearReport, _) => refusal == R::Total,
            (Shape::TwoDateCard, k) if !matches!(k, Kind::Fee | Kind::Interest) => refusal == R::Total,
            (_, k) => refusal == R::SectionTotal(k),
        },
        Flaw::BlockTotalWrong => refusal == R::Total,
        Flaw::NumberAfterAccount => matches!(refusal, R::BadAmount(_)),
        Flaw::SectionTotalWrong => refusal == if report { R::Total } else { R::SectionTotal(Kind::Purchase) },
        Flaw::NewBalanceWrong => refusal == R::Balance,
        Flaw::MinusMissing => match shape {
            Shape::CardYearReport => refusal == R::Total,
            Shape::OneDateCard => refusal == R::Balance,
            // A card's credit that lost its minus no longer fits the card's total. Account lines alone
            // still fit theirs, and the unsigned summary total tells.
            Shape::TwoDateCard if t.lines.iter().any(|l| l.kind == "Credit") => refusal == R::Total,
            Shape::TwoDateCard => refusal == R::SectionTotal(Kind::Payment),
        },
        Flaw::DateEarly | Flaw::DateLate | Flaw::NeitherYear => matches!(refusal, R::DateOutsidePeriod(_)),
        Flaw::BadDate => matches!(refusal, R::BadDate(_)),
        Flaw::AmountUnreadable | Flaw::AmountTwice | Flaw::GuessedCharacter => matches!(refusal, R::BadAmount(_)),
        Flaw::StrayAmount | Flaw::PageWithoutHeader => matches!(refusal, R::UnreadRow(_)),
        Flaw::LabelMissing(p) => refusal == R::MissingLabel(label(shape, p)),
        Flaw::LabelConflict(p) => refusal == R::LabelConflict(label(shape, p)),
        Flaw::TwoLayouts => refusal == R::AmbiguousLayout,
        Flaw::UnknownLayout => refusal == R::UnknownLayout,
        Flaw::KindSwapped | Flaw::HiddenText(_) | Flaw::HiddenNotes | Flaw::NoText | Flaw::Truncated => false,
    }
}

fn refused(plan: &Plan, flaw: Flaw) {
    let flawed = Plan { flaws: vec![flaw], ..plan.clone() };
    let made = make(&flawed);
    let got = match outcome(&made.pdf) {
        Ok(_) => panic!("A FLAW WAS READ: {flawed:?}"),
        Err(why) => why,
    };
    assert!(is_the_expected_refusal(plan.shape, flaw, &made.truth, &got), "{flawed:?} gave {got:?}");
}

#[test]
fn each_flaw_is_refused_by_name() {
    for shape in SHAPES {
        for flaw in flaws().into_iter().filter(|f| fits(shape, f)) {
            for seed in [1, 2, 3] {
                let plan = with(shape, seed, 6, &[]);
                exact(&plan);
                refused(&plan, flaw);
            }
        }
    }
}

#[test]
fn one_cent_off_anywhere_is_refused() {
    for shape in SHAPES {
        let plan = with(shape, 5, 8, &[Trait::Interest, Trait::UndatedFee, Trait::ReturnedPayment]);
        let (made, _) = exact(&plan);
        for i in 0..made.truth.lines.len() {
            refused(&plan, Flaw::LineOffByCent(i));
        }
    }
}

#[test]
fn any_dropped_line_is_refused() {
    for shape in SHAPES {
        let plan = with(shape, 5, 8, &[Trait::Interest, Trait::UndatedFee, Trait::ReturnedPayment]);
        let (made, _) = exact(&plan);
        for i in 0..made.truth.lines.len() {
            refused(&plan, Flaw::LineDropped(i));
        }
    }
}

#[test]
fn empty_page_then_activity_without_a_header_is_refused() {
    for shape in SHAPES {
        // The pair cancels out, so the balances and totals still agree.
        refused(&with(shape, 2, 0, &[Trait::NoActivity]), Flaw::PageWithoutHeader);
    }
}

#[test]
fn report_is_never_balanced() {
    for seed in 0..8 {
        let (_, report) = exact(&plan(Shape::CardYearReport, seed));
        assert_eq!(report.proof(), Proof::TotalOnly);
        assert!(report.previous().is_none() && report.new_balance().is_none() && report.totals().is_empty());
    }
    assert_eq!(exact(&plan(Shape::TwoDateCard, 0)).1.proof(), Proof::Balanced);
}

#[test]
fn report_without_a_range_uses_the_year_of_its_first_line() {
    let (_, report) = exact(&plan(Shape::CardYearReport, 1));
    assert!(report.opening().is_none() && report.closing().is_none());
    assert_eq!(report.period().map(day), [(2025, 1, 1), (2025, 12, 31)]);
    let empty = make(&with(Shape::CardYearReport, 1, 0, &[]));
    let got = outcome(&empty.pdf).map(|_| ());
    assert_eq!(got, Err(Refused::Read(Refusal::MissingLabel(Label::Closing))));
}

#[test]
fn broken_files_never_give_a_wrong_reading() {
    let wanted = |lines: Vec<(String, i64)>| lines;
    let originals: Vec<(Made, Vec<(String, i64)>)> = SHAPES
        .into_iter()
        .map(|shape| {
            let made = make(&with(shape, 3, 8, &[]));
            let lines = truth(&made.truth).lines.into_iter().map(|l| (l.kind, l.cents)).collect();
            (made, wanted(lines))
        })
        .collect();
    let mut state = 0x1234_5678_9ABC_DEF0_u64;
    let mut random = move |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below as u64) as usize
    };
    let engine = engine();
    let (mut readings, mut refusals) = (0, 0);
    for trial in 0..1_000 {
        let (made, lines) = &originals[trial % 3];
        let mut bytes = made.pdf.clone();
        if trial % 4 == 0 {
            bytes.truncate(random(bytes.len()));
        } else {
            let at = random(bytes.len());
            bytes[at] ^= 1 << random(8);
        }
        match engine.pages(&bytes).ok().and_then(|pages| read(&pages).ok()) {
            Some(reading) => {
                readings += 1;
                let got: Vec<(String, i64)> =
                    reading.lines().iter().map(|l| (format!("{:?}", l.kind), l.amount.value.cents())).collect();
                assert_eq!(&got, lines, "trial {trial}");
            }
            None => refusals += 1,
        }
    }
    assert!(readings > 0 && refusals > 0, "{readings} read, {refusals} refused");
}

#[test]
fn debug_and_display_say_nothing_from_the_document() {
    let (made, reading) = exact(&with(Shape::OneDateCard, 1, 6, &[]));
    let shown = format!("{reading:?} {:?}", engine().pages(&made.pdf).map(|p| harvest_core::rows::rows(&p[0])));
    let merchant = made.truth.lines.iter().flat_map(|l| &l.description).next().unwrap();
    assert!(!shown.contains(&merchant.text) && !shown.contains("PAYMENT"), "{shown}");
    assert_eq!(Refusal::MissingLabel(Label::Closing).to_string(), "missing-label");
}

#[test]
fn every_refusal_has_a_fixed_name() {
    let at = Region::default();
    let names = [
        (Refusal::UnknownLayout, "unknown-layout"),
        (Refusal::AmbiguousLayout, "ambiguous-layout"),
        (Refusal::MissingLabel(Label::Account), "missing-label"),
        (Refusal::LabelConflict(Label::Account), "label-conflict"),
        (Refusal::BadDate(at), "bad-date"),
        (Refusal::DateOutsidePeriod(at), "date-outside-period"),
        (Refusal::BadAmount(at), "bad-amount"),
        (Refusal::UnreadRow(at), "unread-row"),
        (Refusal::SectionTotal(Kind::Fee), "section-total"),
        (Refusal::Total, "total"),
        (Refusal::Balance, "balance"),
        (Refusal::Overflow, "overflow"),
    ];
    for (refusal, name) in names {
        assert_eq!((refusal.name(), refusal.to_string().as_str()), (name, name));
    }
}

#[test]
fn a_reading_gives_the_dates_printed_for_the_period() {
    let (made, reading) = exact(&plan(Shape::OneDateCard, 1));
    let printed = [reading.opening(), reading.closing()].map(|d| d.map(|d| day(d.value)));
    assert_eq!(printed, made.truth.period.map(Some));
    let (made, reading) = exact(&plan(Shape::TwoDateCard, 1));
    assert!(reading.opening().is_none());
    assert_eq!(reading.closing().map(|d| day(d.value)), Some(made.truth.period[1]));
}
