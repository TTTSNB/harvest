//! Invented exports with their truth. The truth is written from the plan, never by reading the file.
//!
//! Every name, shop, handle, bank, id and amount here is invented. Headings and type words match the
//! readers' lists, typed again by hand.
use super::{civil, days, SplitMix, MERCHANTS, MONTHS};

pub type Day = (i32, u8, u8);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableShape {
    /// 19 or 22 columns.
    AppMonth(u8),
    /// 10, 15 or 41 columns.
    AppRunning(u8),
    AppList,
    BankList,
    CardList,
    PayList,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableTrait {
    Bom,
    Crlf,
    NoLastLineEnd,
    BreakInNote,
    QuotesInNote,
    Emoji,
    FormulaInNote,
    Fee,
    Tip,
    PaidByBank,
    PaidByCard,
    TransferOut,
    Hold,
    Pending,
    Conversion,
    ConversionAlone,
    ConversionTwoPartners,
    ZeroRow,
    NoId,
    RepeatedId,
    EqualRows,
    UnknownType,
    YearTurn,
    BlankLineAtEnd,
}

/// `n` counts the rows of transactions from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableFlaw {
    CutInRow,
    CutInQuote,
    CutAfterRow(usize),
    RowMissing(usize),
    AmountChanged(usize),
    IdsRounded,
    DatesReformatted,
    Windows1252,
    Semicolons,
    Tabs,
    BareQuote,
    ExtraCell(usize),
    UnknownStatus(usize),
    NetWrong(usize),
    HeadingRenamed,
    HeadingTwice,
    NoClosingRow,
}

#[derive(Debug, Clone)]
pub struct TablePlan {
    pub shape: TableShape,
    pub seed: u64,
    /// Ordinary transactions; the traits add more.
    pub lines: usize,
    pub traits: Vec<TableTrait>,
    pub flaws: Vec<TableFlaw>,
}

/// A line as the reader must give it. Money that leaves him is positive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableLine {
    /// The row in the file, as a spreadsheet numbers it.
    pub row: u32,
    /// The column of the amount cell, from 1.
    pub column: u32,
    pub kind: &'static str,
    pub made: Day,
    pub posted: Option<Day>,
    pub cents: i64,
    /// The amount cell as printed.
    pub text: String,
    pub id: Option<String>,
    pub description: Vec<String>,
    pub through: Option<String>,
    pub fee: Option<i64>,
}

/// One row of a transaction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRow {
    pub number: u32,
    pub day: Day,
    /// The amount cell with the sign it is printed with.
    pub printed: i64,
    pub set_aside: bool,
}

/// Balances are as stored: money he holds is negative.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TableTruth {
    pub lines: Vec<TableLine>,
    pub rows: Vec<TableRow>,
    pub previous: Option<i64>,
    pub new: Option<i64>,
    pub first_balance: Option<i64>,
    pub holder: Option<String>,
    /// The whole table as written, row 1 first.
    pub cells: Vec<Vec<String>>,
}

impl TableTruth {
    pub fn set_aside(&self) -> Vec<u32> {
        self.rows.iter().filter(|r| r.set_aside).map(|r| r.number).collect()
    }

    /// The first and last day of the lines.
    pub fn period(&self) -> Option<[Day; 2]> {
        let made = self.lines.iter().map(|l| l.made);
        Some([made.clone().min()?, made.max()?])
    }
}

pub struct TableMade {
    pub csv: Vec<u8>,
    /// The file before any flaw.
    pub truth: TableTruth,
}

pub fn fits_trait(shape: TableShape, t: TableTrait) -> bool {
    use TableShape::{AppList, AppMonth, AppRunning, BankList, CardList};
    use TableTrait as T;
    let month = matches!(shape, AppMonth(_));
    let running = matches!(shape, AppRunning(_));
    let list = shape == AppList;
    match t {
        T::Fee => month || list || shape == CardList || matches!(shape, AppRunning(15 | 41)),
        T::Tip => month,
        T::PaidByBank | T::PaidByCard => month || list,
        T::TransferOut => month || list || running,
        T::Hold | T::Pending | T::Conversion | T::ConversionAlone | T::ConversionTwoPartners => running,
        T::NoId => month || list || matches!(shape, AppRunning(15 | 41)),
        T::RepeatedId => month || list || matches!(shape, AppRunning(15 | 41)),
        T::UnknownType => !matches!(shape, BankList),
        T::Bom | T::Crlf | T::NoLastLineEnd | T::BlankLineAtEnd | T::ZeroRow | T::EqualRows | T::YearTurn => true,
        T::BreakInNote | T::QuotesInNote | T::Emoji | T::FormulaInNote => true,
    }
}

pub fn fits_flaw(shape: TableShape, flaw: TableFlaw) -> bool {
    use TableFlaw as F;
    use TableShape::{AppList, AppMonth, AppRunning};
    let month = matches!(shape, AppMonth(_));
    match flaw {
        F::IdsRounded | F::NoClosingRow => month,
        F::UnknownStatus(_) => month || shape == AppList || matches!(shape, AppRunning(_)),
        F::NetWrong(_) => shape == AppList || matches!(shape, AppRunning(15 | 41)),
        _ => true,
    }
}

