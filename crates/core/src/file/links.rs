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
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    sync::Arc,
};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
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

#[derive(Clone, PartialEq, Eq)]
pub struct PaidFrom {
    /// The number of the answer: a later one replaces an earlier one for the accounts it names.
    pub number: u32,
    pub about: Result<AccountId, TransactionId>,
    pub through: Option<String>,
    pub to: Vec<AccountId>,
    pub not_from: Vec<AccountId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Link {
    Pair { with: TransactionId, relation: Relation, speaker: bool },
    /// Held: the other side of its cluster, one list shared by all who are asked about it.
    Open(Arc<[TransactionId]>),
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
#[derive(Clone, Default)]
struct Source<'a> {
    known: BTreeSet<&'a AccountId>,
    not: BTreeSet<&'a AccountId>,
}

impl Source<'_> {
    fn allows(&self, a: &AccountId) -> bool {
        if self.known.is_empty() {
            !self.not.contains(a)
        } else {
            self.known.contains(a)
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

/// All that settling looks at in a charge. Charges alike in it have the same candidates and the
/// same evidence, so the candidates are searched once for all of them: thousands of equal amounts
/// cost no more than a few, and none is dropped.
#[derive(PartialEq, Eq, Hash)]
struct Like<'a> {
    account: &'a AccountId,
    day: Option<i64>,
    speaks: Option<Relation>,
    /// Its [`Kind`].
    kind: u8,
    amount: Option<i64>,
    through: Option<&'a str>,
    /// The accounts a silent charge's route or text names.
    named: Vec<&'a AccountId>,
    /// Set for one that an answer of his names: it is like no other.
    only: Option<usize>,
}

/// The candidates between units of like charges.
struct Units {
    /// The charges of each, the first standing for all.
    members: Vec<Vec<usize>>,
    /// The unit of a charge.
    of: HashMap<usize, usize>,
    /// Silent units by their amount, then by day.
    by_amount: HashMap<i64, Vec<(i64, usize)>>,
}

/// Candidates between units: the speaker's, then the silent one.
type Edges = Vec<(usize, usize)>;

/// The charges and answers, indexed. Charges stand in the order of their ids.
struct Table<'a> {
    all: Vec<&'a Charge>,
    at: HashMap<&'a TransactionId, usize>,
    /// The rows each row stands with: a payment and the fee rows with its id, the largest first.
    groups: Vec<Vec<usize>>,
    said: &'a Said,
    /// Endings of four to six digits, and the accounts that have them.
    endings: HashMap<&'a str, BTreeSet<&'a AccountId>>,
    not_same: HashSet<(&'a TransactionId, &'a TransactionId)>,
    /// The days of the rows that say they are payments to a card, by card and amount.
    paid: HashMap<(&'a AccountId, i64), Vec<i64>>,
    /// The source of each app row's payment, worked out once.
    sources: Vec<Option<Source<'a>>>,
}

/// His answers about one thing: a later one replaces the earlier ones for the accounts it names.
type Answered<'a> = HashMap<(Result<&'a AccountId, &'a TransactionId>, Option<&'a str>), Source<'a>>;

fn answered(said: &Said) -> Answered<'_> {
    let mut answers: Vec<&PaidFrom> = said.paid_from.iter().collect();
    answers.sort_by_key(|p| p.number);
    let mut out = Answered::new();
    for p in answers {
        let about = match &p.about {
            Ok(account) => (Ok(account), p.through.as_deref()),
            Err(charge) => (Err(charge), None),
        };
        let x = out.entry(about).or_default();
        for a in p.to.iter().chain(&p.not_from) {
            x.known.remove(a);
            x.not.remove(a);
        }
        x.known.extend(&p.to);
        x.not.extend(&p.not_from);
    }
    out
}

