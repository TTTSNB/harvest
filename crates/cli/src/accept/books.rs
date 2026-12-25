//! `harvest-cli accept`, the second half (W4-release, task T7): his own workbooks against HARVEST's. The
//! owner has made a workbook by hand for his accountant for three years; HARVEST may take over only if,
//! with his answers put in, it comes to his totals, or every cent of the difference has a line that says
//! why. Pure: plain structs in, checks and tables out, apart from the command so that tests reach them.
//!
//! A yes is true: for each of his categories in each year HARVEST's total is his, or the lines that no
//! payment is joined to, and the payments that no line is joined to, make up the difference to the cent,
//! one by one. What is left over is a no, never a remainder that is called "other". Nothing here is said
//! on the screen but counts: the tables hold the words.
use super::{hex, Check, Sign, Signed};
use crate::{
    effort::Figures,
    past_check::{column_letters, day_number, day_text, Plan},
};
use harvest_core::{
    file::past::compared,
    money::Money,
    read::{book::Sort, Date},
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::Path,
};

/// His category for a heading, as books.tsv says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Category {
    Cost(String),
    /// "No cost of the business": the line is his, but in none of his categories.
    NoCost,
    /// books.tsv has no word for the heading.
    Unsaid,
}

/// What the join said of a line. A payment is a number of the year's own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    To(Vec<u64>),
    Open,
    Carried,
    Unmatched,
}

/// The class of a line, each in exactly one.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// A payment is joined to it.
    Joined,
    /// A line of money paid that no payment of its amount stands for on any paper of the year: its paper is missing.
    Missing,
    /// The same, but a payment of exactly its amount is on the papers and joined to no line: the names do not fit.
    Unsure,
    /// Left over from the workbook of the year before.
    Carried,
    /// Typed by hand: an estimate, a shared bill, a sum, a refund, a line in two categories; no payment can be joined.
    Typed,
    /// More than one payment could be it, or it could be more than one line.
    Open,
}

impl Class {
    pub fn name(self) -> &'static str {
        match self {
            Class::Joined => "joined",
            Class::Missing => "missing",
            Class::Unsure => "unsure",
            Class::Carried => "carried",
            Class::Typed => "typed",
            Class::Open => "open",
        }
    }
}

/// A payment on the papers of the year, of the amount of a line that nothing was joined to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Near {
    pub day: Date,
    pub shop: String,
    pub paper: String,
    pub page: String,
    /// Its day is the line's own.
    pub same_day: bool,
}

/// A payment of the papers, as far as a line of his is held against it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cand {
    pub day: Date,
    pub cents: i64,
    /// Some line of his is joined to it already.
    pub taken: bool,
    /// The records hold it back: it is no payment yet.
    pub held: bool,
}

/// Which of the payments (by place in `pool`, the same day first) a line of money paid, of one payment of
/// `one` cents or `whole` for all of them, may be that no line is joined to: of exactly that amount, not held,
/// and of the year or the month before or after it. At most three, the day he wrote first, then the nearest.
/// The bool: the day is his own.
pub fn nearest(year: i32, day: Option<Date>, one: i64, whole: i64, pool: &[Cand]) -> Vec<(usize, bool)> {
    let (first, last) = (day_number(&Date { year: year - 1, month: 12, day: 1 }), day_number(&Date { year: year + 1, month: 1, day: 31 }));
    let mut found: Vec<(i64, usize)> = pool
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.held && !c.taken && (first..=last).contains(&day_number(&c.day)) && [one.saturating_abs(), whole.saturating_abs()].contains(&c.cents.saturating_abs()))
        .map(|(n, c)| (day.as_ref().map_or(i64::MAX, |d| (day_number(d) - day_number(&c.day)).abs()), n))
        .collect();
    found.sort_by_key(|(apart, n)| (*apart, pool[*n].day, *n));
    found.into_iter().take(3).map(|(apart, n)| (n, apart == 0)).collect()
}

/// What a signature by class covers: a class of a year, as many lines, of exactly this sum. The words he
/// writes are the five classes of what is not joined.
pub const SIGNABLE: [&str; 5] = ["missing", "unsure", "carried", "open", "typed"];

