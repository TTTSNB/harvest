//! A file that is stored and not yet read, and the list of all files.
use super::*;
use super::work::Work;
use crate::read::{Date, Kind, Method, Proof};
use std::collections::{HashMap, HashSet};

/// The `h:Document` alone, for a file nobody has read. `None`: it is known.
///
/// # Errors
/// The records could not be read.
pub fn store_change(m: &Model, f: &File, cx: &mut Context) -> Result<Option<Built>, BuildError> {
    let mut work = Work::new(m)?;
    let document = intake::document_of(&f.sha256);
    if work.view().is_a(&document, vocab::class::DOCUMENT)? {
        return Ok(None);
    }
    intake::add_document(&mut work, cx, f, &document)?;
    Ok(Some(work.finish()))
}

/// Gives each of these files its number, if it has none: one change for all of them, however many.
/// The numbers go on from the highest ever given, by first day, then the time added, then the id.
///
/// # Errors
/// Nothing is named, a file twice, or one that is not in the records.
pub fn numbers_change(m: &Model, documents: &[ids::DocumentId], _cx: &mut Context) -> Result<Option<Built>, BuildError> {
    if documents.is_empty() {
        return Err(BuildError::Empty);
    }
    let mut work = Work::new(m)?;
    let (mut seen, mut todo) = (HashSet::new(), vec![]);
    let v = work.view();
    for document in documents {
        if !seen.insert(document) {
            return Err(BuildError::SameFactTwice);
        }
        let node = document.node();
        if !v.is_a(&node, vocab::class::DOCUMENT)? {
            return Err(BuildError::Unknown);
        }
        // A number is given once and never changes.
        if v.object(&node, vocab::PAPER_NUMBER)?.is_some() {
            continue;
        }
        let first = facts::in_force(v, &node)?.map(|paper| paper.from);
        let added = v.object(&node, vocab::ADDED_AT)?.and_then(|t| lit::read_time(&t)).map_or(0, |t| t.0);
        todo.push((first.is_none(), first, added, document.as_str().to_owned(), node));
    }
    if todo.is_empty() {
        return Ok(None);
    }
    // After the highest of any file there is, taken out or not: a number is never given again.
    // And after the floor, which says that numbers may have been given that these records cannot show.
    let mut next = v.int(&place::records_node(), vocab::PAPERS_ABOVE)?.unwrap_or(0) + 1;
    for node in v.all_of(vocab::class::DOCUMENT)? {
        next = next.max(v.int(&node, vocab::PAPER_NUMBER)?.unwrap_or(0) + 1);
    }
    // Files with a first day come first, by it; the others by when they were added; then by id.
    todo.sort();
    for (.., node) in todo {
        work.state(&node, vocab::PAPER_NUMBER, lit::int(next))?;
        next += 1;
    }
    Ok(Some(work.finish()))
}

/// An account as its papers in force show it.
#[derive(Clone, PartialEq, Eq)]
pub struct AccountPapers {
    /// The layout of the newest of them.
    pub kind: String,
    pub ending: Option<String>,
    pub from: Date,
    pub to: Date,
}

/// The hash of every file the records name, sound or not.
///
/// # Errors
/// The graph could not be read: not the same as no files.
pub(crate) fn hashes(records: &crate::graph::Records) -> Result<Vec<[u8; 32]>, String> {
    let all = view::View(records.store(), None).all_of(vocab::class::DOCUMENT)?;
    Ok(all.iter().filter_map(|n| ids::DocumentId::parse(n.as_str())).map(|id| id.sha256()).collect())
}

/// The latest time written anywhere in the records, in seconds since 1970.
pub(crate) fn last_time(records: &crate::graph::Records) -> Option<i64> {
    records.store().iter().filter_map(Result::ok).filter_map(|q| lit::read_time(&q.object)).map(|t| t.0).max()
}

