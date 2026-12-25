//! Which days of each account its papers cover.
use crate::{model::ids::AccountId, money::Money, read::Date};
use std::collections::BTreeMap;

/// Uncovered days beside a list that count as covered, at most.
const BESIDE: i64 = 10;
/// Days a paper needs before it can be out.
const PRINTING: i64 = 10;

/// One paper in force. A statement: `last` is its closing day and `first` its first row. An export:
/// its first and last row. `balances`: before the first row and after the last. Yearly reports cover
/// nothing and are not passed in.
#[derive(Clone)]
pub struct PaperDays {
    pub account: AccountId,
    pub export: bool,
    pub opening: Option<Date>,
    pub first: Date,
    pub last: Date,
    pub balances: Option<[Money; 2]>,
}

/// His word that there is no paper for these days; without an end the account is closed.
#[derive(Clone, PartialEq, Eq)]
pub struct NoPaper {
    pub account: AccountId,
    pub from: Date,
    pub to: Option<Date>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Month {
    Covered,
    Part,
    Gap,
    NotExpected,
    Later,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    Days(AccountId, Date, Date),
    Break(AccountId, Date, Date),
}

/// Days, by their numbers, as runs from a first to a last day: sorted, and apart.
#[derive(Default)]
struct Runs(Vec<(i64, i64)>);

impl Runs {
    /// Nothing if `from` is after `to`.
    fn add(&mut self, mut from: i64, mut to: i64) {
        if from > to {
            return;
        }
        // The runs that meet or touch the new one become part of it.
        let start = self.0.partition_point(|r| r.1.saturating_add(1) < from);
        let mut end = start;
        while let Some(&(a, b)) = self.0.get(end).filter(|r| r.0 <= to.saturating_add(1)) {
            (from, to) = (from.min(a), to.max(b));
            end += 1;
        }
        self.0.splice(start..end, [(from, to)]);
    }

    fn remove(&mut self, from: i64, to: i64) {
        let mut left = Vec::with_capacity(self.0.len() + 1);
        for &(a, b) in &self.0 {
            if b < from || a > to {
                left.push((a, b));
                continue;
            }
            if a < from {
                left.push((a, from - 1));
            }
            if b > to {
                left.push((to + 1, b));
            }
        }
        self.0 = left;
    }

    fn first(&self) -> Option<i64> {
        self.0.first().map(|r| r.0)
    }

    /// The run that holds a day.
    fn of(&self, day: i64) -> Option<(i64, i64)> {
        self.0.get(self.0.partition_point(|r| r.1 < day)).copied().filter(|r| r.0 <= day)
    }