/// What a signature by class is held to: it changes when the count or the sum does.
pub fn class_mark(year: i32, class: &str, count: u64, cents: i64) -> [u8; 32] {
    mark_of(&["harvest-accept-class-1".to_owned(), year.to_string(), class.to_owned(), count.to_string(), cents.to_string()])
}

/// One line of his workbook. `cents` is the whole line, money out positive: the amount times how often.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub sheet: u32,
    pub column: u32,
    pub row: u32,
    pub heading: String,
    pub category: Category,
    pub name: String,
    /// The day as he wrote it, or none.
    pub day: String,
    pub cents: i64,
    pub times: u32,
    pub sort: Sort,
    pub said: Said,
    /// Up to three payments of exactly its amount that no line is joined to, the same day first; only for
    /// a line of money paid that nothing was joined to.
    pub near: Vec<Near>,
}

/// A total of his, with the figure it says and the figure its own cells add up to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct His {
    pub sheet: u32,
    pub column: u32,
    pub row: u32,
    pub heading: String,
    pub category: Category,
    pub says: i64,
    pub adds: i64,
}

/// A payment (one piece of it) that HARVEST counts as his cost, in one of his categories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pay {
    pub number: u64,
    pub category: String,
    pub cents: i64,
    pub day: Date,
    pub shop: String,
    pub paper: String,
    pub page: String,
}

/// What is known of one year, once his answers are in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Year {
    pub year: i32,
    pub lines: Vec<Line>,
    pub totals: Vec<His>,
    /// Lines with no amount: they cannot change a total, and stand in no class.
    pub empty: u64,
    /// Numbers in his category columns that no total adds.
    pub outside: u64,
    /// Sheets with amounts that no total of his fits (a total typed as a number is one): what is on them is
    /// not compared, so he signs each, by its number and name, or it is a no.
    pub unused: Vec<(u32, String)>,
    pub pays: Vec<Pay>,
    /// What the plan of the year says each of his categories comes to; none: no plan could be made.
    pub plan: Option<BTreeMap<String, i64>>,
    /// Where HARVEST has a payment that a line is joined to, when it is in none of his categories.
    pub elsewhere: BTreeMap<u64, String>,
    /// Payments of HARVEST's that come after this day, and are joined to no line, are not asked for: the
    /// year is not over, and the workbook holds the lines entered so far.
    pub until: Option<Date>,
    /// The lines (sheet, column, row) whose answer the records did not take.
    pub refused: Vec<(u32, u32, u32)>,
}

/// The class of a line.
pub fn class_of(line: &Line) -> Class {
    match &line.said {
        Said::To(_) => Class::Joined,
        Said::Carried => Class::Carried,
        Said::Open => Class::Open,
        Said::Unmatched if line.sort == Sort::Payment && line.near.is_empty() => Class::Missing,
        Said::Unmatched if line.sort == Sort::Payment => Class::Unsure,
        Said::Unmatched => Class::Typed,
    }
}

fn mark_of(parts: &[String]) -> [u8; 32] {
    let mut hash = Sha256::new();
    for part in parts {
        // The length first, so that no two lists of parts say the same.
        hash.update((part.len() as u64).to_be_bytes());
        hash.update(part.as_bytes());
    }
    hash.finalize().into()
}

/// What he signs a line by: it changes when anything of the line or its class does.
pub fn line_mark(year: i32, line: &Line) -> [u8; 32] {
    mark_of(&[
        "harvest-accept-line-1".to_owned(),
        year.to_string(),
        line.sheet.to_string(),
        line.column.to_string(),
        line.row.to_string(),
        line.heading.clone(),
        line.name.clone(),
        line.day.clone(),
        line.cents.to_string(),
        line.times.to_string(),
        class_of(line).name().to_owned(),
    ])
}

/// What he signs a payment by; `n` tells apart payments that are alike in everything else.
pub fn payment_mark(year: i32, day: &Date, cents: i64, shop: &str, category: &str, n: u32) -> [u8; 32] {
    mark_of(&[
        "harvest-accept-payment-1".to_owned(),
        year.to_string(),
        day_text(day),
        cents.to_string(),
        shop.to_owned(),
        category.to_owned(),
        n.to_string(),
    ])
}

