//! The effort figures (G12): how many decisions sort 90% of a year's money, when the list is taken
//! in its order and every answer comes from a file. Pure: the caller hands over the list.
use harvest_core::{
    file::{
        history::{Side, Suggestion},
        ledger::Ledger,
    },
    model::ids::{AccountId, CategoryId, TransactionId},
    read::Date,
};
use std::{
    collections::{BTreeMap, VecDeque},
    fmt,
};

/// The share of the money at which he may stop, in 100.
const ENOUGH: u128 = 90;
/// The decisions after which the share is told.
const TOLD: [u32; 3] = [10, 25, 50];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Filed {
    Business,
    Personal,
    Moved,
    NotAgain,
}

/// How he files something.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Way {
    pub filed: Filed,
    pub category: String,
}

/// What tells a charge and a row of the file apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Charge {
    pub day: Date,
    pub cents: i64,
    pub account: String,
    pub text: String,
}

/// One row of the answers file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub charge: Charge,
    pub way: Way,
}

/// One merchant in one year, or one charge that stands alone.
#[derive(Clone)]
pub struct Group {
    pub charges: Vec<Charge>,
    /// Its `Usual` suggestion: such a group is in the list that one click accepts.
    pub usual: Option<Way>,
}

/// The list as the ledger has it, in its order.
#[derive(Clone, Default)]
pub struct List {
    /// The questions that come before any filing, each with the number of held charges it frees.
    pub questions: Vec<u32>,
    /// Every charge that is to be sorted stands in one of these, held ones too.
    pub groups: Vec<Group>,
}

/// Counts, and nothing from the records.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Figures {
    pub decisions: u32,
    pub clicks: u32,
    /// The share sorted after 10, 25 and 50 decisions.
    pub after: [u32; 3],
    pub held: u32,
    pub answers_for_held: u32,
    pub without_charge: u32,
}

impl Figures {
    pub fn report(&self) -> String {
        let counts = [
            ("decisions", self.decisions),
            ("clicks", self.clicks),
            ("share-after-10", self.after[0]),
            ("share-after-25", self.after[1]),
            ("share-after-50", self.after[2]),
            ("held", self.held),
            ("answers-for-held", self.answers_for_held),
            ("rows-without-a-charge", self.without_charge),
        ];
        counts.iter().map(|(name, n)| format!("{name} {n}\n")).collect()
    }
}

/// The number of the line, and nothing of what it says.
#[derive(Debug, PartialEq, Eq)]
pub struct BadLine(pub usize);
impl fmt::Display for BadLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {} of the answers file is not in its form", self.0)
    }
}

/// `2025-03-04`.
fn day(text: &str) -> Option<Date> {
    let digits = |x: &str, n: usize| x.len() == n && x.bytes().all(|b| b.is_ascii_digit());
    let mut parts = text.split('-');
    let (y, m, d) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || !digits(y, 4) || !digits(m, 2) || !digits(d, 2) {
        return None;
    }
    let date = Date { year: y.parse().ok()?, month: m.parse().ok()?, day: d.parse().ok()? };
    ((1..=12).contains(&date.month) && (1..=31).contains(&date.day)).then_some(date)
}

fn line(text: &str) -> Option<Line> {
    let fields: Vec<&str> = text.split('\t').collect();
    let [on, cents, account, description, way, category] = fields[..] else { return None };
    let filed = match way {
        "business" => Filed::Business,
        "personal" => Filed::Personal,
        "moved" => Filed::Moved,
        "not-again" => Filed::NotAgain,
        _ => return None,
    };
    let charge = Charge { day: day(on)?, cents: cents.parse().ok()?, account: account.to_owned(), text: description.to_owned() };
    Some(Line { charge, way: Way { filed, category: category.to_owned() } })
}

