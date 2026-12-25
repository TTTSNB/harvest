//! The changing commands. Each builds one change, looks at what it would alter in every year, and
//! commits it through [`Books::commit`], the only way in.
use super::*;
use harvest_core::{
    file::{
        days::NoPaper,
        history::Side as Suggested,
        history::Suggestion,
        ledger::{Changed, Place, Step, What},
    },
    model::{
        self, ids::{AnswerId, ClickId, DocumentId, PartyId, TransactionId}, AlwaysUse, Answer, BuildError, Built, CategoryKind,
        Context, Decision, Filing, HeadingTo, Owner, PaidFrom, Role, Undo, Use, UsedFor, Whose, WriteError,
    },
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use super::views::headline;

/// What he says of one account, or one card on it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Owns {
    pub account: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    /// `business`, `personal`, `both` or `other`.
    pub choice: String,
    /// Of the other company or person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PartOf {
    #[serde(flatten)]
    pub used: Used,
    pub amount: String,
}

/// A split in percent of one or more charges, or in amounts of one.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Split {
    /// The business part, in hundredths of a percent: 1 to 9999.
    Percent { percent: u32, category: String },
    Parts(Vec<PartOf>),
}

/// Charges whose suggestion is one use.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Accepted {
    pub charges: Vec<String>,
    pub used: Used,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    /// Suggestions he accepts, several uses in one click.
    Accept { groups: Vec<Accepted> },
    CategoryKind { category: String, kind: String },
    /// How sure HARVEST must be before it files by itself: 90, 95, 99 or 100 (never).
    Certainty { at_least: u8 },
    File { charges: Vec<String>, used: Used, payee: Option<String>, offered: bool },
    /// `payee`: of a check, as with `File`; a business part of a check needs it.
    Split { charges: Vec<String>, split: Split, reason: String, payee: Option<String> },
    Own { accounts: Vec<Owns> },
    OwnReturn { says: bool },
    PaidFrom { charge: String, only_this: bool, to: Vec<String>, not_from: Vec<String> },
    Always { charge: String, used: Used },
    Join { a: String, b: String, same: bool },
    SameMoney { a: String, b: String },
    NotSame { pairs: Vec<[String; 2]> },
    NoStatement { account: String, from: String, to: Option<String> },
    Rename { id: String, name: String },
    Category { name: String, kind: String },
    /// A value that was read wrongly: the amount, signed as the records have it, or the day.
    Correct { charge: String, amount: Option<String>, date: Option<String>, reason: String, turned: bool },
    Undo { click: String },
    Remove { document: String },
    /// "This is that payment": a row only one of two joined lists shows.
    ThatPayment { charge: String, with: String },
    /// Which year each past workbook is; `last`: the one he picked of each year that has two.
    ChooseBooks { books: Vec<BookChoice>, last: Vec<String> },
    /// What the headings of his workbooks mean, with the categories they make: all, or none.
    SetHeadings { headings: Vec<HeadingChoice> },
    /// What to do with payments his workbooks list as costs, on a card he said is only personal.
    SayAgain { year: i32, charges: Vec<String>, ask: bool },
    /// Takes back answers by their own ids, in a later session too.
    TakeBack { answers: Vec<String> },
}

/// The longest name, payee and reason, in characters. The journal keeps what is written for good.
pub const NAME: usize = 80;
pub const PAYEE: usize = 120;
pub const REASON: usize = 500;

fn text_fits(text: &str, most: usize, blank: Code, long: Code) -> Result<(), Code> {
    match text.trim().chars().count() {
        0 => Err(blank),
        n if n > most => Err(long),
        _ => Ok(()),
    }
}

/// What he typed, looked at before anything is built or stored.
fn lengths(ask: &Ask) -> Result<(), Code> {
    let name = |text: &str| text_fits(text, NAME, Code::NameBlank, Code::NameLong);
    match ask {
        Ask::Rename { name: n, .. } | Ask::Category { name: n, .. } => name(n),
        Ask::Own { accounts } => accounts.iter().filter(|o| o.choice == "other").try_for_each(|o| name(o.name.as_deref().unwrap_or_default())),
        Ask::File { payee: Some(payee), .. } => text_fits(payee, PAYEE, Code::Payee, Code::PayeeLong),
        Ask::Split { reason, payee, .. } => {
            text_fits(reason, REASON, Code::ReasonNeeded, Code::ReasonLong)?;
            payee.as_deref().map_or(Ok(()), |p| text_fits(p, PAYEE, Code::Payee, Code::PayeeLong))
        }
        Ask::Correct { reason, .. } => text_fits(reason, REASON, Code::ReasonNeeded, Code::ReasonLong),
        Ask::SetHeadings { headings } => headings.iter().try_for_each(|h| match &h.to {
            Some(Meaning::New(n)) => name(n),
            _ => Ok(()),
        }),
        _ => Ok(()),
    }
}

