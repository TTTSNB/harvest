//! Money between accounts. The result depends only on the set of charges and answers.
//!
//! Inside, everything is a position: charges stand in the order of their ids, and accounts and
//! words are numbered once. Ids are looked up at the start and written at the end, since this runs
//! in full after every answer.
use super::days::{AccountDays, Cover};
use crate::{
    model::{
        ids::{AccountId, TransactionId},
        Filing,
    },
    money::Money,
    read::{Date, Kind},
};
use std::{
    cmp::Reverse,
    collections::{BTreeSet, HashMap},
    sync::Arc,
};

/// Days apart, at most: for a pair to be considered, and for it to prove anything.
const CONSIDERED: i64 = 15;
const PROVEN: i64 = 5;
/// No position.
const NONE: usize = usize::MAX;
/// No day.
const NO_DAY: i64 = i64::MIN;
/// The rows offered for a payment that may have been paid in part.
const OFFERED: usize = 12;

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
    /// Who its text says carried the money: an app or a processor, numbered as merchants are.
    pub carrier: Option<u32>,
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
    /// For each merchant, what holds from which day: for a charge, the entry with the latest first
    /// day not after its day. No account: no route from that day.
    pub routes: HashMap<u32, Vec<(Date, Vec<AccountId>)>>,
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

/// The accounts a payment behind an app row was paid from, or those it was not; sorted numbers.
#[derive(Default)]
struct Source {
    known: Vec<usize>,
    not: Vec<usize>,
}

impl Source {
    fn allows(&self, a: usize) -> bool {
        if self.known.is_empty() {
            !self.not.contains(&a)
        } else {
            self.known.contains(&a)
        }
    }
}

fn usable(c: &Charge) -> bool {
    !c.held && c.day.is_some() && c.kind != Kind::Hold && (c.kind != Kind::Pending || c.filed.is_some())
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
fn covered(account: AccountDays<'_>, day: i64) -> bool {
    account.around(day) && account.around(day + CONSIDERED - PROVEN)
}

/// All that settling looks at in a charge. Charges alike in it have the same candidates and the
/// same evidence, so the candidates are searched once for all of them: thousands of equal amounts
/// cost no more than a few, and none is dropped. The silent ones sort first, by amount and day.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Like {
    /// 0 for silent, else the [`Relation`] plus 1.
    speaks: u8,
    amount: Option<i64>,
    day: i64,
    account: usize,
    /// Its [`Kind`].
    kind: u8,
    through: usize,
    /// The set of accounts a silent charge's route or text names.
    named: usize,
    /// Set for one that an answer of his names: it is like no other.
    only: usize,
    /// A silent charge's carrier.
    carrier: Option<u32>,
}

/// A run of like charges.
struct Unit {
    like: Like,
    from: usize,
    to: usize,
}

/// The charges left to the search, those alike together.
struct Units {
    /// The silent units first, by amount and day.
    all: Vec<Unit>,
    silent: usize,
    /// The charges of the units, one unit after the other.
    members: Vec<usize>,
    /// The unit of a charge.
    of: Vec<usize>,
}

impl Units {
    fn members(&self, u: usize) -> &[usize] {
        &self.members[self.all[u].from..self.all[u].to]
    }
    /// The charge that stands for all of a unit.
    fn first(&self, u: usize) -> usize {
        self.members[self.all[u].from]
    }
}

/// Candidates between units: the speaker's, then the silent one.
type Edges = Vec<(usize, usize)>;

/// What a pair or an open cluster says of a charge.
#[derive(Clone, Copy)]
enum Found {
    Pair { with: usize, relation: Relation, speaker: bool },
    /// Which of the lists of others.
    Open(usize),
}

/// The charges and answers by position.
struct Table<'a> {
    /// In the order of their ids.
    all: Vec<&'a Charge>,
    /// Every account that is named anywhere, in the order of the ids: its number is its place.
    accounts: Vec<&'a AccountId>,
    /// Of each charge: its account, its day, and its `through` word.
    account: Vec<usize>,
    day: Vec<i64>,
    through: Vec<usize>,
    /// The rows a row stands with, a payment and the fee rows with its id: the first of them, the
    /// largest, and the one after each.
    head: Vec<usize>,
    next: Vec<usize>,
    sources: Vec<Source>,
    /// The source of each app row's payment.
    source: Vec<usize>,
    /// Sets of accounts, the first empty.
    sets: Vec<Vec<usize>>,
    /// The set a silent charge's route or text names.
    named: Vec<usize>,
    said: &'a Said,
    /// Both ways round, sorted.
    not_same: Vec<(usize, usize)>,
    /// The rows that say they are payments to a card: card, amount, day; sorted.
    paid: Vec<(usize, i64, i64)>,
    /// Who carries the payments of an app at a bank, by his answers: app, bank account, carrier.
    taught: BTreeSet<(usize, usize, u32)>,
}

