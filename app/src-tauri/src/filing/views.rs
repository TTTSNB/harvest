//! The reading commands.
use super::*;
use harvest_core::{
    file::{
        days::{Missing, Month},
        history::{Side, Suggestion, Way},
        ledger::{Note, Open, Place, Step, Why},
        todo::Group,
    },
    model::{ids::{DocumentId, TransactionId}, Always, AlwaysUse, CategoryKind, Held, Row, State},
};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

pub fn place_ref(place: &Place, names: &Names) -> PlaceRef {
    let plain = |kind| PlaceRef { kind, ..PlaceRef::default() };
    let account = |kind, a: &AccountId| PlaceRef { kind, id: Some(a.as_str().to_owned()), name: names.account(a), why: None };
    match place {
        Place::Business(c) => PlaceRef { kind: "business", id: Some(c.as_str().to_owned()), name: names.category(c), why: None },
        Place::Personal => plain("personal"),
        Place::SetAside => plain("set_aside"),
        Place::Moved => plain("moved"),
        Place::Twin => plain("twin"),
        Place::OtherBooks => plain("other_books"),
        Place::NotFinal => plain("not_final"),
        Place::Waiting(a) => account("waiting", a),
        Place::NotFiled => plain("not_filed"),
        Place::Held(why) => {
            let (why, of) = match why {
                Why::Model(Held::SourcesDisagree) => ("sources_disagree", None),
                Why::Model(Held::SplitDiffers) => ("split_differs", None),
                Why::Model(Held::NotAnswered) => ("not_answered", None),
                Why::WhichPayment => ("which_payment", None),
                Why::WhichSource => ("which_source", None),
                Why::FiledTwice => ("filed_twice", None),
                Why::FiledButMoved => ("filed_but_moved", None),
                Why::PayOrMoved => ("pay_or_moved", None),
                Why::NotMine => ("not_mine", None),
                Why::NotShown(a) => ("not_shown", Some(a)),
            };
            let mut out = of.map_or_else(|| plain("held"), |a| account("held", a));
            out.why = Some(why);
            out
        }
    }
}

/// A charge as a question shows it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Shown {
    pub id: String,
    pub date: String,
    pub amount: String,
    pub account: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}

fn shown(r: &Row) -> Shown {
    Shown {
        id: r.id.as_str().to_owned(),
        date: day_text(r.date),
        amount: r.amount.to_string(),
        account: r.account.as_str().to_owned(),
        text: r.texts.first().cloned(),
    }
}

fn shown_of(books: &Books, charges: &[TransactionId]) -> Vec<Shown> {
    charges.iter().filter_map(|t| books.ledger().row(t)).map(shown).collect()
}

fn ids(list: &[AccountId]) -> Vec<String> { list.iter().map(|a| a.as_str().to_owned()).collect() }

/// The digits of a paper's words for the account that paid: never the words themselves, which may
/// hold a whole account number.
pub fn ending_of(through: &str) -> Option<String> {
    let words = through.split(|c: char| !c.is_ascii_alphanumeric());
    let digits = words.map(|w| w.trim_start_matches(['X', 'x']));
    let ending = |d: &&str| (4..=6).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit());
    digits.filter(ending).next_back().map(str::to_owned)
}

// ---- year ----

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaceSum { pub place: PlaceRef, pub count: u32, pub amount: String }