/// The files kept in `fixtures/synthetic/`.
pub fn committed_tables() -> Vec<(&'static str, TablePlan)> {
    use TableShape::{AppList, AppMonth, AppRunning, BankList, CardList, PayList};
    use TableTrait as T;
    let plan = |shape, seed, traits: &[T]| TablePlan { shape, seed, lines: 9, traits: traits.to_vec(), flaws: vec![] };
    vec![
        ("app-month-ordinary.csv", plan(AppMonth(22), 11, &[T::Crlf, T::PaidByBank, T::TransferOut, T::Fee])),
        ("app-running-ordinary.csv", plan(AppRunning(41), 12, &[T::Bom, T::Fee, T::Hold, T::Pending, T::Conversion])),
        ("app-list-ordinary.csv", plan(AppList, 13, &[T::PaidByCard, T::Fee, T::TransferOut])),
        ("bank-list-ordinary.csv", plan(BankList, 14, &[])),
        ("card-list-ordinary.csv", plan(CardList, 15, &[T::Fee])),
        ("pay-list-ordinary.csv", plan(PayList, 16, &[T::Bom])),
    ]
}

const PEOPLE: [&str; 4] = ["Robin Sample", "Jordan Invented", "Casey Placeholder", "Alex Madeup"];
const HANDLE: &str = "pat-sample-7";
const PAYER_BANK: &str = "Invented Credit Union Personal Checking *1234";
const PAYER_CARD: &str = "Sample Rewards Card *9876";
const SAVINGS: &str = "Sample Savings *0000";
const HELD: &str = "Sample balance";
const OPENING: i64 = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum What {
    Payment,
    /// A purchase, a payment to the card or a return on a card; `Payment` elsewhere.
    CardPayment,
    Return,
    CardFee,
    Transfer,
    Hold,
    Release,
    Conversion,
    Unknown,
    Notice,
}

#[derive(Debug, Clone)]
struct Event {
    day: Day,
    time: (u8, u8, u8),
    what: What,
    /// Money that leaves him is positive. What the line itself says, without the fee.
    cents: i64,
    fee: i64,
    tip: i64,
    pending: bool,
    currency: &'static str,
    id: String,
    name: String,
    note: String,
    title: String,
    /// The account that paid, or the bank of a transfer.
    other: Option<String>,
}

fn has(plan: &TablePlan, t: TableTrait) -> bool {
    plan.traits.contains(&t)
}

fn pick<'a>(rng: &mut SplitMix, from: &[&'a str]) -> &'a str {
    from[rng.below(from.len() as u64) as usize]
}

fn id(shape: TableShape, rng: &mut SplitMix) -> String {
    match shape {
        TableShape::AppMonth(_) => format!("4{:09}{:09}", rng.below(1_000_000_000), 1 + 2 * rng.below(400_000_000)),
        _ => format!("{}XA{:06}QZ{:06}", 1 + rng.below(90), rng.below(1_000_000), rng.below(1_000_000)),
    }
}

