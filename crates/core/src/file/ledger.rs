//! Where every charge stands (W2 sections 6, 7 and 9). The ledger is worked out in full from plain
//! rows and his answers, never stored, and depends on nothing else: [`Books`] keeps the rows up to
//! date and makes the ledger again after each change.
use super::{
    days::{cover, Cover, Missing, PaperDays},
    history::{self, Filed, Past, Record, Seen, Suggestion},
    links::{self, Alone, Charge, Link, Relation},
    merchant::{self, Key},
    past::{self, Labels},
};
use crate::{
    export::{open, ExportRows, Figure, Of, PastExport, PlaceKind, Piece as ExportPiece, QuietGap, YearAccount, YearPaper},
    model::{
        history_change, history_stop, ids::*, vocab, Always, AlwaysRule, AlwaysUse, Answers, BuildError, Built, CategoryKind, Context,
        Facts, Filing, Held, Model, OnCharge, Owned, QueryError, Row, State, Use, UsedFor, Whose, WriteError,
    },
    money::Money,
    read::{book::Book, Date, Kind},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt,
    sync::Arc,
};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Place {
    Business(CategoryId),
    Personal,
    SetAside,
    Moved,
    Twin,
    OtherBooks,
    NotFinal,
    Waiting(AccountId),
    Held(Why),
    NotFiled,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Why {
    Model(Held),
    WhichPayment,
    WhichSource,
    FiledTwice,
    FiledButMoved,
    PayOrMoved,
    NotMine,
    /// The first of several accounts.
    NotShown(AccountId),
}

/// Whether HARVEST may begin to file from history: not before P3 is signed (Part E).
pub const LEARNED_MAY_START: bool = false;

/// What a place rests on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    Paper,
    Pair(TransactionId),
    Route(AnswerId),
    Filed(AnswerId),
    Account(AnswerId),
    Always(AnswerId),
    Learned(AnswerId, u32),
    Nothing,
}

/// What is to be said beside a place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Note {
    /// Two rules of one shop from one day that differ: neither files.
    RulesDiffer(AnswerId, AnswerId),
    /// The rule that would file it, but the amount is above what it covers.
    AboveLimit(AnswerId),
    /// He files this shop for the business, but the card is only personal.
    CardIsPersonal(CategoryId),
    /// His rule for the bank text filed this until the paper of the app came.
    RuleOnTwin(AnswerId),
    /// The account that was paid is another company's or person's.
    OtherParty,
    /// Only an equal amount on this account of another says so.
    PerhapsOtherParty(AccountId),
}

/// Everything the ledger is made of.
#[derive(Clone, Default)]
pub struct Input {
    /// Every charge that has a source.
    pub rows: BTreeMap<TransactionId, Arc<Row>>,
    /// The charges that rules and joins point to and no row shows.
    pub gone: Vec<OnCharge>,
    pub answers: Answers,
    /// Endings of accounts and of cards on charges.
    pub endings: Vec<(String, AccountId)>,
    /// The endings statements print as the account's own.
    pub own_endings: Vec<(AccountId, String)>,
    pub papers: Vec<PaperDays>,
    /// The files that wait to be read or were refused.
    pub documents: Vec<DocumentId>,
    /// Answers about a charge that is now part of another charge.
    pub stale: Vec<(AnswerId, TransactionId)>,
    /// The accounts with an open "same account?" question: nothing files itself on them.
    pub asked: Vec<AccountId>,
    /// The merchant key of each text read so far, kept between changes. A text that is not here
    /// is read when the ledger is made.
    pub keys: Arc<HashMap<String, Option<Key>>>,
    /// The carrier of each text read so far, kept as the keys are.
    pub carriers: Arc<HashMap<String, Option<Key>>>,
    /// The past workbooks read so far, by document. Which of them count, and for which year, is his
    /// word (`answers.past_books`). They teach labels only: no place, total or `fits` reads them.
    pub books: BTreeMap<DocumentId, Arc<Book>>,
    /// For tests: step 10 files although [`LEARNED_MAY_START`] is false.
    #[doc(hidden)]
    pub learned_may_file: bool,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub struct Year {
    /// How many pieces stand in each place, and their sum.
    pub places: BTreeMap<Place, (u32, Money)>,
    /// Of `Moved`: what went from the business to him.
    pub you_and_business: Money,
    pub on_the_way: Money,
    /// Percent of the amounts that are sorted.
    pub share: Option<u8>,
}
impl fmt::Debug for Year {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Year({} places)", self.places.len())
    }
}

/// Money out and money in, kept apart; neither has a sign.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct OutIn {
    pub count: u32,
    pub out: Money,
    pub into: Money,
}

impl OutIn {
    fn piece(&mut self, amount: Money) -> Result<(), QueryError> {
        self.count = self.count.checked_add(1).ok_or(QueryError::Overflow)?;
        let side = if amount.cents() < 0 { &mut self.into } else { &mut self.out };
        add(side, amount.cents().saturating_abs())
    }
}

/// The headline figures of a year, made once for the screen and the export.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Totals {
    /// What is not filed, held or waiting.
    pub open: OutIn,
    /// The business places of categories that are only for his own overview.
    pub own_only: OutIn,
    /// Money received in the categories of income, what was paid back taken off.
    pub income: Money,
    /// Money paid in the categories of costs, refunds taken off.
    pub expenses: Money,
}

/// One figure of one year that a change alters, before and after.
#[derive(Clone, PartialEq, Eq)]
pub struct Changed {
    pub year: i32,
    pub what: What,
}
impl fmt::Debug for Changed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let what = match &self.what {
            What::Place(place, a, b) => return write!(f, "Changed({}, {place:?}, {} to {})", self.year, a.0, b.0),
            What::YouAndBusiness(..) => "you and business",
            What::OnTheWay(..) => "on the way",
            What::Complete(..) => "complete",
            What::Notes(_) => "notes",
        };
        write!(f, "Changed({}, {what})", self.year)
    }
}

#[derive(Clone, PartialEq, Eq)]
pub enum What {
    Place(Place, (u32, Money), (u32, Money)),
    YouAndBusiness(Money, Money),
    OnTheWay(Money, Money),
    Complete(Complete, Complete),
    /// The charges of which something else is to be said.
    Notes(Vec<TransactionId>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Complete {
    /// All papers are here.
    pub papers: bool,
    /// And everything is sorted.
    pub sorted: bool,
    pub open: Vec<Open>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Open {
    NotOver,
    Missing(Missing),
    Whose(AccountId),
    Document(DocumentId),
    Place(Place),
}

#[derive(Clone, PartialEq, Eq)]
pub(super) struct Stand {
    pub(super) year: i32,
    pub(super) pieces: Vec<(Place, Money, Step)>,
    notes: Vec<Note>,
    /// The other side of its open cluster.
    pub(super) open: Option<Arc<[TransactionId]>>,
    /// Its own paper says that money moved.
    pub(super) speaks: bool,
}

/// Where every charge stands.
pub struct Ledger {
    pub(super) input: Input,
    today: Date,
    cover: Cover,
    pub(super) stands: BTreeMap<TransactionId, Stand>,
    years: BTreeMap<i32, Year>,
    pub(super) merchants: HashMap<TransactionId, u32>,
    /// Who carried each charge, by its text.
    pub(super) carriers: HashMap<TransactionId, u32>,
    /// His own filings of each merchant.
    filed: HashMap<u32, Vec<Filed>>,
    /// Personal, then business.
    records: [Record; 2],
    /// The years of which an export is in force (`W3-export` 7.3).
    exported: BTreeSet<i32>,
    /// What his workbooks say of each shop. Made after every place is settled, so none depends on it.
    labels: Labels,
    /// What the join said of each row of the books in use, in the order `book_rows` gives them.
    #[cfg(feature = "check")]
    joined: Vec<past::Joined>,
}

// ---- merchants ----

fn root(parent: &mut [usize], mut n: usize) -> usize {
    while parent[n] != n {
        parent[n] = parent[parent[n]];
        n = parent[n];
    }
    n
}

fn union(parent: &mut [usize], a: usize, b: usize) {
    let (a, b) = (root(parent, a), root(parent, b));
    parent[a] = b;
}

fn first_word(k: &Key) -> &str {
    k.as_str().split(' ').next().unwrap_or_default()
}

/// The keys seen so far, each with its place in the union.
#[derive(Default)]
struct Keys {
    numbers: HashMap<Key, usize>,
    parent: Vec<usize>,
}

impl Keys {
    fn number(&mut self, k: &Key) -> usize {
        if let Some(&n) = self.numbers.get(k) {
            return n;
        }
        let n = self.parent.len();
        self.parent.push(n);
        self.numbers.insert(k.clone(), n);
        n
    }
}

/// The merchant of each charge: keys are one by the texts of a charge, or by a join.
fn merchants(input: &Input) -> HashMap<TransactionId, u32> {
    merchants_and_keys(input).0
}

/// [`merchants`], and the keys it had to read because `input.keys` lacked them. Between them, every
/// text of every charge has its key: the labels take them from here and read none again.
fn merchants_and_keys(input: &Input) -> (HashMap<TransactionId, u32>, HashMap<String, Option<Key>>) {
    let rows = input.rows.values().map(|r| (&r.id, &r.texts));
    let all = rows.chain(input.gone.iter().map(|g| (&g.id, &g.texts)));
    let mut read: HashMap<String, Option<Key>> = HashMap::new();
    let mut keys = Keys::default();
    let mut of_charge: HashMap<&TransactionId, usize> = HashMap::new();
    for (id, texts) in all {
        let mut key_of = |t: &String| match input.keys.get(t) {
            Some(known) => known.clone(),
            None => read.entry(t.clone()).or_insert_with(|| merchant::key(t)).clone(),
        };
        let found: Vec<Key> = texts.iter().filter_map(&mut key_of).collect();
        let Some(first) = found.first().filter(|_| !found.iter().any(merchant::is_check)) else { continue };
        let mine = keys.number(first);
        for other in found.iter().filter(|k| first_word(k) == first_word(first)) {
            let other = keys.number(other);
            union(&mut keys.parent, mine, other);
        }
        of_charge.insert(id, mine);
    }
    for [a, b] in &input.answers.joins {
        if let (Some(&a), Some(&b)) = (of_charge.get(a), of_charge.get(b)) {
            union(&mut keys.parent, a, b);
        }
    }
    let number = |n: usize, parent: &mut [usize]| u32::try_from(root(parent, n)).unwrap_or(u32::MAX);
    let of_merchant = of_charge.into_iter().map(|(id, n)| (id.clone(), number(n, &mut keys.parent))).collect();
    (of_merchant, read)
}

/// Who carried each charge: the app or processor its text begins with, else whom it names.
fn carriers(input: &Input) -> HashMap<TransactionId, u32> {
    let mut numbers: HashMap<Key, u32> = HashMap::new();
    let read = |t: &String| {
        let of = |cache: &HashMap<String, Option<Key>>, make: fn(&str) -> Option<Key>| {
            cache.get(t).cloned().unwrap_or_else(|| make(t))
        };
        let carrier = of(&input.carriers, merchant::carrier)?;
        let named = of(&input.keys, merchant::key).as_ref() != Some(&carrier);
        Some((named, carrier))
    };
    let mut out = HashMap::new();
    for r in input.rows.values() {
        let found: Vec<(bool, Key)> = r.texts.iter().filter_map(read).collect();
        // A text that names an app or a processor says more than one that does not.
        let Some((_, carrier)) = found.iter().find(|f| f.0).or_else(|| found.first()) else { continue };
        let next = u32::try_from(numbers.len()).unwrap_or(u32::MAX);
        out.insert(r.id.clone(), *numbers.entry(carrier.clone()).or_insert(next));
    }
    out
}

// ---- what a row is ----

/// The day of section 5.
fn day(r: &Row) -> Option<Date> {
    r.posted.or(r.made)
}

fn speaks(r: &Row) -> Option<Relation> {
    if r.kind == Kind::Transfer {
        Some(Relation::Load)
    } else if r.through.is_some() || r.layout == "pay-list" {
        Some(Relation::Behind)
    } else if r.kind == Kind::Payment || (r.kind == Kind::PaymentOrCredit && r.printed.cents() < 0) {
        Some(Relation::Card)
    } else {
        None
    }
}

/// Words that may be the ending of an account.
fn digits(texts: &[String]) -> Vec<String> {
    let words = texts.iter().flat_map(|t| t.split(|c: char| !c.is_ascii_alphanumeric()));
    let ending = |w: &&str| {
        let d = w.trim_start_matches(['X', 'x']);
        (4..=6).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit())
    };
    words.filter(ending).map(str::to_owned).collect()
}

/// The part of the amount that is a fee inside a transfer, and a piece of its own.
fn fee_inside(r: &Row) -> Option<Money> {
    let fee = r.fee?.cents().checked_abs()?;
    (r.kind == Kind::Transfer && fee > 0 && fee < r.amount.cents()).then_some(Money::from_cents(fee))
}

/// Whether he filed it, or a part of it, as a cost or as personal. A split that only parts the fee
/// from the money moved is not that.
fn cost_filed(r: &Row) -> bool {
    let cost = |u: &Use| matches!(u, Use::Business(_) | Use::Personal);
    match &r.filing {
        Some(Filing::Whole(u)) => cost(u),
        Some(Filing::Split(parts)) => {
            let rest = parts.iter().filter(|p| p.0 != Use::Transfer).fold(0i64, |sum, p| sum.saturating_add(p.1.cents()));
            parts.iter().any(|p| cost(&p.0)) && fee_inside(r).is_none_or(|fee| fee.cents() != rest)
        }
        _ => false,
    }
}

/// A piece of a charge.
struct Piece<'a> {
    amount: Money,
    filed: Option<&'a Use>,
    to: Option<&'a AccountId>,
    /// The fee inside a transfer: it is not filed until he files the charge in parts.
    fee: bool,
}

/// The parts of his split, each moved one with the account it went to.
fn parts<'a>(r: &'a Row, split: &'a [(Use, Money)]) -> Vec<Piece<'a>> {
    let mut went: Vec<&(Money, AccountId)> = r.to.iter().collect();
    let mut out = Vec::with_capacity(split.len());
    for (used, amount) in split {
        let at = went.iter().position(|t| *used == Use::Transfer && t.0 == *amount);
        let to = at.map(|at| &went.remove(at).1);
        out.push(Piece { amount: *amount, filed: Some(used), to, fee: false });
    }
    out
}

/// The shop a payment stands under: the payee he typed for a check, else the first text of its
/// newest line.
/// What a kind of paper is called where he has not named the account.
fn kind_word(layout: Option<&str>) -> &'static str {
    match layout {
        Some("two-date-card" | "one-date-card" | "card-year-report" | "card-list") => "Card",
        Some("bank-list") => "Bank account",
        Some("app-list" | "app-month" | "app-running") => "Payment app",
        _ => "Account",
    }
}