/// What a changing command answers.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Done {
    /// `id`: of a category that was made.
    Stored {
        click: Option<String>,
        changed: Vec<Change>,
        #[serde(skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    /// Nothing is stored; sent again with `seen`, it is.
    Also { code: Code, changes: Vec<Change>, seen: String },
    /// Nothing is stored: two past workbooks of one year, and no word which is the last. `only_in`:
    /// how many rows each alone has.
    Two { code: Code, only_in: Vec<OnlyIn> },
    Refused {
        code: Code,
        /// The charge that stands in the way.
        #[serde(skip_serializing_if = "Option::is_none")]
        charge: Option<String>,
    },
}

pub fn refused(code: Code) -> Done { Done::Refused { code, charge: None } }

/// The figures he can see that differ.
pub fn figures(changed: &[Changed], names: &Names) -> Vec<Change> {
    let money = |amount: Money| Sum { count: 0, amount: amount.to_string() };
    let beside = |kind| PlaceRef { kind, ..PlaceRef::default() };
    let one = |c: &Changed| {
        let (place, before, after) = match &c.what {
            What::Place(p, a, b) => (place_ref(p, names), Sum::of(*a), Sum::of(*b)),
            What::YouAndBusiness(a, b) => (beside("you_and_business"), money(*a), money(*b)),
            What::OnTheWay(a, b) => (beside("on_the_way"), money(*a), money(*b)),
            What::Complete(..) | What::Notes(_) => return None,
        };
        Some(Change { year: c.year, place, before, after })
    };
    changed.iter().filter_map(one).collect()
}

/// Stands for what he was shown, so that a yes to other figures is none.
fn token(changes: &[Change]) -> String {
    let said = serde_json::to_vec(changes).unwrap_or_default();
    Sha256::digest(said).iter().take(8).map(|b| format!("{b:02x}")).collect()
}

// What the commands cannot bring about, such as a missing reason, is `NotPossible` like the rest.
fn built_code(e: &BuildError) -> Code {
    use BuildError as E;
    match e {
        E::Unknown | E::NoSource => Code::NotThere,
        E::LabelTaken => Code::NameTaken,
        E::NotEqual => Code::NotEqual,
        E::SameFactTwice => Code::SameOne,
        E::SameAccount | E::OtherAccount | E::SameDocument => Code::NotOnePayment,
        E::DatesReversed => Code::DaysReversed,
        E::SplitSum { .. } | E::SplitSign | E::SplitTooFew => Code::SplitSum,
        E::SplitZero => Code::SplitZero,
        E::PayeeNeeded => Code::Payee,
        E::RuleThere => Code::RuleThere,
        E::TooLarge => Code::OutOfRange,
        E::YearOutOfRange => Code::YearOutOfRange,
        E::NothingToUndo => Code::WrongState,
        _ => Code::NotPossible,
    }
}

/// A look ahead writes nothing, so a change it cannot work out leaves the records sound.
pub(super) fn preview_code(e: &WriteError) -> Code {
    match e {
        WriteError::Graph(_) => Code::NotStored,
        e => write_code(e),
    }
}

pub(super) fn write_code(e: &WriteError) -> Code {
    match e {
        WriteError::Journal(e) if e.is_full() => Code::DiskFull,
        WriteError::Rejected(_) => Code::NotStored,
        WriteError::Stale => Code::WrongState,
        _ => Code::Io,
    }
}

fn charge_id(text: &str) -> Result<TransactionId, Done> {
    TransactionId::parse(text).ok_or_else(|| refused(Code::NotThere))
}

fn row<'a>(books: &'a Books, text: &str) -> Result<&'a harvest_core::model::Row, Done> {
    books.ledger().row(&charge_id(text)?).ok_or_else(|| refused(Code::NotThere))
}

fn account_id(text: &str) -> Result<AccountId, Done> {
    AccountId::parse(text).ok_or_else(|| refused(Code::NotThere))
}

fn date(text: &str) -> Result<Date, Done> {
    day_of(text).ok_or_else(|| refused(Code::OutOfRange))
}

fn use_of(used: &Used) -> Result<Use, Done> {
    Ok(match used.used.as_str() {
        "business" => Use::Business(used.category.as_deref().and_then(CategoryId::parse).ok_or_else(|| refused(Code::NotThere))?),
        "personal" => Use::Personal,
        "set_aside" => Use::SetAside,
        "transfer" => Use::Transfer,
        _ => return Err(refused(Code::NotPossible)),
    })
}

