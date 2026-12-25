//! The reading commands.
use super::*;
use harvest_core::{
    file::{
        days::{Missing, Month},
        history::{Side, Suggestion, Way},
        ledger::{Ledger, Note, Open, Place, Step, Totals, Why},
        todo::{AppText, Asking, Group, Todo},
    },
    model::{ids::{DocumentId, TransactionId}, Always, AlwaysUse, CategoryKind, Filing, Held, Row, Standing, State, Use, UsedFor, Whose},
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
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub text: Option<String>,
    /// How he has filed it, also where it does not stand so.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub filed: Option<FiledAs>,
    /// What the page says above the choices: that the other party may be this payment's. Only the
    /// lists of work fill it; a payment's own view (`TxView`) has all its notes in its own field.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub notes: Vec<NoteRef>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FiledPart {
    pub used: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    pub amount: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FiledAs {
    /// `business`, `personal`, `transfer`, `set_aside`, `review` or `split`.
    pub used: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<FiledPart>,
}

fn used_word(used: &Use) -> (&'static str, Option<String>) {
    match used {
        Use::Business(c) => ("business", Some(c.as_str().to_owned())),
        Use::Personal => ("personal", None),
        Use::Transfer => ("transfer", None),
        Use::SetAside => ("set_aside", None),
    }
}

pub fn filed_as(filing: &Filing) -> FiledAs {
    let plain = |used, category| FiledAs { used, category, parts: Vec::new() };
    match filing {
        Filing::Whole(used) => {
            let (used, category) = used_word(used);
            plain(used, category)
        }
        Filing::Review => plain("review", None),
        Filing::Split(parts) => {
            let part = |(used, amount): &(Use, Money)| {
                let (used, category) = used_word(used);
                FiledPart { used, category, amount: amount.to_string() }
            };
            FiledAs { used: "split", category: None, parts: parts.iter().map(part).collect() }
        }
    }
}

pub(super) fn shown(r: &Row) -> Shown {
    Shown {
        id: r.id.as_str().to_owned(),
        date: day_text(r.date),
        amount: r.amount.to_string(),
        account: r.account.as_str().to_owned(),
        text: r.texts.first().cloned(),
        filed: r.filing.as_ref().map(filed_as),
        notes: Vec::new(),
    }
}

/// A payment of a list of work: with the note that the other party may be its. Every place that
/// sends this note sends it through `note`, so that it has one shape.
fn shown_in(ledger: &Ledger, r: &Row) -> Shown {
    let others = ledger.notes(&r.id).into_iter().filter(|n| matches!(n, Note::OtherParty | Note::PerhapsOtherParty(_)));
    Shown { notes: others.map(note).collect(), ..shown(r) }
}

fn shown_of(ledger: &Ledger, charges: &[TransactionId]) -> Vec<Shown> {
    charges.iter().filter_map(|t| ledger.row(t)).map(|r| shown_in(ledger, r)).collect()
}

fn ids(list: &[AccountId]) -> Vec<String> { list.iter().map(|a| a.as_str().to_owned()).collect() }

/// The digits of a paper's words for the account that paid: never the words themselves, which may
/// hold a whole account number.
pub fn ending_of(through: &str) -> Option<String> {
    let words = through.split(|c: char| !c.is_ascii_alphanumeric());
    let mut digits = words.map(|w| w.trim_start_matches(['X', 'x']));
    let ending = |d: &&str| (4..=6).contains(&d.len()) && d.bytes().all(|b| b.is_ascii_digit());
    digits.rfind(ending).map(str::to_owned)
}

// ---- year ----

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PlaceSum { pub place: PlaceRef, pub count: u32, pub amount: String }

/// Money out and money in, never netted. No signs.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct OutIn { pub count: u32, pub out: String, pub into: String }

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
    /// What is not filed, held or waiting.
    pub open_sum: OutIn,
    /// The business places by the kind of their category, refunds taken off.
    pub income: String,
    pub expenses: String,
    /// The day (`YYYY-MM-DD`) of the last export of the year that is in force; none if there is none, or it was taken back.
    pub exported: Option<String>,
    /// The same for categories that are only for his own overview.
    pub own_only: OutIn,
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

pub(super) fn open_ref(open: &Open, names: &Names) -> OpenRef {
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

/// The headline figures of a year, by the kinds of these categories.
///
/// # Errors
/// `io`: money of the year is in a category that is not among them. It would leave every figure,
/// or land in another, without a word.
pub(super) fn headline(ledger: &Ledger, year: i32, categories: &[(CategoryId, String, CategoryKind)]) -> Result<Totals, Code> {
    let of = |c: &CategoryId| categories.iter().find(|x| x.0 == *c);
    let places = ledger.year(year).map_err(|_| Code::OutOfRange)?.places;
    if places.keys().any(|p| matches!(p, Place::Business(c) if of(c).is_none())) {
        return Err(Code::Io);
    }
    ledger.totals(year, |c| of(c).map_or(CategoryKind::NotCounted, |x| x.2)).map_err(|_| Code::OutOfRange)
}

/// # Errors
/// `empty_year`: nothing is of this year.
/// The day of the last export of a year that is in force: the day its name carries, else the day it was stored.
fn exported_day(books: &Books, year: i32) -> Option<String> {
    let said = books.ledger().answers().last_export(year)?;
    let stored = books.model().answer_time(&said.id).ok().flatten().map(|t| t.0);
    harvest_core::export::open::day_of(&said.kept.workbook_name, stored).map(super::day_text)
}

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
    let ids: Vec<AccountId> = names.accounts.iter().map(|a| a.0.clone()).collect();
    let account = |((id, name), papers): (&(AccountId, Option<String>), Option<harvest_core::model::AccountPapers>)| AccountRef {
        id: id.as_str().to_owned(),
        name: name.clone(),
        ending: papers.as_ref().and_then(|p| p.ending.clone()),
        layout: papers.map(|p| p.kind),
    };
    let place = |(p, sum): (&Place, &(u32, Money))| PlaceSum { place: place_ref(p, &names), count: sum.0, amount: sum.1.to_string() };
    let totals = headline(ledger, year, &categories)?;
    let apart = |o: harvest_core::file::ledger::OutIn| OutIn { count: o.count, out: o.out.to_string(), into: o.into.to_string() };
    Ok(YearView {
        year,
        places: sums.places.iter().map(place).collect(),
        you_and_business: sums.you_and_business.to_string(),
        on_the_way: sums.on_the_way.to_string(),
        open_sum: apart(totals.open),
        income: totals.income.to_string(),
        expenses: totals.expenses.to_string(),
        exported: exported_day(books, year),
        own_only: apart(totals.own_only),
        share: sums.share,
        papers: complete.papers,
        sorted: complete.sorted,
        open: complete.open.iter().map(|o| open_ref(o, &names)).collect(),
        accounts: names.accounts.iter().zip(books.accounts_papers(&ids)).map(account).collect(),
        categories: categories.into_iter().map(category).collect(),
    })
}

// ---- what he is asked ----

/// How many payments of a year, for the questions about whose an account or card is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct YearCount {
    pub year: i32,
    pub count: u32,
}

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
    /// Smaller rows that may be the bank's part of a payment (`not_shown`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub parts: Vec<Shown>,
    /// The file that asks (`file_question`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    /// The year whose list asks (`waiting_answer`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub year: Option<i32>,
    /// Each open pair of a route, for "No" (`not_same`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub pairs: Vec<Vec<Shown>>,
    /// A `not_shown` that rests on a route: his rule says the account was paid.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub by_rule: bool,
    /// The word for why a charge is held, as `PlaceRef.why`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub why: Option<&'static str>,
    /// Of `whose_account` and `whose_card`: how many payments the answer decides about in each year,
    /// the oldest first, years without any left out. A card's payments are not counted again under
    /// its account.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub per_year: Vec<YearCount>,
}