/// The rows of the answers file.
pub fn read(text: &str) -> Result<Vec<Line>, BadLine> {
    let rows = text.strip_prefix('\u{feff}').unwrap_or(text).lines().enumerate();
    rows.filter(|r| !r.1.is_empty()).map(|(n, r)| line(r).ok_or(BadLine(n + 1))).collect()
}

/// What tells a charge in the answers file: its day, cents and first description.
type Named<'a> = ((i32, u8, u8), i64, &'a str);

/// The file's name for each account: the one most of whose rows are charges of it.
fn labels(ledger: &Ledger, charges: &[TransactionId], lines: &[Line]) -> BTreeMap<AccountId, String> {
    let mut named: BTreeMap<Named, Vec<&str>> = BTreeMap::new();
    for l in lines {
        let (day, cents, account, text) = name(&l.charge);
        named.entry((day, cents, text)).or_default().push(account);
    }
    let mut votes: BTreeMap<AccountId, BTreeMap<&str, u32>> = BTreeMap::new();
    for r in charges.iter().filter_map(|t| ledger.row(t)) {
        let text = r.texts.first().map_or("", String::as_str);
        let of = named.get(&((r.date.year, r.date.month, r.date.day), r.amount.cents(), text));
        for label in of.into_iter().flatten() {
            *votes.entry(r.account.clone()).or_default().entry(*label).or_default() += 1;
        }
    }
    let most = |v: BTreeMap<&str, u32>| v.into_iter().max_by_key(|x| x.1).map(|x| x.0.to_owned());
    votes.into_iter().filter_map(|(a, v)| Some((a, most(v)?))).collect()
}

/// The list of work of a year as the figures take it. `category` gives the file's word for one of
/// his categories.
pub fn list(ledger: &Ledger, lines: &[Line], year: i32, category: &dyn Fn(&CategoryId) -> String) -> List {
    let todo = ledger.todo(year);
    let grouped = todo.suggested.iter().chain(&todo.groups);
    let ids = |g: &harvest_core::file::todo::Group| g.charges.iter().map(|c| c.0.clone()).collect::<Vec<_>>();
    let mut all: Vec<(Vec<TransactionId>, Option<Way>)> = grouped
        .map(|g| {
            let usual = match &g.suggestion {
                Suggestion::Usual { side: Side::Business(c), .. } => Some(Way { filed: Filed::Business, category: category(c) }),
                Suggestion::Usual { side: Side::Personal, .. } => Some(Way { filed: Filed::Personal, category: String::new() }),
                _ => None,
            };
            (ids(g), usual)
        })
        .collect();
    // Held charges are to be sorted too, those behind a question included.
    let apps = todo.apps.iter().map(|a| &a.frees);
    let asked = todo.sources.iter().map(|s| &s.charges).chain(apps).chain(todo.routes.iter().map(|r| &r.charges));
    all.extend(asked.clone().flatten().map(|t| (vec![t.clone()], None)));
    all.extend(todo.held.iter().chain(&todo.checks).map(|t| (vec![t.clone()], None)));
    let every: Vec<TransactionId> = all.iter().flat_map(|g| g.0.iter().cloned()).collect();
    let labels = labels(ledger, &every, lines);
    let charge = |t: &TransactionId| -> Option<Charge> {
        let r = ledger.row(t)?;
        let account = labels.get(&r.account).cloned().unwrap_or_default();
        let text = r.texts.first().cloned().unwrap_or_default();
        Some(Charge { day: r.date, cents: r.amount.cents(), account, text })
    };
    let mut questions = vec![];
    questions.extend((!todo.whose.is_empty()).then_some(0));
    questions.extend(todo.own_return.then_some(0));
    questions.extend(asked.map(|charges| charges.len() as u32));
    let groups = all.into_iter().map(|(ids, usual)| Group { charges: ids.iter().filter_map(charge).collect(), usual }).collect();
    List { questions, groups }
}

/// What tells two charges apart, in an order.
type Name<'a> = ((i32, u8, u8), i64, &'a str, &'a str);

