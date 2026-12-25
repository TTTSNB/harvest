//! Shapes on the nodes a change touches: shacl-rust on a small copy of what each shape can reach.
//! The reader stops on anything it does not know, because shacl-rust drops some constraints in
//! silence. Ported from the spike that measured it (`spike/w0-store`).
use super::vocab::{H, RDF_TYPE};
use oxigraph::{
    io::{RdfFormat, RdfParser},
    model::{Graph, NamedNode, NamedOrBlankNode, NamedOrBlankNodeRef, Quad, Term, TermRef, TripleRef},
    sparql::SparqlEvaluator,
    store::{Store, Transaction},
};
use shacl_rust::{validation::{dataset::ValidationDataset, TargetResolutionCache}, Shape, Target};
use std::{collections::{HashMap, HashSet}, sync::OnceLock};

const SH: &str = "http://www.w3.org/ns/shacl#";
const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
const XSD: &str = "http://www.w3.org/2001/XMLSchema#";

fn s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

// ---- the shared reading of the shapes file, and what it says about paths ----

#[derive(Clone, Debug, PartialEq)]
struct Step {
    predicate: NamedNode,
    inverse: bool,
}
type Steps = Vec<Step>;
#[derive(Default)]
struct Constraints {
    closed: bool,
    class: bool,
    properties: Vec<(Steps, Constraints)>,
    /// sh:node, sh:not and sh:or on the same node.
    same: Vec<Constraints>,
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
    fn shape(&self, node: &NamedOrBlankNode, property: bool, depth: usize) -> Result<Constraints, String> {
        if depth > 8 {
            return Err("shapes nest too deeply".into());
        }
        let mut m = Constraints::default();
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
            if p == &format!("{H}reads") {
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
                "message" => {
                    single()?;
                    literal(&["string"])?;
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
                    let (select, reads) = (self.objects(&n, &format!("{SH}select")), self.objects(&n, &format!("{H}reads")));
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
    fn add(&mut self, m: &Constraints, prefix: &[Step], target: &NamedNode) {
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

/// The walks by what sets them off, so that a changed statement looks only at its own, and a walk that
/// several rules share is made once.
#[derive(Default)]
struct Ways {
    /// Every way back there is, each once.
    ways: Vec<Steps>,
    /// For each predicate: the ways to go back from the subject, and from the object of an inverse step.
    from_subject: HashMap<NamedNode, Vec<usize>>,
    from_object: HashMap<NamedNode, Vec<usize>>,
    /// For any statement about a node, and for one that says what a node is.
    closed: Vec<usize>,
    classes: Vec<usize>,
}
impl Ways {
    fn of(walks: &Walks) -> Self {
        let mut out = Ways::default();
        for path in &walks.steps {
            for (i, step) in path.iter().enumerate() {
                let way = out.way(&path[..i]);
                let by = if step.inverse { &mut out.from_object } else { &mut out.from_subject };
                once(by.entry(step.predicate.clone()).or_default(), way);
            }
        }
        for (prefix, _) in walks.closed.iter().filter(|c| !c.0.is_empty()) {
            let way = out.way(prefix);
            once(&mut out.closed, way);
        }
        for path in &walks.classes {
            let way = out.way(path);
            once(&mut out.classes, way);
        }
        out
    }
    fn way(&mut self, steps: &[Step]) -> usize {
        self.ways.iter().position(|w| w == steps).unwrap_or_else(|| {
            self.ways.push(steps.to_vec());
            self.ways.len() - 1
        })
    }
}
fn once(list: &mut Vec<usize>, way: usize) {
    if !list.contains(&way) {
        list.push(way);
    }
}

/// The parsed shapes. One graph is leaked on purpose: shacl-rust borrows it for the process.
pub(crate) struct Rules {
    graph: &'static Graph,
    shapes: &'static [Shape<'static>],
    targets: Vec<(NamedNode, Constraints)>,
    walks: Walks,
    ways: Ways,
}

/// (focus node, shape name, the message the owner reads)
pub(crate) type Verdict = (String, &'static str, &'static str);

fn rdf_type() -> NamedNode {
    NamedNode::new_unchecked(RDF_TYPE)
}
fn as_node(t: Term) -> Option<NamedOrBlankNode> {
    Reader::node(&t).ok()
}
pub(crate) type Nodes = HashSet<NamedOrBlankNode>;

fn subjects(t: &Transaction<'_>, predicate: &NamedNode, object: &NamedOrBlankNode) -> Result<Vec<NamedOrBlankNode>, String> {
    let o: Term = object.clone().into();
    t.quads_for_pattern(None, Some(predicate.as_ref()), Some(o.as_ref()), None).map(|q| q.map(|q| q.subject).map_err(s)).collect()
}
fn objects(t: &Transaction<'_>, subject: &NamedOrBlankNode, predicate: &NamedNode) -> Result<Vec<Term>, String> {
    t.quads_for_pattern(Some(subject.as_ref()), Some(predicate.as_ref()), None, None).map(|q| q.map(|q| q.object).map_err(s)).collect()
}

impl Rules {
    pub fn load(ttl: &str) -> Result<Self, String> {
        let mut graph = Graph::new();
        for q in RdfParser::from_format(RdfFormat::Turtle).for_slice(ttl.as_bytes()) {
            let q = q.map_err(|e| format!("the shapes do not parse: {e}"))?;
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
        let graph: &'static Graph = Box::leak(Box::new(graph));
        let shapes = Vec::leak(shacl_rust::parse_shapes(graph).map_err(s)?);
        let ways = Ways::of(&walks);
        Ok(Rules { graph, shapes, targets, walks, ways })
    }

    /// Adds the nodes that reach `from` through `steps`.
    fn back(&self, t: &Transaction<'_>, from: &NamedOrBlankNode, steps: &[Step], out: &mut Nodes) -> Result<(), String> {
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
    pub fn follow(&self, t: &Transaction<'_>, changes: &[Quad], out: &mut Nodes) -> Result<(), String> {
        let ty = rdf_type();
        let none = Vec::new();
        // The statements of one node stand together in a change: what it is is asked once for all of
        // them, and no way back from it is walked twice.
        let mut at: Option<&NamedOrBlankNode> = None;
        let mut walked = vec![false; self.ways.ways.len()];
        for q in changes {
            if at != Some(&q.subject) {
                at = Some(&q.subject);
                walked.fill(false);
                let types = objects(t, &q.subject, &ty)?;
                if self.walks.closed.iter().any(|(prefix, class)| prefix.is_empty() && types.iter().any(|x| matches!(x, Term::NamedNode(x) if x == class))) {
                    out.insert(q.subject.clone());
                }
            }
            let mut ways: Vec<usize> = self.ways.from_subject.get(&q.predicate).unwrap_or(&none).iter().chain(&self.ways.closed).copied().collect();
            if q.predicate == ty {
                out.insert(q.subject.clone());
                ways.extend(&self.ways.classes);
            }
            for way in ways {
                if !std::mem::replace(&mut walked[way], true) {
                    self.back(t, &q.subject, &self.ways.ways[way], out)?;
                }
            }
            if let (Some(ways), Some(start)) = (self.ways.from_object.get(&q.predicate), as_node(q.object.clone())) {
                for &way in ways {
                    self.back(t, &start, &self.ways.ways[way], out)?;
                }
            }
        }
        Ok(())
    }

    /// Copies what one shape can reach from a node.
    fn copy(&self, t: &Transaction<'_>, node: &NamedOrBlankNode, m: &Constraints, out: &mut Graph) -> Result<(), String> {
        // A closed shape needs every statement of the node; its own properties are then among them.
        let mut own = None;
        if m.closed {
            let all = t.quads_for_pattern(Some(node.as_ref()), None, None, None).collect::<Result<Vec<_>, _>>().map_err(s)?;
            for q in &all {
                out.insert(TripleRef::new(&q.subject, &q.predicate, &q.object));
            }
            own = Some(all);
        } else {
            let ty = rdf_type();
            for o in objects(t, node, &ty)? {
                out.insert(TripleRef::new(node, &ty, &o));
            }
        }
        for (path, child) in &m.properties {
            let values = match (&own, path.as_slice()) {
                (Some(all), [step]) if !step.inverse => all.iter().filter(|q| q.predicate == step.predicate).filter_map(|q| as_node(q.object.clone())).collect(),
                _ => self.forward(t, node, path, out)?,
            };
            for value in values {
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

    /// The shapes on the touched nodes, read through the transaction that holds the change.
    pub fn touched(&self, t: &Transaction<'_>, affected: &Nodes) -> Result<Vec<Verdict>, String> {
        let ty = rdf_type();
        let mut small = Graph::new();
        let mut focus: HashMap<NamedNode, Vec<Term>> = HashMap::new();
        for node in affected {
            let types = objects(t, node, &ty)?;
            for (class, model) in &self.targets {
                if types.contains(&Term::from(class.clone())) {
                    self.copy(t, node, model, &mut small)?;
                    focus.entry(class.clone()).or_default().push(node.clone().into());
                }
            }
        }
        let dataset = ValidationDataset::from_graphs(small, self.graph.clone()).map_err(s)?;
        let mut cache = TargetResolutionCache::default();
        for shape in self.shapes {
            for &target in &shape.targets {
                let Target::Class(NamedOrBlankNodeRef::NamedNode(class)) = target else { return Err("only sh:targetClass is supported".into()) };
                cache.entry(target).or_insert_with(|| focus.get(&class.into_owned()).into_iter().flatten().map(Term::as_ref).collect());
            }
        }
        let mut found = vec![];
        for shape in self.shapes.iter().filter(|x| !x.targets.is_empty()) {
            for r in shape.validate_with_target_cache(&dataset, &cache).get_results() {
                found.push(self.verdict(&r.focus_node().to_string(), &r.source_shape().to_string())?);
            }
        }
        Ok(sorted(found))
    }

    /// Every shape on every node of a graph, without the affected set.
    pub fn whole(&self, store: &Store) -> Result<Vec<Verdict>, String> {
        let mut graph = Graph::new();
        for q in store.iter() {
            let q = q.map_err(s)?;
            graph.insert(TripleRef::new(&q.subject, &q.predicate, &q.object));
        }
        let dataset = ValidationDataset::from_graphs(graph, self.graph.clone()).map_err(s)?;
        let report = shacl_rust::validate(&dataset, self.shapes);
        let found = report.get_results().iter().map(|r| self.verdict(&r.focus_node().to_string(), &r.source_shape().to_string()));
        Ok(sorted(found.collect::<Result<_, _>>()?))
    }

    /// The shape's name and message, borrowed from the leaked graph.
    fn verdict(&self, focus: &str, shape: &str) -> Result<Verdict, String> {
        let iri = shape.trim_start_matches('<').trim_end_matches('>');
        let message = NamedNode::new_unchecked(format!("{SH}message"));
        let found = self.graph.triples_for_predicate(&message).find_map(|t| match (t.subject, t.object) {
            (NamedOrBlankNodeRef::NamedNode(n), TermRef::Literal(l)) if n.as_str() == iri => Some((n.as_str(), l.value())),
            _ => None,
        });
        let (shape, message) = found.ok_or_else(|| format!("{shape} has no message"))?;
        let node = focus.trim_start_matches('<').trim_end_matches('>').to_owned();
        Ok((node, shape.rsplit('#').next().unwrap_or(shape), message))
    }
}

fn sorted(mut found: Vec<Verdict>) -> Vec<Verdict> {
    found.sort_unstable();
    found.dedup();
    found
}

/// The shapes of this build, parsed once per process.
pub(crate) fn rules() -> Result<&'static Rules, String> {
    static RULES: OnceLock<Result<Rules, String>> = OnceLock::new();
    RULES.get_or_init(|| Rules::load(include_str!("../../ontology/shapes.ttl"))).as_ref().map_err(Clone::clone)
}