/// A file as the list of documents shows it.
#[derive(Clone, PartialEq, Eq)]
pub struct DocRow {
    pub id: ids::DocumentId,
    pub name: String,
    pub added: lit::Time,
    pub bytes: u64,
    pub media_type: String,
    pub state: State,
    pub period: Option<[Date; 2]>,
    pub lines: u32,
    pub account: Option<ids::AccountId>,
    /// The highest version of the reader that has read it.
    pub read_by: Option<u32>,
    /// Lines whose charge another paper in force shows. `None`: the records could not be read.
    pub known: Option<u32>,
    /// Rows that are set aside.
    pub aside: u32,
    /// Charges left pending. `None`: the records could not be read.
    pub pending: Option<u32>,
    pub method: Option<Method>,
    pub proof: Option<Proof>,
    /// The row or line at which a file was last refused.
    pub at: Option<u32>,
}

impl ids::DocumentId {
    /// The file's hash: the one thing that is read out of an IRI.
    pub fn sha256(&self) -> [u8; 32] {
        let hex = self.as_str().rsplit('/').next().unwrap_or_default().as_bytes();
        std::array::from_fn(|i| {
            let pair = hex.get(2 * i..2 * i + 2).and_then(|p| std::str::from_utf8(p).ok());
            pair.and_then(|p| u8::from_str_radix(p, 16).ok()).unwrap_or_default()
        })
    }
}

impl Model {
    /// The number of every file that has one.
    ///
    /// # Errors
    /// The records could not be read.
    pub fn paper_numbers(&self) -> Result<std::collections::BTreeMap<ids::DocumentId, u32>, QueryError> {
        let v = view::View(self.records.store(), None);
        let mut out = std::collections::BTreeMap::new();
        for node in v.all_of(vocab::class::DOCUMENT)? {
            let Some(number) = v.int(&node, vocab::PAPER_NUMBER)? else { continue };
            let id = ids::DocumentId::parse(node.as_str()).ok_or(QueryError::Damaged("a file's name is not in its form"))?;
            out.insert(id, u32::try_from(number).map_err(|_| QueryError::Damaged("a number is out of range"))?);
        }
        Ok(out)
    }

    /// Every file, by the time it was added, then its name, then its id. A file whose record is
    /// damaged is still listed.
    pub fn documents(&self) -> Vec<DocRow> {
        let v = view::View(self.records.store(), None);
        let all = v.all_of(vocab::class::DOCUMENT).unwrap_or_default();
        let ids = all.iter().filter_map(|n| ids::DocumentId::parse(n.as_str()));
        let papers = view::Papers::default();
        let mut counting = Counting::new(view::View(self.records.store(), Some(&papers)));
        let mut out: Vec<DocRow> = ids.map(|id| self.doc_row(&mut counting, id)).collect();
        out.sort_by(|a, b| (a.added.0, &a.name, &a.id).cmp(&(b.added.0, &b.name, &b.id)));
        out
    }

    /// The head when the records had `length` rows.
    pub fn head_at(&self, length: i64) -> Option<[u8; 32]> { self.records.head_at(length) }
    /// Puts back the key row that a backup still has.
    ///
    /// # Errors
    /// The row is not proven under this key, or could not be written.
    pub fn mend_slot(&mut self, row: &journal::SlotRow) -> Result<(), journal::Error> { self.records.mend_slot(row) }

