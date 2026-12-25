//! What is open in a year, in words that are true (`W3-export` 7.1), and which group a stored file
//! is in. One function makes the list for the screen and for the first sheet; each line says only
//! what the core gives. Every `match` here names every variant: a new kind of `Open`, `Place` or
//! `Why` does not compile until it has its line.
use super::{About, ExportRows, Group, LeftOut, OpenItem, QuietGap, YearAccount, YearPaper};
use crate::{
    cut::long_numbers,
    file::{
        days::Missing,
        ledger::{Open, OutIn, Place, Why},
    },
    model::{ids::*, Held, State},
    money::Money,
    read::Date,
};
use std::collections::{BTreeMap, HashMap};

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

// ---- the groups of stored files ----

/// The group a file that was set aside is in (section 7.1), by the name its refusal is stored under
/// and the stored media type. A name that is new, or that is none of those below, is "not read": the
/// careful side, which says that its payments may be missing.
///
/// The Documents screen shows the same (`code_of` there): a statement whose layout was known and
/// whose rows could not all be read is "not counted" whatever its kind; only a PDF of an unknown
/// layout, with no text or too long, is "not read".
pub fn group(name: &str, media: &str) -> Group {
    let table = media == "text/csv";
    match name {
        "not-proven" => Group::NotProven,
        "which-account" | "may-repeat" | "report-disagrees" | "replaces-statement" | "overlaps-statement" => Group::NeedsAnswer,
        // An export that was opened and saved again is one as a list and as a spreadsheet.
        "section-total" | "total" | "balance" | "row-sum" | "broken-chain" | "resaved" => Group::NotCounted,
        _ if name.starts_with("rule-") => Group::NotCounted,
        // The reader knew a list: an export of a kind it has no name for is still not read.
        "ambiguous-layout" if table => Group::NotRead,
        "no-rows" if table => Group::Empty,
        // A statement or list whose layout was known and that could not be read all through: HARVEST
        // knew what it was, so it says that nothing in it is counted, and not that it did not read it.
        "bad-date" | "date-outside-period" | "bad-amount" | "unread-row" | "missing-label" | "label-conflict" | "overflow" | "no-rows" | "ambiguous-layout"
        | "cut-short" | "bad-table" | "unknown-word" => Group::NotCounted,
        // A PDF of this name is a file too long to read.
        "too-large" if table => Group::NotCounted,
        _ => Group::NotRead,
    }
}

/// Why a stored file never goes into the packet, if its refusal says so: a workbook of an earlier
/// year, or an export of HARVEST (`own-export`, which the intake stores from task A10 on).
pub fn left_out_of(name: &str) -> Option<LeftOut> {
    match name {
        "past-workbook" => Some(LeftOut::PastWorkbook),
        "own-export" => Some(LeftOut::OwnExport),
        _ => None,
    }
}

/// The group of a stored file by what became of it.
pub fn group_of(state: &State, media: &str) -> Group {
    match state {
        State::In(_) => Group::Counted,
        State::Refused { name, .. } => group(name, media),
        State::Waiting | State::Out(_) => Group::NotRead,
    }
}

/// What a stored file is, in words, where it is not a statement or a list that was read.
pub fn what_words(left_out: Option<LeftOut>, group: Group) -> &'static str {
    match (left_out, group) {
        (Some(LeftOut::PastWorkbook), _) => "Workbook of an earlier year",
        (Some(LeftOut::OwnExport), _) => "Export of HARVEST",
        (Some(LeftOut::TakenOut), _) => "Taken out",
        (Some(LeftOut::Replaced), _) => "Replaced by another file",
        (Some(LeftOut::Gone), _) => "Its stored copy could not be opened",
        (None, Group::NotCounted) => "Not counted by HARVEST",
        (None, Group::NeedsAnswer | Group::NotProven) => "Waiting for an answer",
        (None, Group::Empty) => "No payments in it",
        (None, Group::Counted) => "Read by HARVEST",
        (None, Group::NotRead) => "Not read by HARVEST",
    }
}

