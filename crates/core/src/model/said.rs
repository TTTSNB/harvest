//! What he says about accounts, shops, payments and missing papers: the builders of those answers,
//! and one read of all that are live, on the plain structs of `file`.
//!
//! "One thing", of which the answer with the later number holds:
//! - `Filing`: the charge. `OwnTaxReturn`: the business. `Certainty`: the setting.
//!   `FilesFromHistory`: its side.
//! - `Ownership`: an account, or one card on it, on a day (`h:since` says from when).
//! - `PaidFrom`: an account and a word, or one charge, for each account it names.
//! - `Join`, `NotJoined`: the pair of charges, either way round. `SameMoney`, `NotSame`: the same.
//! - `NoStatement`: an account and a first day.
//!
//! `Always` is a timeline: for a charge, the rule of its merchant with the latest first day not
//! after the charge's day holds. Two rules of one merchant with one first day that differ (after
//! a join or an undo) count for nothing, and he is asked.
use super::{
    answer::in_force,
    build::{self, BuildError, Built, CategoryKind, Context, Decision},
    facts,
    ids::{to_hex, *},
    lit, place, query,
    view::View,
    vocab::{self, class},
    work::Work,
    Model, QueryError, Undo,
};
use oxigraph::model::{NamedNode, Quad, Term};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use crate::{
    file::{days::NoPaper, links},
    money::Money,
    read::Date,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UsedFor {
    Business,
    Personal,
    Both,
}

/// Whose books an account is in. Another company's account has no use of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Whose {
    Business(UsedFor),
    Own(UsedFor),
    Other(PartyId),
}

#[derive(Clone, PartialEq, Eq)]
pub struct Owner {
    pub whose: Whose,
    /// One card on the account.
    pub card: Option<String>,
    /// Without it: for all days.
    pub since: Option<Date>,
}

/// The accounts that paid the payments an app lists with one word, or one such payment.
#[derive(Clone)]
pub struct PaidFrom {
    pub about: Result<AccountId, TransactionId>,
    pub through: Option<String>,
    pub to: Vec<AccountId>,
    pub not_from: Vec<AccountId>,
}

/// What a rule files a merchant as, the first three up to an amount.
#[derive(Clone, PartialEq, Eq)]
pub enum AlwaysUse {
    Business(CategoryId, Option<Money>),
    Personal(Option<Money>),
    SetAside(Option<Money>),
    Transfer(Vec<AccountId>),
    /// "Ask me each time."
    Review,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Always {
    pub used: AlwaysUse,
    pub since: Date,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Business,
    Own,
    Other,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Party {
    pub id: PartyId,
    pub name: String,
    pub role: Role,
}

/// The charge a rule or a join was made on. It stays when its paper is taken out, with what the
/// last paper showed.
#[derive(Clone, PartialEq, Eq)]
pub struct OnCharge {
    pub id: TransactionId,
    pub texts: Vec<String>,
    pub card: Option<String>,
    pub printed: Money,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Rule {
    pub id: AnswerId,
    pub number: u32,
    /// The charge it was made on.
    pub on: TransactionId,
    pub always: Always,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Owned {
    pub id: AnswerId,
    pub number: u32,
    pub account: AccountId,
    pub owner: Owner,
}

#[derive(Clone, PartialEq, Eq)]
pub struct FilesFromHistory {
    pub id: AnswerId,
    pub business: bool,
    pub since: Date,
}

/// His word about one workbook: the live answer with the highest number about that document.
#[derive(Clone, PartialEq, Eq)]
pub struct PastBook {
    pub id: AnswerId,
    pub number: u32,
    pub document: DocumentId,
    /// `None`: it is not a workbook of his.
    pub year: Option<i32>,
}

/// What a heading means in every workbook: by its compared text, the latest word holds.
#[derive(Clone, PartialEq, Eq)]
pub struct HeadingSaid {
    pub id: AnswerId,
    pub number: u32,
    pub text: String,
    /// `None`: no cost of the business.
    pub category: Option<CategoryId>,
}

/// "Ask about this charge again", for one charge: the latest word holds.
#[derive(Clone, PartialEq, Eq)]
pub struct AskAgain {
    pub id: AnswerId,
    pub number: u32,
    pub charge: TransactionId,
    /// What his workbooks say it is; `None`: he said it is personal.
    pub category: Option<CategoryId>,
    /// Stored where no click of his did.
    pub by_workbook: bool,
}

/// What an export keeps of itself (W3-export 7.3), in plain fields. The export module's `Mark`
/// is `year`, `number` and a check of its own; its `PastExport` is `number`, the day it was
/// made on, and `figures`; its `Figure` is a `KeptFigure` with `of` as `category` or `place`.
#[derive(Clone, PartialEq, Eq)]
pub struct ExportKept {
    pub year: i32,
    /// 1, 2, 3 of that year, never given twice, an undone export's too.
    pub number: u32,
    pub workbook: [u8; 32],
    pub packet: [u8; 32],
    /// The names he sees: `.xlsx` and `.zip`. They may hold his business's name.
    pub workbook_name: String,
    pub packet_name: String,
    /// The tick of "only sums".
    pub only_sums: bool,
    pub figures: Vec<KeptFigure>,
}

/// How many payments, and what sum, stood under one heading: exactly one of `category` and `place`.
#[derive(Clone, PartialEq, Eq)]
pub struct KeptFigure {
    pub category: Option<CategoryId>,
    /// One of `EXPORT_PLACES`.
    pub place: Option<String>,
    pub count: u32,
    pub amount: Money,
}

/// The places a figure can stand for that are no category of the business.
pub const EXPORT_PLACES: [&str; 9] = ["personal", "set-aside", "moved", "twin", "other-books", "not-final", "waiting", "held", "not-filed"];

/// The counts only: a name may hold his business's.
impl std::fmt::Debug for ExportKept {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ExportKept({} figures)", self.figures.len())
    }
}
impl std::fmt::Debug for KeptFigure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "KeptFigure({} payments)", self.count)
    }
}

/// An export in force: the live answer with what it kept.
#[derive(Clone, PartialEq, Eq)]
pub struct ExportSaid {
    pub id: AnswerId,
    pub number: u32,
    pub kept: ExportKept,
}

impl std::fmt::Debug for ExportSaid {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ExportSaid({} figures)", self.kept.figures.len())
    }
}

/// All his live answers but the filings and corrections, which stand on their charges.
#[derive(Clone, PartialEq, Eq)]
pub struct Answers {
    pub parties: Vec<Party>,
    pub own_tax_return: Option<bool>,
    pub owned: Vec<Owned>,
    /// By number.
    pub paid_from: Vec<links::PaidFrom>,
    pub rules: Vec<Rule>,
    pub joins: Vec<[TransactionId; 2]>,
    pub not_joined: Vec<[TransactionId; 2]>,
    pub same: Vec<[TransactionId; 2]>,
    pub not_same: Vec<[TransactionId; 2]>,
    pub no_paper: Vec<NoPaper>,
    pub files_from_history: Vec<FilesFromHistory>,
    pub certainty: u8,
    /// One for each document not kept out, by number.
    pub past_books: Vec<PastBook>,
    /// One for each heading, by number.
    pub headings: Vec<HeadingSaid>,
    /// One for each charge that is there, by number.
    pub ask_again: Vec<AskAgain>,
    /// Every export in force, by number.
    pub exports: Vec<ExportSaid>,
}

