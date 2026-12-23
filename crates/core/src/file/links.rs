//! Money between accounts. The result depends only on the set of charges and answers.
use super::days::Cover;
use crate::{
    model::{
        ids::{AccountId, TransactionId},
        Filing,
    },
    money::Money,
    read::{Date, Kind},
};
use std::collections::{BTreeSet, HashMap, HashSet};

/// Days apart, at most: for a pair to be considered, and for it to prove anything.
const CONSIDERED: i64 = 15;
const PROVEN: i64 = 5;

/// One charge with a source.
#[derive(Clone)]
pub struct Charge {
    pub id: TransactionId,
    pub account: AccountId,
    /// The earliest posting day on its current lines, else the earliest day made.
    pub day: Option<Date>,
    /// The printed amount, never a corrected one.
    pub printed: Money,
    pub fee: Option<Money>,
    pub kind: Kind,
    /// Set if its own paper says that money came from or went to another account.
    pub speaks: Option<Relation>,
    pub through: Option<String>,
    pub merchant: Option<u32>,
    /// Words of its texts that may be an ending.
    pub digits: Vec<String>,
    pub filed: Option<Filing>,
    /// Held by the model.
    pub held: bool,
    /// The id the paper prints: a payment and its fee row share it.
    pub reference: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Relation {
    Load,
    Card,
    Behind,
}

/// Live answers only. `endings`: of accounts and of cards on charges.
#[derive(Clone, Default)]
pub struct Said {
    pub endings: Vec<(String, AccountId)>,
    pub paid_from: Vec<PaidFrom>,
    pub routes: HashMap<u32, Vec<AccountId>>,
    pub same: Vec<[TransactionId; 2]>,
    pub not_same: Vec<[TransactionId; 2]>,
}

#[derive(Clone)]
pub struct PaidFrom {
    pub about: Result<AccountId, TransactionId>,
    pub through: Option<String>,
    pub to: Vec<AccountId>,
    pub not_from: Vec<AccountId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Pair { with: TransactionId, relation: Relation, speaker: bool },
    Open(Vec<TransactionId>),
    NoSource,
    Alone(Alone),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Alone {
    Moved,
    NotShown(Vec<AccountId>),
    Waiting(Vec<AccountId>),
    NoPaper(Vec<AccountId>),
}

/// The accounts a payment behind an app row was paid from, or those it was not.
struct Source<'a> {
    known: &'a [AccountId],
    not: &'a [AccountId],
    /// Read off the digits.
    one: Option<&'a AccountId>,
}

impl Source<'_> {
    fn known(&self) -> Vec<AccountId> {
        self.one.map_or_else(|| self.known.to_vec(), |a| vec![a.clone()])
    }
    fn is_known(&self) -> bool {
        self.one.is_some() || !self.known.is_empty()
    }
    fn allows(&self, a: &AccountId) -> bool {
        match self.one {
            Some(one) => one == a,
            None if self.known.is_empty() => !self.not.contains(a),
            None => self.known.contains(a),
        }
    }
}

fn usable(c: &Charge) -> bool {
    !c.held && c.day.is_some() && c.kind != Kind::Hold && (c.kind != Kind::Pending || c.filed.is_some())
}

fn apart(a: &Charge, b: &Charge) -> Option<i64> {
    Some((a.day?.number() - b.day?.number()).abs())
}

/// Whether a charge can be the silent side. Its amount and account are judged elsewhere.
fn silent(relation: Relation, c: &Charge) -> bool {
    let kind = match relation {
        Relation::Load => matches!(c.kind, Kind::Paid | Kind::Received | Kind::Purchase),
        Relation::Card => matches!(c.kind, Kind::Paid | Kind::BalanceTransfer),
        Relation::Behind => matches!(c.kind, Kind::Paid | Kind::Received | Kind::Purchase | Kind::Credit | Kind::PaymentOrCredit),
    };
    c.speaks.is_none() && c.through.is_none() && (kind || c.kind == Kind::Pending)
}

/// An equal amount stands in for a payment only where the account's papers leave no room for the
/// row itself: from 5 days before the payment to 15 days after it, as long as one may still come.
fn covered(cover: &Cover, a: &AccountId, day: Date) -> bool {
    cover.around(a, day) && cover.around(a, Date::from_number(day.number() + CONSIDERED - PROVEN))
}

/// The charges and answers, indexed. Charges stand in the order of their ids.
struct Table<'a> {
    all: Vec<&'a Charge>,
    at: HashMap<&'a TransactionId, usize>,
    /// The rows each row stands with: a payment and the fee rows with its id, the largest first.
    groups: Vec<Vec<usize>>,
    said: &'a Said,
    endings: HashMap<&'a str, BTreeSet<&'a AccountId>>,
    not_same: HashSet<(&'a TransactionId, &'a TransactionId)>,
    /// The source of each app row's payment, worked out once.
    sources: Vec<Option<Source<'a>>>,
    /// Usable silent charges by their amount, then by day.
    by_amount: HashMap<i64, Vec<(i64, usize)>>,
}

