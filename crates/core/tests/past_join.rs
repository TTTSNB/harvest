//! W2-workbooks section 5: from workbook rows to payments, and to labels. Rows are taken from the
//! generator's truth or written here; every shop, heading and amount is invented.
use harvest_core::{
    file::{
        history::Side,
        merchant::key,
        past::{compared, join, join_counted, learn, How, Joined, Known, Label, LabelId, Payment, Row, RowId, Text},
    },
    model::ids::{AccountId, CategoryId, DocumentId, TransactionId},
    money::Money,
    read::{
        book::{PastRow, Sort},
        Date,
    },
    rows::Region,
};
use harvest_synth::{
    household::{Speaks, ENDINGS},
    workbook,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

const ID: &str = "https://github.com/TTTSNB/harvest/id/";

fn account(n: usize) -> AccountId {
    AccountId::parse(&format!("{ID}a/{n:032x}")).unwrap()
}

fn tx(n: usize) -> TransactionId {
    TransactionId::parse(&format!("{ID}t/{n:032x}")).unwrap()
}

fn category(n: usize) -> CategoryId {
    CategoryId::parse(&format!("{ID}c/{n:032x}")).unwrap()
}

fn document(n: u8) -> DocumentId {
    DocumentId::of(&[n; 32])
}

fn date(year: i32, month: u8, day: u8) -> Date {
    Date { year, month, day }
}

/// A row of a workbook, built by changing one thing at a time.
#[derive(Clone)]
struct R {
    id: RowId,
    year: i32,
    row: PastRow,
}

impl R {
    /// A payment of 2024 in document 1, sheet 1, in line `line`.
    fn new(line: u32, name: &str, cents: i64) -> R {
        let id = RowId { document: document(1), sheet: 1, row: line, column: 2 };
        let row = PastRow {
            at: Region { page: 1, left: 2, top: line as i32, right: 3, bottom: line as i32 + 1 },
            name: (!name.is_empty()).then(|| name.to_owned()),
            day: None,
            day_text: None,
            paid_with: vec![],
            heading: "Supplies".into(),
            amount: Money::from_cents(cents),
            times: 1,
            sort: Sort::Payment,
        };
        R { id, year: 2024, row }
    }
    fn day(mut self, year: i32, month: u8, day: u8) -> R {
        self.row.day = Some(date(year, month, day));
        self.row.day_text = Some(format!("{year:04}-{month:02}-{day:02}"));
        self
    }
    fn times(mut self, times: u32) -> R {
        self.row.times = times;
        self
    }
    fn heading(mut self, heading: &str) -> R {
        self.row.heading = heading.into();
        self
    }
    fn sheet(mut self, sheet: u32) -> R {
        (self.id.sheet, self.row.at.page) = (sheet, sheet);
        self
    }
    fn book(mut self, n: u8, year: i32) -> R {
        self.id.document = document(n);
        self.year = year;
        self
    }
    fn card(mut self, ending: &str) -> R {
        self.row.paid_with = vec![ending.into()];
        self
    }
    fn sort(mut self, sort: Sort) -> R {
        self.row.sort = sort;
        self
    }
}

/// A charge of account 1.
fn pay(n: usize, day: Date, cents: i64, text: &str) -> Payment {
    let merchant = text.bytes().fold(7u32, |h, b| h.wrapping_mul(31).wrapping_add(u32::from(b)));
    let amount = Money::from_cents(cents);
    Payment { id: tx(n), account: account(1), day, amount, texts: vec![Text::new(text)], merchant, may_be: true }
}

fn rows(of: &[R]) -> Vec<Row<'_>> {
    of.iter().map(|r| Row { id: r.id.clone(), year: r.year, row: &r.row }).collect()
}

fn no_cards() -> Known {
    Known { endings: vec![] }
}

fn joined(of: &[R], charges: &[Payment]) -> Vec<Joined> {
    join(&rows(of), charges, &no_cards())
}

fn to(n: &[usize]) -> Joined {
    Joined::To(n.iter().map(|&n| tx(n)).collect())
}

const OPEN: Joined = Joined::Open { two_headings: false };

// ---- K9

#[test]
fn join_by_hand() {
    use Joined::Unmatched;
    let mar = |d| date(2024, 3, d);
    let cafe = |n, day, cents| pay(n, day, cents, "CORNER CAFE");
    let row = || R::new(1, "Corner Cafe", 1340).day(2024, 3, 10);

    // By day: five days either way, not six; one cent off is nothing.
    for (day, want) in [(15, to(&[1])), (5, to(&[1])), (16, Unmatched), (4, Unmatched)] {
        assert_eq!(joined(&[row()], &[cafe(1, mar(day), 1340)]), [want], "March {day}");
    }
    assert_eq!(joined(&[row()], &[cafe(1, mar(10), 1341)]), [Unmatched]);
    // Two charges for one row, two rows for one charge.
    assert_eq!(joined(&[row()], &[cafe(1, mar(9), 1340), cafe(2, mar(11), 1340)]), [OPEN]);
    let two = [row(), R::new(2, "Corner Cafe", 1340).day(2024, 3, 12)];
    assert_eq!(joined(&two, &[cafe(1, mar(11), 1340)]), [OPEN, OPEN]);
    // By year: no day, or a day outside the year; the only one in the year.
    let bare = R::new(1, "Corner Cafe", 1340);
    assert_eq!(joined(std::slice::from_ref(&bare), &[cafe(1, date(2024, 11, 2), 1340)]), [to(&[1])]);
    assert_eq!(joined(std::slice::from_ref(&bare), &[cafe(1, date(2023, 11, 2), 1340)]), [Unmatched]);
    let both = [cafe(1, mar(9), 1340), cafe(2, date(2024, 11, 2), 1340)];
    assert_eq!(joined(std::slice::from_ref(&bare), &both), [OPEN]);
    let old = R::new(1, "Corner Cafe", 1340).day(2022, 3, 10);
    assert_eq!(joined(&[old], &[cafe(1, date(2024, 8, 1), 1340)]), [to(&[1])]);
    // By day goes first, and what it takes is out of the search.
    let dated_and_bare = [row(), R::new(2, "Corner Cafe", 1340)];
    assert_eq!(joined(&dated_and_bare, &both), [to(&[1]), to(&[2])]);
    // Two dated rows want one charge: a third without a day does not get it.
    let three = [two[0].clone(), two[1].clone(), R::new(3, "Corner Cafe", 1340)];
    assert_eq!(joined(&three, &[cafe(1, mar(11), 1340)]), [OPEN, OPEN, OPEN]);

    // A day of the next year in a workbook of this one is the same day of this one.
    let slip = R::new(1, "Corner Cafe", 1340).day(2025, 1, 8);
    let others = [R::new(2, "Elm Forge", 100).day(2024, 5, 1), R::new(3, "Elm Forge", 200).day(2024, 6, 1)];
    let book = [slip, others[0].clone(), others[1].clone()];
    let charges = [cafe(1, date(2024, 1, 9), 1340), cafe(2, date(2024, 9, 9), 1340)];
    assert_eq!(joined(&book, &charges)[0], to(&[1]));
    // Not where the workbook's days are mostly of another year.
    assert_eq!(joined(&book[..1], &charges), [OPEN]);
    // 29 February has no such day in the year before: the day stays outside.
    let leap = R::new(1, "Corner Cafe", 1340).day(2024, 2, 29).book(2, 2023);
    let around = [leap, R::new(2, "Elm Forge", 1).day(2023, 1, 1).book(2, 2023), R::new(3, "Elm Forge", 2).day(2023, 1, 2).book(2, 2023)];
    assert_eq!(joined(&around, &[cafe(1, date(2023, 7, 1), 1340)])[0], to(&[1]));

    // Five times with five charges; four or six stay open.
    let five = || R::new(1, "Corner Cafe", 1340).times(5);
    let charges: Vec<Payment> = (1..=6).map(|n| cafe(n, date(2024, n as u8, 3), 1340)).collect();
    assert_eq!(joined(&[five()], &charges[..5]), [to(&[1, 2, 3, 4, 5])]);
    assert_eq!(joined(&[five()], &charges[..4]), [OPEN]);
    assert_eq!(joined(&[five()], &charges), [OPEN]);
    assert_eq!(joined(&[five()], &[]), [Unmatched]);
    // A second row that could mean them, of n times or once.
    let again = [five(), R::new(2, "Corner Cafe", 1340).times(5)];
    assert_eq!(joined(&again, &charges[..5]), [OPEN, OPEN]);
    let and_one = [five(), R::new(2, "Corner Cafe", 1340).day(2024, 9, 9)];
    assert_eq!(joined(&and_one, &charges[..5])[0], OPEN);
    // Six in the year, one of them taken by day: still not "exactly five".
    let taken = [five(), R::new(2, "Corner Cafe", 1340).day(2024, 6, 3)];
    assert_eq!(joined(&taken, &charges), [OPEN, to(&[6])]);

    // A payment of two texts, the standing row of a pair: either may carry the name.
    let mut pair = pay(1, mar(10), 1340, "CHECK 12");
    pair.texts.push(Text::new("Corner Cafe"));
    assert_eq!(joined(&[row()], &[pair]), [to(&[1])]);
    // An equal amount of another shop the same day.
    assert_eq!(joined(&[row()], &[pay(1, mar(10), 1340, "ELM FORGE")]), [Unmatched]);
    assert_eq!(joined(&[row()], &[pay(1, mar(10), 1340, "ELM FORGE"), cafe(2, mar(10), 1340)]), [to(&[2])]);
    // A row with no name, and a row that is no payment.
    assert_eq!(joined(&[R::new(1, "", 1340).day(2024, 3, 10)], &[cafe(1, mar(10), 1340)]), [Unmatched]);
    for sort in [Sort::Several, Sort::Empty, Sort::Sum, Sort::Shared, Sort::Estimate, Sort::Refund] {
        assert_eq!(joined(&[row().sort(sort)], &[cafe(1, mar(10), 1340)]), [Unmatched], "{sort:?}");
    }

    // A row that names a card: only its charges. Digits of no account say nothing.
    let mut other = cafe(2, mar(11), 1340);
    other.account = account(2);
    let charges = [cafe(1, mar(9), 1340), other];
    let known = Known { endings: vec![("2020".into(), account(2))] };
    assert_eq!(join(&rows(&[row().card("2020")]), &charges, &known), [to(&[2])]);
    assert_eq!(join(&rows(&[row().card("999999")]), &charges, &known), [OPEN]);
}