impl Item {
    pub fn new(code: Code) -> Item {
        Item { code, account: None, ending: None, accounts: Vec::new(), charges: Vec::new(), others: Vec::new(), rules: Vec::new(), parts: Vec::new(), document: None, year: None, pairs: Vec::new(), by_rule: false, why: None, per_year: Vec::new() }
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

fn group(ledger: &Ledger, g: &Group) -> GroupView {
    let charge = |(t, money): &(TransactionId, Money)| {
        ledger.row(t).map(|r| Shown { amount: money.to_string(), ..shown_in(ledger, r) })
    };
    GroupView { charges: g.charges.iter().filter_map(charge).collect(), card: g.card.clone(), suggestion: suggest(&g.suggestion) }
}

/// One figure of one year, before and after.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change { pub year: i32, pub place: PlaceRef, pub before: Sum, pub after: Sum }

/// Why figures moved without a click of his. A new day is not among them: where a payment stands
/// does not rest on the day, only which statements count as missing does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause { File, Account, Workbook }

/// The two accounts asked about, and how many of their payments wait for his answer.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Because {
    pub account: String,
    pub other: String,
    pub count: u32,
}

/// Payments his workbooks list as costs, put under "To sort" in a year he has not begun.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Moved {
    pub year: i32,
    pub count: u32,
    /// The payments, so that an undo can be told from what still stands. Never sent.
    #[serde(skip)]
    pub charges: Vec<String>,
}

/// Figures that moved without a click of his: a paper filed in the background changed a year it is
/// not of, HARVEST came to ask whether two accounts are the same, or his workbooks said that
/// payments of a year he has not begun are costs.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Told {
    pub code: Code,
    pub why: Cause,
    /// The paper, for `file`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document: Option<String>,
    /// What to undo; without one, the paper is taken out.
    pub click: Option<String>,
    pub changes: Vec<Change>,
    /// For `account`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub because: Option<Because>,
    /// For `workbook`: the paper is the workbook that gave most of them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub moved: Option<Moved>,
}

/// "Is this how payments from {app} are called at {account}?", asked once for each app, bank
/// account and carrier. "Yes" is `same_money` of the two rows of the example, "no" `not_same` of
/// them, "none of these" `not_same` of every pair.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppName {
    pub code: Code,
    /// The app's account and the bank's.
    pub app: String,
    pub account: String,
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub carrier: String,
    pub example: Vec<Shown>,
    /// Each pair that could be asked, the app's row first; the first is the example.
    pub pairs: Vec<[Shown; 2]>,
    /// At most so many held charges the answer frees; none of them is asked elsewhere.
    pub frees: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TodoView {
    pub year: i32,
    /// Asked after the sources and before the routes, the one that frees most first.
    pub app_names: Vec<AppName>,
    /// In the order of section 10: whose accounts, the owner's question, sources, routes.
    pub first: Vec<Item>,
    pub suggested: Vec<GroupView>,
    pub groups: Vec<GroupView>,
    /// Single held charges, checks, rules that differ and papers waited for.
    pub then: Vec<Item>,
    pub also_changed: Vec<Told>,
}