impl<'a> Table<'a> {
    fn new(charges: &'a [Charge], said: &'a Said) -> Self {
        let mut all: Vec<&Charge> = charges.iter().collect();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        let at = all.iter().enumerate().map(|(i, c)| (&c.id, i)).collect();
        let mut shared: HashMap<_, Vec<usize>> = HashMap::new();
        let mut groups: Vec<Vec<usize>> = (0..all.len()).map(|i| vec![i]).collect();
        let mut by_amount: HashMap<i64, Vec<(i64, usize)>> = HashMap::new();
        for (i, c) in all.iter().enumerate() {
            if let Some(reference) = c.reference.as_ref().filter(|_| c.speaks == Some(Relation::Behind)) {
                shared.entry((&c.account, reference, &c.through, usable(c))).or_default().push(i);
            }
            if let Some(day) = c.day.filter(|_| c.speaks.is_none() && usable(c)) {
                by_amount.entry(c.printed.cents()).or_default().push((day.number(), i));
            }
        }
        for mut group in shared.into_values() {
            group.sort_by_key(|&i| (std::cmp::Reverse(all[i].printed.cents().unsigned_abs()), i));
            for &i in &group {
                groups[i] = group.clone();
            }
        }
        by_amount.values_mut().for_each(|same| same.sort_unstable());
        let mut endings: HashMap<&str, BTreeSet<&AccountId>> = HashMap::new();
        for (ending, account) in &said.endings {
            endings.entry(ending).or_default().insert(account);
        }
        let not_same = said.not_same.iter().flat_map(|p| [(&p[0], &p[1]), (&p[1], &p[0])]).collect();
        let mut table = Table { all, at, groups, said, sources: Vec::new(), endings, not_same, by_amount };
        table.sources = (0..table.all.len()).map(|i| table.find_source(i)).collect();
        table
    }

    fn head(&self, i: usize) -> usize {
        self.groups[i][0]
    }

