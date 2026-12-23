//! Invented card statements with their truth. Deterministic: the same [`Plan`] gives the same bytes on
//! every system. Never depends on the reader, so its totals are an independent check.
//!
//! Every merchant, account ending, amount and position here is invented. Label wording and which totals
//! exist are typed by hand to match the reader's lists.
mod pdf;

use pdf::{area, width, Font, Frame, Item, Text, PAGE_H, PAGE_W};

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
        Flaw::LabelMissing(p) | Flaw::LabelConflict(p) => !report || *p == Printed::Total,
        _ => true,
    }
}

/// The files kept in `fixtures/synthetic/`.
pub fn committed() -> Vec<(&'static str, Plan)> {
    use Shape::{CardYearReport, OneDateCard, TwoDateCard};
    let ordinary = |shape, seed| Plan { shape, seed, closing: (2025, 6, 20), lines: 9, flaws: vec![], traits: vec![] };
    let turn = |shape, seed| Plan {
        shape,
        seed,
        closing: (2025, 1, 10),
        lines: 90,
        flaws: vec![],
        traits: vec![Trait::YearTurn, Trait::Wrapped, Trait::Credits, Trait::FeeNoReference, Trait::RepeatedCharge],
    };
    vec![
        ("two-date-card-ordinary.pdf", ordinary(TwoDateCard, 1)),
        ("two-date-card-year-turn.pdf", turn(TwoDateCard, 2)),
        ("one-date-card-ordinary.pdf", ordinary(OneDateCard, 3)),
        ("one-date-card-year-turn.pdf", turn(OneDateCard, 4)),
        ("card-year-report-ordinary.pdf", ordinary(CardYearReport, 5)),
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
    number: String,
    minus_after: bool,
}

impl Money {
    /// The two-date card prints a trailing minus; the others a leading one.
    fn new(shape: Shape, cents: i64, dollar: bool) -> Money {
        let negative = cents < 0;
        let trailing = shape == Shape::TwoDateCard;
        Money { minus_before: negative && !trailing, plus: false, dollar, number: digits(cents), minus_after: negative && trailing }
    }
}

#[derive(Clone)]
struct Entry {
    kind: &'static str,
    made: Option<(i32, u8, u8)>,
    posted: Option<(i32, u8, u8)>,
    description: Vec<String>,
    cents: i64,
    reference: Option<String>,
    code: Option<String>,
    card: Option<String>,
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
const CARD_ENDING: &str = "7788";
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
    Entry { kind, made: Some(made), posted, description: vec![text], cents, reference, code: None, card: None }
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

/// The statement's lines: the base lines, then those the traits add.
fn entries(plan: &Plan, rng: &mut SplitMix) -> Vec<Entry> {
    if has(plan, Trait::NoActivity) {
        return Vec::new();
    }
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
    if has(plan, Trait::YearTurn) {
        let date = civil(days(plan.closing) - 20);
        let posted = (plan.shape == Shape::TwoDateCard).then_some(date);
        out.push(Entry { made: Some(date), posted, ..purchase(plan, rng) });
    }
    if has(plan, Trait::LeapDay) {
        let date = (plan.closing.0, 2, 29);
        let posted = (plan.shape == Shape::TwoDateCard).then_some(date);
        out.push(Entry { made: Some(date), posted, ..purchase(plan, rng) });
    }
    if has(plan, Trait::Credits) {
        out.push(payment(plan, rng));
        out.push(credit(plan, rng));
    }
    if has(plan, Trait::ReturnedPayment) {
        out.push(entry(plan, rng, "Payment", "RETURNED PAYMENT".into(), 5_000, None));
    }
    if has(plan, Trait::FeeNoReference) {
        out.push(Entry { reference: None, ..fee(plan, rng) });
    }
    if has(plan, Trait::UndatedFee) && plan.shape == Shape::OneDateCard {
        out.push(Entry { made: None, ..fee(plan, rng) });
    }
    if has(plan, Trait::Interest) {
        let text = if plan.shape == Shape::OneDateCard { "PURCHASE INTEREST CHARGE" } else { "FINANCE CHARGE ON PURCHASES" };
        out.push(entry(plan, rng, "Interest", text.into(), 1_234, None));
    }
    if has(plan, Trait::RepeatedCharge) {
        if let Some(first) = out.first().cloned() {
            out.push(first);
        }
    }
    if let Some(first) = out.first_mut() {
        if has(plan, Trait::Wrapped) || has(plan, Trait::WrapAcrossPages) {
            first.description.push("INVENTED DETAIL RATE 1.25".into());
        }
        if has(plan, Trait::LineEndHyphen) {
            first.description = vec!["INVENTED LINE BROKEN AT A HY-".into(), "PHEN IN THE NAME".into()];
        }
    }
    if has(plan, Trait::MerchantCode) {
        for e in out.iter_mut().filter(|e| e.kind == "Purchase") {
            e.code = Some(format!("{:04}", 5_000 + rng.below(1_000)));
        }
    }
    if plan.shape == Shape::OneDateCard {
        // Printed by section.
        out.sort_by_key(|e| SECTIONS.iter().position(|(_, kind)| *kind == e.kind));
    }
    if has(plan, Trait::CardHeading) {
        // Every line below the first purchase belongs to the named card.
        let first = out.iter().position(|e| e.kind == "Purchase").unwrap_or(0);
        for e in out.iter_mut().skip(first + 1) {
            e.card = Some(CARD_ENDING.into());
        }
    }
    out
}

const SECTIONS: [(&str, &str); 4] = [
    ("PAYMENTS AND OTHER CREDITS", "PaymentOrCredit"),
    ("PURCHASE", "Purchase"),
    ("FEES CHARGED", "Fee"),
    ("INTEREST CHARGED", "Interest"),
];

// Column positions, in hundredths of a point.
const LEFT: i32 = 3_600;
const AMOUNT_RIGHT: i32 = 57_000;
const POSTED_TWO: i32 = 9_000;
const REFERENCE: i32 = 13_500;
const DESCRIPTION_TWO: i32 = 23_000;
const DESCRIPTION_ONE: i32 = 13_000;
const POSTED_REPORT: i32 = 14_000;
const DESCRIPTION_REPORT: i32 = 24_000;
const PITCH: i32 = 1_400;
const WRAP_PITCH: i32 = 1_100;
const LAST_ROW: i32 = 72_000;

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

    fn text(&mut self, x: i32, baseline: i32, text: &str, font: Font) {
        let item = Text { x, baseline, text: text.to_owned(), font, mode: 0, side: false };
        self.pages.last_mut().expect("a page is open").push(Item::Text(item));
    }

    fn put(&mut self, x: i32, baseline: i32, text: &str) -> Drawn<String> {
        self.text(x, baseline, text, Font::Plain);
        let area = area(x, baseline, width(text, Font::Plain));
        Drawn { value: text.to_owned(), text: text.to_owned(), page: self.number(), area }
    }

    /// Draws an amount so that it ends at `right`.
    fn money(&mut self, plan: &Plan, right: i32, baseline: i32, money: &Money, minus: Font) -> (String, [i32; 4]) {
        let spaced = money.dollar && !money.plus && has(plan, Trait::SpacedDollar);
        let hanging = if has(plan, Trait::HangingMinus) { 300 } else { 0 };
        let mut parts: Vec<(String, Font, i32)> = Vec::new(); // text, font, gap before
        if money.minus_before {
            parts.push(("-".into(), minus, 0));
        }
        let after_minus = if money.minus_before { hanging } else { 0 };
        if money.plus {
            parts.push(("+".into(), Font::Plain, 0));
        }
        let dollar = if money.dollar { "$" } else { "" };
        if spaced {
            parts.push(("$".into(), Font::Plain, if money.minus_before { 300 } else { 0 }));
            parts.push((money.number.clone(), Font::Plain, 400));
        } else {
            parts.push((format!("{dollar}{}", money.number), Font::Plain, after_minus));
        }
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
            self.text(x, baseline, &text, font);
            x += width(&text, font);
            match font {
                Font::Minus => printed.push('\u{2212}'),
                Font::Unmapped => printed.push('\u{FFFD}'),
                Font::Plain => printed += &text,
            }
        }
        (printed, area(left, baseline, total))
    }

    fn amount(&mut self, plan: &Plan, right: i32, baseline: i32, money: &Money, cents: i64) -> Drawn<i64> {
        let minus = if has(plan, Trait::MinusSign) { Font::Minus } else { Font::Plain };
        let (text, area) = self.money(plan, right, baseline, money, minus);
        Drawn { value: cents, text, page: self.number(), area }
    }
}