fn went_to(used: &Used) -> Result<Option<AccountId>, Done> {
    used.to.first().map(|a| account_id(a)).transpose()
}

fn filing(books: &Books, charge: &str, used: &Used, payee: Option<&str>, offered: bool) -> Result<Answer, Done> {
    let t = row(books, charge)?.id.clone();
    let decision = if used.used == "review" {
        Decision::File(t, Filing::Review)
    } else {
        let filed = use_of(used)?;
        let filing = Filing::Whole(filed.clone());
        if let Some(to) = went_to(used)? {
            Decision::Moved(t, to)
        } else if let Some(payee) = payee {
            Decision::Check(t, filing, payee.to_owned())
        } else if offered {
            let found = books.ledger().suggestion(&t);
            let side = match &found {
                Suggestion::Usual { side, .. } | Suggestion::Once { side } => Some(match side {
                    Suggested::Business(c) => Use::Business(c.clone()),
                    Suggested::Personal => Use::Personal,
                }),
                _ => None,
            };
            let offer = found.offer().filter(|_| side == Some(filed)).ok_or_else(|| refused(Code::SuggestionChanged))?;
            Decision::Offered(t, filing, offer)
        } else {
            Decision::File(t, filing)
        }
    };
    Ok(Answer { decision, reason: None })
}

/// The business part of an amount, half away from zero.
fn share(amount: i64, percent: u32) -> i64 {
    let part = (u128::from(amount.unsigned_abs()) * u128::from(percent) + 5_000) / 10_000;
    i64::try_from(part).unwrap_or(i64::MAX).saturating_mul(amount.signum())
}

fn split_of(books: &Books, charge: &str, split: &Split, reason: &str, payee: Option<&str>) -> Result<Answer, Done> {
    let r = row(books, charge)?;
    let parts = match split {
        Split::Percent { percent, category } => {
            if !(1..=9_999).contains(percent) {
                return Err(refused(Code::OutOfRange));
            }
            let category = CategoryId::parse(category).ok_or_else(|| refused(Code::NotThere))?;
            let whole = r.amount.cents();
            let business = share(whole, *percent);
            let rest = whole.saturating_sub(business);
            if business == 0 || rest == 0 {
                return Err(Done::Refused { code: Code::SplitZero, charge: Some(charge.to_owned()) });
            }
            vec![(Use::Business(category), Money::from_cents(business), None), (Use::Personal, Money::from_cents(rest), None)]
        }
        Split::Parts(parts) => {
            let part = |p: &PartOf| {
                let amount: Money = p.amount.parse().map_err(|_| refused(Code::OutOfRange))?;
                Ok::<_, Done>((use_of(&p.used)?, amount, went_to(&p.used)?))
            };
            parts.iter().map(part).collect::<Result<_, _>>()?
        }
    };
    let decision = match payee {
        Some(payee) => Decision::SplitCheck(r.id.clone(), parts, payee.to_owned()),
        None => Decision::SplitTo(r.id.clone(), parts),
    };
    Ok(Answer { decision, reason: Some(reason.to_owned()) })
}

/// The other company or person of this name, made if there is none. It changes no figure, so it
/// is stored before what he is asked to confirm.
fn party(books: &mut Books, name: &str, cx: &mut Context) -> Result<PartyId, Done> {
    let plain = |s: &str| s.trim().to_lowercase();
    let there = books.ledger().answers().parties.iter().find(|p| p.role == Role::Other && plain(&p.name) == plain(name));
    if let Some(party) = there {
        return Ok(party.id.clone());
    }
    let (id, built) = model::party_change(books, name, cx).map_err(|e| refused(built_code(&e)))?;
    books.commit(built).map_err(|e| refused(write_code(&e)))?;
    Ok(id)
}

fn owners(books: &mut Books, accounts: &[Owns], year: Option<i32>, cx: &mut Context) -> Result<Vec<Answer>, Done> {
    let mut out = Vec::new();
    for owns in accounts {
        let account = account_id(&owns.account)?;
        let whose = match owns.choice.as_str() {
            "business" => Whose::Business(UsedFor::Business),
            "personal" => Whose::Own(UsedFor::Personal),
            "both" => Whose::Own(UsedFor::Both),
            "other" => Whose::Other(party(books, owns.name.as_deref().unwrap_or_default(), cx)?),
            _ => return Err(refused(Code::NotPossible)),
        };
        // A later change holds from 1 January of the year he is sorting; the first for all days.
        let answered = books.ledger().answers().owned.iter().any(|o| o.account == account && o.owner.card == owns.card);
        let since = year.filter(|_| answered).map(|year| Date { year, month: 1, day: 1 });
        out.push(Answer { decision: Decision::Owner(account, Owner { whose, card: owns.card.clone(), since }), reason: None });
    }
    Ok(out)
}

