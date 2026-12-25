//! Steps 1 to 4 of a commit: the checks on what a change set touches.
use super::{check, lit, place, shapes::{self, Nodes, Rules}, view::{Read, View}, vocab::{self, class}, Breach, Rule, WriteError};
use crate::graph::{Change, Check};
use oxigraph::{
    model::{NamedNode, NamedOrBlankNode, Quad, Term},
    store::Transaction,
};
use std::collections::BTreeSet;

pub(crate) struct Guard<'a> {
    change: &'a Change,
    rules: &'static Rules,
    nodes: Nodes,
    breaches: Vec<Breach>,
}

fn subject(q: &Quad) -> Option<NamedNode> {
    match &q.subject {
        NamedOrBlankNode::NamedNode(n) => Some(n.clone()),
        NamedOrBlankNode::BlankNode(_) => None,
    }
}

fn breach(rule: Rule, node: impl ToString, message: &'static str) -> Breach {
    Breach { rule, node: node.to_string(), message }
}

/// Every predicate, and every class stated, is one this build knows.
fn known(q: &Quad) -> bool {
    let p = q.predicate.as_str();
    if p == vocab::RDF_TYPE {
        return matches!(&q.object, Term::NamedNode(c) if class::ALL.contains(&c.as_str()));
    }
    [vocab::PROV_USED, vocab::PROV_GENERATED_BY, vocab::PROV_ENDED_AT].contains(&p) || vocab::TERMS.iter().any(|t| t.0 == p)
}

/// A paper number is one paper's, and an export number one export's in its year, whoever stored
/// it: a shape sees one node and its neighbours, never every other.
fn number_shared(v: View<'_>, node: &NamedNode) -> Read<bool> {
    let held = |p: &str, number: i64, same: &dyn Fn(&NamedNode) -> Read<bool>| -> Read<bool> {
        let number = Term::from(lit::int(number));
        for other in v.subjects(p, number.as_ref())? {
            if other != *node && same(&other)? {
                return Ok(true);
            }
        }
        Ok(false)
    };
    if let Some(number) = v.int(node, vocab::PAPER_NUMBER)? {
        if held(vocab::PAPER_NUMBER, number, &|_| Ok(true))? {
            return Ok(true);
        }
    }
    if let (Some(number), Some(year)) = (v.int(node, vocab::EXPORT_NUMBER)?, v.int(node, vocab::YEAR)?) {
        return held(vocab::EXPORT_NUMBER, number, &|other| Ok(v.int(other, vocab::YEAR)? == Some(year)));
    }
    Ok(false)
}

impl<'a> Guard<'a> {
    pub fn new(change: &'a Change) -> Result<Self, String> {
        Ok(Guard { change, rules: shapes::rules()?, nodes: Nodes::new(), breaches: vec![] })
    }

    fn there(t: &Transaction<'_>, q: &Quad) -> Read<bool> {
        t.contains(q).map_err(|e| e.to_string())
    }

    /// Each added quad reads back as the same term: a removal is matched by line later.
    fn canonical(&mut self, v: View<'_>) -> Read<()> {
        for q in &self.change.add {
            let Some(s) = subject(q) else {
                self.breaches.push(breach(Rule::UnknownTerm, &q.subject, "A node has no name."));
                continue;
            };
            if !v.quads(&s, q.predicate.as_str())?.iter().any(|found| found.object.to_string() == q.object.to_string()) {
                self.breaches.push(breach(Rule::NotCanonical, s, "A value is not written the way it is kept."));
            }
        }
        Ok(())
    }

    fn one_fact(&mut self, v: View<'_>, node: &NamedNode) -> Read<()> {
        if v.is_a(node, class::VALUE)? && check::fact_counts(v, node)?.values().sum::<usize>() != 1 {
            self.breaches.push(breach(Rule::OneFact, node, "A printed value says one thing."));
        }
        if v.is_a(node, class::LINE)? && check::amounts_of_line(v, node)? != 1 {
            self.breaches.push(breach(Rule::OneFact, node, "A line has one amount."));
        }
        Ok(())
    }

    fn examine(&mut self, t: &Transaction<'_>) -> Read<()> {
        self.rules.follow(t, &self.change.add, &mut self.nodes)?;
        let v = View(t, None);
        self.canonical(v)?;
        for q in &self.change.add {
            if !known(q) {
                self.breaches.push(breach(Rule::UnknownTerm, &q.subject, "A term is not part of the records."));
            }
        }
        let mut touched: BTreeSet<String> = self.change.add.iter().chain(&self.change.remove).filter_map(subject).map(NamedNode::into_string).collect();
        touched.extend(self.nodes.iter().filter_map(|n| match n {
            NamedOrBlankNode::NamedNode(n) => Some(n.as_str().to_owned()),
            NamedOrBlankNode::BlankNode(_) => None,
        }));
        for node in touched {
            let node = NamedNode::new_unchecked(node);
            self.one_fact(v, &node)?;
            if number_shared(v, &node)? {
                self.breaches.push(breach(Rule::Unique, node.clone(), "Two papers, or two exports of one year, have one number."));
            }
            if place::misplaced(v, &node)? {
                self.breaches.push(breach(Rule::Placement, node, "A record is filed in the wrong place."));
            }
        }
        for (node, shape, message) in self.rules.touched(t, &self.nodes)? {
            self.breaches.push(breach(Rule::Shape(shape), node, message));
        }
        Ok(())
    }
}

