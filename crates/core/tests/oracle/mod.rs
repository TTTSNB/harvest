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

fn later(mut d: Date, days: u8) -> Date {
    for _ in 0..days {
        let leap = d.year % 4 == 0 && (d.year % 100 != 0 || d.year % 400 == 0);
        let length = match d.month {
            2 => 28 + u8::from(leap),
            4 | 6 | 9 | 11 => 30,
            _ => 31,
        };
        d.day += 1;
        if d.day > length {
            d.day = 1;
            d.month += 1;
        }
        if d.month > 12 {
            d.month = 1;
            d.year += 1;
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
    g.sort_by(|a, b| b.printed.cents().abs().cmp(&a.printed.cents().abs()).then(a.id.cmp(&b.id)));
    g[0]
}

/// The accounts it was paid from, or those it was not.
struct Source {
    known: Vec<AccountId>,
    not: Vec<AccountId>,
}

fn source(said: &Said, c: &Charge) -> Option<Source> {
    let take = |p: &PaidFrom| Source { known: p.to.clone(), not: p.not_from.clone() };
    if let Some(p) = said.paid_from.iter().find(|p| p.about == Err(c.id.clone())) {
        return Some(take(p));
    }
    if let Some(p) = said.paid_from.iter().find(|p| p.about == Ok(c.account.clone()) && p.through == c.through) {
        return Some(take(p));
    }
    let word = c.through.as_deref()?;
    let tail: String = word.chars().rev().take_while(char::is_ascii_digit).collect::<Vec<_>>().into_iter().rev().collect();
    let fit: BTreeSet<&AccountId> =
        said.endings.iter().filter(|(e, _)| tail.len() >= 4 && tail.ends_with(e.as_str())).map(|(_, a)| a).collect();
    (fit.len() == 1).then(|| Source { known: fit.into_iter().cloned().collect(), not: vec![] })
}

fn amount(all: &[Charge], speaker: &Charge) -> i64 {
    let printed: i64 = group(all, speaker).iter().map(|c| c.printed.cents()).sum();
    match speaker.speaks {
        Some(Relation::Behind) => printed,
        Some(Relation::Load) if printed > 0 => -(printed - speaker.fee.map_or(0, |f| f.cents().abs())),
        _ => -printed,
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
        && amount(all, s) == t.printed.cents()
        && apart(s, t).is_some_and(|d| d <= 15)
        && !group(all, s).iter().any(|c| is_not_same(said, c, t))
}

fn named(said: &Said, s: &Charge, t: &Charge) -> bool {
    if s.speaks == Some(Relation::Behind) {
        return source(said, s).is_some_and(|x| !x.known.is_empty());
    }
    let routed = t.merchant.and_then(|m| said.routes.get(&m)).is_some_and(|to| to.contains(&s.account));
    let written = t.digits.iter().any(|w| {
        let w = w.trim_start_matches(['X', 'x']);
        let fit: BTreeSet<&AccountId> = said.endings.iter().filter(|(e, _)| e == w).map(|(_, a)| a).collect();
        (4..=6).contains(&w.len()) && fit.len() == 1 && fit.contains(&s.account)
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
    // 1. His "same money"; a charge named twice is left to the search.
    let ends = |x: &TransactionId| {
        said.same.iter().filter(|p| p.iter().any(|y| by(y).is_some_and(|c| head(all, c).id == *x))).count()
    };
    for p in &said.same {
        let (Some(a), Some(b)) = (by(&p[0]), by(&p[1])) else { continue };
        let (s, t) = if a.speaks.is_some() { (head(all, a), b) } else { (head(all, b), a) };
        if s.speaks.is_some() && t.speaks.is_none() && ends(&s.id) == 1 && ends(&t.id) == 1 && amount(all, s) == t.printed.cents() {
            pair(&mut out, s, t);
        }
    }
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
            Some(x) => speakers.iter().filter(|o| o.account == s.account && o.through == s.through).any(|o| {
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
            let from = s.speaks != Some(Relation::Behind)
                || source(said, s).is_some_and(|x| if x.known.is_empty() { !x.not.contains(&t.account) } else { x.known.contains(&t.account) });
            if !out.contains_key(&t.id) && from && candidate(all, said, s, t) {
                edges.push((s, t));
            }
        }
    }
    // 2. Without evidence, a candidate goes if both its charges have better, or one has and no
    // paper and no word names this account.
    let evidence = |s: &Charge, t: &Charge| apart(s, t).is_some_and(|d| d <= 5) && named(said, s, t);
    let has: BTreeSet<TransactionId> =
        edges.iter().filter(|(s, t)| evidence(s, t)).flat_map(|(s, t)| [s.id.clone(), t.id.clone()]).collect();
    edges.retain(|(s, t)| {
        let (a, b) = (has.contains(&s.id), has.contains(&t.id));
        evidence(s, t) || !((a && b) || ((a || b) && !named(said, s, t)))
    });
    // 3 and 4. Clusters.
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
            }));
        if settled {
            for (a, b) in left.iter().zip(&right) {
                pair(&mut out, a, b);
            }
        } else {
            for c in left.iter().chain(&right) {
                let mut others: Vec<TransactionId> = inside
                    .iter()
                    .filter_map(|(a, b)| if a.id == c.id { Some(b.id.clone()) } else if b.id == c.id { Some(a.id.clone()) } else { None })
                    .collect();
                others.sort();
                for row in group(all, c) {
                    out.insert(row.id.clone(), Link::Open(others.clone()));
                }
            }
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
            None => c
                .merchant
                .and_then(|m| said.routes.get(&m))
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