fn year_counts(found: &[(i32, u32)]) -> Vec<YearCount> {
    found.iter().map(|&(year, count)| YearCount { year, count }).collect()
}

/// To each question about whose an account or card is: what the answer decides about, in each year.
fn reach_of(ledger: &Ledger, items: &mut [Item]) {
    let mut at: Vec<&mut Item> = items.iter_mut().filter(|i| matches!(i.code, Code::WhoseAccount | Code::WhoseCard)).collect();
    let asked: Vec<_> = at.iter().filter_map(|i| Some((AccountId::parse(i.account.as_deref()?)?, i.ending.clone(), None))).collect();
    for (item, found) in at.iter_mut().zip(ledger.reach(&asked)) {
        item.per_year = year_counts(&found);
    }
}

fn whose(account: &AccountId, card: Option<String>) -> Item {
    let code = if card.is_some() { Code::WhoseCard } else { Code::WhoseAccount };
    Item { account: Some(account.as_str().to_owned()), ending: card, ..Item::new(code) }
}

/// A row on an app's list: it says who was paid, and its year asks about a pair.
fn behind(row: &Row) -> bool {
    row.through.is_some() || row.layout == "pay-list"
}

/// What one look at the list reads again and again, each found once.
struct Look<'a> {
    ledger: &'a Ledger,
    /// The pairs he has said are not one payment, each both ways round.
    refused: BTreeSet<(&'a TransactionId, &'a TransactionId)>,
    /// The charges an app question frees, and those a source question holds, each with the year.
    freed: BTreeSet<(TransactionId, i32)>,
    sourced: BTreeSet<(TransactionId, i32)>,
    /// The route charges of a year, and the rows on their other side.
    routed: BTreeSet<(TransactionId, i32)>,
    paid: BTreeSet<(TransactionId, i32)>,
}

impl<'a> Look<'a> {
    fn new(ledger: &'a Ledger) -> Self {
        let not_same = ledger.answers().not_same.iter();
        let refused = not_same.flat_map(|[a, b]| [(a, b), (b, a)]).collect();
        let none = BTreeSet::new;
        Look { ledger, refused, freed: none(), sourced: none(), routed: none(), paid: none() }
    }

    /// The rows he may still take for this charge.
    fn candidates(&self, t: &TransactionId) -> Vec<TransactionId> {
        self.ledger.others(t).into_iter().filter(|o| !self.refused.contains(&(t, o))).collect()
    }

    /// The questions of the years, all taken in before any row is looked up.
    fn take(&mut self, lists: &BTreeMap<i32, Asking>) {
        for (&y, list) in lists {
            // Only what can be shown holds a row.
            let apps = list.apps.iter().filter(|q| named_by(self.ledger, q).is_some());
            self.freed.extend(apps.flat_map(|q| &q.frees).map(|t| (t.clone(), y)));
            self.sourced.extend(list.sources.iter().flat_map(|s| &s.charges).map(|t| (t.clone(), y)));
        }
        for (&y, list) in lists {
            for c in list.routes.iter().flat_map(|r| &r.charges) {
                self.routed.insert((c.clone(), y));
                // A route that another year's app question has taken its charge from asks nothing.
                if !(y - 1..=y + 1).any(|a| self.freed.contains(&(c.clone(), a))) {
                    let others = self.candidates(c);
                    self.paid.extend(others.into_iter().map(|o| (o, y)));
                }
            }
        }
    }

    /// The year the questions themselves give a charge; none where no question of the years
    /// around it holds it. One that is not held is asked in its own.
    fn held_by(&self, row: &Row) -> Option<i32> {
        let (year, t) = (row.date.year, &row.id);
        if !self.ledger.why(t).iter().any(|p| matches!(p.0, Place::Held(_))) {
            return Some(year);
        }
        let of = |found: &BTreeSet<(TransactionId, i32)>, y: i32| found.contains(&(t.clone(), y));
        let near = [year - 1, year + 1];
        if of(&self.freed, year) || of(&self.sourced, year) {
            return Some(year);
        }
        if let Some(other) = near.into_iter().find(|y| of(&self.freed, *y)) {
            return Some(other);
        }
        if of(&self.routed, year) || of(&self.paid, year) {
            return Some(year);
        }
        near.into_iter().find(|y| of(&self.paid, *y))
    }

