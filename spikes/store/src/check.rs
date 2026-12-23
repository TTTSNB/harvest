//! Shapes checked on the nodes a change set touches (option C: shacl-rust on a small graph).
#![allow(dead_code)] // the tests include these modules one by one
use crate::{make::{self, Gen, Tx}, measure::{self, Rng}, open};
use oxigraph::{
    io::{RdfFormat, RdfParser},
    model::{Graph, NamedNode, NamedOrBlankNode, NamedOrBlankNodeRef, Quad, Term, TermRef, TripleRef},
    sparql::SparqlEvaluator,
    store::{Store, Transaction},
};
use serde_json::{json, Value as Json};
use shacl_rust::{validation::{dataset::ValidationDataset, TargetResolutionCache}, Shape, Target};
use std::{collections::{BTreeSet, HashMap, HashSet}, io::Write, path::Path, process::{Command, Stdio}, time::Instant};

pub const SHAPES: &str = include_str!("../shapes.ttl");
pub type Pairs = BTreeSet<(String, String)>;
const SH: &str = "http://www.w3.org/ns/shacl#";
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";
const SHAPE_NS: &str = "https://example.org/harvest/spike/shape#";

/// Shape names (local part) the generator can break, in turn.
pub const BREAKABLE: [&str; 14] = [
    "TxDate", "TxAmount", "TxAccount", "TxDirection", "TxReference", "TxFiling", "ValueConfidence",
    "ValueAt", "FilingCategory", "Part", "PartAmount", "SplitParts", "SplitWholeFiled", "Split",
];

fn s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// ---- the shared check of the shapes file, and what it says about paths ----

#[derive(Clone, Debug)]
struct Step {
    predicate: NamedNode,
    inverse: bool,
}
type Steps = Vec<Step>;
#[derive(Default)]
struct Model {
    closed: bool,
    class: bool,
    properties: Vec<(Steps, Model)>,
    /// sh:node, sh:not and sh:or on the same node.
    same: Vec<Model>,
    reads: Vec<Steps>,
}