fn shop_of(r: &Row) -> String {
    let payee = r.payee.as_deref().filter(|p| !p.trim().is_empty());
    payee.or_else(|| r.texts.first().map(String::as_str)).or_else(|| r.description.first().map(String::as_str)).unwrap_or_default().to_owned()
}

/// The answer a place rests on, where it rests on one.
fn answer_of(step: &Step) -> Option<AnswerId> {
    match step {
        Step::Route(a) | Step::Filed(a) | Step::Account(a) | Step::Always(a) | Step::Learned(a, _) => Some(a.clone()),
        Step::Paper | Step::Pair(_) | Step::Nothing => None,
    }
}

/// The pieces of a charge: the parts of his split, or transfer and fee, or one.
fn pieces(r: &Row) -> Vec<Piece<'_>> {
    let filed = match &r.filing {
        Some(Filing::Split(split)) => return parts(r, split),
        Some(Filing::Whole(u)) => Some(u),
        _ => None,
    };
    let to = r.to.first().map(|t| &t.1);
    let piece = |amount| Piece { amount, filed, to, fee: false };
    match fee_inside(r).filter(|_| matches!(filed, None | Some(Use::Transfer))) {
        Some(fee) => {
            let rest = Money::from_cents(r.amount.cents().saturating_sub(fee.cents()));
            vec![piece(rest), Piece { amount: fee, filed: None, to: None, fee: true }]
        }
        None => vec![piece(r.amount)],
    }
}

/// Whose a charge is on its day.
struct Standing {
    other: bool,
    only_personal: bool,
    /// The account and the card have an answer.
    answered: bool,
    answer: Option<AnswerId>,
}

/// What a pair makes of a charge, before his filing.
enum Paired {
    No,
    Held(Why),
    Moved,
    Twin,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OfBooks {
    Business,
    Own,
}

fn used_for(whose: &Whose) -> Option<UsedFor> {
    match whose {
        Whose::Business(u) | Whose::Own(u) => Some(*u),
        Whose::Other(_) => None,
    }
}

fn only_personal(o: Option<&Owned>) -> bool {
    o.is_some_and(|o| used_for(&o.owner.whose) == Some(UsedFor::Personal))
}

fn second_card<'r>(input: &Input, r: &'r Row) -> Option<&'r str> {
    let card = r.card.as_deref()?;
    let own = input.own_endings.iter().any(|(a, e)| *a == r.account && e == card);
    (!own).then_some(card)
}

// ---- the ledger ----

/// What is suggested for a charge of a merchant he has filed so. The one place to ask: step 8 and
/// the list of work both do, and a percentage from elsewhere goes in front of it (D23). Only the
/// list of work gives `past`, what his workbooks say: step 8 never does, so that no place depends
/// on whether a workbook can be read today.
fn suggest(seen: &Seen, of_merchant: Option<&Vec<Filed>>, past: &[Past]) -> Suggestion {
    history::suggested(seen, of_merchant.map_or(&[][..], Vec::as_slice), past)
}

/// What is looked up while the places are worked out.
struct Index<'a> {
    input: &'a Input,
    merchants: HashMap<TransactionId, u32>,
    /// The keys of the texts that `input.keys` did not have.
    read_keys: HashMap<String, Option<Key>>,
    /// The category his workbooks said a charge is, where he asked to be asked again.
    again: HashMap<&'a TransactionId, &'a CategoryId>,
    carriers: HashMap<TransactionId, u32>,
    /// The second cards on each account.
    cards: HashMap<&'a AccountId, BTreeSet<&'a str>>,
    /// The rules of each merchant.
    rules: HashMap<u32, Vec<&'a AlwaysRule>>,
    /// The amounts of each merchant with their days.
    seen: HashMap<u32, Vec<(Date, i64)>>,
    /// Charges of a merchant on one card that he filed himself.
    on_card: HashMap<(u32, &'a AccountId, &'a str), u32>,
    filed: HashMap<u32, Vec<Filed>>,
    records: [Record; 2],
    /// The app rows that one bank or card row stands behind.
    behind: HashMap<TransactionId, Vec<&'a Row>>,
    links: HashMap<TransactionId, Link>,
    /// The merchants whose route names another company's account.
    other_party: BTreeSet<u32>,
    /// His rows that say money went to or came from another's account; the account, where only
    /// an equal amount on it says so.
    to_other: BTreeMap<TransactionId, Option<AccountId>>,
}

impl<'a> Index<'a> {
    fn new(input: &'a Input) -> Self {
        let (of_merchant, read_keys) = merchants_and_keys(input);
        let mut index = Index {
            input,
            merchants: of_merchant,
            read_keys,
            again: input.answers.ask_again.iter().filter_map(|a| Some((&a.charge, a.category.as_ref()?))).collect(),
            carriers: carriers(input),
            cards: HashMap::new(),
            rules: HashMap::new(),
            seen: HashMap::new(),
            on_card: HashMap::new(),
            filed: HashMap::new(),
            records: [Record::default(); 2],
            behind: HashMap::new(),
            links: HashMap::new(),
            other_party: BTreeSet::new(),
            to_other: BTreeMap::new(),
        };
        for r in input.rows.values() {
            let card = second_card(input, r);
            if let Some(card) = card {
                index.cards.entry(&r.account).or_default().insert(card);
            }
            let Some(&m) = index.merchants.get(&r.id) else { continue };
            index.seen.entry(m).or_default().push((r.date, r.amount.cents()));
            if let (Some(card), Some(_)) = (card, &r.filing) {
                *index.on_card.entry((m, &r.account, card)).or_default() += 1;
            }
            if r.filing.is_some() || r.sent_back {
                index.filed.entry(m).or_default().push(Filed {
                    day: r.date,
                    amount: r.amount,
                    card: card.map(str::to_owned),
                    filing: r.filing.clone().unwrap_or(Filing::Review),
                    offered: r.offered,
                });
            }
        }
        for of_merchant in index.filed.values() {
            index.records[0].add(of_merchant, false);
            index.records[1].add(of_merchant, true);
        }
        for rule in &input.answers.rules {
            if let Some(&m) = index.merchants.get(&rule.on) {
                index.rules.entry(m).or_default().push(rule);
            }
        }
        index
    }

    fn standing(&self, r: &Row) -> Standing {
        let answers = &self.input.answers;
        let account = answers.owner(&r.account, None, r.date);
        let mut answered = account.is_some();
        let mut effective = account;
        let mut personal = only_personal(account);
        if let Some(card) = second_card(self.input, r) {
            let word = answers.owner(&r.account, Some(card), r.date);
            answered &= word.is_some();
            effective = word.or(account);
            personal = only_personal(effective);
        } else if r.card.is_none() {
            // A charge that prints no card is treated like the most careful of the cards.
            for card in self.cards.get(&r.account).into_iter().flatten() {
                let word = answers.owner(&r.account, Some(card), r.date);
                answered &= word.is_some();
                personal &= only_personal(word);
            }
        }
        Standing {
            other: effective.is_some_and(|o| matches!(o.owner.whose, Whose::Other(_))),
            only_personal: personal,
            answered,
            answer: effective.map(|o| o.id.clone()),
        }
    }

    fn is_other(&self, a: &AccountId, d: Date) -> bool {
        self.input.answers.owner(a, None, d).is_some_and(|o| matches!(o.owner.whose, Whose::Other(_)))
    }

    fn books_of(&self, r: &Row) -> Option<OfBooks> {
        match self.input.answers.owner(&r.account, None, r.date)?.owner.whose {
            Whose::Business(_) => Some(OfBooks::Business),
            Whose::Own(_) => Some(OfBooks::Own),
            Whose::Other(_) => None,
        }
    }

    fn charge(&self, r: &Row) -> Charge {
        Charge {
            id: r.id.clone(),
            account: r.account.clone(),
            day: day(r),
            printed: r.printed,
            fee: r.fee,
            kind: r.kind,
            speaks: speaks(r),
            through: r.through.clone(),
            merchant: self.merchants.get(&r.id).copied(),
            carrier: self.carriers.get(&r.id).copied(),
            digits: digits(&r.texts),
            filed: r.filing.clone(),
            held: r.held.is_some(),
            reference: r.reference.clone(),
        }
    }

