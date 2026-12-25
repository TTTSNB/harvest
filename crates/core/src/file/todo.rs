//! What he is asked first (W2 section 10): the list of work of one year, made from the ledger.
use super::{
    history::{Suggestion, Way},
    ledger::{Ledger, Place, Why},
    merchant,
};
use crate::{
    model::{ids::*, Row},
    money::Money,
};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

/// The payments an app lists with one word, whose account is not known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub account: AccountId,
    pub through: Option<String>,
    pub charges: Vec<TransactionId>,
}

/// Who carries an app's payments at a bank is not known: one question, about the likeliest pair.
/// His answer is "same money" or "not the same" about the two; after the second, the next pair.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppText {
    /// The app's row and the bank's, of one amount.
    pub example: [TransactionId; 2],
    /// Every pair that could be asked, the likeliest first: "none of these" is "not the same" of each.
    pub pairs: Vec<[TransactionId; 2]>,
    /// The held charges it stands for, none of them in an earlier question. "Yes" frees at most
    /// these: a payment near the end of the papers waits for the next one.
    pub frees: Vec<TransactionId>,
}

/// The payments of one merchant on one account that may have paid another account.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Route {
    pub account: AccountId,
    pub charges: Vec<TransactionId>,
    /// The accounts the open candidates lead to.
    pub to: Vec<AccountId>,
}

/// One merchant in one year, charges of an unanswered card apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    /// Each with the money of it that is not sorted.
    pub charges: Vec<(TransactionId, Money)>,
    /// The second card, where it has no answer.
    pub card: Option<String>,
    pub suggestion: Suggestion,
}

impl Group {
    /// The order of section 10: the money, divided by the ways he has filed this merchant.
    fn weight(&self) -> u64 {
        let money = self.charges.iter().fold(0u64, |sum, c| sum.saturating_add(c.1.cents().unsigned_abs()));
        let ways = match &self.suggestion {
            Suggestion::NoSuggestion(ways) => ways.len().max(1),
            _ => 1,
        };
        money / ways as u64
    }
}

/// The questions of a year that can hold a row of another year's list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Asking {
    pub sources: Vec<Source>,
    pub apps: Vec<AppText>,
    pub routes: Vec<Route>,
}

/// In the order in which he is asked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Todo {
    /// Accounts, and second cards on them, without an answer.
    pub whose: Vec<(AccountId, Option<String>)>,
    pub own_return: bool,
    pub sources: Vec<Source>,
    /// The most first.
    pub apps: Vec<AppText>,
    pub routes: Vec<Route>,
    /// Those with a `Usual` suggestion: one list with one button.
    pub suggested: Vec<Group>,
    pub groups: Vec<Group>,
    /// Held charges that no question above frees.
    pub held: Vec<TransactionId>,
    pub checks: Vec<TransactionId>,
}

fn is_check(r: &Row) -> bool {
    r.texts.iter().any(|t| merchant::key(t).is_some_and(|k| merchant::is_check(&k)))
}

/// The money of a charge that stands in one of these places.
fn money_in(places: &[(Place, Money, super::ledger::Step)], wanted: impl Fn(&Place) -> bool) -> Option<Money> {
    let mut found = places.iter().filter(|p| wanted(&p.0)).map(|p| p.1.cents()).peekable();
    found.peek()?;
    Some(Money::from_cents(found.fold(0i64, i64::saturating_add)))
}

/// The pairs he has said are not one payment, each both ways round.
type Refused<'a> = BTreeSet<(&'a TransactionId, &'a TransactionId)>;

/// Charges with the amount of each that is not filed.
type Open = Vec<(TransactionId, Money)>;

impl Ledger {
    fn whose(&self, y: i32) -> Vec<(AccountId, Option<String>)> {
        let mut out = BTreeSet::new();
        for r in self.input.rows.values().filter(|r| r.date.year == y) {
            if self.input.answers.owner(&r.account, None, r.date).is_none() {
                out.insert((r.account.clone(), None));
            }
            if let Some(card) = self.unanswered_card(r) {
                out.insert((r.account.clone(), Some(card)));
            }
        }
        out.into_iter().collect()
    }