impl Default for Answers {
    fn default() -> Self {
        Answers {
            parties: vec![],
            own_tax_return: None,
            owned: vec![],
            paid_from: vec![],
            rules: vec![],
            joins: vec![],
            not_joined: vec![],
            same: vec![],
            not_same: vec![],
            no_paper: vec![],
            files_from_history: vec![],
            certainty: 90,
            past_books: vec![],
            headings: vec![],
            ask_again: vec![],
            exports: vec![],
        }
    }
}

/// One answer of his that holds, with what an undo of it names.
#[derive(Clone, PartialEq, Eq)]
pub struct Standing {
    pub id: AnswerId,
    pub number: u32,
    /// `own_return`, `owner`, `paid_from`, `rule`, `join`, `not_joined`, `same_money`,
    /// `not_same` or `no_statement`.
    pub kind: &'static str,
    /// The account or charge it is about.
    pub about: Option<String>,
    /// The other charge of an answer about two.
    pub with: Option<String>,
    pub from: Option<Date>,
    pub to: Option<Date>,
    /// The click that stored it.
    pub click: Option<ClickId>,
}

/// Where the rules of one merchant that begin on one day send its money: `None` for a rule that
/// moves none. More than one element: they differ.
type Told<'a> = BTreeSet<Option<BTreeSet<&'a AccountId>>>;

impl Answers {
    /// What `links::settle` takes. `endings` are those of `Model::endings`; `merchant` numbers the
    /// merchants, which the caller makes from the texts and `joins`. A route is what the rules of
    /// a merchant say from one first day, when those of that day agree.
    pub fn links(&self, endings: &[(String, AccountId)], merchant: &dyn Fn(&TransactionId) -> Option<u32>) -> links::Said {
        // By merchant and first day: what each rule says about accounts.
        let mut rules: BTreeMap<(u32, i64), (Date, Told<'_>)> = BTreeMap::new();
        for rule in &self.rules {
            if let Some(m) = merchant(&rule.on) {
                let to = match &rule.always.used {
                    AlwaysUse::Transfer(to) => Some(to.iter().collect()),
                    _ => None,
                };
                let since = rule.always.since;
                rules.entry((m, since.number())).or_insert_with(|| (since, BTreeSet::new())).1.insert(to);
            }
        }
        let mut routes: HashMap<u32, Vec<(Date, Vec<AccountId>)>> = HashMap::new();
        for ((m, _), (since, said)) in rules {
            let to = (said.len() == 1).then(|| said.into_iter().next()).flatten().flatten();
            routes.entry(m).or_default().push((since, to.into_iter().flatten().cloned().collect()));
        }
        // A merchant that never had a route needs none.
        routes.retain(|_, timeline| timeline.iter().any(|r| !r.1.is_empty()));
        links::Said {
            endings: endings.to_vec(),
            paid_from: self.paid_from.clone(),
            routes,
            same: self.same.clone(),
            not_same: self.not_same.clone(),
        }
    }

    /// The export of a year that counts: of those in force, the one with the highest number.
    pub fn last_export(&self, year: i32) -> Option<&ExportSaid> {
        self.exports.iter().filter(|e| e.kept.year == year).max_by_key(|e| e.kept.number)
    }

    /// The workbook of each year: of those given one year, the one with the highest-numbered
    /// answer. By year.
    pub fn books_in_use(&self) -> Vec<&PastBook> {
        // By number, so that a later answer takes the year from an earlier one.
        let mut years: BTreeMap<i32, &PastBook> = BTreeMap::new();
        for book in &self.past_books {
            if let Some(year) = book.year {
                years.insert(year, book);
            }
        }
        years.into_values().collect()
    }

    /// Whose an account, or one card on it, is on a day: the latest word that holds by then.
    /// `card` is compared as printed. The account's own ending printed on a charge is no second
    /// card: the caller asks with `None` for it.
    pub fn owner(&self, account: &AccountId, card: Option<&str>, day: Date) -> Option<&Owned> {
        let holds = |o: &&Owned| o.account == *account && o.owner.card.as_deref() == card && o.owner.since.is_none_or(|s| s <= day);
        self.owned.iter().filter(holds).max_by_key(|o| o.number)
    }
}

// ---- reading ----

fn id<T>(node: &NamedNode, parse: fn(&str) -> Option<T>) -> Result<T, QueryError> {
    parse(node.as_str()).ok_or(QueryError::Damaged("a name is not in its form"))
}

fn need<T>(found: Option<T>) -> Result<T, QueryError> {
    found.ok_or(QueryError::Damaged("an answer lacks something"))
}

fn accounts(v: View<'_>, answer: &NamedNode, p: &str) -> Result<Vec<AccountId>, QueryError> {
    v.nodes(answer, p)?.iter().map(|n| id(n, AccountId::parse)).collect()
}

/// A live answer with all it says.
struct Stored {
    number: u32,
    node: NamedNode,
    said: Vec<Quad>,
}

impl Stored {
    /// What the answer itself says; nothing about any other node.
    fn says(&self) -> View<'_> {
        View(&self.said, None)
    }
    fn about(&self) -> Result<NamedNode, QueryError> {
        need(self.says().node(&self.node, vocab::ABOUT)?)
    }
}

/// The live answers of one class, in the order of their numbers; never the store's. Each is read
/// once, and only one that an undo points to is walked.
fn live(v: View<'_>, undone: &HashSet<NamedNode>, class: &str) -> Result<Vec<Stored>, QueryError> {
    let mut out = vec![];
    for node in v.all_of(class)? {
        if undone.contains(&node) && !v.live(&node)? {
            continue;
        }
        let said = v.about(&node)?;
        let number = need(View(&said, None).int(&node, vocab::NUMBER)?)?;
        let number = u32::try_from(number).map_err(|_| QueryError::Damaged("a number is too large"))?;
        out.push(Stored { number, node, said });
    }
    out.sort_by(|a, b| (a.number, a.node.as_str()).cmp(&(b.number, b.node.as_str())));
    Ok(out)
}

/// Whether the charge is there: one without a source is gone.
fn there(v: View<'_>, tx: &NamedNode) -> Result<bool, QueryError> {
    Ok(v.text(tx, vocab::HELD)?.as_deref() != Some("no-source"))
}

/// What the charge shows, or showed when a paper last did. `None`: nothing ever did.
pub(super) fn on_charge(v: View<'_>, tx: &NamedNode) -> Result<Option<OnCharge>, QueryError> {
    let mut lines = facts::current_lines(v, tx)?;
    if lines.is_empty() {
        let mut ids = facts::lines_of(v, tx)?;
        if ids.is_empty() {
            // Each was put on another charge since: those filed with this one show what it was.
            ids = v.pointing(vocab::PAIRED_WITH, tx)?;
            for answer in v.pointing(vocab::TO, tx)? {
                ids.extend(v.node(&answer, vocab::ABOUT)?);
            }
            // A line he once said is this charge's own is found both ways.
            ids.sort_by(|a, b| a.as_str().cmp(b.as_str()));
            ids.dedup();
        }
        let mut followed = vec![];
        for id in &ids {
            followed.extend(facts::chain(v, id)?.into_iter().skip(1));
        }
        for id in ids.iter().filter(|id| !followed.contains(id)) {
            lines.push(facts::line(v, id)?);
        }
        lines.sort_by(|a, b| (a.number, a.place(), a.id.as_str()).cmp(&(b.number, b.place(), b.id.as_str())));
    }
    let Some(printed) = lines.first().map(|l| l.amount) else { return Ok(None) };
    let mut texts = vec![];
    let mut card = None;
    for line in &lines {
        texts.extend(query::description(v, &line.id)?.into_iter().next());
        if card.is_none() {
            card = v.text(&line.id, vocab::CARD)?;
        }
    }
    Ok(Some(OnCharge { id: id(tx, TransactionId::parse)?, texts, card, printed }))
}