/// A rule with its upper amount, twice the largest charge it covers, and the older ones it takes
/// back: those of the shop from the same day or later.
fn always(books: &Books, charge: &str, used: &Used, year: i32, cx: &mut Context) -> Result<Built, Done> {
    let ledger = books.ledger();
    let r = row(books, charge)?;
    let mut rule = rule_of(used, year).map_err(refused)?;
    if !matches!(rule.used, AlwaysUse::Transfer(_) | AlwaysUse::Review) && !ledger.offers_always(&r.id) {
        return Err(refused(Code::NotOffered));
    }
    let older = ledger.rules_of(&r.id, rule.since);
    let replaces: Vec<_> = older.iter().map(|x| x.id.clone()).collect();
    if let AlwaysUse::Transfer(to) = &mut rule.used {
        for old in &older {
            if let AlwaysUse::Transfer(also) = &old.always.used {
                to.extend(also.iter().cloned());
            }
        }
        to.sort();
        to.dedup();
    }
    let covered = ledger.covered(&r.id, &rule);
    let largest = covered.iter().map(|c| c.2.cents().unsigned_abs()).max().unwrap_or(0).max(r.amount.cents().unsigned_abs());
    let up_to = i64::try_from(largest.saturating_mul(2)).ok().filter(|c| *c > 0).map(Money::from_cents);
    match &mut rule.used {
        AlwaysUse::Business(_, limit) => *limit = up_to,
        AlwaysUse::Personal(limit) | AlwaysUse::SetAside(limit) => *limit = up_to,
        AlwaysUse::Transfer(_) | AlwaysUse::Review => {}
    }
    model::always_change(books, &r.id, &rule, &replaces, cx).map_err(|e| refused(built_code(&e)))
}

/// The lines of the one charge join the other, which keeps its amount.
fn that_payment(books: &Books, charge: &str, with: &str) -> Result<Vec<Answer>, Done> {
    let (a, b) = (row(books, charge)?, row(books, with)?);
    if a.id == b.id {
        return Err(refused(Code::SameOne));
    }
    let lines = books.lines(&a.id).map_err(|_| refused(Code::NotThere))?;
    let pair = |line| Answer { decision: Decision::Pair(line, model::Pair::With(b.id.clone())), reason: None };
    let mut out: Vec<Answer> = lines.into_iter().map(|l| pair(l.0)).collect();
    if a.amount != b.amount {
        // Two amounts for one charge hold it until he says which: that of the one he picked.
        let reason = Some("You said these are one payment.".to_owned());
        out.push(Answer { decision: Decision::Amount(b.id.clone(), b.amount), reason });
    }
    Ok(out)
}

/// The suggestions he accepts. One that has changed, or whose payment is no longer open, refuses
/// all and is named.
fn accepted(books: &Books, groups: &[Accepted]) -> Result<Vec<Answer>, Done> {
    let mut out = Vec::new();
    let mut taken = BTreeSet::new();
    for Accepted { charges, used } in groups {
        // A suggestion is a category or "personal": accepting sends nothing back and moves nothing.
        if used.used == "review" || !used.to.is_empty() {
            return Err(refused(Code::NotPossible));
        }
        for charge in charges {
            let named = |code| Done::Refused { code, charge: Some(charge.clone()) };
            if !taken.insert(charge) {
                return Err(named(Code::SameOne));
            }
            // The list he ticked may be older than the records: a rule, his own hand or a question
            // may have taken the payment since, and what its shop suggests says nothing of that.
            let open = books.ledger().why(&row(books, charge)?.id).iter().all(|piece| piece.0 == Place::NotFiled);
            if !open {
                return Err(named(Code::SuggestionChanged));
            }
            out.push(filing(books, charge, used, None, true).map_err(|done| match done {
                Done::Refused { code, charge: None } => named(code),
                done => done,
            })?);
        }
    }
    Ok(out)
}

fn kind_named(kind: &str) -> Result<CategoryKind, Done> {
    match kind {
        "income" => Ok(CategoryKind::Income),
        "expense" => Ok(CategoryKind::Expense),
        "not_counted" => Ok(CategoryKind::NotCounted),
        _ => Err(refused(Code::NotPossible)),
    }
}

/// The row that counts, where nothing of this one does because that row shows the same money.
fn counted_by(books: &Books, t: &TransactionId) -> Option<TransactionId> {
    let pieces = books.ledger().why(t);
    let with = pieces.iter().find_map(|p| match &p.2 {
        Step::Pair(with) => Some(with.clone()),
        _ => None,
    });
    with.filter(|_| pieces.iter().all(|p| p.0 == Place::Twin))
}