    /// Money between accounts, without the accounts of others. Returns the days covered.
    fn settle(&mut self, today: Date) -> Cover {
        let input = self.input;
        let merchants = &self.merchants;
        let mut said = input.answers.links(&input.endings, &|t| merchants.get(t).copied());
        let mut other_party = BTreeSet::new();
        for (&m, timeline) in &mut said.routes {
            for (from, to) in timeline {
                let before = to.len();
                to.retain(|a| !self.is_other(a, *from));
                if to.len() < before {
                    other_party.insert(m);
                }
            }
        }
        self.other_party = other_party;
        // An account that is only named is expected from its first to its last payment.
        let mut named: BTreeMap<AccountId, [Date; 2]> = BTreeMap::new();
        let mut name = |a: &AccountId, d: Date| {
            let span = named.entry(a.clone()).or_insert([d, d]);
            *span = [span[0].min(d), span[1].max(d)];
        };
        for r in input.rows.values() {
            r.to.iter().for_each(|t| name(&t.1, r.date));
            let timeline = self.merchants.get(&r.id).and_then(|m| said.routes.get(m));
            let route = timeline.and_then(|t| t.iter().filter(|e| e.0 <= r.date).max_by_key(|e| e.0));
            route.into_iter().flat_map(|e| &e.1).for_each(|a| name(a, r.date));
        }
        let named: Vec<(AccountId, [Date; 2])> = named.into_iter().collect();
        let covered = cover(&input.papers, &input.answers.no_paper, &named, today);
        let own = input.rows.values().filter(|r| !self.standing(r).other);
        let charges: Vec<Charge> = own.map(|r| self.charge(r)).collect();
        self.links = links::settle(&charges, &said, &covered);
        self.to_other = self.other_speakers(charges, &said, &covered);
        for t in self.to_other.keys() {
            self.links.remove(t);
        }
        for r in input.rows.values() {
            if let Some(Link::Pair { with, relation: Relation::Behind, speaker: true }) = self.links.get(&r.id) {
                self.behind.entry(with.clone()).or_default().push(r);
            }
        }
        covered
    }

    /// His rows that speak of money to or from another's account. They are matched after his own
    /// rows are, so that another's row never takes a partner from them: those left without one are
    /// settled once more, with the rows of others only. A row with no paper to meet names the
    /// account by an ending, a route or his answer on the source.
    fn other_speakers(&self, own: Vec<Charge>, said: &links::Said, covered: &Cover) -> BTreeMap<TransactionId, Option<AccountId>> {
        let mut out = BTreeMap::new();
        let others: Vec<&Row> = self.input.rows.values().map(|r| &**r).filter(|r| self.standing(r).other).collect();
        if !self.input.answers.owned.iter().any(|o| matches!(o.owner.whose, Whose::Other(_))) {
            return out;
        }
        let lonely: Vec<&Row> = self
            .input
            .rows
            .values()
            .map(|r| &**r)
            .filter(|r| speaks(r).is_some() && !self.standing(r).other)
            .filter(|r| !matches!(self.links.get(&r.id), Some(Link::Pair { .. } | Link::Open(_))))
            .collect();
        let ids: BTreeSet<&TransactionId> = lonely.iter().map(|r| &r.id).collect();
        let theirs: BTreeSet<&TransactionId> = others.iter().map(|r| &r.id).collect();
        let mut pool: Vec<Charge> = own.into_iter().filter(|c| ids.contains(&c.id)).collect();
        pool.extend(others.iter().map(|r| self.charge(r)));
        let found = links::settle(&pool, said, covered);
        for r in lonely {
            // With nothing printed or said, only an equal amount at most 5 days off may be it.
            let near = |t: &TransactionId| {
                let Some(other) = self.input.rows.get(t).filter(|_| theirs.contains(t)) else { return false };
                let size = other.amount.cents().unsigned_abs();
                let whole = r.amount.cents().unsigned_abs();
                let less_fee = whole.saturating_sub(r.fee.map_or(0, |f| f.cents().unsigned_abs()));
                let apart = day(r).zip(day(other)).map(|(a, b)| (a.number() - b.number()).abs());
                (size == whole || size == less_fee) && apart.is_some_and(|d| d <= 5)
            };
            let met = match found.get(&r.id) {
                Some(Link::Pair { with, .. }) => Some(with).filter(|t| theirs.contains(*t)),
                Some(Link::Open(list)) => list.iter().find(|t| near(t)),
                _ => None,
            };
            let named = self.names_other(r);
            if met.is_some() || named {
                // A pair is proven, by a paper or by his word; an open list is amounts only.
                let only_amount = !named && matches!(found.get(&r.id), Some(Link::Open(_)));
                let perhaps = met.filter(|_| only_amount).and_then(|t| self.input.rows.get(t));
                out.insert(r.id.clone(), perhaps.map(|o| o.account.clone()));
            }
        }
        out
    }

    /// Whether the row's own words, the route of its shop or his answer on its source name an
    /// account of another and no other.
    fn names_other(&self, r: &Row) -> bool {
        if self.merchants.get(&r.id).is_some_and(|m| self.other_party.contains(m)) {
            return true;
        }
        let answers = &self.input.answers;
        let other_card = |a: &AccountId, card: &str| {
            answers.owner(a, Some(card), r.date).is_some_and(|o| matches!(o.owner.whose, Whose::Other(_)))
        };
        let mut words = digits(&r.texts);
        words.extend(r.through.iter().flat_map(|t| digits(std::slice::from_ref(t))));
        let by_ending = words.iter().any(|word| {
            let ending = word.trim_start_matches(['X', 'x']);
            let has: BTreeSet<&AccountId> = self.input.endings.iter().filter(|e| e.0 == ending).map(|e| &e.1).collect();
            let one = has.first().filter(|_| has.len() == 1);
            one.is_some_and(|a| self.is_other(a, r.date) || other_card(a, ending))
        });
        by_ending
            || answers.paid_from.iter().any(|p| {
                let about = match &p.about {
                    Ok(account) => *account == r.account && p.through == r.through,
                    Err(charge) => *charge == r.id,
                };
                about && !p.to.is_empty() && p.to.iter().all(|a| self.is_other(a, r.date))
            })
    }

    /// Whether the bank or card row stands in place of the app rows: he filed it, and none of them,
    /// and it shows the whole of them.
    fn twin_stands(&self, twin: &Row) -> bool {
        let Some(app) = self.behind.get(&twin.id) else { return false };
        let whole = app.iter().fold(0i64, |sum, r| sum.saturating_add(r.printed.cents()));
        cost_filed(twin) && whole == twin.printed.cents() && app.iter().all(|r| r.filing.is_none() && !r.sent_back)
    }

    /// Section 5, "What a pair means" and "When a pair meets his earlier filing".
    fn paired(&self, r: &Row) -> Paired {
        let Some(Link::Pair { with, relation, speaker }) = self.links.get(&r.id) else { return Paired::No };
        let Some(other) = self.input.rows.get(with) else { return Paired::No };
        if *relation == Relation::Behind {
            return if !*speaker {
                if self.twin_stands(r) { Paired::No } else { Paired::Twin }
            } else if self.twin_stands(other) {
                Paired::Twin
            } else if r.filing.is_some() && other.filing.is_some() && r.filing != other.filing {
                Paired::Held(Why::FiledTwice)
            } else {
                Paired::No
            };
        }
        let sides = (self.books_of(r), self.books_of(other));
        let two_books = matches!(sides, (Some(OfBooks::Business), Some(OfBooks::Own)) | (Some(OfBooks::Own), Some(OfBooks::Business)));
        if two_books && self.input.answers.own_tax_return == Some(true) {
            let business: &Row = if sides.0 == Some(OfBooks::Business) { r } else { other };
            return if business.filing.is_none() {
                Paired::Held(Why::PayOrMoved)
            } else if business.id == r.id {
                Paired::No
            } else {
                Paired::Moved
            };
        }
        if cost_filed(r) {
            Paired::Held(Why::FiledButMoved)
        } else if r.filing.is_some() || r.sent_back {
            Paired::No
        } else {
            Paired::Moved
        }
    }