    fn contains(&self, day: i64) -> bool {
        self.of(day).is_some()
    }
}

/// The days of one account.
#[derive(Default)]
struct Days {
    papers: bool,
    covered: Runs,
    /// Those of them that a paper shows or a chain proves: what matching may rest on. The rest
    /// are assumed, for the calendar alone.
    shown: Runs,
    /// First and last expected day.
    span: Option<(i64, i64)>,
    excused: Vec<(i64, i64)>,
    breaks: Vec<(Date, Date)>,
    /// The last day of a list that is followed by assumed days, and the last of those days.
    list_ends: Vec<(Date, Date)>,
}

impl Days {
    fn excused(&self, day: i64) -> bool {
        self.excused.iter().any(|&(from, to)| (from..=to).contains(&day))
    }
    fn expected(&self, day: i64) -> bool {
        self.span.is_some_and(|(from, to)| (from..=to).contains(&day)) && !self.excused(day)
    }
    /// Fills a short run of uncovered expected days that begins at `from` and goes by `step`: how many
    /// days it filled, or 0 where there was no short run.
    fn fill(&mut self, from: i64, step: i64) -> i64 {
        let run = (0..=BESIDE).take_while(|i| {
            let day = from + i * step;
            self.expected(day) && !self.covered.contains(day)
        });
        let length = run.count() as i64;
        let short = (1..=BESIDE).contains(&length);
        if short {
            let end = from + (length - 1) * step;
            self.covered.add(from.min(end), from.max(end));
        }
        if short { length } else { 0 }
    }
}

/// Covered, expected and excused days for each account.
#[derive(Default)]
pub struct Cover {
    accounts: BTreeMap<AccountId, Days>,
    /// The last day whose paper can be out.
    due: i64,
}

/// `date` plus whole months, at the month's end if its day does not exist there.
fn months_after(date: Date, months: i32) -> Option<Date> {
    let n = date.year * 12 + i32::from(date.month) - 1 + months;
    let month = (n.rem_euclid(12) + 1) as u8;
    (1..=date.day).rev().find_map(|day| Date::new(n.div_euclid(12), month, day))
}

fn days_of(of: &[&PaperDays], first_year: i32, due: i64, days: &mut Days) {
    let mut statements: Vec<&PaperDays> = of.iter().copied().filter(|p| !p.export).collect();
    let mut lists: Vec<&PaperDays> = of.iter().copied().filter(|p| p.export).collect();
    // Of two that close on one day, the one that opens later comes first.
    statements.sort_by_key(|p| (p.last, std::cmp::Reverse(p.opening)));
    lists.sort_by_key(|p| (p.first, p.last));
    days.papers = true;
    let mut before: Option<&PaperDays> = None;
    for &p in &statements {
        let close = p.last.number();
        let near = || statements.iter().map(|q| q.last.number()).filter(|&q| (20..=40).contains(&(close - q))).max();
        let known = p.opening.map(Date::number).or_else(|| near().map(|q| q + 1));
        let start = known.unwrap_or(close - 28);
        days.covered.add(start, close);
        // With no opening day and no statement before it, only its own rows are sure.
        days.shown.add(known.unwrap_or(p.first.number()), close);
        // Two of one closing day are one period twice, or a year beside its months.
        if before.is_some_and(|q| q.last == p.last) {
            continue;
        }
        if let Some((q, old)) = before.and_then(|q| Some((q, q.balances?))) {
            // Neighbours only: some banks print the closing day before as the opening day.
            let next = (q.last.number()..=q.last.number() + 1).contains(&start);
            if next && p.balances.is_some_and(|new| new[0] != old[1]) {
                days.breaks.push((q.last, Date::from_number(start)));
            }
        }
        before = Some(p);
    }
    for p in &lists {
        days.covered.add(p.first.number(), p.last.number());
        days.shown.add(p.first.number(), p.last.number());
    }
    for pair in lists.windows(2) {
        let chain = pair[0].balances.zip(pair[1].balances).is_some_and(|(a, b)| a[1] == b[0]);
        if chain {
            days.covered.add(pair[0].last.number(), pair[1].first.number());
            days.shown.add(pair[0].last.number(), pair[1].first.number());
        }
    }
    let Some(mut start) = days.covered.first() else { return };
    let older = statements.first().is_some_and(|p| p.balances.is_some_and(|b| b[0] != Money::ZERO));
    if let Some(january) = Date::new(first_year, 1, 1).filter(|_| older) {
        start = start.min(january.number());
    }
    let newest = of.iter().copied().max_by_key(|p| (p.last, !p.export));
    let end = match newest {
        Some(p) if !p.export => {
            let later = (1..).map_while(|k| months_after(p.last, k).map(Date::number).filter(|&d| d <= due)).last();
            later.unwrap_or(p.last.number())
        }
        _ => due,
    };
    days.span = Some((start, end));
    for &(from, to) in &days.excused {
        days.covered.remove(from, to);
        days.shown.remove(from, to);
    }
    for p in &lists {
        days.fill(p.first.number() - 1, -1);
        let assumed = days.fill(p.last.number() + 1, 1);
        if assumed > 0 {
            days.list_ends.push((p.last, Date::from_number(p.last.number() + assumed)));
        }
    }
}

pub fn cover(papers: &[PaperDays], said: &[NoPaper], named: &[(AccountId, [Date; 2])], today: Date) -> Cover {
    let due = today.number() - PRINTING;
    let mut out = Cover { accounts: BTreeMap::new(), due };
    for n in said {
        let to = n.to.map_or(i64::MAX, Date::number);
        out.accounts.entry(n.account.clone()).or_default().excused.push((n.from.number(), to));
    }
    let mut by_account: BTreeMap<&AccountId, Vec<&PaperDays>> = BTreeMap::new();
    for p in papers {
        by_account.entry(&p.account).or_default().push(p);
    }
    let first_year = papers.iter().map(|p| p.opening.unwrap_or(p.first).year).min().unwrap_or(0);
    for (account, of) in &by_account {
        days_of(of, first_year, due, out.accounts.entry((*account).clone()).or_default());
    }
    for (account, [first, last]) in named {
        let days = out.accounts.entry(account.clone()).or_default();
        if !days.papers {
            days.span = Some((first.number(), last.number()));
        }
    }
    out
}

impl Cover {
    pub fn month(&self, a: &AccountId, year: i32, month: u8) -> Month {
        let Some(days) = self.accounts.get(a) else { return Month::NotExpected };
        let Some(first) = Date::new(year, month, 1) else { return Month::NotExpected };
        let last = months_after(first, 1).map_or(first.number() + 30, |next| next.number() - 1);
        let expected: Vec<i64> = (first.number()..=last).filter(|&d| days.expected(d)).collect();
        let covered = expected.iter().filter(|&&d| days.covered.contains(d)).count();
        if expected.is_empty() {
            let to_come = days.span.is_some_and(|s| last > s.1) && last > self.due && !days.excused(last);
            if to_come { Month::Later } else { Month::NotExpected }
        } else if covered == expected.len() {
            Month::Covered
        } else if covered == 0 {
            Month::Gap
        } else {
            Month::Part
        }
    }
    /// Gaps and breaks that touch a year, by account and day.
    pub fn missing(&self, year: i32) -> Vec<Missing> {
        let mut out = Vec::new();
        let (Some(first), Some(last)) = (Date::new(year, 1, 1), Date::new(year, 12, 31)) else { return out };
        for (a, days) in &self.accounts {
            let mut run: Option<(i64, i64)> = None;
            // One day past the year closes the last run.
            for d in first.number()..=last.number() + 1 {
                if d <= last.number() && days.expected(d) && !days.covered.contains(d) {
                    run = Some((run.map_or(d, |r| r.0), d));
                } else if let Some((from, to)) = run.take() {
                    out.push(Missing::Days(a.clone(), Date::from_number(from), Date::from_number(to)));
                }
            }
            let breaks = days.breaks.iter().filter(|b| b.0.year == year || b.1.year == year);
            out.extend(breaks.map(|b| Missing::Break(a.clone(), b.0, b.1)));
        }
        out
    }
    /// The papers show the 5 days before and after; days only assumed do not count.
    pub fn around(&self, a: &AccountId, d: Date) -> bool {
        self.of(a).around(d.number())
    }
    /// The account has no paper at all, or he said there is none for this day.
    pub fn no_paper(&self, a: &AccountId, d: Date) -> bool {
        self.of(a).no_paper(d.number())
    }
    /// One account's days, to ask about many times.
    pub(crate) fn of(&self, a: &AccountId) -> AccountDays<'_> {
        AccountDays(self.accounts.get(a))
    }
    /// The days of a year that the papers of an account cover, as runs from a first to a last day:
    /// in order and apart. Days he said need no paper are not among them.
    pub fn covered(&self, a: &AccountId, year: i32) -> Vec<(Date, Date)> {
        let (Some(days), Some(first), Some(last)) = (self.accounts.get(a), Date::new(year, 1, 1), Date::new(year, 12, 31)) else { return Vec::new() };
        let clipped = days.covered.0.iter().map(|&(from, to)| (from.max(first.number()), to.min(last.number())));
        clipped.filter(|(from, to)| from <= to).map(|(from, to)| (Date::from_number(from), Date::from_number(to))).collect()
    }
    /// Last rows of lists that are followed by up to 10 days counted as covered. The question is about
    /// those days, which begin the day after the last row: it belongs to each year that one of them lies in,
    /// so a list that ends on 31 December is asked about in the next year, and one that ends on 25 December
    /// in both if the days run over.
    pub fn list_ends(&self, year: i32) -> Vec<(AccountId, Date)> {
        let of = |(a, days): (&AccountId, &Days)| {
            let ends = days.list_ends.iter().filter(|(last, to)| Date::from_number(last.number() + 1).year <= year && year <= to.year);
            ends.map(|(last, _)| (a.clone(), *last)).collect::<Vec<_>>()
        };
        self.accounts.iter().flat_map(of).collect()
    }
}

/// [`Cover`] for one account, by day numbers.
#[derive(Clone, Copy)]
pub(crate) struct AccountDays<'a>(Option<&'a Days>);

impl AccountDays<'_> {
    pub(crate) fn around(self, day: i64) -> bool {
        self.0.is_some_and(|days| days.shown.of(day - 5).is_some_and(|run| run.1 >= day + 5))
    }
    pub(crate) fn no_paper(self, day: i64) -> bool {
        self.0.is_none_or(|days| !days.papers || days.excused(day))
    }
}