    fn doc_row(&self, counting: &mut Counting<'_>, id: ids::DocumentId) -> DocRow {
        let (v, node) = (counting.v, id.node());
        let text = |p| v.text(&node, p).ok().flatten().unwrap_or_default();
        let found = facts::in_force(v, &node);
        let lines = match &found {
            Ok(Some(paper)) => counting.lines(&paper.reading),
            _ => Ok(vec![]),
        };
        // A count that could not be read is not a count of nothing.
        let (known, pending) = match (&found, &lines) {
            (Ok(None), _) => (Some(0), Some(0)),
            (Ok(Some(paper)), Ok(all)) => (known(counting, paper, all).ok(), left_pending(counting, paper, all).ok()),
            _ => (None, None),
        };
        let paper = found.ok().flatten();
        let listed = lines.map_or(0, |l| l.len());
        let readings = facts::readings(v, &node).unwrap_or_default();
        DocRow {
            name: text(vocab::FILE_NAME),
            added: v.object(&node, vocab::ADDED_AT).ok().flatten().and_then(|t| lit::read_time(&t)).unwrap_or(lit::Time(0)),
            bytes: v.int(&node, vocab::BYTE_COUNT).ok().flatten().and_then(|n| u64::try_from(n).ok()).unwrap_or(0),
            media_type: text(vocab::MEDIA_TYPE),
            state: self.document(&id).unwrap_or(State::Waiting),
            period: paper.as_ref().map(|p| [p.from, p.to]),
            lines: u32::try_from(listed).unwrap_or(u32::MAX),
            account: paper.as_ref().and_then(|p| ids::AccountId::parse(p.account.as_str())),
            read_by: readings.iter().filter_map(|r| v.int(r, vocab::READER_VERSION).ok().flatten()).max().and_then(|n| u32::try_from(n).ok()),
            known,
            aside: paper.as_ref().and_then(|p| v.quads(&p.statement, vocab::SET_ASIDE).ok()).map_or(0, |q| count(q.len())),
            pending,
            method: paper.as_ref().map(|p| if p.export { Method::Table } else { Method::Text }),
            proof: paper.as_ref().map(|p| p.proof),
            at: refused_at(v, &readings),
            id,
        }
    }
}

/// A file as intake's queue needs it: no lines, no period, no other look through the records.
#[derive(Clone, PartialEq, Eq)]
pub struct Queued {
    pub id: ids::DocumentId,
    pub name: String,
    pub added: lit::Time,
    pub media_type: String,
    pub state: State,
    /// The highest version of the reader that has read it.
    pub read_by: Option<u32>,
}

/// The number of a replaced card changes, and he knows the one in his hand.
fn newest_ending(papers: &[facts::Paper]) -> Option<String> {
    papers.iter().filter(|p| p.ending.is_some()).max_by_key(|p| p.to).and_then(|p| p.ending.clone())
}

/// Keeps a file that is not in force out: "Leave it out". An undo brings the question back.
///
/// # Errors
/// The document is unknown, in force or out already.
pub fn leave_out_change(m: &Model, d: &ids::DocumentId, cx: &mut Context) -> Result<Built, BuildError> {
    leave_out_change_in(m, d, None, cx)
}

/// "Stop counting" for a file that counts, "Leave it out" for one that does not: one command for
/// the file he does not want in his year. Either is an answer of his that an undo takes back; the
/// second moves no figure.
///
/// # Errors
/// The document is unknown, or out already.
pub fn take_out_change(m: &Model, d: &ids::DocumentId, cx: &mut Context) -> Result<Built, BuildError> {
    if matches!(m.document(d), Ok(State::In(_))) {
        super::build::remove_change(m, d, None, cx)
    } else {
        leave_out_change(m, d, cx)
    }
}

/// The same as part of `click`, which one undo takes back whole.
///
/// # Errors
/// As `leave_out_change`.
pub fn leave_out_change_in(m: &Model, d: &ids::DocumentId, click: Option<&ids::ClickId>, cx: &mut Context) -> Result<Built, BuildError> {
    let mut work = Work::new(m)?;
    if let Some(click) = click {
        work.use_click(click.node());
    }
    let document = d.node();
    if !work.view().is_a(&document, vocab::class::DOCUMENT)? {
        return Err(BuildError::Unknown);
    }
    if facts::in_force(work.view(), &document)?.is_some() || work.view().kept_out(&document)?.is_some() {
        return Err(BuildError::AlreadyIn);
    }
    work.answer(cx, vocab::class::REMOVAL, Some(&document), None)?;
    Ok(work.finish())
}