/// The rows of transactions, in date order.
fn events(plan: &TablePlan) -> Vec<Event> {
    use TableTrait as T;
    let mut rng = SplitMix(plan.seed ^ 0x7AB1E);
    let shape = plan.shape;
    let turn = has(plan, T::YearTurn);
    let first = days(if turn { (2024, 12, 20) } else { (2025, 3, 1) });
    let base = |rng: &mut SplitMix, at: usize, what: What, cents: i64| {
        let shop = pick(rng, &MERCHANTS).to_owned();
        let person = pick(rng, &PEOPLE).to_owned();
        let name = if rng.below(2) == 0 { shop } else { person };
        Event {
            // Three transactions on each second day.
            day: civil(first + 2 * (at as i64 / 3)),
            time: (8 + (at % 12) as u8, rng.below(60) as u8, rng.below(60) as u8),
            what,
            cents,
            fee: 0,
            tip: 0,
            pending: false,
            currency: "USD",
            id: id(shape, rng),
            name,
            note: format!("Order {}", 100 + rng.below(900)),
            title: if rng.below(2) == 0 { String::new() } else { "Invented item".to_owned() },
            other: None,
        }
    };
    let amount = |rng: &mut SplitMix| 100 + rng.below(240_000) as i64;
    let mut out = Vec::new();
    // A purchase first, so there is always one for a trait to use.
    for i in 0..plan.lines.max(1) {
        let cents = amount(&mut rng);
        let (what, cents) = match (shape, i % 4) {
            (TableShape::CardList, 1) => (What::CardPayment, -cents),
            (TableShape::CardList, 2) => (What::Return, -cents),
            (TableShape::CardList, _) => (What::Payment, cents),
            (TableShape::PayList | TableShape::BankList, _) => (What::Payment, cents),
            (_, 1) => (What::Payment, -cents),
            _ => (What::Payment, cents),
        };
        let e = base(&mut rng, out.len(), what, cents);
        out.push(e);
    }
    let add = |out: &mut Vec<Event>, rng: &mut SplitMix, what: What, cents: i64, change: &dyn Fn(&mut Event)| {
        let mut e = base(rng, out.len(), what, cents);
        change(&mut e);
        out.push(e);
    };
    if let Some(first) = out.first_mut() {
        if has(plan, T::BreakInNote) {
            first.note = "First line\nsecond line".to_owned();
            first.title = first.note.clone();
        }
        if has(plan, T::QuotesInNote) {
            first.note = "The \"blue\" one, twice".to_owned();
            first.title = first.note.clone();
        }
        if has(plan, T::Emoji) {
            first.note = "\u{1F3E0}\u{1F917}".to_owned();
            first.title = first.note.clone();
        }
        if has(plan, T::FormulaInNote) {
            first.note = "=1+1".to_owned();
            first.title = first.note.clone();
        }
        if has(plan, T::Tip) {
            first.tip = 200;
        }
        if has(plan, T::Fee) && !matches!(shape, TableShape::CardList) {
            first.fee = 131;
        }
    }
    if has(plan, T::Fee) && shape == TableShape::CardList {
        add(&mut out, &mut rng, What::CardFee, 2_900, &|e| e.name = "Invented late fee".into());
    }
    if has(plan, T::PaidByBank) {
        let cents = amount(&mut rng);
        add(&mut out, &mut rng, What::Payment, cents, &|e| e.other = Some(PAYER_BANK.into()));
    }
    if has(plan, T::PaidByCard) {
        let cents = amount(&mut rng);
        add(&mut out, &mut rng, What::Payment, cents, &|e| e.other = Some(PAYER_CARD.into()));
    }
    if has(plan, T::TransferOut) {
        let cents = amount(&mut rng);
        let cents = if matches!(shape, TableShape::AppRunning(_)) { -cents } else { cents };
        add(&mut out, &mut rng, What::Transfer, cents, &|e| {
            e.other = Some(SAVINGS.into());
            (e.name, e.note, e.title) = Default::default();
        });
    }
    if has(plan, T::Hold) {
        let cents = amount(&mut rng);
        add(&mut out, &mut rng, What::Hold, cents, &|e| {
            (e.name, e.title) = Default::default();
            e.fee = if has(plan, T::Fee) { 57 } else { 0 };
        });
        add(&mut out, &mut rng, What::Release, -cents, &|e| (e.name, e.title) = Default::default());
    }
    if has(plan, T::Pending) {
        let cents = amount(&mut rng);
        add(&mut out, &mut rng, What::Payment, cents, &|e| {
            e.pending = true;
            e.fee = if has(plan, T::Fee) { 43 } else { 0 };
        });
    }
    for (wanted, partners) in [(T::Conversion, 1), (T::ConversionAlone, 0), (T::ConversionTwoPartners, 2)] {
        if !has(plan, wanted) {
            continue;
        }
        let cents = amount(&mut rng);
        let mut like = base(&mut rng, out.len(), What::Conversion, cents);
        (like.name, like.title) = Default::default();
        for n in 0..partners {
            let foreign = Event {
                what: What::Payment,
                currency: "EUR",
                cents: 900 + n,
                name: format!("Invented Shop Abroad {n}"),
                id: id(shape, &mut rng),
                ..like.clone()
            };
            out.push(foreign);
        }
        if partners > 0 {
            out.push(Event { currency: "EUR", cents: -900, id: id(shape, &mut rng), ..like.clone() });
        }
        out.push(like);
    }
    if has(plan, T::ZeroRow) {
        add(&mut out, &mut rng, What::Notice, 0, &|_| {});
    }
    if has(plan, T::UnknownType) {
        let cents = amount(&mut rng);
        add(&mut out, &mut rng, What::Unknown, cents, &|_| {});
    }
    if has(plan, T::RepeatedId) {
        let id = out[0].id.clone();
        let cents = amount(&mut rng);
        add(&mut out, &mut rng, What::Payment, cents, &|e| e.id = id.clone());
    }
    if has(plan, T::EqualRows) {
        let again = out[0].clone();
        out.insert(1, again);
    }
    if has(plan, T::NoId) {
        for e in &mut out {
            e.id = String::new();
        }
    }
    out
}

/// Commas by three, two decimals, no sign.
fn digits(cents: i64) -> String {
    super::digits(cents)
}

/// `-40.00` or `40.00`, the sign as given.
fn plain(cents: i64) -> String {
    format!("{}{}", if cents < 0 { "-" } else { "" }, digits(cents))
}

/// `$40.00` or `-$40.00`.
fn dollar(cents: i64) -> String {
    format!("{}${}", if cents < 0 { "-" } else { "" }, digits(cents))
}

/// `+ $40.00` or `- $40.00`.
fn spaced(cents: i64) -> String {
    format!("{} ${}", if cents < 0 { "-" } else { "+" }, digits(cents))
}

fn iso((y, m, d): Day) -> String {
    format!("{y}-{m:02}-{d:02}")
}

fn slashed((y, m, d): Day) -> String {
    format!("{m:02}/{d:02}/{y}")
}

fn written((y, m, d): Day) -> String {
    format!("{} {d:02}, {y}", MONTHS[usize::from(m - 1)])
}

fn clock((h, m, s): (u8, u8, u8)) -> String {
    format!("{h:02}:{m:02}:{s:02}")
}

const MONTH_19: &str = "|ID|Datetime|Type|Status|Note|From|To|Amount (total)|Amount (tip)|Amount (fee)|Funding Source|Destination|Beginning Balance|Ending Balance|Statement Period Sample Fees|Terminal Location|Year to Date Sample Fees|Disclaimer";
const MONTH_22: &str = "|ID|Datetime|Type|Status|Note|From|To|Amount (total)|Amount (tip)|Amount (tax)|Amount (fee)|Tax Rate|Tax Exempt|Funding Source|Destination|Beginning Balance|Ending Balance|Statement Period Sample Fees|Terminal Location|Year to Date Sample Fees|Disclaimer";
const RUNNING_10: &str = "Date|Time|TimeZone|Name|Type|Status|Currency|Amount|Receipt ID|Balance";
const RUNNING_15: &str = "Date|Time|TimeZone|Name|Type|Status|Currency|Amount|Fees|Total|Exchange Rate|Receipt ID|Balance|Transaction ID|Item Title";
const RUNNING_41: &str = "Date|Time|TimeZone|Name|Type|Status|Currency|Gross|Fee|Net|From Email Address|To Email Address|Transaction ID|Shipping Address|Address Status|Item Title|Item ID|Shipping and Handling |Insurance Amount|Sales Tax|Option 1 Name|Option 1 Value|Option 2 Name|Option 2 Value|Reference Txn ID|Invoice Number|Custom Number|Quantity|Receipt ID|Balance|Address Line 1|Address Line 2/District/Neighborhood|Town/City|State/Province/Region/County/Territory/Prefecture/Republic|Zip/Postal Code|Country|Contact Phone Number|Subject|Note|Country Code|Balance Impact";
const APP_LIST: &str = "Date|Transaction ID|Transaction Type|Currency|Amount|Fee|Net Amount|Asset Type|Asset Price|Asset Amount|Status|Notes|Name of sender/receiver|Account";
const BANK_LIST: &str = "Transaction Date|Transaction Description|Amount";
const CARD_LIST: &str = "Transaction Date|Post Date|Description|Category|Type|Amount|Memo";
const PAY_LIST: &str = "Date|Type|Description|Amount";