fn money(cents: i64) -> String {
    Money::from_cents(cents).to_string()
}

fn cell(column: u32, row: u32) -> String {
    format!("{}{row}", column_letters(column))
}

fn category_name(category: &Category) -> String {
    match category {
        Category::Cost(name) => name.clone(),
        Category::NoCost => "no cost of the business".to_owned(),
        Category::Unsaid => String::new(),
    }
}

/// The rows of a table, the largest first by the key, then by their words; a text made harmless to a
/// spreadsheet program.
fn table(heading: &[&str], mut rows: Vec<((i64, i64), Vec<String>)>) -> String {
    rows.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut out = heading.join("\t") + "\n";
    for (_, row) in rows {
        out += &row.iter().map(|c| crate::past_check::plain(c)).collect::<Vec<_>>().join("\t");
        out.push('\n');
    }
    out
}

/// What the counts of all the years come to, and the rows of the tables.
#[derive(Default)]
struct Tally {
    lines: u64,
    empty: u64,
    outside: u64,
    unsaid: u64,
    unused: u64,
    refused: u64,
    unplanned: u64,
    classes: BTreeMap<Class, u64>,
    payments: u64,
    signed: u64,
    left: u64,
    categories: u64,
    equal: u64,
    explained: u64,
    wrong: u64,
    said: Vec<((i64, i64), Vec<String>)>,
    summary: Vec<((i64, i64), Vec<String>)>,
    categories_rows: Vec<((i64, i64), Vec<String>)>,
    spots: Vec<((i64, i64), Vec<String>)>,
}

/// What is known of one of his categories in one year.
#[derive(Default)]
struct Acc {
    his: i64,
    lines: i64,
    /// His lines that no payment is joined to.
    apart: i64,
    plan: i64,
    /// What the payments of the category add up to.
    pieces: i64,
    /// Of these, those after the day he stopped, that no line is joined to.
    later: i64,
    /// The payments that no line is joined to, and that are not later.
    only: i64,
    /// A cell of his that leads to the category.
    spot: Option<(u32, String)>,
}

/// One place where something is not as it should be, for `spots.tsv`.
struct Spot<'a> {
    year: &'a str,
    category: &'a str,
    what: &'a str,
    sheet: String,
    cell: String,
    expected: i64,
    found: i64,
    paper: String,
    page: String,
}

impl Spot<'_> {
    fn row(&self) -> ((i64, i64), Vec<String>) {
        let difference = self.found.saturating_sub(self.expected);
        let fields = [
            self.year.to_owned(),
            self.category.to_owned(),
            self.what.to_owned(),
            self.sheet.clone(),
            self.cell.clone(),
            money(self.expected),
            money(self.found),
            money(difference),
            self.paper.clone(),
            self.page.clone(),
        ];
        ((difference.saturating_abs(), 0), fields.to_vec())
    }
}

