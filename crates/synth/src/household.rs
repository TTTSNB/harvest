//! An invented household over several months: accounts, the papers that show them, the money between
//! them, and the truth. Plain values; no file is rendered here. Every name and amount is invented.
use super::{civil, days, SplitMix};

pub type Day = (i32, u8, u8);

/// Places in [`Household::accounts`].
pub const CHECKING: usize = 0;
pub const CARD_A: usize = 1;
pub const CARD_B: usize = 2;
pub const APP: usize = 3;
pub const SAVINGS: usize = 4;
pub const PAY_LIST: usize = 5;
pub const LOAN: usize = 6;

/// The last four digits each account prints, where it prints any.
pub const ENDINGS: [Option<&str>; 7] = [Some("1010"), Some("2020"), Some("3030"), None, Some("4040"), None, None];
/// A second cardholder on card A.
pub const SECOND_CARD: &str = "2121";
/// The debit card of the checking account; no statement shows its number.
pub const DEBIT: &str = "5678";

pub const BANK_WORD: &str = "Town Bank x-1010";
pub const DEBIT_WORD: &str = "Debit Card x-5678";
pub const CARD_WORD: &str = "Card x-2020";

/// One text for payments to both cards.
pub const CARD_TEXT: &str = "CARDCO PAYMENT";
pub const APP_TEXT: &str = "PAYAPP TRANSFER";
pub const LOAN_TEXT: &str = "LAKE LENDING LOAN";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Type {
    Paid,
    Received,
    Purchase,
    Payment,
    Credit,
    Transfer,
    PaymentOrCredit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Speaks {
    Load,
    Card,
    Behind,
}

/// One row of one paper. Money that leaves is positive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub account: usize,
    pub paper: usize,
    pub day: Day,
    pub cents: i64,
    pub fee: Option<i64>,
    pub kind: Type,
    pub speaks: Option<Speaks>,
    pub through: Option<String>,
    pub reference: Option<String>,
    pub card: Option<&'static str>,
    pub text: String,
    /// Rows of one payment share it.
    pub event: usize,
}

