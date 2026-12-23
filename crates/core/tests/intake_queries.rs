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

#[test]
fn an_account_says_what_its_papers_show_and_a_charge_what_is_printed() {
    let mut w = World::new();
    w.add(1, &card("1111", Some((2025, 5, 21)), (2025, 6, 20), &two()));
    let row = w.rows(2025)[0].clone();
    let papers = w.model.account_papers(&row.account).expect("papers");
    assert_eq!(papers.ending.as_deref(), Some("1111"));
    assert!(papers.from <= papers.to && !papers.kind.is_empty());
    assert_eq!(w.model.charge_text(&row.id).as_deref(), Some("PRAIRIE GAS"));
    let nobody = AccountId::parse(&format!("{}a/{}", harvest_core::model::vocab::ID, "0".repeat(32))).unwrap();
    assert!(w.model.account_papers(&nobody).is_none());
}