fn header(shape: TableShape) -> Vec<String> {
    let text = match shape {
        TableShape::AppMonth(19) => MONTH_19,
        TableShape::AppMonth(_) => MONTH_22,
        TableShape::AppRunning(10) => RUNNING_10,
        TableShape::AppRunning(15) => RUNNING_15,
        TableShape::AppRunning(_) => RUNNING_41,
        TableShape::AppList => APP_LIST,
        TableShape::BankList => BANK_LIST,
        TableShape::CardList => CARD_LIST,
        TableShape::PayList => PAY_LIST,
    };
    text.split('|').map(str::to_owned).collect()
}

/// The cells by heading; a heading not named stays blank.
fn row(header: &[String], values: &[(&str, String)]) -> Vec<String> {
    let mut cells = vec![String::new(); header.len()];
    for (name, value) in values {
        if let Some(at) = header.iter().position(|h| h == name) {
            cells[at].clone_from(value);
        }
    }
    cells
}

fn some(parts: &[&str]) -> Vec<String> {
    parts.iter().filter(|p| !p.trim().is_empty()).map(|p| (*p).to_owned()).collect()
}

/// Text that a trait put in: where a shape has no note, it stands in the name or the description.
fn odd(text: &str) -> bool {
    text == "=1+1" || text.contains(['\n', '"', '\u{1F3E0}'])
}

fn by_sign(cents: i64) -> &'static str {
    if cents < 0 {
        "Received"
    } else {
        "Paid"
    }
}