fn name(c: &Charge) -> Name<'_> {
    ((c.day.year, c.day.month, c.day.day), c.cents, &c.account, &c.text)
}

fn size(cents: i64) -> u128 {
    u128::from(cents.unsigned_abs())
}

/// A group with the file's answer for each charge: how much money goes each way, and how much has
/// no answer.
struct Answered {
    ways: BTreeMap<Way, u128>,
    unanswered: u128,
    accepted: bool,
}

#[derive(Default)]
struct Count {
    figures: Figures,
    told: [bool; 3],
    sorted: u128,
    total: u128,
}

impl Count {
    fn share(&self) -> u32 {
        (self.sorted * 100).checked_div(self.total).map_or(100, |s| s as u32)
    }

    fn enough(&self) -> bool {
        self.sorted * 100 >= self.total * ENOUGH
    }

    /// Money he has filed: moved money leaves the share, the rest is sorted.
    fn file(&mut self, way: &Way, money: u128) {
        match way.filed {
            Filed::Moved => self.total -= money,
            _ => self.sorted += money,
        }
    }

    fn click(&mut self, decisions: u32) {
        self.figures.decisions += decisions;
        self.figures.clicks += 1;
        let share = self.share();
        for (i, mark) in TOLD.iter().enumerate() {
            if !self.told[i] && self.figures.decisions >= *mark {
                (self.told[i], self.figures.after[i]) = (true, share);
            }
        }
    }
}

/// Takes the list in its order until 90% of the money is sorted. A question is one decision and one
/// click. The accepted list is one click and a decision for each merchant in it. A group filed in k
/// ways is k decisions and k clicks, the most money first. `year`: the rows of other years are left
/// out.
pub fn count(list: &List, lines: &[Line], year: i32) -> Figures {
    let mut answers: BTreeMap<Name<'_>, VecDeque<&Way>> = BTreeMap::new();
    for l in lines.iter().filter(|l| l.charge.day.year == year) {
        answers.entry(name(&l.charge)).or_default().push_back(&l.way);
    }
    let mut count = Count::default();
    let mut groups = vec![];
    for group in &list.groups {
        let mut answered = Answered { ways: BTreeMap::new(), unanswered: 0, accepted: group.usual.is_some() };
        for charge in &group.charges {
            let money = size(charge.cents);
            count.total += money;
            let way = answers.get_mut(&name(charge)).and_then(VecDeque::pop_front);
            // He unticks a suggestion that is wrong for any of its charges.
            answered.accepted &= way.is_some() && way == group.usual.as_ref();
            match way {
                Some(way) => *answered.ways.entry(way.clone()).or_default() += money,
                None => answered.unanswered += money,
            }
        }
        groups.push(answered);
    }
    count.figures.without_charge = answers.values().map(|rows| rows.len() as u32).sum();
    for held in &list.questions {
        count.figures.held += held;
        count.figures.answers_for_held += u32::from(*held > 0);
        count.click(1);
    }
    walk(&mut count, &groups);
    let share = count.share();
    for (after, told) in count.figures.after.iter_mut().zip(count.told) {
        if !told {
            *after = share;
        }
    }
    count.figures
}

/// The accepted list first, then every other group.
fn walk(count: &mut Count, groups: &[Answered]) {
    if count.enough() {
        return;
    }
    let listed = groups.iter().filter(|g| g.accepted);
    let merchants = listed.clone().count() as u32;
    if merchants > 0 {
        for (way, money) in listed.flat_map(|g| &g.ways) {
            count.file(way, *money);
        }
        count.click(merchants);
    }
    for group in groups.iter().filter(|g| !g.accepted) {
        let mut ways: Vec<(&Way, &u128)> = group.ways.iter().collect();
        ways.sort_by(|a, b| b.1.cmp(a.1).then_with(|| a.0.cmp(b.0)));
        for (way, money) in ways {
            if count.enough() {
                return;
            }
            count.file(way, *money);
            count.click(1);
        }
    }
}
