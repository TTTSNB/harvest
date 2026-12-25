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

/// A small graph every shape passes. `#` is replaced by the number of the copy; written behind a digit
/// (`5#`: 50, 51, ..) it gives each copy a paper number and an export number of its own.
const WORLD: &str = r#"
id:d# a h:Document ; h:fileName "a.pdf" ; h:addedAt "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:byteCount 10 ; h:mediaType "application/pdf" ; h:pageCount 1 ; h:paperNumber 5# .
id:dn# a h:Document ; h:fileName "b.pdf" ; h:addedAt "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:byteCount 10 ; h:mediaType "application/pdf" ; h:paperNumber 6# .
id:r# a h:Reading ; prov:used id:d# ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:number 1 ; h:readerVersion 1 ; h:method "text" ; h:confidence "1"^^xsd:decimal ; h:layout "two-date-card" ; h:proof "balanced" .
id:no# a h:Reading ; prov:used id:d# ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:number 1 ; h:readerVersion 1 ; h:method "text" ; h:confidence "0"^^xsd:decimal ; h:refusal "total" .
id:s# a h:Statement ; prov:wasGeneratedBy id:r# ; h:account id:a# ; h:from "2025-05-21"^^xsd:date ; h:to "2025-06-20"^^xsd:date .
id:l# a h:Line ; prov:wasGeneratedBy id:r# ; h:printedKind "purchase" ; h:pairedBy "new" ; h:region "1 1 2 3 4" ; h:pairedWith id:t# .
id:v# a h:Value ; h:of id:l# ; h:amount 12.5 ; h:text "12.50" ; h:region "1 1 2 3 4" .
id:e# a h:Value ; h:of id:s# ; h:accountEnding "1234" ; h:text "1234" ; h:region "1 1 2 3 4" .
id:a# a h:Account .
id:li# a h:Reading ; prov:used id:d# ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:number 1 ; h:readerVersion 1 ; h:method "table" ; h:confidence "1"^^xsd:decimal ; h:layout "bank-list" ; h:proof "listed" ; h:under id:ok# .
id:ok# a h:Answer, h:Acceptance ; h:about id:d# ; h:rows 1 ; h:out 12.5 ; h:into 0.0 ; h:number 3 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:na# a h:Answer, h:NotAccount ; h:about id:d# ; h:to id:a# ; h:number 3 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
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
id:a2# a h:Account ; h:label "Loan" .
id:t2# a h:Transaction ; h:account id:a2# ; h:held "no-source" .
id:en# a h:Party ; h:label "The business" ; h:role "business" .
id:ot# a h:Party ; h:label "Invented Co" ; h:role "other" .
id:own# a h:Answer, h:Ownership ; h:about id:a# ; h:entity id:en# ; h:usedFor "both" ; h:card "8820" ; h:since "2025-01-01"^^xsd:date ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:oth# a h:Answer, h:Ownership ; h:about id:a2# ; h:entity id:ot# ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:ret# a h:Answer, h:OwnTaxReturn ; h:about id:en# ; h:says "no" ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:pf# a h:Answer, h:PaidFrom ; h:about id:a# ; h:through "card 5678" ; h:paidBy id:a2# ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:pn# a h:Answer, h:PaidFrom ; h:about id:t# ; h:notFrom id:a2# ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:al# a h:Answer, h:Always ; h:about id:t# ; h:use "business" ; h:category id:c# ; h:since "2025-01-01"^^xsd:date ; h:upTo 25.0 ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:at# a h:Answer, h:Always ; h:about id:t# ; h:use "transfer" ; h:to id:a2# ; h:since "2025-01-01"^^xsd:date ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:jn# a h:Answer, h:Join ; h:about id:t# ; h:with id:t2# ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:nj# a h:Answer, h:NotJoined ; h:about id:t# ; h:with id:t2# ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:sm# a h:Answer, h:SameMoney ; h:about id:t# ; h:with id:t2# ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:ns# a h:Answer, h:NotSame ; h:about id:t# ; h:with id:t2# ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:nst# a h:Answer, h:NoStatement ; h:about id:a# ; h:from "2025-02-01"^^xsd:date ; h:to "2025-02-28"^^xsd:date ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:lm# a h:Answer, h:Certainty ; h:atLeast 95 ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:le# a h:Answer, h:FilesFromHistory ; h:side "personal" ; h:since "2025-01-01"^^xsd:date ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "history" ; h:click id:k# .
id:lu# a h:Answer, h:Undo ; h:undoes id:le# ; h:number 6 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "history" ; h:click id:k# .
id:pb# a h:Answer, h:PastBook ; h:about id:d# ; h:year 2021 ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:hd# a h:Answer, h:Heading ; h:text "pottery" ; h:category id:c# ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:ag# a h:Answer, h:AskAgain ; h:about id:t# ; h:category id:c# ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "workbook" ; h:click id:k# .
id:ex# a h:Answer, h:Export ; h:year 2025 ; h:exportNumber 7# ; h:workbookHash "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" ; h:packetHash "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" ; h:workbookName "Rental 2025 workbook.xlsx" ; h:packetName "Rental 2025 ALL papers.zip" ; h:onlySums "no" ; h:figure id:fg#, id:fp# ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:ey# a h:Answer, h:Export ; h:year 2024 ; h:exportNumber 7# ; h:workbookHash "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" ; h:packetHash "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" ; h:workbookName "w.xlsx" ; h:packetName "p.zip" ; h:onlySums "yes" ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
id:fg# a h:Figure ; h:category id:c# ; h:count 14 ; h:amount 1210.0 .
id:fp# a h:Figure ; h:place "personal" ; h:count 2 ; h:amount -300.5 .
id:mv# a h:Answer, h:Filing ; h:about id:t2# ; h:use "transfer" ; h:to id:a# ; h:payee "A. Plumber" ; h:offered "usual" ; h:number 5 ; prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ; h:by "owner" ; h:click id:k# .
"#;