struct Reader<'a> {
    graph: &'a Graph,
}
impl Reader<'_> {
    fn objects(&self, node: &NamedOrBlankNode, predicate: &str) -> Vec<Term> {
        let p = NamedNode::new_unchecked(predicate);
        self.graph.objects_for_subject_predicate(node, &p).map(TermRef::into_owned).collect()
    }
    fn node(t: &Term) -> Result<NamedOrBlankNode, String> {
        match t {
            Term::NamedNode(n) => Ok(n.clone().into()),
            Term::BlankNode(b) => Ok(b.clone().into()),
            _ => Err(format!("{t} should be a node")),
        }
    }
    fn list(&self, head: &Term) -> Result<Vec<Term>, String> {
        let nil = Term::from(NamedNode::new_unchecked(format!("{RDF}nil")));
        let (mut out, mut at, mut seen) = (vec![], head.clone(), HashSet::new());
        while at != nil {
            let n = Self::node(&at)?;
            let (first, rest) = (self.objects(&n, &format!("{RDF}first")), self.objects(&n, &format!("{RDF}rest")));
            if first.len() != 1 || rest.len() != 1 || !seen.insert(n) {
                return Err(format!("{head} is not a well-formed list"));
            }
            out.push(first[0].clone());
            at = rest[0].clone();
        }
        if out.is_empty() {
            return Err("an empty list".into());
        }
        Ok(out)
    }
    fn step(&self, t: &Term) -> Result<Step, String> {
        match t {
            Term::NamedNode(p) => Ok(Step { predicate: p.clone(), inverse: false }),
            _ => {
                let n = Self::node(t)?;
                match (self.objects(&n, &format!("{SH}inversePath")).as_slice(), self.graph.triples_for_subject(&n).count()) {
                    ([Term::NamedNode(p)], 1) => Ok(Step { predicate: p.clone(), inverse: true }),
                    _ => Err(format!("unsupported path {t}")),
                }
            }
        }
    }
    fn path(&self, t: &Term) -> Result<Steps, String> {
        let is_list = Self::node(t).is_ok_and(|n| !self.objects(&n, &format!("{RDF}first")).is_empty());
        if is_list {
            self.list(t)?.iter().map(|x| self.step(x)).collect()
        } else {
            Ok(vec![self.step(t)?])
        }
    }
    /// Every statement about a shape must be one we know and well formed, because shacl-rust
    /// drops some it cannot read without saying so.
    fn shape(&self, node: &NamedOrBlankNode, property: bool, depth: usize) -> Result<Model, String> {
        if depth > 8 {
            return Err("shapes nest too deeply".into());
        }
        let mut m = Model::default();
        let statements: Vec<(String, Term)> = self.graph.triples_for_subject(node).map(|t| (t.predicate.as_str().to_owned(), t.object.into_owned())).collect();
        if statements.is_empty() {
            return Err(format!("{node} is used as a shape and says nothing"));
        }
        let count = |name: &str| statements.iter().filter(|(p, _)| p == name).count();
        if count(&format!("{SH}path")) != usize::from(property) {
            return Err(format!("{node}: a property shape has one sh:path, a node shape none"));
        }
        for (p, o) in &statements {
            let bad = || format!("{node}: malformed {p} {o}");
            let single = || if count(p) == 1 { Ok(()) } else { Err(format!("{node}: {p} given twice")) };
            let literal = |datatypes: &[&str]| match o {
                Term::Literal(l) if datatypes.iter().any(|d| l.datatype().as_str() == format!("{XSD}{d}")) => Ok(l.value().to_owned()),
                _ => Err(bad()),
            };
            let named = || matches!(o, Term::NamedNode(_)).then_some(()).ok_or_else(bad);
            let one_of = |names: &[&str]| names.iter().any(|k| *o == Term::from(NamedNode::new_unchecked(format!("{SH}{k}"))));
            if p == &format!("{RDF}type") {
                if !one_of(&["NodeShape", "PropertyShape"]) {
                    return Err(bad());
                }
                continue;
            }
            if p == &format!("{}reads", make::H) {
                return Err(format!("{node}: h:reads belongs on a sh:sparql rule"));
            }
            match p.strip_prefix(SH).ok_or(format!("{node}: unknown statement {p}"))? {
                "targetClass" => named()?,
                "path" => single()?,
                "property" => {
                    let n = Self::node(o)?;
                    let path = self.objects(&n, &format!("{SH}path"));
                    let [path] = path.as_slice() else { return Err(format!("{n}: a property shape has one sh:path")) };
                    m.properties.push((self.path(path)?, self.shape(&n, true, depth + 1)?));
                }
                "minCount" | "maxCount" => {
                    single()?;
                    literal(&["integer"])?.parse::<u32>().map_err(|_| bad())?;
                }
                "datatype" => {
                    single()?;
                    named()?;
                }
                "class" => {
                    named()?;
                    m.class = true;
                }
                "nodeKind" => {
                    single()?;
                    if !one_of(&["IRI", "BlankNode", "Literal", "BlankNodeOrIRI", "BlankNodeOrLiteral", "IRIOrLiteral"]) {
                        return Err(bad());
                    }
                }
                "in" => {
                    single()?;
                    self.list(o)?;
                }
                "pattern" => {
                    single()?;
                    regex::Regex::new(&literal(&["string"])?).map_err(|_| bad())?;
                }
                "minInclusive" | "maxInclusive" => {
                    single()?;
                    literal(&["integer", "decimal"])?.parse::<f64>().map_err(|_| bad())?;
                }
                "node" | "not" => m.same.push(self.shape(&Self::node(o)?, false, depth + 1)?),
                "or" => {
                    single()?;
                    for member in self.list(o)? {
                        m.same.push(self.shape(&Self::node(&member)?, false, depth + 1)?);
                    }
                }
                "closed" => {
                    single()?;
                    m.closed = match literal(&["boolean"])?.as_str() {
                        "true" => true,
                        "false" => false,
                        _ => return Err(bad()),
                    };
                }
                "ignoredProperties" => {
                    single()?;
                    if self.list(o)?.iter().any(|t| !matches!(t, Term::NamedNode(_))) {
                        return Err(bad());
                    }
                }
                "sparql" => {
                    let n = Self::node(o)?;
                    let (select, reads) = (self.objects(&n, &format!("{SH}select")), self.objects(&n, &format!("{}reads", make::H)));
                    let [Term::Literal(q)] = select.as_slice() else { return Err(format!("{n}: one sh:select")) };
                    let _ = SparqlEvaluator::new().parse_query(q.value()).map_err(|e| format!("{n}: {e}"))?;
                    if reads.is_empty() || self.graph.triples_for_subject(&n).count() != reads.len() + 1 {
                        return Err(format!("{n}: a rule has sh:select and the paths it reads, nothing else"));
                    }
                    for r in &reads {
                        m.reads.push(self.path(r)?);
                    }
                }
                other => return Err(format!("{node}: unknown constraint sh:{other}")),
            }
        }
        Ok(m)
    }
}

