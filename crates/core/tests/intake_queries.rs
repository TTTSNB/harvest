//! What intake asks of the records: its queue, the charges that wait for an answer, and leaving a
//! file out. Every value is invented.
mod common;
use common::*;
use harvest_core::model::{ids::*, lit::Time, *};

fn two() -> Vec<Ln> {
    vec![on(1_250, (2025, 6, 2)), on(700, (2025, 6, 3))]
}

#[test]
fn the_queue_says_of_each_file_what_the_list_says() {
    let mut w = World::new();
    let june = card("1111", Some((2025, 5, 21)), (2025, 6, 20), &two());
    w.add(1, &june);
    let built = store_change(&w.model, &file(2, "b.txt"), &mut Context { now: Time(5), mint: &mut w.mint }).unwrap().unwrap();
    w.commit(built);
    let built = refused_change(&w.model, &file(3, "c.pdf"), Refused::WhichAccount, &mut Context { now: Time(5), mint: &mut w.mint }).unwrap().unwrap();
    w.commit(built);
    let rows = w.model.documents();
    let queue = w.model.queue();
    assert_eq!(queue.len(), 3);
    // A part of the list is the same rows, in the order asked.
    let ids = [queue[2].id.clone(), queue[0].id.clone()];
    assert!(w.model.rows_of(&ids) == [rows[2].clone(), rows[0].clone()]);
    for (q, r) in queue.iter().zip(&rows) {
        assert!(q.id == r.id && q.name == r.name && q.added == r.added && q.media_type == r.media_type && q.state == r.state && q.read_by == r.read_by);
    }
}

#[test]
fn a_charge_held_for_an_answer_is_found_in_any_year_and_its_account_by_its_ending() {
    let mut w = World::new();
    let statement = card("1111", Some((2025, 5, 21)), (2025, 6, 20), &two());
    w.add(1, &statement);
    let account = w.rows(2025)[0].account.clone();
    assert_eq!(w.model.account_ending(&account).as_deref(), Some("1111"));
    assert_eq!(w.model.account_ending(&AccountId::parse(&format!("{}a/{}", harvest_core::model::vocab::ID, "0".repeat(32))).unwrap()), None);
    w.add_as(2, &report("1111", 2025, &two()), Account::Existing(account), &[]);
    assert!(w.model.not_answered().is_empty());
    // The statement is moved: its charges may be the report's.
    w.add_as(1, &statement, Account::New, &[]);
    let held = w.model.not_answered();
    assert!(!held.is_empty());
    for t in &held {
        assert!(!w.model.may_be_one_with(t).unwrap().is_empty());
    }
}

#[test]
fn the_records_say_which_store_they_are() {
    use harvest_core::{slot::StoreId, vault::{SecretStore, StoreError, Vault}, journal::DataKey};
    #[derive(Default)]
    struct Memory(std::cell::RefCell<Option<(String, [u8; 32])>>);
    impl SecretStore for Memory {
        fn load(&self, id: &StoreId) -> Result<Option<DataKey>, StoreError> {
            Ok(self.0.borrow().as_ref().filter(|k| k.0 == id.hex()).map(|k| DataKey::from_bytes(k.1)))
        }
        fn save(&self, id: &StoreId, key: &DataKey) -> Result<(), StoreError> {
            *self.0.borrow_mut() = Some((id.hex(), *key.expose()));
            Ok(())
        }
    }
    let dir = tempfile::tempdir().unwrap();
    let vault = Vault::acquire(dir.path()).unwrap();
    let store = Memory::default();
    let pending = vault.begin().unwrap();
    let opened = vault.finish(&pending, &pending.words().join(" "), false, &store).unwrap();
    let id = opened.records.store_id().expect("an id");
    assert_eq!(id.sheet(), pending.sheet());
    assert_eq!(World::new().model.records().store_id(), None, "records without a key row");
}