impl<'a> Table<'a> {
    fn new(charges: &'a [Charge], said: &'a Said) -> Self {
        let mut all: Vec<&Charge> = charges.iter().collect();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        let at = all.iter().enumerate().map(|(i, c)| (&c.id, i)).collect();
        let mut shared: HashMap<_, Vec<usize>> = HashMap::new();
        let mut groups: Vec<Vec<usize>> = (0..all.len()).map(|i| vec![i]).collect();
        for (i, c) in all.iter().enumerate() {
            if let Some(reference) = c.reference.as_ref().filter(|_| c.speaks == Some(Relation::Behind)) {
                shared.entry((&c.account, reference, &c.through, usable(c))).or_default().push(i);
            }
        }
        for mut group in shared.into_values() {
            group.sort_by_key(|&i| (std::cmp::Reverse(all[i].printed.cents().unsigned_abs()), i));
            for &i in &group {
                groups[i] = group.clone();
            }
        }
        let mut endings: HashMap<&str, BTreeSet<&AccountId>> = HashMap::new();
        for (ending, account) in &said.endings {
            if (4..=6).contains(&ending.len()) && ending.bytes().all(|b| b.is_ascii_digit()) {
                endings.entry(ending).or_default().insert(account);
            }
        }
        let not_same = said.not_same.iter().flat_map(|p| [(&p[0], &p[1]), (&p[1], &p[0])]).collect();
        let mut paid: HashMap<_, Vec<i64>> = HashMap::new();
        for c in all.iter().filter(|c| c.speaks == Some(Relation::Card) && c.kind == Kind::Payment) {
            paid.entry((&c.account, c.printed.cents())).or_default().extend(c.day.map(Date::number));
        }
        let mut table = Table { all, at, groups, said, endings, not_same, paid, sources: Vec::new() };
        let answers = answered(said);
        table.sources = (0..table.all.len()).map(|i| table.find_source(i, &answers)).collect();
        table
    }

    fn head(&self, i: usize) -> usize {
        self.groups[i][0]
    }