fn number(accounts: &[&AccountId], a: &AccountId) -> usize {
    accounts.binary_search(&a).expect("every account named is numbered")
}

/// The accounts that have one of the endings `fits` takes.
fn having(endings: &[(&str, usize)], fits: impl Fn(&str) -> bool) -> Vec<usize> {
    let mut found: Vec<usize> = endings.iter().filter(|e| fits(e.0)).map(|e| e.1).collect();
    found.sort_unstable();
    found.dedup();
    found
}

fn intern(sets: &mut Vec<Vec<usize>>, mut set: Vec<usize>) -> usize {
    set.sort_unstable();
    set.dedup();
    sets.iter().position(|s| *s == set).unwrap_or_else(|| {
        sets.push(set);
        sets.len() - 1
    })
}

impl<'a> Table<'a> {
    fn new(charges: &'a [Charge], said: &'a Said) -> Self {
        let mut all: Vec<&Charge> = charges.iter().collect();
        all.sort_unstable_by(|a, b| a.id.cmp(&b.id));
        let mut accounts: BTreeSet<&AccountId> = all.iter().map(|c| &c.account).collect();
        accounts.extend(said.endings.iter().map(|e| &e.1));
        accounts.extend(said.routes.values().flatten().flat_map(|r| &r.1));
        for p in &said.paid_from {
            accounts.extend(p.about.as_ref().ok().into_iter().chain(&p.to).chain(&p.not_from));
        }
        let accounts: Vec<&AccountId> = accounts.into_iter().collect();
        let n = all.len();
        let mut words: HashMap<&str, usize> = HashMap::new();
        let through = all
            .iter()
            .map(|c| {
                c.through.as_deref().map_or(NONE, |word| {
                    let next = words.len();
                    *words.entry(word).or_insert(next)
                })
            })
            .collect();
        let mut table = Table {
            account: all.iter().map(|c| number(&accounts, &c.account)).collect(),
            day: all.iter().map(|c| c.day.map_or(NO_DAY, Date::number)).collect(),
            through,
            head: (0..n).collect(),
            next: vec![NONE; n],
            sources: Vec::new(),
            source: vec![NONE; n],
            sets: vec![Vec::new()],
            named: vec![0; n],
            said,
            not_same: Vec::new(),
            paid: Vec::new(),
            taught: BTreeSet::new(),
            all,
            accounts,
        };
        table.group();
        table.find_sources(&words);
        table.find_names();
        for p in &said.not_same {
            if let (Some(a), Some(b)) = (table.at(&p[0]), table.at(&p[1])) {
                table.not_same.extend([(a, b), (b, a)]);
            }
        }
        table.not_same.sort_unstable();
        for (i, c) in table.all.iter().enumerate() {
            if c.speaks == Some(Relation::Card) && c.kind == Kind::Payment && c.day.is_some() {
                table.paid.push((table.account[i], c.printed.cents(), table.day[i]));
            }
        }
        table.paid.sort_unstable();
        table
    }

    fn at(&self, id: &TransactionId) -> Option<usize> {
        self.all.binary_search_by(|c| c.id.cmp(id)).ok()
    }

    /// Joins each payment behind an app row with the fee rows with its id.
    fn group(&mut self) {
        let mut rows: Vec<_> = (0..self.all.len())
            .filter_map(|i| {
                let c = self.all[i];
                let reference = c.reference.as_deref().filter(|_| c.speaks == Some(Relation::Behind))?;
                Some(((self.account[i], reference, self.through[i], usable(c)), Reverse(c.printed.cents().unsigned_abs()), i))
            })
            .collect();
        rows.sort_unstable();
        for pair in rows.windows(2) {
            let ((key, _, before), (other, _, row)) = (pair[0], pair[1]);
            if key == other {
                self.head[row] = self.head[before];
                self.next[before] = row;
            }
        }
    }

