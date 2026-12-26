//! A second `settle`, slow and plain: every question is answered by looking at every charge.
use harvest_core::{
    file::{
        days::Cover,
        links::{Alone, Charge, Link, PaidFrom, Relation, Said},
    },
    model::ids::{AccountId, TransactionId},
    read::{Date, Kind},
};
use std::collections::{BTreeSet, HashMap};

/// Days since 1 March of year 0; only differences matter.
fn number(d: Date) -> i64 {
    let (y, m) = if d.month < 3 { (i64::from(d.year) - 1, i64::from(d.month) + 9) } else { (i64::from(d.year), i64::from(d.month) - 3) };
    365 * y + y / 4 - y / 100 + y / 400 + (153 * m + 2) / 5 + i64::from(d.day)
}

fn later(mut d: Date, days: i8) -> Date {
    let length = |d: Date| {
        let leap = d.year % 4 == 0 && (d.year % 100 != 0 || d.year % 400 == 0);
        match d.month {
            2 => 28 + u8::from(leap),
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        }
    };
    for _ in 0..days.unsigned_abs() {
        if days > 0 {
            d.day += 1;
            if d.day > length(d) {
                (d.day, d.month) = (1, d.month + 1);
            }
            if d.month > 12 {
                (d.month, d.year) = (1, d.year + 1);
            }
        } else if d.day > 1 {
            d.day -= 1;
        } else {
            if d.month > 1 {
                d.month -= 1;
            } else {
                (d.month, d.year) = (12, d.year - 1);
            }
            d.day = length(d);
        }
    }
    d
}

fn apart(a: &Charge, b: &Charge) -> Option<i64> {
    Some((number(a.day?) - number(b.day?)).abs())
}

fn usable(c: &Charge) -> bool {
    !c.held && c.day.is_some() && c.kind != Kind::Hold && (c.kind != Kind::Pending || c.filed.is_some())
}

/// The rows one speaker stands for: a payment and the fee rows with its id.
fn group<'a>(all: &'a [Charge], c: &'a Charge) -> Vec<&'a Charge> {
    if c.speaks != Some(Relation::Behind) || c.reference.is_none() {
        return vec![c];
    }
    all.iter()
        .filter(|o| o.speaks == c.speaks && o.account == c.account && o.reference == c.reference && o.through == c.through && usable(o) == usable(c))
        .collect()
}

fn head<'a>(all: &'a [Charge], c: &'a Charge) -> &'a Charge {
    let mut g = group(all, c);
    g.sort_by(|a, b| b.printed.cents().unsigned_abs().cmp(&a.printed.cents().unsigned_abs()).then(a.id.cmp(&b.id)));
    g[0]
}

/// The accounts it was paid from, or those it was not.
struct Source {
    known: Vec<AccountId>,
    not: Vec<AccountId>,
}

/// Four to six digits; anything shorter names nothing.
fn ending(e: &str) -> bool {
    (4..=6).contains(&e.len()) && e.chars().all(|c| c.is_ascii_digit())
}

/// The answers about one thing, the earlier first: each replaces what was said of its accounts.
fn answered(mut about: Vec<&PaidFrom>) -> Option<Source> {
    if about.is_empty() {
        return None;
    }
    about.sort_by_key(|p| p.number);
    let mut out = Source { known: vec![], not: vec![] };
    for p in about {
        out.known.retain(|a| !p.to.contains(a) && !p.not_from.contains(a));
        out.not.retain(|a| !p.to.contains(a) && !p.not_from.contains(a));
        out.known.extend(p.to.clone());
        out.not.extend(p.not_from.clone());
    }
    Some(out)
}

fn source(said: &Said, c: &Charge) -> Option<Source> {
    if let Some(x) = answered(said.paid_from.iter().filter(|p| p.about == Err(c.id.clone())).collect()) {
        return Some(x);
    }
    let word = |p: &&PaidFrom| p.about == Ok(c.account.clone()) && p.through == c.through;
    if let Some(x) = answered(said.paid_from.iter().filter(word).collect()) {
        return Some(x);
    }
    let word = c.through.as_deref()?;
    let tail: String = word.chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
    let fit: BTreeSet<&AccountId> =
        said.endings.iter().filter(|(e, _)| ending(e) && tail.ends_with(e.as_str())).map(|(_, a)| a).collect();
    (fit.len() == 1).then(|| Source { known: fit.into_iter().cloned().collect(), not: vec![] })
}

fn allows(x: &Source, a: &AccountId) -> bool {
    if x.known.is_empty() {
        !x.not.contains(a)
    } else {
        x.known.contains(a)
    }
}