fn always_of(v: View<'_>, answer: &NamedNode) -> Result<Always, QueryError> {
    let up_to = v.money(answer, vocab::UP_TO)?;
    let used = match v.text(answer, vocab::USE)?.as_deref() {
        Some("business") => AlwaysUse::Business(id(&need(v.node(answer, vocab::CATEGORY)?)?, CategoryId::parse)?, up_to),
        Some("personal") => AlwaysUse::Personal(up_to),
        Some("set-aside") => AlwaysUse::SetAside(up_to),
        Some("transfer") => AlwaysUse::Transfer(accounts(v, answer, vocab::TO)?),
        Some("review") => AlwaysUse::Review,
        _ => return Err(QueryError::Damaged("a use is unknown")),
    };
    Ok(Always { used, since: need(v.date(answer, vocab::SINCE)?)? })
}

fn role_of(v: View<'_>, entity: &NamedNode) -> Result<Role, QueryError> {
    Ok(match v.text(entity, vocab::ROLE)?.as_deref() {
        Some("business") => Role::Business,
        Some("self") => Role::Own,
        Some("other") => Role::Other,
        _ => return Err(QueryError::Damaged("a role is unknown")),
    })
}

fn owner_of(v: View<'_>, answer: &Stored) -> Result<Owner, QueryError> {
    let (says, answer) = (answer.says(), &answer.node);
    let entity = need(says.node(answer, vocab::ENTITY)?)?;
    let used_for = || {
        Ok::<_, QueryError>(match says.text(answer, vocab::USED_FOR)?.as_deref() {
            Some("business") => UsedFor::Business,
            Some("personal") => UsedFor::Personal,
            Some("both") => UsedFor::Both,
            _ => return Err(QueryError::Damaged("a use of an account is unknown")),
        })
    };
    let whose = match role_of(v, &entity)? {
        Role::Business => Whose::Business(used_for()?),
        Role::Own => Whose::Own(used_for()?),
        Role::Other => Whose::Other(id(&entity, PartyId::parse)?),
    };
    Ok(Owner { whose, card: says.text(answer, vocab::CARD)?, since: says.date(answer, vocab::SINCE)? })
}

/// The endings of accounts and of the cards printed on their charges.
pub(super) fn endings_of(v: View<'_>) -> Result<Vec<(String, AccountId)>, QueryError> {
    let mut out = BTreeSet::new();
    for paper in facts::papers(v)? {
        if let Some(ending) = &paper.ending {
            out.insert((ending.clone(), id(&paper.account, AccountId::parse)?));
        }
        for line in facts::lines_of_reading(v, &paper.reading)? {
            if let Some(card) = v.text(&line, vocab::CARD)? {
                let account = need(v.node(&facts::membership(v, &line)?, vocab::ACCOUNT)?)?;
                out.insert((card, id(&account, AccountId::parse)?));
            }
        }
    }
    Ok(out.into_iter().collect())
}

impl Model {
    /// The endings printed for accounts and for cards on charges. It reads every line in force,
    /// so the caller keeps it until the papers change.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn endings(&self) -> Result<Vec<(String, AccountId)>, QueryError> {
        let papers = Default::default();
        endings_of(View(self.records().store(), Some(&papers)))
    }

    /// Every charge his workbooks ever had him asked about again, or he answered so about, whether
    /// the answer holds or was undone: the workbooks never ask about the same charge twice.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn asked_again_ever(&self) -> Result<BTreeSet<TransactionId>, QueryError> {
        let v = View(self.records().store(), None);
        let mut out = BTreeSet::new();
        for answer in v.all_of(class::ASK_AGAIN)? {
            if let Some(charge) = v.node(&answer, vocab::ABOUT)? {
                out.insert(id(&charge, TransactionId::parse)?);
            }
        }
        Ok(out)
    }

    /// What a charge shows, for one whose paper may be out: the rows of a year show only the
    /// charges that are there. `None`: nothing ever showed it. It reads every line of the charge,
    /// so ask only for those the rows do not have.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn on_charge(&self, charge: &TransactionId) -> Result<Option<OnCharge>, QueryError> {
        let papers = Default::default();
        on_charge(View(self.records().store(), Some(&papers)), &charge.node())
    }

    /// His answers that hold, but filings and corrections, in the order he gave them. Of two
    /// about one pair of charges, or about one account and first day, only the later holds.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn standing_answers(&self) -> Result<Vec<Standing>, QueryError> {
        standing_of(View(self.records().store(), None))
    }

    /// All his live answers but filings and corrections. An answer about a charge that is gone is
    /// none, except a rule or a join, which are about its merchant.
    ///
    /// The caller asks after each change, so it reads no line of any paper: what a charge shows
    /// is in its rows, or `on_charge`.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn answers(&self) -> Result<Answers, QueryError> {
        answers_of(View(self.records().store(), None))
    }

    /// The number the next export of a year takes: one more than the highest ever stored, an
    /// undone export's too, because its files may have been sent.
    ///
    /// # Errors
    /// The records could not be read.
    pub fn next_export(&self, year: i32) -> Result<u32, QueryError> {
        let v = View(self.records().store(), None);
        // The floor of `carry`: for exports given where these records cannot see.
        let mut highest = v.int(&place::records_node(), vocab::NUMBERS_ABOVE)?.unwrap_or(0);
        for node in v.all_of(class::EXPORT)? {
            if v.int(&node, vocab::YEAR)? == Some(i64::from(year)) {
                highest = highest.max(need(v.int(&node, vocab::EXPORT_NUMBER)?)?);
            }
        }
        u32::try_from(highest + 1).map_err(|_| QueryError::Damaged("an export number is out of range"))
    }
}

