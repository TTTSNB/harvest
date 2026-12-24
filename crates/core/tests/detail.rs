//! W3-screens A4: where each value of a payment stands in its files, and what he has said of it.
//! Every value is invented.
mod common;
use common::*;
use oxigraph::model::{NamedNode, Quad};
use harvest_core::{
    model::{ids::*, vocab, *},
    read::{read_table, Reading},
    rows::Region,
};

const MAY: Day = (2025, 5, 21);
const JUNE: Day = (2025, 6, 20);

fn june(lines: &[Ln]) -> Reading {
    card("1111", Some(MAY), JUNE, lines)
}

fn spot(region: Region) -> Option<Spot> {
    Some(Spot::Page(region))
}

/// Would fail if a box were another value's, the row's box left out a value, a fee were given a
/// day, or the second file of a payment were not shown.
#[test]
fn each_file_says_where_its_values_stand() {
    let mut w = World::new();
    let statement = june(&[on(1_250, (2025, 6, 2)), fee(300)]);
    w.add(1, &statement);
    let rows = w.rows(2025);
    let found = w.model.on_paper(&rows[0].id).expect("reads");
    let line = &statement.lines()[0];
    let (amount, made) = (line.amount.region, line.made.as_ref().expect("made").region);
    let [ref file] = found[..] else { panic!("one file: {found:?}") };
    assert_eq!((file.document.clone(), file.name.as_str(), file.pages), (doc(1), "file-1.pdf", Some(1)));
    assert_eq!((file.amount.cents(), file.amount_at, file.date, file.date_at), (1_250, spot(amount), Some(date((2025, 6, 2))), spot(made)));
    let Some(Spot::Page(whole)) = file.whole else { panic!("the row") };
    assert!(whole.page == amount.page && whole.left <= made.left && whole.right >= amount.right);
    assert!(whole.top <= amount.top && whole.bottom >= amount.bottom);
    assert_eq!(file.read, Some(NOW));

    let found = w.model.on_paper(&rows[1].id).expect("reads");
    assert_eq!((found[0].date, found[0].date_at, found[0].amount.cents()), (None, None, 300));
    assert!(found[0].whole.is_some() && found[0].amount_at.is_some());

    // A yearly report shows the first of the two again, a day later posted.
    let year = report("1111", 2025, &[posted(1_250, (2025, 6, 2))]);
    let chosen = Account::Existing(rows[0].account.clone());
    w.add_as(2, &year, chosen, &[(Which::Line(1), Pair::With(rows[0].id.clone()))]);
    let found = w.model.on_paper(&rows[0].id).expect("reads");
    let mut documents: Vec<DocumentId> = found.iter().map(|f| f.document.clone()).collect();
    documents.sort();
    let mut both = vec![doc(1), doc(2)];
    both.sort();
    assert_eq!(documents, both);
    let second = found.iter().find(|f| f.document == doc(2)).expect("the report");
    let posted = year.lines()[0].posted.as_ref().expect("posted").region;
    assert_eq!((second.date, second.date_at), (Some(date((2025, 6, 2))), spot(posted)));
    assert_eq!(w.model.on_paper(&TransactionId::parse(&format!("{}t/{:032x}", harvest_core::model::vocab::ID, 9)).expect("an id")), Err(QueryError::Unknown));
}

/// Would fail if a cell of a table were told as a box on a page, or its row or column were off.
#[test]
fn a_table_has_cells() {
    let mut w = World::new();
    let text = "Transaction Date,Transaction Description,Amount\n2025-06-02,INVENTED SHOP,- $12.50\n2025-06-03,OTHER SHOP,- $7.00\n";
    let reading = read_table(text.as_bytes()).expect("the invented list reads");
    let listing = Listing { rows: 2, out: money(1_950), into: money(0), ends: [1, 2] };
    let account = Account::ByRule;
    let intake = Intake { file: file(1, "list.csv"), reading: &reading, account, pairs: &[], accepted: Some(listing), click: None };
    let mut cx = Context { now: NOW, mint: &mut w.mint };
    let built = statement_change(&w.model, &intake, &mut cx).expect("builds").expect("new");
    w.commit(built);
    let found = w.model.on_paper(&w.id(2025, 700)).expect("reads");
    let cell = |column| Some(Spot::Cell { row: 3, column });
    assert_eq!((found[0].whole, found[0].amount_at, found[0].date_at), (cell(1), cell(3), cell(1)));
}

fn did(w: &World, t: &TransactionId) -> Vec<(Did, bool)> {
    w.model.history(t).expect("reads").into_iter().map(|p| (p.did, p.gone.is_some())).collect()
}