/// The checks of one year: its lines in their classes, the payments that no line is joined to, and each of
/// his categories against HARVEST's. Returns the table of what is not joined.
fn one_year(y: &Year, signed: &Signed, t: &mut Tally, marks: &mut BTreeSet<(Sign, [u8; 32])>) -> String {
    let year = y.year.to_string();
    t.lines += y.lines.len() as u64;
    t.empty += y.empty;
    t.outside += y.outside;
    t.refused += y.refused.len() as u64;
    let said = |what: &str, sheet: String, at: String, text: String| vec![year.clone(), what.to_owned(), sheet, at, text, String::new()];
    if y.plan.is_none() {
        t.unplanned += 1;
        t.said.push(((i64::MAX, 0), said("the plan of the year could not be made", String::new(), String::new(), String::new())));
    }
    for (sheet, column, row) in &y.refused {
        t.said.push(((1, 0), said("the records did not take the answer made from this line", sheet.to_string(), cell(*column, *row), String::new())));
    }
    let mut unsaid: BTreeMap<(u32, &str), (u64, String)> = BTreeMap::new();
    for l in y.lines.iter().filter(|l| l.category == Category::Unsaid) {
        t.unsaid += 1;
        unsaid.entry((l.sheet, l.heading.as_str())).or_insert_with(|| (0, cell(l.column, l.row))).0 += 1;
    }
    for ((sheet, heading), (n, at)) in unsaid {
        t.said.push(((n as i64, 0), said(&format!("books.tsv has no word for this heading ({n} lines)"), sheet.to_string(), at, heading.to_owned())));
    }
    for (sheet, name) in &y.unused {
        let mark = mark_of(&["harvest-accept-sheet-1".to_owned(), year.clone(), sheet.to_string(), name.clone()]);
        marks.insert((Sign::Line, mark));
        if !signed.has(Sign::Line, &mark) {
            t.unused += 1;
            let mut row = said("no total of his fits this sheet, so what is on it is not compared", sheet.to_string(), String::new(), name.clone());
            row[5] = hex(&mark);
            t.said.push(((1, 0), row));
        }
    }
    if y.outside > 0 {
        t.said.push(((0, 0), said("numbers in his category columns that no total adds, which no total counts", String::new(), String::new(), y.outside.to_string())));
    }

    // The payments by category and number: what each adds up to, and the first of its pieces.
    let mut agg: BTreeMap<(&str, u64), (i64, usize)> = BTreeMap::new();
    for (i, p) in y.pays.iter().enumerate() {
        let e = agg.entry((p.category.as_str(), p.number)).or_insert((0, i));
        e.0 = e.0.saturating_add(p.cents);
    }
    // The lines that are joined to a payment, by the payment and the category of the line.
    let mut joined_by: BTreeMap<(&str, u64), Vec<&Line>> = BTreeMap::new();
    for l in &y.lines {
        if let (Category::Cost(c), Said::To(numbers)) = (&l.category, &l.said) {
            for n in numbers.iter().collect::<BTreeSet<_>>() {
                joined_by.entry((c.as_str(), *n)).or_default().push(l);
            }
        }
    }

    let mut acc: BTreeMap<&str, Acc> = BTreeMap::new();
    let mut bad: BTreeMap<&str, usize> = BTreeMap::new();
    let mut spots: Vec<Spot<'_>> = vec![];
    for h in &y.totals {
        let Category::Cost(c) = &h.category else { continue };
        let a = acc.entry(c.as_str()).or_default();
        a.his = a.his.saturating_add(h.says);
        a.spot.get_or_insert_with(|| (h.sheet, cell(h.column, h.row)));
        if h.says != h.adds {
            *bad.entry(c.as_str()).or_default() += 1;
            spots.push(Spot { year: &year, category: c, what: "his total is not what its own cells add up to", sheet: h.sheet.to_string(), cell: cell(h.column, h.row), expected: h.says, found: h.adds, paper: String::new(), page: String::new() });
        }
    }
    let mut listed: Vec<((i64, i64), Vec<String>)> = vec![];
    let mut per_class: BTreeMap<&'static str, (u64, i64)> = BTreeMap::new();
    // What is left of each class once the lines signed one by one are taken off: what a signature by class
    // covers, if it says exactly this many lines of exactly this sum.
    let mut left_of: BTreeMap<&'static str, (u64, i64)> = BTreeMap::new();
    for l in &y.lines {
        let class = class_of(l);
        if class != Class::Joined && matches!(l.category, Category::Cost(_)) && !signed.has(Sign::Line, &line_mark(y.year, l)) {
            let left = left_of.entry(class.name()).or_default();
            *left = (left.0 + 1, left.1.saturating_add(l.cents));
        }
    }
    let by_class: BTreeMap<&str, bool> = left_of
        .iter()
        .map(|(class, (n, cents))| {
            let mark = class_mark(y.year, class, *n, *cents);
            marks.insert((Sign::Class, mark));
            (*class, signed.has(Sign::Class, &mark))
        })
        .collect();
    for l in &y.lines {
        let class = class_of(l);
        *t.classes.entry(class).or_default() += 1;
        let sum = per_class.entry(class.name()).or_default();
        *sum = (sum.0 + 1, sum.1.saturating_add(l.cents));
        let Category::Cost(c) = &l.category else {
            // No category to hold it: its figure is in none of his totals, and nothing is signed.
            if class != Class::Joined {
                listed.push(((l.cents.saturating_abs(), 0), line_row(l, class, &category_name(&l.category), "not needed", &[0; 32])));
            }
            continue;
        };
        let a = acc.entry(c.as_str()).or_default();
        a.lines = a.lines.saturating_add(l.cents);
        a.spot.get_or_insert_with(|| (l.sheet, cell(l.column, l.row)));
        if class == Class::Joined {
            continue;
        }
        a.apart = a.apart.saturating_add(l.cents);
        let mark = line_mark(y.year, l);
        marks.insert((Sign::Line, mark));
        let state = if signed.has(Sign::Line, &mark) {
            t.signed += 1;
            "yes"
        } else if by_class.get(class.name()).copied().unwrap_or(false) {
            t.signed += 1;
            "class"
        } else {
            t.left += 1;
            "no"
        };
        listed.push(((l.cents.saturating_abs(), 0), line_row(l, class, c, state, &mark)));
    }
    if let Some(plan) = &y.plan {
        for (c, total) in plan {
            acc.entry(c.as_str()).or_default().plan = *total;
        }
    }

    // The payments no line is joined to: HARVEST counts them as his cost and his workbook has no line.
    let until = y.until.map(|u| day_number(&u));
    let mut alike: BTreeMap<(String, i64, String, String), u32> = BTreeMap::new();
    let mut only_sum = (0u64, 0i64);
    let mut later_sum = (0u64, 0i64);
    for ((c, n), (cents, first)) in &agg {
        let a = acc.entry(*c).or_default();
        a.pieces = a.pieces.saturating_add(*cents);
        if joined_by.contains_key(&(*c, *n)) {
            continue;
        }
        let p = &y.pays[*first];
        let row = |class: &str, state: &str, mark: &[u8; 32]| {
            let fields: [&str; 14] = [class, "", "", &p.shop, &day_text(&p.day), "", c, "", &money(*cents), &p.paper, &p.page, &if *mark == [0; 32] { String::new() } else { hex(mark) }, state, ""];
            fields.iter().map(|f| (*f).to_owned()).collect::<Vec<String>>()
        };
        if until.is_some_and(|u| day_number(&p.day) > u) {
            a.later = a.later.saturating_add(*cents);
            later_sum = (later_sum.0 + 1, later_sum.1.saturating_add(*cents));
            listed.push(((cents.saturating_abs(), 0), row("later", "not needed", &[0; 32])));
            continue;
        }
        a.only = a.only.saturating_add(*cents);
        only_sum = (only_sum.0 + 1, only_sum.1.saturating_add(*cents));
        t.payments += 1;
        let seen = alike.entry((day_text(&p.day), *cents, p.shop.clone(), (*c).to_owned())).or_insert(0);
        *seen += 1;
        let mark = payment_mark(y.year, &p.day, *cents, &p.shop, c, *seen);
        marks.insert((Sign::Payment, mark));
        let state = if signed.has(Sign::Payment, &mark) {
            t.signed += 1;
            "yes"
        } else {
            t.left += 1;
            "no"
        };
        listed.push(((cents.saturating_abs(), 0), row("payment", state, &mark)));
    }
    for (name, (n, cents)) in [("payment", only_sum), ("later", later_sum)] {
        if n > 0 {
            per_class.insert(name, (n, cents));
        }
    }
    for (class, (n, cents)) in &per_class {
        // What a signature by class has to say of this class: how many lines are left, and their sum in cents.
        let (left, left_cents) = left_of.get(class).copied().map_or((String::new(), String::new()), |(n, c)| (n.to_string(), c.to_string()));
        t.summary.push(((cents.saturating_abs(), 0), vec![year.clone(), (*class).to_owned(), n.to_string(), money(*cents), left, left_cents]));
    }

    // A line that is joined has what its payments are: nothing else is a line that is joined.
    for l in &y.lines {
        let (Category::Cost(c), Said::To(numbers)) = (&l.category, &l.said) else { continue };
        let ns: BTreeSet<&u64> = numbers.iter().collect();
        let got = ns.iter().filter_map(|n| agg.get(&(c.as_str(), **n))).fold(0i64, |sum, a| sum.saturating_add(a.0));
        if got != l.cents {
            *bad.entry(c.as_str()).or_default() += 1;
            let first = ns.iter().find_map(|n| agg.get(&(c.as_str(), **n)).map(|a| &y.pays[a.1]));
            let elsewhere = ns.iter().find_map(|n| y.elsewhere.get(*n)).cloned();
            let what = if got == 0 { "this line has a payment, which HARVEST counts elsewhere or not at all" } else { "this line is not what its payments are" };
            let paper = elsewhere.or_else(|| first.map(|p| p.paper.clone())).unwrap_or_default();
            spots.push(Spot { year: &year, category: c, what, sheet: l.sheet.to_string(), cell: cell(l.column, l.row), expected: l.cents, found: got, paper, page: first.map(|p| p.page.clone()).unwrap_or_default() });
        }
    }
    for ((c, n), lines) in &joined_by {
        if lines.len() < 2 {
            continue;
        }
        if let Some((cents, first)) = agg.get(&(*c, *n)) {
            *bad.entry(*c).or_default() += 1;
            let p = &y.pays[*first];
            spots.push(Spot { year: &year, category: c, what: "this payment is joined to more than one line", sheet: lines[0].sheet.to_string(), cell: cell(lines[0].column, lines[0].row), expected: *cents, found: cents.saturating_mul(lines.len() as i64), paper: p.paper.clone(), page: p.page.clone() });
        }
    }

    // Each of his categories against HARVEST's.
    for (c, a) in &acc {
        let harvest = a.plan.saturating_sub(a.later);
        let by_lines = a.only.saturating_sub(a.apart);
        let difference = harvest.saturating_sub(a.his);
        let left = difference.saturating_sub(by_lines);
        let (sheet, at) = a.spot.clone().unwrap_or_default();
        let sheet = if a.spot.is_some() { sheet.to_string() } else { String::new() };
        if a.his != a.lines {
            *bad.entry(*c).or_default() += 1;
            spots.push(Spot { year: &year, category: c, what: "his total is not what his lines add up to", sheet: sheet.clone(), cell: at.clone(), expected: a.his, found: a.lines, paper: String::new(), page: String::new() });
        }
        if y.plan.is_some() && a.plan != a.pieces {
            *bad.entry(*c).or_default() += 1;
            spots.push(Spot { year: &year, category: c, what: "the plan's total of the category is not what its payments add up to", sheet: String::new(), cell: String::new(), expected: a.plan, found: a.pieces, paper: String::new(), page: String::new() });
        }
        let ok = left == 0 && !bad.contains_key(*c);
        if left != 0 {
            spots.push(Spot { year: &year, category: c, what: "a difference that no line and no payment explains", sheet, cell: at, expected: difference, found: by_lines, paper: String::new(), page: String::new() });
        }
        t.categories += 1;
        match (ok, harvest == a.his) {
            (true, true) => t.equal += 1,
            (true, false) => t.explained += 1,
            (false, _) => t.wrong += 1,
        }
        let fields = [year.clone(), (*c).to_owned(), money(a.his), money(harvest), money(difference), money(by_lines), money(left), if ok { "yes" } else { "no" }.to_owned()];
        t.categories_rows.push(((left.saturating_abs(), difference.saturating_abs()), fields.to_vec()));
    }
    t.spots.extend(spots.iter().map(Spot::row));
    table(&["class", "sheet", "cell", "text", "day", "heading", "category", "his", "harvest", "paper", "page", "mark", "signed", "near"], listed)
}