/// What the affected set walks: paths, closed nodes and class-checked values.
#[derive(Default)]
struct Walks {
    steps: Vec<Steps>,
    closed: Vec<(Steps, NamedNode)>,
    classes: Vec<Steps>,
}
impl Walks {
    fn add(&mut self, m: &Model, prefix: &[Step], target: &NamedNode) {
        if m.closed {
            self.closed.push((prefix.to_vec(), target.clone()));
        }
        if m.class {
            self.classes.push(prefix.to_vec());
        }
        for (path, child) in &m.properties {
            let full = [prefix, path].concat();
            self.steps.push(full.clone());
            self.add(child, &full, target);
        }
        for child in &m.same {
            self.add(child, prefix, target);
        }
        for r in &m.reads {
            self.steps.push([prefix, r].concat());
        }
    }
}

pub struct Validator {
    shapes_graph: &'static Graph,
    shapes: &'static [Shape<'static>],
    targets: Vec<(NamedNode, Model)>,
    walks: Walks,
    /// Off only in the test that shows it is needed.
    pub walk_back: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ChangeSet {
    pub kind: &'static str,
    pub remove: Vec<Quad>,
    pub add: Vec<Quad>,
    pub expect: Pairs,
}

fn rdf_type() -> NamedNode {
    NamedNode::new_unchecked(make::RDF_TYPE)
}
fn as_node(t: Term) -> Option<NamedOrBlankNode> {
    Reader::node(&t).ok()
}
type Nodes = HashSet<NamedOrBlankNode>;

fn subjects(t: &Transaction<'_>, predicate: &NamedNode, object: &NamedOrBlankNode) -> Result<Vec<NamedOrBlankNode>, String> {
    let o: Term = object.clone().into();
    t.quads_for_pattern(None, Some(predicate.as_ref()), Some(o.as_ref()), None).map(|q| q.map(|q| q.subject).map_err(s)).collect()
}
fn objects(t: &Transaction<'_>, subject: &NamedOrBlankNode, predicate: &NamedNode) -> Result<Vec<Term>, String> {
    t.quads_for_pattern(Some(subject.as_ref()), Some(predicate.as_ref()), None, None).map(|q| q.map(|q| q.object).map_err(s)).collect()
}

impl Validator {
    pub fn new(ttl: &str) -> Result<Self, String> {
        let mut graph = Graph::new();
        for q in RdfParser::from_format(RdfFormat::Turtle).for_slice(ttl.as_bytes()) {
            let q = q.map_err(s)?;
            graph.insert(TripleRef::new(&q.subject, &q.predicate, &q.object));
        }
        let reader = Reader { graph: &graph };
        let target = NamedNode::new_unchecked(format!("{SH}targetClass"));
        let targeted: Vec<(NamedOrBlankNode, Term)> = graph.triples_for_predicate(&target).map(|t| (t.subject.into_owned(), t.object.into_owned())).collect();
        if targeted.is_empty() {
            return Err("no shape has a target".into());
        }
        let (mut targets, mut walks) = (vec![], Walks::default());
        for (node, class) in targeted {
            let Term::NamedNode(class) = class else { return Err(format!("{node}: sh:targetClass is not a class")) };
            let model = reader.shape(&node, false, 0)?;
            walks.add(&model, &[], &class);
            targets.push((class, model));
        }
        // shacl-rust borrows the graph; a spike builds a handful of validators, so leak it.
        let shapes_graph: &'static Graph = Box::leak(Box::new(graph));
        let shapes = Vec::leak(shacl_rust::parse_shapes(shapes_graph).map_err(s)?);
        Ok(Validator { shapes_graph, shapes, targets, walks, walk_back: true })
    }

