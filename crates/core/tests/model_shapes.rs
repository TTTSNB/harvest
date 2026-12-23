//! The ontology, the shape reader and the shapes on touched nodes.
use harvest_core::{graph::Change, model::{probe, vocab::{self, H}}};
use oxigraph::{
    io::{RdfFormat, RdfParser},
    model::{NamedOrBlankNode, Quad, Term},
    store::Store,
};
use std::collections::{BTreeMap, BTreeSet};

const ONTOLOGY: &str = include_str!("../ontology/harvest.ttl");
const SHAPES: &str = include_str!("../ontology/shapes.ttl");
const SH: &str = "http://www.w3.org/ns/shacl#";

fn parse(format: RdfFormat, text: &str) -> Vec<Quad> {
    RdfParser::from_format(format).for_slice(text.as_bytes()).collect::<Result<_, _>>().expect("parses")
}

fn name(node: &NamedOrBlankNode) -> String {
    match node {
        NamedOrBlankNode::NamedNode(n) => n.as_str().to_owned(),
        NamedOrBlankNode::BlankNode(b) => b.to_string(),
    }
}

/// T1
#[test]
fn ontology_and_constants_agree() {
    let ontology = parse(RdfFormat::Turtle, ONTOLOGY);
    let declared: BTreeSet<String> =
        ontology.iter().map(|q| name(&q.subject)).filter(|s| s.starts_with(H)).collect();
    let constants: BTreeSet<String> = vocab::TERMS.iter().map(|t| t.0.to_owned()).collect();
    assert_eq!(declared, constants);
    for term in &constants {
        for about in ["label", "comment"] {
            let p = format!("http://www.w3.org/2000/01/rdf-schema#{about}");
            assert!(ontology.iter().any(|q| name(&q.subject) == *term && q.predicate.as_str() == p), "{term} has no {about}");
        }
    }
    let versions: Vec<String> = ontology
        .iter()
        .filter(|q| q.predicate.as_str() == "http://www.w3.org/2002/07/owl#versionInfo")
        .map(|q| q.object.to_string())
        .collect();
    assert_eq!(versions, [format!("\"{}\"", vocab::MODEL_VERSION)]);
    assert_eq!(vocab::TERMS.iter().map(|t| t.1).max(), Some(vocab::MODEL_VERSION));

    let shapes = parse(RdfFormat::Turtle, SHAPES);
    for q in &shapes {
        for t in [name(&q.subject), q.predicate.as_str().to_owned(), q.object.to_string().trim_matches(['<', '>']).to_owned()] {
            assert!(!t.starts_with(H) || constants.contains(&t), "{t} is not declared");
        }
        // A rule's query names its terms in full.
        if let Term::Literal(l) = &q.object {
            for word in l.value().split(['<', '>']).filter(|w| w.starts_with(H)) {
                assert!(constants.contains(word), "{word} is not declared");
            }
        }
    }
    // What can be reported: every targeted shape and every property shape, each with one message.
    let reported: Vec<&Quad> = shapes
        .iter()
        .filter(|q| [format!("{SH}targetClass"), format!("{SH}property")].contains(&q.predicate.as_str().to_owned()))
        .collect();
    assert!(reported.len() > 20, "too few shapes: {}", reported.len());
    let mut messages: BTreeMap<String, usize> = BTreeMap::new();
    for q in shapes.iter().filter(|q| q.predicate.as_str() == format!("{SH}message")) {
        *messages.entry(name(&q.subject)).or_default() += 1;
    }
    for q in reported {
        let shape = if q.predicate.as_str().ends_with("property") { q.object.to_string() } else { format!("<{}>", name(&q.subject)) };
        assert!(shape.starts_with("<https://github.com/TTTSNB/harvest/shapes#"), "{shape} has no IRI of its own");
        assert_eq!(messages.get(shape.trim_matches(['<', '>'])), Some(&1), "{shape} needs one message");
    }
}