/// A value read wrongly, mended: the amount and the day he gives, in one click.
fn mended(books: &Books, ask: &Ask, now: i64) -> Result<Vec<Answer>, Done> {
    let Ask::Correct { charge, amount, date: day, reason, turned } = ask else { return Err(refused(Code::NotPossible)) };
    let found = row(books, charge)?;
    let t = found.id.clone();
    let said = |decision| Answer { decision, reason: Some(reason.clone()) };
    let amount = amount.as_deref().map(|a| a.parse::<Money>().map_err(|_| refused(Code::OutOfRange))).transpose()?;
    if let Some(amount) = amount {
        // To leave a payment out he has "Not counted again".
        if amount == Money::ZERO {
            return Err(refused(Code::ZeroAmount));
        }
        // Stored here it would change no figure, and he would think it had.
        if let Some(other) = counted_by(books, &t) {
            return Err(Done::Refused { code: Code::CountedElsewhere, charge: Some(other.as_str().to_owned()) });
        }
        if !turned && amount.cents().signum() * found.amount.cents().signum() < 0 {
            return Err(refused(Code::Turned));
        }
    }
    let day = day.as_deref().map(date).transpose()?;
    if day.is_some_and(|d| d.year < 2000 || d > crate::clock::on(now)) {
        return Err(refused(Code::DayNotPossible));
    }
    let amount = amount.map(|a| said(Decision::Amount(t.clone(), a)));
    let day = day.map(|d| said(Decision::Date(t.clone(), d)));
    Ok(amount.into_iter().chain(day).collect())
}

/// A category of another kind moves its money to another headline figure in every year, though no
/// figure of the ledger moves. So the headline figures that differ stand for the change, as what
/// 5.1 asks about and the note tells; of the categories of his own, the count and the net amount.
fn moved_by_kind(books: &Books, ask: &Ask) -> Result<Vec<Change>, Done> {
    let Ask::CategoryKind { category, kind } = ask else { return Ok(Vec::new()) };
    let kind = kind_named(kind)?;
    let id = CategoryId::parse(category).ok_or_else(|| refused(Code::NotThere))?;
    let before = books.categories().map_err(|_| refused(Code::Io))?;
    let mut after = before.clone();
    after.iter_mut().filter(|c| c.0 == id).for_each(|c| c.2 = kind);
    let figures = |year, categories: &[(CategoryId, String, CategoryKind)]| {
        let totals = headline(books.ledger(), year, categories).map_err(refused)?;
        let sum = |count, amount: Money| Sum { count, amount: amount.to_string() };
        let own = totals.own_only;
        let net = Money::from_cents(own.out.cents().saturating_sub(own.into.cents()));
        Ok::<_, Done>([("income", sum(0, totals.income)), ("expenses", sum(0, totals.expenses)), ("own_only", sum(own.count, net))])
    };
    let mut out = Vec::new();
    for year in books.ledger().years() {
        for ((kind, before), (_, after)) in figures(year, &before)?.into_iter().zip(figures(year, &after)?) {
            if before != after {
                out.push(Change { year, place: PlaceRef { kind, ..PlaceRef::default() }, before, after });
            }
        }
    }
    Ok(out)
}