    /// Adds the nodes that reach `from` through `steps`.
    fn back(&self, t: &Transaction<'_>, from: &NamedOrBlankNode, steps: &[Step], out: &mut Nodes) -> Result<(), String> {
        if !steps.is_empty() && !self.walk_back {
            return Ok(());
        }
        let mut at: Nodes = [from.clone()].into();
        for step in steps.iter().rev() {
            let mut next = Nodes::new();
            for n in &at {
                if step.inverse {
                    next.extend(objects(t, n, &step.predicate)?.into_iter().filter_map(as_node));
                } else {
                    next.extend(subjects(t, &step.predicate, n)?);
                }
            }
            at = next;
            if at.is_empty() {
                return Ok(());
            }
        }
        out.extend(at);
        Ok(())
    }

    /// The nodes whose verdict a changed statement can alter. It follows statements, not nodes:
    /// it never walks back from the object through an ordinary step.
    fn follow(&self, t: &Transaction<'_>, changes: &[Quad], out: &mut Nodes) -> Result<(), String> {
        let ty = rdf_type();
        for q in changes {
            for path in &self.walks.steps {
                for (i, step) in path.iter().enumerate() {
                    if step.predicate != q.predicate {
                        continue;
                    }
                    let start = if step.inverse { as_node(q.object.clone()) } else { Some(q.subject.clone()) };
                    if let Some(start) = start {
                        self.back(t, &start, &path[..i], out)?;
                    }
                }
            }
            for (prefix, class) in &self.walks.closed {
                if !prefix.is_empty() {
                    self.back(t, &q.subject, prefix, out)?;
                } else if objects(t, &q.subject, &ty)?.contains(&Term::from(class.clone())) {
                    out.insert(q.subject.clone());
                }
            }
            if q.predicate == ty {
                out.insert(q.subject.clone());
                for path in &self.walks.classes {
                    self.back(t, &q.subject, path, out)?;
                }
            }
        }
        Ok(())
    }

    /// Follows the removals, applies the change, follows the additions.
    fn change(&self, t: &mut Transaction<'_>, remove: &[Quad], add: &[Quad]) -> Result<Nodes, String> {
        let mut out = Nodes::new();
        self.follow(t, remove, &mut out)?;
        for q in remove {
            t.remove(q);
        }
        for q in add {
            t.insert(q);
        }
        self.follow(t, add, &mut out)?;
        Ok(out)
    }

    pub fn affected(&self, store: &Store, remove: &[Quad], add: &[Quad]) -> Result<BTreeSet<String>, String> {
        let mut t = store.start_transaction().map_err(s)?;
        Ok(self.change(&mut t, remove, add)?.iter().map(ToString::to_string).collect())
    }

    /// Copies what one shape can reach from a node.
    fn copy(&self, t: &Transaction<'_>, node: &NamedOrBlankNode, m: &Model, out: &mut Graph) -> Result<(), String> {
        let ty = rdf_type();
        for o in objects(t, node, &ty)? {
            out.insert(TripleRef::new(node, &ty, &o));
        }
        if m.closed {
            for q in t.quads_for_pattern(Some(node.as_ref()), None, None, None) {
                let q = q.map_err(s)?;
                out.insert(TripleRef::new(&q.subject, &q.predicate, &q.object));
            }
        }
        for (path, child) in &m.properties {
            for value in self.forward(t, node, path, out)? {
                self.copy(t, &value, child, out)?;
            }
        }
        for child in &m.same {
            self.copy(t, node, child, out)?;
        }
        for r in &m.reads {
            self.forward(t, node, r, out)?;
        }
        Ok(())
    }
    /// Walks a path forward, copying each statement; returns the nodes at its end.
    fn forward(&self, t: &Transaction<'_>, from: &NamedOrBlankNode, path: &[Step], out: &mut Graph) -> Result<Vec<NamedOrBlankNode>, String> {
        let mut at = vec![from.clone()];
        for step in path {
            let mut next = vec![];
            for n in &at {
                if step.inverse {
                    for subject in subjects(t, &step.predicate, n)? {
                        let o: Term = n.clone().into();
                        out.insert(TripleRef::new(&subject, &step.predicate, &o));
                        next.push(subject);
                    }
                } else {
                    for o in objects(t, n, &step.predicate)? {
                        out.insert(TripleRef::new(n, &step.predicate, &o));
                        next.extend(as_node(o));
                    }
                }
            }
            at = next;
        }
        Ok(at)
    }

