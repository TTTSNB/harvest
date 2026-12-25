//! The records model: facts, answers, sources and their rules.
mod answer;
mod books;
mod build;
mod carry;
#[cfg(test)]
mod carry_tests;
pub mod check;
mod facts;
mod files;
mod guard;
pub mod ids;
mod intake;
mod pair;
mod place;
pub mod lit;
#[cfg(test)]
mod oracle;
pub mod probe;
mod query;
mod rows;
pub(crate) use rows::Facts;
mod said;
mod same;
mod shapes;
mod state;
mod view;
pub mod vocab;
mod work;

pub use build::*;
pub use carry::{apply_floors, Cleared, NO_ROOM, bring, restore_floors, restore_into, BringError, Carried, CarriedFile, Numbers, Plan, Sure, LEAP, LEAP_EXPORTS};
pub use files::*;
pub use said::{
    account_change, always_change, categories_change, party_change, history_change, history_stop, kind_change, past_due_change, rename_change, Always, AlwaysUse, Answers, AskAgain, ExportKept, ExportSaid, HeadingSaid, KeptFigure, EXPORT_PLACES, PastBook, Party, FilesFromHistory, OnCharge, Owned, Owner, PaidFrom, Role, Rule as AlwaysRule, Standing, UsedFor, Whose,
};
pub use query::{Current, Did, Fact, Held, OnPaper, Other, Past, QueryError, Row, Slot, Source, Spot, State};
pub use same::{LookAlike, Scan, Twin};

use crate::{graph::{Change, CommitError, Records}, journal, read};
use oxigraph::model::{GraphName, NamedNode, Quad, Term};
use std::{
    cell::RefCell,
    collections::HashMap,
    sync::{Mutex, PoisonError},
};

/// The records with the rules that guard them.
pub struct Model {
    records: Records,
    reader_version: u32,
    /// The statements of readings already in the journal, kept from one change to the next: what
    /// is written never changes.
    known: Mutex<HashMap<NamedNode, facts::Paper>>,
    /// For the oracle test: find a line's candidates by its amount alone.
    by_amount: bool,
    /// The version a term came in: its row raises the number the records say.
    since: fn(&str) -> u32,
}

fn since(term: &str) -> u32 {
    vocab::TERMS.iter().find(|t| t.0 == term).map_or(1, |t| t.1)
}

#[derive(Debug, thiserror::Error)]
pub enum OpenError {
    #[error("These records were made by a newer version of HARVEST. Update the app to open them.")]
    Newer(i64),
    #[error("the records say no version and are damaged")]
    NoVersion,
    #[error("the records could not be read: {0}")]
    Graph(String),
}

#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    #[error("the records changed since this was prepared")]
    Stale,
    #[error("the change does not pass a check")]
    Rejected(Vec<Breach>),
    #[error(transparent)]
    Journal(#[from] journal::Error),
    #[error("the records could not be checked: {0}")]
    Graph(String),
    #[error("the change was saved but not shown: open HARVEST again")]
    Broken,
}

#[derive(Clone, PartialEq, Eq)]
pub struct Breach {
    pub rule: Rule,
    pub node: String,
    pub message: &'static str,
}
impl std::fmt::Debug for Breach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Breach({:?}: {})", self.rule, self.message)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rule {
    Shape(&'static str),
    NotThere,
    AlreadyThere,
    NotCanonical,
    UnknownTerm,
    OneFact,
    Placement,
    /// A paper number, or the number of an export in its year, that another has.
    Unique,
}

impl Model {
    /// Opening writes nothing.
    ///
    /// # Errors
    /// The records are newer than this build, or say no version.
    pub fn open(records: Records) -> Result<Model, OpenError> {
        let model = Model { records, reader_version: read::VERSION, by_amount: false, since, known: Mutex::default() };
        match model.version().map_err(OpenError::Graph)? {
            Some(v) if v > i64::from(vocab::MODEL_VERSION) => Err(OpenError::Newer(v)),
            None if !model.records.is_empty() => Err(OpenError::NoVersion),
            _ => Ok(model),
        }
    }

    fn version(&self) -> Result<Option<i64>, String> {
        view::View(self.records.store(), None).int(&place::records_node(), vocab::MODEL_VERSION_OF)
    }

    /// The change with the version number raised, when it is the first to use a later term.
    fn versioned(&self, change: Change) -> Result<Change, WriteError> {
        let stored = self.version().map_err(WriteError::Graph)?;
        let class_of = |q: &Quad| match &q.object {
            Term::NamedNode(c) if q.predicate.as_str() == vocab::RDF_TYPE => (self.since)(c.as_str()),
            _ => 1,
        };
        let needed = change.add.iter().map(|q| (self.since)(q.predicate.as_str()).max(class_of(q))).max().unwrap_or(1);
        let mut out = change;
        if stored.is_none_or(|v| v < i64::from(needed)) {
            let number = |v: i64| {
                let p = NamedNode::new_unchecked(vocab::MODEL_VERSION_OF);
                Quad::new(place::records_node(), p, lit::int(v), GraphName::from(place::shared()))
            };
            out.remove.extend(stored.map(number));
            out.add.push(number(i64::from(needed)));
        }
        Ok(out)
    }