    /// The row on the other side of money between the business and his own account, while held.
    fn pay_partner(&self, row: &Row) -> Option<&'a Row> {
        let stands = self.ledger.why(&row.id);
        stands.iter().any(|p| p.0 == Place::Held(Why::PayOrMoved)).then_some(())?;
        stands.into_iter().find_map(|p| match p.2 {
            Step::Pair(with) => self.ledger.row(&with),
            _ => None,
        })
    }

    fn business(&self, row: &Row) -> bool {
        self.ledger.answers().owner(&row.account, None, row.date).is_some_and(|o| matches!(o.owner.whose, Whose::Business(_)))
    }

    /// The year in whose list a charge is asked: it stands under the question whose answer settles
    /// it, which may be of the year before or after.
    fn asked_in(&self, row: &Row) -> i32 {
        let year = row.date.year;
        // His own account's side of money from the business waits for the business row's question.
        if let Some(partner) = self.pay_partner(row).filter(|p| self.business(p) && !self.business(row)) {
            return self.held_by(partner).unwrap_or(partner.date.year);
        }
        if let Some(at) = self.held_by(row) {
            return at;
        }
        // A pair across the turn of the year is asked where the app's row is asked: in its own
        // year, or where a question holds it. Never in two years that wait for each other.
        if !behind(row) && self.ledger.why(&row.id).iter().any(|p| p.0 == Place::Held(Why::WhichPayment)) {
            let found: Vec<&Row> = self.candidates(&row.id).iter().filter_map(|o| self.ledger.row(o)).collect();
            let at = |r: &Row| self.held_by(r).unwrap_or(r.date.year);
            if let Some(first) = found.first() {
                let apps_year = at(first);
                if apps_year != year && found.iter().all(|r| behind(r) && at(r) == apps_year) {
                    return apps_year;
                }
            }
        }
        year
    }
}

/// The word `PlaceRef.why` has for it.
fn why_word(why: &Why) -> Option<&'static str> {
    let names = Names { categories: Vec::new(), accounts: Vec::new() };
    place_ref(&Place::Held(why.clone()), &names).why
}

/// The question a held charge asks; none where another screen asks it.
fn held_item(look: &Look, t: &TransactionId) -> Option<Item> {
    let ledger = look.ledger;
    let (place, _, step) = ledger.why(t).into_iter().find(|p| matches!(p.0, Place::Held(_)))?;
    let Place::Held(why) = place else { return None };
    let word = why_word(&why);
    let code = match &why {
        // `may_repeat` among the questions about files: Documents asks it.
        Why::Model(Held::NotAnswered) => Code::FileQuestion,
        // Asked with the source of the app.
        Why::WhichSource => return None,
        Why::Model(_) => Code::Held,
        Why::WhichPayment => Code::WhichPayment,
        Why::FiledTwice => Code::FiledTwice,
        Why::FiledButMoved => Code::FiledButMoved,
        Why::PayOrMoved => Code::PayOrMoved,
        Why::NotMine => Code::NotMine,
        Why::NotShown(_) => Code::NotShown,
    };
    let by_rule = code == Code::NotShown && matches!(step, Step::Route(_));
    let mut others = ledger.others(t);
    if let Step::Pair(with) = step {
        if !others.contains(&with) {
            others.push(with);
        }
    }
    let mut parts = Vec::new();
    let account = match why {
        Why::NotShown(a) => {
            let (equal, mut smaller) = ledger.not_shown_rows(t);
            others.extend(equal);
            smaller.retain(|o| !look.refused.contains(&(t, o)));
            parts = shown_of(ledger, &smaller);
            Some(a.as_str().to_owned())
        }
        _ => None,
    };
    // A row he has refused is not offered again.
    others.retain(|o| !look.refused.contains(&(t, o)));
    let why = word.filter(|_| code == Code::Held);
    Some(Item { account, parts, by_rule, why, charges: shown_of(ledger, std::slice::from_ref(t)), others: shown_of(ledger, &others), ..Item::new(code) })
}

/// What the list of work of section 10 does not name: rules that differ, papers waited for and
/// payments no paper will show.
fn beside(ledger: &Ledger, year: i32) -> Vec<Item> {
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
        .map(|((a, b), charges)| Item { rules: vec![a, b], charges: shown_of(ledger, &charges), ..Item::new(Code::RulesDiffer) })
        .collect();
    out.extend(waiting.into_iter().map(|(a, charges)| Item {
        account: Some(a.as_str().to_owned()),
        charges: shown_of(ledger, &charges),
        ..Item::new(Code::WaitingPaper)
    }));
    out.extend(no_paper.iter().map(|t| Item { charges: shown_of(ledger, std::slice::from_ref(t)), ..Item::new(Code::NoPaper) }));
    out
}

/// # Errors
/// `empty_year`: nothing is of this year.
pub fn todo(books: &Books, year: i32) -> Result<TodoView, Code> {
    known_year(books, year)?;
    let mut view = todo_of(books.ledger(), year);
    for item in view.then.iter_mut().filter(|i| i.code == Code::FileQuestion) {
        let charge = item.charges.first().and_then(|c| TransactionId::parse(&c.id));
        let lines = charge.and_then(|t| books.lines(&t).ok());
        item.document = lines.and_then(|l| l.first().map(|l| l.1.as_str().to_owned()));
    }
    Ok(view)
}

/// The app's account, the bank's and the carrier; none for a question that cannot be shown.
fn named_by(ledger: &Ledger, asked: &AppText) -> Option<(String, String, String)> {
    let [app, bank] = &asked.example;
    let account_of = |t| ledger.row(t).map(|r| r.account.as_str().to_owned());
    Some((account_of(app)?, account_of(bank)?, ledger.carrier_words(bank)?))
}