#[test]
fn one_payment_on_two_sheets() {
    let row = |sheet| R::new(1, "Corner Cafe", 1340).day(2024, 3, 10).sheet(sheet);
    let charge = [pay(1, date(2024, 3, 10), 1340, "CORNER CAFE")];
    assert_eq!(joined(&[row(1), row(2)], &charge), [to(&[1]), to(&[1])]);
    let other = row(2).heading("Repairs");
    let two = Joined::Open { two_headings: true };
    assert_eq!(joined(&[row(1), other], &charge), [two.clone(), two]);
    // The same heading written another way is the same.
    assert_eq!(joined(&[row(1), row(2).heading(" SUPPLIES:")], &charge), [to(&[1]), to(&[1])]);
    // Two lines on one sheet are two payments, and two on the other are the same two.
    let lines = [row(1), R::new(2, "Corner Cafe", 1340).day(2024, 3, 10), row(2), R::new(2, "Corner Cafe", 1340).day(2024, 3, 10).sheet(2)];
    let charges = [pay(1, date(2024, 3, 10), 1340, "CORNER CAFE"), pay(2, date(2024, 3, 11), 1340, "CORNER CAFE")];
    assert_eq!(joined(&lines, &charges), [OPEN, OPEN, OPEN, OPEN]);
}

// ---- K10

#[test]
fn names_by_hand() {
    use Joined::Unmatched;
    let on = date(2024, 3, 10);
    let one = |name: &str, text: &str| {
        joined(&[R::new(1, name, 500).day(2024, 3, 10)], &[pay(1, on, 500, text)]).remove(0)
    };
    // His own words: a whole word of the charge, or words that only spaces part, read as one.
    assert_eq!(one("Cornercafe march", "CORNER CAFE 12"), to(&[1]));
    assert_eq!(one("Rnercafe", "CORNER CAFE 12"), Unmatched);
    assert_eq!(one("Corner", "CORNER CAFE 12"), to(&[1]));
    // All four of a short word; three are too few; a letter more or less is another word.
    assert_eq!(one("the Oaks", "OAKS SIDE"), to(&[1]));
    assert_eq!(one("an Oak", "OAK SIDE"), Unmatched);
    assert_eq!(one("the Oaks", "OAK SIDE"), Unmatched);
    // Accents and apostrophes.
    assert_eq!(one("Épicerie lunch", "EPICERIE NOVA"), to(&[1]));
    assert_eq!(one("Obriens", "O'BRIEN'S PUB"), to(&[1]));
    assert_eq!(one("O’Brien", "OBRIEN PUB"), to(&[1]));
    assert_eq!(one("Epicerie", "Épicerie Nova"), to(&[1]));
    assert_eq!(one("Obrien", "O’BRIEN PUB"), to(&[1]));
    // His word may lack the S the bank's word ends in: a plural, or the possessive without its mark.
    assert_eq!(one("Obrien", "OBRIENS PUB"), to(&[1]));
    assert_eq!(one("Cafes", "CAFE ROMA"), Unmatched);
    // Another sign than a space or apostrophe does not join letters.
    assert_eq!(one("Cornercafe", "CORNER-CAFE"), Unmatched);
    assert_eq!(one("Corner", "CORNER-CAFE"), to(&[1]));
    // The letters at the start of a longer word are no word (the report's cases 1, 3 and 7).
    assert_eq!(one("Cedar bread", "CEDARBROOK MARKET"), Unmatched);
    assert_eq!(one("lunch with Bob", "ATM WITHDRAWAL"), Unmatched);
    assert_eq!(one("Vans", "VAN SERVICE CENTER"), Unmatched);
    assert_eq!(one("Cedar bread", "CEDAR HILL BAKERY"), to(&[1]));
    // Case 1b, by day, and case 9: a day of another year makes no pair either.
    let by = |row: R, charge: Payment| joined(&[row], &[charge]).remove(0);
    let day = |d| pay(1, date(2024, 3, d), 2500, "CEDARBROOK MARKET");
    assert_eq!(by(R::new(1, "Cedar bread", 2500).day(2024, 3, 10), day(13)), Unmatched);
    assert_eq!(by(R::new(1, "Cedar bread", 2500), day(13)), Unmatched);
    assert_eq!(by(R::new(1, "Cedar bread", 2500).day(2023, 3, 10), day(13)), Unmatched);

    // Bank text that shares five letters with another shop: a key of the charges, a star, or digits.
    let market = [pay(1, on, 500, "CEDAR HILL BAKERY"), pay(2, date(2023, 1, 1), 9, "CEDARBROOK MARKET")];
    let row = |name: &str| [R::new(1, name, 500).day(2024, 3, 10)];
    assert_eq!(joined(&row("CEDARBROOK MARKET"), &market), [Unmatched]);
    assert_eq!(joined(&row("SQ *CEDARWOOD"), &market), [Unmatched]);
    assert_eq!(joined(&row("CEDARWOOD 0042"), &market), [Unmatched]);
    assert_eq!(joined(&row("Cedar bread"), &market), [to(&[1])]);
    // Case 2: his copy of the bank's text when its own paper is missing in every year.
    assert_eq!(joined(&row("CEDARBROOK MARKET"), &market[..1]), [Unmatched]);
    // Case 5: two words alike are no longer enough; the shorter must be all the leading words.
    let hardware = [pay(1, on, 500, "CEDAR HILL BAKERY"), pay(3, date(2023, 1, 1), 9, "CEDAR HILL HARDWARE")];
    assert_eq!(joined(&row("CEDAR HILL HARDWARE"), &hardware), [Unmatched]);
    assert_eq!(joined(&row("CEDAR HILL BAKERY"), &hardware), [to(&[1])]);
    // Several words in capitals are the bank's, though no paper of his has them: the key only.
    assert_eq!(joined(&row("CEDAR HILL HARDWARE"), &market[..1]), [Unmatched]);
    assert_eq!(joined(&row("Cedar hill hardware"), &market[..1]), [to(&[1])]);
    // A shop the bank writes in two ways.
    assert_eq!(one("BLUE KETTLE CAFE", "BLUE KETTLE CAFE DOWNTOWN"), to(&[1]));
    assert_eq!(one("BLUE KETTLE CAFE", "BLUE KETTLE BOOKS"), Unmatched);
    assert_eq!(one("BLUE KETTLE CAFE DOWNTOWN", "BLUE KETTLE CAFE"), to(&[1]));
    assert_eq!(one("NORTHSTAR PAPER", "NORTHSTAR PAPER GOODS"), to(&[1]));
    // One word alone leads only with six letters.
    assert_eq!(one("PRAIRIE", "PRAIRIE SALEM"), to(&[1]));
    let maple = [pay(1, on, 500, "MAPLE SALEM"), pay(2, date(2023, 1, 1), 9, "MAPLE")];
    assert_eq!(joined(&[R::new(1, "MAPLE", 500).day(2024, 3, 10)], &maple), [Unmatched]);
    let two_ways = [pay(1, on, 500, "BLUE KETTLE CAFE DOWNTOWN"), pay(2, date(2023, 1, 1), 9, "BLUE KETTLE CAFE")];
    assert_eq!(joined(&row("BLUE KETTLE CAFE"), &two_ways), [to(&[1])]);

    // A word that begins texts of 10 merchants says nothing; of 9 it does.
    for (merchants, want) in [(9, to(&[0])), (10, Unmatched)] {
        let mut charges = vec![pay(0, on, 500, "GARDEN ROOM")];
        charges.extend((1..merchants).map(|n| pay(n, date(2023, 1, 1), 9, &format!("GARDEN {}", "X".repeat(n)))));
        assert_eq!(joined(&row("Garden"), &charges), [want], "{merchants} merchants");
    }
    // The same for 10 and 9 names of the workbook.
    for (names, want) in [(9, to(&[1])), (10, Unmatched)] {
        let mut book = vec![R::new(1, "Flyers Zed", 500).day(2024, 3, 10)];
        book.extend((1..names).map(|n| R::new(n as u32 + 1, &format!("Flyers {}", "q".repeat(n)), 77)));
        // Said twice it is still one name.
        book.push(R::new(40, "flyers  zed", 88));
        assert_eq!(joined(&book, &[pay(1, on, 500, "FLYERS DEPOT")])[0], want, "{names} names");
    }
}

/// n times: the charges are of one shop, or the row stays open.
#[test]
fn n_times_means_one_shop() {
    let five = R::new(1, "Cafe", 1340).times(5);
    let charge = |n: usize, text: &str| pay(n, date(2024, n as u8, 3), 1340, text);
    let mut mixed: Vec<Payment> = (1..=3).map(|n| charge(n, "CORNER CAFE")).collect();
    mixed.extend((4..=5).map(|n| charge(n, "CAFE ROMA")));
    assert_eq!(joined(std::slice::from_ref(&five), &mixed), [OPEN]);
    let one: Vec<Payment> = (1..=5).map(|n| charge(n, "CAFE ROMA")).collect();
    assert_eq!(joined(&[five], &one), [to(&[1, 2, 3, 4, 5])]);
}

