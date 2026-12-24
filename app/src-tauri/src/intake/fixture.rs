//! Invented records in a temporary folder, the worker's part played on the calling thread.
use super::{Books, Desk, Job, Shared};
use harvest_core::{
    docs::Docs,
    file::ledger,
    journal::DataKey,
    model::Model,
    read::Date,
    slot::StoreId,
    vault::{Opened, SecretStore, Start, StoreError, Vault},
};
use std::{cell::RefCell, path::PathBuf, sync::{atomic::{AtomicI64, Ordering}, Arc, Mutex}};

#[derive(Default)]
pub struct Memory(RefCell<Option<[u8; 32]>>);
impl SecretStore for Memory {
    fn load(&self, _: &StoreId) -> Result<Option<DataKey>, StoreError> { Ok(self.0.borrow().map(DataKey::from_bytes)) }
    fn save(&self, _: &StoreId, key: &DataKey) -> Result<(), StoreError> {
        *self.0.borrow_mut() = Some(*key.expose());
        Ok(())
    }
}

/// The records, as the worker holds them.
#[derive(Clone)]
pub struct Held(pub Arc<Mutex<Option<ledger::Books>>>);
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
    pub id: StoreId,
    /// The time the intake is told.
    pub now: Arc<AtomicI64>,
    store: Memory,
    /// None while another process has the records.
    vault: Option<Vault>,
}

pub fn books(opened: Opened) -> ledger::Books {
    let model = Model::open(opened.records).expect("a model");
    ledger::Books::open(model, Date::of_unix(1_900_000_000)).expect("a ledger")
}

impl Home {
    pub fn new() -> Home {
        let dir = tempfile::tempdir().expect("a folder");
        let vault = Vault::acquire(&dir.path().join("records")).expect("locks");
        let store = Memory::default();
        let pending = vault.begin().expect("begins");
        let typed = pending.words().join(" ");
        let opened = vault.finish(&pending, &typed, false, &store).expect("sets up");
        let (docs, id) = (Arc::clone(&opened.docs), opened.records.store_id().expect("an id"));
        std::fs::create_dir(dir.path().join("inbox")).expect("makes");
        // 2030, so that every file written by a test is old.
        let now = Arc::new(AtomicI64::new(1_900_000_000));
        Home { id, docs, held: Held(Arc::new(Mutex::new(Some(books(opened))))), now, store, vault: Some(vault), dir }
    }
    /// Lets the records go, for another process.
    pub fn close(&mut self) {
        self.held = Held(Arc::default());
        self.vault = None;
    }
    /// The data key, for another process that opens a copy.
    pub fn key(&self) -> [u8; 32] { self.store.0.borrow().expect("saved") }
    /// The records and the inbox of this home, copied.
    pub fn copy(&self) -> Home {
        let dir = tempfile::tempdir().expect("a folder");
        for part in ["records", "inbox"] {
            std::fs::create_dir(dir.path().join(part)).expect("makes");
            copy_files(&self.dir.path().join(part), &dir.path().join(part));
        }
        // The watched folder, where a test has one.
        let watched = self.dir.path().join("drive");
        if watched.is_dir() {
            std::fs::create_dir(dir.path().join("drive")).expect("makes");
            copy_files(&watched, &dir.path().join("drive"));
        }
        let (vault, store, opened) = opened(&dir.path().join("records"), self.key());
        let (docs, id) = (Arc::clone(&opened.docs), self.id);
        let now = Arc::new(AtomicI64::new(self.now.load(Ordering::SeqCst)));
        Home { id, docs, held: Held(Arc::new(Mutex::new(Some(books(opened))))), now, store, vault: Some(vault), dir }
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
        let records = self.dir.path().join("records");
        let vault = self.vault.get_or_insert_with(|| Vault::acquire(&records).expect("locks"));
        let Ok(Start::Open(opened)) = vault.start(&self.store) else { panic!("opens again") };
        self.docs = Arc::clone(&opened.docs);
        *self.held.0.lock().expect("free") = Some(books(opened));
    }
    pub fn look<T>(&self, f: impl FnOnce(&mut ledger::Books) -> T) -> T {
        f(self.held.0.lock().expect("free").as_mut().expect("open"))
    }
}

fn copy_files(from: &std::path::Path, to: &std::path::Path) {
    for entry in std::fs::read_dir(from).expect("lists").map(|e| e.expect("entry")) {
        let to = to.join(entry.file_name());
        if entry.path().is_dir() {
            std::fs::create_dir(&to).expect("makes");
            copy_files(&entry.path(), &to);
        } else {
            std::fs::copy(entry.path(), to).expect("copies");
        }
    }
}
/// Opens the records of a folder whose key is known.
pub fn opened(records: &std::path::Path, key: [u8; 32]) -> (Vault, Memory, Opened) {
    let vault = Vault::acquire(records).expect("locks");
    let store = Memory(RefCell::new(Some(key)));
    let Ok(Start::Open(opened)) = vault.start(&store) else { panic!("opens") };
    (vault, store, opened)
}