fn app_name(ledger: &Ledger, asked: &AppText) -> Option<AppName> {
    let (app, account, carrier) = named_by(ledger, asked)?;
    Some(AppName {
        code: Code::AppName,
        app,
        account,
        carrier,
        example: shown_of(ledger, &asked.example),
        pairs: asked.pairs.iter().filter_map(|[a, b]| Some([shown(ledger.row(a)?), shown(ledger.row(b)?)])).collect(),
        frees: u32::try_from(asked.frees.len()).unwrap_or(u32::MAX),
    })
}

/// The list of work from the ledger alone.
pub fn todo_of(ledger: &Ledger, year: i32) -> TodoView {
    let list: Todo = ledger.todo(year);
    let near = [year - 2, year - 1, year + 1, year + 2];
    let mut lists: BTreeMap<i32, Asking> = near.into_iter().map(|y| (y, ledger.asking(y))).collect();
    lists.insert(year, Asking { sources: list.sources.clone(), apps: list.apps.clone(), routes: list.routes.clone() });
    let mut look = Look::new(ledger);
    look.take(&lists);
    let rows = [year - 1, year, year + 1].map(|y| ledger.rows(y));
    let asked_in_year: BTreeMap<&str, i32> = rows.iter().flatten().map(|r| (r.id.as_str(), look.asked_in(r))).collect();
    let here = |id: &str| asked_in_year.get(id).is_none_or(|y| *y == year);
    let mut first: Vec<Item> = list.whose.into_iter().map(|(a, card)| whose(&a, card)).collect();
    reach_of(ledger, &mut first);
    if list.own_return {
        first.push(Item::new(Code::OwnReturn));
    }
    first.extend(list.sources.iter().map(|s| Item {
        account: Some(s.account.as_str().to_owned()),
        ending: s.through.as_deref().and_then(ending_of),
        charges: shown_of(ledger, &s.charges),
        ..Item::new(Code::WhichSource)
    }));
    first.extend(list.routes.iter().map(|r| {
        // His answer about the route settles the rows on its other side too.
        let other_side: BTreeSet<TransactionId> = r.charges.iter().flat_map(|t| look.candidates(t)).collect();
        Item {
            account: Some(r.account.as_str().to_owned()),
            accounts: ids(&r.to),
            charges: shown_of(ledger, &r.charges),
            others: shown_of(ledger, &other_side.into_iter().collect::<Vec<_>>()),
            ..Item::new(Code::Route)
        }
    }));
    let mut then: Vec<Item> = Vec::new();
    // Pay or moved is one question for each shop and each account its money went to, asked at the
    // business account's rows: the row of his own account that is the other side of each stands in
    // it too, and is not asked again from its own side.
    let mut pay: BTreeSet<(AccountId, Option<String>, Option<String>)> = BTreeSet::new();
    for t in list.held.iter().filter(|t| here(t.as_str())) {
        let Some(mut item) = held_item(&look, t) else { continue };
        if item.code == Code::PayOrMoved {
            let Some(row) = ledger.row(t) else { continue };
            if let Some(partner) = look.pay_partner(row) {
                match (look.business(row), look.business(partner)) {
                    (false, true) => continue,
                    (true, false) => item.charges.push(shown_in(ledger, partner)),
                    _ => {}
                }
            }
            let to = item.others.first().map(|o| o.account.clone());
            let shop = (row.account.clone(), row.texts.first().cloned(), to.clone());
            if !pay.insert(shop) {
                let same = |i: &&mut Item| i.code == Code::PayOrMoved && i.charges.first().is_some_and(|c| {
                    c.account == row.account.as_str() && c.text.as_ref() == row.texts.first()
                }) && i.others.first().map(|o| &o.account) == to.as_ref();
                if let Some(at) = then.iter_mut().find(same) {
                    at.charges.extend(item.charges);
                    at.others.extend(item.others);
                }
                continue;
            }
        }
        then.push(item);
    }
    then.extend(list.checks.iter().map(|t| Item { charges: shown_of(ledger, std::slice::from_ref(t)), ..Item::new(Code::Payee) }));
    then.extend(beside(ledger, year));
    // A charge is asked about in one place: the earlier question keeps it. A question that cannot
    // be built keeps none.
    let mut asked: BTreeSet<String> = BTreeSet::new();
    let mut app_names = Vec::new();
    for question in &list.apps {
        if let Some(built) = app_name(ledger, question) {
            asked.extend(question.frees.iter().map(|t| t.as_str().to_owned()));
            app_names.push(built);
        }
    }
    // What another year asks is not asked here too.
    for item in first.iter_mut().chain(&mut then) {
        let had = !item.charges.is_empty();
        item.charges.retain(|c| here(&c.id));
        if item.code == Code::Route {
            item.others.retain(|c| here(&c.id));
        }
        if had && item.charges.is_empty() {
            item.others.clear();
        }
    }
    first.retain(|i| i.code != Code::Route || !i.charges.is_empty());
    then.retain(|i| !i.charges.is_empty());
    let mut first = once(&mut asked, first);
    for route in first.iter_mut().filter(|i| i.code == Code::Route) {
        route.others.retain(|c| asked.insert(c.id.clone()));
        route.pairs = open_pairs(&look, &route.charges);
    }
    let mut then = once_each(&look, &mut asked, then);
    for row in &rows[1] {
        let at = asked_in_year.get(row.id.as_str()).copied().unwrap_or(year);
        if at != year && asked.insert(row.id.as_str().to_owned()) {
            let others = shown_of(ledger, &look.candidates(&row.id));
            then.push(Item { year: Some(at), charges: vec![shown_in(ledger, row)], others, ..Item::new(Code::WaitingAnswer) });
        }
    }
    let mut unasked = |found: &[Group]| -> Vec<GroupView> {
        let mut views: Vec<GroupView> = found.iter().map(|g| group(ledger, g)).collect();
        views.iter_mut().for_each(|v| v.charges.retain(|c| asked.insert(c.id.clone())));
        views.retain(|v| !v.charges.is_empty());
        views
    };
    let (suggested, groups) = (unasked(&list.suggested), unasked(&list.groups));
    // Another year sends a row here to be asked: nothing it names as waiting may be missing.
    let pairs = app_names.iter().flat_map(|a| &a.pairs).flatten();
    let others = first.iter().chain(&then).filter(|i| matches!(i.code, Code::Route | Code::WhichPayment | Code::PayOrMoved));
    let in_sight: BTreeSet<String> = pairs.chain(others.flat_map(|i| &i.others)).map(|s| s.id.clone()).collect();
    for row in rows[0].iter().chain(&rows[2]) {
        let id = row.id.as_str();
        if asked_in_year.get(id) == Some(&year) && !in_sight.contains(id) && asked.insert(id.to_owned()) {
            then.push(alone(&look, row));
        }
    }
    then.extend(left_over(&look, year, &asked));
    TodoView { year, app_names, first, suggested, groups, then, also_changed: Vec::new() }
}