/// The account a place waits on or is not shown by, if it names one.
pub fn account_of(place: &Place) -> Option<&AccountId> {
    match place {
        Place::Waiting(a) | Place::Held(Why::NotShown(a)) => Some(a),
        Place::Business(_) | Place::Personal | Place::SetAside | Place::Moved | Place::Twin | Place::OtherBooks | Place::NotFinal | Place::NotFiled | Place::Held(_) => None,
    }
}

/// The day of an export: the day its name carries, else the day of the time it was stored (UTC),
/// else none. A day is never made up.
pub fn day_of(name: &str, stored: Option<i64>) -> Option<Date> {
    day_in_name(name).or_else(|| stored.map(Date::of_unix))
}

/// The day a name carries: "Rental 2025 workbook, Feb 20 2026.xlsx", also with "(2)" behind the day.
/// The core reads no clock and knows no time zone, and the app wrote the day of his own PC into the
/// name (section 6.1).
pub fn day_in_name(name: &str) -> Option<Date> {
    let stem = name.strip_suffix(".xlsx").or_else(|| name.strip_suffix(".zip"))?;
    let stem = match stem.rsplit_once(" (") {
        Some((before, rest)) if rest.strip_suffix(')').is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) => before,
        _ => stem,
    };
    let mut words = stem.rsplit(' ');
    let (year, day, month) = (words.next()?, words.next()?, words.next()?);
    let month = u8::try_from(MONTHS.iter().position(|m| *m == month)? + 1).ok()?;
    let digits = |t: &str, n: std::ops::RangeInclusive<usize>| n.contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit());
    if !digits(year, 4..=4) || !digits(day, 1..=2) {
        return None;
    }
    Date::new(year.parse().ok()?, month, day.parse().ok()?)
}

// ---- words ----