impl Model {
    /// The rows of these files, in the order given: a list is made a part at a time, so that
    /// nothing else waits for all of it.
    pub fn rows_of(&self, ids: &[ids::DocumentId]) -> Vec<DocRow> {
        let papers = view::Papers::default();
        let mut counting = Counting::new(view::View(self.records.store(), Some(&papers)));
        ids.iter().map(|id| self.doc_row(&mut counting, id.clone())).collect()
    }

    /// Every file in the order of `documents`, without what a row of the list costs.
    pub fn queue(&self) -> Vec<Queued> {
        let v = view::View(self.records.store(), None);
        let all = v.all_of(vocab::class::DOCUMENT).unwrap_or_default();
        let mut out: Vec<Queued> = all
            .iter()
            .filter_map(|n| ids::DocumentId::parse(n.as_str()))
            .map(|id| {
                let node = id.node();
                let text = |p| v.text(&node, p).ok().flatten().unwrap_or_default();
                let readings = facts::readings(v, &node).unwrap_or_default();
                Queued {
                    name: text(vocab::FILE_NAME),
                    added: v.object(&node, vocab::ADDED_AT).ok().flatten().and_then(|t| lit::read_time(&t)).unwrap_or(lit::Time(0)),
                    media_type: text(vocab::MEDIA_TYPE),
                    state: self.document(&id).unwrap_or(State::Waiting),
                    read_by: readings.iter().filter_map(|r| v.int(r, vocab::READER_VERSION).ok().flatten()).max().and_then(|n| u32::try_from(n).ok()),
                    id,
                }
            })
            .collect();
        out.sort_by(|a, b| (a.added.0, &a.name, &a.id).cmp(&(b.added.0, &b.name, &b.id)));
        out
    }