/// The items without the charges already asked about; one that then has none goes.
fn once(asked: &mut BTreeSet<String>, items: Vec<Item>) -> Vec<Item> {
    let keep = |mut item: Item| {
        let had = !item.charges.is_empty();
        item.charges.retain(|c| asked.insert(c.id.clone()));
        (!had || !item.charges.is_empty()).then_some(item)
    };
    items.into_iter().filter_map(keep).collect()
}

/// Each pair of these charges of a route that is still open, once: "No" is `not_same` of all.
fn open_pairs(look: &Look, charges: &[Shown]) -> Vec<Vec<Shown>> {
    let mut seen = BTreeSet::new();
    let ids = charges.iter().filter_map(|c| TransactionId::parse(&c.id));
    ids.flat_map(|t| look.candidates(&t).into_iter().map(move |o| [t.clone(), o]))
        .filter(|[a, b]| seen.insert((a.min(b).clone(), a.max(b).clone())))
        .map(|pair| shown_of(look.ledger, &pair))
        .collect()
}

/// As `once`, and one pair is one question: where the other row may be nothing but this one, the
/// first of the two keeps it.
fn once_each(look: &Look, asked: &mut BTreeSet<String>, items: Vec<Item>) -> Vec<Item> {
    let mut out = Vec::new();
    for item in items {
        for item in once(asked, vec![item]) {
            if let (Code::WhichPayment, [charge]) = (item.code, item.charges.as_slice()) {
                for other in item.others.iter().filter_map(|o| TransactionId::parse(&o.id)) {
                    let only = look.candidates(&other);
                    let held = look.ledger.why(&other).iter().any(|p| p.0 == Place::Held(Why::WhichPayment));
                    // A row of another year stays with its own list.
                    let here = look.ledger.row(&other).zip(TransactionId::parse(&charge.id)).is_some_and(|(o, c)| {
                        let same_year = look.ledger.row(&c).is_some_and(|c| c.date.year == o.date.year);
                        same_year && only == [c]
                    });
                    if held && here {
                        asked.insert(other.as_str().to_owned());
                    }
                }
            }
            out.push(item);
        }
    }
    out
}

/// The question of a payment that no other question kept: its own where it is held for one, else
/// one that says why it is held, or that the bank gives it no name.
fn alone(look: &Look, row: &Row) -> Item {
    held_item(look, &row.id).unwrap_or_else(|| {
        let why = look.ledger.why(&row.id).into_iter().find_map(|p| match p.0 {
            Place::Held(why) => Some(why),
            _ => None,
        });
        // Held without a question of its own: the papers say which.
        let code = if why.is_some() { Code::Held } else { Code::NoName };
        Item { why: why.as_ref().and_then(why_word), charges: vec![shown_in(look.ledger, row)], ..Item::new(code) }
    })
}

/// Nothing that is not counted may be out of sight: what no question above holds is asked alone.
fn left_over(look: &Look, year: i32, asked: &BTreeSet<String>) -> Vec<Item> {
    let ledger = look.ledger;
    let mut out = Vec::new();
    for row in ledger.rows(year).into_iter().filter(|r| !asked.contains(r.id.as_str())) {
        if ledger.why(&row.id).iter().any(|p| matches!(p.0, Place::Held(_) | Place::NotFiled)) {
            out.push(alone(look, row));
        }
    }
    out
}

/// `left_over` as if nothing had been asked. For tests.
#[cfg(test)]
pub(super) fn all_left_over(ledger: &Ledger, year: i32) -> Vec<Item> {
    left_over(&Look::new(ledger), year, &BTreeSet::new())
}