/// Where the join could be a product of the rows and the charges, it is not.
#[test]
fn a_crowd_is_open_and_costs_little() {
    let year = |n: usize| date(2024, 1 + (n % 12) as u8, 1 + (n % 28) as u8);
    for size in [100usize, 400] {
        let of: Vec<R> = (0..size).map(|n| R::new(n as u32 + 1, "Corner Cafe", 500)).collect();
        let charges: Vec<Payment> = (0..size).map(|n| pay(n, year(n), 500, "CORNER CAFE")).collect();
        let (out, steps) = join_counted(&rows(&of), &charges, &no_cards());
        assert!(out.iter().all(|j| *j == OPEN), "{size} equal rows");
        assert!(steps < 12 * (2 * size), "{size} rows and {size} charges took {steps} steps");
    }
    // A row that could be any of 65 charges keeps none, and no other row takes one of them.
    let crowd: Vec<Payment> = (0..65).map(|n| pay(n, year(n), 500, "CORNER CAFE")).collect();
    let of = [R::new(1, "Corner Cafe", 500), R::new(2, "Corner Cafe", 500).day(2024, 3, 2)];
    let out = joined(&of, &crowd);
    assert_eq!(out[0], OPEN);
    assert_eq!(out[1], OPEN, "a charge of the crowd is no one else's either");
    // Over the limit of rows nothing is joined, and nothing takes long.
    let many: Vec<R> = (0..50_001).map(|n| R::new(n + 1, "Corner Cafe", 500).book((n % 200) as u8, 2024)).collect();
    let one = [pay(1, date(2024, 3, 3), 500, "CORNER CAFE")];
    let (out, steps) = join_counted(&rows(&many), &one, &no_cards());
    assert!(out.iter().all(|j| *j == Joined::Unmatched) && steps == 0);
}

/// "Van Wash" and "Vanwash" are one name, but not the same words.
#[test]
fn one_name_written_two_ways_keeps_the_words_of_both() {
    let of = [R::new(1, "Van Wash", 500).day(2024, 3, 10), R::new(2, "Vanwash", 700).day(2024, 3, 10)];
    let on = date(2024, 3, 10);
    let charges = [pay(1, on, 500, "WASH BAY"), pay(2, on, 700, "VANGUARD")];
    assert_eq!(joined(&of, &charges), [to(&[1]), Joined::Unmatched]);
    let charges = [pay(1, on, 500, "WASH BAY"), pay(2, on, 700, "SUDS VAN WASH")];
    assert_eq!(joined(&of, &charges), [to(&[1]), to(&[2])]);
}

// ---- the families of the generator

/// A plain generator of its own, so that a shuffle does not depend on the one under test.
struct Mix(u64);
impl Mix {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) % n as u64) as usize
    }
    fn shuffle<T>(&mut self, of: &mut [T]) {
        for i in (1..of.len()).rev() {
            of.swap(i, self.below(i + 1));
        }
    }
}

fn row_of(t: &workbook::TruthRow) -> PastRow {
    use workbook::Sort as S;
    PastRow {
        at: Region {
            page: t.at.page,
            left: t.at.left as i32,
            top: t.at.top as i32,
            right: t.at.left as i32 + 1,
            bottom: t.at.top as i32 + 1,
        },
        name: t.name.clone(),
        day: t.day.map(|d| date(d.0, d.1, d.2)),
        day_text: t.day_text.clone(),
        paid_with: t.paid_with.clone(),
        heading: t.heading.clone(),
        amount: Money::from_cents(t.cents),
        times: t.times,
        sort: match t.sort {
            S::Payment => Sort::Payment,
            S::Several => Sort::Several,
            S::Empty => Sort::Empty,
            S::Sum => Sort::Sum,
            S::Shared => Sort::Shared,
            S::Estimate => Sort::Estimate,
            S::Refund => Sort::Refund,
        },
    }
}

/// The shop the bank writes with a name that is like the one his workbook uses for another: the
/// charge that must NOT be taken for his row when its own paper is missing, or it is cash.
fn lookalike(name: &str) -> Option<&'static str> {
    Some(match name {
        "Cedar bread" => "CEDARBROOK MARKET",
        "CEDARBROOK MARKET" => "CEDAR HILL BAKERY",
        "BLUE KETTLE CAFE" => "BLUE KETTLE BOOKS",
        "Northstar paper" => "NORTHSTAR TRAVEL",
        _ => return None,
    })
}

#[test]
fn any_order_gives_the_same() {
    let known = Known {
        endings: ENDINGS.iter().enumerate().filter_map(|(n, e)| Some(((*e)?.to_owned(), account(n)))).collect(),
    };
    let (mut there, mut found, mut wrong, mut unpaid, mut undated) = (0u32, 0u32, 0u32, 0u32, 0u32);
    // The texts the bank writes for each of his names; a label of a row may be of no other shop.
    let writes = |name: &str| -> Vec<&str> {
        match name {
            "CEDARBROOK MARKET" => vec!["CEDARBROOK MARKET", workbook::MARKET_SHORT],
            "Cedar bread" => vec!["CEDAR HILL BAKERY"],
            "BLUE KETTLE CAFE" => vec!["BLUE KETTLE CAFE", "BLUE KETTLE CAFE DOWNTOWN"],
            "Northstar paper" => vec!["NORTHSTAR PAPER GOODS", workbook::STATIONER_SHORT],
            // Names that share one common word with a shop he never meant: no shop at all.
            _ => vec![],
        }
    };
    let every_heading: BTreeMap<String, CategoryId> =
        ["Supplies", "Repairs", "Meals", "Office", "Office costs", "Travel", "Postage"].iter().map(|h| (compared(h), category(1))).collect();
    let (mut wrong_labels, mut by_word) = (0u32, 0u32);
    for seed in 0..500 {
        let family = workbook::years(seed, 2025);
        let mut texts: BTreeSet<String> = family.papers.rows.iter().map(|r| r.text.clone()).collect();
        // A side of a load or of a card payment is not asked what it was for.
        let mut charges: Vec<Payment> = family
            .papers
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| !matches!(r.speaks, Some(Speaks::Load | Speaks::Card)))
            .map(|(n, r)| {
                let mut p = pay(n, date(r.day.0, r.day.1, r.day.2), r.cents, &r.text);
                p.account = account(r.account);
                p
            })
            .collect();
        let mut of = Vec::new();
        let mut truth = BTreeMap::new();
        let mut decoys = Vec::new();
        for (book, (year, made)) in family.books.iter().enumerate() {
            for t in made.sheets.iter().flat_map(|s| &s.rows) {
                let id = RowId { document: document(book as u8), sheet: t.at.page, row: t.at.top, column: t.at.left };
                let paid = &family.joins.iter().find(|j| j.book == book && j.at == t.at).unwrap().paid;
                truth.insert(id.clone(), paid.iter().map(|&n| tx(n)).collect::<Vec<_>>());
                // His row is of no payment on these papers (cash, or its paper is missing): the bank
                // has a payment of the same amount at a shop with a like name, which he did not list.
                // Never on the very day and amount of three of his rows with one name: that would prove
                // the name to mean the shop. Two may meet by chance; the others are a few days off.
                if let (true, Some(like)) = (paid.is_empty(), t.name.as_deref().and_then(lookalike)) {
                    let day = t.day.map_or(date(*year, 6, 15), |d| date(d.0, d.1, d.2));
                    let by_chance = decoys.iter().filter(|d: &&(&str, Date, i64)| d.0 == like).count() < 2;
                    let day = if by_chance { day } else { date(day.year, day.month, if day.day > 3 { day.day - 2 } else { day.day + 2 }) };
                    decoys.push((like, day, t.cents));
                }
                // The bank wrote his shop so shortly that the name does not agree; and a payment of the
                // same amount, written as he writes it, lies three days off. The payment between is
                // the nearer, and his row is never joined to the farther.
                let shortened = paid.first().is_some_and(|&n| family.papers.rows[n].text == workbook::MARKET_SHORT);
                // (Only a row with a day: one without has no nearer payment, and is joined by year to the
                // only payment of its amount in the year whose name agrees.)
                // The stationer's, for a few months only, too few rows to prove the name: there the rule
                // that the nearer payment is never passed over is all that protects his row.
                let stationer = paid.first().is_some_and(|&n| family.papers.rows[n].text == workbook::STATIONER_SHORT);
                if t.day.is_some() && ((shortened && of.len() % 7 == 0) || stationer) {
                    let day = t.day.map_or(date(*year, 6, 15), |d| date(d.0, d.1, d.2));
                    let off = date(day.year, day.month, if day.day > 24 { day.day - 3 } else { day.day + 3 });
                    decoys.push((if stationer { "NORTHSTAR PAPER GOODS" } else { "CEDARBROOK MARKET" }, off, t.cents));
                }
                of.push(R { id, year: *year, row: row_of(t) });
            }
        }
        // Shops that hold one word of his one-word names ("Pump", "Insurance") and nothing else of them.
        for (n, text) in ["PUMP N GO STATION", "PET INSURANCE CO"].into_iter().enumerate() {
            decoys.push((text, date(2025, 3, 3), 999_900 + n as i64));
        }
        texts.extend(decoys.iter().map(|d| d.0.to_owned()));
        let texts: Vec<String> = texts.into_iter().collect();
        for (n, (like, day, cents)) in decoys.into_iter().enumerate() {
            let mut p = pay(100_000 + n, day, cents, like);
            p.account = account(0);
            charges.push(p);
        }
        for c in &mut charges {
            c.merchant = texts.binary_search(&c.texts[0].as_str().to_owned()).unwrap() as u32;
        }
        let by_id = |of: &[R], out: Vec<Joined>| -> BTreeMap<RowId, Joined> { of.iter().map(|r| r.id.clone()).zip(out).collect() };
        let first = by_id(&of, join(&rows(&of), &charges, &known));
        let mut mix = Mix(seed);
        mix.shuffle(&mut of);
        mix.shuffle(&mut charges);
        assert_eq!(by_id(&of, join(&rows(&of), &charges, &known)), first, "seed {seed}");
        let (_, labels) = learn(&rows(&of), &charges, &known, &every_heading);
        for l in labels.all().iter().filter(|l| matches!(l.id, LabelId::Row(_))) {
            let LabelId::Row(id) = &l.id else { continue };
            let name = of.iter().find(|r| r.id == *id).and_then(|r| r.row.name.clone()).unwrap();
            by_word += u32::from(l.how == How::Word);
            wrong_labels += u32::from(!writes(&name).contains(&texts[l.merchant as usize].as_str()));
        }
        for (id, paid) in &truth {
            let got = match &first[id] {
                Joined::To(ids) => Some(ids),
                _ => None,
            };
            if let Some(ids) = got {
                // A join the truth does not have: a payment he did not make there, or another one.
                if ids == paid {
                    found += 1;
                } else {
                    wrong += 1;
                }
            }
            unpaid += u32::from(paid.is_empty());
            there += u32::from(!paid.is_empty());
        }
        undated += of.iter().filter(|r| r.row.day.is_none()).count() as u32;
    }
    println!("{wrong} wrong joins ({unpaid} rows of no payment on these papers, {undated} rows without a day); {found} of {there} true joins found");
    assert_eq!(wrong, 0, "wrong joins of {unpaid} unpaid rows");
    println!("{by_word} labels by his word, {wrong_labels} of another shop");
    assert_eq!(wrong_labels, 0, "a label teaches a shop it is not");
    assert!(by_word > 500, "{by_word} labels by his word");
    assert!(there > 20_000);
    assert!(found * 100 >= there * 90, "{found} of {there}");
}