/// T2
#[test]
fn unknown_or_malformed_shapes_stop() {
    assert_eq!(probe::load_shapes(SHAPES), Ok(()));
    let head = "@prefix sh: <http://www.w3.org/ns/shacl#> . @prefix xsd: <http://www.w3.org/2001/XMLSchema#> . \
                @prefix h: <https://github.com/TTTSNB/harvest/ns#> . @prefix s: <https://github.com/TTTSNB/harvest/shapes#> . ";
    let property = |body: &str| format!("s:T a sh:NodeShape ; sh:targetClass h:Line ; sh:property s:P . s:P sh:path h:amount ; {body} .");
    let target = |body: &str| format!("s:T a sh:NodeShape ; sh:targetClass h:Line ; {body} .");
    let rule = |body: &str| target(&format!("sh:sparql s:R . s:R {body}"));
    let cases: Vec<(String, &str)> = vec![
        ("s:T sh:targetClass".into(), "parse"),
        ("s:T a sh:NodeShape .".into(), "no shape has a target"),
        ("s:T sh:targetClass \"Line\" .".into(), "not a class"),
        (target("sh:flavour 1"), "unknown constraint"),
        (target("h:other 1"), "unknown statement"),
        (target("h:reads ( h:amount )"), "belongs on a sh:sparql rule"),
        (target("a h:Line"), "malformed"),
        (target("sh:path h:amount"), "a node shape none"),
        (target("sh:property s:P . s:P sh:minCount 1"), "one sh:path"),
        (target("sh:node s:Nothing"), "says nothing"),
        (target("sh:node \"text\""), "should be a node"),
        (target("sh:or ( )"), "empty list"),
        (target("sh:or s:Open . s:Open <http://www.w3.org/1999/02/22-rdf-syntax-ns#first> s:T"), "well-formed list"),
        (target("sh:not s:T"), "too deeply"),
        (target("sh:closed \"yes\""), "malformed"),
        (target("sh:closed \"yes\"^^xsd:boolean"), "malformed"),
        (target("sh:ignoredProperties ( \"a\" )"), "malformed"),
        (property("sh:minCount \"one\""), "malformed"),
        (property("sh:minCount -1"), "malformed"),
        (property("sh:minCount 1, 2"), "given twice"),
        (property("sh:datatype \"date\""), "malformed"),
        (property("sh:class \"Line\""), "malformed"),
        (property("sh:nodeKind sh:Anything"), "malformed"),
        (property("sh:pattern \"(\""), "malformed"),
        (property("sh:minInclusive \"low\""), "malformed"),
        (property("sh:maxInclusive \"low\"^^xsd:decimal"), "malformed"),
        ("s:T sh:targetClass h:Line ; sh:property s:P . s:P sh:path \"x\" .".into(), "should be a node"),
        ("s:T sh:targetClass h:Line ; sh:property s:P . s:P sh:path [ sh:alternativePath ( h:a h:b ) ] .".into(), "unsupported path"),
        (rule("h:reads ( h:amount )"), "one sh:select"),
        (rule("sh:select \"SELECT\" ; h:reads ( h:amount )"), "s:R"),
        (rule("sh:select \"SELECT $this WHERE {}\""), "nothing else"),
        (rule("sh:select \"SELECT $this WHERE {}\" ; h:reads ( h:amount ) ; sh:message \"no\""), "nothing else"),
    ];
    for (body, words) in cases {
        let got = probe::load_shapes(&format!("{head}{body}"));
        let why = got.expect_err(&body);
        let words = if words == "s:R" { "shapes#R" } else { words };
        assert!(why.contains(words), "{body}: {why}");
    }
}

/// A small graph every shape passes. `#` is replaced by the number of the copy.
const WORLD: &str = r#"
id:d# a h:Document ; h:fileName "a.pdf" ; h:addedAt "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:byteCount 10 ; h:mediaType "application/pdf" ; h:pageCount 1 .
id:r# a h:Reading ; prov:used id:d# ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:number 1 ; h:readerVersion 1 ; h:method "text" ; h:confidence "1"^^xsd:decimal ; h:layout "two-date-card" ; h:proof "balanced" .
id:no# a h:Reading ; prov:used id:d# ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:number 1 ; h:readerVersion 1 ; h:method "text" ; h:confidence "0"^^xsd:decimal ; h:refusal "total" .
id:s# a h:Statement ; prov:wasGeneratedBy id:r# ; h:account id:a# ; h:from "2025-05-21"^^xsd:date ; h:to "2025-06-20"^^xsd:date .
id:l# a h:Line ; prov:wasGeneratedBy id:r# ; h:printedKind "purchase" ; h:pairedBy "new" ; h:region "1 1 2 3 4" ; h:pairedWith id:t# .
id:v# a h:Value ; h:of id:l# ; h:amount 12.5 ; h:text "12.50" ; h:region "1 1 2 3 4" .
id:e# a h:Value ; h:of id:s# ; h:accountEnding "1234" ; h:text "1234" ; h:region "1 1 2 3 4" .
id:a# a h:Account .
id:c# a h:Category ; h:label "Fuel" ; h:kind "expense" .
id:t# a h:Transaction ; h:account id:a# ; h:line id:l# ; h:date "2025-06-01"^^xsd:date ; h:amount 12.5 ; h:filing id:f# .
id:u# a h:Transaction ; h:account id:a# ; h:held "no-source" .
id:f# a h:Answer, h:Filing ; h:about id:t# ; h:use "split" ; h:reason "two jobs" ; h:number 2 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:p# a h:Part ; h:partOf id:f# ; h:amount 7.5 ; h:use "business" ; h:category id:c# .
id:q# a h:Part ; h:partOf id:f# ; h:amount 5.0 ; h:use "personal" .
id:o# a h:Answer, h:Override ; h:about id:t# ; h:amount 13.0 ; h:reason "tip" ; h:number 3 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:pa# a h:Answer, h:Pairing ; h:about id:l# ; h:to id:t# ; h:number 3 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:ac# a h:Answer, h:AccountChoice ; h:about id:d# ; h:to id:a# ; h:number 3 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:rp# a h:Answer, h:Replacement ; h:about id:d# ; h:to id:d# ; h:number 3 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:rm# a h:Answer, h:Removal ; h:about id:d# ; h:number 3 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:un# a h:Answer, h:Undo ; h:undoes id:rm# ; h:number 4 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
"#;