    /// The rules of one shop that hold on a day: those of the latest first day not after it.
    fn holding(&self, m: u32, d: Date) -> Vec<&'a AlwaysRule> {
        let rules = self.rules.get(&m).map(Vec::as_slice).unwrap_or_default();
        let since = rules.iter().map(|r| r.always.since).filter(|&s| s <= d).max();
        rules.iter().copied().filter(|r| Some(r.always.since) == since).collect()
    }

    /// The amount and card of the charge a rule was made on.
    fn made_on(&self, rule: &AlwaysRule) -> Option<(i64, Option<&str>)> {
        match self.input.rows.get(&rule.on) {
            Some(r) => Some((r.amount.cents(), r.card.as_deref())),
            None => self.input.gone.iter().find(|g| g.id == rule.on).map(|g| (g.printed.cents(), g.card.as_deref())),
        }
    }

    /// The rule that fits a charge, by section 7; why none does is noted.
    fn rule_for(&self, r: &Row, notes: &mut Vec<Note>) -> Option<&'a AlwaysRule> {
        let &m = self.merchants.get(&r.id)?;
        let holding = self.holding(m, r.date);
        let rule = *holding.iter().max_by_key(|x| x.number)?;
        if let Some(other) = holding.iter().find(|x| x.always.used != rule.always.used) {
            notes.push(Note::RulesDiffer(other.id.clone(), rule.id.clone()));
            return None;
        }
        let (on, on_card) = self.made_on(rule)?;
        let amount = r.amount.cents();
        // A rule for money going out also takes a refund of something bought there.
        let bought = |&(d, a): &(Date, i64)| d <= r.date && a > 0 && a.unsigned_abs() >= amount.unsigned_abs();
        let refund = on > 0 && amount < 0 && self.seen.get(&m).is_some_and(|s| s.iter().any(bought));
        if amount.signum() != on.signum() && !refund {
            return None;
        }
        if let Some(card) = second_card(self.input, r) {
            let filed = self.on_card.get(&(m, &r.account, card)).copied().unwrap_or(0);
            if on_card != Some(card) && filed < 3 {
                return None;
            }
        }
        let up_to = match &rule.always.used {
            AlwaysUse::Business(_, up_to) | AlwaysUse::Personal(up_to) | AlwaysUse::SetAside(up_to) => *up_to,
            AlwaysUse::Transfer(_) | AlwaysUse::Review => None,
        };
        if up_to.is_some_and(|limit| amount.unsigned_abs() > limit.cents().unsigned_abs()) {
            notes.push(Note::AboveLimit(rule.id.clone()));
            return None;
        }
        Some(rule)
    }

    fn seen_as(&self, r: &Row) -> Seen {
        Seen { day: r.date, amount: r.amount, card: second_card(self.input, r).map(str::to_owned) }
    }

    /// What `history::fits` says of this charge, with his filings of its merchant.
    fn fitting(&self, r: &Row) -> Option<history::Side> {
        let of_merchant = self.filed.get(self.merchants.get(&r.id)?)?;
        history::fits(&self.seen_as(r), of_merchant)
    }

    /// Step 10: the learned rule, where its side passes and he has switched it on. A shop with a
    /// rule of his, on a route or of another company is left to him.
    fn learned_rule(&self, r: &Row) -> Option<(Place, Step)> {
        if !(LEARNED_MAY_START || self.input.learned_may_file) {
            return None;
        }
        let &m = self.merchants.get(&r.id)?;
        let routed = self.rules.get(&m).is_some_and(|x| x.iter().any(|x| matches!(x.always.used, AlwaysUse::Transfer(_))));
        if routed || self.other_party.contains(&m) || !self.holding(m, r.date).is_empty() {
            return None;
        }
        let side = self.fitting(r)?;
        let business = matches!(side, history::Side::Business(_));
        let answers = &self.input.answers;
        let start = answers.files_from_history.iter().find(|s| s.business == business && s.since <= r.date)?;
        if !self.records[usize::from(business)].passes(answers.certainty) {
            return None;
        }
        let (place, used) = match side {
            history::Side::Business(c) => (Place::Business(c.clone()), Use::Business(c)),
            history::Side::Personal => (Place::Personal, Use::Personal),
        };
        let alike = Filing::Whole(used);
        let times = self.filed.get(&m)?.iter().filter(|f| f.filing == alike).count();
        Some((place, Step::Learned(start.id.clone(), u32::try_from(times).unwrap_or(u32::MAX))))
    }

    /// The transfer rule behind a route, for `Step::Route`.
    fn route_step(&self, r: &Row) -> Step {
        let Some(&m) = self.merchants.get(&r.id) else { return Step::Paper };
        let holding = self.holding(m, r.date);
        let rule = holding.iter().filter(|x| matches!(x.always.used, AlwaysUse::Transfer(_))).max_by_key(|x| x.number);
        rule.map_or(Step::Paper, |x| Step::Route(x.id.clone()))
    }

    /// Step 4: why section 5 holds a charge.
    fn held_by_section_5(&self, r: &Row) -> Option<(Why, Step)> {
        let behind = speaks(r) == Some(Relation::Behind);
        match self.links.get(&r.id) {
            Some(Link::Open(others)) => Some((Why::WhichPayment, others.first().map_or(Step::Paper, |t| Step::Pair(t.clone())))),
            Some(Link::NoSource) => Some((Why::WhichSource, Step::Paper)),
            Some(Link::Alone(Alone::NotShown(accounts))) => {
                // A silent charge leaves this place when he files it.
                let held = behind || (r.filing.is_none() && !r.sent_back);
                let first = accounts.iter().find(|a| !self.is_other(a, r.date))?;
                held.then(|| (Why::NotShown(first.clone()), self.route_step(r)))
            }
            _ => (behind && day(r).is_none()).then_some((Why::WhichPayment, Step::Paper)),
        }
    }

    /// Section 6: the first row of the table that applies. Each is marked with its number.
    fn place(&self, r: &Row, piece: &Piece<'_>, standing: &Standing, notes: &mut Vec<Note>) -> (Place, Step) {
        let filed_step = || r.filed_by.clone().map_or(Step::Paper, Step::Filed);
        let account_step = || standing.answer.clone().map_or(Step::Paper, Step::Account);
        // 1
        if let Some(held) = r.held {
            return (Place::Held(Why::Model(held)), Step::Paper);
        }
        // 2
        if standing.other {
            let place = if r.filing.is_some() { Place::Held(Why::NotMine) } else { Place::OtherBooks };
            return (place, account_step());
        }
        // 3
        if r.kind == Kind::Hold || (r.kind == Kind::Pending && r.filing.is_none()) {
            return (Place::NotFinal, Step::Paper);
        }
        // 4
        if let Some((why, step)) = self.held_by_section_5(r) {
            return (Place::Held(why), step);
        }
        // 5
        let partner = || match self.links.get(&r.id) {
            Some(Link::Pair { with, .. }) => Step::Pair(with.clone()),
            _ => Step::Paper,
        };
        match self.paired(r) {
            Paired::Held(why) => return (Place::Held(why), partner()),
            Paired::Twin => return (Place::Twin, partner()),
            Paired::Moved if !piece.fee => return (Place::Moved, partner()),
            Paired::Moved | Paired::No => {}
        }
        // 6
        if r.sent_back {
            return (Place::NotFiled, filed_step());
        }
        if let Some(used) = piece.filed {
            let place = match used {
                Use::Business(c) => Place::Business(c.clone()),
                Use::Personal => Place::Personal,
                Use::SetAside => Place::SetAside,
                Use::Transfer => Place::Moved,
            };
            return (place, filed_step());
        }
        // 7. Money to or from another's account is no transfer: he says what it was for.
        let to_other = self.to_other.contains_key(&r.id);
        if !piece.fee && !to_other {
            if let Some(found) = self.without_partner(r) {
                return found;
            }
        }
        if to_other || self.merchants.get(&r.id).is_some_and(|m| self.other_party.contains(m)) {
            let perhaps = self.to_other.get(&r.id).cloned().flatten();
            notes.push(perhaps.map_or(Note::OtherParty, Note::PerhapsOtherParty));
        }
        // Steps 8 to 10 need an answer for the account and the card.
        let may_file = standing.answered && r.kind.asks() && r.kind != Kind::Other && !self.input.asked.contains(&r.account);
        if may_file && !piece.fee {
            // 8
            if standing.only_personal && !to_other {
                // His own filings first; then what he was asked again and the workbooks said.
                let costs = self.filed_for_business(r).or_else(|| self.again.get(&r.id).map(|&c| c.clone()));
                return match costs {
                    Some(category) => {
                        notes.push(Note::CardIsPersonal(category));
                        (Place::NotFiled, account_step())
                    }
                    None => (Place::Personal, account_step()),
                };
            }
            // 9
            if let Some(found) = self.always(r, notes) {
                return found;
            }
            // 10
            if let Some(found) = self.learned_rule(r).filter(|_| !to_other) {
                return found;
            }
        }
        // 11
        (Place::NotFiled, Step::Nothing)
    }

    /// Step 7: a side without a partner.
    fn without_partner(&self, r: &Row) -> Option<(Place, Step)> {
        match self.links.get(&r.id) {
            Some(Link::Alone(Alone::Moved)) => return Some((Place::Moved, Step::Paper)),
            Some(Link::Alone(Alone::Waiting(to))) => {
                if let Some(first) = to.first() {
                    return Some((Place::Waiting(first.clone()), self.route_step(r)));
                }
            }
            Some(Link::Alone(Alone::NoPaper(_))) => return Some((Place::NotFiled, self.route_step(r))),
            _ => {}
        }
        match speaks(r) {
            // It may be a refund.
            Some(Relation::Card) if r.kind == Kind::PaymentOrCredit => Some((Place::NotFiled, Step::Paper)),
            Some(Relation::Load | Relation::Card) if !matches!(self.links.get(&r.id), Some(Link::Pair { .. })) => {
                Some((Place::Moved, Step::Paper))
            }
            _ => None,
        }
    }

    /// Step 8: the category under which a rule, the learned rule or his own filings say this shop
    /// is a cost of the business.
    fn filed_for_business(&self, r: &Row) -> Option<CategoryId> {
        let ruled = self.rule_for(r, &mut Vec::new()).and_then(|x| match &x.always.used {
            AlwaysUse::Business(c, _) => Some(c.clone()),
            _ => None,
        });
        // The learned rule, on or off.
        let learned = || -> Option<CategoryId> {
            match self.fitting(r)? {
                history::Side::Business(c) => Some(c),
                history::Side::Personal => None,
            }
        };
        let suggested = || -> Option<CategoryId> {
            let of_merchant = self.filed.get(self.merchants.get(&r.id)?);
            match suggest(&self.seen_as(r), of_merchant, &[]) {
                Suggestion::Usual { side: history::Side::Business(c), .. }
                | Suggestion::Once { side: history::Side::Business(c) } => Some(c),
                _ => None,
            }
        };
        ruled.or_else(learned).or_else(suggested)
    }

    /// Step 9. A route was looked at above, and "review" asks each time.
    fn always(&self, r: &Row, notes: &mut Vec<Note>) -> Option<(Place, Step)> {
        let rule = self.rule_for(r, notes)?;
        let place = match &rule.always.used {
            AlwaysUse::Business(c, _) => Place::Business(c.clone()),
            AlwaysUse::Personal(_) => Place::Personal,
            AlwaysUse::SetAside(_) => Place::SetAside,
            AlwaysUse::Transfer(_) | AlwaysUse::Review => return None,
        };
        Some((place, Step::Always(rule.id.clone())))
    }

    fn stand(&self, r: &Row) -> Stand {
        let standing = self.standing(r);
        let mut notes = Vec::new();
        let mut out = Vec::new();
        for piece in pieces(r) {
            let (place, step) = self.place(r, &piece, &standing, &mut notes);
            out.push((place, piece.amount, step));
        }
        // The row that stands says that his rule for the bank text no longer files it.
        if let Some(Link::Pair { with, relation: Relation::Behind, speaker: true }) = self.links.get(&r.id) {
            let open = out.iter().any(|p| p.0 == Place::NotFiled);
            let twin = self.input.rows.get(with).filter(|_| open);
            if let Some(rule) = twin.and_then(|t| self.rule_for(t, &mut Vec::new())) {
                notes.push(Note::RuleOnTwin(rule.id.clone()));
            }
        }
        notes.dedup();
        let open = match self.links.get(&r.id) {
            Some(Link::Open(others)) => Some(others.clone()),
            _ => None,
        };
        Stand { year: r.date.year, pieces: out, notes, open, speaks: speaks(r).is_some() }
    }

    /// The account money moved to or from: of the pair, of his filing, or of the route.
    fn other_account<'s>(&'s self, r: &Row, piece: &Piece<'s>) -> Option<&'s AccountId> {
        if let Some(Link::Pair { with, .. }) = self.links.get(&r.id) {
            return self.input.rows.get(with).map(|o| &o.account);
        }
        if piece.to.is_some() {
            return piece.to;
        }
        let &m = self.merchants.get(&r.id)?;
        self.holding(m, r.date).into_iter().find_map(|x| match &x.always.used {
            AlwaysUse::Transfer(to) if to.len() == 1 => to.first(),
            _ => None,
        })
    }

    /// What this moved money adds to "between you and the business": once for a pair, on the
    /// side of the business.
    fn between_books<'s>(&'s self, r: &Row, piece: &Piece<'s>) -> i64 {
        let Some(other) = self.other_account(r, piece) else { return 0 };
        let theirs = self.input.answers.owner(other, None, r.date).map(|o| &o.owner.whose);
        let paired = matches!(self.links.get(&r.id), Some(Link::Pair { .. }));
        let amount = piece.amount.cents();
        match (self.books_of(r), theirs) {
            (Some(OfBooks::Business), Some(Whose::Own(_))) => amount,
            (Some(OfBooks::Own), Some(Whose::Business(_))) if !paired => amount.saturating_neg(),
            _ => 0,
        }
    }

    /// The other year of a transfer whose sides lie in two, seen from the silent side.
    fn year_across(&self, r: &Row) -> Option<i32> {
        let Some(Link::Pair { with, relation: Relation::Load | Relation::Card, speaker: false }) = self.links.get(&r.id) else {
            return None;
        };
        self.input.rows.get(with).map(|o| o.date.year).filter(|&y| y != r.date.year)
    }
}

/// The sums of one year while they are added up.
#[derive(Default)]
struct Sums {
    year: Year,
    sorted: u64,
    all: u64,
}

fn add(to: &mut Money, amount: i64) -> Result<(), QueryError> {
    *to = to.checked_add(Money::from_cents(amount)).ok_or(QueryError::Overflow)?;
    Ok(())
}

impl Sums {
    fn piece(&mut self, place: &Place, amount: Money) -> Result<(), QueryError> {
        let total = self.year.places.entry(place.clone()).or_insert((0, Money::ZERO));
        total.0 = total.0.checked_add(1).ok_or(QueryError::Overflow)?;
        add(&mut total.1, amount.cents())?;
        let size = amount.cents().unsigned_abs();
        match place {
            Place::Business(_) | Place::Personal | Place::SetAside => {
                self.sorted = self.sorted.saturating_add(size);
                self.all = self.all.saturating_add(size);
            }
            Place::NotFiled | Place::Held(_) | Place::Waiting(_) => self.all = self.all.saturating_add(size),
            _ => {}
        }
        Ok(())
    }

    fn finish(mut self) -> Year {
        if self.all > 0 {
            let percent = u128::from(self.sorted) * 100 / u128::from(self.all);
            self.year.share = Some(u8::try_from(percent).unwrap_or(100));
        }
        self.year
    }
}