/// A text has its key by construction: made with it, or the one the ledger had read already.
#[test]
fn a_text_has_the_key_it_was_made_with() {
    let text = Text::new("CORNER CAFE 12");
    assert_eq!(text.as_str(), "CORNER CAFE 12");
    assert!(text.key().is_some());
    assert!(Text::new("1234 5678").key().is_none(), "no word, no key");
    let kept = Text::known("anything the bank printed", key("ELM FORGE"));
    assert!(kept.key() == key("ELM FORGE").as_ref());
    let mut charge = pay(1, date(2024, 3, 10), 500, "x");
    charge.texts = vec![kept];
    assert_eq!(joined(&[R::new(1, "ELM FORGE", 500).day(2024, 3, 10)], &[charge]), [to(&[1])]);
    // Nothing of the text shows.
    let shown = format!("{text:?} {:?}", Text::new("Corner"));
    assert!(!shown.contains("CORNER") && !shown.contains("Corner"), "{shown}");
}

/// The day written two ways on two sheets is one day: one payment, one label.
#[test]
fn one_payment_on_two_sheets_with_the_day_written_two_ways() {
    let first = R::new(1, "Corner Cafe", 1340).day(2024, 3, 10);
    let mut second = R::new(1, "Corner Cafe", 1340).day(2024, 3, 10).sheet(2);
    second.row.day_text = Some("10 March".into());
    let far = [pay(1, date(2023, 1, 1), 9, "CORNER CAFE")];
    assert_eq!(labels_of(&[first, second], &far).len(), 1);
}

/// Rows by day and by year, n times, one payment on two sheets, a card, copies of the year before,
/// and the labels of all: free of the order of rows and of charges.
#[test]
fn every_rule_and_the_labels_are_free_of_order() {
    let on = |m, d| date(2024, m, d);
    let mut charges = vec![
        pay(1, on(3, 10), 1340, "CORNER CAFE"),
        pay(2, on(6, 1), 500, "ELM FORGE"),
        pay(3, on(7, 7), 900, "POTTERY SHED"),
        pay(4, on(7, 9), 900, "POTTERY SHED"),
        pay(6, on(8, 1), 300, "BOOK NOOK"),
        pay(7, on(8, 2), 300, "BOOK NOOK"),
        pay(8, date(2023, 2, 2), 77, "ELM FORGE"),
    ];
    charges.extend((0..3).map(|n| pay(20 + n, on(1 + n as u8, 4), 250, "MILL STREET BAKERY")));
    charges[5].account = account(2);
    let known = Known { endings: vec![("2020".into(), account(2))] };
    let of = vec![
        R::new(1, "Corner Cafe", 1340).day(2024, 3, 11),
        R::new(2, "Elm Forge", 500),
        R::new(3, "Mill Street Bakery", 250).times(3),
        R::new(4, "Pottery Shed", 900).day(2024, 7, 8),
        R::new(4, "Pottery Shed", 900).day(2024, 7, 8).sheet(2),
        R::new(5, "Book Nook", 300).day(2024, 8, 1).card("2020"),
        R::new(6, "Elm Forge", 77).book(2, 2023),
        R::new(6, "Elm Forge", 77).book(3, 2024),
    ];
    let (mut of, mut charges) = (of, charges);
    let by_id = |of: &[R], charges: &[Payment]| {
        let (out, labels) = learn(&rows(of), charges, &known, &headings());
        let answers: BTreeMap<RowId, Joined> = of.iter().map(|r| r.id.clone()).zip(out).collect();
        (answers, labels.all().to_vec(), labels.shops().len())
    };
    let first = by_id(&of, &charges);
    assert!(first.0.values().filter(|j| matches!(j, Joined::To(_))).count() >= 5, "{:?}", first.0.values());
    assert!(first.0.values().any(|j| *j == Joined::Carried) && first.0.values().any(|j| *j == OPEN));
    let mut mix = Mix(5);
    for _ in 0..200 {
        mix.shuffle(&mut of);
        mix.shuffle(&mut charges);
        assert_eq!(by_id(&of, &charges), first);
    }
}

// ---- K12

fn headings() -> BTreeMap<String, CategoryId> {
    BTreeMap::from([(compared("Supplies"), category(1)), (compared("Repairs"), category(2))])
}

#[test]
fn copied_rows_are_carried_over() {
    let name = |n: usize| format!("SHOP {}{}", char::from(b'A' + (n / 26) as u8), char::from(b'A' + (n % 26) as u8));
    let old = |n: usize| R::new(n as u32, &name(n), 1000 + n as i64).day(2023, 1 + (n % 12) as u8, 5);
    let mut of: Vec<R> = (0..40).map(|n| old(n).book(1, 2023)).collect();
    of.extend((0..40).map(|n| old(n).book(2, 2024)));
    // Every shop is on his papers, so that a row not carried would give a label by its text.
    let mut charges: Vec<Payment> = (0..40).map(|n| pay(n, date(2022, 1, 1), 1, &name(n))).collect();
    charges.push(pay(100, date(2024, 7, 7), 1017, &name(17)));
    let (out, labels) = learn(&rows(&of), &charges, &no_cards(), &headings());
    for (n, got) in out[40..].iter().enumerate() {
        let want = if n == 17 { to(&[100]) } else { Joined::Carried };
        assert_eq!(*got, want, "row {n}");
    }
    assert!(out[..40].iter().all(|j| *j == Joined::Unmatched));
    let of_2024: Vec<&LabelId> = labels.all().iter().filter(|l| l.year == 2024).map(|l| &l.id).collect();
    assert_eq!(of_2024, [&LabelId::Charge(tx(100))]);
    assert_eq!(labels.all().len(), 41);
    // Changed in any of the five, it is not carried.
    let base = || R::new(1, "Elm Forge", 500).day(2023, 3, 3);
    let changed = [
        base().heading("Repairs"),
        R::new(1, "Elm Forge Two", 500).day(2023, 3, 3),
        R::new(1, "Elm Forge", 501).day(2023, 3, 3),
        base().times(2),
        base().day(2023, 3, 4),
    ];
    for row in changed {
        let both = [base().book(1, 2023), row.book(2, 2024)];
        assert_eq!(joined(&both, &[])[1], Joined::Unmatched);
    }
    // The workbook of two years before is not the one before.
    assert_eq!(joined(&[base().book(1, 2022), base().book(2, 2024)], &[])[1], Joined::Unmatched);
}

// ---- K13

fn labels_of(of: &[R], charges: &[Payment]) -> Vec<Label> {
    learn(&rows(of), charges, &no_cards(), &headings()).1.all().to_vec()
}

fn ids(labels: &[Label]) -> Vec<LabelId> {
    labels.iter().map(|l| l.id.clone()).collect()
}