/// (node, shape, statements removed, statements added)
type Case = (&'static str, &'static str, &'static str, &'static str);

/// One break for every shape of the specification, each reported on one node by one shape.
const BREAKS: [Case; 27] = [
    ("d", "DocumentName", r#"id:d# h:fileName "a.pdf" ."#, r#"id:d# h:fileName "  " ."#),
    ("c", "CategoryKind", r#"id:c# h:kind "expense" ."#, r#"id:c# h:kind "spend" ."#),
    ("r", "ReadingDocument", "id:r# prov:used id:d# .", "id:r# prov:used id:a# ."),
    ("r", "ReadingConfidence", r#"id:r# h:confidence "1"^^xsd:decimal ."#, r#"id:r# h:confidence "2"^^xsd:decimal ."#),
    ("r", "ReadingOutcome", "", r#"id:r# h:refusal "total" ."#),
    ("s", "StatementConfirmed", "", "id:s# h:confirmedBy id:no# ."),
    ("s", "StatementAccount", "id:s# h:account id:a# .", "id:s# h:account id:c# ."),
    ("l", "LineConfirmed", "", "id:l# h:confirmedBy id:no# ."),
    ("l", "LineAmount", "id:v# h:amount 12.5 .", ""),
    ("v", "ValueRegion", r#"id:v# h:region "1 1 2 3 4" ."#, r#"id:v# h:region "0 1 2 3 4" ."#),
    ("e", "ValueEnding", r#"id:e# h:accountEnding "1234" ."#, r#"id:e# h:accountEnding "9111111111111111" ."#),
    ("v", "ValueAmount", "id:v# h:amount 12.5 .", "id:v# h:amount 13.005 ."),
    ("t", "TxDate", "", r#"id:t# h:date "2025-06-02"^^xsd:date ."#),
    ("t", "Sourced", "id:t# h:line id:l# .", ""),
    ("t", "OwnFiling", "id:f# h:about id:t# .", "id:f# h:about id:u# ."),
    ("t", "SplitSum", "id:q# h:amount 5.0 .", "id:q# h:amount 5.01 ."),
    ("o", "AnswerTime", r#"id:o# prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ."#, ""),
    ("f", "FilingForm", r#"id:f# h:reason "two jobs" ."#, ""),
    ("z", "PartAmount", "", r#"id:z# a h:Part ; h:partOf id:f# ; h:amount 0.0 ; h:use "personal" ."#),
    ("q", "PartCategory", "", "id:q# h:category id:c# ."),
    ("o", "OverrideReason", r#"id:o# h:reason "tip" ."#, r#"id:o# h:reason " " ."#),
    ("o", "OverrideFact", "", r#"id:o# h:date "2025-06-02"^^xsd:date ."#),
    ("pa", "PairingTo", "id:pa# h:to id:t# .", "id:pa# h:to id:a# ."),
    ("ac", "AccountChoiceTo", "id:ac# h:to id:a# .", "id:ac# h:to id:d# ."),
    ("rp", "ReplacementAbout", "id:rp# h:about id:d# .", "id:rp# h:about id:t# ."),
    ("rm", "RemovalAbout", "id:rm# h:about id:d# .", "id:rm# h:about id:t# ."),
    ("un", "UndoUndoes", "id:un# h:undoes id:rm# .", "id:un# h:undoes id:d# ."),
];

/// Changes that stay within the rules, and breaks that reach a rule from its far end.
const OTHERS: [(&str, &str); 6] = [
    (r#"id:c# h:label "Fuel" ."#, r#"id:c# h:label "Diesel" ."#),
    ("id:p# h:amount 7.5 . id:q# h:amount 5.0 .", "id:p# h:amount 6.5 . id:q# h:amount 6.0 ."),
    (r#"id:t# h:date "2025-06-01"^^xsd:date ."#, r#"id:t# h:date "2024-12-31"^^xsd:date ."#),
    ("id:t# h:amount 12.5 .", "id:t# h:amount 12.4 ."),
    ("id:q# h:partOf id:f# .", ""),
    ("id:r# a h:Reading .", "id:r# a h:Account ."),
];

fn turtle(body: &str, copy: usize) -> Vec<Quad> {
    let head = "@prefix h: <https://github.com/TTTSNB/harvest/ns#> . @prefix id: <https://github.com/TTTSNB/harvest/id/> . \
                @prefix prov: <http://www.w3.org/ns/prov#> . @prefix xsd: <http://www.w3.org/2001/XMLSchema#> . \
                <https://github.com/TTTSNB/harvest/id/g/shared> {";
    parse(RdfFormat::TriG, &format!("{head}{} }}", body.replace('#', &copy.to_string())))
}

fn stored(copies: usize) -> Store {
    let store = Store::new().expect("a store");
    for copy in 0..copies {
        for q in turtle(WORLD, copy) {
            store.insert(&q).expect("inserted");
        }
    }
    store
}

fn verdict(node: &str, copy: usize, shape: &str) -> (String, String) {
    (format!("https://github.com/TTTSNB/harvest/id/{node}{copy}"), shape.to_owned())
}

/// T3
#[test]
fn each_rule_has_a_breaking_and_a_passing_case() {
    let store = stored(1);
    assert_eq!(probe::whole(&store), Ok(vec![]), "the world passes");
    let everything = Change { remove: vec![], add: turtle(WORLD, 0) };
    assert_eq!(probe::touched(&Store::new().expect("a store"), &everything), Ok(vec![]));
    for (node, shape, remove, add) in BREAKS {
        let change = Change { remove: turtle(remove, 0), add: turtle(add, 0) };
        let expected = Ok(vec![verdict(node, 0, shape)]);
        assert_eq!(probe::touched(&store, &change), expected, "{shape}");
    }
    assert_eq!(store.len().expect("a length"), stored(1).len().expect("a length"), "the check writes nothing");
}

fn touched_against_whole(range: std::ops::Range<usize>) {
    const COPIES: usize = 4;
    let store = stored(COPIES);
    let mut broken_shapes = BTreeSet::new();
    let (mut broken, mut wrong_far) = (0, 0);
    for i in range.clone() {
        let copy = (i * 7 + i / 3) % COPIES;
        let (remove, add) = match i % 4 {
            3 => {
                let case = BREAKS[(i / 4) % BREAKS.len()];
                broken += 1;
                (case.2, case.3)
            }
            _ => OTHERS[(i / 4 + i % 4) % OTHERS.len()],
        };
        let change = Change { remove: turtle(remove, copy), add: turtle(add, copy) };
        let after = stored(0);
        for q in store.iter() {
            after.insert(&q.expect("a quad")).expect("inserted");
        }
        for q in &change.remove {
            after.remove(q).expect("removed");
        }
        for q in &change.add {
            after.insert(q).expect("inserted");
        }
        let whole = probe::whole(&after).expect("validates");
        assert_eq!(probe::touched(&store, &change).as_ref(), Ok(&whole), "set {i}: {remove} / {add}");
        broken_shapes.extend(whole.iter().map(|v| v.1.clone()));
        wrong_far += usize::from(i % 4 != 3 && !whole.is_empty());
    }
    assert!(broken >= range.len() / 4, "a quarter is broken");
    assert!(wrong_far > 0, "a rule is reached from its far end");
    for case in BREAKS {
        assert!(broken_shapes.contains(case.1), "{} was never broken", case.1);
    }
}

/// T4, in four parts that run side by side: 500 change sets in all.
#[test]
fn touched_nodes_give_the_full_verdict_1() {
    touched_against_whole(0..125);
}
#[test]
fn touched_nodes_give_the_full_verdict_2() {
    touched_against_whole(125..250);
}
#[test]
fn touched_nodes_give_the_full_verdict_3() {
    touched_against_whole(250..375);
}
#[test]
fn touched_nodes_give_the_full_verdict_4() {
    touched_against_whole(375..500);
}