    fn source(&self, i: usize) -> Option<&Source<'a>> {
        self.sources[i].as_ref()
    }

    fn find_source(&self, i: usize) -> Option<Source<'a>> {
        let c = self.all[i];
        if c.speaks != Some(Relation::Behind) {
            return None;
        }
        let word = |p: &&PaidFrom| p.about.as_ref() == Ok(&c.account) && p.through == c.through;
        let about = self.said.paid_from.iter().find(|p| p.about.as_ref() == Err(&c.id));
        if let Some(p) = about.or_else(|| self.said.paid_from.iter().find(word)) {
            return Some(Source { known: &p.to, not: &p.not_from, one: None });
        }
        let word = c.through.as_deref()?;
        let tail = &word[word.trim_end_matches(|x: char| x.is_ascii_digit()).len()..];
        let fit: BTreeSet<&AccountId> = self
            .endings
            .iter()
            .filter(|(ending, _)| tail.len() >= 4 && tail.ends_with(*ending))
            .flat_map(|(_, accounts)| accounts.iter().copied())
            .collect();
        let one = fit.first().copied().filter(|_| fit.len() == 1)?;
        Some(Source { known: &[], not: &[], one: Some(one) })
    }

    /// What the silent side shows.
    fn amount(&self, s: usize) -> i64 {
        let c = self.all[s];
        let printed: i64 = self.groups[s].iter().map(|&i| self.all[i].printed.cents()).sum();
        match c.speaks {
            Some(Relation::Behind) => printed,
            Some(Relation::Load) if printed > 0 => -(printed - c.fee.map_or(0, |f| f.cents().abs())),
            _ => -printed,
        }
    }

    /// Silent charges that fit a speaker by amount, account, days and his "not the same".
    fn candidates(&self, s: usize) -> impl Iterator<Item = usize> + '_ {
        let speaker = self.all[s];
        let relation = speaker.speaks.filter(|_| usable(speaker));
        let found = relation.zip(speaker.day).and_then(|(r, day)| Some((r, day.number(), self.by_amount.get(&self.amount(s))?)));
        found.into_iter().flat_map(move |(relation, day, same)| {
            let near = &same[same.partition_point(|&(d, _)| d < day - CONSIDERED)..];
            near.iter().take_while(move |&&(d, _)| d <= day + CONSIDERED).map(|&(_, t)| t).filter(move |&t| {
                let other = self.all[t];
                silent(relation, other)
                    && speaker.account != other.account
                    && !self.groups[s].iter().any(|&i| self.not_same.contains(&(&self.all[i].id, &other.id)))
            })
        })
    }

    /// Whether a paper or his word names the speaker's account for this pair.
    fn named(&self, s: usize, t: usize) -> bool {
        let (speaker, other) = (self.all[s], self.all[t]);
        if speaker.speaks == Some(Relation::Behind) {
            return self.source(s).is_some_and(|x| x.is_known());
        }
        let routed = other.merchant.and_then(|m| self.said.routes.get(&m)).is_some_and(|to| to.contains(&speaker.account));
        routed
            || other.digits.iter().any(|word| {
                let digits = word.trim_start_matches(['X', 'x']);
                let fit = self.endings.get(digits);
                (4..=6).contains(&digits.len()) && fit.is_some_and(|f| f.len() == 1 && f.contains(&speaker.account))
            })
    }

    fn evidence(&self, s: usize, t: usize) -> bool {
        apart(self.all[s], self.all[t]).is_some_and(|d| d <= PROVEN) && self.named(s, t)
    }

    fn pair(&self, out: &mut HashMap<TransactionId, Link>, s: usize, t: usize) {
        let Some(relation) = self.all[s].speaks else { return };
        let (speaker, other) = (&self.all[s].id, &self.all[t].id);
        for &i in &self.groups[s] {
            out.insert(self.all[i].id.clone(), Link::Pair { with: other.clone(), relation, speaker: true });
        }
        out.insert(other.clone(), Link::Pair { with: speaker.clone(), relation, speaker: false });
    }

    /// Step 1: his "same money". A charge named twice is left to the search.
    fn his_pairs(&self, out: &mut HashMap<TransactionId, Link>) {
        let ends = |p: &[TransactionId; 2]| Some([*self.at.get(&p[0])?, *self.at.get(&p[1])?]);
        let mut named: HashMap<usize, u32> = HashMap::new();
        for p in &self.said.same {
            let mut heads: Vec<usize> = p.iter().filter_map(|id| self.at.get(id)).map(|&i| self.head(i)).collect();
            heads.dedup();
            for head in heads {
                *named.entry(head).or_default() += 1;
            }
        }
        for [a, b] in self.said.same.iter().filter_map(ends) {
            let (s, t) = if self.all[a].speaks.is_some() { (self.head(a), b) } else { (self.head(b), a) };
            let fits = self.all[s].speaks.is_some() && self.all[t].speaks.is_none() && self.amount(s) == self.all[t].printed.cents();
            if fits && named.get(&s) == Some(&1) && named.get(&t) == Some(&1) {
                self.pair(out, s, t);
            }
        }
    }

    /// The speakers whose source he has to be asked for.
    fn unknown(&self, speakers: &[usize], taken: &HashMap<TransactionId, Link>) -> HashSet<usize> {
        // For each app and word, the accounts where some row with it has a candidate.
        let mut seen: HashMap<_, BTreeSet<&AccountId>> = HashMap::new();
        for &s in speakers {
            let found = self.candidates(s).filter(|&t| !taken.contains_key(&self.all[t].id));
            seen.entry((&self.all[s].account, &self.all[s].through)).or_default().extend(found.map(|t| &self.all[t].account));
        }
        let asked = |&s: &usize| {
            let c = self.all[s];
            c.speaks == Some(Relation::Behind)
                && !taken.contains_key(&c.id)
                && self.source(s).is_none_or(|x| {
                    // After "none of these": again when another account has such a row.
                    !x.is_known() && seen.get(&(&c.account, &c.through)).is_some_and(|a| a.iter().any(|a| !x.not.contains(a)))
                })
        };
        speakers.iter().copied().filter(asked).collect()
    }

    /// Step 2: the candidates, speaker first. One without evidence goes if both its charges have
    /// better, or if one has and nothing names this account for it.
    fn edges(&self, speakers: &[usize], unknown: &HashSet<usize>, taken: &HashMap<TransactionId, Link>) -> Vec<(usize, usize)> {
        let free = |i: usize| !taken.contains_key(&self.all[i].id);
        let mut edges = Vec::new();
        for &s in speakers.iter().filter(|&&s| free(s) && !unknown.contains(&s)) {
            let source = self.source(s);
            let from = |t: &usize| free(*t) && source.is_none_or(|x| x.allows(&self.all[*t].account));
            edges.extend(self.candidates(s).filter(from).map(|t| (s, t)));
        }
        let proven: Vec<bool> = edges.iter().map(|&(s, t)| self.evidence(s, t)).collect();
        let has: HashSet<usize> = edges.iter().zip(&proven).filter(|e| *e.1).flat_map(|(&(s, t), _)| [s, t]).collect();
        let stays = |&(&(s, t), &proof): &(&(usize, usize), &bool)| {
            let (a, b) = (has.contains(&s), has.contains(&t));
            proof || !((a && b) || ((a || b) && !self.named(s, t)))
        };
        edges.iter().zip(&proven).filter(stays).map(|e| *e.0).collect()
    }

    /// Steps 3 and 4 for one cluster: paired in order of day, or all of it held.
    fn settle_cluster(&self, out: &mut HashMap<TransactionId, Link>, cluster: &[usize], with: &HashMap<usize, Vec<usize>>, cover: &Cover) {
        let order = |speaks: bool| {
            let mut side: Vec<usize> = cluster.iter().copied().filter(|&i| self.all[i].speaks.is_some() == speaks).collect();
            side.sort_by_key(|&i| (self.all[i].day, i));
            side
        };
        let (left, right) = (order(true), order(false));
        let one = |side: &[usize]| side.iter().all(|&i| self.all[i].account == self.all[side[0]].account);
        let relation = self.all[left[0]].speaks;
        let proven = left.iter().all(|&s| self.all[s].speaks == relation && with[&s].iter().all(|&t| self.evidence(s, t)));
        let in_order = left.iter().zip(&right).all(|(&s, &t)| {
            let close = apart(self.all[s], self.all[t]).is_some_and(|d| d <= PROVEN) && with[&s].contains(&t);
            let shown = relation != Some(Relation::Behind) || self.all[s].day.is_some_and(|d| covered(cover, &self.all[t].account, d));
            close && shown
        });
        if proven && left.len() == right.len() && one(&left) && one(&right) && in_order {
            for (&s, &t) in left.iter().zip(&right) {
                self.pair(out, s, t);
            }
            return;
        }
        for &i in cluster {
            let mut others: Vec<TransactionId> = with[&i].iter().map(|&o| self.all[o].id.clone()).collect();
            others.sort();
            for &row in &self.groups[i] {
                out.insert(self.all[row].id.clone(), Link::Open(others.clone()));
            }
        }
    }

    /// A side without a partner.
    fn alone(&self, i: usize, unknown: &HashSet<usize>, cover: &Cover) -> Option<Link> {
        let c = self.all[i];
        let day = c.day.filter(|_| usable(c))?;
        let covered = |a: &AccountId| cover.around(a, day);
        Some(match c.speaks {
            Some(Relation::Behind) => {
                if unknown.contains(&self.head(i)) {
                    return Some(Link::NoSource);
                }
                let mut known = self.source(self.head(i))?.known();
                known.sort();
                if known.is_empty() || !known.iter().all(covered) {
                    return None;
                }
                Link::Alone(Alone::NotShown(known))
            }
            Some(Relation::Load) => Link::Alone(Alone::Moved),
            Some(Relation::Card) => (c.kind == Kind::Payment).then_some(Link::Alone(Alone::Moved))?,
            None => {
                let paid = matches!(c.kind, Kind::Paid | Kind::Received | Kind::Purchase | Kind::BalanceTransfer);
                let route = c.merchant.and_then(|m| self.said.routes.get(&m));
                let mut to = route.filter(|to| paid && c.through.is_none() && !to.is_empty())?.clone();
                to.sort();
                Link::Alone(if to.iter().all(covered) {
                    Alone::NotShown(to)
                } else if to.iter().all(|a| cover.no_paper(a, day)) {
                    Alone::NoPaper(to)
                } else {
                    Alone::Waiting(to)
                })
            }
        })
    }
}