/// The list of work with what he is to be told: of papers, those still counted and of these records.
pub fn with_told(books: &Books, mut view: TodoView, told: Vec<Told>) -> TodoView {
    let counted = |t: &Told| {
        let counts = |d: &String| DocumentId::parse(d).is_some_and(|d| matches!(books.document(&d), Ok(State::In(_))));
        // What a workbook moved stands while one of its payments is still asked about by it: an Undo takes them back.
        let stands = |m: &Moved| {
            let asked = &books.ledger().answers().ask_again;
            m.charges.iter().any(|c| asked.iter().any(|a| a.by_workbook && a.category.is_some() && a.charge.as_str() == c))
        };
        match &t.moved {
            Some(moved) => stands(moved),
            None => t.document.as_ref().is_none_or(counts),
        }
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
    /// The words for it, where the page has a sentence of its own.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<Code>,
    /// The other's account that may have been paid.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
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

pub(super) fn note(note: Note) -> NoteRef {
    let plain = |kind| NoteRef { kind, rules: Vec::new(), category: None, code: None, account: None };
    let rule = |kind, a: &harvest_core::model::ids::AnswerId| NoteRef { rules: vec![a.as_str().to_owned()], ..plain(kind) };
    match note {
        Note::RulesDiffer(a, b) => NoteRef { rules: vec![a.as_str().to_owned(), b.as_str().to_owned()], ..plain("rules_differ") },
        Note::AboveLimit(a) => rule("above_limit", &a),
        Note::RuleOnTwin(a) => rule("rule_on_twin", &a),
        Note::CardIsPersonal(c) => NoteRef { category: Some(c.as_str().to_owned()), ..plain("card_is_personal") },
        Note::OtherParty => plain("other_party"),
        Note::PerhapsOtherParty(a) => {
            NoteRef { code: Some(Code::OtherPartyPerhaps), account: Some(a.as_str().to_owned()), ..plain("other_party") }
        }
    }
}

/// One payment as Transactions and its own page show it.
pub(super) fn tx_view(books: &Books, names: &Names, row: &Row) -> TxView {
    let ledger = books.ledger();
    TxView {
        charge: shown(row),
        card: row.card.clone(),
        payee: row.payee.clone(),
        pieces: ledger.why(&row.id).into_iter().map(|p| piece(books, names, p)).collect(),
        notes: ledger.notes(&row.id).into_iter().map(note).collect(),
        suggestion: suggest(&ledger.suggestion(&row.id)),
        offers_always: ledger.offers_always(&row.id),
    }
}

/// # Errors
/// `empty_year`: nothing is of this year.
pub fn transactions(books: &Books, year: i32) -> Result<Vec<TxView>, Code> {
    known_year(books, year)?;
    let names = Names::of(books)?;
    let ledger = books.ledger();
    Ok(ledger.rows(year).into_iter().map(|row| tx_view(books, &names, row)).collect())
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
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub text: Option<String>,
    pub used: &'static str,
    pub category: Option<String>,
    pub up_to: Option<String>,
    pub since: String,
    pub to: Vec<String>,
    pub filed: Vec<YearSum>,
    /// Charges of the shop that he filed himself from the rule's first day, however he filed them.
    pub otherwise: u32,
    /// The earlier rule of the shop that files its charges again once this one is removed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub then: Option<Then>,
}

/// What the rule that takes over files.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Then {
    pub used: &'static str,
    pub category: Option<String>,
    pub since: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub to: Vec<String>,
    /// Above this it asks too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub up_to: Option<String>,
}

/// What a rule does, as the page reads it: its use, category, upper amount and accounts.
fn rule_use(used: &AlwaysUse) -> (&'static str, Option<String>, Option<harvest_core::money::Money>, Vec<String>) {
    match used {
        AlwaysUse::Business(c, up_to) => ("business", Some(c.as_str().to_owned()), *up_to, Vec::new()),
        AlwaysUse::Personal(up_to) => ("personal", None, *up_to, Vec::new()),
        AlwaysUse::SetAside(up_to) => ("set_aside", None, *up_to, Vec::new()),
        AlwaysUse::Transfer(to) => ("transfer", None, None, ids(to)),
        AlwaysUse::Review => ("review", None, None, Vec::new()),
    }
}

/// # Errors
/// The records are damaged.
pub fn rules(books: &Books) -> Result<Vec<RuleView>, Code> {
    let ledger = books.ledger();
    let mut out = Vec::new();
    for rule in &ledger.answers().rules {
        let (used, category, up_to, to) = rule_use(&rule.always.used);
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
            then: ledger.takes_over(rule).map(|n| {
                let (used, category, up_to, to) = rule_use(&n.always.used);
                Then { used, category, since: day_text(n.always.since), to, up_to: up_to.map(|m| m.to_string()) }
            }),
        });
    }
    Ok(out)
}

// ---- would ----

/// What he would file a shop as.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Used {
    /// `business`, `personal`, `set_aside`, `transfer` or `review`.
    pub used: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
    /// For moved money: the accounts, one for a filing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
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
        _ => return Err(Code::NotPossible),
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
    /// The rule of his that this one would replace.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub replaces: Option<Replaced>,
}

/// A rule of his, as the sentence "This replaces your rule: always Personal." names it.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Replaced {
    pub used: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub category: Option<String>,
}

fn replaced(used: &AlwaysUse) -> Replaced {
    match used {
        AlwaysUse::Business(c, _) => Replaced { used: "business", category: Some(c.as_str().to_owned()) },
        AlwaysUse::Personal(_) => Replaced { used: "personal", category: None },
        AlwaysUse::SetAside(_) => Replaced { used: "set_aside", category: None },
        AlwaysUse::Transfer(_) => Replaced { used: "transfer", category: None },
        AlwaysUse::Review => Replaced { used: "review", category: None },
    }
}