#[test]
fn a_file_left_out_stays_out_until_that_is_undone() {
    let mut w = World::new();
    let id = DocumentId::of(&[3; 32]);
    let unknown = leave_out_change(&w.model, &id, &mut Context { now: Time(5), mint: &mut w.mint });
    assert!(matches!(unknown, Err(BuildError::Unknown)));
    let built = refused_change(&w.model, &file(3, "c.pdf"), Refused::WhichAccount, &mut Context { now: Time(5), mint: &mut w.mint }).unwrap().unwrap();
    w.commit(built);
    let asked = w.model.document(&id).unwrap();
    let built = leave_out_change(&w.model, &id, &mut Context { now: Time(6), mint: &mut w.mint }).unwrap();
    let click = built.click().cloned();
    w.commit(built);
    assert!(matches!(w.model.document(&id).unwrap(), State::Out(_)));
    w.settle();
    let built = w.try_undo(Undo::Click(click.as_ref().expect("a click"))).unwrap();
    w.commit(built);
    assert_eq!(w.model.document(&id).unwrap(), asked);
    w.add(1, &card("1111", Some((2025, 5, 21)), (2025, 6, 20), &two()));
    let in_force = leave_out_change(&w.model, &DocumentId::of(&[1; 32]), &mut Context { now: Time(7), mint: &mut w.mint });
    assert!(matches!(in_force, Err(BuildError::AlreadyIn)));
}

fn said(cents: i64, day: Day, rows: &[&str]) -> Ln {
    Ln { description: rows.iter().map(|r| (*r).to_owned()).collect(), ..on(cents, day) }
}
fn june(input: &[Ln]) -> harvest_core::read::Reading {
    card("1111", Some((2025, 5, 21)), (2025, 6, 20), input)
}
fn july() -> harvest_core::read::Reading {
    card("1111", Some((2025, 6, 21)), (2025, 7, 20), &[on(300, (2025, 7, 2))])
}
/// Layout, ending, first and last day.
fn shown(w: &World, account: &AccountId) -> Option<(String, Option<String>, Day, Day)> {
    let p = w.model.account_papers(account)?;
    Some((p.kind, p.ending, (p.from.year, p.from.month, p.from.day), (p.to.year, p.to.month, p.to.day)))
}
fn is(kind: &str, from: Day, to: Day) -> Option<(String, Option<String>, Day, Day)> {
    Some((kind.to_owned(), Some("1111".to_owned()), from, to))
}

#[test]
fn an_account_says_the_first_and_last_day_of_the_papers_in_force_and_the_newest_ones_layout() {
    let mut w = World::new();
    w.add(2, &july());
    let account = w.rows(2025)[0].account.clone();
    assert_eq!(shown(&w, &account), is(CARD, (2025, 6, 21), (2025, 7, 20)));
    // An older statement, filed later, moves the first day only.
    w.add_as(1, &june(&two()), Account::Existing(account.clone()), &[]);
    assert_eq!(shown(&w, &account), is(CARD, (2025, 5, 21), (2025, 7, 20)));
    let year = [on(1_250, (2025, 6, 2)), on(700, (2025, 6, 3)), on(300, (2025, 7, 2))];
    w.add_as(3, &report("1111", 2025, &year), Account::Existing(account.clone()), &[]);
    assert_eq!(shown(&w, &account), is(REPORT, (2025, 1, 1), (2025, 12, 31)));
    // A paper taken out says nothing any more.
    w.remove(3);
    assert_eq!(shown(&w, &account), is(CARD, (2025, 5, 21), (2025, 7, 20)));
    w.remove(2);
    assert_eq!(shown(&w, &account), is(CARD, (2025, 5, 21), (2025, 6, 20)));
    w.remove(1);
    assert_eq!(shown(&w, &account), None, "no paper is in force");
    let nobody = AccountId::parse(&format!("{}a/{}", harvest_core::model::vocab::ID, "0".repeat(32))).unwrap();
    assert_eq!(shown(&w, &nobody), None);
    w.settle();
}

#[test]
fn an_account_whose_papers_print_no_number_has_no_ending() {
    let mut w = World::new();
    w.add(1, &report_unnumbered(2025, &two()));
    let account = w.rows(2025)[0].account.clone();
    let expected = Some((REPORT.to_owned(), None, (2025, 1, 1), (2025, 12, 31)));
    assert_eq!(shown(&w, &account), expected);
}