    fn unanswered_card(&self, r: &Row) -> Option<String> {
        let card = r.card.as_deref()?;
        let own = self.input.own_endings.iter().any(|(a, e)| *a == r.account && e == card);
        let unanswered = !own && self.input.answers.owner(&r.account, Some(card), r.date).is_none();
        unanswered.then(|| card.to_owned())
    }

    /// Payments newest first, those of one day by id: the ids are random, and a list in the order of the
    /// ids would stand differently from one run to the next.
    fn newest_first(&self, charges: &mut [TransactionId]) {
        charges.sort_by_key(|t| (Reverse(self.input.rows.get(t).map(|r| r.date)), t.clone()));
    }

    fn sources(&self, y: i32, covered: &mut BTreeSet<TransactionId>) -> Vec<Source> {
        let mut found: BTreeMap<(AccountId, Option<String>), Vec<TransactionId>> = BTreeMap::new();
        for (t, stand) in self.stands.iter().filter(|s| s.1.year == y) {
            let asked = stand.pieces.iter().any(|p| p.0 == Place::Held(Why::WhichSource));
            if let Some(r) = self.input.rows.get(t).filter(|_| asked) {
                found.entry((r.account.clone(), r.through.clone())).or_default().push(t.clone());
                covered.insert(t.clone());
            }
        }
        let mut out: Vec<Source> = found
            .into_iter()
            .map(|((account, through), mut charges)| {
                self.newest_first(&mut charges);
                Source { account, through, charges }
            })
            .collect();
        out.sort_by_key(|s| (Reverse(s.charges.len()), Reverse(s.charges.first().and_then(|t| self.input.rows.get(t)).map(|r| r.date))));
        out
    }

    fn behind_row(&self, t: &TransactionId) -> Option<&Row> {
        let row = self.input.rows.get(t).map(|r| &**r);
        row.filter(|r| r.through.is_some() || r.layout == "pay-list")
    }

    /// Who the bank's text of this charge says carried the money, chosen as the links choose it.
    pub fn carrier_words(&self, t: &TransactionId) -> Option<String> {
        let read = |text: &String| {
            let carrier = merchant::carrier(text)?;
            Some((merchant::key(text).as_ref() != Some(&carrier), carrier))
        };
        let found: Vec<_> = self.input.rows.get(t)?.texts.iter().filter_map(read).collect();
        let (_, carrier) = found.iter().find(|f| f.0).or_else(|| found.first())?;
        Some(carrier.as_str().to_owned())
    }

    fn asks_which(&self, t: &TransactionId) -> bool {
        self.stands.get(t).is_some_and(|s| s.pieces.iter().any(|p| p.0 == Place::Held(Why::WhichPayment)))
    }

    /// Whether an app payment of this year may be what the bank row shows; not one he has refused.
    fn has_app_row_of(&self, bank: &TransactionId, year: i32, refused: &Refused) -> bool {
        let open = self.stands.get(bank).and_then(|s| s.open.as_deref());
        let may = |t: &TransactionId| !refused.contains(&(t, bank)) && self.behind_row(t).is_some_and(|r| r.date.year == year);
        open.is_some_and(|l| l.iter().any(may))
    }