fn work_out(input: Input, today: Date) -> Result<Ledger, QueryError> {
    let mut index = Index::new(&input);
    let covered = index.settle(today);
    let mut stands = BTreeMap::new();
    let mut sums: BTreeMap<i32, Sums> = BTreeMap::new();
    for r in input.rows.values() {
        let stand = index.stand(r);
        let parted = stand.pieces.iter().fold(0i64, |sum, p| sum.saturating_add(p.1.cents()));
        if parted != r.amount.cents() {
            return Err(QueryError::Damaged("the pieces of a charge do not add up"));
        }
        for (piece, (place, amount, _)) in pieces(r).iter().zip(&stand.pieces) {
            sums.entry(stand.year).or_default().piece(place, *amount)?;
            if *place != Place::Moved {
                continue;
            }
            let between = index.between_books(r, piece);
            add(&mut sums.entry(stand.year).or_default().year.you_and_business, between)?;
            // Two sides of a transfer in two years: on the way at the end of the earlier.
            if let Some(year) = index.year_across(r) {
                let size = amount.cents().saturating_abs();
                add(&mut sums.entry(year.min(stand.year)).or_default().year.on_the_way, size)?;
            }
        }
        stands.insert(r.id.clone(), stand);
    }
    let years = sums.into_iter().map(|(y, s)| (y, s.finish())).collect();
    // An export is in force while its answer is: `Answers` holds those, an undone one's gone.
    let exported = input.answers.exports.iter().map(|e| e.kept.year).collect();
    // Last, when every place is settled: nothing above has read a label, and nothing can.
    let (labels, _joined) = learn_labels(&index, &stands);
    let (merchants, carriers, filed, records) = (index.merchants, index.carriers, index.filed, index.records);
    Ok(Ledger {
        input,
        today,
        cover: covered,
        stands,
        years,
        merchants,
        carriers,
        filed,
        records,
        labels,
        exported,
        #[cfg(feature = "check")]
        joined: _joined,
    })
}

/// The rows of the workbooks in use, each with the year he gave its workbook: his latest word for
/// each year, for the documents that are read. Nothing is read from a file here.
fn book_rows(input: &Input) -> Vec<past::Row<'_>> {
    let mut rows = Vec::new();
    for book in input.answers.books_in_use() {
        let (Some(year), Some(read)) = (book.year, input.books.get(&book.document)) else { continue };
        for sheet in &read.sheets {
            for row in &sheet.rows {
                let at = |n: i32| u32::try_from(n).unwrap_or_default();
                let id = past::RowId { document: book.document.clone(), sheet: sheet.number, row: at(row.at.top), column: at(row.at.left) };
                rows.push(past::Row { id, year, row });
            }
        }
    }
    rows
}

/// A charge a row of a workbook may be (W2-workbooks section 5): a payment out that nothing holds,
/// is no side of a pair that settled, and is not another company's.
fn may_be_a_row(r: &Row, stand: &Stand) -> bool {
    let settled = |p: &(Place, Money, Step)| matches!(p.0, Place::Business(_) | Place::Personal | Place::SetAside | Place::NotFiled);
    !matches!(r.kind, Kind::Hold | Kind::Pending) && r.amount.cents() > 0 && stand.pieces.iter().all(settled)
}

/// What his workbooks say of each shop, with what each row was joined to.
fn learn_labels(index: &Index<'_>, stands: &BTreeMap<TransactionId, Stand>) -> (Labels, Vec<past::Joined>) {
    let input = index.input;
    let rows = book_rows(input);
    if rows.is_empty() {
        return (Labels::default(), Vec::new());
    }
    // Every text has its key already: from the keys kept between changes, or from the merchants.
    let key_of = |t: &String| input.keys.get(t).or_else(|| index.read_keys.get(t)).cloned().unwrap_or_else(|| merchant::key(t));
    let charges: Vec<past::Payment> = input
        .rows
        .values()
        .filter_map(|r| {
            let stand = stands.get(&r.id)?;
            // The twin of a payment is the same payment; money in is no payment of his.
            if r.amount.cents() <= 0 || stand.pieces.iter().any(|p| p.0 == Place::Twin) {
                return None;
            }
            let merchant = index.merchants.get(&r.id).copied();
            // Held, pending, paired, another company's, or a check: seen only.
            let may_be = merchant.is_some() && may_be_a_row(r, stand);
            Some(past::Payment {
                id: r.id.clone(),
                account: r.account.clone(),
                day: r.date,
                amount: r.amount,
                texts: r.texts.iter().map(|t| past::Text::known(t.clone(), key_of(t))).collect(),
                merchant: merchant.unwrap_or(u32::MAX),
                may_be,
            })
        })
        .collect();
    let headings: BTreeMap<String, CategoryId> =
        input.answers.headings.iter().filter_map(|h| Some((h.text.clone(), h.category.clone()?))).collect();
    let known = past::Known { endings: input.endings.clone() };
    let (joined, labels) = past::learn(&rows, &charges, &known, &headings);
    (labels, joined)
}

/// The notes of the charges of a year.
fn noted(l: &Ledger, year: i32) -> BTreeMap<&TransactionId, &Vec<Note>> {
    let of_year = l.stands.iter().filter(|s| s.1.year == year && !s.1.notes.is_empty());
    of_year.map(|(t, s)| (t, &s.notes)).collect()
}

/// The differences of all years, in every figure he can see.
fn changes(before: &Ledger, after: &Ledger) -> Vec<Changed> {
    let empty = Year::default();
    let years: BTreeSet<i32> = before.years.keys().chain(after.years.keys()).copied().collect();
    let mut out = Vec::new();
    for year in years {
        let a = before.years.get(&year).unwrap_or(&empty);
        let b = after.years.get(&year).unwrap_or(&empty);
        let mut add = |what| out.push(Changed { year, what });
        let places: BTreeSet<&Place> = a.places.keys().chain(b.places.keys()).collect();
        for place in places {
            let of = |y: &Year| y.places.get(place).copied().unwrap_or((0, Money::ZERO));
            if of(a) != of(b) {
                add(What::Place(place.clone(), of(a), of(b)));
            }
        }
        if a.you_and_business != b.you_and_business {
            add(What::YouAndBusiness(a.you_and_business, b.you_and_business));
        }
        if a.on_the_way != b.on_the_way {
            add(What::OnTheWay(a.on_the_way, b.on_the_way));
        }
        let (was, is) = (before.complete(year), after.complete(year));
        if was != is {
            add(What::Complete(was, is));
        }
        let (was, is) = (noted(before, year), noted(after, year));
        let charges: BTreeSet<&TransactionId> = was.keys().chain(is.keys()).copied().collect();
        let differ: Vec<TransactionId> = charges.into_iter().filter(|t| was.get(t) != is.get(t)).cloned().collect();
        if !differ.is_empty() {
            add(What::Notes(differ));
        }
    }
    out
}

impl Ledger {
    /// # Errors
    /// A total is too large.
    pub fn new(input: Input, today: Date) -> Result<Ledger, QueryError> {
        work_out(input, today)
    }

    /// # Errors
    /// None; a total that is too large stops the ledger from being made.
    pub fn year(&self, y: i32) -> Result<Year, QueryError> {
        Ok(self.years.get(&y).cloned().unwrap_or_default())
    }

    /// # Errors
    /// A total is too large.
    pub fn totals(&self, y: i32, kind_of: impl Fn(&CategoryId) -> CategoryKind) -> Result<Totals, QueryError> {
        let mut out = Totals::default();
        let pieces = self.stands.values().filter(|s| s.year == y).flat_map(|s| &s.pieces);
        for (place, amount, _) in pieces {
            match place {
                Place::NotFiled | Place::Held(_) | Place::Waiting(_) => out.open.piece(*amount)?,
                Place::Business(category) => match kind_of(category) {
                    // Money received is negative: what he paid back is taken off it.
                    CategoryKind::Income => add(&mut out.income, amount.cents().saturating_neg())?,
                    CategoryKind::Expense => add(&mut out.expenses, amount.cents())?,
                    CategoryKind::NotCounted => out.own_only.piece(*amount)?,
                },
                _ => {}
            }
        }
        Ok(out)
    }

    /// What a figure of a year is made of.
    pub fn behind(&self, y: i32, p: &Place) -> Vec<(TransactionId, Money)> {
        let of_year = self.stands.iter().filter(|s| s.1.year == y);
        of_year.flat_map(|(t, s)| s.pieces.iter().filter(|x| x.0 == *p).map(|x| (t.clone(), x.1))).collect()
    }

    /// The pieces of a charge, where each stands, and on what that rests.
    pub fn why(&self, t: &TransactionId) -> Vec<(Place, Money, Step)> {
        self.stands.get(t).map(|s| s.pieces.clone()).unwrap_or_default()
    }

    pub fn notes(&self, t: &TransactionId) -> Vec<Note> {
        self.stands.get(t).map(|s| s.notes.clone()).unwrap_or_default()
    }

    /// Answers about a charge that is now part of another, each once.
    pub fn stale(&self) -> &[(AnswerId, TransactionId)] {
        &self.input.stale
    }

    /// How right the learned rule was on his own filings, for one side.
    pub fn record(&self, business: bool) -> Record {
        self.records[usize::from(business)]
    }

    pub fn row(&self, t: &TransactionId) -> Option<&Row> {
        self.input.rows.get(t).map(|r| &**r)
    }

    /// The shop of a charge, by the number that [`Labels`] use too. Charges with one number are of one
    /// shop: by their texts, or because he said so. The numbers hold for this ledger only: after a
    /// change they are asked again. `None`: a check, or a charge without a readable name.
    pub fn merchant(&self, t: &TransactionId) -> Option<u32> {
        self.merchants.get(t).copied()
    }

    /// What is suggested for a charge.
    pub fn suggestion(&self, t: &TransactionId) -> Suggestion {
        let found = self.input.rows.get(t).zip(self.merchants.get(t));
        let Some((r, m)) = found else { return Suggestion::New };
        let seen = Seen { day: r.date, amount: r.amount, card: second_card(&self.input, r).map(str::to_owned) };
        // Without the charges he filed himself: one purchase would count twice.
        let filed = |t: &TransactionId| self.input.rows.get(t).is_some_and(|r| r.filing.is_some());
        suggest(&seen, self.filed.get(m), &self.labels.of(*m, &filed))
    }

    /// What his workbooks say of each shop. It moves no figure: no place, total or `history::fits`
    /// reads it.
    pub fn labels(&self) -> &Labels {
        &self.labels
    }

    /// The workbooks read so far, by document, whether or not he has said they are his.
    pub fn books_read(&self) -> &BTreeMap<DocumentId, Arc<Book>> {
        &self.input.books
    }

    /// The workbook in use that taught most of what these charges' shops are filed as.
    pub fn workbook_of(&self, charges: &[TransactionId]) -> Option<DocumentId> {
        let merchants: BTreeSet<u32> = charges.iter().filter_map(|t| self.merchants.get(t).copied()).collect();
        let mut years: BTreeMap<i32, u32> = BTreeMap::new();
        for m in merchants {
            for label in self.labels.of(m, &|_| false) {
                *years.entry(label.year).or_default() += 1;
            }
        }
        // The most labels; of years as rich, the later one.
        let (&year, _) = years.iter().max_by_key(|(year, n)| (**n, **year))?;
        self.input.answers.books_in_use().into_iter().find(|b| b.year == Some(year)).map(|b| b.document.clone())
    }

    /// The pieces of a year that the learned rule filed.
    pub fn learned(&self, y: i32) -> Vec<(TransactionId, Money)> {
        let mut out = Vec::new();
        for (t, s) in self.stands.iter().filter(|s| s.1.year == y) {
            out.extend(s.pieces.iter().filter(|x| matches!(x.2, Step::Learned(..))).map(|x| (t.clone(), x.1)));
        }
        out
    }

    /// What "always" on this charge would file, by year: how many pieces and their sum. The rules
    /// of its shop from the same or a later day give way, as in the click. A ledger that cannot be
    /// made shows nothing.
    pub fn would(&self, on: &TransactionId, a: &Always) -> BTreeMap<i32, (u32, Money)> {
        let mut out = BTreeMap::new();
        for (_, year, amount) in self.covered(on, a) {
            let total = out.entry(year).or_insert((0u32, Money::ZERO));
            total.0 = total.0.saturating_add(1);
            total.1 = total.1.checked_add(amount).unwrap_or(total.1);
        }
        out
    }