/// A row of `lines-<year>.tsv` for a line of his.
fn line_row(l: &Line, class: Class, category: &str, state: &str, mark: &[u8; 32]) -> Vec<String> {
    vec![
        class.name().to_owned(),
        l.sheet.to_string(),
        cell(l.column, l.row),
        l.name.clone(),
        l.day.clone(),
        l.heading.clone(),
        category.to_owned(),
        money(l.cents),
        String::new(),
        String::new(),
        String::new(),
        if *mark == [0; 32] { String::new() } else { hex(mark) },
        state.to_owned(),
        l.near.iter().map(|n| format!("{} {} {} {}{}", day_text(&n.day), n.shop, n.paper, n.page, if n.same_day { " (same day)" } else { "" })).collect::<Vec<_>>().join(" | "),
    ]
}

/// What the checks of his workbooks come to, the tables beside them, and the marks of what may be signed.
pub struct Output {
    /// `workbooks`, `lines` and `totals`.
    pub checks: Vec<Check>,
    /// More tables, by name: `lines-<year>` for each year and `spots`.
    pub tables: Vec<(String, String)>,
    /// The lines and payments that are wrong now and that may be signed, by their marks.
    pub marks: BTreeSet<(Sign, [u8; 32])>,
}

/// The checks G2a, G2b and G3: `wanted` are the years that each must have a workbook.
pub fn judge(years: &[Year], wanted: &[i32], signed: &Signed) -> Output {
    let mut t = Tally::default();
    let mut marks = BTreeSet::new();
    let mut tables = vec![];
    for y in years {
        let listed = one_year(y, signed, &mut t, &mut marks);
        tables.push((format!("lines-{}", y.year), listed));
    }
    let present: BTreeSet<i32> = years.iter().map(|y| y.year).collect();
    let without: Vec<i32> = wanted.iter().copied().filter(|w| !present.contains(w)).collect();
    for w in &without {
        t.said.push(((i64::MAX, 0), vec![w.to_string(), "no workbook of this year in books.tsv".to_owned(), String::new(), String::new(), String::new(), String::new()]));
    }
    let count = |class: Class| t.classes.get(&class).copied().unwrap_or(0);
    let workbooks = Check {
        name: "workbooks",
        counts: vec![
            ("years", present.len() as u64),
            ("without", without.len() as u64),
            ("lines", t.lines),
            ("empty", t.empty),
            ("outside", t.outside),
            ("unsaid", t.unsaid),
            ("unused", t.unused),
            ("refused", t.refused),
            ("unplanned", t.unplanned),
        ],
        looked: t.lines,
        yes: without.is_empty() && t.lines > 0 && t.unsaid == 0 && t.unused == 0 && t.refused == 0 && t.unplanned == 0,
        table: table(&["year", "what", "sheet", "cell", "text", "mark"], std::mem::take(&mut t.said)),
    };
    let lines = Check {
        name: "lines",
        counts: vec![
            ("lines", t.lines),
            ("joined", count(Class::Joined)),
            ("missing", count(Class::Missing)),
            ("unsure", count(Class::Unsure)),
            ("carried", count(Class::Carried)),
            ("typed", count(Class::Typed)),
            ("open", count(Class::Open)),
            ("payments", t.payments),
            ("signed", t.signed),
            ("left", t.left),
        ],
        looked: t.lines,
        yes: t.lines > 0 && t.left == 0,
        table: table(&["year", "class", "lines", "cents", "left", "left-cents"], std::mem::take(&mut t.summary)),
    };
    let totals = Check {
        name: "totals",
        counts: vec![("years", present.len() as u64), ("categories", t.categories), ("equal", t.equal), ("explained", t.explained), ("wrong", t.wrong)],
        looked: t.categories,
        yes: without.is_empty() && t.categories > 0 && t.wrong == 0,
        table: table(&["year", "category", "his", "harvest", "difference", "by-lines", "left", "ok"], std::mem::take(&mut t.categories_rows)),
    };
    tables.push(("spots".to_owned(), table(&["year", "category", "what", "sheet", "cell", "expected", "found", "difference", "paper", "page"], std::mem::take(&mut t.spots))));
    Output { checks: vec![workbooks, lines, totals], tables, marks }
}