/// The change his command asks for, and the id of what it makes.
fn build(books: &mut Books, ask: &Ask, year: Option<i32>, cx: &mut Context) -> Result<(Built, Option<String>), Done> {
    // The core refuses one charge for two statements' payments on different days.
    let bad = |e: BuildError| match (ask, &e) {
        (Ask::ThatPayment { .. }, BuildError::WouldConflict(_)) => refused(Code::TwoPayments),
        _ => refused(built_code(&e)),
    };
    let sorting = || year.ok_or_else(|| refused(Code::NotPossible));
    let answers: Vec<Answer> = match ask {
        Ask::Accept { groups } => accepted(books, groups)?,
        // The core refuses a number that is not one of the four.
        Ask::Certainty { at_least } => vec![Answer { decision: Decision::Certainty(*at_least), reason: None }],
        Ask::CategoryKind { category, kind } => {
            return Ok((model::kind_change(books, category, kind_named(kind)?).map_err(bad)?, None));
        }
        Ask::File { charges, used, payee, offered } => {
            charges.iter().map(|c| filing(books, c, used, payee.as_deref(), *offered)).collect::<Result<_, _>>()?
        }
        Ask::Split { charges, split, reason, payee } => {
            if matches!(split, Split::Parts(_)) && charges.len() != 1 {
                return Err(refused(Code::NotPossible));
            }
            charges.iter().map(|c| split_of(books, c, split, reason, payee.as_deref())).collect::<Result<_, _>>()?
        }
        Ask::Own { accounts } => owners(books, accounts, year, cx)?,
        Ask::OwnReturn { says } => vec![Answer { decision: Decision::OwnTaxReturn(*says), reason: None }],
        Ask::PaidFrom { charge, only_this, to, not_from } => {
            let r = row(books, charge)?;
            let about = if *only_this { Err(r.id.clone()) } else { Ok(r.account.clone()) };
            let through = r.through.clone().filter(|_| !*only_this);
            let said = PaidFrom { about, through, to: accounts_of(to).map_err(refused)?, not_from: accounts_of(not_from).map_err(refused)? };
            vec![Answer { decision: Decision::PaidFrom(said), reason: None }]
        }
        Ask::Always { charge, used } => return Ok((always(books, charge, used, sorting()?, cx)?, None)),
        Ask::Join { a, b, same } => {
            let (a, b) = (charge_id(a)?, charge_id(b)?);
            let decision = if *same { Decision::Join(a, b) } else { Decision::NotJoined(a, b) };
            vec![Answer { decision, reason: None }]
        }
        Ask::SameMoney { a, b } => vec![Answer { decision: Decision::SameMoney(charge_id(a)?, charge_id(b)?), reason: None }],
        Ask::NotSame { pairs } => {
            let pair = |p: &[String; 2]| {
                Ok::<_, Done>(Answer { decision: Decision::NotSame(charge_id(&p[0])?, charge_id(&p[1])?), reason: None })
            };
            pairs.iter().map(pair).collect::<Result<_, _>>()?
        }
        Ask::NoStatement { account, from, to } => {
            let said = NoPaper { account: account_id(account)?, from: date(from)?, to: to.as_deref().map(date).transpose()? };
            vec![Answer { decision: Decision::NoStatement(said), reason: None }]
        }
        Ask::Rename { id, name } => return Ok((model::rename_change(books, id, name).map_err(bad)?, None)),
        Ask::Category { name, kind } => {
            let (id, built) = model::category_change(books, name, kind_named(kind)?, cx).map_err(bad)?;
            return Ok((built, Some(id.as_str().to_owned())));
        }
        Ask::Undo { click } => {
            let click = ClickId::parse(click).ok_or_else(|| refused(Code::NotThere))?;
            return Ok((model::undo_change(books, Undo::Click(&click), cx).map_err(bad)?, None));
        }
        Ask::Remove { document } => {
            let document = DocumentId::parse(document).ok_or_else(|| refused(Code::NotThere))?;
            let built = model::take_out_change(books, &document, cx);
            return Ok((built.map_err(bad)?, None));
        }
        Ask::Correct { .. } => mended(books, ask, cx.now.0)?,
        Ask::ThatPayment { charge, with } => that_payment(books, charge, with)?,
        // Carried out before this, by `carry_out`.
        Ask::ChooseBooks { .. } | Ask::SetHeadings { .. } | Ask::SayAgain { .. } => return Err(refused(Code::NotPossible)),
        Ask::TakeBack { answers } => {
            let answer = |a: &String| AnswerId::parse(a).ok_or_else(|| refused(Code::NotThere));
            let found: Vec<AnswerId> = answers.iter().map(answer).collect::<Result<_, _>>()?;
            return Ok((model::undo_change(books, Undo::Answers(&found), cx).map_err(bad)?, None));
        }
    };
    if answers.is_empty() {
        return Err(refused(Code::NotPossible));
    }
    Ok((model::answer_change(books, &answers, cx).map_err(bad)?, None))
}

/// Carries out a command. A change of the figures of a year he has begun, other than the one he is
/// sorting, is stored only when `seen` says he has read that very change.
pub fn change(books: &mut Books, ask: &Ask, year: Option<i32>, seen: Option<&str>, now: i64) -> Done {
    let mut mint = model::Random;
    let mut cx = Context { now: model::lit::Time(now), mint: &mut mint };
    match carry_out(books, ask, year, seen, &mut cx) {
        Ok(done) | Err(done) => done,
    }
}

/// What to ask him before this change is stored: it moves a figure of a year he has begun (D24),
/// other than the one he is sorting, and `seen` does not say he has read how. With no year sent,
/// every begun year counts. Asked before the change, so a filing it takes back still begins one.
pub fn asks_first(books: &Books, built: &Built, year: Option<i32>, seen: Option<&str>) -> Result<Option<Done>, Done> {
    asks_of(books, built, &[], year, seen)
}