    /// The pieces [`Ledger::would`] counts, each with its charge and year.
    pub fn covered(&self, on: &TransactionId, a: &Always) -> Vec<(TransactionId, i32, Money)> {
        let mut out = Vec::new();
        let merchants = merchants(&self.input);
        let Some(&m) = merchants.get(on) else { return out };
        let Some(id) = AnswerId::parse(&format!("{}x/{}", vocab::ID, "f".repeat(32))) else { return out };
        let mut input = self.input.clone();
        input.answers.rules.retain(|r| merchants.get(&r.on) != Some(&m) || r.always.since < a.since);
        input.answers.rules.push(AlwaysRule { id: id.clone(), number: u32::MAX, on: on.clone(), always: a.clone() });
        let Ok(next) = Ledger::new(input, self.today) else { return out };
        let route = matches!(a.used, AlwaysUse::Transfer(_));
        for (t, stand) in &next.stands {
            let of_shop = route && merchants.get(t) == Some(&m) && next.input.rows.get(t).is_some_and(|r| r.date >= a.since);
            for (place, amount, step) in &stand.pieces {
                let ruled = *step == Step::Always(id.clone()) || *step == Step::Route(id.clone());
                if ruled || (of_shop && matches!(place, Place::Moved | Place::Waiting(_))) {
                    out.push((t.clone(), stand.year, *amount));
                }
            }
        }
        out
    }

    /// The other side of a charge's open cluster.
    pub fn others(&self, t: &TransactionId) -> Vec<TransactionId> {
        let open = self.stands.get(t).and_then(|s| s.open.as_deref());
        open.map(<[TransactionId]>::to_vec).unwrap_or_default()
    }

    /// The accounts with an open "same account?" question.
    pub fn asked(&self) -> &[AccountId] {
        &self.input.asked
    }

    /// Which days the papers cover.
    pub fn cover(&self) -> &Cover {
        &self.cover
    }

    pub fn answers(&self) -> &Answers {
        &self.input.answers
    }

    /// How many charges the answer about each of these accounts or cards decides about, by year, the
    /// oldest first. `asked`: the account, the card (none: the account itself) and the answer that
    /// stands for it (none: it has none yet). A card's charges are counted under the card only; a
    /// charge whose card is the account's own ending is the account's. One pass over the charges.
    pub fn reach(&self, asked: &[(AccountId, Option<String>, Option<AnswerId>)]) -> Vec<Vec<(i32, u32)>> {
        let mut by_year: Vec<BTreeMap<i32, u32>> = vec![BTreeMap::new(); asked.len()];
        let mut at: BTreeMap<(&AccountId, Option<&str>), Vec<usize>> = BTreeMap::new();
        for (n, (account, card, _)) in asked.iter().enumerate() {
            at.entry((account, card.as_deref())).or_default().push(n);
        }
        for r in self.input.rows.values() {
            let card = second_card(&self.input, r);
            let Some(list) = at.get(&(&r.account, card)) else { continue };
            let standing = self.input.answers.owner(&r.account, card, r.date).map(|o| &o.id);
            for &n in list.iter().filter(|n| asked[**n].2.as_ref() == standing) {
                *by_year[n].entry(r.date.year).or_insert(0) += 1;
            }
        }
        by_year.into_iter().map(|years| years.into_iter().collect()).collect()
    }

    /// The charges of a year, by day.
    pub fn rows(&self, year: i32) -> Vec<&Row> {
        let mut out: Vec<&Row> = self.input.rows.values().map(|r| &**r).filter(|r| r.date.year == year).collect();
        // The payments of one day by amount, and last by id: the ids are random, and an order by id alone
        // would stand differently from one run to the next.
        out.sort_by(|a, b| (a.date, a.amount, &a.id).cmp(&(b.date, b.amount, &b.id)));
        out
    }

    /// Whether any charge or paper is of this year.
    pub fn has_year(&self, year: i32) -> bool {
        !self.accounts_of(year).is_empty()
    }

    /// Whether he has begun a year (D24): a payment of it has a filing of his own in force: filed,
    /// split, or accepted as suggested; or an export of it is in force, though he never sorted a
    /// payment in it. Not "sent back", not a rule, not an answer about accounts.
    pub fn begun(&self, year: i32) -> bool {
        let his = |r: &Row| matches!(r.filing, Some(Filing::Whole(_) | Filing::Split(_)));
        self.exported.contains(&year) || self.input.rows.values().any(|r| r.date.year == year && his(r))
    }

    /// Every piece of every payment of a year, once, as the ledger has it: its place and amount, by
    /// day, then shop, then id. Where each is printed and the reason beside it are for
    /// `Books::export_rows` to add: the ledger does not hold them.
    ///
    /// # Errors
    /// `Damaged` if a payment has no place. Every one has, and one left out would be costs missing
    /// from the workbook without a word.
    pub fn export_pieces(&self, y: i32) -> Result<Vec<ExportPiece>, QueryError> {
        let mut out = Vec::new();
        for r in self.rows(y) {
            let stand = self.stands.get(&r.id).ok_or(QueryError::Damaged("a payment has no place"))?;
            let categories: BTreeSet<&CategoryId> = stand.pieces.iter().filter_map(|p| if let Place::Business(c) = &p.0 { Some(c) } else { None }).collect();
            for (place, amount, step) in &stand.pieces {
                // The other categories a split payment also stands in.
                let also = match place {
                    Place::Business(c) => categories.iter().filter(|x| **x != c).map(|x| (*x).clone()).collect(),
                    _ => Vec::new(),
                };
                out.push(ExportPiece {
                    charge: r.id.clone(),
                    place: place.clone(),
                    amount: *amount,
                    whole: r.amount,
                    day: r.date,
                    shop: shop_of(r),
                    account: r.account.clone(),
                    reason: None,
                    printed: (r.printed != r.amount).then_some(r.printed),
                    sent_back: r.sent_back,
                    on: Vec::new(),
                    answer: answer_of(step),
                    also,
                });
            }
        }
        // Stable: the pieces of one payment stay in the ledger's order.
        out.sort_by(|a, b| (a.day, &a.shop, &a.charge).cmp(&(b.day, &b.shop, &b.charge)));
        Ok(out)
    }

    /// The years of which an export is in force.
    pub fn exported(&self) -> &BTreeSet<i32> {
        &self.exported
    }

    /// The accounts of a year with something open that nobody asks about, with all of it: missing
    /// days, a balance that does not carry over, a list that ends early. Those are the accounts he
    /// has not said what they are used for (`Open::Whose` asks, but `Open::Missing` does not name
    /// them), and those he said are only personal when business money is on them. Without this a
    /// year reads complete with costs missing (`W3-export` 7.1).
    ///
    /// Costs and income are counted apart, by the kind of the category (`kind_of`), each with what
    /// was paid out and what came in: a payment of income is no cost, and a category that is only
    /// for his own overview is no business money. An account only personal with none of it is
    /// none: nothing of the business is lost there. `whose_open` says which kind an account is.
    /// By account.
    pub fn quiet_gaps(&self, y: i32, kind_of: impl Fn(&CategoryId) -> CategoryKind) -> Vec<QuietGap> {
        let end = Date { year: y, month: 12, day: 31 };
        let mut open: BTreeMap<&AccountId, QuietGap> = BTreeMap::new();
        let gap = |a: &AccountId| QuietGap {
            account: a.clone(),
            whose_open: false,
            costs: OutIn::default(),
            income: OutIn::default(),
            missing: vec![],
            breaks: vec![],
            list_ends: vec![],
        };
        let missing = self.cover.missing(y);
        for found in &missing {
            let (Missing::Days(a, ..) | Missing::Break(a, ..)) = found;
            let at = open.entry(a).or_insert_with(|| gap(a));
            match found {
                Missing::Days(_, from, to) => at.missing.push((*from, *to)),
                Missing::Break(_, from, to) => at.breaks.push((*from, *to)),
            }
        }
        let list_ends = self.cover.list_ends(y);
        for (a, last) in &list_ends {
            open.entry(a).or_insert_with(|| gap(a)).list_ends.push(*last);
        }
        // What stands for the business on each account, apart: costs, and income.
        for (t, stand) in self.stands.iter().filter(|s| s.1.year == y) {
            let Some(row) = self.input.rows.get(t) else { continue };
            let Some(at) = open.get_mut(&row.account) else { continue };
            for (place, amount, _) in &stand.pieces {
                let Place::Business(category) = place else { continue };
                let side = match kind_of(category) {
                    CategoryKind::Expense => &mut at.costs,
                    CategoryKind::Income => &mut at.income,
                    // Only for his own overview: no business money.
                    CategoryKind::NotCounted => continue,
                };
                side.count = side.count.saturating_add(1);
                let (total, cents) = if amount.cents() < 0 { (&mut side.into, -amount.cents()) } else { (&mut side.out, amount.cents()) };
                *total = Money::from_cents(total.cents().saturating_add(cents));
            }
        }
        let in_year = self.accounts_of(y);
        let mut out = Vec::new();
        for (account, mut found) in open {
            // An account used for the business has its lines already: `Open::Missing`, and the lists.
            if self.for_business(account, end) {
                continue;
            }
            found.whose_open = match self.input.answers.owner(account, None, end) {
                // `Open::Whose` is raised for it, if anything of the year is on it.
                None if in_year.contains(account) => true,
                None => continue,
                // Only personal, and named only if the business has money on it.
                Some(o) if only_personal(Some(o)) && found.costs.count + found.income.count > 0 => false,
                Some(_) => continue,
            };
            out.push(found);
        }
        out
    }

    /// The years that a charge or a paper is of.
    pub fn years(&self) -> BTreeSet<i32> {
        let rows = self.input.rows.values().map(|r| r.date.year);
        let papers = self.input.papers.iter().flat_map(|p| p.first.year..=p.last.year);
        rows.chain(papers).collect()
    }

    /// The rows he may pick from where the paper of an account does not show a payment: those of
    /// the same amount of any day, and up to 12 smaller ones of the same sign within 15 days, the
    /// nearest first. A row that is paired already is none of them.
    pub fn not_shown_rows(&self, t: &TransactionId) -> (Vec<TransactionId>, Vec<TransactionId>) {
        let asked = self.stands.get(t).into_iter().flat_map(|s| &s.pieces).find_map(|p| match &p.0 {
            Place::Held(Why::NotShown(a)) => Some(a),
            _ => None,
        });
        let Some((account, row)) = asked.zip(self.input.rows.get(t)) else { return Default::default() };
        let paired = |id: &TransactionId| self.stands.get(id).is_some_and(|s| s.pieces.iter().any(|p| matches!(p.2, Step::Pair(_))));
        let mut found: Vec<(i64, &Row)> = self
            .input
            .rows
            .values()
            .filter(|r| r.account == *account && r.id != *t && !paired(&r.id))
            .map(|r| ((r.date.number() - row.date.number()).abs(), &**r))
            .collect();
        found.sort_by(|a, b| (a.0, &a.1.id).cmp(&(b.0, &b.1.id)));
        let equal = found.iter().filter(|f| f.1.amount == row.amount).map(|f| f.1.id.clone()).collect();
        let smaller = |r: &Row| r.amount.cents().signum() == row.amount.cents().signum() && r.amount.cents().unsigned_abs() < row.amount.cents().unsigned_abs();
        let parts = found.iter().filter(|f| f.0 <= 15 && smaller(f.1)).take(12).map(|f| f.1.id.clone()).collect();
        (equal, parts)
    }

    /// Whether "always" may be offered: the shop has one, is no check and no unknown kind, and he
    /// has not filed it in two ways.
    pub fn offers_always(&self, t: &TransactionId) -> bool {
        let found = self.input.rows.get(t).zip(self.merchants.get(t));
        let Some((r, m)) = found else { return false };
        let of_merchant = self.filed.get(m).map(Vec::as_slice).unwrap_or_default();
        let mut ways = of_merchant.iter().map(|f| &f.filing).filter(|f| **f != Filing::Review);
        let first = ways.next();
        r.kind != Kind::Other && ways.all(|f| Some(f) == first)
    }