/// What keeps a year from being complete.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct OpenRef {
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub place: Option<PlaceRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CategoryRef { pub id: String, pub name: String, pub kind: &'static str }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AccountRef {
    pub id: String,
    pub name: Option<String>,
    pub ending: Option<String>,
    /// The layout of its newest paper.
    pub layout: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct YearView {
    pub year: i32,
    pub places: Vec<PlaceSum>,
    pub you_and_business: String,
    pub on_the_way: String,
    pub share: Option<u8>,
    pub papers: bool,
    pub sorted: bool,
    pub open: Vec<OpenRef>,
    pub categories: Vec<CategoryRef>,
    pub accounts: Vec<AccountRef>,
}

fn known_year(books: &Books, year: i32) -> Result<(), Code> {
    if books.ledger().has_year(year) { Ok(()) } else { Err(Code::EmptyYear) }
}

fn missing_ref(kind: &'static str, account: &AccountId, from: Date, to: Date) -> OpenRef {
    let account = Some(account.as_str().to_owned());
    OpenRef { kind, account, from: Some(day_text(from)), to: Some(day_text(to)), ..OpenRef::default() }
}

fn open_ref(open: &Open, names: &Names) -> OpenRef {
    let plain = |kind| OpenRef { kind, ..OpenRef::default() };
    match open {
        Open::NotOver => plain("not_over"),
        Open::Missing(Missing::Days(a, from, to)) => missing_ref("days", a, *from, *to),
        Open::Missing(Missing::Break(a, from, to)) => missing_ref("break", a, *from, *to),
        Open::Whose(a) => OpenRef { account: Some(a.as_str().to_owned()), ..plain("whose") },
        Open::Document(d) => OpenRef { document: Some(d.as_str().to_owned()), ..plain("document") },
        Open::Place(p) => OpenRef { place: Some(place_ref(p, names)), ..plain("place") },
    }
}

/// # Errors
/// `empty_year`: nothing is of this year.
pub fn year(books: &Books, year: i32) -> Result<YearView, Code> {
    known_year(books, year)?;
    let names = Names::of(books)?;
    let ledger = books.ledger();
    let sums = ledger.year(year).map_err(|_| Code::OutOfRange)?;
    let complete = ledger.complete(year);
    let categories = books.categories().map_err(|_| Code::Io)?;
    let category = |(id, name, kind): (CategoryId, String, CategoryKind)| {
        let kind = match kind {
            CategoryKind::Income => "income",
            CategoryKind::Expense => "expense",
            CategoryKind::NotCounted => "not_counted",
        };
        CategoryRef { id: id.as_str().to_owned(), name, kind }
    };
    let account = |(id, name): &(AccountId, Option<String>)| AccountRef {
        id: id.as_str().to_owned(),
        name: name.clone(),
        ending: books.account_ending(id),
        layout: books.account_papers(id).map(|p| p.kind),
    };
    let place = |(p, sum): (&Place, &(u32, Money))| PlaceSum { place: place_ref(p, &names), count: sum.0, amount: sum.1.to_string() };
    Ok(YearView {
        year,
        places: sums.places.iter().map(place).collect(),
        you_and_business: sums.you_and_business.to_string(),
        on_the_way: sums.on_the_way.to_string(),
        share: sums.share,
        papers: complete.papers,
        sorted: complete.sorted,
        open: complete.open.iter().map(|o| open_ref(o, &names)).collect(),
        accounts: names.accounts.iter().map(account).collect(),
        categories: categories.into_iter().map(category).collect(),
    })
}

// ---- what he is asked ----

/// One question of the list of work. What it has not is empty.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    pub code: Code,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    /// Of a card, or of the number an app paid with.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ending: Option<String>,
    /// The accounts he may pick.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub accounts: Vec<String>,
    /// What the question is about.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub charges: Vec<Shown>,
    /// What it may belong with.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub others: Vec<Shown>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<String>,
}

impl Item {
    pub fn new(code: Code) -> Item {
        Item { code, account: None, ending: None, accounts: Vec::new(), charges: Vec::new(), others: Vec::new(), rules: Vec::new() }
    }
}

/// A way he has filed a shop, and how often.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WayRef {
    pub used: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub times: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggest {
    /// `usual`, `once`, `mixed` or `new`.
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub used: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub times: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ways: Vec<WayRef>,
}

fn side(side: &Side) -> (&'static str, Option<String>) {
    match side {
        Side::Business(c) => ("business", Some(c.as_str().to_owned())),
        Side::Personal => ("personal", None),
    }
}