    /// Steps 1 to 4: the change built on this journal, applied and checked, not yet written.
    fn prepared(&self, built: &Built) -> Result<Change, WriteError> {
        self.fresh(built)?;
        self.versioned(Change { remove: built.change.remove.clone(), add: built.change.add.clone() })
    }
    fn fresh(&self, built: &Built) -> Result<(), WriteError> {
        if built.built_on == self.records.len() { Ok(()) } else { Err(WriteError::Stale) }
    }

    /// Steps 1 to 4 of a commit, then rolls back.
    ///
    /// # Errors
    /// What a commit would be refused with.
    pub fn check(&self, built: &Built) -> Result<(), WriteError> {
        let change = self.prepared(built)?;
        let mut guard = guard::Guard::new(&change).map_err(WriteError::Graph)?;
        self.records.try_with(&change, &mut guard).map_err(written)
    }

    /// What a commit would leave, read and then rolled back.
    ///
    /// # Errors
    /// What a commit would be refused with.
    pub(crate) fn try_read<T>(&self, built: &Built, read: impl FnOnce(view::View<'_>) -> Result<T, QueryError>) -> Result<T, WriteError> {
        let change = self.prepared(built)?;
        let mut guard = guard::Guard::new(&change).map_err(WriteError::Graph)?;
        // A copy of what is known: what a change that is rolled back shows must not be kept.
        let papers = self.known();
        let found = self.records.try_read(&change, &mut guard, |t| read(view::View(t, Some(&papers)))).map_err(written)?;
        found.map_err(|e| WriteError::Graph(e.to_string()))
    }

    /// Returns the row number.
    ///
    /// # Errors
    /// Nothing is written, but for `Broken`: the file is then ahead of the screen.
    pub fn commit(&mut self, built: Built) -> Result<i64, WriteError> {
        self.fresh(&built)?;
        let change = self.versioned(built.change)?;
        let mut guard = guard::Guard::new(&change).map_err(WriteError::Graph)?;
        self.records.commit_with(&change, &mut guard).map_err(written)
    }

    pub fn records(&self) -> &Records {
        &self.records
    }
    /// The records again, without the model: the one connection that writes comes back whole.
    pub(crate) fn into_records(self) -> Records {
        self.records
    }
    /// For tests only: look for candidates the slow way, which must change nothing.
    #[doc(hidden)]
    pub fn pretend_slow_lookups(&mut self) {
        self.by_amount = true;
    }
    pub(crate) fn known(&self) -> view::Papers {
        RefCell::new(self.known.lock().unwrap_or_else(PoisonError::into_inner).clone())
    }
    /// Only for what was read before anything was written: a change that is rolled back must
    /// leave nothing behind.
    pub(crate) fn remember(&self, papers: &view::Papers) {
        *self.known.lock().unwrap_or_else(PoisonError::into_inner) = papers.borrow().clone();
    }
    pub(crate) fn by_amount(&self) -> bool {
        self.by_amount
    }
    /// For tests only: terms came in as `since` says, as in a later version of the model.
    #[doc(hidden)]
    pub fn pretend_since(&mut self, since: fn(&str) -> u32) {
        self.since = since;
    }
    /// For tests only: read the files as a later version of the reader would.
    #[doc(hidden)]
    pub fn pretend_reader_version(&mut self, version: u32) {
        self.reader_version = version;
    }
}

fn written(error: CommitError<WriteError>) -> WriteError {
    match error {
        CommitError::Refused(e) => e,
        CommitError::Journal(e) => WriteError::Journal(e),
        CommitError::Graph(e) => WriteError::Graph(e),
        CommitError::Broken => WriteError::Broken,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::{DataKey, Journal};

    /// T20: a term marked version 2 raises the number with its own row, and not before.
    #[test]
    fn a_later_term_raises_the_version_with_its_row() {
        let dir = tempfile::tempdir().expect("a folder");
        let journal = Journal::open(&dir.path().join("j"), &DataKey::from_bytes([1; 32])).expect("opens");
        let mut model = Model::open(Records::load(journal).expect("loads")).expect("a model");
        model.since = |term| if term.ends_with("#Account") { 2 } else { 1 };
        let add = |model: &mut Model, class: &str, local: &str, label: bool| {
            let node = NamedNode::new_unchecked(format!("{}{local}", vocab::ID));
            let quad = |p: &str, o: Term| Quad::new(node.clone(), NamedNode::new_unchecked(p), o, GraphName::from(place::shared()));
            let mut add = vec![quad(vocab::RDF_TYPE, NamedNode::new_unchecked(class).into())];
            if label {
                add.push(quad(vocab::LABEL, lit::text("Fuel").into()));
                add.push(quad(vocab::KIND, lit::text("expense").into()));
            }
            let built = Built { change: Change { remove: vec![], add }, built_on: model.records.len(), click: None, answers: vec![], lone: vec![] };
            model.commit(built).expect("commits");
            (model.records.len(), model.version().expect("reads"))
        };
        assert_eq!(add(&mut model, vocab::class::CATEGORY, "c/1", true), (1, Some(1)));
        assert_eq!(add(&mut model, vocab::class::ACCOUNT, "a/1", false), (2, Some(2)));
    }
}