#[test]
fn labels_by_hand() {
    let on = date(2024, 3, 10);
    let row = || R::new(1, "Corner Cafe", 1340).day(2024, 3, 10);
    let cafe = pay(1, on, 1340, "CORNER CAFE");
    let merchant = cafe.merchant;
    // Joined: the merchant and the charge.
    let got = labels_of(&[row()], &[cafe]);
    assert_eq!(ids(&got), [LabelId::Charge(tx(1))]);
    assert!(got[0].merchant == merchant && got[0].year == 2024 && got[0].category == category(1) && got[0].text == "Corner Cafe");
    // Own words join the charge and take its merchant.
    let got = labels_of(&[R::new(1, "cornercafe lunch", 1340).day(2024, 3, 10)], &[pay(1, on, 1340, "CORNER CAFE")]);
    assert_eq!(ids(&got), [LabelId::Charge(tx(1))]);
    // Five charges, five labels.
    let charges: Vec<Payment> = (1..=5).map(|n| pay(n, date(2024, n as u8, 1), 1340, "CORNER CAFE")).collect();
    assert_eq!(labels_of(&[R::new(1, "Corner Cafe", 1340).times(5)], &charges).len(), 5);

    // Not joined: an equal key gives a label of the row, whether open or unmatched.
    let by_row = [LabelId::Row(row().id)];
    let far = |text: &str| pay(1, date(2023, 1, 1), 9, text);
    assert_eq!(ids(&labels_of(&[row()], &[far("CORNER CAFE")])), by_row);
    let open = [pay(1, on, 1340, "CORNER CAFE"), pay(2, on, 1340, "CORNER CAFE")];
    assert_eq!(ids(&labels_of(&[row()], &open)), by_row);
    // An alike key gives no label by key, and his own words that agree give one by his word (the old
    // plan gave none for either); a key of two merchants gives none.
    let word = |of: &[R], charges: &[Payment]| labels_of(of, charges).iter().map(|l| (l.id.clone(), l.how)).collect::<Vec<_>>();
    assert_eq!(word(&[row()], &[far("CORNER CAFE DOWNTOWN")]), [(by_row[0].clone(), How::Word)]);
    // His words must lead the shop's name, in its order: "cafe on the corner" is not "corner cafe".
    assert_eq!(word(&[R::new(1, "cafe on the corner", 1340)], &[far("CORNER CAFE")]), []);
    let mut second = pay(2, date(2023, 1, 1), 9, "CORNER CAFE");
    second.merchant += 1;
    assert_eq!(labels_of(&[row()], &[far("CORNER CAFE"), second]), []);
    // No heading answered: none.
    assert_eq!(labels_of(&[row().heading("Travel")], &[pay(1, on, 1340, "CORNER CAFE")]), []);
    assert_eq!(labels_of(&[row().heading("Travel")], &[far("CORNER CAFE")]), []);
    // Each sort but a payment: none.
    for sort in [Sort::Several, Sort::Empty, Sort::Sum, Sort::Shared, Sort::Estimate, Sort::Refund] {
        assert_eq!(labels_of(&[row().sort(sort)], &[far("CORNER CAFE")]), [], "{sort:?}");
    }
    // Two headings for one payment: none, though the key is equal.
    let two = [row(), row().sheet(2).heading("Repairs")];
    assert_eq!(labels_of(&two, &[pay(1, on, 1340, "CORNER CAFE")]), []);
    // One payment on two sheets is one label, joined or not.
    let same = [row(), row().sheet(2)];
    assert_eq!(ids(&labels_of(&same, &[pay(1, on, 1340, "CORNER CAFE")])), [LabelId::Charge(tx(1))]);
    assert_eq!(ids(&labels_of(&same, &[far("CORNER CAFE")])), by_row);
}

/// A label keeps by which rule its row was joined, so that each kind can be counted and a
/// suggestion held to the stronger ones later. Nothing here decides anything.
#[test]
fn a_label_keeps_the_rule_that_joined_its_row() {
    let how = |rows: &[R], charges: &[Payment]| labels_of(rows, charges).iter().map(|l| l.how).collect::<Vec<_>>();
    let on = date(2024, 3, 10);
    let cafe = |n| pay(n, on, 1340, "CORNER CAFE");
    // A row with a day, joined by day and name.
    assert_eq!(how(&[R::new(1, "Corner Cafe", 1340).day(2024, 3, 10)], &[cafe(1)]), [How::DayAndName]);
    // A row with no day, and one whose day is outside the year: by name alone.
    assert_eq!(how(&[R::new(1, "Corner Cafe", 1340)], &[cafe(1)]), [How::NameAlone]);
    assert_eq!(how(&[R::new(1, "Corner Cafe", 1340).day(2022, 3, 10)], &[cafe(1)]), [How::NameAlone]);
    // n times: all n labels say so.
    let charges: Vec<Payment> = (1..=3).map(|n| pay(n, date(2024, n as u8, 3), 1340, "CORNER CAFE")).collect();
    assert_eq!(how(&[R::new(1, "Corner Cafe", 1340).times(3)], &charges), [How::Times; 3]);
    // Not joined, a key equal to a shop's: by key.
    let far = pay(1, date(2023, 1, 1), 9, "CORNER CAFE");
    assert_eq!(how(&[R::new(1, "Corner Cafe", 1340).day(2024, 3, 10)], &[far]), [How::Key]);
    // Mixed in one workbook, each its own.
    let rows = [R::new(1, "Corner Cafe", 1340).day(2024, 3, 10), R::new(2, "Elm Forge", 500)];
    let charges = [cafe(1), pay(2, date(2024, 8, 8), 500, "ELM FORGE")];
    let mut kinds = how(&rows, &charges);
    kinds.sort();
    assert_eq!(kinds, [How::DayAndName, How::NameAlone]);
}

// ---- after the first private check: the nearer payment, names his rows prove, labels by his word

/// A charge of a merchant of our own choosing.
fn pay_of(n: usize, day: Date, cents: i64, text: &str, merchant: u32) -> Payment {
    Payment { merchant, ..pay(n, day, cents, text) }
}

/// Both orders of the charges and of the rows give the answer.
fn joined_either_way(of: &[R], charges: Vec<Payment>, known: &Known) -> Vec<Joined> {
    let first = join(&rows(of), &charges, known);
    let (mut of_back, mut charges_back) = (of.to_vec(), charges);
    of_back.reverse();
    charges_back.reverse();
    let mut back = join(&rows(&of_back), &charges_back, known);
    back.reverse();
    assert_eq!(first, back, "the order of the input decides");
    first
}

#[test]
fn a_nearer_payment_of_the_same_amount_is_never_passed_over() {
    let row = || R::new(1, "Corner Cafe", 1961).day(2024, 2, 27);
    let short = |n, day| pay_of(n, day, 1961, "CRNR CF 88", 1);
    let named = |n, day| pay_of(n, day, 1961, "CORNER CAFE 12", 2);
    let both = || vec![short(1, date(2024, 2, 27)), named(2, date(2024, 3, 3))];
    let none = no_cards();
    // The payment of the same day, whose name does not agree, lies nearer than the one that does.
    assert_eq!(joined_either_way(&[row()], both(), &none), [OPEN]);
    assert_eq!(joined_either_way(&[row()], vec![named(2, date(2024, 3, 3))], &none), [to(&[2])]);
    // Unless the nearer one is another row's: his own text of it joins it by its key.
    let other = R::new(2, "CRNR CF 88", 1961).day(2024, 2, 27);
    assert_eq!(joined_either_way(&[row(), other], both(), &none), [to(&[2]), to(&[1])]);
    // An equal distance is not nearer; a farther one is nothing.
    let equal = vec![short(1, date(2024, 2, 24)), named(2, date(2024, 3, 1))];
    assert_eq!(joined_either_way(&[row()], equal, &none), [to(&[2])]);
    let farther = vec![short(1, date(2024, 2, 22)), named(2, date(2024, 3, 1))];
    assert_eq!(joined_either_way(&[row()], farther, &none), [to(&[2])]);
    // Only a payment the row may be: with a card named, one of another account is no reason.
    let known = Known { endings: vec![("2020".into(), account(2))] };
    let mut on_card = named(2, date(2024, 3, 3));
    on_card.account = account(2);
    assert_eq!(joined_either_way(&[row().card("2020")], vec![short(1, date(2024, 2, 27)), on_card], &known), [to(&[2])]);
    // A crowd of them is too many to be told apart: it passes nothing.
    let mut crowd: Vec<Payment> = (0..70).map(|n| pay_of(10 + n, date(2024, 2, 28), 1961, "SOMEWHERE ELSE", 3)).collect();
    crowd.push(named(2, date(2024, 3, 3)));
    assert_eq!(joined_either_way(&[row()], crowd, &none), [OPEN]);

    // By year: the row's day outside the year, read as the same day of the workbook's year.
    let old = || R::new(1, "Corner Cafe", 1961).day(2023, 2, 27);
    let later = named(2, date(2024, 8, 9));
    assert_eq!(joined_either_way(&[old()], vec![short(1, date(2024, 2, 27)), named(2, date(2024, 8, 9))], &none), [OPEN]);
    assert_eq!(joined_either_way(&[old()], vec![later], &none), [to(&[2])]);
    assert_eq!(joined_either_way(&[old()], vec![short(1, date(2024, 2, 28)), named(2, date(2024, 8, 9))], &none), [to(&[2])]);
    let theirs = R::new(2, "CRNR CF 88", 1961).day(2023, 2, 27);
    assert_eq!(joined_either_way(&[old(), theirs], vec![short(1, date(2024, 2, 27)), named(2, date(2024, 8, 9))], &none), [to(&[2]), to(&[1])]);
    // A row with no day at all has no nearer payment.
    let bare = R::new(1, "Corner Cafe", 1961);
    assert_eq!(joined_either_way(&[bare], vec![short(1, date(2024, 2, 27)), named(2, date(2024, 8, 9))], &none), [to(&[2])]);
}

/// Three rows of one name that each have the exact day and amount of the one payment of that day
/// and amount, of one merchant, and at least two amounts.
fn proving(name: &str) -> Vec<R> {
    vec![
        R::new(1, name, 1961).day(2024, 2, 27),
        R::new(2, name, 725).day(2024, 3, 9),
        R::new(3, name, 1200).day(2024, 4, 2),
    ]
}

fn short_payments(merchant: u32) -> Vec<Payment> {
    let day = |m, d| date(2024, m, d);
    let of = |n, day, cents| pay_of(n, day, cents, "CRNR CF 88", merchant);
    vec![of(1, day(2, 27), 1961), of(2, day(3, 9), 725), of(3, day(4, 2), 1200), of(4, day(5, 1), 444)]
}