/// `moved`: what changes in the years beside the figures of the ledger, such as a category's kind.
fn asks_of(books: &Books, built: &Built, moved: &[Change], year: Option<i32>, seen: Option<&str>) -> Result<Option<Done>, Done> {
    let other_year = |y: &i32| Some(*y) != year && books.ledger().begun(*y);
    if !books.ledger().years().iter().any(other_year) {
        return Ok(None);
    }
    let would = books.preview(built).map_err(|e| refused(preview_code(&e)))?;
    let names = Names::of(books).map_err(refused)?;
    let mut other = figures(&would, &names);
    other.extend(moved.iter().cloned());
    // Every other change is told afterwards.
    other.retain(|c| other_year(&c.year));
    let shown = token(&other);
    let ask = !other.is_empty() && seen != Some(shown.as_str());
    Ok(ask.then_some(Done::Also { code: Code::AlsoChanges, changes: other, seen: shown }))
}

/// Stores what was built, and says what moved in every year.
fn store(books: &mut Books, built: Built, moved: Vec<Change>, id: Option<String>) -> Result<Done, Done> {
    let click = built.click().map(|c| c.as_str().to_owned());
    let (_, changed) = books.commit(built).map_err(|e| refused(write_code(&e)))?;
    let names = Names::of(books).map_err(refused)?;
    let mut changed = figures(&changed, &names);
    changed.extend(moved);
    Ok(Done::Stored { click, changed, id })
}

/// Ids that rise one by one from a random start, for the answers of one click that must keep their order.
struct Rising(Option<u128>);

impl model::Mint for Rising {
    fn id(&mut self) -> Result<[u8; 16], harvest_core::journal::Error> {
        let next = match self.0 {
            Some(last) => last + 1,
            // Room above the start for any click.
            None => u128::from_be_bytes(model::Random.id()?) >> 1,
        };
        self.0 = Some(next);
        Ok(next.to_be_bytes())
    }
}

/// The year each workbook is. Two workbooks of one year are asked about, and stored only once he has
/// said which is the last: its answer is the last of the click, with ids that rise, so that it is the
/// one in use.
fn choose_books(books: &mut Books, choices: &[BookChoice], last: &[String], now: model::lit::Time) -> Result<Done, Done> {
    // Nothing twice in one click: which of two words about one workbook stands is not told.
    let distinct: BTreeSet<&String> = choices.iter().map(|c| &c.document).collect();
    if distinct.len() != choices.len() {
        return Err(refused(Code::NotPossible));
    }
    let mut wanted: Vec<(DocumentId, Option<i32>)> = Vec::new();
    for choice in choices {
        let document = DocumentId::parse(&choice.document).filter(|d| is_a_workbook(books, d)).ok_or_else(|| refused(Code::NotThere))?;
        wanted.push((document, choice.year));
    }
    let last: Vec<DocumentId> = last.iter().map(|d| DocumentId::parse(d).ok_or_else(|| refused(Code::NotThere))).collect::<Result<_, _>>()?;
    let said = said_of(books);
    let (mut asked, mut lasts): (Vec<OnlyIn>, Vec<(DocumentId, i32)>) = (Vec::new(), Vec::new());
    let years: BTreeSet<i32> = wanted.iter().filter_map(|w| w.1).collect();
    for year in years {
        // The other workbooks his earlier word gives this year.
        let mut of_year: Vec<DocumentId> = wanted.iter().filter(|w| w.1 == Some(year)).map(|w| w.0.clone()).collect();
        let before = said.iter().filter(|(d, y)| **y == Some(year) && !wanted.iter().any(|w| w.0 == **d) && is_a_workbook(books, d));
        of_year.extend(before.map(|(d, _)| d.clone()));
        if of_year.len() < 2 {
            continue;
        }
        let picked: Vec<&DocumentId> = of_year.iter().filter(|d| last.contains(d)).collect();
        match picked.as_slice() {
            [one] => lasts.push(((*one).clone(), year)),
            _ => asked.extend(only_in(books, year, &of_year)),
        }
    }
    if !asked.is_empty() {
        return Err(Done::Two { code: Code::TwoOfAYear, only_in: asked });
    }
    let said = |decision| Answer { decision, reason: None };
    let mut answers: Vec<Answer> = wanted.iter().filter(|w| !lasts.iter().any(|l| l.0 == w.0)).map(|w| said(Decision::PastBook(w.0.clone(), w.1))).collect();
    answers.extend(lasts.iter().map(|(d, y)| said(Decision::PastBook(d.clone(), Some(*y)))));
    let mut mint = Rising(None);
    let mut cx = Context { now, mint: &mut mint };
    let built = model::answer_change(books, &answers, &mut cx).map_err(|e| refused(built_code(&e)))?;
    store(books, built, Vec::new(), None)
}