impl Check<WriteError> for &mut Guard<'_> {
    fn before(&mut self, t: &Transaction<'_>) -> Result<(), WriteError> {
        let graph = WriteError::Graph;
        self.rules.follow(t, &self.change.remove, &mut self.nodes).map_err(graph)?;
        for q in &self.change.remove {
            if !Guard::there(t, q).map_err(graph)? {
                self.breaches.push(breach(Rule::NotThere, &q.subject, "A change removes what is not there."));
            }
        }
        let removed: std::collections::HashSet<&Quad> = self.change.remove.iter().collect();
        for q in &self.change.add {
            if !removed.contains(q) && Guard::there(t, q).map_err(graph)? {
                self.breaches.push(breach(Rule::AlreadyThere, &q.subject, "A change adds what is already there."));
            }
        }
        Ok(())
    }
    fn after(&mut self, t: &Transaction<'_>) -> Result<(), WriteError> {
        self.examine(t).map_err(WriteError::Graph)?;
        if self.breaches.is_empty() {
            Ok(())
        } else {
            Err(WriteError::Rejected(std::mem::take(&mut self.breaches)))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        graph::Records,
        journal::{DataKey, Journal},
        model::{lit, place, Built, Model},
    };
    use oxigraph::model::{vocab::xsd, GraphName, Literal};

    fn node(local: &str) -> NamedNode {
        NamedNode::new_unchecked(format!("{}{local}", vocab::ID))
    }
    fn quad(s: &NamedNode, p: &str, o: impl Into<Term>) -> Quad {
        Quad::new(s.clone(), NamedNode::new_unchecked(p), o.into(), GraphName::from(place::shared()))
    }
    fn category(label: &str) -> Vec<Quad> {
        let c = node("c/1");
        vec![
            quad(&c, vocab::RDF_TYPE, NamedNode::new_unchecked(class::CATEGORY)),
            quad(&c, vocab::LABEL, lit::text(label)),
            quad(&c, vocab::KIND, lit::text("expense")),
        ]
    }

    #[track_caller]
    fn refused(model: &mut Model, remove: Vec<Quad>, add: Vec<Quad>) -> Vec<Rule> {
        let before = (model.records.len(), model.records.export().expect("exports"));
        let built = Built { change: Change { remove, add }, built_on: model.records.len(), click: None, answers: vec![], lone: vec![] };
        let found = match model.commit(built) {
            Err(WriteError::Rejected(found)) => found,
            other => panic!("not rejected: {:?}", other.err()),
        };
        assert_eq!((model.records.len(), model.records.export().expect("exports")), before, "nothing is written");
        found.into_iter().map(|b| b.rule).collect()
    }

    /// T5 and section 7, step 3: each check in Rust, broken once.
    #[test]
    fn each_rust_check_refuses_its_case() {
        let dir = tempfile::tempdir().expect("a folder");
        let journal = Journal::open(&dir.path().join("j"), &DataKey::from_bytes([1; 32])).expect("opens");
        let mut model = Model::open(Records::load(journal).expect("loads")).expect("a model");
        let good = Built { change: Change { remove: vec![], add: category("Fuel") }, built_on: 0, click: None, answers: vec![], lone: vec![] };
        model.commit(good).expect("commits");

        let c = node("c/1");
        let absent = quad(&c, vocab::LABEL, lit::text("Diesel"));
        assert!(refused(&mut model, vec![absent], vec![]).contains(&Rule::NotThere));
        let present = category("Fuel").remove(1);
        assert_eq!(refused(&mut model, vec![], vec![present]), [Rule::AlreadyThere]);

        let value = node("v/1");
        let typed = quad(&value, vocab::RDF_TYPE, NamedNode::new_unchecked(class::VALUE));
        let of = quad(&value, vocab::OF, c.clone());
        let at = [quad(&value, vocab::TEXT, lit::text("12.50")), quad(&value, vocab::REGION, lit::text("1 1 1 2 2"))];
        let printed = |amount: Term| [vec![typed.clone(), of.clone()], at.to_vec(), vec![quad(&value, vocab::AMOUNT, amount)]].concat();
        let long = Literal::new_typed_literal("12.50", xsd::DECIMAL);
        assert!(refused(&mut model, vec![], printed(long.into())).contains(&Rule::NotCanonical));

        let mut two = printed(lit::money(crate::money::Money::from_cents(1_250)).expect("money").into());
        two.push(quad(&value, vocab::MADE, lit::date(crate::read::Date { year: 2025, month: 6, day: 2 })));
        assert_eq!(refused(&mut model, vec![], two), [Rule::OneFact]);

        let line = node("l/1");
        let bare = quad(&line, vocab::RDF_TYPE, NamedNode::new_unchecked(class::LINE));
        let rests = quad(&line, vocab::PAIRED_WITH, node("t/1"));
        assert!(refused(&mut model, vec![], vec![bare, rests]).contains(&Rule::OneFact));

        let odd = quad(&c, "https://example.org/other", lit::text("x"));
        assert_eq!(refused(&mut model, vec![], vec![odd]), [Rule::UnknownTerm]);
        let class_of_none = quad(&node("z/1"), vocab::RDF_TYPE, NamedNode::new_unchecked(format!("{}Entry", vocab::H)));
        assert!(refused(&mut model, vec![], vec![class_of_none]).contains(&Rule::UnknownTerm));

        let elsewhere = Quad { graph_name: place::year_graph(2025).into(), ..quad(&c, vocab::LABEL, lit::text("Gas")) };
        assert!(refused(&mut model, vec![], vec![elsewhere]).contains(&Rule::Placement));
        let nameless = quad(&node("n/1"), vocab::LABEL, lit::text("x"));
        assert!(refused(&mut model, vec![], vec![nameless]).contains(&Rule::Placement), "a node of no class");
        let adrift = Quad { graph_name: GraphName::DefaultGraph, ..quad(&node("c/2"), vocab::LABEL, lit::text("x")) };
        assert!(refused(&mut model, vec![], vec![adrift]).contains(&Rule::Placement));
        let loose = quad(&node("v/2"), vocab::RDF_TYPE, NamedNode::new_unchecked(class::VALUE));
        assert!(refused(&mut model, vec![], vec![loose]).contains(&Rule::Placement), "a value of nothing");
        // A number is one's alone: a paper's, and an export's in its year.
        let file = |n: &str, number: i64| {
            let d = node(n);
            vec![
                quad(&d, vocab::RDF_TYPE, NamedNode::new_unchecked(class::DOCUMENT)),
                quad(&d, vocab::FILE_NAME, lit::text("a.pdf")),
                quad(&d, vocab::ADDED_AT, lit::time(lit::Time(1_767_607_200))),
                quad(&d, vocab::BYTE_COUNT, lit::int(1)),
                quad(&d, vocab::MEDIA_TYPE, lit::text("application/pdf")),
                quad(&d, vocab::PAPER_NUMBER, lit::int(number)),
            ]
        };
        let first = Built { change: Change { remove: vec![], add: file("d/1", 1) }, built_on: model.records.len(), click: None, answers: vec![], lone: vec![] };
        model.commit(first).expect("a paper with a number");
        assert_eq!(refused(&mut model, vec![], file("d/2", 1)), [Rule::Unique]);
        let second = Built { change: Change { remove: vec![], add: file("d/2", 2) }, built_on: model.records.len(), click: None, answers: vec![], lone: vec![] };
        model.commit(second).expect("another number");
        let renumbered = vec![quad(&node("d/2"), vocab::PAPER_NUMBER, lit::int(2))];
        assert_eq!(refused(&mut model, renumbered, vec![quad(&node("d/2"), vocab::PAPER_NUMBER, lit::int(1))]), [Rule::Unique]);
        let export = |n: &str, year: i64, number: i64| {
            let x = node(n);
            let text = |p, t: &str| quad(&x, p, lit::text(t));
            vec![
                quad(&x, vocab::RDF_TYPE, NamedNode::new_unchecked(class::ANSWER)),
                quad(&x, vocab::RDF_TYPE, NamedNode::new_unchecked(class::EXPORT)),
                quad(&x, vocab::NUMBER, lit::int(1)),
                quad(&x, vocab::PROV_ENDED_AT, lit::time(lit::Time(1_767_607_200))),
                text(vocab::BY, "owner"),
                quad(&x, vocab::CLICK, node("k/1")),
                quad(&x, vocab::YEAR, lit::int(year)),
                quad(&x, vocab::EXPORT_NUMBER, lit::int(number)),
                text(vocab::WORKBOOK_HASH, &"a".repeat(64)),
                text(vocab::PACKET_HASH, &"b".repeat(64)),
                text(vocab::WORKBOOK_NAME, "w.xlsx"),
                text(vocab::PACKET_NAME, "p.zip"),
                text(vocab::ONLY_SUMS, "no"),
            ]
        };
        let one = Built { change: Change { remove: vec![], add: export("x/1", 2025, 1) }, built_on: model.records.len(), click: None, answers: vec![], lone: vec![] };
        model.commit(one).expect("an export");
        assert_eq!(refused(&mut model, vec![], export("x/2", 2025, 1)), [Rule::Unique]);
        let other_year = Built { change: Change { remove: vec![], add: export("x/2", 2024, 1) }, built_on: model.records.len(), click: None, answers: vec![], lone: vec![] };
        model.commit(other_year).expect("the same number in another year");
        let message = Breach { rule: Rule::Placement, node: "secret".into(), message: "A record is filed in the wrong place." };
        assert!(!format!("{message:?}").contains("secret"));
    }
}
