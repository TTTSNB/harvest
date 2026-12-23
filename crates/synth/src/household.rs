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

impl Household {
    /// The same household with one paper never added.
    pub fn without(&self, paper: usize) -> Household {
        let mut out = self.clone();
        out.rows.retain(|r| r.paper != paper);
        out.papers.remove(paper);
        for r in &mut out.rows {
            r.paper -= usize::from(r.paper > paper);
        }
        out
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
}

impl Make {
    fn amount(&mut self) -> i64 {
        if self.rng.below(2) == 0 {
            ROUND[self.rng.below(4) as usize]
        } else {
            100 + self.rng.below(30_000) as i64
        }
    }
    fn event(&mut self, meaning: Meaning, cents: i64) -> usize {
        self.events.push(Event { meaning, cents });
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
    let mut m = Make { rng: SplitMix(seed), rows: Vec::new(), events: Vec::new() };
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
    Household { papers, rows: m.rows, events: m.events }
}

fn one_month(m: &mut Make, start: i64, span: u64) {
    // Bought on a card or from checking.
    for _ in 0..6 + m.rng.below(6) {
        let (day, cents) = (start + m.rng.below(span) as i64, m.amount());
        let e = m.event(Meaning::Real, cents);
        let account = [CHECKING, CARD_A, CARD_A, CARD_B][m.rng.below(4) as usize];
        let kind = if account == CHECKING { Type::Paid } else { Type::Purchase };
        let second = account == CARD_A && m.rng.below(4) == 0;
        let shop = format!("SHOP {}", ["ALDER", "BIRCH", "CEDAR", "MAPLE"][m.rng.below(4) as usize]);
        m.row(account, day, cents, kind, &shop, e).card = second.then_some(SECOND_CARD);
        if account != CHECKING && m.rng.below(8) == 0 {
            let e = m.event(Meaning::Real, -cents);
            let back = m.later(day);
            m.row(account, back, -cents, Type::Credit, &shop, e);
        }
    }
    // Paid in the app: from its balance, or straight from a bank, a debit card or a card.
    for n in 0..3 + m.rng.below(5) {
        let (day, cents) = (start + m.rng.below(span) as i64, m.amount());
        let from = m.rng.below(4);
        let back = from == 3 && m.rng.below(5) == 0;
        let fee = if from > 0 && !back && m.rng.below(6) == 0 { 175 } else { 0 };
        let cents = if back { -cents } else { cents };
        let e = m.event(Meaning::Real, cents + fee);
        let reference = format!("R{start}-{n}-{e}");
        let through = [None, Some(BANK_WORD), Some(DEBIT_WORD), Some(CARD_WORD)][from as usize];
        for part in [cents, fee] {
            if part == 0 {
                continue;
            }
            let r = m.row(APP, day, part, if part < 0 { Type::Received } else { Type::Paid }, "A PERSON", e);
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
            m.row(account, on, cents + fee, kind, "PAYAPP PURCHASE", e);
        }
    }
    // Into the app and out of it.
    for _ in 0..m.rng.below(3) {
        let (day, cents) = (start + m.rng.below(span) as i64, m.amount());
        let out = m.rng.below(2) == 0;
        let fee = (out && m.rng.below(2) == 0).then_some(175);
        let cents = if out { cents + 175 } else { -cents };
        let e = m.event(Meaning::Moved, cents);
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
        let e = m.event(Meaning::Moved, -cents);
        m.row(card, day, -cents, Type::Payment, "PAYMENT RECEIVED", e).speaks = Some(Speaks::Card);
        let on = m.later(day);
        m.row(CHECKING, on, cents, Type::Paid, CARD_TEXT, e);
    }
    // The pay list: every row is paid from checking.
    for n in 0..1 + m.rng.below(2) {
        let (day, cents) = (start + m.rng.below(span) as i64, m.amount());
        let e = m.event(Meaning::Real, cents);
        let r = m.row(PAY_LIST, day, cents, Type::Paid, "A HELPER", e);
        r.speaks = Some(Speaks::Behind);
        r.reference = Some(format!("P{start}-{n}-{e}"));
        let on = m.later(day);
        m.row(CHECKING, on, cents, Type::Paid, "PAYLIST DEBIT", e);
    }
    // To savings; a loan payment; rent that comes in.
    let (day, cents) = (start + m.rng.below(span) as i64, m.amount());
    let e = m.event(Meaning::Own, cents);
    m.row(CHECKING, day, cents, Type::Paid, "TRANSFER TO SAVINGS", e);
    let on = m.later(day);
    m.row(SAVINGS, on, -cents, Type::Received, "TRANSFER IN", e);
    let e = m.event(Meaning::Real, 40_000);
    m.row(CHECKING, start + 3, 40_000, Type::Paid, LOAN_TEXT, e);
    let e = m.event(Meaning::Real, -120_000);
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
            assert_eq!(less.papers.len(), h.papers.len() - 1);
            assert_eq!(less.rows.len(), h.rows.iter().filter(|r| r.paper != i).count());
            assert!(less.rows.iter().all(|r| less.papers[r.paper].account == r.account));
        }
    }
}
