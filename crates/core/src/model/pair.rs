//! Which charge a line is, and how two papers' periods stand. Pure functions.
use crate::read::{Date, Kind};
use std::collections::HashSet;

/// A statement shorter than this whose first day is not printed counts as overlapping.
const UNPRINTED: i64 = 10;

/// Printed days only; a report's range or calendar year counts as printed.
#[derive(Clone, Copy)]
pub(crate) struct Period {
    pub first: Option<Date>,
    pub last: Date,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Relation {
    Same,
    Apart,
    Overlapping,
}

pub(crate) fn relation(a: Period, b: Period) -> Relation {
    if a.last == b.last {
        let differ = a.first.zip(b.first).is_some_and(|(x, y)| x != y);
        return if differ { Relation::Overlapping } else { Relation::Same };
    }
    let (early, late) = if a.last < b.last { (a, b) } else { (b, a) };
    let begins = late.first.map_or(late.last.number() - UNPRINTED, Date::number);
    if begins >= early.last.number() { Relation::Apart } else { Relation::Overlapping }
}

/// What pairing compares of a line. Amount and account are equal before it gets here.
#[derive(Clone)]
pub(crate) struct Side {
    pub made: Option<Date>,
    pub posted: Option<Date>,
    pub reference: Option<String>,
    pub kind: Kind,
    pub from: Date,
    pub to: Date,
    /// An export's days are those of its rows, not a period a posting day must lie in.
    pub export: bool,
}

/// A hold pairs only with a hold, a transfer only with a transfer, and every other kind only with
/// every other kind.
pub(crate) fn class(kind: Kind) -> u8 {
    match kind {
        Kind::Hold => 1,
        Kind::Transfer => 2,
        _ => 0,
    }
}

impl Side {
    fn day(&self) -> Option<Date> {
        self.made.or(self.posted)
    }
    fn undated_charge(&self) -> bool {
        self.day().is_none() && matches!(self.kind, Kind::Fee | Kind::Interest)
    }
    fn covers(&self, day: Date) -> bool {
        (self.from..=self.to).contains(&day)
    }
}

/// A transaction rule 2 may consider, with those of its lines that show the same amount.
pub(crate) struct Candidate {
    pub tx: String,
    pub current: bool,
    /// All those lines say the money had not moved for good.
    pub pending: bool,
    pub date: Date,
    pub place: (u32, i32, i32),
    pub lines: Vec<Side>,
}

/// References on both sides must be equal, and a posting day only the other side prints must lie
/// in this statement's period.
pub(crate) fn may_consider(new: &Side, old: &Side) -> bool {
    let references = new.reference.as_ref().zip(old.reference.as_ref()).is_none_or(|(a, b)| a == b);
    let posted = old.posted.filter(|_| new.posted.is_none() && !new.export).is_none_or(|day| new.covers(day));
    class(new.kind) == class(old.kind) && references && posted
}

#[derive(Clone, Copy)]
pub(crate) enum Rule {
    Reference,
    Day,
    Undated,
}

impl Rule {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Rule::Reference => "reference",
            Rule::Day => "day",
            Rule::Undated => "undated",
        }
    }
    fn matches(self, new: &Side, old: &Side) -> bool {
        match self {
            Rule::Reference => new.reference.is_some() && new.reference == old.reference,
            Rule::Day => {
                let pairs = [new.made.zip(old.made), new.posted.zip(old.posted)];
                pairs.iter().any(Option::is_some) && pairs.iter().flatten().all(|(a, b)| a == b)
            }
            Rule::Undated => match (new.day(), old.day()) {
                (None, Some(day)) => new.undated_charge() && new.covers(day),
                (Some(day), None) => old.undated_charge() && old.covers(day),
                (None, None) => new.kind == old.kind && (new.from, new.to) == (old.from, old.to),
                _ => false,
            },
        }
    }
}

/// One side prints only the day made and the other only the posting day: they may be one charge.
pub(crate) fn may_repeat(new: &Side, old: &Side) -> bool {
    let only = |s: &Side| (s.made.is_some(), s.posted.is_some());
    matches!((only(new), only(old)), ((true, false), (false, true)) | ((false, true), (true, false)))
}

/// Candidates with a current line first, then by date, then by place on the page.
pub(crate) fn order(candidates: &mut [Candidate]) {
    candidates.sort_by(|a, b| (!a.current, a.date, a.place, &a.tx).cmp(&(!b.current, b.date, b.place, &b.tx)));
}

/// Rules a, b and c one after the other over all lines, each in reading order. A transaction takes
/// one line of a document. `None` in `lines` is a line already paired.
pub(crate) fn pair(lines: &[Option<(Side, Vec<Candidate>)>], taken: &mut HashSet<String>) -> Vec<Option<(String, Rule)>> {
    let mut paired: Vec<Option<(String, Rule)>> = lines.iter().map(|_| None).collect();
    for rule in [Rule::Reference, Rule::Day, Rule::Undated] {
        // First where line and charge are both pending or both not: a final row of another export
        // must not take the pending charge and leave its own to count a second time.
        for alike in [true, false] {
            for (line, found) in lines.iter().zip(&mut paired) {
                let Some((new, candidates)) = line else { continue };
                if found.is_some() {
                    continue;
                }
                let fits = |c: &&Candidate| {
                    !taken.contains(&c.tx)
                        && (!alike || (new.kind == Kind::Pending) == c.pending)
                        && c.lines.iter().any(|old| may_consider(new, old) && rule.matches(new, old))
                };
                if let Some(c) = candidates.iter().find(fits) {
                    taken.insert(c.tx.clone());
                    *found = Some((c.tx.clone(), rule));
                }
            }
        }
    }
    paired
}
