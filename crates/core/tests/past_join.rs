//! W2-workbooks section 5: from workbook rows to payments, and to labels. Rows are taken from the
//! generator's truth or written here; every shop, heading and amount is invented.
use harvest_core::{
    file::{
        history::Side,
        merchant::key,
        past::{compared, join, Joined, Known, Label, LabelId, Labels, Payment, Row, RowId},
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
    let keys = key(text).into_iter().collect();
    let amount = Money::from_cents(cents);
    Payment { id: tx(n), account: account(1), day, amount, texts: vec![text.into()], keys, merchant }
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
    pair.texts.push("Corner Cafe".into());
    pair.keys.extend(key("Corner Cafe"));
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
    // His own words: five letters that begin a word of the charge, read on over spaces.
    assert_eq!(one("Cornercafe march", "CORNER CAFE 12"), to(&[1]));
    assert_eq!(one("Rnercafe", "CORNER CAFE 12"), Unmatched);
    // All four of a short word; three are too few.
    assert_eq!(one("the Oaks", "OAK SIDE"), to(&[1]));
    assert_eq!(one("an Oak", "OAK SIDE"), Unmatched);
    // Accents and apostrophes.
    assert_eq!(one("Épicerie lunch", "EPICERIE NOVA"), to(&[1]));
    assert_eq!(one("Obriens", "O'BRIEN'S PUB"), to(&[1]));
    assert_eq!(one("O’Brien", "OBRIEN PUB"), to(&[1]));
    assert_eq!(one("Epicerie", "Épicerie Nova"), to(&[1]));
    assert_eq!(one("Obrien", "O’BRIEN PUB"), to(&[1]));
    // Another sign than a space or apostrophe does not join letters.
    assert_eq!(one("Cornercafe", "CORNER-CAFE"), to(&[1]));
    assert_eq!(one("Ercafe", "CORNER-CAFE"), Unmatched);

    // Bank text that shares five letters with another shop: a key of the charges, a star, or digits.
    let market = [pay(1, on, 500, "CEDAR HILL BAKERY"), pay(2, date(2023, 1, 1), 9, "CEDARBROOK MARKET")];
    let row = |name: &str| [R::new(1, name, 500).day(2024, 3, 10)];
    assert_eq!(joined(&row("CEDARBROOK MARKET"), &market), [Unmatched]);
    assert_eq!(joined(&row("SQ *CEDARWOOD"), &market), [Unmatched]);
    assert_eq!(joined(&row("CEDARWOOD 0042"), &market), [Unmatched]);
    assert_eq!(joined(&row("Cedar bread"), &market), [to(&[1])]);
    // A shop the bank writes in two ways.
    assert_eq!(one("BLUE KETTLE CAFE", "BLUE KETTLE CAFE DOWNTOWN"), to(&[1]));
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

/// "Van Wash" and "Vanwash" are one name, but not the same words.
#[test]
fn one_name_written_two_ways_keeps_the_words_of_both() {
    let of = [R::new(1, "Van Wash", 500).day(2024, 3, 10), R::new(2, "Vanwash", 700).day(2024, 3, 10)];
    let on = date(2024, 3, 10);
    let charges = [pay(1, on, 500, "WASH BAY"), pay(2, on, 700, "VANGUARD")];
    assert_eq!(joined(&of, &charges), [to(&[1]), Joined::Unmatched]);
    let charges = [pay(1, on, 500, "WASH BAY"), pay(2, on, 700, "VANWASHING")];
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

#[test]
fn any_order_gives_the_same() {
    let known = Known {
        endings: ENDINGS.iter().enumerate().filter_map(|(n, e)| Some(((*e)?.to_owned(), account(n)))).collect(),
    };
    let (mut there, mut found) = (0u32, 0u32);
    for seed in 0..500 {
        let family = workbook::years(seed, 2025);
        let texts: Vec<&str> = family.papers.rows.iter().map(|r| r.text.as_str()).collect::<BTreeSet<_>>().into_iter().collect();
        // A side of a load or of a card payment is not asked what it was for.
        let mut charges: Vec<Payment> = family
            .papers
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| !matches!(r.speaks, Some(Speaks::Load | Speaks::Card)))
            .map(|(n, r)| Payment {
                id: tx(n),
                account: account(r.account),
                day: date(r.day.0, r.day.1, r.day.2),
                amount: Money::from_cents(r.cents),
                texts: vec![r.text.clone()],
                keys: key(&r.text).into_iter().collect(),
                merchant: texts.binary_search(&r.text.as_str()).unwrap() as u32,
            })
            .collect();
        let mut of = Vec::new();
        let mut truth = BTreeMap::new();
        for (book, (year, made)) in family.books.iter().enumerate() {
            for t in made.sheets.iter().flat_map(|s| &s.rows) {
                let id = RowId { document: document(book as u8), sheet: t.at.page, row: t.at.top, column: t.at.left };
                let paid = &family.joins.iter().find(|j| j.book == book && j.at == t.at).unwrap().paid;
                truth.insert(id.clone(), paid.iter().map(|&n| tx(n)).collect::<Vec<_>>());
                of.push(R { id, year: *year, row: row_of(t) });
            }
        }
        let by_id = |of: &[R], out: Vec<Joined>| -> BTreeMap<RowId, Joined> { of.iter().map(|r| r.id.clone()).zip(out).collect() };
        let first = by_id(&of, join(&rows(&of), &charges, &known));
        let mut mix = Mix(seed);
        mix.shuffle(&mut of);
        mix.shuffle(&mut charges);
        assert_eq!(by_id(&of, join(&rows(&of), &charges, &known)), first, "seed {seed}");
        for (id, paid) in &truth {
            if let Joined::To(ids) = &first[id] {
                assert_eq!(ids, paid, "seed {seed}: a join the truth does not have, line {}", id.row);
                found += 1;
            }
            there += u32::from(!paid.is_empty());
        }
    }
    println!("{found} of {there} joins found");
    assert!(there > 20_000);
    assert!(found * 100 >= there * 90, "{found} of {there}");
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
    let out = joined(&of, &charges);
    for (n, got) in out[40..].iter().enumerate() {
        let want = if n == 17 { to(&[100]) } else { Joined::Carried };
        assert_eq!(*got, want, "row {n}");
    }
    assert!(out[..40].iter().all(|j| *j == Joined::Unmatched));
    let labels = Labels::new(&rows(&of), &out, &charges, &headings());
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
    let out = joined(of, charges);
    Labels::new(&rows(of), &out, charges, &headings()).all().to_vec()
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
    // An alike key does not; own words without a merchant do not; a key of two merchants does not.
    assert_eq!(labels_of(&[row()], &[far("CORNER CAFE DOWNTOWN")]), []);
    assert_eq!(labels_of(&[R::new(1, "cafe on the corner", 1340)], &[far("CORNER CAFE")]), []);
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
    let out = joined(&of, &charges);
    let labels = Labels::new(&rows(&of), &out, &charges, &headings());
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
            let out = join(&of_rows, &charges, &no_cards());
            let labels = Labels::new(&of_rows, &out, &charges, &heading);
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