    /// Applies the change in a transaction, checks the affected nodes, and rolls back.
    pub fn check(&self, store: &Store, remove: &[Quad], add: &[Quad]) -> Result<Pairs, String> {
        let mut t = store.start_transaction().map_err(s)?;
        let affected = self.change(&mut t, remove, add)?;
        let ty = rdf_type();
        let mut small = Graph::new();
        let mut focus: HashMap<NamedNode, Vec<Term>> = HashMap::new();
        for node in &affected {
            let types = objects(&t, node, &ty)?;
            for (class, model) in &self.targets {
                if types.contains(&Term::from(class.clone())) {
                    self.copy(&t, node, model, &mut small)?;
                    focus.entry(class.clone()).or_default().push(node.clone().into());
                }
            }
        }
        let dataset = ValidationDataset::from_graphs(small, self.shapes_graph.clone()).map_err(s)?;
        let mut cache = TargetResolutionCache::default();
        for shape in self.shapes {
            for &target in &shape.targets {
                let Target::Class(NamedOrBlankNodeRef::NamedNode(class)) = target else { return Err("only sh:targetClass is supported".into()) };
                cache.entry(target).or_insert_with(|| focus.get(&class.into_owned()).into_iter().flatten().map(Term::as_ref).collect());
            }
        }
        let mut found = Pairs::new();
        for shape in self.shapes.iter().filter(|x| !x.targets.is_empty()) {
            for r in shape.validate_with_target_cache(&dataset, &cache).get_results() {
                found.insert((r.focus_node().to_string(), r.source_shape().to_string()));
            }
        }
        Ok(found)
    }

    /// Every shape on every node of a graph, without the affected set.
    pub fn full(&self, store: &Store) -> Result<Pairs, String> {
        let mut graph = Graph::new();
        for q in store.iter() {
            let q = q.map_err(s)?;
            graph.insert(TripleRef::new(&q.subject, &q.predicate, &q.object));
        }
        let dataset = ValidationDataset::from_graphs(graph, self.shapes_graph.clone()).map_err(s)?;
        let report = shacl_rust::validate(&dataset, self.shapes);
        Ok(report.get_results().iter().map(|r| (r.focus_node().to_string(), r.source_shape().to_string())).collect())
    }
}

// ---- change sets ----

fn quads(lines: &[String]) -> Result<Vec<Quad>, String> {
    RdfParser::from_format(RdfFormat::NQuads).for_slice(lines.join("\n").as_bytes()).map(|q| q.map_err(s)).collect()
}

fn needs_split(shape: &str) -> bool {
    matches!(shape, "Part" | "PartAmount" | "SplitParts" | "SplitWholeFiled" | "Split")
}