/// What a payment truly is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Meaning {
    /// A cost, or money earned or refunded: it counts exactly once.
    Real,
    /// A paper says it moved between two accounts.
    Moved,
    /// Between two accounts of which neither paper says so: he files each side as moved.
    Own,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    pub meaning: Meaning,
    /// Who was paid, and from which account the money came: with the year and the amount, what
    /// tells one payment from another in his totals.
    pub payee: &'static str,
    pub from: usize,
    /// The whole amount, as the side that paid shows it.
    pub cents: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paper {
    pub account: usize,
    pub export: bool,
    pub opening: Option<Day>,
    pub first: Day,
    pub last: Day,
    pub balances: Option<[i64; 2]>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Household {
    pub papers: Vec<Paper>,
    pub rows: Vec<Row>,
    pub events: Vec<Event>,
}

/// Each payment paid partly from the app's balance, as (app row, bank row).
impl Household {
    pub fn split_payments(&self) -> Vec<(usize, usize)> {
        let part = |event: usize| {
            let rows = self.rows.iter().enumerate().filter(move |(_, r)| r.event == event);
            let bank = rows.clone().find(|(_, r)| r.account == CHECKING && r.speaks.is_none())?;
            let app = rows.clone().filter(|(_, r)| r.speaks == Some(Speaks::Behind));
            let paid: i64 = app.clone().map(|(_, r)| r.cents).sum();
            // The payment's own row, not its fee's.
            let (n, _) = app.max_by_key(|(_, r)| r.cents)?;
            (0 < bank.1.cents && bank.1.cents < paid).then_some((n, bank.0))
        };
        (0..self.events.len()).filter_map(part).collect()
    }

    /// The checking account downloaded as lists instead of statements: each covers its first to its
    /// last row.
    pub fn as_lists(&self) -> Household {
        let mut out = self.clone();
        for (i, p) in out.papers.iter_mut().enumerate() {
            let on = out.rows.iter().filter(|r| r.paper == i).map(|r| r.day);
            if let (CHECKING, Some(first), Some(last)) = (p.account, on.clone().min(), on.max()) {
                (p.export, p.opening, p.first, p.last) = (true, None, first, last);
            }
        }
        out
    }

    /// The same household with the period of one paper never added, however often it was
    /// downloaded.
    pub fn without(&self, paper: usize) -> Household {
        let gone = self.papers[paper].clone();
        let mut out = self.clone();
        out.rows.retain(|r| self.papers[r.paper] != gone);
        out.papers.retain(|p| *p != gone);
        for r in &mut out.rows {
            r.paper -= self.papers[..r.paper].iter().filter(|p| **p == gone).count();
        }
        out
    }
}

/// What the accounts are called, by their places in [`Household::accounts`].
pub const LABELS: [&str; 7] = ["Checking", "Card A", "Card B", "Pay app", "Savings", "Pay list", "Loan"];

/// How he files a row, as the answers file says it: a way and a category. Money that a paper or
/// he knows to have moved is moved; one shop is filed in two ways.
fn filed_as(event: &Event, cents: i64) -> (&'static str, &'static str) {
    if event.meaning != Meaning::Real {
        return ("moved", "");
    }
    match event.payee {
        "SHOP BIRCH" => ("business", "Repairs"),
        "SHOP CEDAR" => ("personal", ""),
        "SHOP MAPLE" if cents % 2 != 0 => ("personal", ""),
        "RENT" => ("business", "Rent"),
        LOAN_TEXT => ("business", "Interest"),
        payee if PEOPLE.contains(&payee) || HELPERS.contains(&payee) => ("business", "Labor"),
        _ => ("business", "Supplies"),
    }
}

impl Household {
    /// The answers file of the effort figures, one row of a paper a line, tabs between: day, cents
    /// with sign, account, description, way, category.
    pub fn answers_file(&self) -> String {
        let line = |r: &Row| {
            let ((year, month, day), (way, category)) = (r.day, filed_as(&self.events[r.event], r.cents));
            let account = LABELS[r.account];
            format!("{year:04}-{month:02}-{day:02}\t{}\t{account}\t{}\t{way}\t{category}\n", r.cents, r.text)
        };
        self.rows.iter().map(line).collect()
    }
}

/// Amounts that come up again and again.
const ROUND: [i64; 4] = [2_500, 4_000, 5_000, 10_000];
/// Days a bank or card row may come after the row that names it.
const LATE: u64 = 8;

struct Make {
    rng: SplitMix,
    rows: Vec<Row>,
    events: Vec<Event>,
    /// How the banks of this household print a payment of the app.
    style: u64,
}

impl Make {
    /// The app's own words; or an app that names itself and then a shop, as a purchase there
    /// names it; or two texts of the app's own.
    fn app_text(&self, event: usize) -> String {
        match self.style {
            1 => format!("PAYPAL *{}", SHOPS[event % SHOPS.len()]),
            2 if event % 2 == 1 => "PAYAPP INST XFER".to_owned(),
            _ => "PAYAPP PURCHASE".to_owned(),
        }
    }
    fn amount(&mut self) -> i64 {
        if self.rng.below(2) == 0 {
            ROUND[self.rng.below(4) as usize]
        } else {
            100 + self.rng.below(30_000) as i64
        }
    }
    fn event(&mut self, meaning: Meaning, payee: &'static str, from: usize, cents: i64) -> usize {
        self.events.push(Event { meaning, payee, from, cents });
        self.events.len() - 1
    }
    fn row(&mut self, account: usize, day: i64, cents: i64, kind: Type, text: &str, event: usize) -> &mut Row {
        self.rows.push(Row {
            account,
            paper: 0,
            day: civil(day),
            cents,
            fee: None,
            kind,
            speaks: None,
            through: None,
            reference: None,
            card: None,
            text: text.to_owned(),
            event,
        });
        self.rows.last_mut().expect("just pushed")
    }
    /// A day after `day`: mostly soon, sometimes late.
    fn later(&mut self, day: i64) -> i64 {
        let most = if self.rng.below(4) == 0 { LATE } else { 2 };
        day + self.rng.below(most + 1) as i64
    }
}

/// `months` whole months from January of `year`, `scale` times as busy as usual. Events begin on
/// 8 January; monthly statements run one month past the last of them.
pub fn household(seed: u64, year: i32, months: u32, scale: u32) -> Household {
    let mut m = Make { rng: SplitMix(seed), rows: Vec::new(), events: Vec::new(), style: seed % 3 };
    let month_start = |n: u32| days((year + (n / 12) as i32, (n % 12) as u8 + 1, 1));
    for month in 0..months {
        let start = month_start(month) + if month == 0 { 7 } else { 0 };
        let span = (month_start(month + 1) - start) as u64;
        for _ in 0..scale {
            one_month(&mut m, start, span);
        }
    }
    let mut papers = Vec::new();
    // Statements: checking and card A close at the month's end, card B on the 18th.
    for (account, shift) in [(CHECKING, 0), (CARD_A, 0), (CARD_B, 18)] {
        let close = |n: u32| if shift == 0 { month_start(n + 1) - 1 } else { month_start(n) + shift - 1 };
        let mut before = 0;
        for n in 0..=months {
            let opening = if n == 0 { month_start(0) } else { close(n - 1) + 1 };
            let last = close(n);
            let spent: i64 = m
                .rows
                .iter()
                .filter(|r| r.account == account && (opening..=last).contains(&days(r.day)))
                .map(|r| r.cents)
                .sum();
            papers.push(Paper {
                account,
                export: false,
                opening: Some(civil(opening)),
                first: civil(opening),
                last: civil(last),
                balances: Some([before, before + spent]),
            });
            before += spent;
        }
    }
    // Exports: the savings account in two parts that chain, the app and the pay list in one.
    for (account, parts) in [(APP, 1), (SAVINGS, 2), (PAY_LIST, 1)] {
        let mut on: Vec<(Day, i64)> = m.rows.iter().filter(|r| r.account == account).map(|r| (r.day, r.cents)).collect();
        on.sort_unstable();
        let mut before = 0;
        for part in on.chunks(on.len().div_ceil(parts).max(1)) {
            let spent: i64 = part.iter().map(|p| p.1).sum();
            papers.push(Paper {
                account,
                export: true,
                opening: None,
                first: part[0].0,
                last: part[part.len() - 1].0,
                balances: (account != PAY_LIST).then_some([before, before + spent]),
            });
            before += spent;
        }
    }
    for r in &mut m.rows {
        r.paper = papers
            .iter()
            .position(|p| p.account == r.account && (p.first..=p.last).contains(&r.day))
            .expect("every row lies on a paper");
    }
    // Card A's first statement, downloaded twice.
    let again = papers.iter().find(|p| p.account == CARD_A).cloned().expect("card A has statements");
    papers.push(again);
    Household { papers, rows: m.rows, events: m.events }
}

const SHOPS: [&str; 4] = ["SHOP ALDER", "SHOP BIRCH", "SHOP CEDAR", "SHOP MAPLE"];
const PEOPLE: [&str; 4] = ["ANN ASH", "BO BEECH", "CY CLOVER", "DEE DUNE"];
const HELPERS: [&str; 2] = ["ED ELM", "FAY FERN"];

fn one_month(m: &mut Make, start: i64, span: u64) {
    // Bought on a card or from checking.
    for _ in 0..6 + m.rng.below(6) {
        let (day, cents) = (start + m.rng.below(span) as i64, m.amount());
        let account = [CHECKING, CARD_A, CARD_A, CARD_B][m.rng.below(4) as usize];
        let shop = SHOPS[m.rng.below(4) as usize];
        let e = m.event(Meaning::Real, shop, account, cents);
        let kind = if account == CHECKING { Type::Paid } else { Type::Purchase };
        let second = account == CARD_A && m.rng.below(4) == 0;
        m.row(account, day, cents, kind, shop, e).card = second.then_some(SECOND_CARD);
        if account != CHECKING && m.rng.below(8) == 0 {
            let e = m.event(Meaning::Real, shop, account, -cents);
            let back = m.later(day);
            m.row(account, back, -cents, Type::Credit, shop, e);
        }
    }
    // Paid in the app: from its balance, or straight from a bank, a debit card or a card.
    for n in 0..3 + m.rng.below(5) {
        let (day, cents) = (start + m.rng.below(span) as i64, m.amount());
        let from = m.rng.below(4);
        let back = from == 3 && m.rng.below(5) == 0;
        let fee = if from > 0 && !back && m.rng.below(6) == 0 { 175 } else { 0 };
        let cents = if back { -cents } else { cents };
        let person = PEOPLE[m.rng.below(4) as usize];
        let account = [APP, CHECKING, CHECKING, CARD_A][from as usize];
        let e = m.event(Meaning::Real, person, account, cents + fee);
        let reference = format!("R{start}-{n}-{e}");
        let through = [None, Some(BANK_WORD), Some(DEBIT_WORD), Some(CARD_WORD)][from as usize];
        for part in [cents, fee] {
            if part == 0 {
                continue;
            }
            let r = m.row(APP, day, part, if part < 0 { Type::Received } else { Type::Paid }, person, e);
            r.through = through.map(str::to_owned);
            r.speaks = through.map(|_| Speaks::Behind);
            r.reference = Some(reference.clone());
        }
        if from > 0 {
            let (account, kind) = if from == 3 {
                (CARD_A, if back { Type::Credit } else { Type::Purchase })
            } else {
                (CHECKING, Type::Paid)
            };
            let on = m.later(day);
            // Sometimes the app pays part from its balance, and the bank shows the rest. Of the layouts
            // HARVEST reads (W1-exports section 5) only `app-list` could print it: `app-running` has
            // no `through` and shows a part as a payment plus a transfer row ("General Card Deposit")
            // of the bank's amount, and `app-month` proves "beginning balance + lines without
            // `through` = ending balance", which a `through` row that also took from the balance
            // breaks. Real papers: 6 `through` rows in 3 years, none a part. It stays, 1 in 8, so
            // that the promise (nothing counted twice, what is not sure asked) is held there too.
            let balance = if account == CHECKING && cents > 200 && m.rng.below(8) == 0 { cents / 2 } else { 0 };
            let text = m.app_text(e);
            m.row(account, on, cents + fee - balance, kind, &text, e);
            // Sometimes something else of that amount is bought from the same account about then.
            if !back && m.rng.below(5) == 0 {
                let other = (day + m.rng.below(15) as i64 - 3).max(start);
                let shop = SHOPS[m.rng.below(4) as usize];
                let e = m.event(Meaning::Real, shop, account, cents + fee - balance);
                let kind = if account == CHECKING { Type::Paid } else { Type::Purchase };
                m.row(account, other, cents + fee - balance, kind, shop, e);
            }
        }
    }
    // Into the app and out of it.
    for _ in 0..m.rng.below(3) {
        let (day, cents) = (start + m.rng.below(span) as i64, m.amount());
        let out = m.rng.below(2) == 0;
        let fee = (out && m.rng.below(2) == 0).then_some(175);
        let cents = if out { cents + 175 } else { -cents };
        let e = m.event(Meaning::Moved, "", APP, cents);
        let r = m.row(APP, day, cents, Type::Transfer, "Moved", e);
        r.speaks = Some(Speaks::Load);
        r.fee = fee;
        let on = m.later(day);
        let (other, kind) = if out { (-(cents - fee.unwrap_or(0)), Type::Received) } else { (-cents, Type::Paid) };
        m.row(CHECKING, on, other, kind, APP_TEXT, e);
    }
    // Each card is paid once, under one bank text, often with the same round amount.
    for card in [CARD_A, CARD_B] {
        let day = start + m.rng.below(span.min(12)) as i64;
        let cents = if m.rng.below(2) == 0 { 50_000 } else { m.amount() };
        let e = m.event(Meaning::Moved, "", CHECKING, -cents);
        m.row(card, day, -cents, Type::Payment, "PAYMENT RECEIVED", e).speaks = Some(Speaks::Card);
        let on = m.later(day);
        m.row(CHECKING, on, cents, Type::Paid, CARD_TEXT, e);
        // Sometimes a refund of the same amount, on a list that does not say which it is.
        if m.rng.below(6) == 0 {
            let e = m.event(Meaning::Real, "A RETURN", card, -cents);
            let back = (day + m.rng.below(9) as i64 - 3).max(start);
            m.row(card, back, -cents, Type::PaymentOrCredit, "RETURNED GOODS", e).speaks = Some(Speaks::Card);
        }
    }
    // The pay list: every row is paid from checking.
    for n in 0..1 + m.rng.below(2) {
        let (day, cents) = (start + m.rng.below(span) as i64, m.amount());
        let helper = HELPERS[m.rng.below(2) as usize];
        let e = m.event(Meaning::Real, helper, CHECKING, cents);
        let r = m.row(PAY_LIST, day, cents, Type::Paid, helper, e);
        r.speaks = Some(Speaks::Behind);
        r.reference = Some(format!("P{start}-{n}-{e}"));
        let on = m.later(day);
        m.row(CHECKING, on, cents, Type::Paid, "PAYLIST DEBIT", e);
    }
    // To savings; a loan payment; rent that comes in.
    let (day, cents) = (start + m.rng.below(span) as i64, m.amount());
    let e = m.event(Meaning::Own, "", CHECKING, cents);
    m.row(CHECKING, day, cents, Type::Paid, "TRANSFER TO SAVINGS", e);
    let on = m.later(day);
    m.row(SAVINGS, on, -cents, Type::Received, "TRANSFER IN", e);
    let e = m.event(Meaning::Real, LOAN_TEXT, CHECKING, 40_000);
    m.row(CHECKING, start + 3, 40_000, Type::Paid, LOAN_TEXT, e);
    let e = m.event(Meaning::Real, "RENT", CHECKING, -120_000);
    m.row(CHECKING, start + 1, -120_000, Type::Received, "RENT", e);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_truth_holds_together() {
        for seed in 0..200 {
            let h = household(seed, 2025, 4, 1);
            assert_eq!(h, household(seed, 2025, 4, 1));
            for (i, p) in h.papers.iter().enumerate() {
                assert!(h.rows.iter().filter(|r| r.paper == i).all(|r| r.account == p.account));
            }
            for (i, e) in h.events.iter().enumerate() {
                let rows: Vec<&Row> = h.rows.iter().filter(|r| r.event == i).collect();
                assert!(!rows.is_empty());
                // The side that names the payment sums to it, and so does the other side.
                let spoken: i64 = rows.iter().filter(|r| r.speaks.is_some()).map(|r| r.cents).sum();
                // A part from the balance leaves the bank row smaller; the app's side still sums.
                if spoken != 0 {
                    assert_eq!(spoken, e.cents);
                }
                for r in &rows {
                    assert!(p_days(&h.papers[r.paper], r.day));
                }
            }
            assert!(h.rows.iter().all(|r| r.card != Some(DEBIT)));
        }
    }

    fn p_days(p: &Paper, day: Day) -> bool {
        (p.first..=p.last).contains(&day)
    }

    #[test]
    fn a_paper_left_out_takes_its_rows() {
        let h = household(7, 2025, 3, 1);
        for i in 0..h.papers.len() {
            let less = h.without(i);
            let gone = h.papers.iter().filter(|p| **p == h.papers[i]).count();
            assert_eq!(less.papers.len(), h.papers.len() - gone);
            assert_eq!(less.rows.len(), h.rows.iter().filter(|r| h.papers[r.paper] != h.papers[i]).count());
            assert!(less.rows.iter().all(|r| less.papers[r.paper].account == r.account));
        }
    }
}