    /// The rules of this charge's shop that begin on `since` or later.
    pub fn rules_of(&self, t: &TransactionId, since: Date) -> Vec<&AlwaysRule> {
        let Some(m) = self.merchants.get(t) else { return Vec::new() };
        let rules = self.input.answers.rules.iter();
        rules.filter(|r| self.merchants.get(&r.on) == Some(m) && r.always.since >= since).collect()
    }

    /// The rule that files the charges of this rule's shop once this one is gone: of the rules of the
    /// shop that begin no later, those of the latest day, if they agree on what they do. A rule
    /// holds from the day it begins until a later one does, so this is what takes over.
    pub fn takes_over(&self, rule: &AlwaysRule) -> Option<&AlwaysRule> {
        let m = self.merchants.get(&rule.on)?;
        let earlier: Vec<&AlwaysRule> = self.input.answers.rules.iter()
            .filter(|r| r.id != rule.id && self.merchants.get(&r.on) == Some(m) && r.always.since <= rule.always.since)
            .collect();
        let since = earlier.iter().map(|r| r.always.since).max()?;
        let holding: Vec<&AlwaysRule> = earlier.into_iter().filter(|r| r.always.since == since).collect();
        let first = *holding.iter().max_by_key(|r| r.number)?;
        holding.iter().all(|r| r.always.used == first.always.used).then_some(first)
    }

    /// What a rule filed, by year, and how many charges of its shop he filed himself from its day.
    pub fn ruled(&self, rule: &AlwaysRule) -> (BTreeMap<i32, (u32, Money)>, u32) {
        let mut by_year = BTreeMap::new();
        let steps = [Step::Always(rule.id.clone()), Step::Route(rule.id.clone())];
        for stand in self.stands.values() {
            for piece in stand.pieces.iter().filter(|p| steps.contains(&p.2)) {
                let total = by_year.entry(stand.year).or_insert((0u32, Money::ZERO));
                total.0 = total.0.saturating_add(1);
                total.1 = total.1.checked_add(piece.1).unwrap_or(total.1);
            }
        }
        let m = self.merchants.get(&rule.on);
        let otherwise = self.input.rows.values().filter(|r| {
            let own = r.filing.is_some() || r.sent_back;
            own && m.is_some() && self.merchants.get(&r.id) == m && r.date >= rule.always.since
        });
        (by_year, u32::try_from(otherwise.count()).unwrap_or(u32::MAX))
    }

    fn key_of(&self, r: &Row) -> Option<Key> {
        let text = r.texts.first()?;
        self.input.keys.get(text).cloned().unwrap_or_else(|| merchant::key(text))
    }

    /// "Same shop?": one charge of each other shop whose name is alike, unless he has said no.
    pub fn alike_shops(&self, t: &TransactionId) -> Vec<TransactionId> {
        let found = self.input.rows.get(t).and_then(|r| Some((r, self.key_of(r)?, *self.merchants.get(t)?)));
        let Some((row, mine, m)) = found else { return Vec::new() };
        let of_account = self.input.rows.values().filter(|r| r.account == row.account);
        let keys: Vec<Key> = of_account.filter_map(|r| self.key_of(r)).collect();
        let common = merchant::common(&keys);
        let said = self.input.answers.not_joined.iter();
        let apart = said.flat_map(|[a, b]| {
            let (a, b) = (self.merchants.get(a), self.merchants.get(b));
            [(a, b), (b, a)]
        });
        let mut seen: BTreeSet<u32> = apart.filter(|p| p.0 == Some(&m)).filter_map(|p| p.1.copied()).collect();
        seen.insert(m);
        let mut out = Vec::new();
        for r in self.input.rows.values() {
            let Some(&other) = self.merchants.get(&r.id) else { continue };
            if !seen.contains(&other) && self.key_of(r).is_some_and(|k| merchant::alike(&mine, &k, &common)) {
                seen.insert(other);
                out.push(r.id.clone());
            }
        }
        out
    }

    /// Whether the account, or a card on it, is used for the business at the end of a year.
    fn for_business(&self, a: &AccountId, end: Date) -> bool {
        let answers = &self.input.answers;
        let cards: BTreeSet<Option<&str>> = answers.owned.iter().filter(|o| o.account == *a).map(|o| o.owner.card.as_deref()).collect();
        cards.into_iter().any(|card| {
            let used = answers.owner(a, card, end).and_then(|o| used_for(&o.owner.whose));
            used.is_some_and(|u| u != UsedFor::Personal)
        })
    }

    /// Whether he said the account is only personal on the last day of a year, and no card on it
    /// is used for the business.
    fn only_personal_account(&self, a: &AccountId, end: Date) -> bool {
        !self.for_business(a, end) && only_personal(self.input.answers.owner(a, None, end))
    }

    /// The accounts with a charge or a paper in the year.
    fn accounts_of(&self, y: i32) -> BTreeSet<&AccountId> {
        let rows = self.input.rows.values().filter(|r| r.date.year == y).map(|r| &r.account);
        let papers = self.input.papers.iter().filter(|p| p.first.year <= y && p.last.year >= y).map(|p| &p.account);
        rows.chain(papers).collect()
    }

    pub fn complete(&self, y: i32) -> Complete {
        let mut open = Vec::new();
        let end = Date { year: y, month: 12, day: 31 };
        if self.today <= end {
            open.push(Open::NotOver);
        }
        let unanswered = self.accounts_of(y).into_iter().filter(|a| self.input.answers.owner(a, None, end).is_none());
        open.extend(unanswered.map(|a| Open::Whose(a.clone())));
        for missing in self.cover.missing(y) {
            let (Missing::Days(a, ..) | Missing::Break(a, ..)) = &missing;
            if self.for_business(a, end) {
                open.push(Open::Missing(missing));
            }
        }
        open.extend(self.input.documents.iter().map(|d| Open::Document(d.clone())));
        let papers = open.is_empty();
        let places = self.years.get(&y).into_iter().flat_map(|year| year.places.keys());
        let unsorted = places.filter(|p| matches!(p, Place::NotFiled | Place::Held(_) | Place::Waiting(_)));
        open.extend(unsorted.map(|p| Open::Place(p.clone())));
        Complete { papers, sorted: open.is_empty(), open }
    }

    /// What differs from this ledger in `next`, as `preview` names it.
    #[doc(hidden)]
    pub fn differs(&self, next: &Ledger) -> Vec<Changed> {
        changes(self, next)
    }

    /// For tests: whether two ledgers say the same of every charge and every year.
    #[doc(hidden)]
    pub fn same(&self, other: &Ledger) -> bool {
        let complete = self.years.keys().all(|&y| self.complete(y) == other.complete(y));
        complete && self.stands == other.stands && self.years == other.years && self.input.stale == other.input.stale
    }
}

/// The charges of one year that his workbooks say are costs, on a card he said is only personal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PastDue {
    pub year: i32,
    /// With the category the workbooks give.
    pub charges: Vec<(TransactionId, CategoryId)>,
}

// ---- with the records ----

/// The records and the ledger made of them. The records change only through [`Books::commit`].
pub struct Books {
    model: Model,
    ledger: Ledger,
    changed: Vec<Changed>,
    /// Counts what rebuilt the ledger, so that a caller can tell that nothing has changed since it looked.
    stamp: u64,
}

/// Every reading of the records. Writing needs `Model::commit`, which takes `&mut`: with no
/// `DerefMut`, nothing gets past [`Books::commit`].
impl std::ops::Deref for Books {
    type Target = Model;

    fn deref(&self) -> &Model {
        &self.model
    }
}

impl Books {
    /// For tests only: see [`Model::pretend_reader_version`]. It writes nothing.
    #[doc(hidden)]
    pub fn pretend_reader_version(&mut self, version: u32) {
        self.model.pretend_reader_version(version);
    }
    /// The same: see [`Model::pretend_since`].
    #[doc(hidden)]
    pub fn pretend_since(&mut self, since: fn(&str) -> u32) {
        self.model.pretend_since(since);
    }

    /// # Errors
    /// The records are damaged, or a total is too large.
    pub fn open(m: Model, today: Date) -> Result<Books, QueryError> {
        let ledger = Ledger::new(m.ledger_input()?, today)?;
        Ok(Books { model: m, ledger, changed: Vec::new(), stamp: 0 })
    }

    pub fn model(&self) -> &Model {
        &self.model
    }

    /// A number that is another one each time the records or the workbooks read have changed.
    pub fn stamp(&self) -> u64 {
        self.stamp
    }

    pub fn ledger(&self) -> &Ledger {
        &self.ledger
    }

    pub fn into_model(self) -> Model {
        self.model
    }

    /// What the change would alter, in all years. Nothing is written.
    ///
    /// # Errors
    /// What a commit would be refused with.
    pub fn preview(&self, b: &Built) -> Result<Vec<Changed>, WriteError> {
        let input = self.model.input_after(b, &self.ledger.input)?;
        let next = Ledger::new(input, self.ledger.today).map_err(|e| WriteError::Graph(e.to_string()))?;
        Ok(changes(&self.ledger, &next))
    }

    /// The row number, and what changed. After [`WriteError::Broken`] the records are ahead of
    /// the ledger: open the books again.
    ///
    /// # Errors
    /// As [`Model::commit`].
    pub fn commit(&mut self, b: Built) -> Result<(i64, Vec<Changed>), WriteError> {
        let mut input = self.ledger.input.clone();
        let number = self.model.commit_and_read(b, &mut input)?;
        let next = Ledger::new(input, self.ledger.today).map_err(|_| WriteError::Broken)?;
        let changed = changes(&self.ledger, &next);
        self.ledger = next;
        self.stamp += 1;
        self.changed.clone_from(&changed);
        Ok((number, changed))
    }

    /// What the last commit altered.
    pub fn last_changed(&self) -> &[Changed] {
        &self.changed
    }

    /// Writes the small copy of a row's place again. No figure depends on it.
    ///
    /// # Errors
    /// As [`Model::mend_slot`].
    pub fn mend_slot(&mut self, row: &crate::journal::SlotRow) -> Result<(), crate::journal::Error> {
        self.model.mend_slot(row)
    }

    fn again(&mut self, input: Input, today: Date) -> Result<Vec<Changed>, QueryError> {
        let next = Ledger::new(input, today)?;
        let changed = changes(&self.ledger, &next);
        self.ledger = next;
        self.stamp += 1;
        Ok(changed)
    }

    /// A change of the date.
    ///
    /// # Errors
    /// A total is too large.
    pub fn set_today(&mut self, today: Date) -> Result<Vec<Changed>, QueryError> {
        let input = self.ledger.input.clone();
        self.again(input, today)
    }

    /// The accounts with an open "same account?" question.
    ///
    /// # Errors
    /// A total is too large.
    pub fn set_asked(&mut self, asked: Vec<AccountId>) -> Result<Vec<Changed>, QueryError> {
        let mut input = self.ledger.input.clone();
        input.asked = asked;
        self.again(input, self.ledger.today)
    }

    /// Part E: a stop for a side that no longer passes, or a start for one that passes for the
    /// first time. The worker asks after each commit and commits it with its own click.
    ///
    /// # Errors
    /// As the builders of those answers.
    ///
    /// It never changes an exported year without the question (D24): a start needs `LEARNED_MAY_START`,
    /// which is false, and a stop answers a start that therefore cannot exist; nothing calls it yet.
    pub fn learned_due(&self, year: i32, cx: &mut Context) -> Result<Option<Built>, BuildError> {
        let answers = &self.ledger.input.answers;
        let passes = |business| self.ledger.record(business).passes(answers.certainty);
        let failing: Vec<AnswerId> = answers.files_from_history.iter().filter(|s| !passes(s.business)).map(|s| s.id.clone()).collect();
        if !failing.is_empty() {
            return history_stop(&self.model, &failing, cx).map(Some);
        }
        for business in [false, true] {
            // Asked even while nothing may start, so that the records are read as they will be.
            if !self.model.ever_filed_from_history(business)? && LEARNED_MAY_START && passes(business) {
                let since = Date { year, month: 1, day: 1 };
                return history_change(&self.model, business, since, cx).map(Some);
            }
        }
        Ok(None)
    }