fn standing_of(v: View<'_>) -> Result<Vec<Standing>, QueryError> {
    let undone = v.undone()?;
    let kinds = [
        ("own_return", class::OWN_TAX_RETURN),
        ("owner", class::OWNERSHIP),
        ("paid_from", class::PAID_FROM),
        ("rule", class::ALWAYS),
        ("join", class::JOIN),
        ("not_joined", class::NOT_JOINED),
        ("same_money", class::SAME_MONEY),
        ("not_same", class::NOT_SAME),
        ("no_statement", class::NO_STATEMENT),
    ];
    let mut all = vec![];
    for (kind, class) in kinds {
        for a in live(v, &undone, class)? {
            let says = a.says();
            let about = says.node(&a.node, vocab::ABOUT)?.map(|n| n.as_str().to_owned());
            let dated = kind == "no_statement";
            let other = if dated { None } else { says.node(&a.node, vocab::WITH)? };
            all.push(Standing {
                id: id(&a.node, AnswerId::parse)?,
                number: a.number,
                kind,
                about,
                with: other.map(|n| n.as_str().to_owned()),
                from: if dated { says.date(&a.node, vocab::FROM)? } else { None },
                to: if dated { says.date(&a.node, vocab::TO)? } else { None },
                click: says.node(&a.node, vocab::CLICK)?.and_then(|n| ClickId::parse(n.as_str())),
            });
        }
    }
    all.sort_by_key(|s| s.number);
    // What a later answer about the same thing replaces.
    let thing = |s: &Standing| {
        let family = match s.kind {
            "join" | "not_joined" => "join",
            "same_money" | "not_same" => "same",
            "no_statement" => "days",
            "own_return" => "return",
            _ => return None,
        };
        let mut two = [s.about.clone(), s.with.clone()];
        if s.with.is_some() {
            two.sort();
        }
        Some((family, two, s.from.map(Date::number)))
    };
    let mut seen = HashSet::new();
    let mut out: Vec<Standing> = all.into_iter().rev().filter(|s| thing(s).is_none_or(|t| seen.insert(t))).collect();
    out.reverse();
    Ok(out)
}

/// [`Model::answers`] of a store, or of a transaction that holds a change.
pub(super) fn answers_of(v: View<'_>) -> Result<Answers, QueryError> {
    let undone = v.undone()?;
    let live = |class| live(v, &undone, class);
    let charge = |node: &NamedNode| id(node, TransactionId::parse);
    let mut out = Answers::default();
    for node in v.all_of(class::PARTY)? {
        let name = need(v.text(&node, vocab::LABEL)?)?;
        out.parties.push(Party { id: id(&node, PartyId::parse)?, name, role: role_of(v, &node)? });
    }
    // The last of the list holds.
    for a in live(class::OWN_TAX_RETURN)? {
        out.own_tax_return = Some(a.says().text(&a.node, vocab::SAYS)?.as_deref() == Some("yes"));
    }
    for a in live(class::OWNERSHIP)? {
        let account = id(&a.about()?, AccountId::parse)?;
        out.owned.push(Owned { id: id(&a.node, AnswerId::parse)?, number: a.number, account, owner: owner_of(v, &a)? });
    }
    for a in live(class::PAID_FROM)? {
        let node = a.about()?;
        let about = match AccountId::parse(node.as_str()) {
            Some(account) => Ok(account),
            None if there(v, &node)? => Err(charge(&node)?),
            None => continue,
        };
        out.paid_from.push(links::PaidFrom {
            number: a.number,
            about,
            through: a.says().text(&a.node, vocab::THROUGH)?,
            to: accounts(a.says(), &a.node, vocab::PAID_BY)?,
            not_from: accounts(a.says(), &a.node, vocab::NOT_FROM)?,
        });
    }
    // Every live rule: they are told apart by their first days.
    for a in live(class::ALWAYS)? {
        let on = charge(&a.about()?)?;
        out.rules.push(Rule { id: id(&a.node, AnswerId::parse)?, number: a.number, on, always: always_of(a.says(), &a.node)? });
    }
    // "One merchant" and "not one" about one pair are one thing.
    for (join, a, b) in latest_of_pairs(live(class::JOIN)?, live(class::NOT_JOINED)?)? {
        let list = if join { &mut out.joins } else { &mut out.not_joined };
        list.push([charge(&a)?, charge(&b)?]);
    }
    // So are "the same money" and "not the same".
    for (same, a, b) in latest_of_pairs(live(class::SAME_MONEY)?, live(class::NOT_SAME)?)? {
        if there(v, &a)? && there(v, &b)? {
            let list = if same { &mut out.same } else { &mut out.not_same };
            list.push([charge(&a)?, charge(&b)?]);
        }
    }
    // Of two about one account and first day the later holds.
    let mut days = BTreeMap::new();
    for a in live(class::NO_STATEMENT)? {
        let account = id(&a.about()?, AccountId::parse)?;
        let from = need(a.says().date(&a.node, vocab::FROM)?)?;
        let to = a.says().date(&a.node, vocab::TO)?;
        days.insert((account.clone(), from.number()), (a.number, NoPaper { account, from, to }));
    }
    let mut days: Vec<(u32, NoPaper)> = days.into_values().collect();
    days.sort_by_key(|d| d.0);
    out.no_paper = days.into_iter().map(|d| d.1).collect();
    let mut sides = BTreeMap::new();
    for a in live(class::FILES_FROM_HISTORY)? {
        let business = a.says().text(&a.node, vocab::SIDE)?.as_deref() == Some("business");
        let since = need(a.says().date(&a.node, vocab::SINCE)?)?;
        sides.insert(business, FilesFromHistory { id: id(&a.node, AnswerId::parse)?, business, since });
    }
    out.files_from_history = sides.into_values().collect();
    // The latest answer about each document, and one that is kept out has none.
    let mut books = BTreeMap::new();
    for a in live(class::PAST_BOOK)? {
        let node = a.about()?;
        if v.kept_out(&node)?.is_some() {
            continue;
        }
        let year = a.says().int(&a.node, vocab::YEAR)?;
        let year = year.map(|y| i32::try_from(y).map_err(|_| QueryError::Damaged("a year is out of range"))).transpose()?;
        let document = id(&node, DocumentId::parse)?;
        books.insert(document.clone(), PastBook { id: id(&a.node, AnswerId::parse)?, number: a.number, document, year });
    }
    out.past_books = books.into_values().collect();
    // Answers of one click share a number: the one minted last stands later.
    out.past_books.sort_by(|a, b| (a.number, &a.id).cmp(&(b.number, &b.id)));
    let mut headings = BTreeMap::new();
    for a in live(class::HEADING)? {
        let text = need(a.says().text(&a.node, vocab::TEXT)?)?;
        let category = a.says().node(&a.node, vocab::CATEGORY)?.map(|n| id(&n, CategoryId::parse)).transpose()?;
        headings.insert(text.clone(), HeadingSaid { id: id(&a.node, AnswerId::parse)?, number: a.number, text, category });
    }
    out.headings = headings.into_values().collect();
    out.headings.sort_by_key(|h| h.number);
    let mut again = BTreeMap::new();
    for a in live(class::ASK_AGAIN)? {
        let node = a.about()?;
        // As for any answer about a charge: none while its paper is out.
        if !there(v, &node)? {
            continue;
        }
        let category = a.says().node(&a.node, vocab::CATEGORY)?.map(|n| id(&n, CategoryId::parse)).transpose()?;
        let by_workbook = a.says().text(&a.node, vocab::BY)?.as_deref() == Some("workbook");
        let charge = charge(&node)?;
        again.insert(charge.clone(), AskAgain { id: id(&a.node, AnswerId::parse)?, number: a.number, charge, category, by_workbook });
    }
    out.ask_again = again.into_values().collect();
    out.ask_again.sort_by_key(|a| a.number);
    for a in live(class::EXPORT)? {
        out.exports.push(ExportSaid { id: id(&a.node, AnswerId::parse)?, number: a.number, kept: kept_of(v, &a)? });
    }
    for a in live(class::CERTAINTY)? {
        let at_least = need(a.says().int(&a.node, vocab::AT_LEAST)?)?;
        out.certainty = u8::try_from(at_least).map_err(|_| QueryError::Damaged("a limit is out of range"))?;
    }
    Ok(out)
}