    fn source(&self, i: usize) -> Option<&Source<'a>> {
        self.sources[i].as_ref()
    }

    fn find_source(&self, i: usize, answers: &Answered<'a>) -> Option<Source<'a>> {
        let c = self.all[i];
        if c.speaks != Some(Relation::Behind) {
            return None;
        }
        if let Some(x) = answers.get(&(Err(&c.id), None)).or_else(|| answers.get(&(Ok(&c.account), c.through.as_deref()))) {
            return Some(x.clone());
        }
        let word = c.through.as_deref()?;
        let tail = &word[word.trim_end_matches(|x: char| x.is_ascii_digit()).len()..];
        let fit: BTreeSet<&AccountId> = self
            .endings
            .iter()
            .filter(|(ending, _)| tail.ends_with(*ending))
            .flat_map(|(_, accounts)| accounts.iter().copied())
            .collect();
        (fit.len() == 1).then(|| Source { known: fit, not: BTreeSet::new() })
    }

    /// What the silent side shows; `None` for amounts no charge can have.
    fn amount(&self, s: usize) -> Option<i64> {
        let c = self.all[s];
        let printed = self.groups[s].iter().try_fold(0i64, |sum, &i| sum.checked_add(self.all[i].printed.cents()))?;
        match c.speaks {
            Some(Relation::Behind) => Some(printed),
            Some(Relation::Load) if printed > 0 => {
                let fee = c.fee.map_or(Some(0), |f| f.cents().checked_abs())?;
                printed.checked_sub(fee)?.checked_neg()
            }
            _ => printed.checked_neg(),
        }
    }

    /// The accounts a silent charge's route, or an ending in its text, names.
    fn names(&self, t: usize) -> Vec<&'a AccountId> {
        let c = self.all[t];
        let routed = c.merchant.and_then(|m| self.said.routes.get(&m)).into_iter().flatten();
        let written = c.digits.iter().filter_map(|word| {
            let fit = self.endings.get(word.trim_start_matches(['X', 'x']))?;
            fit.first().copied().filter(|_| fit.len() == 1)
        });
        routed.chain(written).collect::<BTreeSet<_>>().into_iter().collect()
    }

    fn pair(&self, out: &mut HashMap<TransactionId, Link>, s: usize, t: usize) {
        let Some(relation) = self.all[s].speaks else { return };
        let (speaker, other) = (&self.all[s].id, &self.all[t].id);
        for &i in &self.groups[s] {
            out.insert(self.all[i].id.clone(), Link::Pair { with: other.clone(), relation, speaker: true });
        }
        out.insert(other.clone(), Link::Pair { with: speaker.clone(), relation, speaker: false });
    }

    /// Whether his "same money" about these two can be taken: they could be candidates, and the
    /// amounts fit. A smaller bank row is part of a payment behind the app: the rest came from the
    /// app's own balance.
    fn may_be_one(&self, s: usize, t: usize) -> bool {
        let (speaker, other) = (self.all[s], self.all[t]);
        let (Some(relation), Some(total)) = (speaker.speaks, self.amount(s)) else { return false };
        let bank = other.printed.cents();
        let part = relation == Relation::Behind
            && bank.signum() == total.signum()
            && bank.unsigned_abs() < total.unsigned_abs()
            && self.source(s).is_none_or(|x| x.allows(&other.account));
        let could = usable(speaker) && usable(other) && silent(relation, other) && speaker.account != other.account;
        could && (bank == total || part)
    }

    /// Step 1: his "same money". One about a charge that is gone is none; a charge named twice is
    /// left to the search.
    fn his_pairs(&self, out: &mut HashMap<TransactionId, Link>) {
        let answers: Vec<[usize; 2]> =
            self.said.same.iter().filter_map(|p| Some([*self.at.get(&p[0])?, *self.at.get(&p[1])?])).collect();
        let mut named: HashMap<usize, u32> = HashMap::new();
        for &[a, b] in &answers {
            *named.entry(self.head(a)).or_default() += 1;
            if self.head(b) != self.head(a) {
                *named.entry(self.head(b)).or_default() += 1;
            }
        }
        for [a, b] in answers {
            let (s, t) = if self.all[a].speaks.is_some() { (self.head(a), b) } else { (self.head(b), a) };
            if named.get(&s) == Some(&1) && named.get(&t) == Some(&1) && self.may_be_one(s, t) {
                self.pair(out, s, t);
            }
        }
    }

    /// The charges left to the search, those alike together.
    fn units(&self, taken: &HashMap<TransactionId, Link>) -> Units {
        let about: HashSet<&TransactionId> = self.said.paid_from.iter().filter_map(|p| p.about.as_ref().err()).collect();
        let refused: HashSet<&TransactionId> = self.not_same.iter().map(|p| p.0).collect();
        let mut units = Units { members: Vec::new(), of: HashMap::new(), by_amount: HashMap::new() };
        let mut known: HashMap<Like<'a>, usize> = HashMap::new();
        for (i, &c) in self.all.iter().enumerate() {
            if taken.contains_key(&c.id) || !usable(c) || self.head(i) != i {
                continue;
            }
            let alone = self.groups[i].iter().any(|&r| refused.contains(&self.all[r].id)) || about.contains(&c.id);
            let like = Like {
                account: &c.account,
                day: c.day.map(Date::number),
                speaks: c.speaks,
                kind: c.kind as u8,
                amount: if c.speaks.is_some() { self.amount(i) } else { Some(c.printed.cents()) },
                through: c.through.as_deref(),
                named: if c.speaks.is_some() { Vec::new() } else { self.names(i) },
                only: alone.then_some(i),
            };
            let next = units.members.len();
            let unit = *known.entry(like).or_insert(next);
            if unit == next {
                units.members.push(Vec::new());
                if let Some(day) = c.day.filter(|_| c.speaks.is_none()) {
                    units.by_amount.entry(c.printed.cents()).or_default().push((day.number(), unit));
                }
            }
            units.members[unit].push(i);
            units.of.insert(i, unit);
        }
        units.by_amount.values_mut().for_each(|same| same.sort_unstable());
        units
    }

    /// Silent units that fit a speaker by amount, account, days and his "not the same".
    fn candidates<'u>(&'u self, units: &'u Units, s: usize) -> impl Iterator<Item = usize> + 'u {
        let speaker = self.all[s];
        let found = speaker.speaks.zip(speaker.day).and_then(|(r, day)| Some((r, day.number(), units.by_amount.get(&self.amount(s)?)?)));
        found.into_iter().flat_map(move |(relation, day, same)| {
            let near = &same[same.partition_point(|&(d, _)| d < day - CONSIDERED)..];
            near.iter().take_while(move |&&(d, _)| d <= day + CONSIDERED).map(|&(_, u)| u).filter(move |&u| {
                let other = self.all[units.members[u][0]];
                silent(relation, other)
                    && speaker.account != other.account
                    && !self.groups[s].iter().any(|&i| self.not_same.contains(&(&self.all[i].id, &other.id)))
            })
        })
    }

    /// Whether a paper or his word names the speaker's account for this pair.
    fn named(&self, s: usize, t: usize) -> bool {
        let speaker = self.all[s];
        if speaker.speaks == Some(Relation::Behind) {
            return self.source(s).is_some_and(|x| !x.known.is_empty());
        }
        self.names(t).contains(&&speaker.account)
    }

    fn evidence(&self, s: usize, t: usize) -> bool {
        apart(self.all[s], self.all[t]).is_some_and(|d| d <= PROVEN) && self.named(s, t)
    }

    /// The speakers whose source he has to be asked for.
    fn unknown(&self, units: &Units) -> HashSet<usize> {
        let speakers = || units.members.iter().filter(|m| self.all[m[0]].speaks == Some(Relation::Behind));
        // For each app and word, the accounts where some row with it has a candidate.
        let mut seen: HashMap<_, BTreeSet<&AccountId>> = HashMap::new();
        for m in speakers() {
            let c = self.all[m[0]];
            let found = self.candidates(units, m[0]).map(|u| &self.all[units.members[u][0]].account);
            seen.entry((&c.account, &c.through)).or_default().extend(found);
        }
        let asked = |m: &&Vec<usize>| {
            let c = self.all[m[0]];
            self.source(m[0]).is_none_or(|x| {
                // After "none of these": again when another account has such a row.
                x.known.is_empty() && seen.get(&(&c.account, &c.through)).is_some_and(|a| a.iter().any(|a| !x.not.contains(a)))
            })
        };
        speakers().filter(asked).flatten().copied().collect()
    }

    /// Step 2: the candidates between units, speaker first. One without evidence goes if both its
    /// sides have better, or if one has and nothing names this account for it. Returns those that
    /// stay, and those dropped for both sides having better although the account is named.
    fn edges(&self, units: &Units, unknown: &HashSet<usize>) -> (Edges, Edges) {
        let first = |u: usize| units.members[u][0];
        let mut edges = Vec::new();
        for (u, m) in units.members.iter().enumerate() {
            if self.all[m[0]].speaks.is_none() || unknown.contains(&m[0]) {
                continue;
            }
            let source = self.source(m[0]);
            let from = |t: &usize| source.is_none_or(|x| x.allows(&self.all[first(*t)].account));
            edges.extend(self.candidates(units, m[0]).filter(from).map(|t| (u, t)));
        }
        let proven: Vec<bool> = edges.iter().map(|&(s, t)| self.evidence(first(s), first(t))).collect();
        let has: HashSet<usize> = edges.iter().zip(&proven).filter(|e| *e.1).flat_map(|(&(s, t), _)| [s, t]).collect();
        let (mut stay, mut dropped) = (Vec::new(), Vec::new());
        for (&(s, t), &proof) in edges.iter().zip(&proven) {
            let (a, b) = (has.contains(&s), has.contains(&t));
            let named = || self.named(first(s), first(t));
            if proof || !(a || b) || (!(a && b) && named()) {
                stay.push((s, t));
            } else if a && b && named() {
                dropped.push((s, t));
            }
        }
        (stay, dropped)
    }

    /// Money back on a card may be his payment or a refund. It is taken for the payment the bank
    /// row shows only where the card has no row that says it is that payment, and its papers leave
    /// no room for one, 15 days either side.
    fn may_be_the_payment(&self, cover: &Cover, s: usize, day: Date) -> bool {
        let (speaker, bank) = (self.all[s], day.number());
        let rows = self.paid.get(&(&speaker.account, speaker.printed.cents()));
        let another = rows.is_some_and(|days| days.iter().any(|d| (d - bank).abs() <= CONSIDERED));
        let earlier = Date::from_number(bank - (CONSIDERED - PROVEN));
        !another && cover.around(&speaker.account, earlier) && covered(cover, &speaker.account, day)
    }

    /// Steps 3 and 4 for one cluster of units: paired in order of day, or all of it held.
    fn settle_cluster(
        &self,
        out: &mut HashMap<TransactionId, Link>,
        units: &Units,
        cluster: &[usize],
        with: &HashMap<usize, Vec<usize>>,
        cover: &Cover,
    ) -> bool {
        let order = |speaks: bool| {
            let members = cluster.iter().flat_map(|&u| units.members[u].iter().copied());
            let mut side: Vec<usize> = members.filter(|&i| self.all[i].speaks.is_some() == speaks).collect();
            side.sort_by_key(|&i| (self.all[i].day, i));
            side
        };
        let (left, right) = (order(true), order(false));
        let one = |side: &[usize]| side.iter().all(|&i| self.all[i].account == self.all[side[0]].account);
        let relation = self.all[left[0]].speaks;
        let first = |u: usize| units.members[u][0];
        let proven = cluster.iter().filter(|&&u| self.all[first(u)].speaks.is_some()).all(|&u| {
            self.all[first(u)].speaks == relation && with[&u].iter().all(|&t| self.evidence(first(u), first(t)))
        });
        let holds = |(&s, &t): (&usize, &usize)| {
            let (speaker, other) = (self.all[s], self.all[t]);
            let close = apart(speaker, other).is_some_and(|d| d <= PROVEN) && with[&units.of[&s]].contains(&units.of[&t]);
            let shown = relation != Some(Relation::Behind) || speaker.day.is_some_and(|d| covered(cover, &other.account, d));
            let paid = speaker.kind != Kind::PaymentOrCredit || other.day.is_some_and(|d| self.may_be_the_payment(cover, s, d));
            close && shown && paid
        };
        if proven && left.len() == right.len() && one(&left) && one(&right) && left.iter().zip(&right).all(holds) {
            for (&s, &t) in left.iter().zip(&right) {
                self.pair(out, s, t);
            }
            return true;
        }
        for (side, other) in [(&left, &right), (&right, &left)] {
            let mut ids: Vec<usize> = other.clone();
            ids.sort_unstable();
            let others: Arc<[TransactionId]> = ids.iter().map(|&o| self.all[o].id.clone()).collect();
            for &i in side {
                for &row in &self.groups[i] {
                    out.insert(self.all[row].id.clone(), Link::Open(others.clone()));
                }
            }
        }
        false
    }

    /// Settles every cluster. A dropped candidate comes back if only one of its sides ends up
    /// paired, since the other may still be what the paired one truly goes with.
    fn clusters(&self, out: &mut HashMap<TransactionId, Link>, units: &Units, unknown: &HashSet<usize>, cover: &Cover) {
        let (mut edges, mut dropped) = self.edges(units, unknown);
        loop {
            let mut with: HashMap<usize, Vec<usize>> = HashMap::new();
            for &(s, t) in &edges {
                with.entry(s).or_default().push(t);
                with.entry(t).or_default().push(s);
            }
            // Units joined by candidates form a cluster.
            let (mut found, mut done, mut paired) = (HashMap::new(), HashSet::new(), HashSet::new());
            for unit in 0..units.members.len() {
                if !with.contains_key(&unit) || !done.insert(unit) {
                    continue;
                }
                let mut cluster = vec![unit];
                let mut next = 0;
                while next < cluster.len() {
                    let more: Vec<usize> = with[&cluster[next]].iter().copied().filter(|&u| done.insert(u)).collect();
                    cluster.extend(more);
                    next += 1;
                }
                if self.settle_cluster(&mut found, units, &cluster, &with, cover) {
                    paired.extend(cluster);
                }
            }
            let (back, still): (Vec<_>, Vec<_>) = dropped.into_iter().partition(|(s, t)| paired.contains(s) != paired.contains(t));
            if back.is_empty() {
                out.extend(found);
                return;
            }
            edges.extend(back);
            dropped = still;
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
                let known = &self.source(self.head(i))?.known;
                if known.is_empty() || !known.iter().all(|a| covered(a)) {
                    return None;
                }
                Link::Alone(Alone::NotShown(known.iter().map(|&a| a.clone()).collect()))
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
    let mut out = HashMap::new();
    table.his_pairs(&mut out);
    let units = table.units(&out);
    let unknown = table.unknown(&units);
    table.clusters(&mut out, &units, &unknown, cover);
    for (i, c) in table.all.iter().enumerate() {
        if !out.contains_key(&c.id) {
            if let Some(link) = table.alone(i, &unknown, cover) {
                out.insert(c.id.clone(), link);
            }
        }
    }
    out
}