/// The names the headings of his workbooks are given in `books.tsv`, each category in one spelling: the
/// first, where two names are one when compared.
pub fn canonical(plan: &Plan) -> Plan {
    let mut spelled: BTreeMap<String, String> = BTreeMap::new();
    let headings = plan
        .headings
        .iter()
        .map(|(heading, category)| {
            let category = category.as_ref().map(|c| spelled.entry(compared(c)).or_insert_with(|| c.clone()).clone());
            (heading.clone(), category)
        })
        .collect();
    Plan { books: plan.books.clone(), headings }
}

/// The workbooks of the plan, a path that is not absolute taken to lie below `dir`.
pub fn resolved(plan: Plan, dir: &Path) -> Plan {
    let books = plan.books.into_iter().map(|(path, year)| (if path.is_absolute() { path } else { dir.join(path) }, year)).collect();
    Plan { books, headings: plan.headings }
}

// ---- what he wants of the effort ----

/// The number of the line, and nothing of what it says.
#[derive(Debug, PartialEq, Eq)]
pub struct BadTarget(pub usize);

impl fmt::Display for BadTarget {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {} of targets.txt is not in its form", self.0)
    }
}

/// For each year, the most decisions that may be needed to sort 90% of its money.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Targets(pub BTreeMap<i32, u32>);

