//! What the ledger reads of the records: all of it at the start, and after a change the charges it
//! touched. The same code reads a store and a transaction that holds a change, so that a preview
//! and a commit cannot differ.
use super::{
    facts,
    ids::*,
    lit,
    place::{self, Anchor},
    query, said,
    view::{iri, Papers, View},
    vocab::{self, class},
    BuildError, Built, Model, QueryError, State, WriteError,
};
use crate::{
    file::{
        days::PaperDays,
        ledger::Input,
        merchant,
    },
    money::Money,
    read::{book::Outcome, Proof, Refusal},
};
use oxigraph::model::{NamedNode, NamedOrBlankNode, Term};
use std::{
    collections::BTreeSet,
    sync::Arc,
};

/// The charges a change can have altered, and whether it altered a paper.
#[derive(Default)]
struct Touched {
    charges: BTreeSet<String>,
    papers: bool,
}

fn id<T>(node: &NamedNode, parse: fn(&str) -> Option<T>) -> Result<T, QueryError> {
    parse(node.as_str()).ok_or(QueryError::Damaged("a name is not in its form"))
}

fn graph(e: QueryError) -> WriteError {
    WriteError::Graph(e.to_string())
}

/// Every node a change says something of or points to.
fn seeds(built: &Built) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for quad in built.change.remove.iter().chain(&built.change.add) {
        if let NamedOrBlankNode::NamedNode(n) = &quad.subject {
            out.insert(n.as_str().to_owned());
        }
        if let Term::NamedNode(n) = &quad.object {
            out.insert(n.as_str().to_owned());
        }
    }
    out
}

/// The charges these nodes stand with, as `v` shows them.
fn touch(v: View<'_>, seeds: &BTreeSet<String>, out: &mut Touched) -> Result<(), QueryError> {
    for seed in seeds {
        let node = iri(seed);
        if let Some(Anchor::Of(tx)) = place::anchor(v, &node)? {
            out.charges.insert(tx.into_string());
        }
        // A paper that comes or goes may change what a charge shows without saying anything of it.
        if v.is_a(&node, class::DOCUMENT)? {
            out.papers = true;
            for line in facts::lines_of_document(v, &node)? {
                out.charges.insert(facts::membership(v, &line)?.into_string());
            }
        }
        out.papers |= v.is_a(&node, class::READING)? || v.is_a(&node, class::LINE)?;
    }
    Ok(())
}

fn balances(v: View<'_>, paper: &facts::Paper) -> Result<Option<[Money; 2]>, QueryError> {
    let values = facts::values(v, &paper.statement)?;
    let money = |fact: &str| values.get(fact).and_then(|x| lit::read_money(&x.1));
    let before = match money(vocab::FIRST_BALANCE) {
        // A running list prints the balance after its top row.
        Some(after) if paper.proof == Proof::Running => {
            let mut lines = vec![];
            for line in facts::lines_of_reading(v, &paper.reading)? {
                lines.push(facts::line(v, &line)?);
            }
            let top = lines.iter().map(|l| l.region.top).min();
            let first = lines.iter().filter(|l| Some(l.region.top) == top).map(|l| l.amount.cents());
            after.cents().checked_sub(first.sum()).map(Money::from_cents)
        }
        _ => money(vocab::PREVIOUS_BALANCE),
    };
    Ok(before.zip(money(vocab::NEW_BALANCE)).map(|(a, b)| [a, b]))
}

/// The papers in force and the endings they print.
fn read_papers(v: View<'_>, input: &mut Input) -> Result<(), QueryError> {
    input.endings = said::endings_of(v)?;
    input.own_endings.clear();
    input.papers.clear();
    for paper in facts::papers(v)? {
        let account: AccountId = id(&paper.account, AccountId::parse)?;
        if let Some(ending) = &paper.ending {
            input.own_endings.push((account.clone(), ending.clone()));
        }
        // A yearly report does not show whether statements are missing.
        if paper.proof == Proof::TotalOnly {
            continue;
        }
        input.papers.push(PaperDays {
            account,
            export: paper.export,
            opening: paper.opening,
            first: paper.from,
            last: paper.to,
            balances: balances(v, &paper)?,
        });
    }
    Ok(())
}