/// Of the answers of two classes about one pair of charges the latest, in the order of the
/// numbers: whether it is of the first class, and its two charges.
fn latest_of_pairs(first: Vec<Stored>, second: Vec<Stored>) -> Result<Vec<(bool, NamedNode, NamedNode)>, QueryError> {
    let mut all: Vec<(bool, Stored)> = first.into_iter().map(|a| (true, a)).collect();
    all.extend(second.into_iter().map(|a| (false, a)));
    all.sort_by(|a, b| (a.1.number, a.1.node.as_str()).cmp(&(b.1.number, b.1.node.as_str())));
    let mut latest = HashMap::new();
    for (at, (is_first, answer)) in all.iter().enumerate() {
        let a = answer.about()?;
        let b = need(answer.says().node(&answer.node, vocab::WITH)?)?;
        latest.insert(pair(&a, &b), (at, *is_first, a, b));
    }
    let mut holding: Vec<_> = latest.into_values().collect();
    holding.sort_by_key(|h| h.0);
    Ok(holding.into_iter().map(|h| (h.1, h.2, h.3)).collect())
}

/// Two charges, either way round.
fn pair(a: &NamedNode, b: &NamedNode) -> (String, String) {
    let (a, b) = (a.as_str().to_owned(), b.as_str().to_owned());
    if a < b {
        (a, b)
    } else {
        (b, a)
    }
}

// ---- building ----

fn is_a(work: &Work<'_>, node: &NamedNode, class: &str) -> Result<(), BuildError> {
    if work.view().is_a(node, class)? {
        Ok(())
    } else {
        Err(BuildError::Unknown)
    }
}

fn name_accounts(work: &mut Work<'_>, answer: &NamedNode, p: &str, list: &[AccountId]) -> Result<(), BuildError> {
    for account in list {
        work.state(answer, p, account.node())?;
    }
    Ok(())
}

fn known_accounts(work: &Work<'_>, list: &[AccountId]) -> Result<(), BuildError> {
    list.iter().try_for_each(|a| is_a(work, &a.node(), class::ACCOUNT))
}

fn day(d: Date) -> Result<Date, BuildError> {
    // The screen may send a day that does not exist.
    Date::new(d.year, d.month, d.day).ok_or(BuildError::TooLarge)
}

fn money(amount: Money) -> Result<Term, BuildError> {
    lit::money(amount).map(Term::from).ok_or(BuildError::TooLarge)
}

fn new_party(work: &mut Work<'_>, cx: &mut Context, name: &str, role: &str) -> Result<NamedNode, BuildError> {
    let node = work.mint(cx, "e")?;
    work.typed(&node, class::PARTY)?;
    work.state(&node, vocab::LABEL, lit::text(name))?;
    work.state(&node, vocab::ROLE, lit::text(role))?;
    Ok(node)
}

/// The books of the business, or his own: both are made with the first answer that needs one.
fn books(work: &mut Work<'_>, cx: &mut Context, role: &str) -> Result<NamedNode, BuildError> {
    let find = |work: &Work<'_>| {
        for node in work.view().all_of(class::PARTY)? {
            if work.view().text(&node, vocab::ROLE)?.as_deref() == Some(role) {
                return Ok::<_, BuildError>(Some(node));
            }
        }
        Ok(None)
    };
    if let Some(node) = find(work)? {
        return Ok(node);
    }
    let business = new_party(work, cx, "The business", "business")?;
    let own = new_party(work, cx, "You", "self")?;
    Ok(if role == "business" { business } else { own })
}