/// Breaks one shape on one charge and names what must be reported.
fn breaker(shape: &str, t: &mut Tx, g: &Gen, retired: &str) -> Result<Vec<(String, &'static str)>, String> {
    let (tx, filing) = (make::iri(&t.id), make::iri(&t.filing.id));
    let split = t.split.as_ref().map(|x| (make::iri(&x.id), make::iri(&x.parts[0].id), x.parts[0].id.clone()));
    let of_split = || split.clone().ok_or_else(|| format!("{shape} needs a split"));
    Ok(match shape {
        "TxDate" => {
            t.date.clear();
            vec![(tx, "TxDate")]
        }
        "TxAmount" => {
            t.extra.push((t.id.clone(), "amount".into(), make::typed(&make::decimal(t.cents + 1), "decimal")));
            vec![(tx, "TxAmount")]
        }
        "TxAccount" => {
            t.account = g.categories[0].clone();
            vec![(tx, "TxAccount")]
        }
        "TxDirection" => {
            t.direction = "transfer".into();
            vec![(tx, "TxDirection")]
        }
        "TxReference" => {
            t.reference = "bad-ref".into();
            vec![(tx, "TxReference")]
        }
        "TxFiling" => {
            t.filing.category.clear();
            vec![(tx, "TxFiling"), (filing, "FilingCategory")]
        }
        "ValueConfidence" => {
            t.values[1].confidence = "1.5".into();
            vec![(make::iri(&t.values[1].id), "ValueConfidence")]
        }
        "ValueAt" => {
            t.values[1].at = "yesterday".into();
            vec![(make::iri(&t.values[1].id), "ValueAt")]
        }
        "FilingCategory" => {
            t.filing.category = retired.into();
            vec![(filing, "FilingCategory")]
        }
        "Part" => {
            let (_, part, id) = of_split()?;
            t.extra.push((id, "note".into(), make::text("extra")));
            vec![(part, "Part")]
        }
        "PartAmount" => {
            let (_, part, id) = of_split()?;
            t.extra.push((id, "amount".into(), make::typed("0", "decimal")));
            vec![(part, "PartAmount")]
        }
        "SplitParts" => {
            let (whole, _, _) = of_split()?;
            let cents = t.cents;
            if let Some(x) = t.split.as_mut() {
                x.parts.truncate(1);
                x.parts[0].cents = cents;
            }
            vec![(whole, "SplitParts")]
        }
        "SplitWholeFiled" => {
            let (whole, _, _) = of_split()?;
            t.filing_linked = false;
            vec![(whole, "SplitWholeFiled")]
        }
        "Split" => {
            let (whole, _, _) = of_split()?;
            if let Some(x) = t.split.as_mut() {
                x.parts[0].cents += 1;
            }
            vec![(whole, "Split")]
        }
        other => return Err(format!("no breaker for {other}")),
    })
}
fn named(pairs: Vec<(String, &'static str)>) -> Pairs {
    pairs.into_iter().map(|(n, shape)| (n, format!("<{SHAPE_NS}{shape}>"))).collect()
}

/// Seeded change sets against a made data set; a quarter of the answers and statements break a shape.
pub fn change_sets(dir: &Path, seed: u64, answers: usize, statements: usize, bulk: usize) -> Result<Vec<ChangeSet>, String> {
    let meta = make::read_meta(dir)?;
    let targets = make::read_targets(dir)?;
    let mut g = Gen { rng: Rng(seed ^ meta.seed.rotate_left(32)), accounts: meta.accounts.clone(), categories: meta.categories.clone() };
    let retired = meta.retired.first().ok_or("no retired category")?.clone();
    let (split, plain): (Vec<&Tx>, Vec<&Tx>) = targets.iter().partition(|t| t.split.is_some());
    if split.is_empty() || plain.is_empty() {
        return Err("the data has no split or no plain charge".into());
    }
    let mut out = Vec::new();
    for i in 0..answers {
        let shape = (i % 4 == 3).then(|| BREAKABLE[(i / 4) % BREAKABLE.len()]);
        let from = if shape.is_some_and(needs_split) || (shape.is_none() && i % 16 == 0) { &split } else { &plain };
        let mut t = from[g.rng.below(from.len() as u64) as usize].clone();
        let before = t.lines();
        // The answer: file it again, and correct one value beside the page.
        t.filing = make::Filing { id: g.id(), category: g.category_other_than(&t.filing.category), method: "answer".into(), at: g.moment(2026) };
        let at = g.moment(2026);
        let v = &mut t.values[1];
        v.text.push_str(" (typed)");
        (v.method, v.confidence, v.at) = ("typed".into(), "1".into(), at);
        let expect = match shape {
            Some(shape) => named(breaker(shape, &mut t, &g, &retired)?),
            None => Pairs::new(),
        };
        let (remove, add) = make::diff(&before, &t.lines());
        out.push(ChangeSet { kind: "answer", remove: quads(&remove)?, add: quads(&add)?, expect });
    }
    for i in 0..statements {
        let shape = (i % 4 == 3).then(|| BREAKABLE[(i / 4) % BREAKABLE.len()]);
        let (mut lines, mut txs) = g.import(meta.newest, 60);
        let mut row = g.rng.below(60) as usize;
        if shape.is_some_and(needs_split) {
            let old = txs[row].clone();
            while txs[row].split.is_none() {
                txs[row] = g.tx(meta.newest, 6, &old.account, &old.import, old.row, true);
            }
        } else if shape == Some("TxAmount") {
            while txs[row].split.is_some() {
                row = (row + 1) % 60;
            }
        }
        let expect = match shape {
            Some(shape) => named(breaker(shape, &mut txs[row], &g, &retired)?),
            None => Pairs::new(),
        };
        lines.extend(txs.iter().flat_map(Tx::lines));
        out.push(ChangeSet { kind: "statement", remove: vec![], add: quads(&lines)?, expect });
    }
    for _ in 0..bulk {
        let mut order: Vec<usize> = (0..plain.len()).collect();
        g.rng.shuffle(&mut order);
        let category = g.category();
        let (mut remove, mut add) = (vec![], vec![]);
        for &i in order.iter().take(500) {
            let mut t = plain[i].clone();
            let before = t.lines();
            t.filing.category = if t.filing.category == category { g.category_other_than(&category) } else { category.clone() };
            (t.filing.method, t.filing.at) = ("answer".into(), g.moment(2026));
            let (r, a) = make::diff(&before, &t.lines());
            remove.extend(r);
            add.extend(a);
        }
        out.push(ChangeSet { kind: "bulk", remove: quads(&remove)?, add: quads(&add)?, expect: Pairs::new() });
    }
    g.rng.shuffle(&mut out);
    Ok(out)
}

// ---- S4 timing ----

const SEED: u64 = 4;

pub fn run(dir: &Path, sets: usize, json_out: Option<&Path>) -> Result<(), String> {
    let load_at_start = measure::load_average();
    let store = open::load(dir, open::Layout::Graph)?.store;
    let started = Instant::now();
    let v = Validator::new(SHAPES)?;
    let build_ms = started.elapsed().as_secs_f64() * 1000.0;
    let all = change_sets(dir, SEED, sets, sets, 20)?;
    let mut rows = Vec::new();
    for (i, c) in all.iter().enumerate() {
        let load = (i % 50 == 0).then(measure::load_average).flatten();
        let started = Instant::now();
        let found = v.check(&store, &c.remove, &c.add)?;
        let ms = started.elapsed().as_secs_f64() * 1000.0;
        let right = found == c.expect;
        if !right {
            eprintln!("set {i} ({}): expected {:?}, found {found:?}", c.kind, c.expect);
        }
        rows.push(json!({ "position": i + 1, "kind": c.kind, "ms": (ms * 1000.0).round() / 1000.0, "removed": c.remove.len(), "added": c.add.len(), "invalid": !c.expect.is_empty(), "right": right, "load_average": load }));
    }
    println!("| Option C | Sets | Median changed triples | p95 ms | Median ms | Slowest ms | Median of first 50 | Median of last 50 | Wrong verdicts | Result |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    let mut summary = Vec::new();
    for kind in ["answer", "statement", "bulk"] {
        let mine: Vec<&Json> = rows.iter().filter(|r| r["kind"] == kind).collect();
        let ms: Vec<f64> = mine.iter().filter_map(|r| r["ms"].as_f64()).collect();
        let changed: Vec<f64> = mine.iter().map(|r| (r["removed"].as_u64().unwrap_or(0) + r["added"].as_u64().unwrap_or(0)) as f64).collect();
        let wrong = mine.iter().filter(|r| r["right"] == false).count();
        let (p95, median) = (measure::percentile(&ms, 95.0), measure::percentile(&ms, 50.0));
        let n = ms.len();
        let first = measure::percentile(&ms[..n.min(50)], 50.0);
        let last = measure::percentile(&ms[n.saturating_sub(50)..], 50.0);
        let slowest = ms.iter().copied().fold(0.0, f64::max);
        let triples = measure::percentile(&changed, 50.0);
        let verdict = match kind {
            _ if wrong > 0 => "FAIL",
            "bulk" => "no pass line",
            _ if p95 >= 50.0 => "FAIL",
            _ if p95 > 40.0 => "PASS, weak",
            _ => "PASS",
        };
        println!("| {kind} | {n} | {triples:.0} | {p95:.2} | {median:.2} | {slowest:.2} | {first:.2} | {last:.2} | {wrong} | {verdict} |");
        summary.push(json!({ "kind": kind, "sets": n, "changed_triples_median": triples, "p95_ms": p95, "median_ms": median, "slowest_ms": slowest, "median_first_50_ms": first, "median_last_50_ms": last, "wrong_verdicts": wrong, "result": verdict }));
    }
    let peak = measure::peak_bytes();
    println!("validator built in {build_ms:.1} ms; process peak {:.0} MB", peak as f64 / 1e6);
    if let Some(path) = json_out {
        open::write_json(path, &json!({ "spike": "S4", "option": "c", "system": measure::system(), "runner_image": open::runner_image(), "seed": SEED,
            "load_average_at_start": load_at_start, "load_average_at_end": measure::load_average(), "triples": store.len().map_err(s)?,
            "validator_build_ms": build_ms, "peak_bytes": peak, "summary": summary, "sets": rows }))?;
    }
    Ok(())
}

// ---- agreement with pySHACL ----

const PYSHACL: &str = r#"
import sys, json, rdflib, pyshacl
SH = rdflib.Namespace("http://www.w3.org/ns/shacl#")
shapes = rdflib.Graph().parse(sys.argv[1], format="turtle")
for path in sys.stdin.read().split("\n"):
    if not path:
        continue
    data = rdflib.Graph().parse(path, format="nt")
    conforms, report, text = pyshacl.validate(data, shacl_graph=shapes, inference="none", advanced=False)
    if not isinstance(report, rdflib.Graph):
        sys.exit("pySHACL failed: " + str(report))
    top = report.objects(next(report.subjects(rdflib.RDF.type, SH.ValidationReport)), SH.result)
    pairs = sorted({(report.value(r, SH.focusNode).n3(), report.value(r, SH.sourceShape).n3()) for r in top})
    print(json.dumps({"conforms": bool(conforms), "pairs": pairs}), flush=True)
"#;

pub fn agree(work: &Path) -> Result<(), String> {
    let dir = work.join("data");
    make::make(2, 5_000, &dir)?;
    let v = Validator::new(SHAPES)?;
    let store = open::load(&dir, open::Layout::Graph)?.store;
    let sets = change_sets(&dir, SEED, 80, 20, 0)?;
    let triple = |q: &Quad| format!("{} {} {} .", q.subject, q.predicate, q.object);
    let base: Vec<String> = store.iter().map(|q| q.map(|q| triple(&q)).map_err(s)).collect::<Result<_, _>>()?;
    let shapes = work.join("shapes.ttl");
    std::fs::write(&shapes, SHAPES).map_err(s)?;
    let mut paths = Vec::new();
    for i in 0..=sets.len() {
        let p = work.join(format!("graph-{i}.nt"));
        let mut f = std::io::BufWriter::new(std::fs::File::create(&p).map_err(s)?);
        let (removed, added): (HashSet<String>, Vec<String>) = match i.checked_sub(1) {
            Some(j) => (sets[j].remove.iter().map(triple).collect(), sets[j].add.iter().map(triple).collect()),
            None => Default::default(),
        };
        for l in base.iter().filter(|l| !removed.contains(*l)).chain(&added) {
            writeln!(f, "{l}").map_err(s)?;
        }
        f.flush().map_err(s)?;
        paths.push(p.to_string_lossy().into_owned());
    }
    let mut child = Command::new("python3").args(["-c", PYSHACL]).arg(&shapes).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().map_err(|e| format!("python3: {e}"))?;
    child.stdin.take().ok_or("no stdin")?.write_all(paths.join("\n").as_bytes()).map_err(s)?;
    let output = child.wait_with_output().map_err(s)?;
    if !output.status.success() {
        return Err("pySHACL did not finish".into());
    }
    let answers: Vec<Json> = String::from_utf8_lossy(&output.stdout).lines().map(|l| serde_json::from_str(l).map_err(s)).collect::<Result<_, _>>()?;
    if answers.len() != sets.len() + 1 {
        return Err(format!("pySHACL answered {} of {}", answers.len(), sets.len() + 1));
    }
    if answers[0]["conforms"] != true {
        return Err(format!("the unchanged graph does not conform: {}", answers[0]["pairs"]));
    }
    let (mut same, mut against_generator, mut invalid) = (0, 0, 0);
    for (i, c) in sets.iter().enumerate() {
        let theirs: Pairs = serde_json::from_value(answers[i + 1]["pairs"].clone()).map_err(s)?;
        let ours = v.check(&store, &c.remove, &c.add)?;
        invalid += usize::from(!theirs.is_empty());
        if ours == theirs {
            same += 1;
        } else {
            eprintln!("set {i} ({}): option {ours:?}, pySHACL {theirs:?}", c.kind);
        }
        against_generator += usize::from(theirs != c.expect);
    }
    let verdict = if same == sets.len() { "PASS" } else { "FAIL" };
    println!("agree, option c: {} triples; unchanged graph conforms; {same}/{} change sets agree with pySHACL ({invalid} invalid); pySHACL differs from the generator on {against_generator}; {verdict}", base.len(), sets.len());
    std::fs::remove_dir_all(work).map_err(s)?;
    Ok(())
}
