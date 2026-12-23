//! Invented records in a temporary folder, the worker's part played on the calling thread.
use super::{Books, Desk, Job, Shared};
use harvest_core::{
    docs::Docs,
    journal::DataKey,
    model::Model,
    slot::StoreId,
    vault::{Opened, SecretStore, Start, StoreError, Vault},
};
use std::{cell::RefCell, path::PathBuf, sync::{atomic::{AtomicI64, Ordering}, Arc, Mutex}};

#[derive(Default)]
struct Memory(RefCell<Option<[u8; 32]>>);
impl SecretStore for Memory {
    fn load(&self, _: &StoreId) -> Result<Option<DataKey>, StoreError> { Ok(self.0.borrow().map(DataKey::from_bytes)) }
    fn save(&self, _: &StoreId, key: &DataKey) -> Result<(), StoreError> {
        *self.0.borrow_mut() = Some(*key.expose());
        Ok(())
    }
}

/// The records, as the worker holds them.
#[derive(Clone)]
pub struct Held(pub Arc<Mutex<Option<Model>>>);
impl Books for Held {
    fn run(&self, job: Job) -> bool {
        let mut model = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        model.as_mut().map(job).is_some()
    }
}

pub struct Home {
    pub dir: tempfile::TempDir,
    pub docs: Arc<Docs>,
    pub held: Held,
    /// The time the intake is told.
    pub now: Arc<AtomicI64>,
    store: Memory,
    vault: Vault,
}

fn model(opened: Opened) -> Model { Model::open(opened.records).expect("a model") }

impl Home {
    pub fn new() -> Home {
        let dir = tempfile::tempdir().expect("a folder");
        let vault = Vault::acquire(&dir.path().join("records")).expect("locks");
        let store = Memory::default();
        let pending = vault.begin().expect("begins");
        let typed = pending.words().join(" ");
        let opened = vault.finish(&pending, &typed, false, &store).expect("sets up");
        let docs = Arc::clone(&opened.docs);
        std::fs::create_dir(dir.path().join("inbox")).expect("makes");
        // 2030, so that every file written by a test is old.
        let now = Arc::new(AtomicI64::new(1_900_000_000));
        Home { docs, held: Held(Arc::new(Mutex::new(Some(model(opened))))), now, store, vault, dir }
    }
    pub fn inbox(&self) -> PathBuf { self.dir.path().join("inbox") }
    /// What the intake threads share, as made when the records open.
    pub fn shared(&self) -> Shared {
        let now = Arc::clone(&self.now);
        Shared::new(Arc::clone(&self.docs), Desk::new(Box::new(self.held.clone())), Box::new(move || now.load(Ordering::SeqCst)))
    }
    pub fn pass(&self, seconds: i64) { self.now.fetch_add(seconds, Ordering::SeqCst); }
    /// Closes the records and opens them again, as a restart does.
    pub fn restart(&mut self) {
        self.held = Held(Arc::default());
        let Ok(Start::Open(opened)) = self.vault.start(&self.store) else { panic!("opens again") };
        self.docs = Arc::clone(&opened.docs);
        *self.held.0.lock().expect("free") = Some(model(opened));
    }
    pub fn look<T>(&self, f: impl FnOnce(&mut Model) -> T) -> T {
        f(self.held.0.lock().expect("free").as_mut().expect("open"))
    }
}