/// The transaction of an answer that stands with its charge, if it does.
pub(super) fn answer(work: &mut Work<'_>, cx: &mut Context, decision: &Decision, reason: Option<&str>) -> Result<Option<NamedNode>, BuildError> {
    match decision {
        Decision::Owner(account, owner) => {
            is_a(work, &account.node(), class::ACCOUNT)?;
            let since = owner.since.map(day).transpose()?;
            let card = owner.card.as_deref().map(str::trim);
            if card == Some("") {
                return Err(BuildError::Empty);
            }
            let (entity, used_for) = match &owner.whose {
                Whose::Business(u) => (books(work, cx, "business")?, Some(u)),
                Whose::Own(u) => (books(work, cx, "self")?, Some(u)),
                Whose::Other(e) => {
                    is_a(work, &e.node(), class::PARTY)?;
                    if work.view().text(&e.node(), vocab::ROLE)?.as_deref() != Some("other") {
                        return Err(BuildError::Unknown);
                    }
                    (e.node(), None)
                }
            };
            let answer = work.answer(cx, class::OWNERSHIP, Some(&account.node()), reason)?;
            work.state(&answer, vocab::ENTITY, entity)?;
            if let Some(used_for) = used_for {
                let word = match used_for {
                    UsedFor::Business => "business",
                    UsedFor::Personal => "personal",
                    UsedFor::Both => "both",
                };
                work.state(&answer, vocab::USED_FOR, lit::text(word))?;
            }
            if let Some(card) = card {
                work.state(&answer, vocab::CARD, lit::text(card))?;
            }
            if let Some(since) = since {
                work.state(&answer, vocab::SINCE, lit::date(since))?;
            }
        }
        Decision::OwnTaxReturn(yes) => {
            let business = books(work, cx, "business")?;
            let answer = work.answer(cx, class::OWN_TAX_RETURN, Some(&business), reason)?;
            work.state(&answer, vocab::SAYS, lit::text(if *yes { "yes" } else { "no" }))?;
        }
        Decision::PaidFrom(said) => {
            let about = match &said.about {
                Ok(account) => {
                    is_a(work, &account.node(), class::ACCOUNT)?;
                    account.node()
                }
                Err(tx) => {
                    in_force(work.view(), &tx.node())?;
                    tx.node()
                }
            };
            if said.to.is_empty() && said.not_from.is_empty() || said.through.as_ref().is_some_and(|w| w.trim().is_empty()) {
                return Err(BuildError::Empty);
            }
            if said.to.iter().any(|a| said.not_from.contains(a)) {
                return Err(BuildError::SameAccount);
            }
            known_accounts(work, &said.to)?;
            known_accounts(work, &said.not_from)?;
            let answer = work.answer(cx, class::PAID_FROM, Some(&about), reason)?;
            if let Some(word) = &said.through {
                work.state(&answer, vocab::THROUGH, lit::text(word))?;
            }
            name_accounts(work, &answer, vocab::PAID_BY, &said.to)?;
            name_accounts(work, &answer, vocab::NOT_FROM, &said.not_from)?;
            return Ok(said.about.is_err().then_some(about));
        }
        Decision::Always(tx, always) => {
            let tx = tx.node();
            in_force(work.view(), &tx)?;
            let since = day(always.since)?;
            let (used, up_to) = match &always.used {
                AlwaysUse::Business(category, up_to) => {
                    is_a(work, &category.node(), class::CATEGORY)?;
                    ("business", *up_to)
                }
                AlwaysUse::Personal(up_to) => ("personal", *up_to),
                AlwaysUse::SetAside(up_to) => ("set-aside", *up_to),
                AlwaysUse::Transfer(to) => {
                    if to.is_empty() {
                        return Err(BuildError::Empty);
                    }
                    known_accounts(work, to)?;
                    let own = work.view().node(&tx, vocab::ACCOUNT)?;
                    if to.iter().any(|a| Some(a.node()) == own) {
                        return Err(BuildError::SameAccount);
                    }
                    ("transfer", None)
                }
                AlwaysUse::Review => ("review", None),
            };
            if up_to.is_some_and(|m| m.cents() <= 0) {
                return Err(BuildError::NotPositive);
            }
            // One rule for a charge from one day; those this click takes back are not live here.
            for old in work.view().answers(&tx, class::ALWAYS)? {
                if work.view().date(&old, vocab::SINCE)? == Some(since) {
                    return Err(BuildError::RuleThere);
                }
            }
            let up_to = up_to.map(money).transpose()?;
            let answer = work.answer(cx, class::ALWAYS, Some(&tx), reason)?;
            work.state(&answer, vocab::USE, lit::text(used))?;
            work.state(&answer, vocab::SINCE, lit::date(since))?;
            match &always.used {
                AlwaysUse::Business(category, _) => work.state(&answer, vocab::CATEGORY, category.node())?,
                AlwaysUse::Transfer(to) => name_accounts(work, &answer, vocab::TO, to)?,
                _ => {}
            }
            if let Some(up_to) = up_to {
                work.state(&answer, vocab::UP_TO, up_to)?;
            }
        }
        Decision::Join(a, b) | Decision::NotJoined(a, b) => {
            in_force(work.view(), &a.node())?;
            in_force(work.view(), &b.node())?;
            if a == b {
                return Err(BuildError::SameFactTwice);
            }
            let kind = if matches!(decision, Decision::Join(..)) { class::JOIN } else { class::NOT_JOINED };
            let answer = work.answer(cx, kind, Some(&a.node()), reason)?;
            work.state(&answer, vocab::WITH, b.node())?;
        }
        Decision::SameMoney(a, b) | Decision::NotSame(a, b) => {
            in_force(work.view(), &a.node())?;
            in_force(work.view(), &b.node())?;
            if a == b {
                return Err(BuildError::SameAccount);
            }
            let kind = if matches!(decision, Decision::SameMoney(..)) {
                let account = |t: &TransactionId| work.view().node(&t.node(), vocab::ACCOUNT);
                if account(a)? == account(b)? {
                    return Err(BuildError::SameAccount);
                }
                if !may_be_one(work.view(), &a.node(), &b.node())? {
                    return Err(BuildError::NotEqual);
                }
                class::SAME_MONEY
            } else {
                class::NOT_SAME
            };
            let answer = work.answer(cx, kind, Some(&a.node()), reason)?;
            work.state(&answer, vocab::WITH, b.node())?;
            return Ok(Some(a.node()));
        }
        Decision::NoStatement(said) => {
            is_a(work, &said.account.node(), class::ACCOUNT)?;
            let from = day(said.from)?;
            let to = said.to.map(day).transpose()?;
            if to.is_some_and(|to| to < from) {
                return Err(BuildError::DatesReversed);
            }
            let answer = work.answer(cx, class::NO_STATEMENT, Some(&said.account.node()), reason)?;
            work.state(&answer, vocab::FROM, lit::date(from))?;
            if let Some(to) = to {
                work.state(&answer, vocab::TO, lit::date(to))?;
            }
        }
        Decision::Certainty(at_least) => {
            if ![90, 95, 99, 100].contains(at_least) {
                return Err(BuildError::NotAChoice);
            }
            let answer = work.answer(cx, class::CERTAINTY, None, reason)?;
            work.state(&answer, vocab::AT_LEAST, lit::int(i64::from(*at_least)))?;
        }
        Decision::PastBook(document, year) => {
            is_a(work, &document.node(), class::DOCUMENT)?;
            if year.is_some_and(|y| !(1990..=2999).contains(&y)) {
                return Err(BuildError::YearOutOfRange);
            }
            let answer = work.answer(cx, class::PAST_BOOK, Some(&document.node()), reason)?;
            if let Some(year) = year {
                work.state(&answer, vocab::YEAR, lit::int(i64::from(*year)))?;
            }
        }
        Decision::Heading(text, category) => {
            if text.trim().is_empty() {
                return Err(BuildError::Empty);
            }
            if let Some(category) = category {
                is_a(work, &category.node(), class::CATEGORY)?;
            }
            let answer = work.answer(cx, class::HEADING, None, reason)?;
            work.state(&answer, vocab::TEXT, lit::text(text))?;
            if let Some(category) = category {
                work.state(&answer, vocab::CATEGORY, category.node())?;
            }
        }
        Decision::AskAgain(charge, category) => {
            ask_again(work, cx, charge, category.as_ref(), reason)?;
        }
        Decision::Export(kept) => export(work, cx, kept, reason)?,
        _ => return Err(BuildError::Unknown),
    }
    Ok(None)
}

/// Whether a name is a file's: no path, no character a file cannot have, and its ending last.
/// The shapes say the same; this is the early word of it.
fn file_name(name: &str, ending: &str) -> bool {
    let stem = name.strip_suffix(ending).unwrap_or_default();
    (1..=255 - ending.len()).contains(&stem.chars().count()) && !stem.chars().any(|c| c.is_control() || "\\/:*?\"<>|".contains(c))
}

/// 64 lower-case hex digits as the 32 bytes they say.
fn hash_of(text: &str) -> Option<[u8; 32]> {
    (text.len() == 64 && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))).then(|| {
        std::array::from_fn(|i| u8::from_str_radix(text.get(2 * i..2 * i + 2).unwrap_or("00"), 16).unwrap_or_default())
    })
}

/// An export, stored whole in the shared graph: the answer and a node for each figure, in one
/// change that is refused as a whole. Its number is unique among all that were ever stored, an
/// undone one's too, because its files may be with his accountant.
fn export(work: &mut Work<'_>, cx: &mut Context, kept: &ExportKept, reason: Option<&str>) -> Result<(), BuildError> {
    if !(1990..=2999).contains(&kept.year) {
        return Err(BuildError::YearOutOfRange);
    }
    if kept.number == 0 {
        return Err(BuildError::NotAChoice);
    }
    if !file_name(&kept.workbook_name, ".xlsx") || !file_name(&kept.packet_name, ".zip") {
        return Err(BuildError::BadFileName);
    }
    let v = work.view();
    for node in v.all_of(class::EXPORT)? {
        if v.int(&node, vocab::YEAR)? == Some(i64::from(kept.year)) && v.int(&node, vocab::EXPORT_NUMBER)? == Some(i64::from(kept.number)) {
            return Err(BuildError::NumberTaken);
        }
    }
    let mut seen = HashSet::new();
    for figure in &kept.figures {
        let heading = match (&figure.category, &figure.place) {
            (Some(category), None) => {
                is_a(work, &category.node(), class::CATEGORY)?;
                category.as_str()
            }
            (None, Some(place)) if EXPORT_PLACES.contains(&place.as_str()) => place,
            (None, Some(_)) => return Err(BuildError::NotAChoice),
            _ => return Err(BuildError::BadFigure),
        };
        if !seen.insert(heading) {
            return Err(BuildError::BadFigure);
        }
        lit::money(figure.amount).ok_or(BuildError::TooLarge)?;
    }
    let answer = work.answer(cx, class::EXPORT, None, reason)?;
    work.state(&answer, vocab::YEAR, lit::int(i64::from(kept.year)))?;
    work.state(&answer, vocab::EXPORT_NUMBER, lit::int(i64::from(kept.number)))?;
    work.state(&answer, vocab::WORKBOOK_HASH, lit::text(&to_hex(&kept.workbook)))?;
    work.state(&answer, vocab::PACKET_HASH, lit::text(&to_hex(&kept.packet)))?;
    work.state(&answer, vocab::WORKBOOK_NAME, lit::text(&kept.workbook_name))?;
    work.state(&answer, vocab::PACKET_NAME, lit::text(&kept.packet_name))?;
    work.state(&answer, vocab::ONLY_SUMS, lit::text(if kept.only_sums { "yes" } else { "no" }))?;
    for figure in &kept.figures {
        let node = work.mint(cx, "f")?;
        work.typed(&node, class::FIGURE)?;
        if let Some(category) = &figure.category {
            work.state(&node, vocab::CATEGORY, category.node())?;
        }
        if let Some(place) = &figure.place {
            work.state(&node, vocab::PLACE, lit::text(place))?;
        }
        work.state(&node, vocab::COUNT, lit::int(i64::from(figure.count)))?;
        work.state(&node, vocab::AMOUNT, lit::money(figure.amount).ok_or(BuildError::TooLarge)?)?;
        work.state(&answer, vocab::FIGURE, node)?;
    }
    Ok(())
}