    /// Where each app payment came from: his answers, else the digits of its word. A later answer
    /// about one thing replaces the earlier ones for the accounts it names.
    fn find_sources(&mut self, words: &HashMap<&str, usize>) {
        // By whether it is about one charge, that charge or the account, and the word.
        let mut answers: HashMap<(bool, usize, usize), usize> = HashMap::new();
        let mut given: Vec<&PaidFrom> = self.said.paid_from.iter().collect();
        given.sort_by_key(|p| p.number);
        for p in given {
            let about = match &p.about {
                Ok(account) => {
                    let word = p.through.as_deref().map_or(Some(NONE), |w| words.get(w).copied());
                    word.map(|w| (false, number(&self.accounts, account), w))
                }
                Err(charge) => self.at(charge).map(|i| (true, i, NONE)),
            };
            // About a charge that is gone, or a word no row has.
            let Some(about) = about else { continue };
            let next = self.sources.len();
            let at = *answers.entry(about).or_insert(next);
            if at == next {
                self.sources.push(Source::default());
            }
            let numbers = |of: &[AccountId]| of.iter().map(|a| number(&self.accounts, a)).collect::<Vec<_>>();
            let (to, not) = (numbers(&p.to), numbers(&p.not_from));
            let x = &mut self.sources[at];
            for side in [&mut x.known, &mut x.not] {
                side.retain(|a| !to.contains(a) && !not.contains(a));
            }
            x.known.extend(to);
            x.not.extend(not);
            for side in [&mut x.known, &mut x.not] {
                side.sort_unstable();
                side.dedup();
            }
        }
        let endings = self.endings();
        let mut by_word: HashMap<usize, usize> = HashMap::new();
        for i in 0..self.all.len() {
            let c = self.all[i];
            if c.speaks != Some(Relation::Behind) {
                continue;
            }
            let word = self.through[i];
            let answered = answers.get(&(true, i, NONE)).or_else(|| answers.get(&(false, self.account[i], word)));
            self.source[i] = if let Some(&x) = answered {
                x
            } else if let Some(text) = c.through.as_deref() {
                *by_word.entry(word).or_insert_with(|| {
                    let tail = &text[text.trim_end_matches(|x: char| x.is_ascii_digit()).len()..];
                    let known = having(&endings, |ending| tail.ends_with(ending));
                    if known.len() != 1 {
                        return NONE;
                    }
                    self.sources.push(Source { known, not: Vec::new() });
                    self.sources.len() - 1
                })
            } else {
                NONE
            };
        }
    }

    /// Endings of four to six digits, each with an account that has it.
    fn endings(&self) -> Vec<(&'a str, usize)> {
        let fit = |e: &str| (4..=6).contains(&e.len()) && e.bytes().all(|b| b.is_ascii_digit());
        let endings = self.said.endings.iter().filter(|e| fit(&e.0));
        endings.map(|(ending, a)| (ending.as_str(), number(&self.accounts, a))).collect()
    }

    /// The accounts each silent charge's route, or an ending in its text, names.
    fn find_names(&mut self) {
        let endings = self.endings();
        let mut routes: HashMap<u32, Vec<(i64, usize)>> = HashMap::new();
        for (&merchant, timeline) in &self.said.routes {
            for (from, to) in timeline {
                let to = to.iter().map(|a| number(&self.accounts, a)).collect();
                let set = intern(&mut self.sets, to);
                routes.entry(merchant).or_default().push((from.number(), set));
            }
        }
        for i in 0..self.all.len() {
            let c = self.all[i];
            if c.speaks.is_some() {
                continue;
            }
            let day = self.day[i];
            let holds = c.merchant.and_then(|m| routes.get(&m)).and_then(|t| t.iter().filter(|r| r.0 <= day).max_by_key(|r| r.0));
            let mut set = holds.map_or(0, |r| r.1);
            for word in &c.digits {
                let digits = word.trim_start_matches(['X', 'x']);
                // The ending of one account only.
                let has = having(&endings, |ending| ending == digits);
                if has.len() == 1 && !self.sets[set].contains(&has[0]) {
                    let mut with = self.sets[set].clone();
                    with.push(has[0]);
                    set = intern(&mut self.sets, with);
                }
            }
            self.named[i] = set;
        }
    }