/// A card that was replaced goes on under another number: he knows the one in his hand.
#[test]
fn an_account_with_a_new_card_shows_the_number_of_its_newest_paper() {
    for first in [1, 2] {
        let mut w = World::new();
        let new = card("2222", Some((2025, 6, 21)), (2025, 7, 20), &[on(300, (2025, 7, 2))]);
        let papers = [june(&two()), new];
        w.add(first, &papers[usize::from(first) - 1]);
        let account = w.rows(2025)[0].account.clone();
        let second = 3 - first;
        w.add_as(second, &papers[usize::from(second) - 1], Account::Existing(account.clone()), &[]);
        assert_eq!(shown(&w, &account).expect("papers").1.as_deref(), Some("2222"), "filed first: {first}");
        assert_eq!(w.model.account_ending(&account).as_deref(), Some("2222"));
        w.remove(2);
        assert_eq!(shown(&w, &account).expect("a paper").1.as_deref(), Some("1111"));
    }
}

#[test]
fn a_charge_says_what_is_printed_row_by_row_from_its_statement_before_a_report() {
    let mut w = World::new();
    let rows = ["ONE", "TWO", "THREE", "FOUR", "FIVE", "SIX", "SEVEN", "EIGHT", "NINE", "TEN", "ELEVEN"];
    w.add(1, &june(&[said(1_250, (2025, 6, 2), &rows), said(700, (2025, 6, 3), &[])]));
    let account = w.rows(2025)[0].account.clone();
    let (long, bare) = (w.id(2025, 1_250), w.id(2025, 700));
    let printed = "ONE TWO THREE FOUR FIVE SIX SEVEN EIGHT NINE TEN ELEVEN";
    assert_eq!(w.model.charge_text(&long).as_deref(), Some(printed), "the eleventh row is not the second");
    assert_eq!(w.model.charge_text(&bare), None, "nothing is printed");
    let report = report("1111", 2025, &[said(1_250, (2025, 6, 2), &["IN THE REPORT"]), said(700, (2025, 6, 3), &["ONLY THE REPORT"])]);
    w.add_as(2, &report, Account::Existing(account), &[]);
    assert_eq!((w.id(2025, 1_250), w.id(2025, 700)), (long.clone(), bare.clone()), "the same charges");
    assert_eq!(w.model.charge_text(&long).as_deref(), Some(printed));
    assert_eq!(w.model.charge_text(&bare).as_deref(), Some("ONLY THE REPORT"));
    w.remove(1);
    assert_eq!(w.model.charge_text(&long).as_deref(), Some("IN THE REPORT"));
    w.remove(2);
    assert_eq!((w.model.charge_text(&long), w.model.charge_text(&bare)), (None, None), "no paper shows them");
    let nothing = TransactionId::parse(&format!("{}t/{}", harvest_core::model::vocab::ID, "0".repeat(32))).unwrap();
    assert_eq!(w.model.charge_text(&nothing), None);
}

#[test]
fn a_corrected_statement_gives_the_charge_its_new_text_until_that_is_undone() {
    let mut w = World::new();
    w.add(1, &june(&[said(1_250, (2025, 6, 2), &["AS FIRST PRINTED"])]));
    let replaced = w.replace(1, 2, &june(&[said(1_250, (2025, 6, 2), &["AS CORRECTED"])]));
    assert_eq!(w.model.charge_text(&w.id(2025, 1_250)).as_deref(), Some("AS CORRECTED"));
    w.undo(&replaced);
    assert_eq!(w.model.charge_text(&w.id(2025, 1_250)).as_deref(), Some("AS FIRST PRINTED"));
}

/// The documents counting 1, 2 and 3 again would each take out.
fn rivals(w: &World) -> [Option<DocumentId>; 3] {
    [1, 2, 3].map(|n| w.model.rival(&doc(n)).expect("reads"))
}
fn corrected(cents: i64) -> harvest_core::read::Reading {
    june(&[on(cents, (2025, 6, 2))])
}

#[test]
fn the_rival_of_a_replaced_paper_is_the_one_that_counts_and_after_undo_the_other_way_round() {
    let mut w = World::new();
    w.add(1, &corrected(1_250));
    assert_eq!(rivals(&w), [None, None, None], "nothing was replaced");
    let replaced = w.replace(1, 2, &corrected(1_300));
    assert_eq!(rivals(&w), [Some(doc(2)), None, None]);
    let undone = w.undo(&replaced);
    assert_eq!(rivals(&w), [None, Some(doc(1)), None]);
    w.undo(&undone);
    assert_eq!(rivals(&w), [Some(doc(2)), None, None]);
    w.settle();
}