/// What each heading of the screen means, and the new categories that makes, in one change.
fn set_headings(books: &mut Books, headings: &[HeadingChoice], cx: &mut Context) -> Result<Done, Done> {
    let distinct: BTreeSet<&String> = headings.iter().map(|h| &h.heading).collect();
    if distinct.len() != headings.len() {
        return Err(refused(Code::NotPossible));
    }
    let mut list = Vec::new();
    for h in headings {
        let key = heading_by_key(books, &h.heading).ok_or_else(|| refused(Code::NotThere))?;
        let to = match &h.to {
            None => HeadingTo::NoCost,
            Some(Meaning::New(name)) => HeadingTo::New(name.clone()),
            Some(Meaning::Category(id)) => HeadingTo::Existing(CategoryId::parse(id).ok_or_else(|| refused(Code::NotThere))?),
        };
        list.push((key, to));
    }
    let built = model::headings_change(books, &list, cx).map_err(|e| refused(built_code(&e)))?;
    store(books, built, Vec::new(), None)
}

/// The figures that putting these charges under "To sort" moves in the years that matter: those he
/// has begun, and `year`, which he is looking at. With what stands for them.
pub(super) fn again_changes(books: &Books, year: i32, charges: &[(TransactionId, CategoryId)]) -> Result<(Vec<Change>, String), Done> {
    let mut mint = model::Random;
    let mut cx = Context { now: model::lit::Time(0), mint: &mut mint };
    let answers: Vec<Answer> = charges.iter().map(|(t, c)| Answer { decision: Decision::AskAgain(t.clone(), Some(c.clone())), reason: None }).collect();
    let built = model::answer_change(books, &answers, &mut cx).map_err(|e| refused(built_code(&e)))?;
    let would = books.preview(&built).map_err(|e| refused(preview_code(&e)))?;
    let names = Names::of(books).map_err(refused)?;
    let mut changes = figures(&would, &names);
    changes.retain(|c| c.year == year || books.ledger().begun(c.year));
    let seen = token(&changes);
    Ok((changes, seen))
}

/// "Put them under To sort", or "They are personal". The first moves figures of a year he has
/// begun or is looking at, so it is stored only once `seen` says he has read exactly these.
fn say_again(books: &mut Books, year: i32, charges: &[String], ask: bool, seen: Option<&str>, cx: &mut Context) -> Result<Done, Done> {
    let ids = charges_of(charges).filter(|c| !c.is_empty()).ok_or_else(|| refused(Code::NotThere))?;
    if ids.iter().collect::<BTreeSet<_>>().len() != ids.len() {
        return Err(refused(Code::NotPossible));
    }
    let due = books.past_due(&BTreeSet::new()).map_err(|_| refused(Code::Io))?;
    let due = due.into_iter().find(|d| d.year == year).ok_or_else(|| refused(Code::SuggestionChanged))?;
    let mut chosen = Vec::new();
    for id in &ids {
        // What is asked about is what is due: another year's, or one already asked, is not.
        chosen.push(due.charges.iter().find(|c| c.0 == *id).cloned().ok_or_else(|| refused(Code::SuggestionChanged))?);
    }
    let answers = |category: fn(CategoryId) -> Option<CategoryId>| -> Vec<Answer> {
        chosen.iter().map(|(t, c)| Answer { decision: Decision::AskAgain(t.clone(), category(c.clone())), reason: None }).collect()
    };
    if !ask {
        let built = model::answer_change(books, &answers(|_| None), cx).map_err(|e| refused(built_code(&e)))?;
        return store(books, built, Vec::new(), None);
    }
    let (changes, shown) = again_changes(books, year, &chosen)?;
    if seen != Some(shown.as_str()) {
        return Ok(Done::Also { code: Code::AlsoChanges, changes, seen: shown });
    }
    let built = model::answer_change(books, &answers(Some), cx).map_err(|e| refused(built_code(&e)))?;
    store(books, built, Vec::new(), None)
}

fn carry_out(books: &mut Books, ask: &Ask, year: Option<i32>, seen: Option<&str>, cx: &mut Context) -> Result<Done, Done> {
    lengths(ask).map_err(refused)?;
    // These move no figure of a year he sorts, and ask nothing of another year first.
    match ask {
        Ask::ChooseBooks { books: choices, last } => return choose_books(books, choices, last, cx.now),
        Ask::SetHeadings { headings } => return set_headings(books, headings, cx),
        Ask::SayAgain { year, charges, ask } => return say_again(books, *year, charges, *ask, seen, cx),
        _ => {}
    }
    let (built, id) = build(books, ask, year, cx)?;
    let moved = moved_by_kind(books, ask)?;
    if let Some(asks) = asks_of(books, &built, &moved, year, seen)? {
        return Ok(asks);
    }
    store(books, built, moved, id)
}