/// `None` for an amount no charge can have.
fn amount(all: &[Charge], speaker: &Charge) -> Option<i64> {
    let printed = group(all, speaker).iter().try_fold(0i64, |sum, c| sum.checked_add(c.printed.cents()))?;
    match speaker.speaks {
        Some(Relation::Behind) => Some(printed),
        Some(Relation::Load) if printed > 0 => printed.checked_sub(speaker.fee.map_or(Some(0), |f| f.cents().checked_abs())?)?.checked_neg(),
        _ => printed.checked_neg(),
    }
}

fn silent(relation: Relation, c: &Charge) -> bool {
    c.speaks.is_none()
        && c.through.is_none()
        && match relation {
            Relation::Load => matches!(c.kind, Kind::Paid | Kind::Received | Kind::Purchase | Kind::Pending),
            Relation::Card => matches!(c.kind, Kind::Paid | Kind::BalanceTransfer | Kind::Pending),
            Relation::Behind => {
                matches!(c.kind, Kind::Paid | Kind::Received | Kind::Purchase | Kind::Credit | Kind::PaymentOrCredit | Kind::Pending)
            }
        }
}

fn is_not_same(said: &Said, a: &Charge, b: &Charge) -> bool {
    said.not_same.iter().any(|p| (p[0] == a.id && p[1] == b.id) || (p[1] == a.id && p[0] == b.id))
}

/// Amounts, accounts and his "not the same"; no days and no source.
fn candidate(all: &[Charge], said: &Said, s: &Charge, t: &Charge) -> bool {
    let Some(relation) = s.speaks else { return false };
    usable(s)
        && usable(t)
        && head(all, s).id == s.id
        && silent(relation, t)
        && s.account != t.account
        && amount(all, s) == Some(t.printed.cents())
        && apart(s, t).is_some_and(|d| d <= 15)
        && !group(all, s).iter().any(|c| is_not_same(said, c, t))
}

/// What the rules of its merchant say on the charge's day.
fn route<'a>(said: &'a Said, c: &Charge) -> Option<&'a Vec<AccountId>> {
    let day = number(c.day?);
    let timeline = said.routes.get(&c.merchant?)?;
    timeline.iter().filter(|r| number(r.0) <= day).max_by_key(|r| number(r.0)).map(|r| &r.1)
}

/// Who his pairs have said carries app payments: app, bank account, carrier.
type Taught = BTreeSet<(AccountId, AccountId, u32)>;

fn is_taught(taught: &Taught, s: &Charge, t: &Charge) -> bool {
    t.carrier.is_some_and(|m| taught.contains(&(s.account.clone(), t.account.clone(), m)))
}

fn knows(taught: &Taught, s: &Charge, t: &Charge) -> bool {
    taught.iter().any(|x| x.0 == s.account && x.1 == t.account)
}

/// `reach`: the days to the farthest candidate of `s` that has proof.
fn named(said: &Said, taught: &Taught, s: &Charge, t: &Charge, reach: Option<i64>) -> bool {
    if s.speaks == Some(Relation::Behind) {
        let source = source(said, s).is_some_and(|x| !x.known.is_empty());
        let rival = apart(s, t).zip(reach).is_some_and(|(d, r)| d <= r);
        return source && (is_taught(taught, s, t) || !knows(taught, s, t) || rival);
    }
    let routed = route(said, t).is_some_and(|to| to.contains(&s.account));
    let written = t.digits.iter().any(|w| {
        let w = w.trim_start_matches(['X', 'x']);
        let fit: BTreeSet<&AccountId> = said.endings.iter().filter(|(e, _)| ending(e) && e == w).map(|(_, a)| a).collect();
        fit.len() == 1 && fit.contains(&s.account)
    });
    routed || written
}