struct Book {
    truth: TableTruth,
    /// Money he holds, by currency.
    balance: Vec<(&'static str, i64)>,
}

impl Book {
    /// Moves a balance by money that leaves him, and gives what is left.
    fn spend(&mut self, currency: &'static str, cents: i64) -> i64 {
        if !self.balance.iter().any(|b| b.0 == currency) {
            self.balance.push((currency, if currency == "USD" { OPENING } else { 5_000 }));
        }
        let held = self.balance.iter_mut().find(|b| b.0 == currency).expect("just added");
        held.1 -= cents;
        held.1
    }
}

/// The table and its truth, from the rows of transactions.
#[allow(clippy::too_many_lines)]
fn render(plan: &TablePlan, events: &[Event], opening: i64) -> TableTruth {
    use TableShape::{AppList, AppMonth, AppRunning, BankList, CardList, PayList};
    let shape = plan.shape;
    let head = header(shape);
    let width = head.len();
    let column = |name: &str| head.iter().position(|h| h == name).map_or(0, |at| at as u32 + 1);
    let mut book = Book { truth: TableTruth::default(), balance: vec![("USD", opening)] };
    let mut rows: Vec<Vec<String>> = Vec::new();
    let month = matches!(shape, AppMonth(_));
    if month {
        let mut title = vec![String::new(); width];
        title[0] = format!("Account Statement - (@{HANDLE}) - March 5th 2025");
        rows.push(title);
        let mut activity = vec![String::new(); width];
        activity[0] = "Account Activity".to_owned();
        rows.push(activity);
        book.truth.holder = Some(HANDLE.to_owned());
    }
    rows.push(head.clone());
    if month {
        rows.push(row(&head, &[("Beginning Balance", dollar(opening))]));
        book.truth.previous = Some(-opening);
    }
    for e in events {
        let number = rows.len() as u32 + 1;
        let type_word = |payment: &str| -> String {
            match e.what {
                What::Unknown => "Invented Mystery Move".to_owned(),
                _ => payment.to_owned(),
            }
        };
        let status = |done: &str| if e.pending { "Pending".to_owned() } else { done.to_owned() };
        let zero = e.cents == 0 && e.fee == 0;
        let mut through = None;
        let mut fee_line = None;
        let mut kept_fee = None;
        let mut set_aside = zero;
        let kind: &'static str;
        let description: Vec<String>;
        let amount_column: u32;
        let cells: Vec<String>;
        let mut posted = None;
        let printed: i64;
        let mut id = (!e.id.is_empty()).then(|| e.id.clone());
        match shape {
            AppMonth(_) => {
                let transfer = e.what == What::Transfer;
                let type_word = type_word(if transfer { "Standard Transfer" } else { "Payment" });
                kind = match e.what {
                    What::Transfer => "Transfer",
                    What::Unknown => "Other",
                    _ => by_sign(e.cents),
                };
                printed = -e.cents;
                let out = e.cents > 0;
                let (from, to) = match (transfer, out) {
                    (true, _) => (String::new(), String::new()),
                    (false, true) => (format!("@{HANDLE}"), e.name.clone()),
                    (false, false) => (e.name.clone(), format!("@{HANDLE}")),
                };
                let note = if transfer { String::new() } else { e.note.clone() };
                let paid = e.other.clone().filter(|_| !transfer);
                let funding = if out && !transfer { paid.clone().unwrap_or_else(|| HELD.to_owned()) } else { String::new() };
                let destination = match (transfer, out) {
                    (true, _) => e.other.clone().unwrap_or_default(),
                    (false, false) => HELD.to_owned(),
                    (false, true) => String::new(),
                };
                through = paid.filter(|_| out);
                description = if transfer {
                    some(&[&type_word, &destination])
                } else {
                    some(&[if out { &to } else { &from }, &note])
                };
                kept_fee = (e.fee != 0).then_some(e.fee);
                if through.is_none() {
                    book.spend("USD", e.cents);
                }
                let negative = |cents: i64| if cents == 0 { String::new() } else { spaced(-cents) };
                cells = row(
                    &head,
                    &[
                        ("ID", e.id.clone()),
                        ("Datetime", format!("{}T{}", iso(e.day), clock(e.time))),
                        ("Type", type_word),
                        ("Status", if transfer { "Issued".into() } else { "Complete".into() }),
                        ("Note", note),
                        ("From", from),
                        ("To", to),
                        ("Amount (total)", spaced(printed)),
                        ("Amount (tip)", negative(e.tip)),
                        ("Amount (fee)", negative(e.fee)),
                        ("Funding Source", funding),
                        ("Destination", destination),
                    ],
                );
                amount_column = column("Amount (total)");
            }
            AppRunning(columns) => {
                let type_word = match e.what {
                    What::Transfer if e.day.2 % 2 == 0 => "General Card Deposit".to_owned(),
                    What::Transfer => "Bank Deposit to App Account".to_owned(),
                    What::Hold => "Account Hold for Open Authorization".to_owned(),
                    What::Release => "Reversal of General Account Hold".to_owned(),
                    What::Conversion => "General Currency Conversion".to_owned(),
                    _ => type_word("Express Checkout Payment"),
                };
                let partners: Vec<&Event> = events
                    .iter()
                    .filter(|p| p.currency != "USD" && p.cents > 0 && p.what == What::Payment)
                    .filter(|p| p.day == e.day && p.time == e.time)
                    .collect();
                let partner = (e.what == What::Conversion && partners.len() == 1).then(|| partners[0].name.clone());
                kind = match e.what {
                    What::Transfer => "Transfer",
                    What::Hold | What::Release => "Hold",
                    _ if e.pending => "Pending",
                    What::Unknown => "Other",
                    What::Conversion if partner.is_none() => "Other",
                    _ => by_sign(e.cents),
                };
                printed = -e.cents;
                let fee = -e.fee;
                let net = printed + fee;
                let left = book.spend(e.currency, -net);
                let title = if columns == 10 { String::new() } else { e.title.clone() };
                let name = if columns == 10 && odd(&e.title) { e.title.clone() } else { e.name.clone() };
                description = some(&[&name, partner.as_deref().unwrap_or(""), &title, &type_word]);
                set_aside = set_aside || e.currency != "USD";
                if columns == 10 {
                    id = None;
                }
                let (gross, fees, total) = match columns {
                    41 => ("Gross", "Fee", "Net"),
                    _ => ("Amount", "Fees", "Total"),
                };
                let mut values = vec![
                    ("Date", slashed(e.day)),
                    ("Time", clock(e.time)),
                    ("TimeZone", "PST".to_owned()),
                    ("Name", name.clone()),
                    ("Type", type_word.clone()),
                    ("Status", status("Completed")),
                    ("Currency", e.currency.to_owned()),
                    (gross, plain(printed)),
                    ("Item Title", title),
                    ("Balance", plain(left)),
                ];
                if columns != 10 {
                    values.push((fees, plain(fee)));
                    values.push((total, plain(net)));
                    values.push(("Transaction ID", e.id.clone()));
                }
                cells = row(&head, &values);
                amount_column = column(gross);
                if e.currency == "USD" {
                    book.truth.first_balance = book.truth.first_balance.or(Some(-left));
                    book.truth.new = Some(-left);
                }
                if fee != 0 {
                    fee_line = Some((column(fees), -fee, plain(fee)));
                }
            }
            AppList => {
                let transfer = e.what == What::Transfer;
                let notice = e.what == What::Notice;
                let type_word = match e.what {
                    What::Transfer => "Withdrawal".to_owned(),
                    What::Notice => "Account Notifications".to_owned(),
                    _ => type_word("P2P"),
                };
                kind = match e.what {
                    What::Transfer => "Transfer",
                    What::Unknown => "Other",
                    _ => by_sign(e.cents),
                };
                printed = -e.cents;
                let account = e.other.clone().map_or(HELD.to_owned(), |o| o.replace('*', ""));
                through = (account.len() > 5 && account.as_bytes()[account.len() - 5] == b' '
                    && account[account.len() - 4..].bytes().all(|b| b.is_ascii_digit()))
                .then(|| account.clone());
                let name = if transfer || notice { String::new() } else { e.name.clone() };
                let note = if transfer || notice { String::new() } else { e.note.clone() };
                description = some(&[&name, &note, &type_word]);
                cells = row(
                    &head,
                    &[
                        ("Date", format!("{} {} EST", iso(e.day), clock(e.time))),
                        ("Transaction ID", e.id.clone()),
                        ("Transaction Type", type_word),
                        ("Currency", "USD".into()),
                        ("Amount", dollar(printed)),
                        ("Fee", format!("${}", digits(e.fee))),
                        ("Net Amount", dollar(printed - e.fee)),
                        ("Status", "COMPLETE".into()),
                        ("Notes", note),
                        ("Name of sender/receiver", name),
                        ("Account", account),
                    ],
                );
                amount_column = column("Amount");
                if e.fee != 0 {
                    fee_line = Some((column("Fee"), e.fee, format!("${}", digits(e.fee))));
                }
            }
            BankList => {
                kind = by_sign(e.cents);
                printed = -e.cents;
                let text = if odd(&e.note) { e.note.clone() } else { e.name.clone() };
                description = some(&[&text]);
                // Zeros at the end are dropped.
                let mut amount = digits(printed);
                if amount.ends_with(".00") {
                    amount.truncate(amount.len() - 3);
                } else if amount.ends_with('0') {
                    amount.truncate(amount.len() - 1);
                }
                let sign = match printed {
                    n if n < 0 => "- ",
                    _ if e.day.2 % 2 == 0 => "+ ",
                    _ => "",
                };
                cells = row(
                    &head,
                    &[("Transaction Date", iso(e.day)), ("Transaction Description", text), ("Amount", format!("{sign}${amount}"))],
                );
                amount_column = column("Amount");
                id = None;
            }
            CardList => {
                let type_word = match e.what {
                    What::CardPayment => "Payment".to_owned(),
                    What::Return => "Return".to_owned(),
                    What::CardFee => "Fee".to_owned(),
                    _ => type_word("Sale"),
                };
                kind = match e.what {
                    What::CardPayment => "Payment",
                    What::Return => "Credit",
                    What::CardFee => "Fee",
                    What::Unknown => "Other",
                    _ => "Purchase",
                };
                printed = -e.cents;
                let text = if odd(&e.note) { e.note.clone() } else { e.name.clone() };
                description = some(&[&text]);
                let after = civil(days(e.day) + 1);
                posted = Some(after);
                cells = row(
                    &head,
                    &[
                        ("Transaction Date", slashed(e.day)),
                        ("Post Date", slashed(after)),
                        ("Description", text),
                        ("Category", "Shopping".into()),
                        ("Type", type_word),
                        ("Amount", plain(printed)),
                    ],
                );
                amount_column = column("Amount");
                id = None;
            }
            PayList => {
                let type_word = type_word("Payment");
                kind = match e.what {
                    What::Unknown => "Other",
                    _ => by_sign(e.cents),
                };
                printed = -e.cents;
                let text = if odd(&e.note) {
                    e.note.clone()
                } else {
                    format!("(Invented) - {}", 100_000_000 + u64::from(e.time.1) * 61 + u64::from(e.time.2))
                };
                description = some(&[&text]);
                cells = row(
                    &head,
                    &[("Date", written(e.day)), ("Type", type_word), ("Description", text), ("Amount", format!("{}0000", plain(printed)))],
                );
                amount_column = column("Amount");
                id = None;
            }
        }
        let text = cells[amount_column as usize - 1].clone();
        rows.push(cells);
        book.truth.rows.push(TableRow { number, day: e.day, printed, set_aside });
        if set_aside {
            continue;
        }
        let line = TableLine {
            row: number,
            column: amount_column,
            kind,
            made: e.day,
            posted,
            cents: e.cents,
            text,
            id,
            description,
            through,
            fee: kept_fee,
        };
        book.truth.lines.push(line.clone());
        if let Some((column, cents, text)) = fee_line {
            let kind = if matches!(line.kind, "Pending" | "Hold") { line.kind } else { "Fee" };
            book.truth.lines.push(TableLine { column, cents, text, kind, ..line });
        }
    }
    if month {
        let left = book.balance[0].1;
        let mut closing = row(&head, &[("Ending Balance", dollar(left)), ("Disclaimer", "Invented notice:\nread this\n- and this".into())]);
        if let Some(at) = head.iter().position(|h| h.starts_with("Statement Period")) {
            closing[at] = "$0.00".to_owned();
        }
        rows.push(closing);
        book.truth.new = Some(-left);
    }
    book.truth.cells = rows;
    book.truth
}

fn quoted(cell: &str, separator: char) -> String {
    if cell.contains([separator, '"', '\r', '\n']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_owned()
    }
}

/// The rows as a file, with the plan's mark and line ends.
fn write(plan: &TablePlan, rows: &[Vec<String>], separator: char) -> String {
    let end = if has(plan, TableTrait::Crlf) { "\r\n" } else { "\n" };
    let mut out = String::new();
    if has(plan, TableTrait::Bom) {
        out.push('\u{FEFF}');
    }
    let lines: Vec<String> =
        rows.iter().map(|r| r.iter().map(|c| quoted(c, separator)).collect::<Vec<_>>().join(&separator.to_string())).collect();
    out += &lines.join(end);
    if !has(plan, TableTrait::NoLastLineEnd) {
        out += end;
    }
    if has(plan, TableTrait::BlankLineAtEnd) {
        out += end;
    }
    out
}

/// The amount one dollar further from zero, in the same form.
fn one_more(cell: &str) -> String {
    let start = cell.find(|c: char| c.is_ascii_digit()).unwrap_or(0);
    let end = cell.find('.').unwrap_or(cell.len());
    let whole: i64 = cell[start..end].replace(',', "").parse().unwrap_or(0);
    let grown = digits((whole + 1) * 100);
    format!("{}{}{}", &cell[..start], &grown[..grown.len() - 3], &cell[end..])
}

fn bytes(plan: &TablePlan, truth: &TableTruth) -> Vec<u8> {
    use TableFlaw as F;
    let mut rows = truth.cells.clone();
    let head = header(plan.shape);
    let month = matches!(plan.shape, TableShape::AppMonth(_));
    let top = if month { 2 } else { 0 };
    let named = |name: &str| head.iter().position(|h| h == name);
    let first_named = |names: &[&str]| names.iter().find_map(|n| named(n));
    // The row of the file that holds transaction `n`.
    let at = |n: usize| truth.rows.get(n).map_or(0, |r| r.number as usize - 1);
    let mut separator = ',';
    let mut broken = None;
    for flaw in &plan.flaws {
        match *flaw {
            F::CutInRow | F::CutInQuote => broken = Some(*flaw),
            F::CutAfterRow(n) => rows.truncate(at(n) + 1),
            F::RowMissing(n) => {
                rows.remove(at(n));
            }
            F::AmountChanged(n) => {
                let row = &mut rows[at(n)];
                let columns = ["Amount (total)", "Gross", "Amount", "Net", "Total", "Net Amount"];
                let amount = first_named(&columns[..3]);
                let net = first_named(&columns[3..]);
                for column in [amount, net].into_iter().flatten() {
                    row[column] = one_more(&row[column]);
                }
            }
            F::IdsRounded => {
                if let Some(column) = named("ID") {
                    for row in &mut rows[top + 1..] {
                        if row[column].len() > 15 {
                            let kept = row[column][..15].to_owned();
                            row[column] = format!("{kept}{}", "0".repeat(row[column].len() - 15));
                        }
                    }
                }
            }
            F::DatesReformatted => {
                let column = first_named(&["Datetime", "Date", "Transaction Date"]).unwrap_or(0);
                for r in &truth.rows {
                    let (y, m, d) = r.day;
                    rows[r.number as usize - 1][column] =
                        format!("{d}-{}-{:02}", MONTHS[usize::from(m - 1)], y % 100);
                }
            }
            F::Semicolons => separator = ';',
            F::Tabs => separator = '\t',
            F::ExtraCell(n) => rows[at(n)].push("extra".to_owned()),
            F::UnknownStatus(n) => {
                if let Some(column) = named("Status") {
                    rows[at(n)][column] = "Invented state".to_owned();
                }
            }
            F::NetWrong(n) => {
                if let Some(column) = first_named(&["Net", "Total", "Net Amount"]) {
                    let cell = &mut rows[at(n)][column];
                    let last = cell.pop().and_then(|c| c.to_digit(10)).unwrap_or(0);
                    cell.push(char::from_digit((last + 1) % 10, 10).unwrap_or('0'));
                }
            }
            F::HeadingRenamed => {
                let column = first_named(&["Datetime", "Date", "Transaction Date"]).unwrap_or(0);
                rows[top][column] = "Invented heading".to_owned();
            }
            F::HeadingTwice => match plan.shape {
                TableShape::AppMonth(_) | TableShape::AppRunning(_) => {
                    let twice = if month { "ID" } else { "Balance" };
                    for (n, row) in rows.iter_mut().enumerate() {
                        row.push(if n == top { twice.to_owned() } else { String::new() });
                    }
                }
                _ => {
                    let column = first_named(&["Datetime", "Date", "Transaction Date"]).unwrap_or(0);
                    rows[top][head.len() - 1] = head[column].clone();
                }
            },
            F::NoClosingRow => {
                rows.pop();
            }
            F::BareQuote | F::Windows1252 => {}
        }
    }
    let mut out = match broken {
        Some(kind) => {
            let last = rows.pop().unwrap_or_default();
            let start: Vec<String> = last.iter().take(2).map(|c| quoted(c, separator)).collect();
            let mut out = write(plan, &rows, separator);
            if !out.ends_with('\n') {
                out.push('\n');
            }
            out += &start.join(",");
            if kind == F::CutInQuote {
                out += ",\"cut here";
            }
            out.into_bytes()
        }
        None => write(plan, &rows, separator).into_bytes(),
    };
    // Inside the first transaction's first date: a quote that begins no cell, or a byte of another encoding.
    let odd = [(F::BareQuote, b'"'), (F::Windows1252, 0x92)];
    for (flaw, byte) in odd {
        if plan.flaws.contains(&flaw) {
            let cell = &truth.cells[at(0)];
            let column = first_named(&["Datetime", "Date", "Transaction Date"]).unwrap_or(0);
            if let Some(found) = out.windows(cell[column].len()).position(|w| w == cell[column].as_bytes()) {
                out.insert(found + 2, byte);
            }
        }
    }
    out
}

/// Makes the export a plan describes.
///
/// # Panics
/// On a flaw that does not fit the shape.
pub fn make_table(plan: &TablePlan) -> TableMade {
    for flaw in &plan.flaws {
        assert!(fits_flaw(plan.shape, *flaw), "{flaw:?} does not fit {:?}", plan.shape);
    }
    let truth = render(plan, &events(plan), OPENING);
    TableMade { csv: bytes(plan, &truth), truth }
}

/// One running export cut into parts by days: each part holds the rows from `first` to `last`
/// (positions in the sorted list of its days), and its balances in dollars are those of the whole.
pub fn split(plan: &TablePlan, parts: &[[usize; 2]]) -> Vec<TableMade> {
    let all = events(plan);
    let mut on: Vec<Day> = all.iter().map(|e| e.day).collect();
    on.sort_unstable();
    on.dedup();
    parts
        .iter()
        .map(|[first, last]| {
            let inside = |e: &Event| e.day >= on[(*first).min(on.len() - 1)] && e.day <= on[(*last).min(on.len() - 1)];
            // What was held before the part's first row.
            let spent: i64 =
                all.iter().take_while(|e| !inside(e)).filter(|e| e.currency == "USD").map(|e| e.cents + e.fee).sum();
            let kept: Vec<Event> = all.iter().filter(|e| inside(e)).cloned().collect();
            let truth = render(plan, &kept, OPENING - spent);
            TableMade { csv: bytes(plan, &truth), truth }
        })
        .collect()
}

/// One row of a list that the caller gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub day: Day,
    /// Money that leaves him is positive.
    pub cents: i64,
    pub name: String,
    /// Money moved between the bank and the app, not a payment.
    pub transfer: bool,
}