pub fn suggest(found: &Suggestion) -> Suggest {
    let mut out = Suggest { kind: "new", used: None, category: None, times: None, ways: Vec::new() };
    match found {
        Suggestion::Usual { side: s, times } => {
            let (used, category) = side(s);
            (out.kind, out.used, out.category, out.times) = ("usual", Some(used), category, Some(*times));
        }
        Suggestion::Once { side: s } => {
            let (used, category) = side(s);
            (out.kind, out.used, out.category) = ("once", Some(used), category);
        }
        Suggestion::NoSuggestion(ways) => {
            out.kind = "mixed";
            let way = |(way, times): &(Way, u32)| {
                let (used, category) = match way {
                    Way::Business(c) => ("business", Some(c.as_str().to_owned())),
                    Way::Personal => ("personal", None),
                    Way::SetAside => ("set_aside", None),
                    Way::Split => ("split", None),
                };
                WayRef { used, category, times: *times }
            };
            out.ways = ways.iter().map(way).collect();
        }
        Suggestion::New => {}
    }
    out
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct GroupView {
    /// Each with the money of it that is not sorted.
    pub charges: Vec<Shown>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    pub suggestion: Suggest,
}

fn group(books: &Books, g: &Group) -> GroupView {
    let charge = |(t, money): &(TransactionId, Money)| {
        books.ledger().row(t).map(|r| Shown { amount: money.to_string(), ..shown(r) })
    };
    GroupView { charges: g.charges.iter().filter_map(charge).collect(), card: g.card.clone(), suggestion: suggest(&g.suggestion) }
}

/// One figure of one year, before and after.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change { pub year: i32, pub place: PlaceRef, pub before: Sum, pub after: Sum }

/// A paper filed in the background changed a year it is not of.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Told {
    pub code: Code,
    pub document: String,
    /// What to undo; without one, the paper is taken out.
    pub click: Option<String>,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TodoView {
    pub year: i32,
    /// In the order of section 10: whose accounts, the owner's question, sources, routes.
    pub first: Vec<Item>,
    pub suggested: Vec<GroupView>,
    pub groups: Vec<GroupView>,
    /// Single held charges, checks, rules that differ and papers waited for.
    pub then: Vec<Item>,
    pub also_changed: Vec<Told>,
}

fn whose(account: &AccountId, card: Option<String>) -> Item {
    let code = if card.is_some() { Code::WhoseCard } else { Code::WhoseAccount };
    Item { account: Some(account.as_str().to_owned()), ending: card, ..Item::new(code) }
}

/// The question a held charge asks; none where another screen asks it.
fn held_item(books: &Books, t: &TransactionId) -> Option<Item> {
    let ledger = books.ledger();
    let (place, _, step) = ledger.why(t).into_iter().find(|p| matches!(p.0, Place::Held(_)))?;
    let Place::Held(why) = place else { return None };
    let code = match &why {
        // `may_repeat` among the questions about files.
        Why::Model(Held::NotAnswered) | Why::WhichSource => return None,
        Why::Model(_) => Code::Held,
        Why::WhichPayment => Code::WhichPayment,
        Why::FiledTwice => Code::FiledTwice,
        Why::FiledButMoved => Code::FiledButMoved,
        Why::PayOrMoved => Code::PayOrMoved,
        Why::NotMine => Code::NotMine,
        Why::NotShown(_) => Code::NotShown,
    };
    let mut others = ledger.others(t);
    if let Step::Pair(with) = step {
        if !others.contains(&with) {
            others.push(with);
        }
    }
    let account = match why {
        Why::NotShown(a) => Some(a.as_str().to_owned()),
        _ => None,
    };
    Some(Item { account, charges: shown_of(books, std::slice::from_ref(t)), others: shown_of(books, &others), ..Item::new(code) })
}

/// What the list of work of section 10 does not name: rules that differ, papers waited for and
/// payments no paper will show.
fn beside(books: &Books, year: i32) -> Vec<Item> {
    let ledger = books.ledger();
    let mut waiting: BTreeMap<AccountId, Vec<TransactionId>> = BTreeMap::new();
    let mut no_paper = Vec::new();
    let mut differ: BTreeMap<(String, String), Vec<TransactionId>> = BTreeMap::new();
    for row in ledger.rows(year) {
        for (place, _, step) in ledger.why(&row.id) {
            match (place, step) {
                (Place::Waiting(a), _) => waiting.entry(a).or_default().push(row.id.clone()),
                (Place::NotFiled, Step::Route(_)) => no_paper.push(row.id.clone()),
                _ => {}
            }
        }
        for note in ledger.notes(&row.id) {
            if let Note::RulesDiffer(a, b) = note {
                let pair = (a.as_str().to_owned(), b.as_str().to_owned());
                differ.entry(pair).or_default().push(row.id.clone());
            }
        }
    }
    let mut out: Vec<Item> = differ
        .into_iter()
        .map(|((a, b), charges)| Item { rules: vec![a, b], charges: shown_of(books, &charges), ..Item::new(Code::RulesDiffer) })
        .collect();
    out.extend(waiting.into_iter().map(|(a, charges)| Item {
        account: Some(a.as_str().to_owned()),
        charges: shown_of(books, &charges),
        ..Item::new(Code::WaitingPaper)
    }));
    out.extend(no_paper.iter().map(|t| Item { charges: shown_of(books, std::slice::from_ref(t)), ..Item::new(Code::NoPaper) }));
    out
}

/// # Errors
/// `empty_year`: nothing is of this year.
pub fn todo(books: &Books, year: i32) -> Result<TodoView, Code> {
    known_year(books, year)?;
    let ledger = books.ledger();
    let list = ledger.todo(year);
    let mut first: Vec<Item> = list.whose.into_iter().map(|(a, card)| whose(&a, card)).collect();
    if list.own_return {
        first.push(Item::new(Code::OwnReturn));
    }
    first.extend(list.sources.iter().map(|s| Item {
        account: Some(s.account.as_str().to_owned()),
        ending: s.through.as_deref().and_then(ending_of),
        charges: shown_of(books, &s.charges),
        ..Item::new(Code::WhichSource)
    }));
    first.extend(list.routes.iter().map(|r| Item {
        account: Some(r.account.as_str().to_owned()),
        accounts: ids(&r.to),
        charges: shown_of(books, &r.charges),
        ..Item::new(Code::Route)
    }));
    let mut then: Vec<Item> = Vec::new();
    // Pay or moved is one question for each shop.
    let mut pay: BTreeSet<(AccountId, Option<String>)> = BTreeSet::new();
    for t in &list.held {
        let Some(item) = held_item(books, t) else { continue };
        if item.code == Code::PayOrMoved {
            let Some(row) = ledger.row(t) else { continue };
            let shop = (row.account.clone(), row.texts.first().cloned());
            if !pay.insert(shop) {
                let same = |i: &&mut Item| i.code == Code::PayOrMoved && i.charges.first().is_some_and(|c| {
                    c.account == row.account.as_str() && c.text.as_ref() == row.texts.first()
                });
                if let Some(at) = then.iter_mut().find(same) {
                    at.charges.extend(item.charges);
                    at.others.extend(item.others);
                }
                continue;
            }
        }
        then.push(item);
    }
    then.extend(list.checks.iter().map(|t| Item { charges: shown_of(books, std::slice::from_ref(t)), ..Item::new(Code::Payee) }));
    then.extend(beside(books, year));
    Ok(TodoView {
        year,
        first,
        suggested: list.suggested.iter().map(|g| group(books, g)).collect(),
        groups: list.groups.iter().map(|g| group(books, g)).collect(),
        then,
        also_changed: Vec::new(),
    })
}

/// The list of work with the papers to be told of that are still counted and of this records.
pub fn with_told(books: &Books, mut view: TodoView, told: Vec<Told>) -> TodoView {
    let counted = |t: &Told| {
        let document = DocumentId::parse(&t.document);
        document.is_some_and(|d| matches!(books.document(&d), Ok(State::In(_))))
    };
    view.also_changed = told.into_iter().filter(counted).collect();
    view
}

// ---- transactions ----

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Piece {
    pub place: PlaceRef,
    pub amount: String,
    /// What the place rests on.
    pub step: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub partner: Option<Shown>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub times: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NoteRef {
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub rules: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TxView {
    #[serde(flatten)]
    pub charge: Shown,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub payee: Option<String>,
    pub pieces: Vec<Piece>,
    pub notes: Vec<NoteRef>,
    pub suggestion: Suggest,
    pub offers_always: bool,
}

fn piece(books: &Books, names: &Names, (place, amount, step): (Place, Money, Step)) -> Piece {
    let mut out = Piece { place: place_ref(&place, names), amount: amount.to_string(), step: "nothing", partner: None, answer: None, times: None };
    let answer = |a: &harvest_core::model::ids::AnswerId| Some(a.as_str().to_owned());
    match step {
        Step::Paper => out.step = "paper",
        Step::Pair(t) => (out.step, out.partner) = ("pair", books.ledger().row(&t).map(shown)),
        Step::Route(a) => (out.step, out.answer) = ("route", answer(&a)),
        Step::Filed(a) => (out.step, out.answer) = ("filed", answer(&a)),
        Step::Account(a) => (out.step, out.answer) = ("account", answer(&a)),
        Step::Always(a) => (out.step, out.answer) = ("always", answer(&a)),
        Step::Learned(a, times) => (out.step, out.answer, out.times) = ("learned", answer(&a), Some(times)),
        Step::Nothing => {}
    }
    out
}

fn note(note: Note) -> NoteRef {
    let rule = |kind, a: &harvest_core::model::ids::AnswerId| NoteRef { kind, rules: vec![a.as_str().to_owned()], category: None };
    match note {
        Note::RulesDiffer(a, b) => NoteRef { kind: "rules_differ", rules: vec![a.as_str().to_owned(), b.as_str().to_owned()], category: None },
        Note::AboveLimit(a) => rule("above_limit", &a),
        Note::RuleOnTwin(a) => rule("rule_on_twin", &a),
        Note::CardIsPersonal(c) => NoteRef { kind: "card_is_personal", rules: Vec::new(), category: Some(c.as_str().to_owned()) },
        Note::OtherParty => NoteRef { kind: "other_party", rules: Vec::new(), category: None },
    }
}

/// # Errors
/// `empty_year`: nothing is of this year.
pub fn transactions(books: &Books, year: i32) -> Result<Vec<TxView>, Code> {
    known_year(books, year)?;
    let names = Names::of(books)?;
    let ledger = books.ledger();
    let view = |row: &Row| TxView {
        charge: shown(row),
        card: row.card.clone(),
        payee: row.payee.clone(),
        pieces: ledger.why(&row.id).into_iter().map(|p| piece(books, &names, p)).collect(),
        notes: ledger.notes(&row.id).into_iter().map(note).collect(),
        suggestion: suggest(&ledger.suggestion(&row.id)),
        offers_always: ledger.offers_always(&row.id),
    };
    Ok(ledger.rows(year).into_iter().map(view).collect())
}

// ---- coverage ----

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Months { pub account: String, pub months: Vec<&'static str> }

/// The days of one account that something is to be said of.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ListEnd { pub code: Code, pub account: String, pub day: String }

/// His word that there is no paper.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Said { pub code: Code, pub account: String, pub from: String, pub to: Option<String> }

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Coverage {
    pub year: i32,
    pub accounts: Vec<Months>,
    /// `days` or `break`.
    pub missing: Vec<OpenRef>,
    pub list_ends: Vec<ListEnd>,
    pub said: Vec<Said>,
}

/// # Errors
/// `empty_year`: nothing is of this year.
pub fn coverage(books: &Books, year: i32) -> Result<Coverage, Code> {
    known_year(books, year)?;
    let ledger = books.ledger();
    let cover = ledger.cover();
    let month = |a: &AccountId, m| match cover.month(a, year, m) {
        Month::Covered => "covered",
        Month::Part => "part",
        Month::Gap => "gap",
        Month::NotExpected => "not_expected",
        Month::Later => "later",
    };
    let accounts = books.account_names().map_err(|_| Code::Io)?;
    let of = |(a, _): &(AccountId, Option<String>)| Months {
        account: a.as_str().to_owned(),
        months: (1..=12).map(|m| month(a, m)).collect(),
    };
    let missing = |m: Missing| match m {
        Missing::Days(a, from, to) => missing_ref("days", &a, from, to),
        Missing::Break(a, from, to) => missing_ref("break", &a, from, to),
    };
    let end = |(a, day): (AccountId, Date)| ListEnd { code: Code::ListEnds, account: a.as_str().to_owned(), day: day_text(day) };
    let touches = |from: Date, to: Option<Date>| from.year <= year && to.is_none_or(|to| to.year >= year);
    let said = ledger.answers().no_paper.iter().filter(|n| touches(n.from, n.to)).map(|n| Said {
        code: if n.to.is_some() { Code::NoMorePapers } else { Code::Closed },
        account: n.account.as_str().to_owned(),
        from: day_text(n.from),
        to: n.to.map(day_text),
    });
    Ok(Coverage {
        year,
        accounts: accounts.iter().map(of).collect(),
        missing: cover.missing(year).into_iter().map(missing).collect(),
        list_ends: cover.list_ends(year).into_iter().map(end).collect(),
        said: said.collect(),
    })
}

// ---- rules ----

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct YearSum { pub year: i32, pub count: u32, pub amount: String }

fn year_sums(by_year: BTreeMap<i32, (u32, Money)>) -> Vec<YearSum> {
    let sum = |(year, sum)| {
        let Sum { count, amount } = Sum::of(sum);
        YearSum { year, count, amount }
    };
    by_year.into_iter().map(sum).collect()
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RuleView {
    /// What an undo of the rule names.
    pub answer: String,
    pub charge: String,
    pub text: Option<String>,
    pub used: &'static str,
    pub category: Option<String>,
    pub up_to: Option<String>,
    pub since: String,
    pub to: Vec<String>,
    pub filed: Vec<YearSum>,
    /// Charges of the shop that he filed himself from the rule's first day.
    pub otherwise: u32,
}

/// # Errors
/// The records are damaged.
pub fn rules(books: &Books) -> Result<Vec<RuleView>, Code> {
    let ledger = books.ledger();
    let mut out = Vec::new();
    for rule in &ledger.answers().rules {
        let (used, category, up_to, to) = match &rule.always.used {
            AlwaysUse::Business(c, up_to) => ("business", Some(c.as_str().to_owned()), *up_to, Vec::new()),
            AlwaysUse::Personal(up_to) => ("personal", None, *up_to, Vec::new()),
            AlwaysUse::SetAside(up_to) => ("set_aside", None, *up_to, Vec::new()),
            AlwaysUse::Transfer(to) => ("transfer", None, None, ids(to)),
            AlwaysUse::Review => ("review", None, None, Vec::new()),
        };
        // The paper of its charge may be out; the rule stays.
        let text = match ledger.row(&rule.on) {
            Some(row) => row.texts.first().cloned(),
            None => books.on_charge(&rule.on).map_err(|_| Code::Io)?.and_then(|c| c.texts.first().cloned()),
        };
        let (by_year, otherwise) = ledger.ruled(rule);
        out.push(RuleView {
            answer: rule.id.as_str().to_owned(),
            charge: rule.on.as_str().to_owned(),
            text,
            used,
            category,
            up_to: up_to.map(|m| m.to_string()),
            since: day_text(rule.always.since),
            to,
            filed: year_sums(by_year),
            otherwise,
        });
    }
    Ok(out)
}

// ---- would ----

/// What he would file a shop as.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct Used {
    /// `business`, `personal`, `set_aside`, `transfer` or `review`.
    pub used: String,
    pub category: Option<String>,
    /// For moved money: the accounts, one for a filing.
    #[serde(default)]
    pub to: Vec<String>,
}

pub fn accounts_of(list: &[String]) -> Result<Vec<AccountId>, Code> {
    list.iter().map(|a| AccountId::parse(a).ok_or(Code::NotThere)).collect()
}

/// The rule of section 7, from 1 January of the year he is sorting, without its upper amount.
pub fn rule_of(used: &Used, year: i32) -> Result<Always, Code> {
    let of = match used.used.as_str() {
        "business" => AlwaysUse::Business(used.category.as_deref().and_then(CategoryId::parse).ok_or(Code::NotThere)?, None),
        "personal" => AlwaysUse::Personal(None),
        "set_aside" => AlwaysUse::SetAside(None),
        "transfer" => AlwaysUse::Transfer(accounts_of(&used.to)?),
        "review" => AlwaysUse::Review,
        _ => return Err(Code::WrongState),
    };
    if !(1900..=2999).contains(&year) {
        return Err(Code::OutOfRange);
    }
    Ok(Always { used: of, since: Date { year, month: 1, day: 1 } })
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Would {
    pub years: Vec<YearSum>,
    pub offered: bool,
    /// "Are these the same shop?", asked only beside what he is doing with one of the two.
    pub same_shop: Vec<Item>,
}

/// # Errors
/// The charge or a thing it names is not there.
pub fn would(books: &Books, charge: &str, used: &Used, year: i32) -> Result<Would, Code> {
    let t = TransactionId::parse(charge).ok_or(Code::NotThere)?;
    let ledger = books.ledger();
    let row = ledger.row(&t).ok_or(Code::NotThere)?;
    let rule = rule_of(used, year)?;
    let same = |other: TransactionId| Item {
        charges: vec![shown(row)],
        others: shown_of(books, std::slice::from_ref(&other)),
        ..Item::new(Code::SameShop)
    };
    Ok(Would {
        years: year_sums(ledger.would(&t, &rule)),
        offered: matches!(rule.used, AlwaysUse::Transfer(_)) || ledger.offers_always(&t),
        same_shop: ledger.alike_shops(&t).into_iter().map(same).collect(),
    })
}