#[test]
fn a_name_his_rows_prove_agrees() {
    let none = no_cards();
    // Without the proof "Corner Cafe" and "CRNR CF 88" share no word: nothing joins.
    let mut of = proving("Corner Cafe");
    of.push(R::new(4, "Corner Cafe", 444));
    assert_eq!(joined_either_way(&of[..2], short_payments(7), &none), vec![Joined::Unmatched; 2], "two rows prove nothing");
    // Three do, also for a row without a day, which still needs the one payment of its amount.
    assert_eq!(joined_either_way(&of, short_payments(7), &none), [to(&[1]), to(&[2]), to(&[3]), to(&[4])]);
    let mut twice = short_payments(7);
    twice.push(pay_of(5, date(2024, 9, 9), 444, "CRNR CF 88", 7));
    assert_eq!(joined_either_way(&of, twice, &none)[3], OPEN, "two payments of the amount in the year");
    // His words and the bank text agree the same way: any of the rules uses the proof.
    let mut times = proving("Power(upstairs)");
    times.push(R::new(4, "Power(upstairs)", 300).times(2));
    let mut power: Vec<Payment> = [(1, 2, 27, 1961), (2, 3, 9, 725), (3, 4, 2, 1200)]
        .iter()
        .map(|&(n, m, d, c)| pay_of(n, date(2024, m, d), c, "POWERMO UTIL PAY", 7))
        .collect();
    power.extend([pay_of(4, date(2024, 6, 1), 300, "POWERMO UTIL PAY", 7), pay_of(5, date(2024, 7, 1), 300, "POWERMO UTIL PAY", 7)]);
    assert_eq!(joined_either_way(&times, power, &none)[3], to(&[4, 5]), "n times, of one merchant");
}

#[test]
fn what_could_prove_a_wrong_name() {
    let none = no_cards();
    let day = |m, d| date(2024, m, d);
    // One amount only: a subscription's price proves nothing.
    let same: Vec<R> = [(2, 27), (3, 27), (4, 27)].iter().enumerate().map(|(n, &(m, d))| R::new(n as u32 + 1, "Corner Cafe", 999).day(2024, m, d)).collect();
    let paid: Vec<Payment> = [(2, 27), (3, 27), (4, 27)].iter().enumerate().map(|(n, &(m, d))| pay_of(n, day(m, d), 999, "CRNR CF 88", 7)).collect();
    assert_eq!(joined(&same, &paid), vec![Joined::Unmatched; 3]);
    // Two subscriptions of one price on one day each month: the payment is not the only one.
    let mut two = proving("Streaming");
    let mut paid: Vec<Payment> = short_payments(7);
    paid.extend([pay_of(10, day(2, 27), 1961, "OTHER SHOP", 8), pay_of(11, day(3, 9), 725, "OTHER SHOP", 8)]);
    two.push(R::new(4, "Streaming", 444));
    assert_eq!(joined_either_way(&two, paid, &none)[3], Joined::Unmatched, "two of the three rows are not alone");
    // Two rows of one day and amount, whatever their names, are not the only such row.
    let mut crowded = proving("Corner Cafe");
    crowded.push(R::new(4, "Cash", 1961).day(2024, 2, 27));
    crowded.push(R::new(5, "Corner Cafe", 444));
    assert_eq!(joined_either_way(&crowded, short_payments(7), &none)[4], Joined::Unmatched, "one of the three is not alone");
    // Rows that say several times prove nothing.
    let several: Vec<R> = proving("Corner Cafe").into_iter().map(|r| r.times(2)).collect();
    let fourth = R::new(4, "Corner Cafe", 444);
    let all: Vec<R> = several.into_iter().chain([fourth]).collect();
    assert_eq!(joined(&all, &short_payments(7))[3], Joined::Unmatched);
    // A payment of a day and amount of a card he did not name is no payment he may mean.
    let known = Known { endings: vec![("2020".into(), account(2))] };
    let mut elsewhere = short_payments(7);
    elsewhere.iter_mut().for_each(|p| p.account = account(2));
    let mut by_card: Vec<R> = proving("Corner Cafe").into_iter().map(|r| r.card("2020")).collect();
    by_card.push(R::new(4, "Corner Cafe", 444));
    assert_eq!(joined_either_way(&by_card, elsewhere, &known).iter().filter(|j| matches!(j, Joined::To(_))).count(), 4);
    // A name proved for two merchants agrees with both: a payment of either is its, but never one of
    // two. No other name is touched.
    let mut both = proving("Power");
    both.extend((0..3u32).map(|n| R::new(10 + n, "Power", 500 + 17 * i64::from(n)).day(2024, 7, 1 + n as u8)));
    both.push(R::new(20, "Power", 888));
    let paid = |extra: bool| {
        let mut paid = short_payments(7);
        paid.extend((0..3u32).map(|n| pay_of(20 + n as usize, day(7, 1 + n as u8), 500 + 17 * i64::from(n), "POWERMO UTIL PAY", 8)));
        paid.push(pay_of(30, day(8, 8), 888, "POWERMO UTIL PAY", 8));
        if extra {
            paid.push(pay_of(31, day(9, 9), 888, "CRNR CF 88", 7));
        }
        paid
    };
    assert_eq!(joined_either_way(&both, paid(false), &none)[6], to(&[30]));
    assert_eq!(joined_either_way(&both, paid(true), &none)[6], OPEN, "two merchants, one payment each");
}

#[test]
fn a_label_by_his_word_teaches_the_shop_and_joins_nothing() {
    let rosso = |n, day, text| pay_of(n, day, 100 * n as i64, text, 5);
    let charges = [rosso(1, date(2023, 1, 5), "ROSSO PIZZA DOWNTOWN 3"), rosso(2, date(2022, 1, 5), "ROSSO PIZZA DOWNTOWN 9")];
    let row = || R::new(1, "Rosso Pizza", 999);
    let got = labels_of(&[row()], &charges);
    assert_eq!(got.len(), 1);
    assert!((got[0].id == LabelId::Row(row().id), got[0].how, got[0].merchant) == (true, How::Word, 5));
    assert_eq!(joined(&[row()], &charges), [Joined::Unmatched]);
    // Charges of two merchants: no label.
    let mut two = vec![rosso(1, date(2023, 1, 5), "ROSSO PIZZA DOWNTOWN 3")];
    two.push(pay_of(2, date(2022, 1, 5), 200, "ROSSO PIZZA EAST", 6));
    assert_eq!(labels_of(&[row()], &two), []);
    // The heading must be answered, as for any label.
    assert_eq!(labels_of(&[row().heading("Travel")], &charges), []);
    // A proved name: the payments of the merchant it was proved for, and a row that joins none.
    let mut of = proving("Corner Cafe");
    of.push(R::new(4, "Corner Cafe", 5_000));
    let got = labels_of(&of, &short_payments(7));
    let by: Vec<(How, u32)> = got.iter().map(|l| (l.how, l.merchant)).collect();
    assert_eq!(by.iter().filter(|b| **b == (How::Word, 7)).count(), 1);
    assert_eq!(got.len(), 4, "three joined, one by his word");
    // A key equal to a charge's is a label by key, as before.
    let far = [pay_of(1, date(2023, 1, 1), 9, "CORNER CAFE", 4)];
    let got = labels_of(&[R::new(1, "CORNER CAFE", 1340).day(2024, 3, 10)], &far);
    assert_eq!(got.iter().map(|l| l.how).collect::<Vec<_>>(), [How::Key]);
}

/// A label by his word needs his words to lead the shop's name, as bank text does: one common word
/// is no shop, and one word alone needs six letters.
#[test]
fn a_label_by_his_word_needs_his_words_to_lead_the_shops_name() {
    let by_word = |name: &str, text: &str| {
        let far = [pay_of(1, date(2023, 1, 1), 9, text, 5)];
        labels_of(&[R::new(1, name, 1340)], &far).iter().map(|l| (l.how, l.merchant)).collect::<Vec<_>>()
    };
    for (name, text) in [
        ("Data Archive Sub.", "CITY ARCHIVE 3875"),
        ("Bowen Tree", "COPPER TREE"),
        ("Elston Holdings Inc.", "NORTH COAST HOLDINGS"),
        ("Dana Ash", "Dana Oakley"),
        ("Rent", "RENT A CAR CITY"),
        ("Insurance", "PET INSURANCE CO"),
        ("Dana", "DANA POINT FUEL"),
        ("Ace Hardware", "CORNER HARDWARE"),
        ("Art Supply Co", "OFFICE SUPPLY DEPOT"),
        // A short shop name is no lead of a longer name of his, either.
        ("Dana Point Fuel Co", "DANA 12"),
        // Not told from a place by anything in the text: left out.
        ("Orla", "ORLA 0042 SPRINGFIELD MO"),
    ] {
        assert_eq!(by_word(name, text), [], "{name} / {text}");
    }
    for (name, text) in [
        ("Spectra", "SPECTRA 800-555-0100 MO"),
        ("City Water/Refuse", "CITY WATER-REFUSE xx11 ACH"),
        ("Crispfilms, LLC", "PAYAPP *CRISPFILMS"),
        ("Marten Bay Oil", "FSP*MARTEN BAY OIL HAZEL MO"),
        ("The Print Shop", "PRINT SHOP EXPRESS"),
        ("Garcia", "GARCIA TACOS 12"),
    ] {
        assert_eq!(by_word(name, text), [(How::Word, 5)], "{name} / {text}");
    }
    // Two shops that hold his words: none.
    let two = [pay_of(1, date(2023, 1, 1), 9, "DATA ARCHIVE LTD", 5), pay_of(2, date(2023, 1, 2), 9, "DATA ARCHIVE WEST", 6)];
    assert_eq!(labels_of(&[R::new(1, "Data Archive", 1340)], &two), []);
}

// ---- after the second review