/// Would fail if an answer were missing, one taken back were left out or not marked, the order
/// were not newest first, or an undo of the undo left the mark.
#[test]
fn the_answers_about_a_charge_are_all_there() {
    let mut w = World::new();
    w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
    let t = w.id(2025, 1_250);
    assert_eq!(did(&w, &t), []);
    let personal = Filing::Whole(Use::Personal);
    let first = w.answer(Decision::File(t.clone(), personal.clone()));
    let back = w.answer(Decision::File(t.clone(), Filing::Review));
    w.answers(&[
        Answer { decision: Decision::Amount(t.clone(), money(1_300)), reason: Some("misread".into()) },
        Answer { decision: Decision::Date(t.clone(), date((2025, 6, 4))), reason: Some("misread".into()) },
    ]);
    let undo = w.undo(&back);
    let found = w.model.history(&t).expect("reads");
    assert_eq!(found.iter().map(|p| p.number).collect::<Vec<_>>(), [4, 4, 3, 2]);
    assert_eq!((found[0].reason.as_deref(), found[0].at), (Some("misread"), Some(NOW)));
    assert_eq!(found[2].gone, Some(Some(NOW)));
    assert_eq!(found[3].answer, first.answers[0]);
    let mine = did(&w, &t);
    assert!(mine[..2].contains(&(Did::Amount(money(1_300)), false)) && mine[..2].contains(&(Did::Date(date((2025, 6, 4))), false)));
    assert_eq!(mine[2..], [(Did::Filed(Filing::Review), true), (Did::Filed(personal.clone()), false)]);
    w.undo(&undo);
    assert_eq!(did(&w, &t)[2], (Did::Filed(Filing::Review), false), "the undo was undone");
}

/// Would fail if "the same money", "not the same" or "paid another way" were left out, or named
/// the payment itself as the other.
#[test]
fn answers_about_two_payments_name_the_other() {
    let mut w = World::new();
    w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
    w.add_as(2, &card("2222", Some(MAY), JUNE, &[on(1_250, (2025, 6, 3))]), Account::New, &[]);
    let account = |t: &TransactionId| w.rows(2025).into_iter().find(|r| r.id == *t).expect("there").account;
    let ids: Vec<TransactionId> = w.rows(2025).into_iter().map(|r| r.id).collect();
    let (a, b) = (ids[0].clone(), ids[1].clone());
    let paid = PaidFrom { about: Err(a.clone()), through: None, to: vec![account(&b)], not_from: vec![] };
    w.answer(Decision::PaidFrom(paid));
    w.answer(Decision::SameMoney(a.clone(), b.clone()));
    w.answer(Decision::NotSame(a.clone(), b.clone()));
    let of_a: Vec<Did> = did(&w, &a).into_iter().map(|d| d.0).collect();
    assert_eq!(of_a, [Did::NotSame(Some(b.clone())), Did::SameMoney(b.clone()), Did::PaidFrom]);
    let of_b: Vec<Did> = did(&w, &b).into_iter().map(|d| d.0).collect();
    assert_eq!(of_b, [Did::NotSame(Some(a.clone())), Did::SameMoney(a)]);
}

/// Would fail if "one charge" or "two charges" of two files were not in the history of each.
#[test]
fn a_pairing_is_in_the_history() {
    for one in [true, false] {
        let mut w = World::new();
        w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
        let chosen = Account::Existing(w.rows(2025)[0].account.clone());
        let kept = w.rows(2025)[0].id.clone();
        let year = report("1111", 2025, &[on(1_300, (2025, 6, 2))]);
        if one {
            w.add_as(2, &year, chosen, &[(Which::Line(1), Pair::With(kept.clone()))]);
            let found = did(&w, &kept);
            let [(Did::SamePayment(ref other), false)] = found[..] else { panic!("one answer: {}", found.len()) };
            let Some(Other::Line { amount, date: day, .. }) = other else { panic!("what the report printed") };
            assert_eq!((amount.cents(), *day), (1_300, date((2025, 6, 2))));
        } else {
            w.add_as(2, &year, chosen, &[(Which::Line(1), Pair::Own), (Which::Held(kept.clone()), Pair::Own)]);
            let found = did(&w, &kept);
            assert_eq!(found, [(Did::NotSame(None), false)]);
        }
    }
}

