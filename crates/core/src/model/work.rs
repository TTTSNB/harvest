//! A builder's workbench: a store transaction that is never committed. It adds nodes, works out
//! the facts again, and keeps the difference, so a change set never removes something that is
//! absent or adds something that is there.
use super::{
    build::{BuildError, Built, Context},
    facts::{self, Paper},
    ids::{to_hex, AnswerId, ClickId},
    lit, place,
    view::{iri, Papers, Read, View},
    vocab::{self, class},
    Model,
};
use crate::graph::Change;
use oxigraph::{
    model::{GraphName, NamedNode, Quad, Term},
    store::Transaction,
};
use std::collections::{BTreeMap, BTreeSet};

impl From<String> for BuildError {
    fn from(why: String) -> Self {
        BuildError::Graph(why)
    }
}

pub(super) struct Work<'a> {
    model: &'a Model,
    t: Transaction<'a>,
    added: BTreeMap<String, Quad>,
    removed: BTreeMap<String, Quad>,
    built_on: i64,
    /// The journal row this change will be.
    pub number: i64,
    click: Option<NamedNode>,
    answers: Vec<AnswerId>,
    papers: Papers,
}

pub(super) fn set_of(nodes: &[NamedNode]) -> BTreeSet<String> {
    nodes.iter().map(|n| n.as_str().to_owned()).collect()
}

impl<'a> Work<'a> {
    pub fn new(m: &'a Model) -> Result<Self, BuildError> {
        let t = m.records().store().start_transaction().map_err(|e| BuildError::Graph(e.to_string()))?;
        let built_on = m.records().len();
        Ok(Work { model: m, t, added: BTreeMap::new(), removed: BTreeMap::new(), built_on, number: built_on + 1, click: None, answers: vec![], papers: m.known() })
    }