/// A list of exactly these rows, in this order, written as the shape writes it. The app's list opens
/// with 1,000.00 held; its transfers print as a deposit from the bank on an odd day.
pub fn list_of(shape: TableShape, seed: u64, rows: &[Listed]) -> TableMade {
    let events: Vec<Event> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| Event {
            day: r.day,
            time: (8 + (i % 12) as u8, (i * 7 % 60) as u8, (i * 13 % 60) as u8),
            what: if r.transfer { What::Transfer } else { What::Payment },
            cents: r.cents,
            fee: 0,
            tip: 0,
            pending: false,
            currency: "USD",
            id: format!("{}XA{:06}QZ{:06}", 1 + i % 90, i, i * 31 % 1_000_000),
            name: r.name.clone(),
            note: String::new(),
            title: String::new(),
            other: None,
        })
        .collect();
    let plan = TablePlan { shape, seed, lines: 0, traits: vec![], flaws: vec![] };
    let truth = render(&plan, &events, OPENING);
    TableMade { csv: bytes(&plan, &truth), truth }
}

/// An app, and the card and the bank that feed it: each payment paid straight from one of them
/// stands there too.
pub struct FedApp {
    pub app: TableMade,
    pub card: TableMade,
    pub bank: TableMade,
}

pub fn fed_app(shape: TableShape, seed: u64, fed: usize) -> FedApp {
    let traits = vec![TableTrait::PaidByBank, TableTrait::PaidByCard];
    let plan = TablePlan { shape, seed, lines: fed, traits, flaws: vec![] };
    let app = make_table(&plan);
    let all = events(&plan);
    let paid = |from: &str, shape: TableShape| {
        let plan = TablePlan { shape, seed, lines: 0, traits: vec![], flaws: vec![] };
        let kept: Vec<Event> = all
            .iter()
            .filter(|e| e.other.as_deref() == Some(from))
            .map(|e| Event { other: None, what: What::Payment, ..e.clone() })
            .collect();
        let truth = render(&plan, &kept, OPENING);
        TableMade { csv: bytes(&plan, &truth), truth }
    };
    FedApp { app, card: paid(PAYER_CARD, TableShape::CardList), bank: paid(PAYER_BANK, TableShape::BankList) }
}