#[test]
fn only_a_pick_that_is_kept_excuses_a_nearer_payment() {
    let cents = 1961;
    let a = || R::new(1, "Corner Cafe", cents).day(2024, 2, 27);
    let b = || R::new(2, "CRNR CF 88", cents).day(2024, 2, 22);
    let charges = || {
        vec![
            pay_of(1, date(2024, 3, 3), cents, "CORNER CAFE 12", 1),
            pay_of(2, date(2024, 2, 27), cents, "CRNR CF 88", 2),
            pay_of(3, date(2024, 2, 22), cents, "OTHER PLACE", 3),
        ]
    };
    // B picks the payment of Feb 27 and is refused, for Feb 22 lies nearer to it; then Feb 27 is nobody's.
    assert_eq!(joined_either_way(&[a(), b()], charges(), &no_cards()), [OPEN, OPEN]);
    assert_eq!(joined_either_way(&[a()], charges(), &no_cards()), [OPEN]);
}

/// Each row's nearer payment is another row's pick, which is refused for the next one's: the refusals
/// run down the chain, longer than the rounds allowed. What is not settled is Open, never a guess.
#[test]
fn a_chain_of_refusals_longer_than_the_rounds_ends_open() {
    let n = 40usize;
    // Days before 31 December 2024, in October to December.
    let day = |back: i64| {
        let (mut month, mut left) = (12u8, 31 - back);
        for length in [30i64, 31] {
            if left < 1 {
                left += length;
                month -= 1;
            }
        }
        date(2024, month, left as u8)
    };
    let name = |i: usize| format!("SHOP {}", char::from(b'A' + (i / 26) as u8).to_string() + &char::from(b'A' + (i % 26) as u8).to_string());
    let of: Vec<R> = (0..n)
        .map(|i| {
            let d = day(2 * i as i64 + 10);
            R::new(i as u32 + 1, &name(i), 500).day(d.year, d.month, d.day)
        })
        .collect();
    let mut charges: Vec<Payment> = (0..n).map(|i| pay_of(i + 1, day(2 * i as i64 + 10 - 3), 500, &name(i), i as u32)).collect();
    // A free payment of nobody's, nearer to the last row than its own.
    charges.push(pay_of(n + 1, day(2 * (n as i64 - 1) + 10), 500, "NOBODYS", 99));
    let (out, steps) = join_counted(&rows(&of), &charges, &no_cards());
    assert!(out.iter().all(|j| *j == OPEN), "{out:?}");
    assert!(steps < 200 * (n + charges.len()), "{steps}");
    let back: Vec<Joined> = {
        let (mut o, mut c) = (of.clone(), charges);
        o.reverse();
        c.reverse();
        let mut r = join(&rows(&o), &c, &no_cards());
        r.reverse();
        r
    };
    assert_eq!(back, out);
}

#[test]
fn the_nearer_payment_is_seen_across_the_new_year() {
    let short = |n, d| pay_of(n, d, 1961, "CRNR CF 88", 1);
    let named = |n, d| pay_of(n, d, 1961, "CORNER CAFE 12", 2);
    let none = no_cards();
    let end = R::new(1, "Corner Cafe", 1961).day(2024, 12, 30);
    assert_eq!(joined_either_way(std::slice::from_ref(&end), vec![short(1, date(2025, 1, 1)), named(2, date(2024, 12, 26))], &none), [OPEN]);
    assert_eq!(joined_either_way(&[end], vec![short(1, date(2024, 12, 31)), named(2, date(2024, 12, 26))], &none), [OPEN]);
    let start = R::new(1, "Corner Cafe", 1961).day(2024, 1, 2);
    assert_eq!(joined_either_way(&[start], vec![short(1, date(2023, 12, 31)), named(2, date(2024, 1, 6))], &none), [OPEN]);
}

#[test]
fn a_payment_that_is_seen_only_can_be_nearer_never_joined() {
    let row = || R::new(1, "Corner Cafe", 1961).day(2024, 2, 27);
    let seen = |n, d, text: &str| Payment { may_be: false, ..pay_of(n, d, 1961, text, 1) };
    let named = |n, d| pay_of(n, d, 1961, "CORNER CAFE 12", 2);
    let none = no_cards();
    // Held, pending or paired: nearer than the payment that agrees, so the row is Open.
    assert_eq!(joined_either_way(&[row()], vec![seen(1, date(2024, 2, 27), "CRNR CF 88"), named(2, date(2024, 3, 3))], &none), [OPEN]);
    // Never the one joined, though its name agrees.
    assert_eq!(joined_either_way(&[row()], vec![seen(1, date(2024, 2, 27), "CORNER CAFE 12")], &none), [Joined::Unmatched]);
    // Nobody excuses it: it is no row's.
    let other = R::new(2, "CRNR CF 88", 1961).day(2024, 2, 27);
    assert_eq!(joined_either_way(&[row(), other], vec![seen(1, date(2024, 2, 27), "CRNR CF 88"), named(2, date(2024, 3, 3))], &none), [OPEN, Joined::Unmatched]);
    // And a seen-only payment of the day and amount spoils the proof of a name: not the only payment.
    let mut of = proving("Corner Cafe");
    of.push(R::new(4, "Corner Cafe", 444));
    let mut paid = short_payments(7);
    paid.push(seen(20, date(2024, 2, 27), "ELSEWHERE"));
    assert_eq!(joined_either_way(&of, paid, &none)[3], Joined::Unmatched);
    // Nor is a payment seen only the one that proves it.
    let mut of = proving("Corner Cafe");
    of.push(R::new(4, "Corner Cafe", 444));
    let mut paid = short_payments(7);
    paid.iter_mut().take(3).for_each(|p| p.may_be = false);
    assert_eq!(joined_either_way(&of, paid, &none), vec![Joined::Unmatched; 4]);
}

#[test]
fn a_name_is_proved_by_a_share_of_its_rows_that_could_be_any_payment() {
    let none = no_cards();
    let day = |m, d| date(2024, m, d);
    // Three rows the cash machine has, and five more that each have two payments of their day and
    // amount: they could be anything. Three of eight is not enough.
    let mut of = proving("Parking");
    let mut paid = short_payments(7);
    for k in 0..5u32 {
        let (m, d, c) = (6 + k as u8, 3, 3_000 + i64::from(k));
        of.push(R::new(10 + k, "Parking", c).day(2024, m, d));
        paid.push(pay_of(30 + 2 * k as usize, day(m, d), c, "WALLET A", 8));
        paid.push(pay_of(31 + 2 * k as usize, day(m, d), c, "WALLET B", 9));
    }
    of.push(R::new(40, "Parking", 444));
    assert_eq!(joined_either_way(&of, paid, &none)[8], Joined::Unmatched);
    // Rows whose payments are on no paper count neither way: a statement that is missing proves
    // nothing against a right name.
    let mut of = proving("Corner Cafe");
    of.extend((0..10u32).map(|k| R::new(10 + k, "Corner Cafe", 9_000 + i64::from(k)).day(2024, 9, 1 + k as u8)));
    of.push(R::new(40, "Corner Cafe", 444));
    assert_eq!(joined_either_way(&of, short_payments(7), &none)[13], to(&[4]));
}

#[test]
fn the_proof_looks_at_the_card_the_row_names() {
    let known = Known { endings: vec![("2020".into(), account(2))] };
    // The same day and amount once on each of two accounts.
    let both = || {
        // The shop's own payments are on the card he names; the same day and amount stand once more
        // on another account, of another merchant.
        let mut paid = short_payments(7);
        paid.iter_mut().for_each(|p| p.account = account(2));
        for (n, p) in short_payments(8).into_iter().enumerate().take(3) {
            paid.push(Payment { id: tx(50 + n), account: account(1), ..p });
        }
        paid
    };
    let mut named: Vec<R> = proving("Corner Cafe").into_iter().map(|r| r.card("2020")).collect();
    named.push(R::new(4, "Corner Cafe", 444));
    // Naming the card: each is the only payment it may mean. Not naming it: there are two.
    assert_eq!(joined_either_way(&named, both(), &known)[3], to(&[4]));
    let mut bare = proving("Corner Cafe");
    bare.push(R::new(4, "Corner Cafe", 444));
    assert_eq!(joined_either_way(&bare, both(), &known)[3], Joined::Unmatched);
}

#[test]
fn a_payment_taken_by_day_is_not_a_nearer_payment_by_year() {
    let none = no_cards();
    // A dated row takes the payment of Feb 27; the row of 2023 whose day read in 2024 is Feb 27 is then
    // not passed by it.
    let dated = R::new(1, "CRNR CF 88", 1961).day(2024, 2, 27);
    let old = R::new(2, "Corner Cafe", 1961).day(2023, 2, 27);
    let paid = vec![pay_of(1, date(2024, 2, 27), 1961, "CRNR CF 88", 1), pay_of(2, date(2024, 8, 9), 1961, "CORNER CAFE 12", 2)];
    assert_eq!(joined_either_way(&[dated, old], paid, &none), [to(&[1]), to(&[2])]);
}

#[test]
fn a_copied_row_does_not_unprove_a_name() {
    let mut of: Vec<R> = proving("Corner Cafe").into_iter().map(|r| r.book(1, 2024)).collect();
    // The same rows again, unchanged, in the workbook of the year after.
    of.extend(proving("Corner Cafe").into_iter().map(|r| R { id: RowId { document: document(2), ..r.id.clone() }, year: 2025, ..r }));
    let out = joined(&of, &short_payments(7));
    assert_eq!(&out[..3], [to(&[1]), to(&[2]), to(&[3])]);
}