    /// The workbooks read so far for a document: `None` takes its rows away. Nothing but the labels
    /// can change, and no place does.
    ///
    /// # Errors
    /// A total is too large.
    pub fn set_book(&mut self, document: DocumentId, book: Option<Arc<Book>>) -> Result<(), QueryError> {
        let mut input = self.ledger.input.clone();
        match book {
            Some(book) => input.books.insert(document, book),
            None => input.books.remove(&document),
        };
        self.again(input, self.ledger.today).map(|_| ())
    }

    /// The charges that are `Personal` because the card is only personal, whose shop his workbooks
    /// file as a cost, and that were never asked about again: by year, for the years not in
    /// `exported` and not in `Ledger::exported`. His own filing wins (a shop he filed the other way, or has a rule for, is none),
    /// and what he undid, or said is personal, is never due again.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn past_due(&self, exported: &BTreeSet<i32>) -> Result<Vec<PastDue>, QueryError> {
        let l = &self.ledger;
        if l.labels.all().is_empty() {
            return Ok(Vec::new());
        }
        let asked = self.model.asked_again_ever()?;
        // An exported year is never moved, whoever asks: the ledger knows which years they are.
        let exported: BTreeSet<i32> = exported.union(&l.exported).copied().collect();
        let ruled: BTreeSet<u32> = l.input.answers.rules.iter().filter_map(|x| l.merchants.get(&x.on).copied()).collect();
        let mut by_year: BTreeMap<i32, Vec<(TransactionId, CategoryId)>> = BTreeMap::new();
        for (t, stand) in l.stands.iter().filter(|s| !exported.contains(&s.1.year)) {
            // Step 8 made it personal: the answer for the account says so.
            let by_card = stand.pieces.iter().any(|p| matches!((&p.0, &p.2), (Place::Personal, Step::Account(_))));
            if !by_card || asked.contains(t) || l.merchants.get(t).is_some_and(|m| ruled.contains(m)) {
                continue;
            }
            if let Suggestion::Usual { side: history::Side::Business(c), .. } | Suggestion::Once { side: history::Side::Business(c) } =
                l.suggestion(t)
            {
                by_year.entry(stand.year).or_default().push((t.clone(), c));
            }
        }
        Ok(by_year.into_iter().map(|(year, charges)| PastDue { year, charges }).collect())
    }

    /// Everything the export of a year is made of, from one pass over each kind of fact.
    ///
    /// # Errors
    /// The records are damaged, or a total is too large.
    pub fn export_rows(&self, y: i32) -> Result<ExportRows, QueryError> {
        let l = &self.ledger;
        let end = Date { year: y, month: 12, day: 31 };
        let categories = self.model.categories()?;
        let kind_of = |c: &CategoryId| categories.iter().find(|x| x.0 == *c).map_or(CategoryKind::NotCounted, |x| x.2);
        // The pieces, once, and what the records say of the charges they are of: all in one pass each.
        let mut pieces = l.export_pieces(y)?;
        let charges: Vec<TransactionId> = pieces.iter().map(|p| p.charge.clone()).collect::<BTreeSet<_>>().into_iter().collect();
        let splits: Vec<(TransactionId, AnswerId)> =
            l.rows(y).into_iter().filter(|r| matches!(r.filing, Some(Filing::Split(_)))).filter_map(|r| Some((r.id.clone(), r.filed_by.clone()?))).collect();
        let facts = self.model.export_facts(&charges, &splits)?;
        for p in &mut pieces {
            p.on = facts.on.get(&p.charge).cloned().unwrap_or_default();
            p.reason = facts.reasons.get(&p.charge).cloned();
        }
        let complete = l.complete(y);
        let quiet = l.quiet_gaps(y, kind_of);
        let ends: Vec<(AccountId, Date)> = l.cover.list_ends(y).into_iter().filter(|(a, _)| l.for_business(a, end)).collect();
        let papers = self.year_papers(y, &pieces, &facts);
        let accounts = self.year_accounts(y, &pieces, &complete, &quiet, &ends, &papers);
        Ok(ExportRows {
            for_year: y,
            pieces,
            papers,
            accounts,
            year: l.year(y)?,
            totals: l.totals(y, kind_of)?,
            complete,
            categories,
            quiet,
            ends,
            own_return: l.input.answers.own_tax_return,
            last: self.last_export(y)?,
        })
    }

    /// The stored files of a year (section 5.2): those read, whose days touch it or on which a
    /// payment of the workbook or of "Not sorted" stands; and every file that was not read or that
    /// never goes in, since one may belong to the year.
    fn year_papers(&self, y: i32, pieces: &[ExportPiece], facts: &Facts) -> Vec<YearPaper> {
        let l = &self.ledger;
        let end = Date { year: y, month: 12, day: 31 };
        // How many payments of the workbook stand on each file.
        let mut payments: HashMap<&DocumentId, u32> = HashMap::new();
        let mut seen: BTreeSet<&TransactionId> = BTreeSet::new();
        for p in pieces {
            let in_workbook = matches!(p.place, Place::Business(_) | Place::NotFiled | Place::Held(_) | Place::Waiting(_));
            if in_workbook && seen.insert(&p.charge) {
                for (d, _) in &p.on {
                    *payments.entry(d).or_default() += 1;
                }
            }
        }
        let touches = |from: Date, to: Date| from.year <= y && to.year >= y;
        let mut out = Vec::new();
        for s in &facts.stored {
            let count = payments.get(&s.id).copied().unwrap_or(0);
            let number = facts.numbers.get(&s.id).copied();
            let mut paper = YearPaper {
                document: s.id.clone(),
                number,
                name: s.name.clone(),
                group: open::group_of(&s.state, &s.media),
                what: "Not read by HARVEST".to_owned(),
                media: s.media.clone(),
                left_out: None,
                account: None,
                first: None,
                last: None,
                payments: count,
                personal_only: false,
            };
            match &s.state {
                State::In(_) => {
                    let Some(read) = &s.paper else { continue };
                    if !touches(read.from, read.to) && count == 0 {
                        continue;
                    }
                    paper.what = if read.export { "List" } else { "Statement" }.to_owned();
                    paper.account = Some(read.account.clone());
                    (paper.first, paper.last) = (Some(read.from), Some(read.to));
                    paper.personal_only = count == 0 && l.only_personal_account(&read.account, end);
                }
                State::Refused { name, .. } => {
                    paper.left_out = open::left_out_of(name);
                    paper.what = open::what_words(paper.left_out, paper.group).to_owned();
                }
                State::Out(_) => {
                    paper.left_out = s.away;
                    paper.what = open::what_words(paper.left_out, paper.group).to_owned();
                }
                State::Waiting => {}
            }
            out.push(paper);
        }
        out
    }

    /// The accounts a year names, with how they are called and the days that are covered.
    fn year_accounts(&self, y: i32, pieces: &[ExportPiece], complete: &Complete, quiet: &[QuietGap], ends: &[(AccountId, Date)], papers: &[YearPaper]) -> Vec<YearAccount> {
        let l = &self.ledger;
        let end = Date { year: y, month: 12, day: 31 };
        let mut ids: BTreeSet<AccountId> = l.accounts_of(y).into_iter().cloned().collect();
        ids.extend(pieces.iter().filter_map(|p| open::account_of(&p.place)).cloned());
        for open in &complete.open {
            match open {
                Open::Missing(Missing::Days(a, ..) | Missing::Break(a, ..)) | Open::Whose(a) => {
                    ids.insert(a.clone());
                }
                Open::NotOver | Open::Document(_) | Open::Place(_) => {}
            }
        }
        ids.extend(quiet.iter().map(|q| q.account.clone()));
        ids.extend(ends.iter().map(|e| e.0.clone()));
        ids.extend(papers.iter().filter_map(|p| p.account.clone()));
        let ids: Vec<AccountId> = ids.into_iter().collect();
        let labels: HashMap<AccountId, Option<String>> = self.model.account_names().unwrap_or_default().into_iter().collect();
        let of_papers = self.model.accounts_papers(&ids);
        ids.into_iter()
            .zip(of_papers)
            .map(|(account, found)| {
                let kind = found.as_ref().map(|p| p.kind.as_str());
                let name = labels.get(&account).cloned().flatten().unwrap_or_else(|| kind_word(kind).to_owned());
                YearAccount {
                    name,
                    ending: found.and_then(|p| p.ending).unwrap_or_default(),
                    personal_only: l.only_personal_account(&account, end),
                    covered: l.cover.covered(&account, y),
                    account,
                }
            })
            .collect()
    }

    /// The export of a year that is in force with the highest number, with the day it was made on.
    fn last_export(&self, y: i32) -> Result<Option<PastExport>, QueryError> {
        let Some(said) = self.ledger.input.answers.last_export(y) else { return Ok(None) };
        let kept = &said.kept;
        // The name carries the day of his own PC; else the stored time; else none, never made up.
        let day = open::day_of(&kept.workbook_name, self.model.answer_time(&said.id)?.map(|t| t.0));
        let mut figures = Vec::with_capacity(kept.figures.len());
        for f in &kept.figures {
            let of = f.category.clone().map(Of::Category).or_else(|| f.place.as_deref().and_then(PlaceKind::from_name).map(Of::Place));
            let of = of.ok_or(QueryError::Damaged("a figure is of a place that is none"))?;
            figures.push(Figure { of, count: f.count, amount: f.amount });
        }
        Ok(Some(PastExport {
            answer: said.id.clone(),
            year: kept.year,
            number: kept.number,
            day,
            workbook: kept.workbook,
            packet: kept.packet,
            workbook_name: kept.workbook_name.clone(),
            packet_name: kept.packet_name.clone(),
            only_sums: kept.only_sums,
            figures,
        }))
    }

    /// The rows of the workbooks in use, each with its year and what the join said of it. These
    /// carry amounts, so they leave the core only for the check on the maintainer's Mac.
    #[cfg(feature = "check")]
    pub fn past_rows(&self) -> Vec<(past::RowId, i32, crate::read::book::PastRow, past::Joined)> {
        let rows = book_rows(&self.ledger.input);
        let joined = self.ledger.joined.iter().cloned();
        rows.into_iter().zip(joined).map(|(r, j)| (r.id, r.year, r.row.clone(), j)).collect()
    }

    /// The first text of the payments of each merchant, the lowest charge first: for a person to see
    /// which shop a label means. Texts leave the core only for the check.
    #[cfg(feature = "check")]
    pub fn shop_texts(&self) -> BTreeMap<u32, String> {
        let l = &self.ledger;
        let mut first: BTreeMap<u32, (&TransactionId, &str)> = BTreeMap::new();
        for (t, &m) in &l.merchants {
            let Some(text) = l.input.rows.get(t).and_then(|r| r.texts.first()) else { continue };
            let lowest = first.entry(m).or_insert((t, text));
            if t < lowest.0 {
                *lowest = (t, text);
            }
        }
        first.into_iter().map(|(m, (_, text))| (m, text.to_owned())).collect()
    }

    /// For tests: a ledger read from the records from the start. The workbooks are not in the
    /// records: they are the same as the books have.
    ///
    /// # Errors
    /// As [`Books::open`].
    #[doc(hidden)]
    pub fn afresh(&self) -> Result<Ledger, QueryError> {
        let mut input = self.model.ledger_input()?;
        input.books.clone_from(&self.ledger.input.books);
        input.asked.clone_from(&self.ledger.input.asked);
        Ledger::new(input, self.ledger.today)
    }
}
