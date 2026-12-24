//! A file that is stored and not yet read, and the list of all files.
use super::*;
use super::work::Work;
use crate::read::{Date, Kind, Method, Proof};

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
    /// Every file, by the time it was added, then its name, then its id. A file whose record is
    /// damaged is still listed.
    pub fn documents(&self) -> Vec<DocRow> {
        let v = view::View(self.records.store(), None);
        let all = v.all_of(vocab::class::DOCUMENT).unwrap_or_default();
        let ids = all.iter().filter_map(|n| ids::DocumentId::parse(n.as_str()));
        let mut out: Vec<DocRow> = ids.map(|id| self.doc_row(v, id)).collect();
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

    fn doc_row(&self, v: view::View<'_>, id: ids::DocumentId) -> DocRow {
        let node = id.node();
        let text = |p| v.text(&node, p).ok().flatten().unwrap_or_default();
        let found = facts::in_force(v, &node);
        // A count that could not be read is not a count of nothing.
        let counted = |count: fn(view::View<'_>, &facts::Paper) -> view::Read<u32>| {
            found.as_ref().ok().and_then(|p| p.as_ref().map_or(Some(0), |p| count(v, p).ok()))
        };
        let (known, pending) = (counted(known), counted(left_pending));
        let paper = found.ok().flatten();
        let readings = facts::readings(v, &node).unwrap_or_default();
        let lines = paper.as_ref().and_then(|p| facts::lines_of_reading(v, &p.reading).ok()).map_or(0, |l| l.len());
        DocRow {
            name: text(vocab::FILE_NAME),
            added: v.object(&node, vocab::ADDED_AT).ok().flatten().and_then(|t| lit::read_time(&t)).unwrap_or(lit::Time(0)),
            bytes: v.int(&node, vocab::BYTE_COUNT).ok().flatten().and_then(|n| u64::try_from(n).ok()).unwrap_or(0),
            media_type: text(vocab::MEDIA_TYPE),
            state: self.document(&id).unwrap_or(State::Waiting),
            period: paper.as_ref().map(|p| [p.from, p.to]),
            lines: u32::try_from(lines).unwrap_or(u32::MAX),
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
        let v = view::View(self.records.store(), None);
        ids.iter().map(|id| self.doc_row(v, id.clone())).collect()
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
        let node = account.node();
        let papers = facts::papers(view::View(self.records.store(), None)).ok()?;
        let own: Vec<_> = papers.into_iter().filter(|p| p.account == node).collect();
        let newest = own.iter().max_by_key(|p| p.to)?;
        Some(AccountPapers {
            kind: newest.layout.clone(),
            ending: newest_ending(&own),
            from: own.iter().map(|p| p.from).min()?,
            to: newest.to,
        })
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
fn refused_at(v: view::View<'_>, readings: &[oxigraph::model::NamedNode]) -> Option<u32> {
    let refused = readings.iter().filter(|r| v.text(r, vocab::REFUSAL).ok().flatten().is_some());
    let newest = refused.max_by_key(|r| v.int(r, vocab::NUMBER).ok().flatten())?;
    let region = lit::read_region(&v.object(newest, vocab::REFUSED_AT).ok()??)?;
    u32::try_from(region.top).ok()
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// The lines whose charge another paper in force shows.
fn known(v: view::View<'_>, paper: &facts::Paper) -> view::Read<u32> {
    let mut known = 0;
    for line in facts::lines_of_reading(v, &paper.reading)? {
        let tx = facts::membership(v, &line)?;
        known += usize::from(facts::current_lines(v, &tx)?.iter().any(|l| l.document != paper.document));
    }
    Ok(count(known))
}

/// The charges of this paper that are left pending: every current line says the money had not
/// moved for good, he has not filed it, and no line of the account with the same id asks.
fn left_pending(v: view::View<'_>, paper: &facts::Paper) -> view::Read<u32> {
    let mut charges = std::collections::HashSet::new();
    for line in facts::lines_of_reading(v, &paper.reading)? {
        charges.insert(facts::membership(v, &line)?);
    }
    let mut out = 0;
    'charges: for tx in charges {
        let lines = facts::current_lines(v, &tx)?;
        if lines.iter().any(|l| l.kind != Kind::Pending) || lines.is_empty() || v.node(&tx, vocab::FILING)?.is_some() {
            continue;
        }
        for reference in lines.iter().filter_map(|l| l.reference.as_ref()) {
            for other in v.subjects(vocab::REFERENCE, oxigraph::model::Term::from(lit::text(reference)).as_ref())? {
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