/// The charges of card statements as the card's own list: each with its day made, its day posted
/// (the day made where the statement prints none) and its amount turned, as such a list prints it.
pub fn card_list_of(statements: &[&super::Truth], seed: u64) -> TableMade {
    let mut kept = Vec::new();
    let mut posted = Vec::new();
    for line in statements.iter().flat_map(|t| &t.lines) {
        let Some(made) = line.made.as_ref().map(|d| d.value) else { continue };
        let what = match line.kind {
            "Payment" => What::CardPayment,
            "Credit" => What::Return,
            "PaymentOrCredit" if line.description.iter().any(|d| d.value.contains("PAYMENT")) => What::CardPayment,
            "PaymentOrCredit" => What::Return,
            "Fee" | "Interest" => What::CardFee,
            _ => What::Payment,
        };
        kept.push(Event {
            day: made,
            time: (12, 0, 0),
            what,
            cents: line.cents.value,
            fee: 0,
            tip: 0,
            pending: false,
            currency: "USD",
            id: String::new(),
            name: line.description.first().map(|d| d.value.clone()).unwrap_or_default(),
            note: String::new(),
            title: String::new(),
            other: None,
        });
        posted.push(line.posted.as_ref().map_or(made, |d| d.value));
    }
    let plan = TablePlan { shape: TableShape::CardList, seed, lines: 0, traits: vec![], flaws: vec![] };
    let mut truth = render(&plan, &kept, OPENING);
    for (line, posted) in truth.lines.iter_mut().zip(posted) {
        line.posted = Some(posted);
        truth.cells[line.row as usize - 1][1] = slashed(posted);
    }
    TableMade { csv: bytes(&plan, &truth), truth }
}

/// One card's year three ways: its statements, its yearly report and its own list of the charges.
pub struct CardFamily {
    pub statements: Vec<super::Made>,
    pub report: super::Made,
    pub list: TableMade,
}

/// Eleven statements, the first closing on 20 February and each 31 days after the one before, so that
/// their periods lie apart and every charge is of one year.
pub fn card_family(year: i32, seed: u64, lines: usize) -> CardFamily {
    let statement = |month: i64| {
        super::make(&super::Plan {
            shape: super::Shape::OneDateCard,
            seed: seed * 100 + month as u64,
            closing: civil(days((year, 2, 20)) + 31 * month),
            lines,
            flaws: vec![],
            traits: vec![],
        })
    };
    let statements: Vec<super::Made> = (0..11).map(statement).collect();
    let truths: Vec<&super::Truth> = statements.iter().map(|s| &s.truth).collect();
    let report = super::report_of(&truths, year, seed);
    let list = card_list_of(&truths, seed);
    CardFamily { statements, report, list }
}