#[test]
fn a_rival_is_followed_through_every_replacement_and_a_removed_paper_has_none() {
    let mut w = World::new();
    w.add(1, &corrected(1_250));
    w.replace(1, 2, &corrected(1_300));
    let last = w.replace(2, 3, &corrected(1_400));
    assert_eq!(rivals(&w), [Some(doc(3)), Some(doc(3)), None]);
    w.undo(&last);
    assert_eq!(rivals(&w), [Some(doc(2)), None, Some(doc(2))]);
    // Nothing counts in its place once the copy that did is removed.
    w.remove(2);
    assert_eq!(rivals(&w), [None, None, None]);
}

/// Two sides are one side by their rows, head and time. The number of documents and the day of the
/// backup file are only shown to him: a newer file of the same records, or a count that could not
/// be made, must not count as a change and ask him again.
#[test]
fn a_side_is_the_same_whatever_documents_and_day_it_is_shown_with() {
    use harvest_core::vault::History;
    let side = History { rows: 7, head: [9; 32], last: Some(5), documents: Some(3), made: Some(100) };
    assert_eq!(side, History { documents: None, made: None, ..side });
    assert_eq!(side, History { documents: Some(4), made: Some(200), ..side });
    for other in [History { rows: 8, ..side }, History { head: [8; 32], ..side }, History { last: None, ..side }] {
        assert_ne!(side, other);
    }
}

/// What an error message or a log would show of a source or a fact: its kind, never an amount, a
/// name or a place in the records. The kinds that `sources_kinds_and_quiet_debug` does not meet.
#[test]
fn a_source_of_any_kind_is_printed_as_its_kind_only() {
    let mut w = World::new();
    w.add(1, &june(&[said(4_321, (2025, 6, 2), &["PRAIRIE GAS"]), fee(300)]));
    let (charge, fee) = (w.id(2025, 4_321), w.id(2025, 300));
    let Ok(Source::Page { document, line, text, .. }) = w.model.trace(&charge, Fact::Amount) else { panic!("a place on a page") };
    let cell = Source::Cell { document, line, row: 43, column: 21, text };
    let undated = w.model.trace(&fee, Fact::Date).expect("the closing day");
    w.answer(Decision::Amount(charge.clone(), money(4_300)));
    let his = w.model.trace(&charge, Fact::Amount).expect("his correction");
    assert!(matches!(&his, Source::Owner { instead_of: Some(printed), .. } if matches!(**printed, Source::Page { .. })));
    w.remove(1);
    let gone = w.model.current(&charge, Fact::Amount).expect("the charge is known");
    assert_eq!([format!("{cell:?}"), format!("{undated:?}"), format!("{his:?}"), format!("{gone:?}")], ["Cell", "PeriodEnd", "Owner", "NoSource"]);
    assert_eq!(w.model.trace(&charge, Fact::Amount), Err(QueryError::Unknown), "nothing prints it now");
}

/// Would fail if the papers read once for several accounts told one of them otherwise than a
/// reading of its own, or in another order.
#[test]
fn several_accounts_are_read_as_each_is_alone() {
    let mut w = World::new();
    w.add(1, &june(&two()));
    let first = w.rows(2025)[0].account.clone();
    w.add_as(2, &card("2222", Some((2025, 6, 21)), (2025, 7, 20), &[on(300, (2025, 7, 2))]), Account::New, &[]);
    let second = w.rows(2025).into_iter().map(|r| r.account).find(|a| *a != first).expect("another");
    let none = AccountId::parse(&format!("{}a/{}", harvest_core::model::vocab::ID, "0".repeat(32))).unwrap();
    let asked = [second, none, first];
    let together = w.model.accounts_papers(&asked);
    let alone: Vec<_> = asked.iter().map(|a| w.model.account_papers(a)).collect();
    assert!(together == alone);
    let endings: Vec<_> = together.into_iter().map(|p| p.and_then(|p| p.ending)).collect();
    assert_eq!(endings, [Some("2222".to_owned()), None, Some("1111".to_owned())]);
}