    /// One question for each app, bank account and carrier that he has not told.
    fn apps(&self, y: i32, covered: &mut BTreeSet<TransactionId>) -> Vec<AppText> {
        let key = |app: &TransactionId, bank: &TransactionId| -> Option<(AccountId, AccountId, u32)> {
            let (app, other) = (self.behind_row(app)?, self.input.rows.get(bank)?);
            Some((app.account.clone(), other.account.clone(), *self.carriers.get(bank)?))
        };
        let same = self.input.answers.same.iter();
        let told: BTreeSet<_> = same.flat_map(|[a, b]| [key(a, b), key(b, a)]).flatten().collect();
        let not_same = self.input.answers.not_same.iter();
        let refused: Refused = not_same.flat_map(|[a, b]| [(a, b), (b, a)]).collect();
        // For each: the pairs that could be asked, the likeliest first, and what an answer frees.
        type Asked = (BTreeSet<(bool, i64, TransactionId, TransactionId)>, BTreeSet<TransactionId>);
        let mut found: BTreeMap<(AccountId, AccountId, u32), Asked> = BTreeMap::new();
        for (t, stand) in self.stands.iter().filter(|s| s.1.year == y && s.1.speaks) {
            let asked = stand.pieces.iter().any(|p| p.0 == Place::Held(Why::WhichPayment));
            let Some((r, others)) = self.behind_row(t).zip(stand.open.as_ref()).filter(|_| asked) else { continue };
            for o in others.iter() {
                // A cluster shows its whole other side, also a row he has said is not this one.
                let Some(k) = key(t, o).filter(|k| !refused.contains(&(t, o)) && !told.contains(k)) else { continue };
                let Some(other) = self.input.rows.get(o) else { continue };
                let apart = (r.date.number() - other.date.number()).abs();
                let entry = found.entry(k).or_default();
                entry.0.insert((other.amount != r.amount, apart, t.clone(), o.clone()));
                entry.1.insert(t.clone());
                // Held for another reason, it has a question of its own; with an app row of its own
                // year, it is asked there.
                if self.asks_which(o) && (other.date.year == y || !self.has_app_row_of(o, other.date.year, &refused)) {
                    entry.1.insert(o.clone());
                }
            }
        }
        let mut found: Vec<Asked> = found.into_values().collect();
        found.sort_by(|a, b| b.1.len().cmp(&a.1.len()).then_with(|| a.0.first().cmp(&b.0.first())));
        let mut out = Vec::new();
        for (pairs, frees) in found {
            let mut frees: Vec<TransactionId> = frees.into_iter().filter(|t| !covered.contains(t)).collect();
            self.newest_first(&mut frees);
            // Where only unequal amounts are left, each payment is asked singly.
            let equal = pairs.iter().next().is_some_and(|p| !p.0);
            let mut pairs: Vec<[TransactionId; 2]> = pairs.into_iter().map(|p| [p.2, p.3]).collect();
            let Some(example) = pairs.first().cloned().filter(|_| equal && !frees.is_empty()) else { continue };
            // The likeliest pair is the example; the list he reads stands newest first.
            pairs.sort_by_key(|[a, b]| (Reverse(self.input.rows.get(a).map(|r| r.date)), a.clone(), b.clone()));
            covered.extend(frees.iter().cloned());
            out.push(AppText { example, pairs, frees });
        }
        out
    }

    /// A route is what a silent merchant pays, so the question is asked of the silent side.
    fn routes(&self, y: i32, covered: &mut BTreeSet<TransactionId>) -> Vec<Route> {
        let mut found: BTreeMap<(AccountId, u32), (Vec<TransactionId>, BTreeSet<AccountId>)> = BTreeMap::new();
        for (t, stand) in self.stands.iter().filter(|s| s.1.year == y && !s.1.speaks) {
            let Some(others) = &stand.open else { continue };
            // What a bank row is for an app payment is asked with the app's row, not as a route.
            if covered.contains(t) || others.iter().all(|o| self.behind_row(o).is_some()) {
                continue;
            }
            let Some((r, &m)) = self.input.rows.get(t).zip(self.merchants.get(t)) else { continue };
            let entry = found.entry((r.account.clone(), m)).or_default();
            entry.0.push(t.clone());
            entry.1.extend(others.iter().filter_map(|o| self.input.rows.get(o)).map(|o| o.account.clone()));
            covered.insert(t.clone());
            covered.extend(others.iter().cloned());
        }
        let mut out: Vec<Route> = found
            .into_iter()
            .map(|((account, _), (mut charges, to))| {
                self.newest_first(&mut charges);
                Route { account, charges, to: to.into_iter().collect() }
            })
            .collect();
        out.sort_by_key(|r| (Reverse(r.charges.len()), Reverse(r.charges.first().and_then(|t| self.input.rows.get(t)).map(|r| r.date))));
        out
    }