fn column_header(sheet: &mut Sheet, shape: Shape, unknown: bool) {
    let y = sheet.down(2_000);
    let columns: &[(i32, &str)] = match shape {
        Shape::TwoDateCard => {
            &[(LEFT, "Trans Date"), (POSTED_TWO, "Post Date"), (REFERENCE, "Reference Number"), (DESCRIPTION_TWO, "Description")]
        }
        Shape::OneDateCard => &[(LEFT, "Transaction"), (DESCRIPTION_ONE, "Merchant Name or Transaction Description")],
        Shape::CardYearReport => {
            &[(LEFT, "Transaction Date"), (POSTED_REPORT, "Posted Date"), (DESCRIPTION_REPORT, "Description")]
        }
    };
    for (x, title) in columns {
        sheet.put(*x, y, if unknown { "Colonne" } else { title });
    }
    let amount = match shape {
        Shape::OneDateCard => "$ Amount",
        _ => "Amount",
    };
    let amount = if unknown { "Somme" } else { amount };
    sheet.put(AMOUNT_RIGHT - width(amount, Font::Plain), y, amount);
}

/// The account line, on every page of a card statement.
fn account_line(sheet: &mut Sheet, plan: &Plan, ending: &str) -> Option<Drawn<String>> {
    if plan.flaws.contains(&Flaw::LabelMissing(Printed::Account)) {
        return None;
    }
    let y = sheet.down(1_400);
    let label = match plan.shape {
        _ if plan.flaws.contains(&Flaw::UnknownLayout) => "Compte",
        Shape::TwoDateCard => "Account #",
        _ => "Account Number:",
    };
    sheet.put(LEFT, y, label);
    sheet.put(13_000, y, "XXXX XXXX XXXX");
    Some(sheet.put(22_000, y, ending))
}