pub fn settle(all: &[Charge], said: &Said, cover: &Cover) -> HashMap<TransactionId, Link> {
    let mut out = HashMap::new();
    let by = |id: &TransactionId| all.iter().find(|c| &c.id == id);
    let speakers: Vec<&Charge> = all.iter().filter(|c| c.speaks.is_some() && head(all, c).id == c.id).collect();
    let pair = |out: &mut HashMap<TransactionId, Link>, s: &Charge, t: &Charge| {
        let relation = s.speaks.expect("a speaker");
        for c in group(all, s) {
            out.insert(c.id.clone(), Link::Pair { with: t.id.clone(), relation, speaker: true });
        }
        out.insert(t.id.clone(), Link::Pair { with: s.id.clone(), relation, speaker: false });
    };
    // 1. His "same money"; a charge named twice is left to the search. An answer about a charge
    // that is gone is none.
    let answers: Vec<(&Charge, &Charge)> = said.same.iter().filter_map(|p| Some((by(&p[0])?, by(&p[1])?))).collect();
    let ends = |x: &TransactionId| answers.iter().filter(|(a, b)| head(all, a).id == *x || head(all, b).id == *x).count();
    for &(a, b) in &answers {
        let (s, t) = if a.speaks.is_some() { (head(all, a), b) } else { (head(all, b), a) };
        let Some(relation) = s.speaks else { continue };
        let Some(total) = amount(all, s) else { continue };
        let bank = t.printed.cents();
        // Part of it was paid from the app's own balance: the bank shows less.
        let part = relation == Relation::Behind
            && bank.signum() == total.signum()
            && bank.unsigned_abs() < total.unsigned_abs()
            && source(said, s).is_none_or(|x| allows(&x, &t.account));
        let could = usable(s) && usable(t) && silent(relation, t) && s.account != t.account;
        if could && (bank == total || part) && ends(&s.id) == 1 && ends(&t.id) == 1 {
            pair(&mut out, s, t);
        }
    }
    let taught: Taught = out
        .iter()
        .filter_map(|(id, link)| match link {
            Link::Pair { with, relation: Relation::Behind, speaker: true } => {
                let (s, t) = (by(id)?, by(with)?);
                Some((s.account.clone(), t.account.clone(), t.carrier?))
            }
            _ => None,
        })
        .collect();
    // Who is asked for the source.
    let mut unknown: BTreeSet<TransactionId> = BTreeSet::new();
    for s in &speakers {
        if s.speaks != Some(Relation::Behind) || out.contains_key(&s.id) {
            continue;
        }
        let asked = match source(said, s) {
            None => true,
            Some(x) if !x.known.is_empty() => false,
            // "None of these": again when another account has a row that fits one with this word.
            Some(x) => speakers.iter().filter(|o| !out.contains_key(&o.id) && o.account == s.account && o.through == s.through).any(|o| {
                all.iter().any(|t| !out.contains_key(&t.id) && candidate(all, said, o, t) && !x.not.contains(&t.account))
            }),
        };
        if asked {
            unknown.insert(s.id.clone());
        }
    }
    let mut edges: Vec<(&Charge, &Charge)> = Vec::new();
    for s in &speakers {
        if out.contains_key(&s.id) || unknown.contains(&s.id) {
            continue;
        }
        for t in all {
            let from = s.speaks != Some(Relation::Behind) || source(said, s).is_some_and(|x| allows(&x, &t.account));
            if !out.contains_key(&t.id) && from && candidate(all, said, s, t) {
                edges.push((s, t));
            }
        }
    }
    // 2. Without evidence, a candidate goes if both its charges have better, or one has and no
    // paper and no word names this account.
    let tied = |s: &Charge, t: &Charge| s.speaks != Some(Relation::Behind) || is_taught(&taught, s, t);
    let evidence = |s: &Charge, t: &Charge| {
        tied(s, t) && apart(s, t).is_some_and(|d| d <= 5) && named(said, &taught, s, t, None)
    };
    let mut reach: HashMap<TransactionId, i64> = HashMap::new();
    for (s, t) in edges.iter().filter(|(s, t)| evidence(s, t)) {
        let far = reach.entry(s.id.clone()).or_default();
        *far = (*far).max(apart(s, t).unwrap_or_default());
    }
    let named = |s: &Charge, t: &Charge| named(said, &taught, s, t, reach.get(&s.id).copied());
    let has: BTreeSet<TransactionId> =
        edges.iter().filter(|(s, t)| evidence(s, t)).flat_map(|(s, t)| [s.id.clone(), t.id.clone()]).collect();
    let both = |s: &Charge, t: &Charge| has.contains(&s.id) && has.contains(&t.id);
    let mut dropped: Vec<(&Charge, &Charge)> =
        edges.iter().filter(|(s, t)| !evidence(s, t) && both(s, t) && named(s, t)).copied().collect();
    edges.retain(|(s, t)| {
        let (a, b) = (has.contains(&s.id), has.contains(&t.id));
        evidence(s, t) || !((a && b) || ((a || b) && !named(s, t)))
    });
    // 3 and 4. Clusters; again, as long as a dropped candidate has one side paired and one not.
    let before = out.clone();
    loop {
        out = before.clone();
        for s in &speakers {
            if out.contains_key(&s.id) || !edges.iter().any(|(a, _)| a.id == s.id) {
                continue;
            }
            let mut in_it: BTreeSet<TransactionId> = [s.id.clone()].into();
            loop {
                let before = in_it.len();
                for (a, b) in &edges {
                    if in_it.contains(&a.id) || in_it.contains(&b.id) {
                        in_it.extend([a.id.clone(), b.id.clone()]);
                    }
                }
                if in_it.len() == before {
                    break;
                }
            }
            let inside: Vec<&(&Charge, &Charge)> = edges.iter().filter(|(a, _)| in_it.contains(&a.id)).collect();
            let mut left: Vec<&Charge> = in_it.iter().filter_map(by).filter(|c| c.speaks.is_some()).collect();
            let mut right: Vec<&Charge> = in_it.iter().filter_map(by).filter(|c| c.speaks.is_none()).collect();
            left.sort_by_key(|c| (c.day, c.id.clone()));
            right.sort_by_key(|c| (c.day, c.id.clone()));
            let one = |v: &[&Charge]| v.iter().all(|c| c.account == v[0].account);
            let settled = inside.iter().all(|(a, b)| evidence(a, b))
                && inside.iter().all(|(a, _)| a.speaks == s.speaks)
                && one(&left)
                && one(&right)
                && left.len() == right.len()
                && left.iter().zip(&right).all(|(a, b)| apart(a, b) <= Some(5) && inside.iter().any(|(x, y)| x.id == a.id && y.id == b.id))
                // An equal amount stands in for a payment only where the papers cover the days around.
                && (s.speaks != Some(Relation::Behind) || left.iter().zip(&right).all(|(a, b)| {
                    let day = a.day.expect("a day");
                    // 5 days before to 15 days after.
                    cover.around(&b.account, day) && cover.around(&b.account, later(day, 10))
                }))
                // Money back on a card may be a refund: no row of the card says it is this payment,
                // and its papers have room for none, 15 days either side of the bank's.
                && left.iter().zip(&right).all(|(a, b)| {
                    let day = b.day.expect("a day");
                    let another = all.iter().any(|c| {
                        c.speaks == Some(Relation::Card) && c.kind == Kind::Payment && c.account == a.account && c.printed == a.printed
                            && apart(c, b).is_some_and(|d| d <= 15)
                    });
                    a.kind != Kind::PaymentOrCredit
                        || (!another && [-10, 0, 10].iter().all(|&n| cover.around(&a.account, later(day, n))))
                });
            if settled {
                for (a, b) in left.iter().zip(&right) {
                    pair(&mut out, a, b);
                }
            } else {
                // Each is asked with the whole other side of its cluster.
                for (side, other) in [(&left, &right), (&right, &left)] {
                    let mut others: Vec<TransactionId> = other.iter().map(|c| c.id.clone()).collect();
                    others.sort();
                    for c in side {
                        for row in group(all, c) {
                            out.insert(row.id.clone(), Link::Open(others.clone().into()));
                        }
                    }
                }
            }
        }
        let paired = |c: &Charge| matches!(out.get(&c.id), Some(Link::Pair { .. }));
        let back: Vec<(&Charge, &Charge)> = dropped.iter().filter(|(s, t)| paired(s) != paired(t)).copied().collect();
        if back.is_empty() {
            break;
        }
        dropped.retain(|(s, t)| !back.iter().any(|(a, b)| a.id == s.id && b.id == t.id));
        edges.extend(back);
    }
    // Part of a payment may have come from the app's balance: ask while a smaller row near it,
    // with the app's text or where none is known, is in no pair.
    let paired: BTreeSet<TransactionId> =
        out.iter().filter(|x| matches!(x.1, Link::Pair { .. })).map(|x| x.0.clone()).collect();
    // The payments of an app without a partner: a part of one of them is not the whole of another.
    let loose: Vec<&Charge> = speakers
        .iter()
        .copied()
        .filter(|r| r.speaks == Some(Relation::Behind) && !paired.contains(&r.id) && usable(r) && !unknown.contains(&r.id))
        .collect();
    let part_of = |r: &Charge, t: &Charge| {
        let Some((x, total)) = source(said, r).zip(amount(all, r)) else { return false };
        let bank = t.printed.cents();
        bank.signum() == total.signum()
            && bank.unsigned_abs() < total.unsigned_abs()
            && x.known.contains(&t.account)
            && t.account != r.account
            && apart(r, t).is_some_and(|d| d <= 15)
            && (is_taught(&taught, r, t) || !knows(&taught, r, t))
            && !group(all, r).iter().any(|c| is_not_same(said, c, t))
    };
    let his_of = |s: &Charge, with: &Option<TransactionId>| {
        with.as_ref().is_some_and(|w| {
            let same = |x: &TransactionId| group(all, s).iter().any(|c| c.id == *x);
            said.same.iter().any(|[a, b]| (same(a) && b == w) || (same(b) && a == w))
        })
    };
    let asks = |s: &Charge, with: &Option<TransactionId>| {
        s.speaks == Some(Relation::Behind) && !his_of(s, with) && !unknown.contains(&s.id) && usable(s)
    };
    // A pair by amount whose bank row a rival may claim is contested, and is a rival itself: one at
    // a time, until none is left.
    let mut rivals: Vec<&Charge> = loose.clone();
    let mut widened: BTreeSet<TransactionId> = BTreeSet::new();
    while let Some(s) = speakers.iter().copied().find(|s| {
        let Some(Link::Pair { with, .. }) = out.get(&s.id) else { return false };
        let Some(t) = all.iter().find(|c| c.id == *with) else { return false };
        !widened.contains(&s.id)
            && asks(s, &Some(with.clone()))
            && rivals.iter().any(|r| r.account == s.account && r.id != s.id && part_of(r, t))
    }) {
        widened.insert(s.id.clone());
        rivals.push(s);
    }
    for s in &speakers {
        let with = match out.get(&s.id) {
            Some(Link::Pair { with, .. }) => Some(with.clone()),
            Some(_) => continue,
            None => None,
        };
        if !asks(s, &with) {
            continue;
        }
        let partner = with.as_ref().and_then(|w| all.iter().find(|c| c.id == *w));
        let limit = if widened.contains(&s.id) { 15 } else { partner.and_then(|t| apart(s, t)).unwrap_or(15) };
        let Some((x, total)) = source(said, s).zip(amount(all, s)) else { continue };
        let mut near: Vec<&Charge> = all
            .iter()
            .filter(|t| {
                let bank = t.printed.cents();
                usable(t)
                    && silent(Relation::Behind, t)
                    && x.known.contains(&t.account)
                    && t.account != s.account
                    && bank.signum() == total.signum()
                    && bank.unsigned_abs() < total.unsigned_abs()
                    && apart(s, t).is_some_and(|d| d <= limit)
                    && !paired.contains(&t.id)
                    && (is_taught(&taught, s, t) || !knows(&taught, s, t))
                    && !group(all, s).iter().any(|c| is_not_same(said, c, t))
            })
            .collect();
        if near.is_empty() {
            continue;
        }
        near.sort_by_key(|t| (apart(s, t), std::cmp::Reverse(t.printed.cents().unsigned_abs()), t.id.clone()));
        near.truncate(12);
        let mut others: Vec<TransactionId> = near.iter().map(|t| t.id.clone()).collect();
        if let Some(with) = with {
            others.push(with.clone());
            out.insert(with, Link::Open(vec![s.id.clone()].into()));
        }
        others.sort();
        for row in group(all, s) {
            out.insert(row.id.clone(), Link::Open(others.clone().into()));
        }
    }
    // A side without a partner.
    for c in all {
        if out.contains_key(&c.id) || !usable(c) {
            continue;
        }
        let h = head(all, c);
        let link = match c.speaks {
            Some(Relation::Behind) if unknown.contains(&h.id) => Some(Link::NoSource),
            Some(Relation::Behind) => source(said, h)
                .filter(|x| !x.known.is_empty() && x.known.iter().all(|a| c.day.is_some_and(|d| cover.around(a, d))))
                .map(|x| {
                    let mut known = x.known;
                    known.sort();
                    Link::Alone(Alone::NotShown(known))
                }),
            Some(Relation::Load) => Some(Link::Alone(Alone::Moved)),
            Some(Relation::Card) => (c.kind == Kind::Payment).then_some(Link::Alone(Alone::Moved)),
            None => route(said, c)
                .filter(|to| !to.is_empty() && c.through.is_none() && matches!(c.kind, Kind::Paid | Kind::Received | Kind::Purchase | Kind::BalanceTransfer))
                .map(|to| {
                    let mut to = to.clone();
                    to.sort();
                    let day = c.day.expect("a day");
                    Link::Alone(if to.iter().all(|a| cover.around(a, day)) {
                        Alone::NotShown(to)
                    } else if to.iter().all(|a| no_paper_will_show(cover, a, day)) {
                        Alone::NoPaper(to)
                    } else {
                        Alone::Waiting(to)
                    })
                }),
        };
        if let Some(link) = link {
            out.insert(c.id.clone(), link);
        }
    }
    out
}

/// No paper of the account at all, or his word for that day: no month of it is ever expected.
fn no_paper_will_show(cover: &Cover, a: &AccountId, day: Date) -> bool {
    cover.no_paper(a, day)
}
