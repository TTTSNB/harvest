//! One invented household over a whole tax year, as the files its owner would drop into the inbox: a card
//! with twelve statements, a bank list, a payment app's list, one past workbook, one photo and one download that
//! stopped halfway.
//!
//! The same call (a seed and a year) gives the same bytes. Every shop, person, place and amount is made up;
//! the layouts are those the reader already knows (`committed()` holds their first writing). The names the
//! guide shows (Fieldway Market, Cottage Linens, River Hardware, Prairie Gas) stay.
use super::{
    civil, days, period_start, statement_of,
    table::{list_of, Listed, TableShape},
    workbook::{self, BookPlan, BookTrait},
    Charge, SplitMix,
};

pub type Day = (i32, u8, u8);

/// The last four digits the card prints, and the account of the bank list (never printed on it).
pub const CARD_ENDING: u16 = 8820;
pub const CHECKING_ENDING: &str = "4417";

/// Where the money of a payment came from, which is the list that shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Card,
    Bank,
    App,
}

/// One payment, as the household made it. Money that leaves is positive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Payment {
    pub day: Day,
    pub cents: i64,
    pub shop: &'static str,
    pub via: Via,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Family {
    /// File name and bytes, in the order of the inbox.
    pub files: Vec<(String, Vec<u8>)>,
    /// Every payment and every deposit that a list holds, once each, in day order.
    pub payments: Vec<Payment>,
    /// The payment that is on two lists: June's top-up of the app, which the bank list and the app's list both print. The program
    /// pairs it, and the others like it, and asks him once whether the money is moved between his accounts.
    pub twice: Payment,
    /// The payment that wants a split between the business and the house: the only one of its shop.
    pub split: Payment,
    pub year: i32,
    /// For each file that holds lines: its name and the (day, cents) of every line it prints, as the
    /// generator drew them and not as any reader found them.
    pub lines: Vec<(String, Vec<(Day, i64)>)>,
}

impl Family {
    pub fn shops(&self) -> usize {
        let mut names: Vec<&str> = self.payments.iter().map(|p| p.shop).collect();
        names.sort_unstable();
        names.dedup();
        names.len()
    }
}