impl Targets {
    /// Lines `decisions<TAB>year<TAB>most`, a year once. Empty lines and lines that begin with `#` are
    /// skipped.
    ///
    /// # Errors
    /// The first line that is not in its form.
    pub fn read(text: &str) -> Result<Targets, BadTarget> {
        let mut out = BTreeMap::new();
        let lines = text.strip_prefix('\u{feff}').unwrap_or(text).lines().enumerate();
        for (n, line) in lines.filter(|(_, l)| !l.is_empty() && !l.starts_with('#')) {
            // Digits and no more, up to so many, as a number.
            let number = |x: &str, most: usize| Some(x).filter(|x| !x.is_empty() && x.len() <= most && x.bytes().all(|b| b.is_ascii_digit()))?.parse::<u32>().ok();
            let ["decisions", year, most] = line.split('\t').collect::<Vec<_>>()[..] else { return Err(BadTarget(n + 1)) };
            let (Some(year), Some(most)) = (number(year, 4).and_then(|y| i32::try_from(y).ok()), number(most, 9)) else {
                return Err(BadTarget(n + 1));
            };
            if year.to_string().len() != 4 || out.insert(year, most).is_some() {
                return Err(BadTarget(n + 1));
            }
        }
        Ok(Targets(out))
    }
}

/// G12: the decisions that sort 90% of each year's money, as `harvest-cli effort` counts them, against
/// what he wrote down before the run. A year without a count or without a target is a no.
pub fn effort(figures: &[(i32, Figures)], wanted: &[i32], targets: &Targets) -> Check {
    let (mut looked, mut targeted, mut decisions, mut over, mut rows) = (0u64, 0u64, 0u64, 0u64, vec![]);
    for year in wanted {
        let found = figures.iter().find(|f| f.0 == *year).map(|f| f.1);
        let target = targets.0.get(year).copied();
        looked += u64::from(found.is_some());
        targeted += u64::from(target.is_some());
        decisions += u64::from(found.map_or(0, |f| f.decisions));
        let fits = matches!((found, target), (Some(f), Some(most)) if f.decisions <= most && f.without_charge == 0);
        over += u64::from(!fits);
        let (f, show) = (found.unwrap_or_default(), |n: u32| n.to_string());
        let fields = [
            year.to_string(),
            found.map_or(String::new(), |f| show(f.decisions)),
            target.map_or(String::new(), show),
            show(f.clicks),
            show(f.after[0]),
            show(f.after[1]),
            show(f.after[2]),
            show(f.held),
            show(f.answers_for_held),
            show(f.without_charge),
            if fits { "yes" } else { "no" }.to_owned(),
        ];
        rows.push(((i64::from(!fits), i64::from(f.decisions)), fields.to_vec()));
    }
    Check {
        name: "effort",
        counts: vec![("years", looked), ("targets", targeted), ("decisions", decisions), ("over", over)],
        looked,
        yes: !wanted.is_empty() && over == 0,
        table: table(&["year", "decisions", "target", "clicks", "after-10", "after-25", "after-50", "held", "answers-for-held", "rows-without-a-charge", "ok"], rows),
    }
}