/// Every export ever stored, an undone one's too: a number once given is what the files with his
/// accountant say, whether or not he took the export back. By year and number.
pub(super) fn exports_ever(v: View<'_>) -> Result<Vec<ExportKept>, QueryError> {
    let mut out = vec![];
    for node in v.all_of(class::EXPORT)? {
        let said = v.about(&node)?;
        let number = need(View(&said, None).int(&node, vocab::NUMBER)?)?;
        let number = u32::try_from(number).map_err(|_| QueryError::Damaged("a number is too large"))?;
        out.push(kept_of(v, &Stored { number, node, said })?);
    }
    out.sort_by_key(|k| (k.year, k.number));
    Ok(out)
}

/// What a stored export kept, its figures in the order of their headings.
fn kept_of(v: View<'_>, a: &Stored) -> Result<ExportKept, QueryError> {
    let own = a.says();
    let whole = |p| -> Result<u32, QueryError> { u32::try_from(need(own.int(&a.node, p)?)?).map_err(|_| QueryError::Damaged("a number is out of range")) };
    let hash = |p| need(own.text(&a.node, p)?.as_deref().and_then(hash_of));
    let mut figures = vec![];
    for node in own.nodes(&a.node, vocab::FIGURE)? {
        let category = v.node(&node, vocab::CATEGORY)?.map(|n| id(&n, CategoryId::parse)).transpose()?;
        let count = u32::try_from(need(v.int(&node, vocab::COUNT)?)?).map_err(|_| QueryError::Damaged("a count is out of range"))?;
        figures.push(KeptFigure { category, place: v.text(&node, vocab::PLACE)?, count, amount: need(v.money(&node, vocab::AMOUNT)?)? });
    }
    figures.sort_by(|x, y| (&x.category, &x.place).cmp(&(&y.category, &y.place)));
    Ok(ExportKept {
        year: i32::try_from(need(own.int(&a.node, vocab::YEAR)?)?).map_err(|_| QueryError::Damaged("a year is out of range"))?,
        number: whole(vocab::EXPORT_NUMBER)?,
        workbook: hash(vocab::WORKBOOK_HASH)?,
        packet: hash(vocab::PACKET_HASH)?,
        workbook_name: need(own.text(&a.node, vocab::WORKBOOK_NAME)?)?,
        packet_name: need(own.text(&a.node, vocab::PACKET_NAME)?)?,
        only_sums: own.text(&a.node, vocab::ONLY_SUMS)?.as_deref() == Some("yes"),
        figures,
    })
}

/// "Ask me about this charge again". It stays in the shared graph with the other answers about
/// merchants, whatever year the charge is in: it moves no place.
fn ask_again(work: &mut Work<'_>, cx: &mut Context, charge: &TransactionId, category: Option<&CategoryId>, reason: Option<&str>) -> Result<NamedNode, BuildError> {
    in_force(work.view(), &charge.node())?;
    if let Some(category) = category {
        is_a(work, &category.node(), class::CATEGORY)?;
    }
    let answer = work.answer(cx, class::ASK_AGAIN, Some(&charge.node()), reason)?;
    if let Some(category) = category {
        work.state(&answer, vocab::CATEGORY, category.node())?;
    }
    Ok(answer)
}

/// A payment's amount as each way of reading it: as printed, without the fee inside it, and for a
/// payment behind an app with the fee rows of its id.
struct Amounts {
    printed: i64,
    less_fee: Option<i64>,
    /// Set for a row paid from another account.
    behind: Option<i64>,
}

fn amounts(v: View<'_>, tx: &NamedNode) -> Result<Amounts, BuildError> {
    let lines = facts::current_lines(v, tx)?;
    let first = lines.first().ok_or(BuildError::NoSource)?;
    let printed = first.amount.cents();
    let mut fee = None;
    let mut behind = false;
    for line in &lines {
        behind |= v.text(&line.id, vocab::THROUGH)?.is_some() || line.paper.layout == "pay-list";
        fee = fee.or(facts::values(v, &line.id)?.get(vocab::FEE).and_then(|x| lit::read_money(&x.1)));
    }
    let less_fee = fee.map(|f| printed.signum() * (printed.abs() - f.cents().abs()));
    let mut total = printed;
    if let Some(reference) = first.reference.as_ref().filter(|_| behind) {
        for other in v.subjects(vocab::REFERENCE, Term::from(lit::text(reference)).as_ref())? {
            let other = facts::line(v, &other)?;
            if other.current && other.paper.account == first.paper.account && facts::membership(v, &other.id)? != *tx {
                total = total.saturating_add(other.amount.cents());
            }
        }
    }
    Ok(Amounts { printed, less_fee, behind: behind.then_some(total) })
}

/// Whether two charges can show one payment by their printed amounts. `links::settle` looks
/// closer; this refuses only what could never fit.
fn may_be_one(v: View<'_>, a: &NamedNode, b: &NamedNode) -> Result<bool, BuildError> {
    let (a, b) = (amounts(v, a)?, amounts(v, b)?);
    let fits = |x: &Amounts, y: &Amounts| {
        let equal = |n: i64| n.unsigned_abs() == y.printed.unsigned_abs();
        // A smaller bank row is part of it: the rest came from the app's own balance.
        let part = |n: i64| n.signum() == y.printed.signum() && y.printed.unsigned_abs() < n.unsigned_abs();
        equal(x.printed) || x.less_fee.is_some_and(equal) || x.behind.is_some_and(|n| equal(n) || part(n))
    };
    Ok(fits(&a, &b) || fits(&b, &a))
}

fn blank_or_taken(work: &Work<'_>, class: &str, name: &str) -> Result<(), BuildError> {
    let plain = |s: &str| s.trim().to_lowercase();
    if name.trim().is_empty() {
        return Err(BuildError::Empty);
    }
    for other in work.view().all_of(class)? {
        if work.view().text(&other, vocab::LABEL)?.is_some_and(|l| plain(&l) == plain(name)) {
            return Err(BuildError::LabelTaken);
        }
    }
    Ok(())
}