/// Answers about a charge whose lines he has put on another charge: they count for nothing now.
fn stale(v: View<'_>) -> Result<Vec<(AnswerId, TransactionId)>, QueryError> {
    let mut out = vec![];
    let gone = Term::from(lit::text("no-source"));
    for tx in v.subjects(vocab::HELD, gone.as_ref())? {
        // A paper that is only out still has its lines here, and the answers return with it.
        if !facts::lines_of(v, &tx)?.is_empty() {
            continue;
        }
        for kind in [class::FILING, class::OVERRIDE, class::PAID_FROM, class::SAME_MONEY, class::NOT_SAME] {
            for answer in v.answers(&tx, kind)? {
                out.push((id(&answer, AnswerId::parse)?, id(&tx, TransactionId::parse)?));
            }
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// One key and one carrier for each distinct text, kept from one change to the next.
fn note_keys(input: &mut Input, texts: &[String]) {
    for text in texts {
        if !input.keys.contains_key(text) {
            Arc::make_mut(&mut input.keys).insert(text.clone(), merchant::key(text));
            Arc::make_mut(&mut input.carriers).insert(text.clone(), merchant::carrier(text));
        }
    }
}

/// Everything that is not a row: read after the rows, since `gone` is what they lack.
fn read_rest(v: View<'_>, input: &mut Input) -> Result<(), QueryError> {
    input.answers = said::answers_of(v)?;
    let rules = input.answers.rules.iter().map(|r| &r.on);
    let named: BTreeSet<&TransactionId> = rules.chain(input.answers.joins.iter().flatten()).collect();
    let mut gone = vec![];
    for charge in named.into_iter().filter(|t| !input.rows.contains_key(*t)) {
        gone.extend(said::on_charge(v, &charge.node())?);
    }
    for charge in &gone {
        note_keys(input, &charge.texts);
    }
    input.gone = gone;
    input.stale = stale(v)?;
    Ok(())
}

fn read_row(v: View<'_>, tx: &NamedNode, input: &mut Input) -> Result<(), QueryError> {
    if let Some((_, row)) = query::row(v, tx)? {
        note_keys(input, &row.texts);
        input.rows.insert(row.id.clone(), Arc::new(row));
    }
    Ok(())
}

/// Brings `input` up to the records with a change in, which `v` shows.
fn reread(v: View<'_>, seeds: &BTreeSet<String>, mut touched: Touched, input: &mut Input) -> Result<(), QueryError> {
    touch(v, seeds, &mut touched)?;
    for charge in &touched.charges {
        let tx = iri(charge);
        input.rows.remove(&id(&tx, TransactionId::parse)?);
        if v.is_a(&tx, class::TRANSACTION)? {
            read_row(v, &tx, input)?;
        }
    }
    if touched.papers {
        read_papers(v, input)?;
    }
    read_rest(v, input)
}

impl Model {
    /// The documents that wait to be read or were refused. A workbook of a past year, or one with
    /// no amounts, or an export of HARVEST that came back, is known and holds no payment, so it keeps
    /// no year from being complete.
    fn waiting_documents(&self) -> Result<Vec<DocumentId>, QueryError> {
        let mut out = vec![];
        for node in View(self.records().store(), None).all_of(class::DOCUMENT)? {
            let document: DocumentId = id(&node, DocumentId::parse)?;
            let waits = match self.document(&document)? {
                State::Waiting => true,
                State::Refused { name, .. } => {
                    ![Outcome::Past, Outcome::Blank].iter().any(|known| known.name() == name) && name != Refusal::OwnExport.name()
                }
                State::In(_) | State::Out(_) => false,
            };
            if waits {
                out.push(document);
            }
        }
        Ok(out)
    }

    /// Whether HARVEST ever began to file this side from history, undone or not.
    pub(crate) fn ever_filed_from_history(&self, business: bool) -> Result<bool, BuildError> {
        let v = View(self.records().store(), None);
        let side = if business { "business" } else { "personal" };
        for answer in v.all_of(class::FILES_FROM_HISTORY)? {
            if v.text(&answer, vocab::SIDE)?.as_deref() == Some(side) {
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Everything the ledger works from.
    pub(crate) fn ledger_input(&self) -> Result<Input, QueryError> {
        let papers = Papers::default();
        let v = View(self.records().store(), Some(&papers));
        let mut input = Input::default();
        for tx in v.all_of(class::TRANSACTION)? {
            read_row(v, &tx, &mut input)?;
        }
        read_papers(v, &mut input)?;
        read_rest(v, &mut input)?;
        input.documents = self.waiting_documents()?;
        Ok(input)
    }

    /// What a change can touch, as the records are before it.
    fn touched_before(&self, seeds: &BTreeSet<String>) -> Result<Touched, WriteError> {
        let mut out = Touched::default();
        touch(View(self.records().store(), None), seeds, &mut out).map_err(graph)?;
        Ok(out)
    }

    /// The input as a commit of `built` would leave it. Which files wait is left as it is: it
    /// changes no figure.
    pub(crate) fn input_after(&self, built: &Built, input: &Input) -> Result<Input, WriteError> {
        let seeds = seeds(built);
        let touched = self.touched_before(&seeds)?;
        let mut next = input.clone();
        self.try_read(built, |v| reread(v, &seeds, touched, &mut next))?;
        Ok(next)
    }

    /// Commits, and brings `input` up to it.
    pub(crate) fn commit_and_read(&mut self, built: Built, input: &mut Input) -> Result<i64, WriteError> {
        let seeds = seeds(&built);
        let touched = self.touched_before(&seeds)?;
        let number = self.commit(built)?;
        // Written: from here a failure leaves the file ahead of what is shown.
        let papers = Papers::default();
        reread(View(self.records().store(), Some(&papers)), &seeds, touched, input).map_err(|_| WriteError::Broken)?;
        input.documents = self.waiting_documents().map_err(|_| WriteError::Broken)?;
        Ok(number)
    }
}