enum When {
    /// Every month, from this day of the month, a few days late at times.
    Monthly(u8),
    /// On days drawn by the seed.
    Times(usize),
    /// On these days: (month, day, cents).
    On(&'static [(u8, u8, i64)]),
}

/// (shop as the statement prints it, from where, when, least and most cents of one payment)
type Shop = (&'static str, Via, When, i64, i64);

fn shops() -> Vec<Shop> {
    use Via::{App, Bank, Card};
    use When::{Monthly, On, Times};
    vec![
        ("FIELDWAY MARKET", Card, On(&[(12, 5, 9_137), (10, 14, 5_802), (8, 9, 12_046)]), 0, 0),
        ("COTTAGE LINENS", Card, On(&[(11, 18, 8_620), (7, 2, 11_275), (3, 11, 6_410), (5, 20, 9_340), (9, 8, 7_855)]), 0, 0),
        ("RIVER HARDWARE", Card, On(&[(9, 3, 18_840), (4, 27, 6_190), (2, 12, 4_725), (6, 21, 23_310), (10, 30, 3_480)]), 0, 0),
        ("PRAIRIE GAS", Card, Monthly(4), 10_500, 13_500),
        ("SIGNPOST ADS", Card, On(&[(12, 12, 4_417), (6, 12, 4_417)]), 0, 0),
        ("CITY PARKING", Card, On(&[(12, 5, 896), (3, 22, 1_200), (7, 15, 650), (10, 9, 1_075)]), 0, 0),
        ("HOLLOWAY HOME SUPPLY", Card, Times(9), 1_800, 14_000),
        ("BIRCH LANE BAKERY", Card, Times(8), 1_400, 5_200),
        ("SUNNYBROOK PAINT", Card, Times(3), 4_500, 16_500),
        ("MEADOWVIEW GARDEN CENTER", Card, Times(5), 2_200, 9_800),
        ("TIDEWATER PLUMBING SUPPLY", Card, Times(4), 1_900, 12_400),
        ("BRIGHT PINE CLEANING SUPPLY", Card, Monthly(9), 2_400, 4_900),
        ("CORNERSTONE PRINT SHOP", Card, Times(2), 1_200, 3_900),
        ("WILLOW AND WREN COFFEE", Card, Times(10), 450, 1_850),
        ("OAKMONT PHARMACY", Card, Times(5), 700, 3_600),
        ("STONEBRIDGE BOOKS", Card, Times(2), 1_300, 4_200),
        ("GREENFIELD POWER AND LIGHT", Bank, Monthly(12), 9_000, 21_000),
        ("CLEARWATER WATER DEPT", Bank, Times(4), 5_500, 8_900),
        ("KESTREL INTERNET", Bank, Monthly(15), 7_999, 7_999),
        ("PEARL HOME INSURANCE", Bank, On(&[(2, 3, 61_200), (8, 3, 61_200)]), 0, 0),
        ("COUNTY PROPERTY TAX", Bank, On(&[(4, 10, 148_000), (11, 10, 148_000)]), 0, 0),
        ("EASTSIDE ELECTRIC", Bank, On(&[(5, 8, 34_500), (10, 19, 18_250)]), 0, 0),
        ("STAYWELL BOOKINGS", Bank, Times(24), -92_000, -18_000),
        ("LAKESIDE GUEST RENTAL", Bank, Times(4), -165_000, -88_000),
        ("DUNMORE CLEANING", App, Monthly(6), 8_500, 14_000),
        ("TOMAS RIDLEY", App, Times(4), 12_000, 36_000),
        ("EVERGREEN LAWN CO", App, Times(6), 4_500, 7_500),
        ("MARTA QUILL LINEN SERVICE", App, Times(4), 6_000, 9_500),
        ("PIERCE ROOFING", App, On(&[(10, 22, 74_500)]), 0, 0),
    ]
}

const PAY_APP: &str = "PAYAPP TRANSFER";
const CARD_PAYMENT: &str = "LAKEVIEW CARD PAYMENT";
const BANK_TO_APP: &str = "PAYAPP TOP UP";

fn amount(rng: &mut SplitMix, least: i64, most: i64) -> i64 {
    let (low, high) = (least.min(most), least.max(most));
    low + rng.below((high - low) as u64 + 1) as i64
}

/// The payments of the shops, by the seed, each on a day of the year and none in the first three days
/// or the last three, so that a list always opens before and ends after them.
fn payments(seed: u64, year: i32) -> Vec<Payment> {
    let mut rng = SplitMix(seed ^ 0xFA11);
    let mut out = Vec::new();
    for (shop, via, when, least, most) in shops() {
        let mut put = |day: Day, cents: i64| out.push(Payment { day, cents, shop, via });
        match when {
            When::Monthly(from) => {
                for month in 1..=12 {
                    let day = from + rng.below(3) as u8;
                    put((year, month, day), amount(&mut rng, least, most));
                }
            }
            When::Times(n) => {
                for _ in 0..n {
                    let day = civil(days((year, 1, 4)) + rng.below(358) as i64);
                    put(day, amount(&mut rng, least, most));
                }
            }
            When::On(list) => {
                for &(month, day, cents) in list {
                    put((year, month, day), cents);
                }
            }
        }
    }
    // The two lists end on the last day of the year, as a list downloaded for the year does: the program asks for a paper through
    // 31 December, and a list that stops at its last row would leave December open.
    for p in out.iter_mut().filter(|p| p.day.1 == 12 && ["KESTREL INTERNET", "DUNMORE CLEANING"].contains(&p.shop)) {
        p.day = (year, 12, 31);
    }
    out.sort_by_key(|p| (p.day, p.shop));
    out
}

/// The twelve statements: each period is 31 days long and begins where the one before ended, from
/// 1 January, so that no day is on two of them. The last closes in the next January.
fn closings(year: i32) -> Vec<Day> {
    (0..12).map(|n| civil(days((year, 1, 31)) + 31 * n)).collect()
}

const MONTHS: [&str; 12] =
    ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];

/// The tax year as one household lives it: files to drop into the inbox.
///
/// # Panics
/// Never for a year between 1990 and 2100.
pub fn family(seed: u64, year: i32) -> Family {
    let mut all = payments(seed, year);
    // The one that wants a split: a roof over the rental and the house in one bill.
    let split = all.iter().find(|p| p.shop == "PIERCE ROOFING").cloned().expect("the roofer is paid once");
    all.sort_by_key(|p| (p.day, p.shop));

    // The card: its purchases by window, and the payment of what the last statement closed with.
    let mut files = Vec::new();
    let mut lines = Vec::new();
    let mut owed = 0;
    let mut before = None;
    for (n, closing) in closings(year).into_iter().enumerate() {
        let first = period_start(closing);
        let inside = |day: Day| first <= day && day <= closing;
        let mut charges: Vec<Charge> = all
            .iter()
            .filter(|p| p.via == Via::Card && inside(p.day))
            .map(|p| Charge { day: p.day, text: p.shop.to_owned(), cents: p.cents })
            .collect();
        if let Some(day) = before {
            let paid = civil(days(day) + 8);
            charges.push(Charge { day: paid, text: "ONLINE PAYMENT THANK YOU".to_owned(), cents: -owed });
        }
        charges.sort_by_key(|c| c.day);
        let opening = owed;
        let made = statement_of(seed * 100 + n as u64, closing, CARD_ENDING, opening, &charges);
        owed = opening + charges.iter().map(|c| c.cents).sum::<i64>();
        before = Some(closing);
        let name = format!("card {}.pdf", MONTHS[usize::from(first.1 - 1)]);
        lines.push((name.clone(), made.truth.lines.iter().filter_map(|l| Some((l.made.as_ref()?.value, l.cents.value))).collect()));
        files.push((name, made.pdf));
    }

    // The bank list: what the bank paid and received, the payments to the card and the top-ups of the app.
    let mut bank: Vec<Listed> = all
        .iter()
        .filter(|p| p.via == Via::Bank)
        .map(|p| Listed { day: p.day, cents: p.cents, name: p.shop.to_owned(), transfer: false })
        .collect();
    let mut app: Vec<Listed> = Vec::new();
    let mut twice = None;
    // The app is topped up from the bank on the 3rd of each month by what it will pay that month.
    for month in 1..=12u8 {
        let paid: i64 = all
            .iter()
            .filter(|p| p.via == Via::App && p.day.1 == month)
            .map(|p| p.cents)
            .sum();
        let day = (year, month, 3);
        bank.push(Listed { day, cents: paid + 2_000, name: BANK_TO_APP.to_owned(), transfer: false });
        if month == 6 {
            twice = Some(Payment { day, cents: paid + 2_000, shop: BANK_TO_APP, via: Via::Bank });
        }
        app.push(Listed { day, cents: -(paid + 2_000), name: PAY_APP.to_owned(), transfer: true });
    }
    for (n, closing) in closings(year).into_iter().take(11).enumerate() {
        let day = civil(days(closing) + 8);
        let paid = statement_charges_total(&all, year, n);
        bank.push(Listed { day, cents: paid, name: CARD_PAYMENT.to_owned(), transfer: false });
    }
    app.extend(all.iter().filter(|p| p.via == Via::App).map(|p| Listed {
        day: p.day,
        cents: p.cents,
        name: p.shop.to_owned(),
        transfer: false,
    }));
    for list in [&mut bank, &mut app] {
        list.sort_by_key(|r| (r.day, !r.transfer));
    }
    for (name, shape, rows) in [
        (format!("checking {year}.csv"), TableShape::BankList, &bank),
        (format!("payapp {year}.csv"), TableShape::AppRunning(10), &app),
    ] {
        let made = list_of(shape, seed, rows);
        lines.push((name.clone(), made.truth.lines.iter().map(|l| (l.made, l.cents)).collect()));
        files.push((name, made.csv));
    }

    // A download that stopped halfway: the one paper that needs him.
    let whole = files.iter().find(|(name, _)| name == "card august.pdf").map(|(_, bytes)| bytes.clone()).expect("august is there");
    files.push(("card august (1).pdf".to_owned(), whole[..100].to_vec()));

    // One past workbook, which teaches where the shops were filed, and one photograph.
    let made = BookPlan::seeded(seed.wrapping_add(21), year - 1).only(&["Costs", "Once", "Overview", "Old"]);
    let book = BookPlan { traits: vec![BookTrait::SharedFormulas, BookTrait::GrandTotal, BookTrait::MergedTitles], ..made };
    files.push((format!("costs {}.xlsx", year - 1), workbook::make(&book).bytes));
    files.push(("receipt lamp.jpg".to_owned(), PHOTO.to_vec()));
    Family { files, payments: all, twice: twice.expect("June is a month"), split, year, lines }
}

/// What the card owed when the statement `n` closed: the purchases of its period, and what was left
/// over from the one before it that was not paid, which is nothing since each is paid in full.
fn statement_charges_total(all: &[Payment], year: i32, n: usize) -> i64 {
    let closing = closings(year)[n];
    let first = period_start(closing);
    all.iter().filter(|p| p.via == Via::Card && first <= p.day && p.day <= closing).map(|p| p.cents).sum()
}

/// A flat picture of a lamp, 64 by 48 pixels: a receipt that cannot be read yet.
const PHOTO: &[u8] = &[
    0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10, 0x4a, 0x46, 0x49, 0x46, 0x00, 0x01, 0x01, 0x00, 0x00, 0x48,
    0x00, 0x48, 0x00, 0x00, 0xff, 0xc0, 0x00, 0x11, 0x08, 0x00, 0x30, 0x00, 0x40, 0x03, 0x01, 0x22,
    0x00, 0x02, 0x11, 0x01, 0x03, 0x11, 0x01, 0xff, 0xc4, 0x00, 0x1f, 0x00, 0x00, 0x01, 0x05, 0x01,
    0x01, 0x01, 0x01, 0x01, 0x01, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03,
    0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b, 0xff, 0xc4, 0x00, 0xb5, 0x10, 0x00, 0x02, 0x01,
    0x03, 0x03, 0x02, 0x04, 0x03, 0x05, 0x05, 0x04, 0x04, 0x00, 0x00, 0x01, 0x7d, 0x01, 0x02, 0x03,
    0x00, 0x04, 0x11, 0x05, 0x12, 0x21, 0x31, 0x41, 0x06, 0x13, 0x51, 0x61, 0x07, 0x22, 0x71, 0x14,
    0x32, 0x81, 0x91, 0xa1, 0x08, 0x23, 0x42, 0xb1, 0xc1, 0x15, 0x52, 0xd1, 0xf0, 0x24, 0x33, 0x62,
    0x72, 0x82, 0x09, 0x0a, 0x16, 0x17, 0x18, 0x19, 0x1a, 0x25, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x34,
    0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43, 0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54,
    0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63, 0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74,
    0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93,
    0x94, 0x95, 0x96, 0x97, 0x98, 0x99, 0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa,
    0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7, 0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8,
    0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5, 0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe1, 0xe2, 0xe3, 0xe4, 0xe5,
    0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf1, 0xf2, 0xf3, 0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xff,
    0xc4, 0x00, 0x1f, 0x01, 0x00, 0x03, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x01, 0x00,
    0x00, 0x00, 0x00, 0x00, 0x00, 0x01, 0x02, 0x03, 0x04, 0x05, 0x06, 0x07, 0x08, 0x09, 0x0a, 0x0b,
    0xff, 0xc4, 0x00, 0xb5, 0x11, 0x00, 0x02, 0x01, 0x02, 0x04, 0x04, 0x03, 0x04, 0x07, 0x05, 0x04,
    0x04, 0x00, 0x01, 0x02, 0x77, 0x00, 0x01, 0x02, 0x03, 0x11, 0x04, 0x05, 0x21, 0x31, 0x06, 0x12,
    0x41, 0x51, 0x07, 0x61, 0x71, 0x13, 0x22, 0x32, 0x81, 0x08, 0x14, 0x42, 0x91, 0xa1, 0xb1, 0xc1,
    0x09, 0x23, 0x33, 0x52, 0xf0, 0x15, 0x62, 0x72, 0xd1, 0x0a, 0x16, 0x24, 0x34, 0xe1, 0x25, 0xf1,
    0x17, 0x18, 0x19, 0x1a, 0x26, 0x27, 0x28, 0x29, 0x2a, 0x35, 0x36, 0x37, 0x38, 0x39, 0x3a, 0x43,
    0x44, 0x45, 0x46, 0x47, 0x48, 0x49, 0x4a, 0x53, 0x54, 0x55, 0x56, 0x57, 0x58, 0x59, 0x5a, 0x63,
    0x64, 0x65, 0x66, 0x67, 0x68, 0x69, 0x6a, 0x73, 0x74, 0x75, 0x76, 0x77, 0x78, 0x79, 0x7a, 0x82,
    0x83, 0x84, 0x85, 0x86, 0x87, 0x88, 0x89, 0x8a, 0x92, 0x93, 0x94, 0x95, 0x96, 0x97, 0x98, 0x99,
    0x9a, 0xa2, 0xa3, 0xa4, 0xa5, 0xa6, 0xa7, 0xa8, 0xa9, 0xaa, 0xb2, 0xb3, 0xb4, 0xb5, 0xb6, 0xb7,
    0xb8, 0xb9, 0xba, 0xc2, 0xc3, 0xc4, 0xc5, 0xc6, 0xc7, 0xc8, 0xc9, 0xca, 0xd2, 0xd3, 0xd4, 0xd5,
    0xd6, 0xd7, 0xd8, 0xd9, 0xda, 0xe2, 0xe3, 0xe4, 0xe5, 0xe6, 0xe7, 0xe8, 0xe9, 0xea, 0xf2, 0xf3,
    0xf4, 0xf5, 0xf6, 0xf7, 0xf8, 0xf9, 0xfa, 0xff, 0xdb, 0x00, 0x43, 0x00, 0x09, 0x09, 0x09, 0x09,
    0x09, 0x09, 0x10, 0x09, 0x09, 0x10, 0x16, 0x10, 0x10, 0x10, 0x16, 0x1e, 0x16, 0x16, 0x16, 0x16,
    0x1e, 0x26, 0x1e, 0x1e, 0x1e, 0x1e, 0x1e, 0x26, 0x2e, 0x26, 0x26, 0x26, 0x26, 0x26, 0x26, 0x2e,
    0x2e, 0x2e, 0x2e, 0x2e, 0x2e, 0x2e, 0x2e, 0x37, 0x37, 0x37, 0x37, 0x37, 0x37, 0x40, 0x40, 0x40,
    0x40, 0x40, 0x48, 0x48, 0x48, 0x48, 0x48, 0x48, 0x48, 0x48, 0x48, 0x48, 0xff, 0xdb, 0x00, 0x43,
    0x01, 0x0b, 0x0c, 0x0c, 0x12, 0x11, 0x12, 0x1f, 0x11, 0x11, 0x1f, 0x4b, 0x33, 0x2a, 0x33, 0x4b,
    0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b,
    0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b,
    0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b, 0x4b,
    0x4b, 0xff, 0xdd, 0x00, 0x04, 0x00, 0x04, 0xff, 0xda, 0x00, 0x0c, 0x03, 0x01, 0x00, 0x02, 0x11,
    0x03, 0x11, 0x00, 0x3f, 0x00, 0xea, 0x68, 0xa5, 0xc5, 0x2d, 0x79, 0x07, 0x70, 0x94, 0x62, 0x96,
    0x96, 0x81, 0x89, 0x45, 0x2d, 0x2e, 0x28, 0x28, 0x4a, 0x29, 0x69, 0x69, 0x0c, 0xff, 0xd0, 0xeb,
    0x28, 0xa5, 0xa2, 0xbc, 0x73, 0xb0, 0x31, 0x45, 0x2e, 0x28, 0xa0, 0xa0, 0xa2, 0x96, 0x96, 0x90,
    0xc4, 0xa3, 0x14, 0xb4, 0xb8, 0xa0, 0xa3, 0xff, 0xd1, 0xeb, 0xa9, 0x68, 0xa5, 0xaf, 0x18, 0xeb,
    0x12, 0x96, 0x96, 0x8a, 0x43, 0x12, 0x96, 0x96, 0x8a, 0x06, 0x25, 0x2d, 0x2e, 0x28, 0xa4, 0x51,
    0xff, 0xd9,
];