/// (node, shape, statements removed, statements added)
type Case = (&'static str, &'static str, &'static str, &'static str);

/// One break for every shape of the specification, each reported on one node by one shape.
const BREAKS: [Case; 28] = [
    ("li", "AcceptedList", "id:li# h:under id:ok# .", ""),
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

/// The other shapes: each is named on its node, whatever else the same break says.
const MORE: [Case; 58] = [
    // The list's reading is made of another node than the one his word is about.
    ("li", "AcceptedListAbout", "id:li# prov:used id:d# .", "id:li# prov:used id:a# ."),
    ("ok", "AcceptanceAbout", r#"id:ok# h:about id:d# ."#, r#"id:ok# h:about id:a# ."#),
    ("ok", "AcceptanceRows", r#"id:ok# h:rows 1 ."#, r#""#),
    ("ok", "AcceptanceOut", r#"id:ok# h:out 12.5 ."#, r#"id:ok# h:out -12.5 ."#),
    ("ok", "AcceptanceInto", r#"id:ok# h:into 0.0 ."#, r#""#),
    ("na", "NotAccountAbout", r#"id:na# h:about id:d# ."#, r#"id:na# h:about id:a# ."#),
    ("na", "NotAccountTo", r#"id:na# h:to id:a# ."#, r#"id:na# h:to id:d# ."#),
    ("l", "LineThrough", r#""#, r#"id:l# h:through " " ."#),
    ("v", "ValueFee", r#""#, r#"id:v# h:fee 1.005 ."#),
    ("v", "ValueFirst", r#""#, r#"id:v# h:firstBalance 1.005 ."#),
    ("v", "ValueName", r#""#, r#"id:v# h:accountName " " ."#),
    ("d", "DocumentAdded", r#"id:d# h:addedAt "2026-01-05T10:00:00Z"^^xsd:dateTime ."#, r#""#),
    ("d", "DocumentSize", r#"id:d# h:byteCount 10 ."#, r#"id:d# h:byteCount "ten" ."#),
    ("d", "DocumentType", r#"id:d# h:mediaType "application/pdf" ."#, r#"id:d# h:mediaType 5 ."#),
    ("d", "DocumentPages", r#""#, r#"id:d# h:pageCount 2 ."#),
    ("c", "CategoryLabel", r#"id:c# h:label "Fuel" ."#, r#""#),
    ("r", "ReadingTime", r#"id:r# prov:endedAtTime "2026-01-05T10:00:00Z"^^xsd:dateTime ."#, r#""#),
    ("r", "ReadingNumber", r#"id:r# h:number 1 ."#, r#"id:r# h:number "one" ."#),
    ("r", "ReadingVersion", r#"id:r# h:readerVersion 1 ."#, r#""#),
    ("r", "ReadingMethod", r#"id:r# h:method "text" ."#, r#"id:r# h:method "ocr" ."#),
    ("r", "ReadingUnder", r#""#, r#"id:r# h:under id:a# ."#),
    ("s", "StatementFrom", r#"id:s# h:from "2025-05-21"^^xsd:date ."#, r#""#),
    ("s", "StatementTo", r#"id:s# h:to "2025-06-20"^^xsd:date ."#, r#"id:s# h:to "soon" ."#),
    ("s", "StatementReading", r#"id:s# prov:wasGeneratedBy id:r# ."#, r#"id:s# prov:wasGeneratedBy id:no# ."#),
    ("l", "LineReading", r#"id:l# prov:wasGeneratedBy id:r# ."#, r#"id:l# prov:wasGeneratedBy id:no# ."#),
    ("l", "LineKind", r#"id:l# h:printedKind "purchase" ."#, r#"id:l# h:printedKind "gift" ."#),
    ("l", "LineRule", r#"id:l# h:pairedBy "new" ."#, r#"id:l# h:pairedBy "guess" ."#),
    ("l", "LineRegion", r#"id:l# h:region "1 1 2 3 4" ."#, r#"id:l# h:region "here" ."#),
    ("l", "LinePairedWith", r#"id:l# h:pairedWith id:t# ."#, r#"id:l# h:pairedWith id:a# ."#),
    ("l", "LinePartedFrom", r#""#, r#"id:l# h:partedFrom id:a# ."#),
    ("v", "ValueOf", r#"id:v# h:of id:l# ."#, r#""#),
    ("v", "ValueText", r#"id:v# h:text "12.50" ."#, r#""#),
    ("v", "ValuePrevious", r#""#, r#"id:v# h:previousBalance 1.005 ."#),
    ("v", "ValueNew", r#""#, r#"id:v# h:newBalance 1.005 ."#),
    ("v", "ValuePrinted", r#""#, r#"id:v# h:printedTotal 1.005 ."#),
    ("v", "ValueReport", r#""#, r#"id:v# h:reportTotal 1.005 ."#),
    ("v", "ValueMade", r#""#, r#"id:v# h:made "soon" ."#),
    ("v", "ValuePosted", r#""#, r#"id:v# h:posted "soon" ."#),
    ("v", "ValueOpening", r#""#, r#"id:v# h:opening "soon" ."#),
    ("v", "ValueClosing", r#""#, r#"id:v# h:closing "soon" ."#),
    ("t", "TxAccount", r#"id:t# h:account id:a# ."#, r#""#),
    ("t", "TxAmount", r#"id:t# h:amount 12.5 ."#, r#"id:t# h:amount 12.505 ."#),
    ("t", "TxFiling", r#"id:t# h:filing id:f# ."#, r#"id:t# h:filing id:o# ."#),
    ("t", "TxHeld", r#""#, r#"id:t# h:held "maybe" ."#),
    ("o", "AnswerNumber", r#"id:o# h:number 3 ."#, r#""#),
    ("o", "AnswerBy", r#"id:o# h:by "owner" ."#, r#""#),
    ("o", "AnswerClick", r#"id:o# h:click id:k# ."#, r#""#),
    ("f", "FilingAbout", r#"id:f# h:about id:t# ."#, r#"id:f# h:about id:a# ."#),
    ("f", "FilingUse", r#"id:f# h:use "split" ."#, r#""#),
    ("q", "PartFiling", r#"id:q# h:partOf id:f# ."#, r#"id:q# h:partOf id:a# ."#),
    ("q", "PartUse", r#"id:q# h:use "personal" ."#, r#"id:q# h:use "gift" ."#),
    ("o", "OverrideAbout", r#"id:o# h:about id:t# ."#, r#"id:o# h:about id:a# ."#),
    ("o", "OverrideAmount", r#"id:o# h:amount 13.0 ."#, r#"id:o# h:amount 13.005 ."#),
    ("o", "OverrideDate", r#""#, r#"id:o# h:date "soon" ."#),
    ("pa", "PairingAbout", r#"id:pa# h:about id:l# ."#, r#"id:pa# h:about id:t# ."#),
    ("ac", "AccountChoiceAbout", r#"id:ac# h:about id:d# ."#, r#"id:ac# h:about id:a# ."#),
    ("rp", "ReplacementTo", r#"id:rp# h:to id:d# ."#, r#"id:rp# h:to id:t# ."#),
    ("un", "UndoAbout", r#""#, r#"id:un# h:about id:d# ."#),
];

/// The smallest wrong change each shape of his answers about accounts, shops, payments and
/// missing papers must stop.
const SAID: [Case; 99] = [
    ("d", "DocumentNumber", r#"id:d# h:paperNumber 5# ."#, r#"id:d# h:paperNumber 0 ."#),
    ("d", "DocumentNumber", r#"id:d# h:paperNumber 5# ."#, r#"id:d# h:paperNumber "five" ."#),
    ("d", "DocumentNumber", "", r#"id:d# h:paperNumber 9 ."#),
    ("ex", "ExportAbout", "", r#"id:ex# h:about id:t# ."#),
    ("ex", "ExportYear", r#"id:ex# h:year 2025 ."#, r#"id:ex# h:year 1989 ."#),
    ("ex", "ExportYear", r#"id:ex# h:year 2025 ."#, r#"id:ex# h:year 3000 ."#),
    ("ex", "ExportYear", r#"id:ex# h:year 2025 ."#, r#"id:ex# h:year "2025" ."#),
    ("ex", "ExportYear", r#"id:ex# h:year 2025 ."#, ""),
    ("ex", "ExportNumber", r#"id:ex# h:exportNumber 7# ."#, r#"id:ex# h:exportNumber 0 ."#),
    ("ex", "ExportNumber", r#"id:ex# h:exportNumber 7# ."#, r#"id:ex# h:exportNumber 4294967296 ."#),
    ("ex", "ExportNumber", r#"id:ex# h:exportNumber 7# ."#, r#"id:ex# h:exportNumber "7" ."#),
    ("ex", "ExportWorkbookHash", r#"id:ex# h:workbookHash "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" ."#, r#"id:ex# h:workbookHash "AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA" ."#),
    ("ex", "ExportWorkbookHash", r#"id:ex# h:workbookHash "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" ."#, r#"id:ex# h:workbookHash "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" ."#),
    ("ex", "ExportWorkbookHash", r#"id:ex# h:workbookHash "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" ."#, ""),
    ("ex", "ExportPacketHash", r#"id:ex# h:packetHash "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" ."#, r#"id:ex# h:packetHash "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" ."#),
    ("ex", "ExportPacketHash", r#"id:ex# h:packetHash "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" ."#, r#"id:ex# h:packetHash "gggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggggg" ."#),
    ("ex", "ExportWorkbookName", r#"id:ex# h:workbookName "Rental 2025 workbook.xlsx" ."#, r#"id:ex# h:workbookName "a/b.xlsx" ."#),
    ("ex", "ExportWorkbookName", r#"id:ex# h:workbookName "Rental 2025 workbook.xlsx" ."#, r#"id:ex# h:workbookName "report.zip" ."#),
    ("ex", "ExportWorkbookName", r#"id:ex# h:workbookName "Rental 2025 workbook.xlsx" ."#, r#"id:ex# h:workbookName "tab\there.xlsx" ."#),
    ("ex", "ExportWorkbookName", r#"id:ex# h:workbookName "Rental 2025 workbook.xlsx" ."#, r#"id:ex# h:workbookName ".xlsx" ."#),
    ("ex", "ExportPacketName", r#"id:ex# h:packetName "Rental 2025 ALL papers.zip" ."#, r#"id:ex# h:packetName "papers.xlsx" ."#),
    ("ex", "ExportPacketName", r#"id:ex# h:packetName "Rental 2025 ALL papers.zip" ."#, r#"id:ex# h:packetName "what?.zip" ."#),
    ("ex", "ExportOnlySums", r#"id:ex# h:onlySums "no" ."#, r#"id:ex# h:onlySums "maybe" ."#),
    ("ex", "ExportFigure", r#"id:ex# h:figure id:fp# ."#, r#"id:ex# h:figure id:c# ."#),
    ("ex", "ByAPerson", r#"id:ex# h:by "owner" ."#, r#"id:ex# h:by "history" ."#),
    ("fg", "FigureCategory", r#"id:fg# h:category id:c# ."#, r#"id:fg# h:category id:a# ."#),
    ("fp", "FigurePlace", r#"id:fp# h:place "personal" ."#, r#"id:fp# h:place "business" ."#),
    ("fg", "FigureCount", r#"id:fg# h:count 14 ."#, r#"id:fg# h:count -1 ."#),
    ("fg", "FigureCount", r#"id:fg# h:count 14 ."#, r#"id:fg# h:count 4294967296 ."#),
    ("fg", "FigureCount", r#"id:fg# h:count 14 ."#, r#"id:fg# h:count "many" ."#),
    ("fg", "FigureCount", r#"id:fg# h:count 14 ."#, ""),
    ("fg", "FigureAmount", r#"id:fg# h:amount 1210.0 ."#, r#"id:fg# h:amount 1210.005 ."#),
    ("fg", "FigureAmount", r#"id:fg# h:amount 1210.0 ."#, r#"id:fg# h:amount 99999999999.0 ."#),
    ("fg", "FigureAmount", r#"id:fg# h:amount 1210.0 ."#, r#"id:fg# h:amount "1210" ."#),
    ("fg", "FigureAmount", r#"id:fg# h:amount 1210.0 ."#, ""),
    ("fg", "FigureOf", r#"id:fg# h:category id:c# ."#, ""),
    ("fp", "FigureOf", "", r#"id:fp# h:category id:c# ."#),
    ("pb", "PastBookAbout", r#"id:pb# h:about id:d# ."#, r#"id:pb# h:about id:a# ."#),
    ("pb", "PastBookYear", r#"id:pb# h:year 2021 ."#, r#"id:pb# h:year 1989 ."#),
    ("pb", "PastBookYear", r#"id:pb# h:year 2021 ."#, r#"id:pb# h:year "2021" ."#),
    ("pb", "ByAPerson", r#"id:pb# h:by "owner" ."#, r#"id:pb# h:by "history" ."#),
    ("hd", "HeadingText", r#"id:hd# h:text "pottery" ."#, r#"id:hd# h:text " " ."#),
    ("hd", "HeadingCategory", r#"id:hd# h:category id:c# ."#, r#"id:hd# h:category id:a# ."#),
    ("hd", "HeadingAbout", r#""#, r#"id:hd# h:about id:t# ."#),
    ("hd", "ByAPerson", r#"id:hd# h:by "owner" ."#, r#"id:hd# h:by "history" ."#),
    ("ag", "AskAgainAbout", r#"id:ag# h:about id:t# ."#, r#"id:ag# h:about id:a# ."#),
    ("ag", "AskAgainCategory", r#"id:ag# h:category id:c# ."#, r#"id:ag# h:category id:a# ."#),
    ("ag", "AskAgainBy", r#"id:ag# h:by "workbook" ."#, r#"id:ag# h:by "history" ."#),
    ("a2", "AccountLabel", r#"id:a2# h:label "Loan" ."#, r#"id:a2# h:label " " ."#),
    ("en", "PartyLabel", r#"id:en# h:label "The business" ."#, r#""#),
    ("en", "PartyRole", r#"id:en# h:role "business" ."#, r#"id:en# h:role "boss" ."#),
    ("ret", "OwnTaxReturnAbout", r#"id:ret# h:about id:en# ."#, r#"id:ret# h:about id:ot# ."#),
    ("ret", "OwnTaxReturnSays", r#"id:ret# h:says "no" ."#, r#"id:ret# h:says "maybe" ."#),
    ("own", "OwnershipAbout", r#"id:own# h:about id:a# ."#, r#"id:own# h:about id:c# ."#),
    ("own", "OwnershipEntity", r#"id:own# h:entity id:en# ."#, r#"id:own# h:entity id:a# ."#),
    ("own", "OwnershipUsedFor", r#"id:own# h:usedFor "both" ."#, r#"id:own# h:usedFor "fun" ."#),
    ("own", "OwnershipForm", r#"id:own# h:usedFor "both" ."#, r#""#),
    ("oth", "OwnershipForm", r#""#, r#"id:oth# h:usedFor "personal" ."#),
    ("own", "OwnershipCard", r#"id:own# h:card "8820" ."#, r#"id:own# h:card " " ."#),
    ("own", "OwnershipSince", r#"id:own# h:since "2025-01-01"^^xsd:date ."#, r#"id:own# h:since "soon" ."#),
    ("pf", "PaidFromAbout", r#"id:pf# h:about id:a# ."#, r#"id:pf# h:about id:c# ."#),
    ("pf", "PaidFromThrough", r#"id:pf# h:through "card 5678" ."#, r#"id:pf# h:through " " ."#),
    ("pf", "PaidFromBy", r#"id:pf# h:paidBy id:a2# ."#, r#"id:pf# h:paidBy id:c# ."#),
    ("pn", "PaidFromNotFrom", r#"id:pn# h:notFrom id:a2# ."#, r#"id:pn# h:notFrom id:c# ."#),
    ("pf", "PaidFromNamed", r#"id:pf# h:paidBy id:a2# ."#, r#""#),
    ("pf", "PaidFromApart", r#""#, r#"id:pf# h:notFrom id:a2# ."#),
    ("al", "AlwaysAbout", r#"id:al# h:about id:t# ."#, r#"id:al# h:about id:a# ."#),
    ("al", "AlwaysUse", r#"id:al# h:use "business" ."#, r#"id:al# h:use "split" ."#),
    ("al", "AlwaysSince", r#"id:al# h:since "2025-01-01"^^xsd:date ."#, r#""#),
    ("al", "AlwaysUpTo", r#"id:al# h:upTo 25.0 ."#, r#"id:al# h:upTo 0.0 ."#),
    ("al", "AlwaysForm", r#"id:al# h:category id:c# ."#, r#""#),
    ("at", "AlwaysForm", r#"id:at# h:to id:a2# ."#, r#""#),
    ("at", "AlwaysForm", r#""#, r#"id:at# h:upTo 5.0 ."#),
    ("jn", "JoinAbout", r#"id:jn# h:about id:t# ."#, r#"id:jn# h:about id:a# ."#),
    ("jn", "JoinWith", r#"id:jn# h:with id:t2# ."#, r#"id:jn# h:with id:a# ."#),
    ("nj", "JoinWith", r#"id:nj# h:with id:t2# ."#, r#""#),
    ("jn", "PairTwo", r#"id:jn# h:with id:t2# ."#, r#"id:jn# h:with id:t# ."#),
    ("nj", "PairTwo", r#"id:nj# h:with id:t2# ."#, r#"id:nj# h:with id:t# ."#),
    ("sm", "PairAbout", r#"id:sm# h:about id:t# ."#, r#"id:sm# h:about id:a# ."#),
    ("ns", "PairWith", r#"id:ns# h:with id:t2# ."#, r#"id:ns# h:with id:a# ."#),
    ("sm", "PairTwo", r#"id:sm# h:with id:t2# ."#, r#"id:sm# h:with id:t# ."#),
    ("ns", "PairTwo", r#"id:ns# h:with id:t2# ."#, r#"id:ns# h:with id:t# ."#),
    ("nst", "NoStatementAbout", r#"id:nst# h:about id:a# ."#, r#"id:nst# h:about id:c# ."#),
    ("nst", "NoStatementFrom", r#"id:nst# h:from "2025-02-01"^^xsd:date ."#, r#""#),
    ("nst", "NoStatementTo", r#"id:nst# h:to "2025-02-28"^^xsd:date ."#, r#"id:nst# h:to "soon" ."#),
    ("nst", "NoStatementOrder", r#"id:nst# h:to "2025-02-28"^^xsd:date ."#, r#"id:nst# h:to "2025-01-31"^^xsd:date ."#),
    ("le", "FilesFromHistorySide", r#"id:le# h:side "personal" ."#, r#"id:le# h:side "both" ."#),
    ("le", "FilesFromHistorySince", r#"id:le# h:since "2025-01-01"^^xsd:date ."#, r#""#),
    ("le", "FilesFromHistoryBy", r#"id:le# h:by "history" ."#, r#"id:le# h:by "owner" ."#),
    ("le", "FilesFromHistoryAbout", r#""#, r#"id:le# h:about id:a# ."#),
    ("lm", "CertaintyAtLeast", r#"id:lm# h:atLeast 95 ."#, r#"id:lm# h:atLeast 80 ."#),
    ("lm", "CertaintyAbout", r#""#, r#"id:lm# h:about id:a# ."#),
    ("mv", "FilingPayee", r#"id:mv# h:payee "A. Plumber" ."#, r#"id:mv# h:payee " " ."#),
    ("mv", "FilingOffered", r#"id:mv# h:offered "usual" ."#, r#"id:mv# h:offered "likely" ."#),
    ("mv", "FilingTo", r#"id:mv# h:to id:a# ."#, r#"id:mv# h:to id:c# ."#),
    ("mv", "FilingTo", r#"id:mv# h:use "transfer" ."#, r#"id:mv# h:use "personal" ."#),
    ("q", "FilingTo", r#""#, r#"id:q# h:to id:a# ."#),
    ("o", "ByAPerson", r#"id:o# h:by "owner" ."#, r#"id:o# h:by "history" ."#),
    ("un", "UndoBy", r#"id:un# h:by "owner" ."#, r#"id:un# h:by "history" ."#),
];

/// Changes to those answers that stay within the rules.
const SAID_PASSES: [(&str, &str); 26] = [
    (r#"id:ex# h:onlySums "no" ."#, r#"id:ex# h:onlySums "yes" ."#),
    (r#"id:ex# h:year 2025 ."#, r#"id:ex# h:year 2999 ."#),
    (r#"id:ex# h:year 2025 ."#, r#"id:ex# h:year 1990 ."#),
    (r#"id:ey# h:year 2024 ."#, r#"id:ey# h:year 2023 ."#),
    (r#"id:ex# h:exportNumber 7# ."#, r#"id:ex# h:exportNumber 4294967295 ."#),
    (r#"id:fg# h:count 14 ."#, r#"id:fg# h:count 0 ."#),
    (r#"id:fg# h:count 14 ."#, r#"id:fg# h:count 4294967295 ."#),
    (r#"id:fg# h:amount 1210.0 ."#, r#"id:fg# h:amount -9999999999.99 ."#),
    (r#"id:fp# h:place "personal" ."#, r#"id:fp# h:place "not-filed" ."#),
    (r#"id:d# h:paperNumber 5# ."#, r#"id:d# h:paperNumber 99 ."#),
    (r#"id:d# h:paperNumber 5# ."#, ""),
    (r#"id:ex# h:workbookName "Rental 2025 workbook.xlsx" ."#, r#"id:ex# h:workbookName "Smith & Sons, Feb 20 2026 (2).xlsx" ."#),
    // Not a workbook of his; no cost of the business; he asked again himself; he said personal.
    (r#"id:pb# h:year 2021 ."#, r#""#),
    (r#"id:hd# h:category id:c# ."#, r#""#),
    (r#"id:ag# h:by "workbook" ."#, r#"id:ag# h:by "owner" ."#),
    (r#"id:ag# h:category id:c# ."#, r#""#),
    (r#"id:own# h:usedFor "both" . id:own# h:card "8820" ."#, r#"id:own# h:usedFor "business" ."#),
    (r#""#, r#"id:oth# h:card "1002" ."#),
    (r#"id:pf# h:paidBy id:a2# ."#, r#"id:pf# h:notFrom id:a2# ."#),
    (r#"id:at# h:use "transfer" . id:at# h:to id:a2# ."#, r#"id:at# h:use "review" ."#),
    (r#"id:al# h:use "business" . id:al# h:category id:c# ."#, r#"id:al# h:use "set-aside" ."#),
    (r#"id:nst# h:to "2025-02-28"^^xsd:date ."#, r#""#),
    (r#"id:lm# h:atLeast 95 ."#, r#"id:lm# h:atLeast 100 ."#),
    (r#"id:ret# h:says "no" ."#, r#"id:ret# h:says "yes" ."#),
    (r#"id:mv# h:offered "usual" ."#, r#"id:mv# h:offered "once" ."#),
    (r#"id:al# h:upTo 25.0 ."#, r#"id:al# h:upTo 0.01 ."#),
];

#[test]
fn his_answers_have_a_breaking_and_a_passing_case() {
    let store = stored(1);
    assert_eq!(probe::whole(&store), Ok(vec![]), "the world passes");
    for (node, shape, remove, add) in SAID {
        let change = Change { remove: turtle(remove, 0), add: turtle(add, 0) };
        let found = probe::touched(&store, &change).expect("validates");
        assert!(found.contains(&verdict(node, 0, shape)), "{shape}: {found:?}");
    }
    for (remove, add) in SAID_PASSES {
        let change = Change { remove: turtle(remove, 0), add: turtle(add, 0) };
        assert_eq!(probe::touched(&store, &change), Ok(vec![]), "{remove} {add}");
    }
}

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

/// The shapes a verdict can name: each property shape of a targeted shape, and each targeted
/// shape with a rule of its own.
fn reportable() -> BTreeSet<String> {
    let shapes = parse(RdfFormat::Turtle, SHAPES);
    let targeted: BTreeSet<String> =
        shapes.iter().filter(|q| q.predicate.as_str() == format!("{SH}targetClass")).map(|q| name(&q.subject)).collect();
    let mut out = BTreeSet::new();
    for q in shapes.iter().filter(|q| targeted.contains(&name(&q.subject))) {
        let local = |iri: &str| iri.trim_matches(['<', '>']).rsplit('#').next().unwrap_or(iri).to_owned();
        match q.predicate.as_str().trim_start_matches(SH) {
            "property" => out.insert(local(&q.object.to_string())),
            "or" | "sparql" => out.insert(local(&name(&q.subject))),
            _ => false,
        };
    }
    out
}

/// Every shape is broken at least once, so that none can stop working unnoticed.
#[test]
fn every_shape_has_a_breaking_case() {
    let broken: BTreeSet<String> = BREAKS.iter().chain(&MORE).chain(&SAID).map(|c| c.1.to_owned()).collect();
    let never: Vec<String> = reportable().difference(&broken).cloned().collect();
    assert_eq!(never, Vec::<String>::new());
    let store = stored(1);
    for (node, shape, remove, add) in MORE {
        let change = Change { remove: turtle(remove, 0), add: turtle(add, 0) };
        let found = probe::touched(&store, &change).expect("validates");
        assert!(found.contains(&verdict(node, 0, shape)), "{shape}: {found:?}");
    }
    // The newest words of two closed lists pass.
    for (remove, add) in [
        (r#"id:l# h:pairedBy "new" ."#, r#"id:l# h:pairedBy "parted" . id:l# h:partedFrom id:t# ."#),
        ("", r#"id:t# h:held "not-answered" ."#),
    ] {
        let change = Change { remove: turtle(remove, 0), add: turtle(add, 0) };
        assert_eq!(probe::touched(&store, &change), Ok(vec![]), "{add}");
    }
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