    /// The charges of every year that are held until he answers, in order of id.
    pub fn not_answered(&self) -> Vec<ids::TransactionId> {
        let held = oxigraph::model::NamedNodeRef::new_unchecked(vocab::HELD);
        let word = lit::text("not-answered");
        let found = self.records.store().quads_for_pattern(None, Some(held), Some((&word).into()), None);
        let mut out: Vec<ids::TransactionId> = found
            .filter_map(Result::ok)
            .filter_map(|q| match q.subject {
                oxigraph::model::NamedOrBlankNode::NamedNode(n) => ids::TransactionId::parse(n.as_str()),
                _ => None,
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// The account of every document in force, from one look at the papers.
    pub fn paper_accounts(&self) -> std::collections::HashMap<ids::DocumentId, ids::AccountId> {
        let papers = facts::papers(view::View(self.records.store(), None)).unwrap_or_default();
        papers.iter().filter_map(|p| Some((ids::DocumentId::parse(p.document.as_str())?, ids::AccountId::parse(p.account.as_str())?))).collect()
    }

    /// What the papers in force say of an account.
    pub fn account_papers(&self, account: &ids::AccountId) -> Option<AccountPapers> {
        self.accounts_papers(std::slice::from_ref(account)).pop().flatten()
    }

    /// [`Model::account_papers`] of each of these accounts. The papers are read once for all: the
    /// year's figures are looked at after each click, and one reading for each account was most of
    /// their time.
    pub fn accounts_papers(&self, accounts: &[ids::AccountId]) -> Vec<Option<AccountPapers>> {
        let Ok(papers) = facts::papers(view::View(self.records.store(), None)) else { return accounts.iter().map(|_| None).collect() };
        let of = |account: &ids::AccountId| {
            let node = account.node();
            let own: Vec<_> = papers.iter().filter(|p| p.account == node).cloned().collect();
            let newest = own.iter().max_by_key(|p| p.to)?;
            Some(AccountPapers {
                kind: newest.layout.clone(),
                ending: newest_ending(&own),
                from: own.iter().map(|p| p.from).min()?,
                to: newest.to,
            })
        };
        accounts.iter().map(of).collect()
    }

    /// The description a paper prints for a charge, row by row; `None` if no paper prints one.
    pub fn charge_text(&self, t: &ids::TransactionId) -> Option<String> {
        let v = view::View(self.records.store(), None);
        for line in facts::current_lines(v, &self.charge(t).ok()?).ok()? {
            let mut rows: Vec<(u32, String)> = v.pointing(vocab::OF, &line.id).ok()?.into_iter()
                .filter_map(|node| {
                    let row = node.as_str().rsplit('/').next()?.parse().ok()?;
                    Some((row, v.text(&node, vocab::DESCRIPTION).ok()??))
                })
                .collect();
            if !rows.is_empty() {
                rows.sort();
                return Some(rows.into_iter().map(|r| r.1).collect::<Vec<_>>().join(" "));
            }
        }
        None
    }

    /// The ending that the newest paper in force prints for this account.
    pub fn account_ending(&self, account: &ids::AccountId) -> Option<String> {
        let node = account.node();
        let papers = facts::papers(view::View(self.records.store(), None)).ok()?;
        newest_ending(&papers.into_iter().filter(|p| p.account == node).collect::<Vec<_>>())
    }
}

/// Where the newest refusal of a file points.
pub(super) fn refused_at(v: view::View<'_>, readings: &[oxigraph::model::NamedNode]) -> Option<u32> {
    let refused = readings.iter().filter(|r| v.text(r, vocab::REFUSAL).ok().flatten().is_some());
    let newest = refused.max_by_key(|r| v.int(r, vocab::NUMBER).ok().flatten())?;
    let region = lit::read_region(&v.object(newest, vocab::REFUSED_AT).ok()??)?;
    u32::try_from(region.top).ok()
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// What one list of documents looks up once and keeps while it is made, and no longer: a row is
/// counted without reading each line of each charge in full.
struct Counting<'a> {
    v: view::View<'a>,
    moved: view::Read<Moved>,
    /// Each reading asked about: its document, and the reading in force for that.
    readings: HashMap<NamedNode, (NamedNode, Option<NamedNode>)>,
}

/// The lines that a pairing answer puts with another charge than the one written on them.
#[derive(Default)]
struct Moved {
    away: HashMap<NamedNode, NamedNode>,
    came: HashMap<NamedNode, Vec<NamedNode>>,
}

/// What a count needs of a line of the paper of a row.
struct PaperLine {
    charge: NamedNode,
    pending: bool,
}

/// Only a line that follows one that a pairing answer is about can be elsewhere than written.
fn moved(v: view::View<'_>) -> view::Read<Moved> {
    let mut out = Moved::default();
    let mut seen = HashSet::new();
    for answer in v.all_of(vocab::class::PAIRING)? {
        let Some(about) = v.node(&answer, vocab::ABOUT)? else { continue };
        for line in facts::followers(v, &about)? {
            if !seen.insert(line.clone()) {
                continue;
            }
            let Some(written) = v.node(&line, vocab::PAIRED_WITH)? else { continue };
            let charge = facts::membership(v, &line)?;
            if charge != written {
                out.came.entry(charge.clone()).or_default().push(line.clone());
                out.away.insert(line, charge);
            }
        }
    }
    Ok(out)
}

fn is_pending(v: view::View<'_>, line: &NamedNode) -> view::Read<bool> {
    let kind = v.text(line, vocab::PRINTED_KIND)?.ok_or("a kind is missing")?;
    Ok(kind == facts::kind_name(Kind::Pending))
}

impl<'a> Counting<'a> {
    fn new(v: view::View<'a>) -> Self {
        Counting { v, moved: moved(v), readings: HashMap::new() }
    }

    fn moved(&self) -> view::Read<&Moved> {
        self.moved.as_ref().map_err(Clone::clone)
    }

    /// The lines a reading wrote or confirmed: what has a charge written on it is a line. One
    /// that cannot be read is listed all the same, and no count is made of its paper.
    fn lines(&self, reading: &NamedNode) -> view::Read<Vec<view::Read<PaperLine>>> {
        let mut out = vec![];
        for p in [vocab::PROV_GENERATED_BY, vocab::CONFIRMED_BY] {
            for line in self.v.pointing(p, reading)? {
                if let Some(written) = self.v.node(&line, vocab::PAIRED_WITH)? {
                    out.push(self.line(&line, written));
                }
            }
        }
        Ok(out)
    }

    /// A line without an amount under its usual name is read in full, which says what is wrong
    /// with it.
    fn line(&self, line: &NamedNode, written: NamedNode) -> view::Read<PaperLine> {
        let amount = view::iri(&format!("{}/amount", line.as_str()));
        if self.v.object(&amount, vocab::AMOUNT)?.is_none() {
            facts::line(self.v, line)?;
        }
        let charge = self.moved()?.away.get(line).cloned().unwrap_or(written);
        Ok(PaperLine { charge, pending: is_pending(self.v, line)? })
    }

    /// Every line that belongs to a charge, now or when last current.
    fn lines_of(&self, charge: &NamedNode) -> view::Read<Vec<NamedNode>> {
        let moved = self.moved()?;
        let mut out = self.v.pointing(vocab::PAIRED_WITH, charge)?;
        out.retain(|line| !moved.away.contains_key(line));
        out.extend(moved.came.get(charge).into_iter().flatten().cloned());
        Ok(out)
    }

    /// The document of a line, if the reading in force for it shows the line.
    fn showing(&mut self, line: &NamedNode) -> view::Read<Option<NamedNode>> {
        let v = self.v;
        let written = v.node(line, vocab::PROV_GENERATED_BY)?.ok_or("a reading is missing")?;
        let (document, in_force) = match self.readings.get(&written) {
            Some(found) => found.clone(),
            None => {
                let document = v.node(&written, vocab::PROV_USED)?.ok_or("a document is missing")?;
                let found = (document.clone(), v.node(&document, vocab::CURRENT_READING)?);
                self.readings.insert(written.clone(), found.clone());
                found
            }
        };
        let Some(in_force) = in_force else { return Ok(None) };
        let shows = in_force == written || v.nodes(line, vocab::CONFIRMED_BY)?.contains(&in_force);
        Ok(shows.then_some(document))
    }
}

/// The lines whose charge another paper in force shows.
fn known(counting: &mut Counting<'_>, paper: &facts::Paper, lines: &[view::Read<PaperLine>]) -> view::Read<u32> {
    let mut known = 0;
    for line in lines {
        let line = line.as_ref().map_err(Clone::clone)?;
        for other in counting.lines_of(&line.charge)? {
            if counting.showing(&other)?.is_some_and(|document| document != paper.document) {
                known += 1;
                break;
            }
        }
    }
    Ok(count(known))
}

/// The charges of this paper that are left pending: every current line says the money had not
/// moved for good, he has not filed it, and no line of the account with the same id asks.
fn left_pending(counting: &mut Counting<'_>, paper: &facts::Paper, lines: &[view::Read<PaperLine>]) -> view::Read<u32> {
    let v = counting.v;
    let read: Vec<&PaperLine> = lines.iter().map(|l| l.as_ref().map_err(Clone::clone)).collect::<view::Read<_>>()?;
    // The lines of this paper are current: a charge with one that is not pending is not left so.
    let charges: HashSet<&NamedNode> = read.iter().filter(|l| l.pending).map(|l| &l.charge).collect();
    let mut out = 0;
    'charges: for charge in charges {
        let mut current = vec![];
        for line in counting.lines_of(charge)? {
            if counting.showing(&line)?.is_some() {
                if !is_pending(v, &line)? {
                    continue 'charges;
                }
                current.push(line);
            }
        }
        if current.is_empty() || v.node(charge, vocab::FILING)?.is_some() {
            continue;
        }
        for line in &current {
            let Some(reference) = v.text(line, vocab::REFERENCE)? else { continue };
            for other in v.subjects(vocab::REFERENCE, oxigraph::model::Term::from(lit::text(&reference)).as_ref())? {
                let other = facts::line(v, &other)?;
                if other.current && other.paper.account == paper.account && other.kind.asks() {
                    continue 'charges;
                }
            }
        }
        out += 1;
    }
    Ok(out)
}