/// Another company or person, by name.
///
/// # Errors
/// The name is blank or taken.
pub fn party_change(m: &Model, name: &str, cx: &mut Context) -> Result<(PartyId, Built), BuildError> {
    let mut work = Work::new(m)?;
    blank_or_taken(&work, class::PARTY, name)?;
    let node = new_party(&mut work, cx, name, "other")?;
    let id = PartyId::parse(node.as_str()).ok_or(BuildError::Random)?;
    Ok((id, work.finish()))
}

/// An account he has no paper of yet, by name.
///
/// # Errors
/// The name is blank or taken.
pub fn account_change(m: &Model, name: &str, cx: &mut Context) -> Result<(AccountId, Built), BuildError> {
    let mut work = Work::new(m)?;
    blank_or_taken(&work, class::ACCOUNT, name)?;
    let node = work.mint(cx, "a")?;
    work.typed(&node, class::ACCOUNT)?;
    work.state(&node, vocab::LABEL, lit::text(name))?;
    let id = AccountId::parse(node.as_str()).ok_or(BuildError::Random)?;
    Ok((id, work.finish()))
}

/// Another name for an account or a category. It is no answer: he renames again to take it back.
///
/// # Errors
/// The thing is unknown, or the name is blank or taken.
pub fn rename_change(m: &Model, id: &str, name: &str) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    let (node, class) = match (AccountId::parse(id), CategoryId::parse(id)) {
        (Some(a), _) => (a.node(), class::ACCOUNT),
        (None, Some(c)) => (c.node(), class::CATEGORY),
        (None, None) => return Err(BuildError::Unknown),
    };
    is_a(&work, &node, class)?;
    // Its own name, written another way, is not taken.
    let own = work.view().text(&node, vocab::LABEL)?;
    if own.is_none_or(|l| l.trim().to_lowercase() != name.trim().to_lowercase()) {
        blank_or_taken(&work, class, name)?;
    }
    work.set(&node, vocab::LABEL, vec![lit::text(name.trim()).into()])?;
    Ok(work.finish())
}

/// Another kind for a category: a cost entered as income moves all of it to another total. It is no
/// answer: he changes it again to take it back.
///
/// # Errors
/// The thing is no category.
pub fn kind_change(m: &Model, id: &str, kind: CategoryKind) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    let node = CategoryId::parse(id).ok_or(BuildError::Unknown)?.node();
    is_a(&work, &node, class::CATEGORY)?;
    work.set(&node, vocab::KIND, vec![lit::text(build::kind_word(kind)).into()])?;
    Ok(work.finish())
}

/// What an account or a category is called, and of a category what it is for.
impl Model {
    /// # Errors
    /// The records are damaged.
    pub fn categories(&self) -> Result<Vec<(CategoryId, String, CategoryKind)>, QueryError> {
        let v = View(self.records().store(), None);
        let mut out = vec![];
        for node in v.all_of(class::CATEGORY)? {
            let kind = match v.text(&node, vocab::KIND)?.as_deref() {
                Some("income") => CategoryKind::Income,
                Some("expense") => CategoryKind::Expense,
                _ => CategoryKind::NotCounted,
            };
            out.push((id(&node, CategoryId::parse)?, need(v.text(&node, vocab::LABEL)?)?, kind));
        }
        out.sort_by(|a, b| (&a.1, &a.0).cmp(&(&b.1, &b.0)));
        Ok(out)
    }

    /// Every account, with his name for it if it has one.
    ///
    /// # Errors
    /// The records are damaged.
    pub fn account_names(&self) -> Result<Vec<(AccountId, Option<String>)>, QueryError> {
        let v = View(self.records().store(), None);
        let mut out = vec![];
        for node in v.all_of(class::ACCOUNT)? {
            out.push((id(&node, AccountId::parse)?, v.text(&node, vocab::LABEL)?));
        }
        out.sort();
        Ok(out)
    }
}

/// A list of categories in one change: all, or none.
///
/// # Errors
/// The list is empty, or a name is blank, taken or twice in it.
pub fn categories_change(m: &Model, list: &[(String, CategoryKind)], cx: &mut Context) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    if list.is_empty() {
        return Err(BuildError::Empty);
    }
    for (label, kind) in list {
        build::add_category(&mut work, cx, label, *kind)?;
    }
    Ok(work.finish())
}

/// A rule that takes these older ones back in the same click, so that one undo brings them back.
/// The caller names the rules of this merchant with the same or a later first day; those from
/// an earlier day stay and hold until this one begins.
///
/// # Errors
/// As for a rule; also when one of `replaces` is not a live rule, or starts earlier.
pub fn always_change(m: &Model, on: &TransactionId, always: &Always, replaces: &[AnswerId], cx: &mut Context) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    if !replaces.is_empty() {
        for old in replaces {
            is_a(&work, &old.node(), class::ALWAYS)?;
            if !work.view().live(&old.node())? {
                return Err(BuildError::NothingToUndo);
            }
            if work.view().date(&old.node(), vocab::SINCE)?.is_some_and(|s| s < always.since) {
                return Err(BuildError::RuleStays);
            }
        }
        super::answer::undo(&mut work, cx, Undo::Answers(replaces), true)?;
    }
    answer(&mut work, cx, &Decision::Always(on.clone(), always.clone()), None)?;
    Ok(work.finish())
}

/// HARVEST files one side from history from now on.
///
/// # Errors
/// The day does not exist.
pub fn history_change(m: &Model, business: bool, since: Date, cx: &mut Context) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    let since = day(since)?;
    let answer = work.answer(cx, class::FILES_FROM_HISTORY, None, None)?;
    work.state(&answer, vocab::SIDE, lit::text(if business { "business" } else { "personal" }))?;
    work.state(&answer, vocab::SINCE, lit::date(since))?;
    work.answered_by(&answer, "history")?;
    Ok(work.finish())
}

/// HARVEST stops it again: a side fell below the limit.
///
/// # Errors
/// These are not live starts.
pub fn history_stop(m: &Model, what: &[AnswerId], cx: &mut Context) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    for start in what {
        is_a(&work, &start.node(), class::FILES_FROM_HISTORY)?;
    }
    super::answer::undo(&mut work, cx, Undo::Answers(what), true)?;
    for undo in work.answered() {
        work.answered_by(&undo, "history")?;
    }
    Ok(work.finish())
}

/// His workbooks say these charges are costs, on a card he said is only personal: they are asked
/// about again, in one click that one undo takes back. Written by HARVEST, so `h:by` says so.
///
/// # Errors
/// Nothing is named, one is named twice, or a charge or category is not in the records.
pub fn past_due_change(m: &Model, charges: &[(TransactionId, CategoryId)], cx: &mut Context) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    if charges.is_empty() {
        return Err(BuildError::Empty);
    }
    let mut seen = HashSet::new();
    for (charge, category) in charges {
        if !seen.insert(charge) {
            return Err(BuildError::SameFactTwice);
        }
        let answer = ask_again(&mut work, cx, charge, Some(category), None)?;
        work.answered_by(&answer, "workbook")?;
    }
    Ok(work.finish())
}