/// Would fail if a line moved from another charge onto this one did not say what it showed, or the
/// charge it left did not say where it went.
#[test]
fn a_line_put_on_another_charge_is_told_at_both() {
    let mut w = World::new();
    w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
    let chosen = Account::Existing(w.rows(2025)[0].account.clone());
    let kept = w.rows(2025)[0].id.clone();
    let year = report("1111", 2025, &[on(1_300, (2025, 6, 2))]);
    w.add_as(2, &year, chosen, &[(Which::Line(1), Pair::Own), (Which::Held(kept.clone()), Pair::Own)]);
    let moved = w.id(2025, 1_300);
    let line = w.model.lines(&moved).expect("its line")[0].0.clone();
    w.answer(Decision::Pair(line, Pair::With(kept.clone())));
    let found = did(&w, &kept);
    let Did::SamePayment(Some(Other::Line { ref charge, amount, date: day, ref text, .. })) = found[0].0 else { panic!("the line that came") };
    assert_eq!((charge, amount.cents(), day, text.as_deref()), (&moved, 1_300, date((2025, 6, 2)), Some("PRAIRIE GAS")));
    let left = w.model.history(&moved).expect("reads");
    assert_eq!(left[0].did, Did::SamePayment(Some(Other::Charge(kept))));
}

/// Would fail if a line he took out of a charge two files show were told as the same payment, or
/// if what is printed for a developer held a value.
#[test]
fn a_line_taken_out_is_a_payment_of_its_own() {
    let mut w = World::new();
    w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
    let t = w.id(2025, 1_250);
    let chosen = Account::Existing(w.rows(2025)[0].account.clone());
    w.add_as(2, &report("1111", 2025, &[on(1_250, (2025, 6, 2))]), chosen, &[]);
    let line = w.model.lines(&t).expect("its lines").into_iter().find(|l| l.1 == doc(2)).expect("the report's").0;
    w.answer(Decision::Pair(line, Pair::Own));
    assert_eq!(did(&w, &t), [(Did::NotSame(None), false)]);

    w.answer(Decision::File(t.clone(), Filing::Whole(Use::Personal)));
    let said = format!("{:?} {:?}", w.model.on_paper(&t).expect("reads"), w.model.history(&t).expect("reads"));
    assert!(!said.contains("12.50") && !said.contains("1250") && !said.contains("file-1"), "{said}");
    let words = [Did::Amount(money(1)), Did::Date(date((2025, 6, 2))), Did::SamePayment(None), Did::SameMoney(t.clone()), Did::PaidFrom];
    assert_eq!(format!("{words:?}"), "[Amount, Date, SamePayment, SameMoney, PaidFrom]");
}

/// Takes away what the nodes picked say with one predicate, and says how many there were.
fn strip(w: &World, predicate: &str, pick: impl Fn(&str) -> bool) -> usize {
    let store = w.model.records().store();
    let predicate = NamedNode::new(predicate).expect("an iri");
    let found: Vec<Quad> = store
        .quads_for_pattern(None, Some(predicate.as_ref()), None, None)
        .map(|q| q.expect("reads"))
        .filter(|q| pick(q.subject.to_string().trim_matches(['<', '>'])))
        .collect();
    for quad in &found {
        store.remove(quad).expect("removes");
    }
    found.len()
}

/// Would fail if records that lack a time, a number, a date's place or a page count showed no
/// detail at all, or something were made up for the part that is missing.
#[test]
fn a_part_that_is_not_stored_is_left_out_and_no_more() {
    let mut w = World::new();
    w.add(1, &june(&[on(1_250, (2025, 6, 2))]));
    let t = w.id(2025, 1_250);
    let first = w.answer(Decision::File(t.clone(), Filing::Whole(Use::Personal)));
    w.undo(&first);
    w.answer(Decision::Amount(t.clone(), money(1_300)));

    let of = |kind: &str| {
        let under = format!("{}{kind}/", vocab::ID);
        move |subject: &str| subject.starts_with(&under)
    };
    assert!(strip(&w, vocab::PROV_ENDED_AT, of("r")) > 0);
    assert!(strip(&w, vocab::PROV_ENDED_AT, of("x")) > 0);
    assert!(strip(&w, vocab::NUMBER, of("x")) > 0);
    assert!(strip(&w, vocab::PAGE_COUNT, of("d")) > 0);
    assert!(strip(&w, vocab::REGION, |subject| subject.ends_with("/made")) > 0);

    let found = w.model.on_paper(&t).expect("the file");
    assert_eq!((found[0].read, found[0].pages, found[0].date_at), (None, None, None));
    assert_eq!(found[0].date, Some(date((2025, 6, 2))));
    assert!(found[0].amount_at.is_some() && found[0].whole.is_some());
    let history = w.model.history(&t).expect("the history");
    assert_eq!(history.len(), 2);
    assert!(history.iter().all(|p| p.at.is_none()));
    // Taken back, on a day that is not stored.
    let taken: Vec<_> = history.iter().filter(|p| p.gone.is_some()).map(|p| (p.gone, p.holds)).collect();
    assert_eq!(taken, [(Some(None), false)]);
}