    /// One group of the charges of a merchant: its suggestion is `Usual` only if it is for all.
    fn group(&self, card: Option<String>, charges: Open) -> Group {
        let mut all = charges.iter().map(|c| self.suggestion(&c.0));
        let first = all.next().unwrap_or(Suggestion::New);
        let alike = !matches!(first, Suggestion::Usual { .. }) || all.all(|s| s == first);
        let suggestion = if alike { first } else { Suggestion::NoSuggestion(Vec::<(Way, u32)>::new()) };
        Group { charges, card, suggestion }
    }

    /// The questions of a year, and the charges they stand for.
    fn questions_of(&self, y: i32) -> (Asking, BTreeSet<TransactionId>) {
        let mut covered = BTreeSet::new();
        let sources = self.sources(y, &mut covered);
        let apps = self.apps(y, &mut covered);
        let routes = self.routes(y, &mut covered);
        (Asking { sources, apps, routes }, covered)
    }

    /// Of the list of work of a year, what another year's list needs: no groups, no suggestions.
    pub fn asking(&self, y: i32) -> Asking {
        self.questions_of(y).0
    }

    /// The list of work of a year, in the order of section 10.
    pub fn todo(&self, y: i32) -> Todo {
        let whose = self.whose(y);
        let has_rows = self.input.rows.values().any(|r| r.date.year == y);
        let own_return = has_rows && self.input.answers.own_tax_return.is_none();
        let (Asking { sources, apps, routes }, covered) = self.questions_of(y);
        let mut merchants: BTreeMap<(u32, Option<String>), Open> = BTreeMap::new();
        let (mut held, mut checks) = (Vec::new(), Vec::new());
        for (t, stand) in self.stands.iter().filter(|s| s.1.year == y) {
            let Some(r) = self.input.rows.get(t) else { continue };
            if stand.pieces.iter().any(|p| matches!(p.0, Place::Held(_))) {
                if !covered.contains(t) {
                    held.push(t.clone());
                }
                continue;
            }
            let Some(money) = money_in(&stand.pieces, |p| matches!(p, Place::NotFiled | Place::Waiting(_))) else {
                continue;
            };
            match self.merchants.get(t) {
                Some(&m) => merchants.entry((m, self.unanswered_card(r))).or_default().push((t.clone(), money)),
                None if is_check(r) => checks.push(t.clone()),
                None => held.push(t.clone()),
            }
        }
        // The charges of a shop stand newest first, those of one day by amount, and last by id: the
        // ids are random and the map is in their order, so without this the order would change from one
        // run to the next.
        let day = |t: &TransactionId| self.input.rows.get(t).map(|r| r.date);
        for charges in merchants.values_mut() {
            charges.sort_by_key(|(t, money)| (Reverse(day(t)), money.cents(), t.clone()));
        }
        let mut groups: Vec<Group> = merchants.into_iter().map(|((_, card), charges)| self.group(card, charges)).collect();
        // Of two shops of one weight the one with the newer payment comes first, then by its name:
        // merchant numbers and ids are no order.
        let first = |g: &Group| g.charges.first().map(|c| c.0.clone());
        let name = |g: &Group| first(g).and_then(|t| self.input.rows.get(&t).and_then(|r| r.texts.first().cloned()));
        groups.sort_by_key(|g| (Reverse(g.weight()), Reverse(first(g).as_ref().and_then(day)), name(g), first(g)));
        let (suggested, groups) = groups.into_iter().partition(|g| matches!(g.suggestion, Suggestion::Usual { .. }));
        Todo { whose, own_return, sources, apps, routes, suggested, groups, held, checks }
    }
}