    /// A row and those that stand with it, from the first of them.
    fn rows(&self, head: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(head), |&i| Some(self.next[i]).filter(|&n| n != NONE))
    }

    fn source(&self, i: usize) -> Option<&Source> {
        self.sources.get(self.source[i])
    }

    /// Days apart; `None` without a day.
    fn apart(&self, s: usize, t: usize) -> Option<i64> {
        let (a, b) = (self.day[s], self.day[t]);
        (a != NO_DAY && b != NO_DAY).then(|| (a - b).abs())
    }

    /// What the silent side shows; `None` for amounts no charge can have.
    fn amount(&self, s: usize) -> Option<i64> {
        let c = self.all[s];
        let printed = self.rows(s).try_fold(0i64, |sum, i| sum.checked_add(self.all[i].printed.cents()))?;
        match c.speaks {
            Some(Relation::Behind) => Some(printed),
            Some(Relation::Load) if printed > 0 => {
                let fee = c.fee.map_or(Some(0), |f| f.cents().checked_abs())?;
                printed.checked_sub(fee)?.checked_neg()
            }
            _ => printed.checked_neg(),
        }
    }

    fn pair(&self, found: &mut [Option<Found>], s: usize, t: usize) {
        let Some(relation) = self.all[s].speaks else { return };
        for i in self.rows(s) {
            found[i] = Some(Found::Pair { with: t, relation, speaker: true });
        }
        found[t] = Some(Found::Pair { with: s, relation, speaker: false });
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
            && self.source(s).is_none_or(|x| x.allows(self.account[t]));
        let could = usable(speaker) && usable(other) && silent(relation, other) && self.account[s] != self.account[t];
        could && (bank == total || part)
    }

    /// Step 1: his "same money". One about a charge that is gone is none; a charge named twice is
    /// left to the search.
    fn his_pairs(&self, found: &mut [Option<Found>]) {
        let answers: Vec<[usize; 2]> = self.said.same.iter().filter_map(|p| Some([self.at(&p[0])?, self.at(&p[1])?])).collect();
        let mut named: HashMap<usize, u32> = HashMap::new();
        for &[a, b] in &answers {
            *named.entry(self.head[a]).or_default() += 1;
            if self.head[b] != self.head[a] {
                *named.entry(self.head[b]).or_default() += 1;
            }
        }
        for [a, b] in answers {
            let (s, t) = if self.all[a].speaks.is_some() { (self.head[a], b) } else { (self.head[b], a) };
            if named.get(&s) == Some(&1) && named.get(&t) == Some(&1) && self.may_be_one(s, t) {
                self.pair(found, s, t);
            }
        }
    }

    fn his_pair(&self, a: usize, b: usize) -> bool {
        let (a, b) = (&self.all[a].id, &self.all[b].id);
        self.said.same.iter().any(|[x, y]| (x, y) == (a, b) || (x, y) == (b, a))
    }

    /// Every pair of his with a payment behind an app says who carries them at that bank.
    fn learn(&mut self, his: &[Option<Found>]) {
        for (i, found) in his.iter().enumerate() {
            let Some(Found::Pair { with, relation: Relation::Behind, speaker: true }) = *found else { continue };
            if let Some(m) = self.all[with].carrier {
                self.taught.insert((self.account[i], self.account[with], m));
            }
        }
    }

    /// Whether the text of this bank row is one the payments of this app are known by.
    fn is_taught(&self, s: usize, t: usize) -> bool {
        self.all[t].carrier.is_some_and(|m| self.taught.contains(&(self.account[s], self.account[t], m)))
    }

    /// Whether anything is known of what this app's payments are called at the account of `t`.
    fn knows(&self, s: usize, t: usize) -> bool {
        let (app, bank) = (self.account[s], self.account[t]);
        self.taught.range((app, bank, 0)..=(app, bank, u32::MAX)).next().is_some()
    }

    /// Whether `u` may be the part of the payment `s` paid in part from the app's balance: smaller,
    /// of its sign, within 15 days, on a possible source, under the carrier taught there or where
    /// none is, and not ruled out.
    fn part_of(&self, s: usize, u: usize) -> bool {
        let Some((source, total)) = self.source(s).zip(self.amount(s)) else { return false };
        let amount = self.all[u].printed.cents();
        amount.signum() == total.signum()
            && amount.unsigned_abs() < total.unsigned_abs()
            && source.known.contains(&self.account[u])
            && self.account[u] != self.account[s]
            && self.apart(s, u).is_some_and(|d| d <= CONSIDERED)
            && (self.is_taught(s, u) || !self.knows(s, u))
            && !self.rows(s).any(|i| self.not_same.binary_search(&(i, u)).is_ok())
    }

    /// An app payment without a partner may have been paid in part from the app's balance, the
    /// rest by a smaller bank row near it. While such a row stands unexplained, he is asked: one
    /// under the app's carrier, or any on an account where no carrier of the app is known. One
    /// paired by its amount is asked too, if such a row is as near to it as its partner or nearer,
    /// or, up to 15 days, if its bank row may be the part of another payment of the app that has no
    /// partner (held in a cluster or not): two payments of X and 2X, each half from the balance,
    /// would else have the part of the larger for the whole of the smaller. The larger is not
    /// offered that row: it would hold 14.08 in 100 rows once taught, over the ceiling of 14.
    fn part_left_open(&self, found: &mut [Option<Found>], lists: &mut Vec<Vec<usize>>, unknown: &[bool]) {
        let mut bank: Vec<(usize, i64, usize)> = (0..self.all.len())
            .filter(|&i| usable(self.all[i]) && silent(Relation::Behind, self.all[i]))
            .map(|i| (self.account[i], self.day[i], i))
            .collect();
        bank.sort_unstable();
        let paired: Vec<Option<usize>> = found
            .iter()
            .map(|f| if let Some(Found::Pair { with, .. }) = f { Some(*with) } else { None })
            .collect();
        let behind = |s: usize| self.all[s].speaks == Some(Relation::Behind) && self.head[s] == s;
        // The payments without a partner that may be the whole of a part, by app and day.
        let mut loose: Vec<(usize, i64, usize)> = (0..self.all.len())
            .filter(|&s| behind(s) && paired[s].is_none() && usable(self.all[s]) && !unknown[s])
            .map(|s| (self.account[s], self.day[s], s))
            .collect();
        loose.sort_unstable();
        // His word on a pair stands.
        let his = |s: usize| paired[s].is_some_and(|t| self.rows(s).any(|i| self.his_pair(i, t)));
        // A pair by amount is contested when its bank row may be the part of a rival. A contested
        // payment is a rival too: its own part may be the whole of the next smaller one (X, 2X, 4X).
        // From the snapshot, round by round, so that no order of rows matters.
        let mut contested = vec![false; self.all.len()];
        let mut left: Vec<usize> = (0..self.all.len())
            .filter(|&s| behind(s) && paired[s].is_some() && !his(s) && usable(self.all[s]) && !unknown[s])
            .collect();
        let mut fresh: Option<Vec<usize>> = None;
        while !left.is_empty() {
            let claims = |s: usize| {
                let t = paired[s].unwrap_or(s);
                match &fresh {
                    None => {
                        let from = loose.partition_point(|&(a, d, _)| (a, d) < (self.account[s], self.day[t] - CONSIDERED));
                        let span = loose[from..].iter().take_while(|&&(a, d, _)| a == self.account[s] && d <= self.day[t] + CONSIDERED);
                        span.into_iter().any(|&(_, _, r)| self.part_of(r, t))
                    }
                    Some(rivals) => rivals.iter().any(|&r| self.account[r] == self.account[s] && self.part_of(r, t)),
                }
            };
            let (hit, rest): (Vec<usize>, Vec<usize>) = left.into_iter().partition(|&s| claims(s));
            if hit.is_empty() {
                break;
            }
            hit.iter().for_each(|&s| contested[s] = true);
            (fresh, left) = (Some(hit), rest);
        }
        for s in 0..self.all.len() {
            if !behind(s) || matches!(found[s], Some(Found::Open(_))) || his(s) || !usable(self.all[s]) || unknown[s] {
                continue;
            }
            let limit = match paired[s] {
                Some(t) if !contested[s] => self.apart(s, t).unwrap_or(CONSIDERED),
                _ => CONSIDERED,
            };
            let Some((source, total)) = self.source(s).zip(self.amount(s)) else { continue };
            let day = self.day[s];
            let mut near: Vec<usize> = Vec::new();
            for &account in &source.known {
                let from = bank.partition_point(|&(a, d, _)| (a, d) < (account, day - CONSIDERED));
                let span = bank[from..].iter().take_while(|&&(a, d, _)| a == account && d <= day + CONSIDERED);
                near.extend(span.map(|x| x.2).filter(|&u| {
                    let amount = self.all[u].printed.cents();
                    let smaller = amount.signum() == total.signum() && amount.unsigned_abs() < total.unsigned_abs();
                    smaller
                        && paired[u].is_none()
                        && self.apart(s, u).is_some_and(|d| d <= limit)
                        && self.account[u] != self.account[s]
                        && (self.is_taught(s, u) || !self.knows(s, u))
                        && !self.rows(s).any(|i| self.not_same.binary_search(&(i, u)).is_ok())
                }));
            }
            if near.is_empty() {
                continue;
            }
            // The likeliest first: the nearest, then the largest.
            near.sort_by_key(|&u| (self.apart(s, u), Reverse(self.all[u].printed.cents().unsigned_abs()), u));
            near.truncate(OFFERED);
            if let Some(t) = paired[s] {
                near.push(t);
                found[t] = Some(Found::Open(lists.len() + 1));
            }
            near.sort_unstable();
            for row in self.rows(s) {
                found[row] = Some(Found::Open(lists.len()));
            }
            lists.push(near);
            if paired[s].is_some() {
                lists.push(vec![s]);
            }
        }
    }

    fn units(&self, taken: &[Option<Found>]) -> Units {
        let n = self.all.len();
        let mut alone = vec![false; n];
        for &(i, _) in &self.not_same {
            alone[self.head[i]] = true;
        }
        for i in self.said.paid_from.iter().filter_map(|p| self.at(p.about.as_ref().err()?)) {
            alone[i] = true;
        }
        let free = (0..n).filter(|&i| taken[i].is_none() && usable(self.all[i]) && self.head[i] == i);
        let mut likes: Vec<(Like, usize)> = free
            .map(|i| {
                let c = self.all[i];
                let like = Like {
                    speaks: c.speaks.map_or(0, |r| r as u8 + 1),
                    amount: if c.speaks.is_some() { self.amount(i) } else { Some(c.printed.cents()) },
                    day: self.day[i],
                    account: self.account[i],
                    kind: c.kind as u8,
                    through: self.through[i],
                    named: if c.speaks.is_some() { 0 } else { self.named[i] },
                    only: if alone[i] { i } else { NONE },
                    carrier: c.carrier.filter(|_| c.speaks.is_none()),
                };
                (like, i)
            })
            .collect();
        likes.sort_unstable();
        let mut units = Units { all: Vec::new(), silent: 0, members: Vec::with_capacity(likes.len()), of: vec![NONE; n] };
        for (like, i) in likes {
            if units.all.last().is_none_or(|u| u.like != like) {
                let from = units.members.len();
                units.all.push(Unit { like, from, to: from });
                units.silent += usize::from(like.speaks == 0);
            }
            units.of[i] = units.all.len() - 1;
            units.members.push(i);
            units.all[units.of[i]].to += 1;
        }
        units
    }

    /// Silent units that fit a speaker by amount, account, days and his "not the same".
    fn candidates<'u>(&'u self, units: &'u Units, s: usize) -> impl Iterator<Item = usize> + 'u {
        let (speaker, day) = (self.all[s], self.day[s]);
        let wanted = speaker.speaks.filter(|_| day != NO_DAY).zip(self.amount(s));
        wanted.into_iter().flat_map(move |(relation, amount)| {
            let silent_units = &units.all[..units.silent];
            let from = silent_units.partition_point(|u| (u.like.amount, u.like.day) < (Some(amount), day - CONSIDERED));
            let near = (from..units.silent).take_while(move |&u| {
                let like = &units.all[u].like;
                like.amount == Some(amount) && like.day <= day + CONSIDERED
            });
            near.filter(move |&u| {
                let t = units.first(u);
                silent(relation, self.all[t])
                    && self.account[s] != self.account[t]
                    && !self.rows(s).any(|i| self.not_same.binary_search(&(i, t)).is_ok())
            })
        })
    }

    /// Whether a paper or his word names the speaker's account for this pair. A payment behind
    /// an app whose carrier is known at an account names no row of that account under another,
    /// unless that row fits its day as well as the rows with proof: `reach`, the farthest of them.
    fn named(&self, s: usize, t: usize, reach: Option<i64>) -> bool {
        if self.all[s].speaks == Some(Relation::Behind) {
            let source = self.source(s).is_some_and(|x| !x.known.is_empty());
            let rival = self.apart(s, t).zip(reach).is_some_and(|(d, r)| d <= r);
            return source && (self.is_taught(s, t) || !self.knows(s, t) || rival);
        }
        self.sets[self.named[t]].contains(&self.account[s])
    }

    /// An equal amount on a near day proves a payment behind an app only where the bank's text is
    /// one he has said the app's payments have.
    fn evidence(&self, s: usize, t: usize) -> bool {
        let tied = self.all[s].speaks != Some(Relation::Behind) || self.is_taught(s, t);
        tied && self.apart(s, t).is_some_and(|d| d <= PROVEN) && self.named(s, t, None)
    }

    /// The speakers whose source he has to be asked for, by position. `found`: every candidate.
    fn unknown(&self, units: &Units, found: &[(usize, usize)]) -> Vec<bool> {
        let behind = |s: usize| self.all[s].speaks == Some(Relation::Behind);
        // For each app and word, the accounts where some row with it has a candidate.
        let mut seen: Vec<(usize, usize, usize)> = found
            .iter()
            .map(|&(u, t)| (units.first(u), units.first(t)))
            .filter(|&(s, _)| behind(s))
            .map(|(s, t)| (self.account[s], self.through[s], self.account[t]))
            .collect();
        seen.sort_unstable();
        seen.dedup();
        let mut unknown = vec![false; self.all.len()];
        for u in units.silent..units.all.len() {
            let s = units.first(u);
            let key = (self.account[s], self.through[s]);
            let asked = behind(s)
                && self.source(s).is_none_or(|x| {
                    // After "none of these": again when another account has such a row.
                    let from = seen.partition_point(|e| (e.0, e.1) < key);
                    let mut with_word = seen[from..].iter().take_while(|e| (e.0, e.1) == key);
                    x.known.is_empty() && with_word.any(|e| !x.not.contains(&e.2))
                });
            for &i in units.members(u) {
                unknown[i] = asked;
            }
        }
        unknown
    }

    /// Step 2: the candidates between units, speaker first. One without evidence goes if both its
    /// sides have better, or if one has and nothing names this account for it. Returns those that
    /// stay, and those dropped for both sides having better although the account is named; and
    /// which speakers he has to be asked about.
    fn edges(&self, units: &Units) -> (Edges, Edges, Vec<bool>) {
        let mut all = Edges::new();
        for u in units.silent..units.all.len() {
            all.extend(self.candidates(units, units.first(u)).map(|t| (u, t)));
        }
        let unknown = self.unknown(units, &all);
        all.retain(|&(u, t)| {
            let s = units.first(u);
            !unknown[s] && self.source(s).is_none_or(|x| x.allows(self.account[units.first(t)]))
        });
        let proven: Vec<bool> = all.iter().map(|&(s, t)| self.evidence(units.first(s), units.first(t))).collect();
        let mut has = vec![false; units.all.len()];
        let mut reach: Vec<Option<i64>> = vec![None; units.all.len()];
        for (&(s, t), _) in all.iter().zip(&proven).filter(|e| *e.1) {
            (has[s], has[t]) = (true, true);
            reach[s] = reach[s].max(self.apart(units.first(s), units.first(t)));
        }
        let (mut stay, mut dropped) = (Vec::new(), Vec::new());
        for (&(s, t), &proof) in all.iter().zip(&proven) {
            let (a, b) = (has[s], has[t]);
            let named = || self.named(units.first(s), units.first(t), reach[s]);
            if proof || !(a || b) || (!(a && b) && named()) {
                stay.push((s, t));
            } else if a && b && named() {
                dropped.push((s, t));
            }
        }
        (stay, dropped, unknown)
    }

    /// Money back on a card may be his payment or a refund. It is taken for the payment the bank
    /// row shows only where the card has no row that says it is that payment, and its papers leave
    /// no room for one, 15 days either side.
    fn may_be_the_payment(&self, card: AccountDays<'_>, s: usize, bank: i64) -> bool {
        let (account, amount) = (self.account[s], self.all[s].printed.cents());
        let from = self.paid.partition_point(|&p| p < (account, amount, bank - CONSIDERED));
        let another = self.paid.get(from).is_some_and(|&p| p <= (account, amount, bank + CONSIDERED));
        !another && card.around(bank - (CONSIDERED - PROVEN)) && covered(card, bank)
    }

    /// Step 3 for one cluster: its speakers and its silent charges, each by day and position.
    /// Whether the pairs in order of day can stand.
    fn settles(&self, left: &[usize], right: &[usize], units: &Units, edges: &[(usize, usize)], days: &[AccountDays<'_>]) -> bool {
        let one = |side: &[usize]| side.iter().all(|&i| self.account[i] == self.account[side[0]]);
        let relation = self.all[left[0]].speaks;
        let holds = |(&s, &t): (&usize, &usize)| {
            let close = self.apart(s, t).is_some_and(|d| d <= PROVEN) && edges.binary_search(&(units.of[s], units.of[t])).is_ok();
            let shown = relation != Some(Relation::Behind) || covered(days[self.account[t]], self.day[s]);
            let paid = self.all[s].kind != Kind::PaymentOrCredit || self.may_be_the_payment(days[self.account[s]], s, self.day[t]);
            close && shown && paid
        };
        left.len() == right.len()
            && one(left)
            && one(right)
            && left.iter().all(|&s| self.all[s].speaks == relation)
            && left.iter().zip(right).all(holds)
    }

    /// Steps 3 and 4: the units joined by candidates form clusters; each is paired in order of
    /// day, or all of it held. A dropped candidate comes back if only one of its sides ends up
    /// paired, since the other may still be what the paired one truly goes with. Writes into
    /// `found` and returns the lists the held charges are shown.
    fn clusters(
        &self,
        found: &mut Vec<Option<Found>>,
        units: &Units,
        (mut edges, mut dropped): (Edges, Edges),
        days: &[AccountDays<'_>],
    ) -> Vec<Vec<usize>> {
        fn root(parent: &mut [usize], mut u: usize) -> usize {
            while parent[u] != u {
                parent[u] = parent[parent[u]];
                u = parent[u];
            }
            u
        }
        let count = units.all.len();
        loop {
            edges.sort_unstable();
            let mut parent: Vec<usize> = (0..count).collect();
            let mut joined = vec![false; count];
            for &(s, t) in &edges {
                let (a, b) = (root(&mut parent, s), root(&mut parent, t));
                parent[a] = b;
                (joined[s], joined[t]) = (true, true);
            }
            // A cluster with a candidate without evidence is not settled.
            let mut unproven = vec![false; count];
            for &(s, t) in &edges {
                if !self.evidence(units.first(s), units.first(t)) {
                    unproven[root(&mut parent, s)] = true;
                }
            }
            // Cluster, whether silent, day, position.
            let mut rows = Vec::new();
            for u in (0..count).filter(|&u| joined[u]) {
                let cluster = root(&mut parent, u);
                rows.extend(units.members(u).iter().map(|&i| (cluster, self.all[i].speaks.is_none(), self.day[i], i)));
            }
            rows.sort_unstable();
            let mut now = found.clone();
            let mut lists = Vec::new();
            let mut paired = vec![false; count];
            for cluster in rows.chunk_by(|a, b| a.0 == b.0) {
                let mut left: Vec<usize> = cluster.iter().map(|r| r.3).collect();
                let right = left.split_off(cluster.partition_point(|r| !r.1));
                if !unproven[cluster[0].0] && self.settles(&left, &right, units, &edges, days) {
                    for (&s, &t) in left.iter().zip(&right) {
                        self.pair(&mut now, s, t);
                        (paired[units.of[s]], paired[units.of[t]]) = (true, true);
                    }
                    continue;
                }
                for (side, other) in [(&left, &right), (&right, &left)] {
                    let mut others = other.clone();
                    others.sort_unstable();
                    for &i in side {
                        for row in self.rows(i) {
                            now[row] = Some(Found::Open(lists.len()));
                        }
                    }
                    lists.push(others);
                }
            }
            let (back, still): (Edges, Edges) = dropped.into_iter().partition(|&(s, t)| paired[s] != paired[t]);
            if back.is_empty() {
                *found = now;
                return lists;
            }
            edges.extend(back);
            dropped = still;
        }
    }

    /// A side without a partner.
    fn alone(&self, i: usize, unknown: &[bool], days: &[AccountDays<'_>]) -> Option<Link> {
        let (c, day) = (self.all[i], self.day[i]);
        if !usable(c) {
            return None;
        }
        let ids = |of: &[usize]| of.iter().map(|&a| self.accounts[a].clone()).collect::<Vec<_>>();
        Some(match c.speaks {
            Some(Relation::Behind) => {
                if unknown[self.head[i]] {
                    return Some(Link::NoSource);
                }
                let known = &self.source(self.head[i])?.known;
                if known.is_empty() || !known.iter().all(|&a| days[a].around(day)) {
                    return None;
                }
                Link::Alone(Alone::NotShown(ids(known)))
            }
            Some(Relation::Load) => Link::Alone(Alone::Moved),
            Some(Relation::Card) => (c.kind == Kind::Payment).then_some(Link::Alone(Alone::Moved))?,
            None => {
                let paid = matches!(c.kind, Kind::Paid | Kind::Received | Kind::Purchase | Kind::BalanceTransfer);
                let timeline = c.merchant.and_then(|m| self.said.routes.get(&m));
                let route = timeline.and_then(|t| t.iter().filter(|r| r.0.number() <= day).max_by_key(|r| r.0.number())).map(|r| &r.1);
                let mut to = route.filter(|to| paid && c.through.is_none() && !to.is_empty())?.clone();
                to.sort();
                let of = |a: &AccountId| days[number(&self.accounts, a)];
                Link::Alone(if to.iter().all(|a| of(a).around(day)) {
                    Alone::NotShown(to)
                } else if to.iter().all(|a| of(a).no_paper(day)) {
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
    let mut table = Table::new(charges, said);
    let days: Vec<AccountDays<'_>> = table.accounts.iter().map(|a| cover.of(a)).collect();
    let mut found = vec![None; table.all.len()];
    table.his_pairs(&mut found);
    table.learn(&found);
    let units = table.units(&found);
    let (edges, dropped, unknown) = table.edges(&units);
    let mut lists = table.clusters(&mut found, &units, (edges, dropped), &days);
    table.part_left_open(&mut found, &mut lists, &unknown);
    let id = |i: usize| table.all[i].id.clone();
    let lists: Vec<Arc<[TransactionId]>> = lists.iter().map(|l| l.iter().map(|&i| id(i)).collect()).collect();
    let mut out = HashMap::with_capacity(table.all.len());
    for (i, found) in found.into_iter().enumerate() {
        let link = match found {
            Some(Found::Pair { with, relation, speaker }) => Some(Link::Pair { with: id(with), relation, speaker }),
            Some(Found::Open(list)) => Some(Link::Open(lists[list].clone())),
            None => table.alone(i, &unknown, &days),
        };
        if let Some(link) = link {
            out.insert(id(i), link);
        }
    }
    out
}