struct Sums {
    by_kind: Vec<(&'static str, i64)>,
    all: i64,
}

fn sums(entries: &[Entry], kinds: &[&'static str]) -> Sums {
    let of = |kind: &str| entries.iter().filter(|e| e.kind == kind).map(|e| e.cents).sum::<i64>();
    Sums { by_kind: kinds.iter().map(|k| (*k, of(k))).collect(), all: entries.iter().map(|e| e.cents).sum() }
}

/// The label of each total a card statement always prints.
fn total_labels(shape: Shape) -> &'static [(&'static str, &'static str)] {
    match shape {
        Shape::TwoDateCard => &[
            ("Payments", "Payment"),
            ("Credits", "Credit"),
            ("Purchases", "Purchase"),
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

fn summary_money(sheet: &mut Sheet, plan: &Plan, label: &str, money: Money, cents: i64) -> Drawn<i64> {
    let y = sheet.down(1_300);
    let unknown = plan.flaws.contains(&Flaw::UnknownLayout);
    sheet.put(LEFT, y, if unknown { "Ligne" } else { label });
    sheet.amount(plan, VALUE_RIGHT, y, &money, cents)
}

fn closing_line(sheet: &mut Sheet, plan: &Plan, closing: (i32, u8, u8)) {
    let y = sheet.down(1_300);
    let unknown = plan.flaws.contains(&Flaw::UnknownLayout);
    if plan.shape == Shape::TwoDateCard {
        sheet.put(LEFT, y, if unknown { "Ligne" } else { "Statement closing date" });
        sheet.put(20_000, y, &slashed(closing));
    } else {
        sheet.put(LEFT, y, if unknown { "Ligne" } else { "Opening/Closing Date" });
        let opening = start(plan.shape, plan.closing);
        sheet.put(20_000, y, &format!("{} - {}", slashed(opening), slashed(closing)));
    }
}

struct Summary {
    totals: Vec<(&'static str, Drawn<i64>)>,
    previous: Option<Drawn<i64>>,
    new: Option<Drawn<i64>>,
}

fn card_summary(sheet: &mut Sheet, plan: &Plan, sums: &Sums, previous: i64) -> Summary {
    let shape = plan.shape;
    let missing = |p| plan.flaws.contains(&Flaw::LabelMissing(p));
    let conflict = |p| plan.flaws.contains(&Flaw::LabelConflict(p));
    let new = previous + sums.all;
    let (previous_label, new_label) = match shape {
        Shape::TwoDateCard => ("Previous balance", "New balance"),
        _ => ("Previous Balance", "New Balance"),
    };
    if !missing(Printed::Closing) {
        closing_line(sheet, plan, plan.closing);
    }
    if conflict(Printed::Closing) {
        closing_line(sheet, plan, civil(days(plan.closing) + 1));
    }
    let balance = |cents| Money::new(shape, cents, true);
    let mut out = Summary { totals: Vec::new(), previous: None, new: None };
    if !missing(Printed::PreviousBalance) {
        out.previous = Some(summary_money(sheet, plan, previous_label, balance(previous), previous));
    }
    if conflict(Printed::PreviousBalance) {
        summary_money(sheet, plan, previous_label, balance(previous + 1), previous + 1);
    }
    for &(label, kind) in total_labels(shape) {
        let sum = sums.by_kind.iter().find(|(k, _)| *k == kind).map_or(0, |(_, v)| *v);
        // The two-date card prints payments and credits without their sign.
        let unsigned = shape == Shape::TwoDateCard && (kind == "Payment" || kind == "Credit");
        let mut cents = if unsigned { -sum } else { sum };
        if kind == "Purchase" && plan.flaws.contains(&Flaw::SectionTotalWrong) {
            cents += 1;
        }
        let mut money = Money::new(shape, cents, true);
        money.plus = shape == Shape::OneDateCard && cents > 0 && kind != "PaymentOrCredit";
        if plan.flaws.contains(&Flaw::MinusMissing) && kind.starts_with(['P', 'C']) && kind != "Purchase" {
            money.minus_before = false;
            money.minus_after = false;
        }
        if kind == "Purchase" && missing(Printed::Total) {
            continue;
        }
        out.totals.push((kind, summary_money(sheet, plan, label, money.clone(), cents)));
        if kind == "Purchase" && conflict(Printed::Total) {
            summary_money(sheet, plan, label, balance(cents + 1), cents + 1);
        }
    }
    let shown = new + i64::from(plan.flaws.contains(&Flaw::NewBalanceWrong));
    if !missing(Printed::NewBalance) {
        out.new = Some(summary_money(sheet, plan, new_label, balance(shown), new));
    }
    if conflict(Printed::NewBalance) {
        summary_money(sheet, plan, new_label, balance(shown + 1), shown + 1);
    }
    out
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
    let early_at = usize::from(report);
    let date = |d: (i32, u8, u8)| if report { full(d) } else { short(d) };
    let mut made = e.made;
    let mut posted = e.posted;
    if index == early_at && flawed(Flaw::DateEarly) {
        let first = days(start(shape, plan.closing));
        match shape {
            Shape::TwoDateCard => (made, posted) = (Some(civil(first - 1)), Some(civil(first - 1))),
            Shape::OneDateCard => made = Some(civil(first - 61)),
            Shape::CardYearReport => (made, posted) = (Some(civil(first - 1)), Some(civil(first - 1))),
        }
    }
    let late_here = if report { index + 1 == plan.lines } else { index == 0 };
    if late_here && flawed(Flaw::DateLate) {
        let last = if report { (plan.closing.0, 12, 31) } else { plan.closing };
        let after = civil(days(last) + 1);
        made = made.map(|_| after);
        posted = posted.map(|_| after);
    }
    let posted_x = if report { POSTED_REPORT } else { POSTED_TWO };
    let description_x = match shape {
        Shape::TwoDateCard => DESCRIPTION_TWO,
        Shape::OneDateCard => DESCRIPTION_ONE,
        Shape::CardYearReport => DESCRIPTION_REPORT,
    };
    let dated = |target: &mut Sheet, x, truth: Option<(i32, u8, u8)>, shown: Option<(i32, u8, u8)>, bad: bool| {
        let mut text = date(shown?);
        if bad {
            text = if report { format!("Feb 30, {}", plan.closing.0) } else { "02/30".into() };
        }
        let drawn = target.put(x, y, &text);
        Some(Drawn { value: truth?, text: drawn.text, page: drawn.page, area: drawn.area })
    };
    let made = dated(target, LEFT, e.made, made, index == 0 && flawed(Flaw::BadDate));
    let posted = dated(target, posted_x, e.posted, posted, false);
    let reference = e.reference.as_ref().map(|r| target.put(REFERENCE, y, r));
    let mut description = vec![target.put(description_x, y, &e.description[0])];

    let mut cents = e.cents;
    if flawed(Flaw::LineOffByCent(index)) {
        cents += 1;
    }
    let mut money = Money::new(shape, cents, report);
    if has(plan, Trait::SpacedDollar) {
        money.dollar = true;
    }
    if flawed(Flaw::MinusMissing) {
        money.minus_before = false;
        money.minus_after = false;
    }
    let mut minus = if has(plan, Trait::MinusSign) { Font::Minus } else { Font::Plain };
    if index == 0 && flawed(Flaw::GuessedCharacter) {
        minus = Font::Unmapped;
        money.minus_after = shape == Shape::TwoDateCard;
        money.minus_before = !money.minus_after;
    }
    if index == 0 && flawed(Flaw::AmountUnreadable) {
        let at = money.number.len() - 1;
        money.number.replace_range(at.., "O");
    }
    let (text, amount_area) = target.money(plan, AMOUNT_RIGHT, y, &money, minus);
    let cents = Drawn { value: e.cents, text, page: target.number(), area: amount_area };
    if index == 0 && flawed(Flaw::AmountTwice) {
        // Ends inside the amount band, left of its header word.
        target.put(AMOUNT_RIGHT - 3_900 - width("1.00", Font::Plain), y, "1.00");
    }
    if has(plan, Trait::HiddenCopy) {
        let copy = format!("{}.99", index + 7);
        let item = Text { x: AMOUNT_RIGHT - 2_500, baseline: y, text: copy, font: Font::Plain, mode: 3, side: false };
        target.pages.last_mut().expect("a page is open").push(Item::Text(item));
    }
    let across = e.description.len() > 1 && has(plan, Trait::WrapAcrossPages);
    for more in e.description.iter().skip(1) {
        if across {
            wrap_break(target);
        }
        let y = target.down(WRAP_PITCH);
        description.push(target.put(description_x, y, more));
    }
    let merchant_code = e.code.as_ref().map(|code| {
        let y = target.down(WRAP_PITCH);
        target.put(description_x, y, "MCC:");
        target.put(description_x + 3_000, y, code)
    });
    TruthLine { kind: e.kind, made, posted, description, cents, reference, merchant_code, card: None }
}

/// A page with the column header and labels of another shape.
fn second_layout(sheet: &mut Sheet, plan: &Plan) {
    let other = if plan.shape == Shape::TwoDateCard { Shape::OneDateCard } else { Shape::TwoDateCard };
    let plan = Plan { shape: other, flaws: vec![], traits: vec![], ..plan.clone() };
    sheet.page();
    closing_line(sheet, &plan, plan.closing);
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
        date(sheet, LEFT, y);
        if plan.shape != Shape::OneDateCard {
            date(sheet, if plan.shape == Shape::TwoDateCard { POSTED_TWO } else { POSTED_REPORT }, y);
        }
        sheet.put(DESCRIPTION_REPORT, y, text);
        sheet.amount(plan, AMOUNT_RIGHT, y, &Money::new(plan.shape, cents, false), cents);
    }
}

/// What the page says after the lines: the end label, then sections that are not activity.
fn closing_sections(sheet: &mut Sheet, plan: &Plan) {
    let year = plan.closing.0;
    if plan.shape == Shape::OneDateCard {
        let y = sheet.down(PITCH);
        sheet.put(LEFT, y, &format!("{year} Totals Year-to-Date"));
        let y = sheet.down(PITCH);
        sheet.put(LEFT, y, &format!("Total fees charged in {year}"));
        sheet.put(30_000, y, "$35.00");
    }
    let y = sheet.down(PITCH);
    sheet.put(LEFT, y, "Interest Charge Calculation");
    let y = sheet.down(PITCH);
    sheet.put(LEFT, y, "Annual percentage rate 24.99%");
}

/// Draws the statement: the pages and what is true of them.
fn draw(plan: &Plan) -> (Vec<Vec<Item>>, Truth) {
    let mut rng = SplitMix(plan.seed);
    let shape = plan.shape;
    let report = shape == Shape::CardYearReport;
    let flawed = |f: Flaw| plan.flaws.contains(&f);
    let unknown = flawed(Flaw::UnknownLayout);
    let entries = entries(plan, &mut rng);
    let previous = if has(plan, Trait::CreditBalance) { -5_000 } else { OPENING_BALANCE };
    let ending = format!("{:04}", 1_000 + rng.below(9_000));
    let other_ending = if ending == "4321" { "8765" } else { "4321" };
    let kinds: Vec<&'static str> = total_labels(shape).iter().map(|(_, k)| *k).collect();
    let sums = sums(&entries, &kinds);

    let mut sheet = Sheet::default();
    sheet.page();
    let y = sheet.down(0);
    let title = match shape {
        _ if unknown => "Releve",
        Shape::TwoDateCard => "Card Statement",
        Shape::OneDateCard => "ACCOUNT ACTIVITY",
        Shape::CardYearReport => "Spending Report",
    };
    sheet.put(LEFT, y, title);

    let mut account = None;
    let mut summary = Summary { totals: Vec::new(), previous: None, new: None };
    let header: Box<dyn Fn(&mut Sheet)> = if report {
        // One seed in four prints no range, so the year comes from the first line.
        if plan.seed % 4 != 1 || !plan.flaws.is_empty() {
            let y = sheet.down(1_400);
            let year = plan.closing.0;
            sheet.put(LEFT, y, if unknown { "Periode" } else { "Date range" });
            sheet.put(13_000, y, &format!("{} to {}", full((year, 1, 1)), full((year, 12, 31))));
        }
        Box::new(move |sheet: &mut Sheet| column_header(sheet, shape, unknown))
    } else {
        account = account_line(&mut sheet, plan, &ending);
        if flawed(Flaw::LabelConflict(Printed::Account)) {
            account_line(&mut sheet, plan, other_ending);
        }
        summary = card_summary(&mut sheet, plan, &sums, previous);
        let (plan, ending) = (plan.clone(), ending.clone());
        Box::new(move |sheet: &mut Sheet| {
            account_line(sheet, &plan, &ending);
            column_header(sheet, shape, unknown);
        })
    };
    column_header(&mut sheet, shape, unknown);

    let next_page = |sheet: &mut Sheet| {
        sheet.page();
        header(sheet);
    };
    let mut lines = Vec::new();
    let mut section = "";
    let mut card: Option<Drawn<String>> = None;
    for (index, e) in entries.iter().enumerate() {
        if sheet.y > LAST_ROW - 6_000 {
            next_page(&mut sheet);
        }
        if shape == Shape::OneDateCard && e.kind != section {
            section = e.kind;
            let y = sheet.down(PITCH);
            let name = SECTIONS.iter().find(|(_, k)| *k == section).expect("every kind has a section").0;
            sheet.put(LEFT, y, name);
        }
        if e.card.is_some() && card.is_none() {
            let y = sheet.down(PITCH);
            sheet.put(LEFT, y, "Card ending in");
            card = Some(sheet.put(12_000, y, CARD_ENDING));
        }
        let mut line = draw_line(&mut sheet, plan, index, e, &next_page);
        line.card = e.card.as_ref().and(card.clone());
        lines.push(line);
        let after_purchase = e.kind == "Purchase" && entries.iter().position(|x| x.kind == "Purchase") == Some(index);
        if flawed(Flaw::StrayAmount) && after_purchase {
            let y = sheet.down(PITCH);
            sheet.amount(plan, AMOUNT_RIGHT, y, &Money::new(shape, 1_234, false), 1_234);
        }
    }

    if shape == Shape::OneDateCard {
        let y = sheet.down(PITCH);
        sheet.put(LEFT, y, "TOTAL FEES FOR THIS PERIOD");
        let fees = sums.by_kind.iter().find(|(k, _)| *k == "Fee").map_or(0, |(_, v)| *v);
        sheet.amount(plan, AMOUNT_RIGHT, y, &Money::new(shape, fees, true), fees);
    }
    let mut report_total = None;
    if report {
        let cents = sums.all + i64::from(flawed(Flaw::SectionTotalWrong));
        let label = if unknown { "Somme" } else { "Total" };
        if !flawed(Flaw::LabelMissing(Printed::Total)) {
            let y = sheet.down(PITCH);
            sheet.put(LEFT, y, label);
            report_total = Some(sheet.amount(plan, AMOUNT_RIGHT, y, &Money::new(shape, cents, true), sums.all));
        }
        if flawed(Flaw::LabelConflict(Printed::Total)) {
            let y = sheet.down(PITCH);
            sheet.put(LEFT, y, label);
            sheet.amount(plan, AMOUNT_RIGHT, y, &Money::new(shape, cents + 1, true), cents + 1);
        }
    } else {
        closing_sections(&mut sheet, plan);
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
    };
    (sheet.pages, truth)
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
                let side = Text { x: 59_500, baseline, text: text.into(), font: Font::Plain, mode: 0, side: true };
                out.push(Item::Text(side));
            }
        }
        if has(plan, Trait::BackgroundImage) {
            out.insert(0, Item::Image([0, 0, PAGE_W, PAGE_H]));
        }
        *items = out;
    }
}

fn split(t: &Text, size: usize) -> Vec<Item> {
    let mut x = t.x;
    let chars: Vec<char> = t.text.chars().collect();
    chars
        .chunks(size)
        .map(|chunk| {
            let text: String = chunk.iter().collect();
            let item = Text { x, text: text.clone(), ..t.clone() };
            x += width(&text, t.font);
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
    for flaw in &plan.flaws {
        assert!(fits(plan.shape, flaw), "{flaw:?} does not fit {:?}", plan.shape);
    }
    let (mut pages, truth) = draw(plan);
    restyle(plan, &mut pages);
    hide(&plan.flaws, &mut pages);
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