/// "$8,210.00", whatever the sign of the amount.
pub(super) fn dollars(m: Money) -> String {
    let c = m.cents().unsigned_abs();
    let whole = (c / 100).to_string();
    let mut out = String::new();
    for (i, ch) in whole.chars().enumerate() {
        if i > 0 && (whole.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    // Never a minus in a sentence: what a sum is, a sentence says in words.
    format!("${out}.{:02}", c % 100)
}

fn day(d: Date) -> String {
    format!("{} {}", MONTHS[usize::from(d.month.clamp(1, 12)) - 1], d.day)
}

pub(super) fn day_year(d: Date) -> String {
    format!("{}, {}", day(d), d.year)
}

/// "Mar 1 to Mar 31", or "Mar 5" for one day.
fn run(from: Date, to: Date) -> String {
    if from == to { day(from) } else { format!("{} to {}", day(from), day(to)) }
}

/// "A", "A and B", "A, B and C".
pub(super) fn list(items: &[String]) -> String {
    match items {
        [] => String::new(),
        [one] => one.clone(),
        [init @ .., last] => format!("{} and {last}", init.join(", ")),
    }
}

fn runs(rs: &[(Date, Date)]) -> String {
    list(&rs.iter().map(|r| run(r.0, r.1)).collect::<Vec<_>>())
}

/// How his accounts are named wherever a line names one: "Card 8820".
pub fn account_name(accounts: &[YearAccount], a: &AccountId) -> String {
    // His own word for it, with a long number in it cut, as in every text that leaves.
    long_numbers(&match accounts.iter().find(|x| x.account == *a) {
        Some(x) if x.ending.is_empty() => x.name.clone(),
        Some(x) => format!("{} {}", x.name, x.ending),
        None => "an account".to_owned(),
    })
}

/// Why a payment stands on "Not sorted" (section 4); none for a place that is no reason.
pub fn why_words(place: &Place, sent_back: bool, account: &dyn Fn(&AccountId) -> String) -> Option<String> {
    let words = match place {
        Place::NotFiled if sent_back => "Put back by the owner, to look at again".to_owned(),
        Place::NotFiled => "Not sorted yet".to_owned(),
        Place::Waiting(a) => format!("Waiting for a statement of {}", account(a)),
        Place::Held(why) => match why {
            Why::Model(Held::SourcesDisagree) => "Two files show different amounts".to_owned(),
            Why::Model(Held::SplitDiffers) => "Its amount changed after it was split".to_owned(),
            Why::Model(Held::NotAnswered) => "A question about its file is open".to_owned(),
            Why::WhichPayment => "May be the same as another payment".to_owned(),
            Why::WhichSource => "Not known which account it was paid from".to_owned(),
            Why::FiledTwice => "On two lists, sorted in two ways".to_owned(),
            Why::FiledButMoved => "Sorted, but a statement shows that the money was only moved".to_owned(),
            Why::PayOrMoved => "Pay from the business, or only moved".to_owned(),
            Why::NotMine => "Sorted, but the account is said to be another's".to_owned(),
            Why::NotShown(a) => format!("{} does not show it", account(a)),
        },
        Place::Business(_) | Place::Personal | Place::SetAside | Place::Moved | Place::Twin | Place::OtherBooks | Place::NotFinal => return None,
    };
    Some(words)
}

// ---- the lines ----

/// A file as a line names it: "P7 april.pdf", or its own name while it has no number, cut of long
/// numbers as everywhere.
fn named(p: &YearPaper) -> String {
    let name = long_numbers(&p.name);
    p.number.map_or(name.clone(), |n| format!("P{n} {name}"))
}

/// At most five names, then how many more.
fn names(files: &[&YearPaper]) -> String {
    let shown: Vec<String> = files.iter().take(5).map(|p| named(p)).collect();
    match files.len().saturating_sub(5) {
        0 => shown.join(", "),
        more => format!("{} and {more} more", shown.join(", ")),
    }
}

/// How many payments, and what was paid out and what came in: from the pieces, never from a figure
/// that is not theirs.
#[derive(Default, Clone, Copy)]
struct Sum {
    count: u32,
    out: i64,
    into: i64,
}

impl Sum {
    fn add(&mut self, amount: Money) {
        self.count += 1;
        if amount.cents() < 0 {
            self.into += -amount.cents();
        } else {
            self.out += amount.cents();
        }
    }
}

fn item(says: String, touches: Option<&str>, about: About) -> OpenItem {
    OpenItem { says, touches: touches.map(str::to_owned), about }
}

/// Every kind of line there is. A line is "open" or it is not, and that is decided here, once for
/// each kind: a kind that is new does not compile until it has said which, so that "Nothing is open"
/// cannot be said beside a line that means something is.
#[derive(Clone, Copy)]
enum Line {
    Unsorted,
    Waiting,
    Pending,
    MissingDays,
    BalanceBreak,
    ListEnd,
    Whose,
    OnlyPersonal,
    NotCounted,
    NeedsAnswer,
    NotProven,
    Empty,
    NotRead,
    NotOver,
    OwnReturn,
    /// What he left out: said always, and it closes nothing.
    LeftOut,
    /// What is always said: what the workbook does not hold yet.
    NotYet,
    RestsOn,
    NothingOpen,
}

impl Line {
    fn is_open(self) -> bool {
        match self {
            Line::Unsorted
            | Line::Waiting
            | Line::Pending
            | Line::MissingDays
            | Line::BalanceBreak
            | Line::ListEnd
            | Line::Whose
            | Line::OnlyPersonal
            | Line::NotCounted
            | Line::NeedsAnswer
            | Line::NotProven
            | Line::Empty
            | Line::NotRead
            | Line::NotOver
            | Line::OwnReturn => true,
            Line::LeftOut | Line::NotYet | Line::RestsOn | Line::NothingOpen => false,
        }
    }
}

/// What a clause says of money that went out and came in, apart: "$10.00", "$5.00 received",
/// "$10.00 paid out, $5.00 received".
fn out_and_in(o: OutIn) -> String {
    let (out, into) = (dollars(Money::from_cents(o.out.cents())), dollars(Money::from_cents(o.into.cents())));
    match (o.out.cents() != 0, o.into.cents() != 0) {
        (_, false) => out,
        (false, true) => format!("{into} received"),
        (true, true) => format!("{out} paid out, {into} received"),
    }
}

/// The lines of section 7.1: what is open, then the accounts the workbook rests on. Pure: the same
/// rows give the same lines. "Nothing is open for the accounts listed here." is said only when no
/// line of a kind that is open is there, and nothing the ledger lists is left without a line.
pub fn open_items(rows: &ExportRows) -> Vec<OpenItem> {
    lines(rows).into_iter().map(|(_, item)| item).collect()
}

/// How many of the lines of `open_items` are open, by `Line::is_open`: the one count the first sheet
/// and the dialog of section 9 give.
pub fn open_count(rows: &ExportRows) -> usize {
    lines(rows).iter().filter(|(line, _)| line.is_open()).count()
}

fn lines(rows: &ExportRows) -> Vec<(Line, OpenItem)> {
    let name = |a: &AccountId| account_name(&rows.accounts, a);
    let (mut unsorted, mut pending) = (Sum::default(), Sum::default());
    let mut waiting = BTreeMap::<&AccountId, Sum>::new();
    for p in &rows.pieces {
        match &p.place {
            Place::NotFiled | Place::Held(_) => unsorted.add(p.amount),
            Place::Waiting(a) => waiting.entry(a).or_default().add(p.amount),
            Place::NotFinal => pending.add(p.amount),
            Place::Business(_) | Place::Personal | Place::SetAside | Place::Moved | Place::Twin | Place::OtherBooks => {}
        }
    }
    let mut out: Vec<(Line, OpenItem)> = Vec::new();
    let high_or_low = "Costs and income may be higher or lower.";
    if unsorted.count > 0 {
        let (one, number) = (unsorted.count == 1, unsorted.count);
        out.push((
            Line::Unsorted,
            item(
                format!(
                    "{number} {} not sorted: {} paid out, {} received. {} in no total.",
                    if one { "payment is" } else { "payments are" },
                    dollars(Money::from_cents(unsorted.out)),
                    dollars(Money::from_cents(unsorted.into)),
                    if one { "It is" } else { "They are" }
                ),
                Some(high_or_low),
                About::Unsorted,
            ),
        ));
    }
    for (a, sum) in &waiting {
        let one = sum.count == 1;
        let received = if sum.into > 0 { format!(", {} received", dollars(Money::from_cents(sum.into))) } else { String::new() };
        out.push((
            Line::Waiting,
            item(
                format!(
                    "{} {}, {} paid out{received}, {} for a statement of {}. {} in no total.",
                    sum.count,
                    if one { "payment" } else { "payments" },
                    dollars(Money::from_cents(sum.out)),
                    if one { "waits" } else { "wait" },
                    name(a),
                    if one { "It is" } else { "They are" }
                ),
                Some(high_or_low),
                About::Account((*a).clone()),
            ),
        ));
    }
    if pending.count > 0 {
        let one = pending.count == 1;
        // Money in is said apart, as for what waits; "in all" only when it is one sum of many.
        let money = match (pending.out > 0 && pending.into == 0 && !one, pending.into > 0 || pending.out == 0) {
            (true, _) => format!("{} in all", dollars(Money::from_cents(pending.out))),
            (false, false) => dollars(Money::from_cents(pending.out)),
            (false, true) => out_and_in(OutIn { count: 0, out: Money::from_cents(pending.out), into: Money::from_cents(pending.into) }),
        };
        out.push((
            Line::Pending,
            item(
                format!(
                    "{} {} still pending on {} list, {money}. {} not in these totals. A newer list from the same place shows whether {} went through.",
                    pending.count,
                    if one { "payment was" } else { "payments were" },
                    if one { "its" } else { "their" },
                    if one { "It is" } else { "They are" },
                    if one { "it" } else { "they" }
                ),
                None,
                About::Pending,
            ),
        ));
    }
    let (mut whose, mut documents, mut not_over) = (Vec::new(), Vec::new(), false);
    for open in &rows.complete.open {
        match open {
            Open::NotOver => not_over = true,
            Open::Missing(Missing::Days(a, from, to)) => out.push((
                Line::MissingDays,
                item(
                    format!("{}: no statement for {}.", name(a), if from == to { day_year(*from) } else { format!("{} to {}", day(*from), day_year(*to)) }),
                    Some(format!("Payments of {} in these days are missing from every total.", name(a)).as_str()),
                    About::Account(a.clone()),
                ),
            )),
            Open::Missing(Missing::Break(a, from, to)) => out.push((
                Line::BalanceBreak,
                item(
                    format!("{}: the balance does not carry over between {} and {}.", name(a), day(*from), day(*to)),
                    Some("Payments may be missing from every total."),
                    About::Account(a.clone()),
                ),
            )),
            Open::Whose(a) => whose.push(a),
            Open::Document(d) => documents.push(d),
            // The payments say it: a place is told once, from the pieces above.
            Open::Place(_) => {}
        }
    }
    for (a, last) in &rows.ends {
        out.push((
            Line::ListEnd,
            item(
                format!("The list of {} ends on {}. HARVEST was not told whether the account was used after that day.", name(a), day(*last)),
                Some("Payments may be missing from every total."),
                About::Account(a.clone()),
            ),
        ));
    }
    // Whose it is that nobody said: named with all that is open on it, also where the ledger
    // raised the question under another name (the gap is there, and the question is open).
    let mut asked: Vec<&AccountId> = whose;
    asked.extend(rows.quiet.iter().filter(|q| q.whose_open).map(|q| &q.account));
    asked.sort();
    asked.dedup();
    for a in asked {
        let open = rows.quiet.iter().find(|q| q.account == *a && q.whose_open).map(open_on).unwrap_or_default();
        let tail = if open.is_empty() { String::new() } else { format!(" It has {}.", list(&open)) };
        out.push((
            Line::Whose,
            item(format!("HARVEST was not told what {} is used for.{tail}", name(a)), Some("Costs of the business on it may be missing."), About::Account(a.clone())),
        ));
    }
    for q in rows.quiet.iter().filter(|q| !q.whose_open) {
        out.push((Line::OnlyPersonal, only_personal_with_costs(q, &name)));
    }
    out.extend(files(rows, &documents));
    if not_over {
        out.push((Line::NotOver, item(format!("{} is not over yet.", rows.for_year), Some("The figures go up to the last statements."), About::Year)));
    }
    if rows.own_return.is_none() {
        // Said without a sign: which way the money went is not what this line is about.
        let touches = (rows.year.you_and_business.cents() != 0)
            .then(|| format!("Money between the owner and the business is in no total: {}.", dollars(rows.year.you_and_business)));
        out.push((Line::OwnReturn, OpenItem { says: "HARVEST was not told whether the rental files its own tax return.".to_owned(), touches, about: About::Nothing }));
    }
    // Files he left out are no longer open, and are never passed over in silence: a year with one
    // never reads as if all its statements were here. A file that another took the place of is not one.
    let left = rows.papers.iter().filter(|p| p.left_out == Some(LeftOut::TakenOut)).count();
    if left > 0 {
        let says = if left == 1 { "1 file was left out by the owner. Nothing in it is counted.".to_owned() } else { format!("{left} files were left out by the owner. Nothing in them is counted.") };
        out.push((Line::LeftOut, item(says, None, About::Nothing)));
    }
    out.push((Line::NotYet, item("Not in this workbook yet: figures from tax forms, receipts and mileage.".to_owned(), None, About::Nothing)));
    // From the facts: no line of a kind that is open, and nothing the ledger lists that has none.
    let nothing_open = !out.iter().any(|(line, _)| line.is_open()) && rows.complete.open.is_empty() && rows.quiet.is_empty() && rows.ends.is_empty();
    out.push((Line::RestsOn, item(rests_on(&rows.accounts), None, About::Nothing)));
    if nothing_open {
        out.push((Line::NothingOpen, item("Nothing is open for the accounts listed here.".to_owned(), None, About::Nothing)));
    }
    out
}

/// What is open on an account that nobody asks about, in words that follow "It has".
fn open_on(q: &QuietGap) -> Vec<String> {
    let mut parts = Vec::new();
    if !q.missing.is_empty() {
        parts.push(format!("no statement for {}", runs(&q.missing)));
    }
    parts.extend(q.breaks.iter().map(|b| format!("a balance that does not carry over between {} and {}", day(b.0), day(b.1))));
    parts.extend(q.list_ends.iter().map(|d| format!("a list that ends on {}", day(*d))));
    parts
}

/// "3 payments on it are sorted as costs, $212.40 paid out": the costs, and the income apart.
fn only_personal_with_costs(q: &QuietGap, name: &dyn Fn(&AccountId) -> String) -> OpenItem {
    let one = |n: u32, a: &str, b: &str| if n == 1 { format!("1 payment on it is sorted as {a}") } else { format!("{n} payments on it are sorted as {b}") };
    let mut sorted = Vec::new();
    if q.costs.count > 0 {
        let c = q.costs;
        let money = match c.out.cents() != 0 {
            true if c.into.cents() != 0 => format!("{} paid out and {} received back", dollars(c.out), dollars(c.into)),
            true => format!("{} paid out", dollars(c.out)),
            false => format!("{} received back", dollars(c.into)),
        };
        sorted.push(format!("{}, {money}", one(c.count, "a cost", "costs")));
    }
    if q.income.count > 0 {
        let i = q.income;
        let money = if i.out.cents() != 0 { format!("{} received and {} paid back", dollars(i.into), dollars(i.out)) } else { format!("{} received", dollars(i.into)) };
        sorted.push(format!("{}, {money}", one(i.count, "income", "income")));
    }
    item(
        format!("{} is marked only personal, but {}. It has {}, and HARVEST does not ask for it.", name(&q.account), sorted.join(", and "), list(&open_on(q))),
        Some("More costs of the business may be on it."),
        About::Account(q.account.clone()),
    )
}

/// "This workbook rests on: ...": each account with the days its statements cover.
fn rests_on(accounts: &[YearAccount]) -> String {
    let listed: Vec<String> = accounts
        .iter()
        .filter_map(|a| {
            let year = a.covered.first()?.0.year;
            Some(format!("{}, {}, {year}", account_name(accounts, &a.account), runs(&a.covered)))
        })
        .collect();
    let on = if listed.is_empty() { "no account".to_owned() } else { listed.join("; ") };
    format!("This workbook rests on: {on}. Is an account missing here? HARVEST can only know of those it was given.")
}

/// The lines about stored files, by group, in the order of the table. A file named in no line that
/// is not in the rows is a file of no group that matters: it is counted as "not read".
fn files(rows: &ExportRows, open: &[&DocumentId]) -> Vec<(Line, OpenItem)> {
    let by_id: HashMap<&DocumentId, &YearPaper> = rows.papers.iter().map(|p| (&p.document, p)).collect();
    let mut in_group: BTreeMap<u8, Vec<&YearPaper>> = BTreeMap::new();
    let mut unknown = Vec::new();
    for d in open {
        match by_id.get(d) {
            Some(p) => in_group.entry(rank(p.group)).or_default().push(p),
            None => unknown.push((*d).clone()),
        }
    }
    let mut out = Vec::new();
    let documents = |files: &[&YearPaper]| About::Documents(files.iter().map(|p| p.document.clone()).collect());
    let until_then = |one: bool| Some(if one { "Nothing in it is counted until then." } else { "Nothing in them is counted until then." });
    if let Some(f) = in_group.get(&rank(Group::NotCounted)) {
        let one = f.len() == 1;
        let says = if one {
            format!("1 file is not counted: {}. HARVEST could not read it safely, or it does not add up.", names(f))
        } else {
            format!("{} files are not counted: {}. HARVEST could not read them safely, or they do not add up.", f.len(), names(f))
        };
        let touches = if one { "What is on it is missing from every total." } else { "What is on them is missing from every total." };
        out.push((Line::NotCounted, item(says, Some(touches), documents(f))));
    }
    if let Some(f) = in_group.get(&rank(Group::NeedsAnswer)) {
        let one = f.len() == 1;
        let says = if one { format!("1 file waits for an answer: {}.", names(f)) } else { format!("{} files wait for an answer: {}.", f.len(), names(f)) };
        out.push((Line::NeedsAnswer, item(says, until_then(one), documents(f))));
    }
    if let Some(f) = in_group.get(&rank(Group::NotProven)) {
        let one = f.len() == 1;
        let says = if one {
            format!("{} prints no total, and HARVEST was not told that the list is complete.", names(f))
        } else {
            format!("{} print no total, and HARVEST was not told that the lists are complete.", names(f))
        };
        out.push((Line::NotProven, item(says, until_then(one), documents(f))));
    }
    if let Some(f) = in_group.get(&rank(Group::Empty)) {
        let says = if f.len() == 1 { format!("{} has no payments in it.", names(f)) } else { format!("{} have no payments in them.", names(f)) };
        out.push((Line::Empty, item(says, None, documents(f))));
    }
    let not_read = in_group.remove(&rank(Group::NotRead)).unwrap_or_default();
    let count = not_read.len() + unknown.len();
    if count > 0 {
        let says = if count == 1 { "1 file was not read by HARVEST.".to_owned() } else { format!("{count} files were not read by HARVEST.") };
        let touches = if count == 1 { "If it is a statement, its payments are missing from every total." } else { "If one of them is a statement, its payments are missing from every total." };
        let mut all: Vec<DocumentId> = not_read.iter().map(|p| p.document.clone()).collect();
        all.extend(unknown);
        out.push((Line::NotRead, item(says, Some(touches), About::Documents(all))));
    }
    out
}

/// A number for each group, so that they can be kept in order without a clause for a new one.
fn rank(g: Group) -> u8 {
    match g {
        Group::Counted => 0,
        Group::NotCounted => 1,
        Group::NeedsAnswer => 2,
        Group::NotProven => 3,
        Group::Empty => 4,
        Group::NotRead => 5,
    }
}

/// What he saw before the click, as one token (a hash, as hex): the figures of the year and the
/// lines of 7.1, made as if no paper had its number yet. The numbers are given when the export
/// begins, so what he saw must not hold them: the token is the same before and after, and it moves
/// when a figure or a line does. The app compares it with the one it makes just before it writes
/// (`export_moved`).
pub fn seen(rows: &ExportRows) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write as _;
    let mut plain = rows.clone();
    for p in &mut plain.papers {
        p.number = None;
    }
    let mut text = format!("harvest-export-seen-1 {}\n", rows.for_year);
    let t = rows.totals;
    for (place, (count, sum)) in &rows.year.places {
        let _ = writeln!(text, "{place:?} {count} {}", sum.cents());
    }
    let _ = writeln!(
        text,
        "{} {} {} {} {} {} {} {} {}",
        t.open.count, t.open.out.cents(), t.open.into.cents(), t.own_only.count, t.own_only.out.cents(), t.own_only.into.cents(), t.income.cents(), t.expenses.cents(), rows.year.you_and_business.cents()
    );
    let _ = writeln!(text, "{}", rows.year.on_the_way.cents());
    for item in open_items(&plain) {
        let about = match &item.about {
            About::Unsorted => "unsorted".to_owned(),
            About::Account(a) => format!("account {}", a.as_str()),
            About::Documents(d) => format!("documents {}", d.iter().map(DocumentId::as_str).collect::<Vec<_>>().join(" ")),
            About::Year => "year".to_owned(),
            About::Pending => "pending".to_owned(),
            About::Nothing => "nothing".to_owned(),
        };
        let _ = writeln!(text, "{}\t{}\t{about}", item.says, item.touches.as_deref().unwrap_or(""));
    }
    Sha256::digest(text.as_bytes()).iter().fold(String::new(), |mut hex, b| {
        let _ = write!(hex, "{b:02x}");
        hex
    })
}