/// A charge that is absent from the result is an ordinary charge.
pub fn settle(charges: &[Charge], said: &Said, cover: &Cover) -> HashMap<TransactionId, Link> {
    let table = Table::new(charges, said);
    let speakers: Vec<usize> =
        (0..table.all.len()).filter(|&i| table.all[i].speaks.is_some() && table.head(i) == i).collect();
    let mut out = HashMap::new();
    table.his_pairs(&mut out);
    let unknown = table.unknown(&speakers, &out);
    let mut with: HashMap<usize, Vec<usize>> = HashMap::new();
    for (s, t) in table.edges(&speakers, &unknown, &out) {
        with.entry(s).or_default().push(t);
        with.entry(t).or_default().push(s);
    }
    // Charges joined by candidates form a cluster.
    let mut done = HashSet::new();
    for &s in &speakers {
        if !with.contains_key(&s) || !done.insert(s) {
            continue;
        }
        let mut cluster = vec![s];
        let mut next = 0;
        while next < cluster.len() {
            let found: Vec<usize> = with[&cluster[next]].iter().copied().filter(|&i| done.insert(i)).collect();
            cluster.extend(found);
            next += 1;
        }
        table.settle_cluster(&mut out, &cluster, &with, cover);
    }
    for (i, c) in table.all.iter().enumerate() {
        if !out.contains_key(&c.id) {
            if let Some(link) = table.alone(i, &unknown, cover) {
                out.insert(c.id.clone(), link);
            }
        }
    }
    out
}