/// Small worlds with a truth about what may not happen: no row dated in its year is joined past a
/// free payment of its amount that lies nearer (and that it may be), no seen-only payment is joined,
/// no payment is joined twice, and the order of the input decides nothing.
#[test]
fn no_row_is_joined_past_a_free_nearer_payment_in_any_small_world() {
    let mut mix = Mix(77);
    let names = ["Corner Cafe", "CRNR CF 88", "Elm Forge", "ELM FORGE 4", "Pottery Shed"];
    let texts = ["CORNER CAFE 12", "CRNR CF 88", "ELM FORGE", "OTHER PLACE", "POTTERY SHED 3", "CASH"];
    for world in 0..1_500 {
        let amount = |mix: &mut Mix| 500 + 100 * mix.below(2) as i64;
        let of: Vec<R> = (0..1 + mix.below(5))
            .map(|n| {
                let row = R::new(n as u32 + 1, names[mix.below(names.len())], amount(&mut mix));
                match mix.below(4) {
                    0 => row,
                    1 => row.day(2023, 1 + mix.below(12) as u8, 1 + mix.below(28) as u8),
                    _ => row.day(2024, 1 + mix.below(12) as u8, 1 + mix.below(28) as u8),
                }
            })
            .collect();
        let charges: Vec<Payment> = (0..1 + mix.below(7))
            .map(|n| {
                let day = date(2024 - i32::from(mix.below(8) == 0), 1 + mix.below(12) as u8, 1 + mix.below(28) as u8);
                let mut p = pay_of(n + 1, day, amount(&mut mix), texts[mix.below(texts.len())], mix.below(3) as u32);
                p.account = account(1 + mix.below(2));
                p.may_be = mix.below(6) != 0;
                p
            })
            .collect();
        let known = Known { endings: vec![] };
        let out = join(&rows(&of), &charges, &known);
        let mut back_rows = of.clone();
        let mut back_charges: Vec<Payment> = charges.iter().map(|p| Payment { texts: p.texts.clone(), ..pay_of(0, p.day, p.amount.cents(), "", p.merchant) }).collect();
        for (b, p) in back_charges.iter_mut().zip(&charges) {
            (b.id, b.account, b.may_be) = (p.id.clone(), p.account.clone(), p.may_be);
        }
        back_rows.reverse();
        back_charges.reverse();
        let mut back = join(&rows(&back_rows), &back_charges, &known);
        back.reverse();
        assert_eq!(out, back, "world {world}");
        let taken: Vec<&TransactionId> = out.iter().filter_map(|j| if let Joined::To(t) = j { Some(t) } else { None }).flatten().collect();
        let distinct: BTreeSet<&&TransactionId> = taken.iter().collect();
        assert_eq!(distinct.len(), taken.len(), "world {world}: a payment joined twice");
        for (r, j) in of.iter().zip(&out) {
            let Joined::To(ids) = j else { continue };
            for id in ids {
                let c = charges.iter().find(|c| c.id == *id).unwrap();
                assert!(c.may_be, "world {world}: a seen-only payment joined");
                let Some(day) = r.row.day.filter(|d| d.year == r.year) else { continue };
                let apart = |p: &Payment| (p.day.number() - day.number()).abs();
                for p in charges.iter().filter(|p| p.id != c.id && p.amount == c.amount && apart(p) < apart(c)) {
                    assert!(taken.contains(&&p.id), "world {world}: row joined past a free nearer payment");
                }
            }
        }
    }
}

/// The most the plan allows: 50,000 rows and 100,000 payments. The new rules look at a few payments
/// for each row, never at all of them.
#[test]
fn the_new_rules_keep_the_steps_linear() {
    let letters = |mut k: usize| -> String {
        (0..6).map(|_| { let c = char::from(b'A' + (k % 26) as u8); k /= 26; c }).collect()
    };
    let shops = 10_000usize;
    let charges: Vec<Payment> = (0..100_000)
        .map(|n| {
            let (shop, day) = (n % shops, 1 + (n / 7) % 28);
            let text = format!("MART {} {}", letters(shop), letters(shop + 17));
            pay_of(n, date(2024, 1 + (n % 12) as u8, day as u8), 500 + (n % 7) as i64, &text, shop as u32)
        })
        .collect();
    let of: Vec<R> = (0..50_000)
        .map(|n| {
            let c = &charges[(n * 2) % charges.len()];
            let name = format!("MART {} {}", letters(c.merchant as usize), letters(c.merchant as usize + 17));
            let row = R::new(n as u32 + 1, &name, c.amount.cents());
            match n % 3 {
                0 => row,
                _ => row.day(c.day.year, c.day.month, c.day.day),
            }
        })
        .collect();
    let (out, steps) = join_counted(&rows(&of), &charges, &no_cards());
    assert!(out.iter().filter(|j| matches!(j, Joined::To(_))).count() > 1_000, "the rules did work");
    println!("{steps} steps for {} rows and {} payments", of.len(), charges.len());
    assert!(steps < 100 * (of.len() + charges.len()), "{steps} steps for {} rows and {} payments", of.len(), charges.len());
}

#[test]
fn labels_of_a_shop_and_the_list_of_shops() {
    let far = |n: usize, text: &str| pay(n, date(2020, 1, 1), 1, text);
    let charges = [pay(1, date(2024, 3, 10), 1340, "CORNER CAFE"), far(2, "ELM FORGE")];
    let of = [
        R::new(1, "Elm Forge", 100),
        R::new(2, "Corner Cafe", 1340).day(2024, 3, 10),
        R::new(3, "CORNER CAFE", 20),
        R::new(4, "Corner Cafe", 30).heading("Repairs").book(2, 2023),
    ];
    let (out, labels) = learn(&rows(&of), &charges, &no_cards(), &headings());
    let cafe = charges[0].merchant;
    let past = labels.of(cafe, &|_| false);
    assert_eq!(past.len(), 3);
    let repairs = past.iter().filter(|p| p.side == Side::Business(category(2))).collect::<Vec<_>>();
    assert!(repairs.len() == 1 && repairs[0].year == 2023 && repairs[0].text == "Corner Cafe");
    // A charge he filed himself is left out: one purchase would count twice.
    let past = labels.of(cafe, &|t| *t == tx(1));
    assert_eq!(past.len(), 2);
    assert!(labels.of(12, &|_| false).is_empty());
    // Most rows first; the name most rows have.
    let shops = labels.shops();
    assert_eq!(shops.len(), 2);
    assert!(shops[0].merchant == cafe && shops[0].name == "Corner Cafe");
    assert_eq!(shops[0].business, [(category(1), 2), (category(2), 1)]);
    assert_eq!(shops[0].years, [2023, 2024]);
    assert!(shops[1].name == "Elm Forge" && shops[1].business == [(category(1), 1)]);
    // Nothing of a cell shows.
    let shown = format!("{labels:?} {:?} {:?} {:?}", labels.all(), shops, out);
    for word in ["Corner", "CORNER", "Elm", "1340"] {
        assert!(!shown.contains(word), "{word}");
    }
}

#[test]
fn headings_are_compared_plainly() {
    assert_eq!(compared("  Café & Meals: "), "CAFEANDMEALS");
    assert_eq!(compared("cafe and meals"), "CAFEANDMEALS");
    assert_eq!(compared("Van-Fuel"), compared("van fuel"));
}

// ---- speed

/// Four years: 12,000 charges at 600 shops, each text with a store number and a day of its own, and
/// 6,000 rows, in bank text and in his own words, once and several times, with and without a day.
#[test]
#[ignore = "a timing: run in release"]
fn join_and_labels_within_budget() {
    let mut mix = Mix(9);
    let word = |mix: &mut Mix| (0..7).map(|_| char::from(b'A' + mix.below(26) as u8)).collect::<String>();
    let shops: Vec<String> = (0..600)
        .map(|n| {
            let lead = ["", "", "SQ *", "TST* "][n % 4];
            format!("{lead}{} {}", word(&mut mix), word(&mut mix))
        })
        .collect();
    let charges: Vec<Payment> = (0..12_000)
        .map(|n| {
            let shop = mix.below(shops.len());
            let day = date(2021 + (n % 4) as i32, 1 + mix.below(12) as u8, 1 + mix.below(28) as u8);
            let cents = if mix.below(2) == 0 { [2_500, 4_000, 5_000, 10_000][mix.below(4)] } else { 100 + mix.below(30_000) as i64 };
            let mut p = pay(n, day, cents, &format!("{} #{n:05} {:02}/{:02}", shops[shop], day.month, day.day));
            p.merchant = shop as u32;
            p
        })
        .collect();
    let of: Vec<R> = (0..6_000)
        .map(|n| {
            let c = &charges[mix.below(charges.len())];
            let shop = &shops[c.merchant as usize];
            let own = shop.rsplit(' ').next().unwrap().to_lowercase();
            let name = if n % 2 == 0 { shop.clone() } else { format!("{own} things") };
            let year = c.day.year;
            let row = R::new(n + 1, &name, c.amount.cents()).book((year - 2020) as u8, year);
            match n % 10 {
                0 => row,
                1 => row.times(3),
                _ => row.day(year, c.day.month, c.day.day),
            }
        })
        .collect();
    let of_rows = rows(&of);
    let heading = BTreeMap::from([(compared("Supplies"), category(1))]);
    let mut taken: Vec<Duration> = (0..100)
        .map(|_| {
            let start = Instant::now();
            let (out, labels) = learn(&of_rows, &charges, &no_cards(), &heading);
            let took = start.elapsed();
            assert!(out.iter().filter(|j| matches!(j, Joined::To(_))).count() > 2_000);
            assert!(labels.all().len() > 3_000);
            took
        })
        .collect();
    taken.sort_unstable();
    println!("join and labels: least {:?}, median {:?}, 95th {:?}", taken[0], taken[50], taken[94]);
    assert!(taken[94] < Duration::from_millis(30), "{:?}", taken[94]);
}