/// # Errors
/// The charge or a thing it names is not there.
pub fn would(books: &Books, charge: &str, used: &Used, year: i32) -> Result<Would, Code> {
    let t = TransactionId::parse(charge).ok_or(Code::NotThere)?;
    let ledger = books.ledger();
    let row = ledger.row(&t).ok_or(Code::NotThere)?;
    let rule = rule_of(used, year)?;
    let same = |other: TransactionId| Item {
        charges: vec![shown_in(ledger, row)],
        others: shown_of(ledger, std::slice::from_ref(&other)),
        ..Item::new(Code::SameShop)
    };
    Ok(Would {
        years: year_sums(ledger.would(&t, &rule)),
        offered: matches!(rule.used, AlwaysUse::Transfer(_)) || ledger.offers_always(&t),
        same_shop: ledger.alike_shops(&t).into_iter().map(same).collect(),
        replaces: ledger.rules_of(&t, rule.since).into_iter().max_by_key(|r| (r.always.since, r.number)).map(|r| replaced(&r.always.used)),
    })
}

// ---- how sure HARVEST must be ----

/// How sure HARVEST must be before it files by itself (D22), and whether it may begin to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Certainty {
    /// 90, 95, 99, or 100 for "never, only suggest".
    pub at_least: u8,
    pub may_start: bool,
}

/// The one setting: the percentages of the suggest module will read this same number.
pub fn certainty(books: &Books) -> Certainty {
    Certainty { at_least: books.ledger().answers().certainty, may_start: harvest_core::file::ledger::LEARNED_MAY_START }
}

// ---- what he has said ----

/// One answer of his, with the id that takes it back.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct SaidView {
    pub answer: String,
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<String>,
    /// Of an owner: `business`, `personal`, `both` or `other`; of the tax return `yes` or `no`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub choice: Option<&'static str>,
    /// The other company or person.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    /// The charges it is about, those that are still there.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub charges: Vec<Shown>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub to: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub not_from: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<String>,
    /// The click that stored it: what one click stored is taken back together.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub click: Option<String>,
    /// Of an owner: the payments it decides about in each year, as for the question it answered.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub per_year: Vec<YearCount>,
}

fn owned_words(whose: &Whose) -> &'static str {
    match whose {
        Whose::Business(_) => "business",
        Whose::Own(UsedFor::Both) => "both",
        Whose::Own(_) => "personal",
        Whose::Other(_) => "other",
    }
}

/// His answers that hold, but filings (see `transactions`) and rules' figures (see `rules`).
///
/// # Errors
/// The records are damaged.
pub fn answers(books: &Books) -> Result<Vec<SaidView>, Code> {
    let ledger = books.ledger();
    let all = ledger.answers();
    let view = |s: Standing| {
        let about = s.about.as_deref().unwrap_or_default();
        let charges: Vec<TransactionId> = [Some(about), s.with.as_deref()].into_iter().flatten().filter_map(TransactionId::parse).collect();
        let mut out = SaidView {
            answer: s.id.as_str().to_owned(),
            kind: s.kind,
            account: AccountId::parse(about).map(|a| a.as_str().to_owned()),
            charges: shown_of(ledger, &charges),
            from: s.from.map(day_text),
            click: s.click.as_ref().map(|c| c.as_str().to_owned()),
            until: s.to.map(day_text),
            ..SaidView::default()
        };
        if let Some(owned) = all.owned.iter().find(|o| o.id == s.id) {
            out.card.clone_from(&owned.owner.card);
            out.choice = Some(owned_words(&owned.owner.whose));
            out.from = owned.owner.since.map(day_text);
            if let Whose::Other(party) = &owned.owner.whose {
                out.name = all.parties.iter().find(|p| p.id == *party).map(|p| p.name.clone());
            }
        }
        if let Some(paid) = all.paid_from.iter().find(|p| p.number == s.number && s.kind == "paid_from") {
            (out.to, out.not_from) = (ids(&paid.to), ids(&paid.not_from));
        }
        if s.kind == "own_return" {
            out.choice = all.own_tax_return.map(|says| if says { "yes" } else { "no" });
        }
        out
    };
    let found = books.standing_answers().map_err(|_| Code::Io)?;
    let mut out: Vec<SaidView> = found.into_iter().map(view).collect();
    // What an owner's answer decides about, as for the question it answered.
    let owners: Vec<usize> = (0..out.len()).filter(|n| out[*n].kind == "owner").collect();
    let asked: Vec<_> = owners
        .iter()
        .filter_map(|n| Some((AccountId::parse(out[*n].account.as_deref()?)?, out[*n].card.clone(), Some(harvest_core::model::ids::AnswerId::parse(&out[*n].answer)?))))
        .collect();
    if asked.len() == owners.len() {
        for (n, found) in owners.into_iter().zip(ledger.reach(&asked)) {
            out[n].per_year = year_counts(&found);
        }
    }
    Ok(out)
}

/// The years that have anything in them.
pub fn years(books: &Books) -> Vec<i32> {
    books.ledger().years().into_iter().collect()
}