    pub fn view(&self) -> View<'_> {
        View(&self.t, Some(&self.papers))
    }

    /// The records as they were before this change.
    pub fn committed(&self) -> View<'_> {
        View(self.model.records.store(), Some(&self.papers))
    }

    /// The papers in force. To be asked before anything is written, so that they can be kept.
    pub fn papers_in_force(&self) -> Read<Vec<Paper>> {
        let out = facts::papers(self.view())?;
        if self.added.is_empty() && self.removed.is_empty() {
            self.model.remember(&self.papers);
        }
        Ok(out)
    }

    pub fn finish(self) -> Built {
        let change = Change { remove: self.removed.into_values().collect(), add: self.added.into_values().collect() };
        let click = self.click.as_ref().and_then(|c| ClickId::parse(c.as_str()));
        Built { change, built_on: self.built_on, click, answers: self.answers, lone: vec![] }
    }

    pub fn add(&mut self, quad: Quad) -> Read<()> {
        let key = quad.to_string();
        if self.removed.remove(&key).is_none() {
            if self.t.contains(&quad).map_err(|e| e.to_string())? {
                return Ok(());
            }
            self.added.insert(key, quad.clone());
        }
        self.t.insert(&quad);
        Ok(())
    }

    pub fn remove(&mut self, quad: Quad) {
        let key = quad.to_string();
        if self.added.remove(&key).is_none() {
            self.removed.insert(key, quad.clone());
        }
        self.t.remove(&quad);
    }

    /// A statement about a new or old node, in the graph the node is in; new nodes start shared
    /// and are moved when their charge is placed.
    pub fn state(&mut self, s: &NamedNode, p: &str, o: impl Into<Term>) -> Read<()> {
        let graph = place::graph_of(self.view(), s)?.unwrap_or_else(place::shared);
        self.add(Quad::new(s.clone(), NamedNode::new_unchecked(p), o.into(), GraphName::from(graph)))
    }

    pub fn typed(&mut self, s: &NamedNode, class: &str) -> Read<()> {
        self.state(s, vocab::RDF_TYPE, iri(class))
    }

    /// Replaces what a node says with one predicate.
    pub fn set(&mut self, s: &NamedNode, p: &str, objects: Vec<Term>) -> Read<()> {
        let old = self.view().quads(s, p)?;
        for quad in &old {
            if !objects.contains(&quad.object) {
                self.remove(quad.clone());
            }
        }
        for o in objects {
            if !old.iter().any(|q| q.object == o) {
                self.state(s, p, o)?;
            }
        }
        Ok(())
    }

    pub fn mint(&mut self, cx: &mut Context, prefix: &str) -> Result<NamedNode, BuildError> {
        let bytes = cx.mint.id().map_err(|_| BuildError::Random)?;
        Ok(iri(&format!("{}{prefix}/{}", vocab::ID, to_hex(&bytes))))
    }

    fn click(&mut self, cx: &mut Context) -> Result<NamedNode, BuildError> {
        match &self.click {
            Some(click) => Ok(click.clone()),
            None => {
                let click = self.mint(cx, "k")?;
                self.click = Some(click.clone());
                Ok(click)
            }
        }
    }

    /// One click over several files: this change's answers share the one given.
    pub fn use_click(&mut self, click: NamedNode) {
        self.click = Some(click);
    }

    /// The answers of this change.
    pub fn answered(&self) -> Vec<NamedNode> {
        self.answers.iter().map(AnswerId::node).collect()
    }

    /// Who answered: him, unless a rule did.
    pub fn answered_by(&mut self, answer: &NamedNode, by: &str) -> Read<()> {
        self.set(answer, vocab::BY, vec![lit::text(by).into()])
    }

    /// An answer of one class; everything answered in this change shares its click.
    pub fn answer(&mut self, cx: &mut Context, kind: &str, about: Option<&NamedNode>, reason: Option<&str>) -> Result<NamedNode, BuildError> {
        let click = self.click(cx)?;
        let id = self.mint(cx, "x")?;
        self.typed(&id, class::ANSWER)?;
        self.typed(&id, kind)?;
        self.state(&id, vocab::NUMBER, lit::int(self.number))?;
        self.state(&id, vocab::PROV_ENDED_AT, lit::time(cx.now))?;
        self.state(&id, vocab::BY, lit::text("owner"))?;
        self.state(&id, vocab::CLICK, click)?;
        if let Some(about) = about {
            self.state(&id, vocab::ABOUT, about.clone())?;
        }
        if let Some(reason) = reason.filter(|r| !r.trim().is_empty()) {
            self.state(&id, vocab::REASON, lit::text(reason))?;
        }
        self.answers.extend(AnswerId::parse(id.as_str()));
        Ok(id)
    }

    /// The charges the lines of these documents belong to.
    pub fn charges_of(&self, documents: &[NamedNode]) -> Read<Vec<NamedNode>> {
        let v = self.view();
        let mut out = vec![];
        for document in documents {
            for line in facts::lines_of_document(v, document)? {
                out.push(facts::membership(v, &line)?);
            }
        }
        Ok(out)
    }

    /// Works the facts out again: documents first, because a charge's lines follow from them.
    pub fn derive(&mut self, documents: &[NamedNode], charges: &[NamedNode]) -> Result<(), BuildError> {
        for key in set_of(documents) {
            let document = iri(&key);
            let reading = facts::current_reading(self.view(), &document)?;
            self.set(&document, vocab::CURRENT_READING, reading.into_iter().map(Term::from).collect())?;
        }
        let mut charges = set_of(charges);
        charges.extend(set_of(&self.depending(&charges)?));
        for key in &charges {
            let tx = iri(key);
            let worked_out = facts::of_transaction(self.view(), &tx)?;
            for (p, objects) in facts::statements(&worked_out) {
                self.set(&tx, p, objects)?;
            }
        }
        for key in &charges {
            self.place(&iri(key))?;
        }
        Ok(())
    }

    /// The charges whose lines name one of these: whether they wait for an answer depends on what
    /// these are shown by.
    fn depending(&self, charges: &BTreeSet<String>) -> Read<Vec<NamedNode>> {
        let v = self.view();
        let mut lines = vec![];
        for key in charges {
            let tx = iri(key);
            for answer in v.pointing(vocab::TO, &tx)? {
                if v.is_a(&answer, class::PAIRING)? {
                    lines.extend(v.node(&answer, vocab::ABOUT)?);
                }
            }
            lines.extend(v.pointing(vocab::PARTED_FROM, &tx)?);
        }
        let mut out = vec![];
        for line in lines {
            for follower in facts::followers(v, &line)? {
                out.push(facts::membership(v, &follower)?);
            }
        }
        Ok(out)
    }

    /// The graph a charge's group belongs in: the year of its date, else where it is, else the
    /// year of what it rests on.
    fn home(&self, tx: &NamedNode) -> Result<NamedNode, BuildError> {
        let v = self.view();
        if let Some(date) = v.date(tx, vocab::DATE)? {
            return Ok(place::year_graph(date.year));
        }
        if let Some(graph) = place::graph_of(v, tx)?.filter(place::is_year) {
            return Ok(graph);
        }
        let mut lines = vec![];
        for id in v.pointing(vocab::PAIRED_WITH, tx)? {
            lines.push(facts::shown(&facts::line(v, &id)?));
        }
        let day = super::state::date(None, &lines).ok_or(BuildError::Graph("a new charge rests on nothing".into()))?;
        Ok(place::year_graph(day.year))
    }

    /// Everything that sits with a charge: its lines, their values, the answers about it and
    /// them, the parts of those answers, and what undoes them.
    fn group(&self, tx: &NamedNode) -> Read<Vec<NamedNode>> {
        let v = self.view();
        let mut group = vec![tx.clone()];
        for line in facts::lines_of(v, tx)? {
            group.extend(v.pointing(vocab::OF, &line)?);
            group.push(line);
        }
        let mut answers = vec![];
        for node in &group {
            for answer in v.pointing(vocab::ABOUT, node)? {
                // A rule or a join is about the merchant, and a word that his workbooks ask again is
                // about the charge only to name it: they stay in the shared graph.
                let mut stays = false;
                for kind in [class::ALWAYS, class::JOIN, class::NOT_JOINED, class::ASK_AGAIN] {
                    stays |= v.is_a(&answer, kind)?;
                }
                if !stays {
                    answers.push(answer);
                }
            }
        }
        let mut at = 0;
        while let Some(answer) = answers.get(at).cloned() {
            at += 1;
            group.extend(facts::parts(v, &answer)?);
            answers.extend(v.pointing(vocab::UNDOES, &answer)?);
        }
        group.extend(answers);
        Ok(group)
    }

    fn place(&mut self, tx: &NamedNode) -> Result<(), BuildError> {
        let graph = GraphName::from(self.home(tx)?);
        for node in self.group(tx)? {
            for quad in self.view().about(&node)? {
                if quad.graph_name != graph {
                    self.remove(quad.clone());
                    self.add(Quad { graph_name: graph.clone(), ..quad })?;
                }
            }
        }
        Ok(())
    }
}
