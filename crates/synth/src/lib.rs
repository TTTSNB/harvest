//! Invented card statements with their truth. Deterministic: the same [`Plan`] gives the same bytes on
//! every system. Never depends on the reader, so its totals are an independent check.
//!
//! Every merchant, account ending, amount and position here is invented. Label wording and which totals
//! exist are typed by hand to match the reader's lists.
mod pdf;
pub mod family;
pub mod household;
pub mod table;
pub mod workbook;

use pdf::{area_at, width, width_at, Font, Frame, Item, Text, PAGE_H, PAGE_W, SIZE};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    TwoDateCard,
    OneDateCard,
    CardYearReport,
}

/// What a label prints. `Total` is the purchases total on a card and the one total on the report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Printed {
    PreviousBalance,
    NewBalance,
    Closing,
    Account,
    Total,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hiding {
    Invisible,
    ClipOnly,
    OutsidePage,
    UnderImage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trait {
    YearTurn,
    LeapDay,
    Wrapped,
    WrapAcrossPages,
    FeeNoReference,
    UndatedFee,
    Interest,
    Credits,
    ReturnedPayment,
    RepeatedCharge,
    NoActivity,
    CreditBalance,
    MerchantCode,
    CardHeading,
    SplitRuns,
    Overprint,
    SideText,
    Rotated(u16),
    CropBox,
    OutOfOrderText,
    HangingMinus,
    MinusSign,
    SpacedDollar,
    LineEndHyphen,
    HiddenCopy,
    BackgroundImage,
    /// Two more cards on a two-date card, each with its own total.
    SeveralCards,
    NoPayment,
    SeveralPayments,
    /// A negative account line that says nothing of a payment.
    AccountAdjustment,
    /// The merchant code of a line is the first row under the next page's header. Implies `MerchantCode`.
    CodeAcrossPages,
    /// Words set apart by position alone, with no space characters.
    Tight,
    /// Letters of short words set a little apart.
    Tracked,
    OrderNumber,
    ExchangeRate,
    /// The `&` printed before a one-date description.
    Mark,
    /// A table of purchases paid with points at the foot of each activity page.
    Points,
    /// A last page of notes without digits, under an image.
    NotesPage,
    /// Report lines made or posted across a year end.
    YearEnds,
    /// A points table above the purchases, with lines below it on the same page.
    PointsAbove,
    /// Each further card starts a page, its heading above the column header.
    CardAbove,
    /// One account over many statements: its four digits and the balance it opens with, so that each
    /// statement can open with what the one before closed with.
    Chained(u16, i64),
    /// The page with this number (from 0) is not in the file: what a lost scan is.
    PageDropped(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flaw {
    LineOffByCent(usize),
    LineDropped(usize),
    SectionTotalWrong,
    NewBalanceWrong,
    MinusMissing,
    KindSwapped,
    DateEarly,
    DateLate,
    BadDate,
    AmountUnreadable,
    AmountTwice,
    GuessedCharacter,
    StrayAmount,
    PageWithoutHeader,
    LabelMissing(Printed),
    LabelConflict(Printed),
    HiddenText(Hiding),
    NoText,
    Truncated,
    TwoLayouts,
    UnknownLayout,
    /// One `Total` row under a block of lines is a cent higher.
    BlockTotalWrong,
    /// A report line made before its year and posted after it.
    NeitherYear,
    /// A page whose only text, a number among it, lies under an image.
    HiddenNotes,
    /// Another number printed after the account ending.
    NumberAfterAccount,
}

#[derive(Debug, Clone)]
pub struct Plan {
    pub shape: Shape,
    pub seed: u64,
    pub closing: (i32, u8, u8),
    pub lines: usize,
    pub flaws: Vec<Flaw>,
    pub traits: Vec<Trait>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drawn<T> {
    pub value: T,
    pub text: String,
    pub page: u32,
    /// Left, top, right, bottom, in hundredths of a point on the page as shown.
    pub area: [i32; 4],
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TruthLine {
    pub kind: &'static str,
    pub made: Option<Drawn<(i32, u8, u8)>>,
    pub posted: Option<Drawn<(i32, u8, u8)>>,
    pub description: Vec<Drawn<String>>,
    pub cents: Drawn<i64>,
    pub reference: Option<Drawn<String>>,
    pub merchant_code: Option<Drawn<String>>,
    pub card: Option<Drawn<String>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Truth {
    pub lines: Vec<TruthLine>,
    pub totals: Vec<(&'static str, Drawn<i64>)>,
    pub report_total: Option<Drawn<i64>>,
    pub previous: Option<Drawn<i64>>,
    pub new: Option<Drawn<i64>>,
    pub period: [(i32, u8, u8); 2],
    pub account: Option<Drawn<String>>,
    /// The rows of the points table that look like lines.
    pub set_aside: Vec<Drawn<String>>,
}

pub struct Made {
    pub pdf: Vec<u8>,
    /// The statement before any flaw.
    pub truth: Truth,
}

/// Whether this flaw can be drawn on this shape.
pub fn fits(shape: Shape, flaw: &Flaw) -> bool {
    let report = shape == Shape::CardYearReport;
    match flaw {
        // No layout prints both a heading and a total for payments and for credits.
        Flaw::KindSwapped => false,
        Flaw::NewBalanceWrong => !report,
        Flaw::BlockTotalWrong => shape != Shape::OneDateCard,
        Flaw::NeitherYear => report,
        Flaw::NumberAfterAccount => !report,
        Flaw::LabelMissing(p) | Flaw::LabelConflict(p) => !report || *p == Printed::Total,
        _ => true,
    }
}

/// The files kept in `fixtures/synthetic/`.
pub fn committed() -> Vec<(&'static str, Plan)> {
    use Shape::{CardYearReport, OneDateCard, TwoDateCard};
    let ordinary = |shape, seed, traits: &[Trait]| {
        Plan { shape, seed, closing: (2025, 6, 20), lines: 9, flaws: vec![], traits: traits.to_vec() }
    };
    let turn = |shape, seed, lines, more: &[Trait]| {
        let mut traits =
            vec![Trait::YearTurn, Trait::Wrapped, Trait::Credits, Trait::FeeNoReference, Trait::RepeatedCharge];
        traits.extend_from_slice(more);
        Plan { shape, seed, closing: (2025, 1, 10), lines, flaws: vec![], traits }
    };
    let two = [Trait::MerchantCode, Trait::Interest];
    let one = [Trait::Interest, Trait::OrderNumber];
    vec![
        ("two-date-card-ordinary.pdf", ordinary(TwoDateCard, 1, &two)),
        ("two-date-card-year-turn.pdf", turn(TwoDateCard, 2, 45, &[Trait::MerchantCode, Trait::SeveralCards])),
        ("one-date-card-ordinary.pdf", ordinary(OneDateCard, 3, &one)),
        ("one-date-card-year-turn.pdf", turn(OneDateCard, 4, 80, &[])),
        ("card-year-report-ordinary.pdf", ordinary(CardYearReport, 5, &[])),
    ]
}

struct SplitMix(u64);

impl SplitMix {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

// Days since 1970-01-01 in the proleptic Gregorian calendar, and back.
fn days((y, m, d): (i32, u8, u8)) -> i64 {
    let y = i64::from(y) - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (i64::from(m) + 9) % 12;
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

fn civil(days: i64) -> (i32, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    ((yoe + era * 400 + i64::from(m <= 2)) as i32, m, d)
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

fn full((y, m, d): (i32, u8, u8)) -> String {
    format!("{} {d:02}, {y}", MONTHS[usize::from(m - 1)])
}

fn short((_, m, d): (i32, u8, u8)) -> String {
    format!("{m:02}/{d:02}")
}

fn slashed(date: (i32, u8, u8)) -> String {
    format!("{}/{:02}", short(date), date.0.rem_euclid(100))
}

fn digits(cents: i64) -> String {
    let n = cents.unsigned_abs();
    let mut whole = (n / 100).to_string();
    let mut at = whole.len();
    while at > 3 {
        at -= 3;
        whole.insert(at, ',');
    }
    format!("{whole}.{:02}", n % 100)
}

/// An amount as parts: what stands before the number, the number, what stands after.
#[derive(Clone)]
struct Money {
    minus_before: bool,
    plus: bool,
    dollar: bool,
    /// The report prints its minus between the dollar sign and the number.
    minus_within: bool,
    number: String,
    minus_after: bool,
}

impl Money {
    /// The two-date card prints a trailing minus; the others a leading one.
    fn new(shape: Shape, cents: i64, dollar: bool) -> Money {
        let negative = cents < 0;
        let trailing = shape == Shape::TwoDateCard;
        let within = shape == Shape::CardYearReport && dollar;
        Money {
            minus_before: negative && !trailing && !within,
            plus: false,
            dollar,
            minus_within: negative && within,
            number: digits(cents),
            minus_after: negative && trailing,
        }
    }

    fn unsigned(&mut self) {
        (self.minus_before, self.minus_within, self.minus_after) = (false, false, false);
    }
}

#[derive(Clone)]
struct Entry {
    kind: &'static str,
    made: Option<(i32, u8, u8)>,
    posted: Option<(i32, u8, u8)>,
    /// Each printed row of the description and how far right of the first it starts.
    description: Vec<(String, i32)>,
    cents: i64,
    reference: Option<String>,
    code: Option<String>,
    card: Option<String>,
    /// The block the line is printed in: account or card, section, or category.
    group: usize,
}

const MERCHANTS: [&str; 8] = [
    "MAPLE ORCHARD SUPPLY",
    "BLUE KETTLE CAFE",
    "NORTHSTAR PAPER GOODS",
    "QUIET HARBOR BOOKS",
    "TINWHISTLE ROCKET TOYS",
    "VELVET ANCHOR HARDWARE",
    "COPPER MEADOW MARKET",
    "LANTERN HILL NURSERY",
];
const CARD_ENDINGS: [&str; 3] = ["7788", "3152", "6094"];
const CATEGORIES: [&str; 4] = ["Dining", "Groceries", "Travel", "Household"];
const HOLDER: &str = "PAT Q SAMPLE";
const OPENING_BALANCE: i64 = 10_000;

fn has(plan: &Plan, t: Trait) -> bool {
    plan.traits.contains(&t)
}

fn reference(rng: &mut SplitMix) -> String {
    format!("RF{:07}QZ{:06}", rng.below(10_000_000), rng.below(1_000_000))
}

/// First day of the period.
fn start(shape: Shape, closing: (i32, u8, u8)) -> (i32, u8, u8) {
    match shape {
        Shape::TwoDateCard => civil(days(closing) - 45),
        Shape::OneDateCard => civil(days(closing) - 30),
        Shape::CardYearReport => (closing.0, 1, 1),
    }
}

fn entry(plan: &Plan, rng: &mut SplitMix, kind: &'static str, text: String, cents: i64, ago: Option<u64>) -> Entry {
    let ago = ago.unwrap_or_else(|| rng.below(25));
    let lag = rng.below(3);
    let (made, posted) = match plan.shape {
        Shape::TwoDateCard => {
            let posted = days(plan.closing) - ago as i64;
            (civil(posted - lag as i64), Some(civil(posted)))
        }
        Shape::OneDateCard => (civil(days(plan.closing) - ago as i64), None),
        Shape::CardYearReport => {
            let date = (plan.closing.0, 1 + rng.below(12) as u8, 1 + rng.below(27) as u8);
            (date, Some(civil(days(date) + 1)))
        }
    };
    let reference = (plan.shape == Shape::TwoDateCard).then(|| reference(rng));
    let kind = match plan.shape {
        Shape::CardYearReport if cents < 0 => "PaymentOrCredit",
        Shape::CardYearReport => "Purchase",
        Shape::OneDateCard if kind == "Payment" || kind == "Credit" => "PaymentOrCredit",
        _ => kind,
    };
    let description = vec![(text, 0)];
    Entry { kind, made: Some(made), posted, description, cents, reference, code: None, card: None, group: 0 }
}

fn amount(rng: &mut SplitMix) -> i64 {
    100 + rng.below(240_000) as i64
}

fn payment(plan: &Plan, rng: &mut SplitMix) -> Entry {
    let cents = -amount(rng);
    entry(plan, rng, "Payment", "ONLINE PAYMENT THANK YOU".into(), cents, None)
}

fn credit(plan: &Plan, rng: &mut SplitMix) -> Entry {
    let cents = -amount(rng);
    let merchant = MERCHANTS[rng.below(8) as usize];
    entry(plan, rng, "Credit", format!("RETURN {merchant}"), cents, None)
}

fn purchase(plan: &Plan, rng: &mut SplitMix) -> Entry {
    let cents = amount(rng);
    let text = format!("{} STORE {}", MERCHANTS[rng.below(8) as usize], 1 + rng.below(90));
    entry(plan, rng, "Purchase", text, cents, None)
}

fn fee(plan: &Plan, rng: &mut SplitMix) -> Entry {
    let cents = 100 + rng.below(4_000) as i64;
    entry(plan, rng, "Fee", "LATE FEE".into(), cents, None)
}

/// The statement's lines in the order they are printed: the base lines, then those the traits add.
fn entries(plan: &Plan, rng: &mut SplitMix) -> Vec<Entry> {
    if has(plan, Trait::NoActivity) {
        return Vec::new();
    }
    let two = plan.shape == Shape::TwoDateCard;
    let one = plan.shape == Shape::OneDateCard;
    let report = plan.shape == Shape::CardYearReport;
    let mut out: Vec<Entry> = (0..plan.lines)
        .map(|i| match i {
            0 => purchase(plan, rng),
            1 => payment(plan, rng),
            2 => credit(plan, rng),
            3 => fee(plan, rng),
            _ if rng.below(8) == 0 => credit(plan, rng),
            _ => purchase(plan, rng),
        })
        .collect();
    let dated = |date: (i32, u8, u8), e: Entry| Entry { made: Some(date), posted: two.then_some(date), ..e };
    if has(plan, Trait::YearTurn) {
        out.push(dated(civil(days(plan.closing) - 20), purchase(plan, rng)));
    }
    if has(plan, Trait::LeapDay) {
        out.push(dated((plan.closing.0, 2, 29), purchase(plan, rng)));
    }
    if has(plan, Trait::Credits) {
        out.push(payment(plan, rng));
        out.push(credit(plan, rng));
    }
    if has(plan, Trait::NoPayment) {
        out.retain(|e| e.kind != "Payment");
    }
    if has(plan, Trait::SeveralPayments) {
        out.push(payment(plan, rng));
        out.push(payment(plan, rng));
    }
    if has(plan, Trait::AccountAdjustment) && two {
        out.push(entry(plan, rng, "Payment", "INVENTED BALANCE ADJUSTMENT".into(), -715, None));
    }
    if has(plan, Trait::ReturnedPayment) {
        out.push(entry(plan, rng, "Payment", "RETURNED PAYMENT".into(), 5_000, None));
    }
    if has(plan, Trait::FeeNoReference) {
        out.push(Entry { reference: None, ..fee(plan, rng) });
    }
    if has(plan, Trait::UndatedFee) && one {
        out.push(Entry { made: None, ..fee(plan, rng) });
    }
    if has(plan, Trait::Interest) {
        let text = match plan.shape {
            Shape::OneDateCard => "PURCHASE INTEREST CHARGE",
            Shape::TwoDateCard => "*FINANCE CHARGE* PURCHASES $12.34 CASH ADVANCE $0.00",
            Shape::CardYearReport => "FINANCE CHARGE ON PURCHASES",
        };
        out.push(entry(plan, rng, "Interest", text.into(), 1_234, None));
    }
    if has(plan, Trait::RepeatedCharge) {
        if let Some(first) = out.iter().find(|e| e.kind == "Purchase").cloned() {
            out.push(first);
        }
    }
    if has(plan, Trait::YearEnds) && report {
        let year = plan.closing.0;
        for (made, posted) in [((year - 1, 12, 30), (year, 1, 2)), ((year, 12, 30), (year + 1, 1, 2))] {
            out.push(Entry { made: Some(made), posted: Some(posted), ..purchase(plan, rng) });
        }
    }
    // Blocks: account lines then each card; the sections; or the categories.
    let cards = if has(plan, Trait::SeveralCards) { 3 } else { 1 };
    let mut on_card = 0;
    for (i, e) in out.iter_mut().enumerate() {
        e.group = match plan.shape {
            Shape::TwoDateCard if matches!(e.kind, "Payment" | "Fee" | "Interest") => 0,
            Shape::TwoDateCard => {
                on_card += 1;
                1 + (on_card - 1) % cards
            }
            Shape::OneDateCard => SECTIONS.iter().position(|(_, _, kind)| *kind == e.kind).unwrap_or(0),
            Shape::CardYearReport => i % CATEGORIES.len(),
        };
        if two && e.group > 0 {
            e.card = Some(CARD_ENDINGS[e.group - 1].into());
        }
    }
    out.sort_by_key(|e| e.group);

    if let Some(first) = out.first_mut() {
        if has(plan, Trait::Wrapped) || has(plan, Trait::WrapAcrossPages) {
            first.description.push(("INVENTED DETAIL RATE 1.25".into(), 0));
        }
        if has(plan, Trait::LineEndHyphen) {
            first.description =
                vec![("INVENTED LINE BROKEN AT A HY-".into(), 0), ("PHEN IN THE NAME".into(), 0)];
        }
    }
    if let Some(bought) = out.iter_mut().skip(1).find(|e| e.kind == "Purchase") {
        if has(plan, Trait::Wrapped) {
            bought.description.push(("INVENTED DETAIL RATE 1.25".into(), 0));
        }
    }
    if let Some(first) = out.first_mut() {
        if has(plan, Trait::OrderNumber) && one {
            first.description.push((format!("Order Number   {}", 1_000_000 + rng.below(9_000_000)), 300));
        }
        if has(plan, Trait::ExchangeRate) && one {
            first.description.push((format!("{} EURO", short(first.made.unwrap_or(plan.closing))), 900));
            first.description.push(("12.34 X 1.081234567 (EXCHG RATE)".into(), 1_700));
        }
    }
    if has(plan, Trait::MerchantCode) || has(plan, Trait::CodeAcrossPages) {
        for e in out.iter_mut().filter(|e| two && e.group > 0) {
            e.code = Some(format!("{:04}", 5_000 + rng.below(1_000)));
        }
    }
    if has(plan, Trait::CardHeading) && !two {
        // Every line below the first purchase belongs to the named card.
        let first = out.iter().position(|e| e.kind == "Purchase").unwrap_or(0);
        for e in out.iter_mut().skip(first + 1) {
            e.card = Some(CARD_ENDINGS[0].into());
        }
    }
    out
}

/// The one-date sections: the two headings each may be printed under, and the kind.
const SECTIONS: [(&str, &str, &str); 4] = [
    ("PAYMENTS AND OTHER CREDITS", "PAYMENTS AND OTHER CREDITS", "PaymentOrCredit"),
    ("PURCHASE", "PURCHASES", "Purchase"),
    ("FEES CHARGED", "FEES CHARGED", "Fee"),
    ("INTEREST CHARGED", "INTEREST CHARGED", "Interest"),
];

// Column positions, in hundredths of a point.
const LEFT: i32 = 3_600;
const LEFT_ONE: i32 = 2_800;
const DATE_ONE: i32 = 2_600;
const POSTED_TWO: i32 = 10_100;
const REFERENCE: i32 = 16_200;
const DESCRIPTION_TWO: i32 = 28_200;
const DESCRIPTION_ONE: i32 = 10_900;
const HEADING_ONE: i32 = 18_200;
const AMOUNT_ONE: i32 = 45_100;
const POSTED_REPORT: i32 = 14_000;
const DESCRIPTION_REPORT: i32 = 24_000;
/// The top right block of a two-date card, and the column beside its summary.
const BESIDE: i32 = 36_000;
const PITCH: i32 = 1_400;
const WRAP_PITCH: i32 = 1_100;
const SLIP: i32 = 68_000;
const FOOTER: i32 = 75_000;

/// Where amounts end: with the amount heading.
fn amount_right(shape: Shape) -> i32 {
    match shape {
        Shape::TwoDateCard => 55_300 + width("AMOUNT", Font::Plain),
        Shape::OneDateCard => AMOUNT_ONE + width("$ Amount", Font::Plain),
        Shape::CardYearReport => 57_000,
    }
}

/// Lines below this go to the next page.
fn bottom(plan: &Plan) -> i32 {
    match plan.shape {
        Shape::TwoDateCard => 58_000,
        Shape::OneDateCard if has(plan, Trait::Points) => 54_000,
        Shape::OneDateCard => 60_000,
        Shape::CardYearReport => 68_000,
    }
}

#[derive(Default)]
struct Sheet {
    pages: Vec<Vec<Item>>,
    y: i32,
}

impl Sheet {
    fn page(&mut self) {
        self.pages.push(Vec::new());
        self.y = 4_000;
        let n = self.pages.len();
        self.put(LEFT, 77_000, "SYNTHETIC - INVENTED DATA");
        self.put(50_000, 77_000, &format!("Page {n}"));
    }

    fn down(&mut self, by: i32) -> i32 {
        self.y += by;
        self.y
    }

    fn number(&self) -> u32 {
        self.pages.len() as u32
    }

    fn text(&mut self, x: i32, baseline: i32, text: &str, font: Font, size: i32) {
        let item = Text { x, baseline, text: text.to_owned(), font, size, mode: 0, side: false };
        self.pages.last_mut().expect("a page is open").push(Item::Text(item));
    }

    fn put_at(&mut self, x: i32, baseline: i32, text: &str, size: i32) -> Drawn<String> {
        self.text(x, baseline, text, Font::Plain, size);
        let area = area_at(x, baseline, width_at(text, Font::Plain, size), size);
        Drawn { value: text.to_owned(), text: text.to_owned(), page: self.number(), area }
    }

    fn put(&mut self, x: i32, baseline: i32, text: &str) -> Drawn<String> {
        self.put_at(x, baseline, text, SIZE)
    }

    /// Draws an amount so that it ends at `right`.
    fn money(&mut self, plan: &Plan, right: i32, baseline: i32, money: &Money, minus: Font) -> (String, [i32; 4]) {
        let spaced = money.dollar && !money.plus && has(plan, Trait::SpacedDollar);
        let hanging = if has(plan, Trait::HangingMinus) { 300 } else { 0 };
        // A hanging minus cannot stand between the sign and its number.
        let before = money.minus_before || (money.minus_within && hanging > 0);
        let within = money.minus_within && !before;
        let mut parts: Vec<(String, Font, i32)> = Vec::new(); // text, font, gap before
        if before {
            parts.push(("-".into(), minus, 0));
        }
        let after_minus = if before { hanging } else { 0 };
        if money.plus {
            parts.push(("+".into(), Font::Plain, 0));
        }
        if money.dollar {
            let gap = if spaced && before { 300 } else { after_minus };
            parts.push(("$".into(), Font::Plain, gap));
        }
        if within {
            parts.push(("-".into(), minus, if spaced { 400 } else { 0 }));
        }
        let gap = if spaced && !within { 400 } else if money.dollar { 0 } else { after_minus };
        parts.push((money.number.clone(), Font::Plain, gap));
        if money.minus_after {
            parts.push(("-".into(), minus, hanging));
        }
        // Neighbouring parts in one font are one literal string.
        let mut runs: Vec<(String, Font, i32)> = Vec::new();
        for part in parts {
            match runs.last_mut() {
                Some(run) if run.1 == part.1 && part.2 == 0 => run.0 += &part.0,
                _ => runs.push(part),
            }
        }
        let total: i32 = runs.iter().map(|(t, f, gap)| width(t, *f) + gap).sum();
        let left = right - total;
        let mut x = left;
        let mut printed = String::new();
        for (text, font, gap) in runs {
            x += gap;
            self.text(x, baseline, &text, font, SIZE);
            x += width(&text, font);
            match font {
                Font::Minus => printed.push('\u{2212}'),
                Font::Unmapped => printed.push('\u{FFFD}'),
                Font::Plain => printed += &text,
            }
        }
        (printed, area_at(left, baseline, total, SIZE))
    }

    fn amount(&mut self, plan: &Plan, right: i32, baseline: i32, money: &Money, cents: i64) -> Drawn<i64> {
        let minus = if has(plan, Trait::MinusSign) { Font::Minus } else { Font::Plain };
        let (text, area) = self.money(plan, right, baseline, money, minus);
        Drawn { value: cents, text, page: self.number(), area }
    }
}

fn column_header(sheet: &mut Sheet, shape: Shape, unknown: bool) {
    let mut y = sheet.down(2_000);
    let columns: &[(i32, &str)] = match shape {
        Shape::TwoDateCard => &[
            (LEFT, "TRANS DATE"),
            (POSTED_TWO, "POST DATE"),
            (REFERENCE, "REFERENCE NUMBER"),
            (DESCRIPTION_TWO, "DESCRIPTION"),
            (55_300, "AMOUNT"),
        ],
        // Two rows, and the description heading centred well right of where descriptions start.
        Shape::OneDateCard => {
            sheet.put(LEFT_ONE, y, if unknown { "Colonne" } else { "Date of" });
            y = sheet.down(1_000);
            &[
                (LEFT_ONE, "Transaction"),
                (HEADING_ONE, "Merchant Name or Transaction Description"),
                (AMOUNT_ONE, "$ Amount"),
            ]
        }
        Shape::CardYearReport => &[
            (LEFT, "Transaction Date"),
            (POSTED_REPORT, "Posted Date"),
            (DESCRIPTION_REPORT, "Description"),
            (57_000 - width("Amount", Font::Plain), "Amount"),
        ],
    };
    for (x, title) in columns {
        sheet.put(*x, y, if unknown { "Colonne" } else { title });
    }
}

/// The account line, on every page of a card statement.
fn account_line(sheet: &mut Sheet, plan: &Plan, y: i32, ending: &str) -> Option<Drawn<String>> {
    if plan.flaws.contains(&Flaw::LabelMissing(Printed::Account)) {
        return None;
    }
    let (x, label, mask) = match plan.shape {
        Shape::TwoDateCard => (BESIDE, "Account #", "XXXX XXXX XXXX"),
        _ => (LEFT, "Account Number:", "0000 0000 0000"),
    };
    let unknown = plan.flaws.contains(&Flaw::UnknownLayout);
    sheet.put(x, y, if unknown { "Compte" } else { label });
    sheet.put(x + 8_000, y, mask);
    let drawn = sheet.put(x + 16_000, y, ending);
    if plan.flaws.contains(&Flaw::NumberAfterAccount) {
        sheet.put(x + 19_000, y, "03755");
    }
    Some(drawn)
}

/// The label and kind of each total a card statement prints. The two-date payments row is separate.
fn total_labels(shape: Shape) -> &'static [(&'static str, &'static str)] {
    match shape {
        Shape::TwoDateCard => &[
            ("Purchases", "Purchase"),
            ("Credits", "Credit"),
            ("Cash advances", "CashAdvance"),
            ("Late and overlimit fees", "Fee"),
            ("Finance charges", "Interest"),
        ],
        Shape::OneDateCard => &[
            ("Payment, Credits", "PaymentOrCredit"),
            ("Purchases", "Purchase"),
            ("Cash Advances", "CashAdvance"),
            ("Balance Transfers", "BalanceTransfer"),
            ("Fees Charged", "Fee"),
            ("Interest Charged", "Interest"),
        ],
        Shape::CardYearReport => &[],
    }
}

const VALUE_RIGHT: i32 = 33_000;

fn label<'a>(plan: &Plan, words: &'a str) -> &'a str {
    if plan.flaws.contains(&Flaw::UnknownLayout) { "Ligne" } else { words }
}

fn summary_money(sheet: &mut Sheet, plan: &Plan, words: &str, money: Money, cents: i64) -> Drawn<i64> {
    let y = sheet.down(1_300);
    sheet.put(LEFT, y, label(plan, words));
    sheet.amount(plan, VALUE_RIGHT, y, &money, cents)
}

fn closing_line(sheet: &mut Sheet, plan: &Plan, y: i32, closing: (i32, u8, u8)) {
    if plan.shape == Shape::TwoDateCard {
        sheet.put(BESIDE, y, label(plan, "Statement closing date"));
        sheet.put(BESIDE + 14_000, y, &slashed(closing));
    } else {
        sheet.put(LEFT, y, label(plan, "Opening/Closing Date"));
        let opening = start(plan.shape, plan.closing);
        sheet.put(20_000, y, &format!("{} - {}", slashed(opening), slashed(closing)));
    }
}

/// What the new balance is printed as, if it is printed.
fn shown_balance(plan: &Plan, new: i64) -> Option<i64> {
    let missing = plan.flaws.contains(&Flaw::LabelMissing(Printed::NewBalance));
    (!missing).then(|| new + i64::from(plan.flaws.contains(&Flaw::NewBalanceWrong)))
}

/// New balance, minimum payment and due date, as the two-date card repeats them.
fn payment_block(sheet: &mut Sheet, plan: &Plan, mut y: i32, new: i64) -> Option<Drawn<i64>> {
    let right = BESIDE + 20_000;
    let balance = shown_balance(plan, new).map(|shown| {
        sheet.put(BESIDE, y, label(plan, "New balance"));
        sheet.amount(plan, right, y, &Money::new(plan.shape, shown, true), new)
    });
    y += 1_300;
    sheet.put(BESIDE, y, "Minimum payment");
    sheet.amount(plan, right, y, &Money::new(plan.shape, 3_500, true), 3_500);
    y += 1_300;
    sheet.put(BESIDE, y, "Due date");
    sheet.put(BESIDE + 14_000, y, &slashed(civil(days(plan.closing) + 25)));
    balance
}

/// The account ending and, on a two-date card, the new balance.
type Top = (Option<Drawn<String>>, Option<Drawn<i64>>);

/// The top of page one: the account block, and on a two-date card the closing date and balance.
fn page_top(sheet: &mut Sheet, plan: &Plan, ending: &str, other: &str, new: i64) -> Top {
    let flawed = |f: Flaw| plan.flaws.contains(&f);
    let two = plan.shape == Shape::TwoDateCard;
    if !two {
        let y = sheet.down(0);
        sheet.put(LEFT, y, label(plan, "ACCOUNT SUMMARY"));
    }
    let y = sheet.down(1_400);
    let account = account_line(sheet, plan, y, ending);
    if flawed(Flaw::LabelConflict(Printed::Account)) {
        let y = sheet.down(1_400);
        account_line(sheet, plan, y, other);
    }
    let mut balance = None;
    if two {
        if !flawed(Flaw::LabelMissing(Printed::Closing)) {
            let y = sheet.down(1_300);
            closing_line(sheet, plan, y, plan.closing);
        }
        if flawed(Flaw::LabelConflict(Printed::Closing)) {
            let y = sheet.down(1_300);
            closing_line(sheet, plan, y, civil(days(plan.closing) + 1));
        }
        let y = sheet.down(1_300);
        balance = payment_block(sheet, plan, y, new);
        sheet.down(2_600);
    }
    (account, balance)
}

struct Summary {
    totals: Vec<(&'static str, Drawn<i64>)>,
    previous: Option<Drawn<i64>>,
    new: Option<Drawn<i64>>,
}

/// The two-date payments row: none, one payment with its date, or a total of several.
fn payments_row(sheet: &mut Sheet, plan: &Plan, entries: &[Entry]) -> Option<Drawn<i64>> {
    let payments: Vec<&Entry> = entries.iter().filter(|e| e.kind == "Payment").collect();
    let words = match payments[..] {
        [] => return None,
        [one] => format!("Payment received on {} - thank you", slashed(one.posted.unwrap_or(plan.closing))),
        _ => "Total payments received - thank you".to_owned(),
    };
    let cents = -payments.iter().map(|e| e.cents).sum::<i64>();
    let mut money = Money::new(plan.shape, cents, true);
    if plan.flaws.contains(&Flaw::MinusMissing) {
        money.unsigned();
    }
    let y = sheet.down(1_300);
    sheet.put(LEFT, y, label(plan, &words));
    Some(sheet.amount(plan, VALUE_RIGHT, y, &money, cents))
}

/// Printed beside the summary's rows, and no part of it.
fn limits(sheet: &mut Sheet, mut y: i32) {
    for (words, value) in [
        ("Total credit limit", "$9,000.00"),
        ("Total available credit", "$6,150.00"),
        ("Cash advance available credit", "$900.00"),
    ] {
        sheet.put(BESIDE, y, words);
        sheet.put(BESIDE + 17_000, y, value);
        y += 1_300;
    }
}

fn card_summary(sheet: &mut Sheet, plan: &Plan, entries: &[Entry], previous: i64) -> Summary {
    let shape = plan.shape;
    let two = shape == Shape::TwoDateCard;
    let missing = |p| plan.flaws.contains(&Flaw::LabelMissing(p));
    let conflict = |p| plan.flaws.contains(&Flaw::LabelConflict(p));
    let new = previous + entries.iter().map(|e| e.cents).sum::<i64>();
    let (previous_label, new_label) =
        if two { ("Previous balance", "New balance") } else { ("Previous Balance", "New Balance") };
    if two {
        let y = sheet.down(1_300);
        sheet.put(LEFT, y, label(plan, "Your account summary"));
        limits(sheet, y + 1_300);
    } else if !missing(Printed::Closing) {
        let y = sheet.down(1_300);
        closing_line(sheet, plan, y, plan.closing);
    }
    if !two && conflict(Printed::Closing) {
        let y = sheet.down(1_300);
        closing_line(sheet, plan, y, civil(days(plan.closing) + 1));
    }
    let balance = |cents| Money::new(shape, cents, true);
    let mut out = Summary { totals: Vec::new(), previous: None, new: None };
    if !missing(Printed::PreviousBalance) {
        out.previous = Some(summary_money(sheet, plan, previous_label, balance(previous), previous));
    }
    if conflict(Printed::PreviousBalance) {
        summary_money(sheet, plan, previous_label, balance(previous + 1), previous + 1);
    }
    if two {
        out.totals.extend(payments_row(sheet, plan, entries).map(|d| ("Payment", d)));
    }
    for &(words, kind) in total_labels(shape) {
        let sum: i64 = entries.iter().filter(|e| e.kind == kind).map(|e| e.cents).sum();
        // The two-date card prints payments and credits without their sign.
        let mut cents = if two && kind == "Credit" { -sum } else { sum };
        if kind == "Purchase" && plan.flaws.contains(&Flaw::SectionTotalWrong) {
            cents += 1;
        }
        let mut money = Money::new(shape, cents, true);
        money.plus = !two && cents > 0 && matches!(kind, "Purchase" | "Interest");
        if plan.flaws.contains(&Flaw::MinusMissing) && matches!(kind, "PaymentOrCredit" | "Credit") {
            money.unsigned();
        }
        if kind == "Purchase" && missing(Printed::Total) {
            continue;
        }
        // One print's font encodes this label with a stray accent.
        let accented = words == "Balance Transfers" && !plan.seed.is_multiple_of(2);
        let words = if accented { "B`alance Transfers" } else { words };
        out.totals.push((kind, summary_money(sheet, plan, words, money, cents)));
        if kind == "Purchase" && conflict(Printed::Total) {
            summary_money(sheet, plan, words, balance(cents + 1), cents + 1);
        }
    }
    if let Some(shown) = shown_balance(plan, new) {
        out.new = Some(summary_money(sheet, plan, new_label, balance(shown), new));
    }
    if conflict(Printed::NewBalance) {
        summary_money(sheet, plan, new_label, balance(new + 1), new + 1);
    }
    out
}

/// The part to send back with a payment, which repeats some of the summary.
fn slip(sheet: &mut Sheet, plan: &Plan, ending: &str, new: i64) {
    if plan.flaws.contains(&Flaw::LabelMissing(Printed::Account)) {
        return;
    }
    if plan.shape == Shape::TwoDateCard {
        account_line(sheet, plan, SLIP, ending);
        payment_block(sheet, plan, SLIP + 1_300, new);
    } else {
        if let Some(shown) = shown_balance(plan, new) {
            let y = sheet.down(1_800);
            sheet.put(LEFT, y, label(plan, "New Balance:"));
            sheet.amount(plan, VALUE_RIGHT, y, &Money::new(plan.shape, shown, true), shown);
        }
        let y = sheet.down(1_300);
        sheet.put(LEFT, y, label(plan, "Account number:"));
        sheet.put(12_000, y, &format!("0000 0000 0000 {ending}"));
    }
}

fn description_x(shape: Shape) -> i32 {
    match shape {
        Shape::TwoDateCard => DESCRIPTION_TWO,
        Shape::OneDateCard => DESCRIPTION_ONE,
        Shape::CardYearReport => DESCRIPTION_REPORT,
    }
}

fn date_x(shape: Shape) -> i32 {
    if shape == Shape::OneDateCard { DATE_ONE } else { LEFT }
}

fn posted_x(shape: Shape) -> i32 {
    if shape == Shape::CardYearReport { POSTED_REPORT } else { POSTED_TWO }
}

/// Where a line's row is drawn and what a flaw does to it.
fn draw_line(sheet: &mut Sheet, plan: &Plan, index: usize, e: &Entry, wrap_break: &dyn Fn(&mut Sheet)) -> TruthLine {
    let shape = plan.shape;
    let flawed = |f: Flaw| plan.flaws.contains(&f);
    let dropped = flawed(Flaw::LineDropped(index));
    let y = sheet.y + PITCH;
    if !dropped {
        sheet.y = y;
    }
    // A dropped line is drawn on a page that is thrown away, so that its truth is still known.
    let mut spare = Sheet { pages: sheet.pages.iter().map(|_| Vec::new()).collect(), y };
    let target: &mut Sheet = if dropped { &mut spare } else { sheet };

    let report = shape == Shape::CardYearReport;
    let date = |d: (i32, u8, u8)| if report { full(d) } else { short(d) };
    let mut made = e.made;
    let mut posted = e.posted;
    if index == 0 && flawed(Flaw::DateEarly) {
        let first = days(start(shape, plan.closing));
        match shape {
            Shape::OneDateCard => made = Some(civil(first - 61)),
            _ => (made, posted) = (Some(civil(first - 1)), Some(civil(first - 1))),
        }
    }
    if index == 0 && flawed(Flaw::DateLate) {
        let last = if report { (plan.closing.0, 12, 31) } else { plan.closing };
        let after = civil(days(last) + 1);
        made = made.map(|_| after);
        posted = posted.map(|_| after);
    }
    if index == 0 && flawed(Flaw::NeitherYear) {
        (made, posted) = (Some((plan.closing.0 - 1, 12, 20)), Some((plan.closing.0 + 1, 1, 10)));
    }
    let description_x = description_x(shape);
    let dated = |target: &mut Sheet, x, truth: Option<(i32, u8, u8)>, shown: Option<(i32, u8, u8)>, bad: bool| {
        let mut text = date(shown?);
        if bad {
            text = if report { format!("Feb 30, {}", plan.closing.0) } else { "02/30".into() };
        }
        let drawn = target.put(x, y, &text);
        Some(Drawn { value: truth?, text: drawn.text, page: drawn.page, area: drawn.area })
    };
    let made = dated(target, date_x(shape), e.made, made, index == 0 && flawed(Flaw::BadDate));
    let posted = dated(target, posted_x(shape), e.posted, posted, false);
    let reference = e.reference.as_ref().map(|r| target.put(REFERENCE, y, r));
    if has(plan, Trait::Mark) && shape == Shape::OneDateCard {
        // Now in the date column, now in the description's.
        let (x, size) = if index.is_multiple_of(2) { (9_600, SIZE) } else { (10_250, 600) };
        target.put_at(x, y, "&", size);
    }
    // The finance charge line holds two amounts and is set small to fit.
    let size = if shape == Shape::TwoDateCard && e.kind == "Interest" { 650 } else { SIZE };
    let mut description = vec![target.put_at(description_x, y, &e.description[0].0, size)];

    let mut cents = e.cents;
    if flawed(Flaw::LineOffByCent(index)) {
        cents += 1;
    }
    let dollar = match shape {
        Shape::TwoDateCard => e.kind != "Interest",
        Shape::OneDateCard => has(plan, Trait::SpacedDollar),
        Shape::CardYearReport => true,
    };
    let mut money = Money::new(shape, cents, dollar || has(plan, Trait::SpacedDollar));
    if flawed(Flaw::MinusMissing) {
        money.unsigned();
    }
    let mut minus = if has(plan, Trait::MinusSign) { Font::Minus } else { Font::Plain };
    if index == 0 && flawed(Flaw::GuessedCharacter) {
        minus = Font::Unmapped;
        money.unsigned();
        money.minus_after = shape == Shape::TwoDateCard;
        money.minus_before = !money.minus_after;
    }
    if index == 0 && flawed(Flaw::AmountUnreadable) {
        let at = money.number.len() - 1;
        money.number.replace_range(at.., "O");
    }
    let right = amount_right(shape);
    let (text, amount_area) = target.money(plan, right, y, &money, minus);
    let cents = Drawn { value: e.cents, text, page: target.number(), area: amount_area };
    if index == 0 && flawed(Flaw::AmountTwice) {
        // Ends inside the amount band, left of the longest amount.
        target.put(right - 5_600 - width("1.00", Font::Plain), y, "1.00");
    }
    if has(plan, Trait::HiddenCopy) {
        let copy = format!("{}.99", index + 7);
        let x = right - 2_500;
        let item = Text { x, baseline: y, text: copy, font: Font::Plain, size: SIZE, mode: 3, side: false };
        target.pages.last_mut().expect("a page is open").push(Item::Text(item));
    }
    let last = e.description.len() - 1;
    for (n, (more, indent)) in e.description.iter().enumerate().skip(1) {
        // The break falls before the last row, so an exchange rate is split from its date.
        if n == last && has(plan, Trait::WrapAcrossPages) {
            wrap_break(target);
        }
        let y = target.down(WRAP_PITCH);
        // The reader joins words with one space, whatever stands between them.
        let drawn = target.put(description_x + indent, y, more);
        description.push(Drawn { value: more.split_whitespace().collect::<Vec<_>>().join(" "), ..drawn });
    }
    let merchant_code = e.code.as_ref().map(|code| {
        if has(plan, Trait::CodeAcrossPages) && e.group == 1 && sheet_is_first(target) {
            wrap_break(target);
        }
        let y = target.down(WRAP_PITCH);
        target.put(description_x, y, "MCC:");
        let code = target.put(description_x + 3_000, y, code);
        target.put(description_x + 6_000, y, "MERCHANT ZIP: 00000");
        code
    });
    TruthLine { kind: e.kind, made, posted, description, cents, reference, merchant_code, card: None }
}

fn sheet_is_first(sheet: &Sheet) -> bool {
    sheet.pages.len() == 1
}

/// The row that totals a block: two-date totals leave out fees and finance charges.
fn block_total(sheet: &mut Sheet, plan: &Plan, block: &[Entry], wrong: bool) {
    let counted = block.iter().filter(|e| !matches!((plan.shape, e.kind), (Shape::TwoDateCard, "Fee" | "Interest")));
    let cents = counted.map(|e| e.cents).sum::<i64>() + i64::from(wrong);
    let mut money = Money::new(plan.shape, cents, true);
    if plan.flaws.contains(&Flaw::MinusMissing) {
        money.unsigned();
    }
    let y = sheet.down(PITCH);
    let x = if plan.shape == Shape::TwoDateCard { DESCRIPTION_TWO } else { LEFT };
    sheet.put(x, y, "Total");
    sheet.amount(plan, amount_right(plan.shape), y, &money, cents);
}

/// The one-date card totals its fees and its interest under their own lines.
fn period_total(sheet: &mut Sheet, plan: &Plan, block: &[Entry]) {
    let words = match block.first().map(|e| e.kind) {
        Some("Fee") => "TOTAL FEES FOR THIS PERIOD",
        Some("Interest") => "TOTAL INTEREST FOR THIS PERIOD",
        _ => return,
    };
    let cents = block.iter().map(|e| e.cents).sum();
    let y = sheet.down(PITCH);
    sheet.put(LEFT, y, words);
    sheet.amount(plan, amount_right(plan.shape), y, &Money::new(plan.shape, cents, true), cents);
}

/// Purchases paid with points: listed like lines, and in no total.
fn points_table(sheet: &mut Sheet, plan: &Plan) -> Vec<Drawn<String>> {
    let y = sheet.down(PITCH);
    sheet.put(LEFT_ONE, y, "SHOP WITH POINTS ACTIVITY");
    column_header(sheet, Shape::OneDateCard, false);
    let y = sheet.y;
    sheet.put(54_000, y, "Rewards");
    let day = short(civil(days(plan.closing) - 3));
    // The table has headings of its own, which are not those of the activity.
    let rows = [("RETURNS AND OTHER CREDITS", -999, "999"), ("PURCHASES AND REDEMPTIONS", 2_550, "2,550")];
    rows.map(|(heading, cents, points)| {
        let y = sheet.down(PITCH);
        sheet.put(LEFT_ONE, y, heading);
        let y = sheet.down(PITCH);
        sheet.put(DATE_ONE, y, &day);
        sheet.put(DESCRIPTION_ONE, y, "INVENTED POINTS ORDER");
        sheet.amount(plan, amount_right(plan.shape), y, &Money::new(plan.shape, cents, false), cents);
        let [_, top, right, bottom] = sheet.put(54_000, y, points).area;
        let row = format!("{day} points");
        Drawn { value: row.clone(), text: row, page: sheet.number(), area: [DATE_ONE, top, right, bottom] }
    })
    .into()
}

/// A page with the column header and labels of another shape.
fn second_layout(sheet: &mut Sheet, plan: &Plan) {
    let other = if plan.shape == Shape::TwoDateCard { Shape::OneDateCard } else { Shape::TwoDateCard };
    let plan = Plan { shape: other, flaws: vec![], traits: vec![], ..plan.clone() };
    sheet.page();
    let y = sheet.down(1_300);
    closing_line(sheet, &plan, y, plan.closing);
    let label = if other == Shape::TwoDateCard { "New balance" } else { "New Balance" };
    summary_money(sheet, &plan, label, Money::new(other, 100, true), 100);
    column_header(sheet, other, false);
}

fn headerless_page(sheet: &mut Sheet, plan: &Plan) {
    sheet.page();
    let date = |sheet: &mut Sheet, x, y| {
        let day = civil(days(plan.closing) - 5);
        let text = if plan.shape == Shape::CardYearReport { full(day) } else { short(day) };
        sheet.put(x, y, &text);
    };
    for (text, cents) in [("ONLINE PAYMENT", -1_000), ("RETURNED PAYMENT", 1_000)] {
        let y = sheet.down(PITCH);
        date(sheet, date_x(plan.shape), y);
        if plan.shape != Shape::OneDateCard {
            date(sheet, posted_x(plan.shape), y);
        }
        sheet.put(description_x(plan.shape), y, text);
        sheet.amount(plan, amount_right(plan.shape), y, &Money::new(plan.shape, cents, false), cents);
    }
}

/// What a card statement says after its lines: the end label, then sections that are not activity.
fn closing_sections(sheet: &mut Sheet, plan: &Plan) {
    let year = plan.closing.0;
    let rates = |sheet: &mut Sheet, words: &str, balance: &str, interest: &str| {
        let y = sheet.down(PITCH);
        sheet.put(LEFT, y, words);
        sheet.put(14_000, y, "15.240% V .04175% 30");
        sheet.put(30_000, y, balance);
        sheet.put(40_000, y, interest);
    };
    if plan.shape == Shape::OneDateCard {
        let y = sheet.down(PITCH);
        sheet.put(LEFT, y, &format!("{year} Totals Year-to-Date"));
        let y = sheet.down(PITCH);
        sheet.put(LEFT, y, &format!("Total fees charged in {year}"));
        sheet.put(30_000, y, "$35.00");
        let y = sheet.down(PITCH);
        sheet.put(LEFT, y, "INTEREST CHARGES");
    } else {
        let y = sheet.down(PITCH);
        sheet.put(LEFT, y, "Your finance charges");
    }
    rates(sheet, "Purchases", "$1,234.56", "$15.24");
    rates(sheet, "Cash advances", "$0.00", "$0.00");
}

/// The report's first page: what was spent by category, and the one total of everything.
fn category_summary(sheet: &mut Sheet, plan: &Plan, entries: &[Entry]) -> Option<Drawn<i64>> {
    let flawed = |f: Flaw| plan.flaws.contains(&f);
    let unknown = flawed(Flaw::UnknownLayout);
    let y = sheet.down(1_800);
    sheet.put(LEFT, y, if unknown { "Somme" } else { "Spending By Category" });
    let y = sheet.down(1_300);
    for x in [LEFT, 32_000] {
        sheet.put(x, y, "Category");
        sheet.put(x + 12_000, y, if unknown { "Somme" } else { "Total Amount" });
    }
    for pair in [[0, 1], [2, 3]] {
        let y = sheet.down(1_300);
        for (group, x) in pair.into_iter().zip([LEFT, 32_000]) {
            let cents = entries.iter().filter(|e| e.group == group).map(|e| e.cents).sum();
            sheet.put(x, y, CATEGORIES[group]);
            sheet.amount(plan, x + 22_000, y, &Money::new(plan.shape, cents, true), cents);
        }
    }
    let all: i64 = entries.iter().map(|e| e.cents).sum();
    let words = if unknown { "Somme" } else { "Total" };
    let one = |sheet: &mut Sheet, cents: i64| {
        let y = sheet.down(PITCH);
        sheet.put(LEFT, y, words);
        sheet.amount(plan, amount_right(plan.shape), y, &Money::new(plan.shape, cents, true), all)
    };
    let shown = all + i64::from(flawed(Flaw::SectionTotalWrong));
    let total = (!flawed(Flaw::LabelMissing(Printed::Total))).then(|| one(sheet, shown));
    if flawed(Flaw::LabelConflict(Printed::Total)) {
        one(sheet, shown + 1);
    }
    total
}

/// The report's title, on every page.
fn report_title(sheet: &mut Sheet, plan: &Plan) {
    let year = plan.closing.0;
    // One seed in four prints no year, so it comes from the first line.
    let bare = plan.seed % 4 == 1 && plan.flaws.is_empty() && !has(plan, Trait::YearEnds);
    let title = match plan.seed % 4 {
        _ if plan.flaws.contains(&Flaw::UnknownLayout) => "Releve".to_owned(),
        _ if bare => "Spending Report".to_owned(),
        3 => format!("{} - {} Spending Report", full((year, 1, 1)), full((year, 12, 31))),
        _ => format!("{year} Spending Report"),
    };
    let y = sheet.down(0);
    sheet.put(LEFT, y, &title);
}

/// Draws the statement: the pages and what is true of them.
/// `given` replaces the lines the plan would make.
fn draw(plan: &Plan, given: Option<Vec<Entry>>) -> (Vec<Vec<Item>>, Truth) {
    let mut rng = SplitMix(plan.seed);
    let shape = plan.shape;
    let two = shape == Shape::TwoDateCard;
    let one = shape == Shape::OneDateCard;
    let report = shape == Shape::CardYearReport;
    let flawed = |f: Flaw| plan.flaws.contains(&f);
    let unknown = flawed(Flaw::UnknownLayout);
    let entries = given.unwrap_or_else(|| entries(plan, &mut rng));
    let chained = plan.traits.iter().find_map(|t| if let Trait::Chained(ending, opening) = t { Some((*ending, *opening)) } else { None });
    let previous = chained.map_or(if has(plan, Trait::CreditBalance) { -5_000 } else { OPENING_BALANCE }, |(_, opening)| opening);
    let new = previous + entries.iter().map(|e| e.cents).sum::<i64>();
    // Drawn in any case: what follows is drawn from the same numbers.
    let drawn = format!("{:04}", 1_000 + rng.below(9_000));
    let ending = chained.map_or(drawn, |(ending, _)| format!("{ending:04}"));
    let other_ending = if ending == "4321" { "8765" } else { "4321" };

    let mut sheet = Sheet::default();
    sheet.page();
    let mut account = None;
    let mut summary = Summary { totals: Vec::new(), previous: None, new: None };
    let mut report_total = None;
    let card_heading = |sheet: &mut Sheet, ending: Option<&String>| {
        let y = sheet.down(PITCH);
        sheet.put(LEFT, y, HOLDER);
        sheet.put(14_000, y, "Card number:");
        sheet.put(21_000, y, "XXXX XXXX XXXX");
        ending.map(|ending| sheet.put(30_000, y, ending))
    };
    let activity = |sheet: &mut Sheet, continued: bool, above: Option<&String>| {
        let words = match (two, continued) {
            (true, false) => "Your transactions",
            (true, true) => "Your transactions (continued)",
            (false, false) => "ACCOUNT ACTIVITY",
            (false, true) => "ACCOUNT ACTIVITY (CONTINUED)",
        };
        let y = sheet.down(2_000);
        sheet.put(LEFT, y, if unknown { "Releve" } else { words });
        let card = above.and_then(|ending| card_heading(sheet, Some(ending)));
        column_header(sheet, shape, unknown);
        card
    };
    if report {
        report_title(&mut sheet, plan);
        report_total = category_summary(&mut sheet, plan, &entries);
        if entries.is_empty() {
            column_header(&mut sheet, shape, unknown);
        }
    } else {
        let (ending_drawn, balance) = page_top(&mut sheet, plan, &ending, other_ending, new);
        account = ending_drawn;
        summary = card_summary(&mut sheet, plan, &entries, previous);
        summary.new = balance.or(summary.new);
        if one {
            slip(&mut sheet, plan, &ending, new);
        }
        activity(&mut sheet, false, None);
    }

    let set_aside = std::cell::RefCell::new(Vec::new());
    let points = |sheet: &mut Sheet| {
        if one && has(plan, Trait::Points) {
            set_aside.borrow_mut().extend(points_table(sheet, plan));
        }
    };
    let turn_page = |sheet: &mut Sheet, above: Option<&String>| {
        if two {
            let y = sheet.down(PITCH);
            sheet.put(42_000, y, "(continued on next page)");
            if sheet.pages.len() == 1 {
                slip(sheet, plan, &ending, new);
            }
        }
        points(sheet);
        sheet.page();
        if report {
            report_title(sheet, plan);
            column_header(sheet, shape, unknown);
            None
        } else {
            let y = sheet.y;
            account_line(sheet, plan, y, &ending);
            activity(sheet, true, above)
        }
    };
    let next_page = |sheet: &mut Sheet| {
        turn_page(sheet, None);
    };

    let mut lines = Vec::new();
    let mut card: Option<Drawn<String>> = None;
    let mut block: Vec<Entry> = Vec::new();
    let mut blocks = 0;
    let mut close = |sheet: &mut Sheet, block: &mut Vec<Entry>| {
        if one {
            period_total(sheet, plan, block);
        } else if !block.is_empty() {
            block_total(sheet, plan, block, blocks == 0 && flawed(Flaw::BlockTotalWrong));
            blocks += 1;
        }
        block.clear();
    };
    for (index, e) in entries.iter().enumerate() {
        let starts = block.last().is_none_or(|last| last.group != e.group);
        if starts {
            close(&mut sheet, &mut block);
        }
        if sheet.y > bottom(plan) {
            next_page(&mut sheet);
        }
        if starts {
            match shape {
                Shape::TwoDateCard if e.group > 1 && has(plan, Trait::CardAbove) => {
                    card = turn_page(&mut sheet, e.card.as_ref());
                }
                Shape::TwoDateCard if e.group > 0 => card = card_heading(&mut sheet, e.card.as_ref()),
                Shape::TwoDateCard => {}
                Shape::OneDateCard => {
                    if e.group == 1 && has(plan, Trait::PointsAbove) {
                        set_aside.borrow_mut().extend(points_table(&mut sheet, plan));
                    }
                    let y = sheet.down(PITCH);
                    let (first, second, _) = SECTIONS[e.group];
                    sheet.put(DESCRIPTION_ONE, y, if plan.seed.is_multiple_of(2) { first } else { second });
                }
                Shape::CardYearReport => {
                    let y = sheet.down(PITCH);
                    sheet.put(LEFT, y, CATEGORIES[e.group]);
                    column_header(&mut sheet, shape, unknown);
                }
            }
        }
        if e.card.is_some() && card.is_none() {
            let y = sheet.down(PITCH);
            sheet.put(LEFT, y, "Card ending in");
            card = Some(sheet.put(12_000, y, CARD_ENDINGS[0]));
        }
        let mut line = draw_line(&mut sheet, plan, index, e, &next_page);
        line.card = e.card.as_ref().and(card.clone());
        lines.push(line);
        block.push(e.clone());
        let after_purchase = e.kind == "Purchase" && entries.iter().position(|x| x.kind == "Purchase") == Some(index);
        if flawed(Flaw::StrayAmount) && after_purchase {
            let y = sheet.down(PITCH);
            sheet.amount(plan, amount_right(shape), y, &Money::new(shape, 1_234, false), 1_234);
        }
    }
    close(&mut sheet, &mut block);

    if !report {
        closing_sections(&mut sheet, plan);
        if two && sheet.pages.len() == 1 {
            slip(&mut sheet, plan, &ending, new);
        }
    }
    points(&mut sheet);
    if one {
        let pages = sheet.pages.len();
        for (n, page) in sheet.pages.iter_mut().enumerate() {
            let mut footer = Sheet { pages: vec![std::mem::take(page)], y: 0 };
            footer.put(LEFT_ONE, FOOTER, HOLDER);
            footer.put(24_000, FOOTER, &format!("Page {} of {pages}", n + 1));
            footer.put(40_000, FOOTER, &format!("Statement Date: {}", slashed(plan.closing)));
            *page = footer.pages.remove(0);
        }
    }
    if flawed(Flaw::PageWithoutHeader) {
        headerless_page(&mut sheet, plan);
    }
    if flawed(Flaw::TwoLayouts) {
        second_layout(&mut sheet, plan);
    }
    let period = if report {
        [(plan.closing.0, 1, 1), (plan.closing.0, 12, 31)]
    } else {
        [start(shape, plan.closing), plan.closing]
    };
    let truth = Truth {
        lines,
        totals: summary.totals,
        report_total,
        previous: summary.previous,
        new: summary.new,
        period,
        account,
        set_aside: set_aside.into_inner(),
    };
    (sheet.pages, truth)
}

/// A page of notes under an image, as the back of a statement may be printed.
fn notes_page(words: &str) -> Vec<Item> {
    let mut sheet = Sheet { pages: vec![Vec::new()], y: 0 };
    sheet.put(LEFT, 77_000, "SYNTHETIC - INVENTED DATA");
    sheet.put(LEFT, 10_000, words);
    let mut page = sheet.pages.remove(0);
    page.push(Item::Image([0, 0, PAGE_W, PAGE_H]));
    page
}

/// Changes to how the pages are drawn that leave what they say alone.
fn restyle(plan: &Plan, pages: &mut [Vec<Item>]) {
    let mut rng = SplitMix(plan.seed ^ 0x5EED);
    for items in pages.iter_mut() {
        let mut out = Vec::new();
        for item in items.drain(..) {
            let Item::Text(t) = item else {
                out.push(item);
                continue;
            };
            if has(plan, Trait::Tight) && t.text.contains(' ') {
                out.extend(tight(&t));
                continue;
            }
            if has(plan, Trait::Tracked) && t.text.len() <= 12 && !t.text.contains(' ') {
                out.extend(spread(&t, 1, TRACKING));
                continue;
            }
            if has(plan, Trait::Overprint) {
                // A bold faked by printing again, 0.3 pt to the right: whole, or in two runs.
                let copy = Text { x: t.x + 30, ..t.clone() };
                let runs = if plan.seed.is_multiple_of(2) { copy.text.len() } else { copy.text.len().div_ceil(2) };
                out.extend(split(&copy, runs.max(1)));
            }
            if has(plan, Trait::SplitRuns) {
                out.extend(split(&t, 3));
            } else {
                out.push(Item::Text(t));
            }
        }
        if has(plan, Trait::OutOfOrderText) {
            for i in (1..out.len()).rev() {
                out.swap(i, rng.below(i as u64 + 1) as usize);
            }
        }
        if has(plan, Trait::SideText) {
            for (baseline, text) in [(30_000, "01/15 $999.00 SIDE NOTE"), (60_000, "02/02 12.00")] {
                let side =
                    Text { x: 60_800, baseline, text: text.into(), font: Font::Plain, size: SIZE, mode: 0, side: true };
                out.push(Item::Text(side));
            }
        }
        if has(plan, Trait::BackgroundImage) {
            out.insert(0, Item::Image([0, 0, PAGE_W, PAGE_H]));
        }
        *items = out;
    }
}

/// Gaps as shares of the character height, which is 8.33 pt: between words 0.2, between letters 0.11.
const WORD_GAP: i32 = 166;
const TRACKING: i32 = 90;

fn split(t: &Text, size: usize) -> Vec<Item> {
    spread(t, size, 0)
}

/// The text in pieces of `size` characters, each `gap` further right than it would be.
fn spread(t: &Text, size: usize, gap: i32) -> Vec<Item> {
    let mut x = t.x;
    let chars: Vec<char> = t.text.chars().collect();
    chars
        .chunks(size)
        .map(|chunk| {
            let text: String = chunk.iter().collect();
            let item = Text { x, text: text.clone(), ..t.clone() };
            x += width_at(&text, t.font, t.size) + gap;
            Item::Text(item)
        })
        .collect()
}

/// The words alone, set a narrow gap apart.
fn tight(t: &Text) -> Vec<Item> {
    let mut x = t.x;
    t.text
        .split_whitespace()
        .map(|word| {
            let item = Text { x, text: word.to_owned(), ..t.clone() };
            x += width_at(word, t.font, t.size) + WORD_GAP * t.size / SIZE;
            Item::Text(item)
        })
        .collect()
}

fn hide(flaws: &[Flaw], pages: &mut [Vec<Item>]) {
    for flaw in flaws {
        for items in pages.iter_mut() {
            match flaw {
                Flaw::NoText => items.retain(|i| !matches!(i, Item::Text(_))),
                Flaw::HiddenText(Hiding::UnderImage) => items.push(Item::Image([0, 0, PAGE_W, PAGE_H])),
                Flaw::HiddenText(how) => {
                    for item in items.iter_mut() {
                        if let Item::Text(t) = item {
                            match how {
                                Hiding::Invisible => t.mode = 3,
                                Hiding::ClipOnly => t.mode = 7,
                                _ => t.x += 2 * PAGE_W,
                            }
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

/// Makes the statement a plan describes.
///
/// # Panics
/// On a flaw that does not fit the shape.
pub fn make(plan: &Plan) -> Made {
    finish(plan, None)
}

/// One line of a one-date card statement that the caller gives: the day it was made, the words
/// printed for it, and its amount, positive for a purchase and negative for a payment or a credit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Charge {
    pub day: (i32, u8, u8),
    pub text: String,
    pub cents: i64,
}

/// A one-date card statement closing on `closing` (its period is the 31 days that end there), for the
/// card ending `ending`, that opens with `opening` owed and holds exactly these lines, in this order.
pub fn statement_of(seed: u64, closing: (i32, u8, u8), ending: u16, opening: i64, charges: &[Charge]) -> Made {
    let plan = Plan {
        shape: Shape::OneDateCard,
        seed,
        closing,
        lines: charges.len(),
        flaws: vec![],
        traits: vec![Trait::Chained(ending, opening)],
    };
    let mut given: Vec<Entry> = charges
        .iter()
        .map(|c| Entry {
            kind: if c.cents < 0 { "PaymentOrCredit" } else { "Purchase" },
            made: Some(c.day),
            posted: None,
            description: vec![(c.text.clone(), 0)],
            cents: c.cents,
            reference: None,
            code: None,
            card: None,
            // Printed in its section: the payments first, then the purchases.
            group: usize::from(c.cents >= 0),
        })
        .collect();
    given.sort_by_key(|e| e.group);
    finish(&plan, Some(given))
}

/// The first day of the period that [`statement_of`] prints for a closing day.
pub fn period_start(closing: (i32, u8, u8)) -> (i32, u8, u8) {
    start(Shape::OneDateCard, closing)
}

fn finish(plan: &Plan, given: Option<Vec<Entry>>) -> Made {
    for flaw in &plan.flaws {
        assert!(fits(plan.shape, flaw), "{flaw:?} does not fit {:?}", plan.shape);
    }
    let (mut pages, truth) = draw(plan, given);
    restyle(plan, &mut pages);
    hide(&plan.flaws, &mut pages);
    for t in &plan.traits {
        if let Trait::PageDropped(n) = t {
            if *n < pages.len() {
                pages.remove(*n);
            }
        }
    }
    if has(plan, Trait::NotesPage) {
        pages.push(notes_page("Invented notes on how charges are worked out."));
    }
    if plan.flaws.contains(&Flaw::HiddenNotes) {
        pages.push(notes_page("Invented notes: interest is charged after 25 days."));
    }
    let rotate = plan.traits.iter().find_map(|t| match t {
        Trait::Rotated(degrees) => Some(*degrees),
        _ => None,
    });
    let frame = Frame { rotate: rotate.unwrap_or(0), crop: has(plan, Trait::CropBox) };
    let mut bytes = pdf::write(&pages, frame);
    if plan.flaws.contains(&Flaw::Truncated) {
        bytes.truncate(100);
    }
    Made { pdf: bytes, truth }
}

/// The yearly report of the charges of these statements, in the order given: each line with the day
/// it was made, printed as its posting day too where a statement prints none.
pub fn report_of(statements: &[&Truth], year: i32, seed: u64) -> Made {
    let plan = Plan { shape: Shape::CardYearReport, seed, closing: (year, 12, 31), lines: 0, flaws: vec![], traits: vec![] };
    let mut kept: Vec<Entry> = statements
        .iter()
        .flat_map(|t| &t.lines)
        .filter_map(|line| {
            let made = line.made.as_ref()?.value;
            let cents = line.cents.value;
            Some(Entry {
                kind: if cents < 0 { "PaymentOrCredit" } else { "Purchase" },
                made: Some(made),
                posted: Some(line.posted.as_ref().map_or(made, |d| d.value)),
                description: line.description.iter().take(1).map(|d| (d.value.clone(), 0)).collect(),
                cents,
                reference: None,
                code: None,
                card: None,
                group: 0,
            })
        })
        .collect();
    for (i, e) in kept.iter_mut().enumerate() {
        e.group = i % CATEGORIES.len();
    }
    kept.sort_by_key(|e| e.group);
    let (pages, truth) = draw(&plan, Some(kept));
    Made { pdf: pdf::write(&pages, Frame { rotate: 0, crop: false }), truth }
}
