//! The start waits for a file that another program holds for a moment (a virus scanner, an indexer, a
//! backup program), and for nothing else. The wait is the injected `steps.wait`, so no test sleeps.
//! Where SQLite cannot get a file for writing it opens it read-only without a word (on Windows in
//! `winOpen`, on the other systems in `unixOpen`), so a file whose mode forbids writing stands for a
//! file held by another program here; the same on real Windows handles is `windows_held` below.
use super::tests::One;
use super::*;
use std::cell::{Cell, RefCell};

thread_local! {
    static WAITED: Cell<u32> = const { Cell::new(0) };
    /// The file to let go of, and at which wait.
    static LET_GO: RefCell<Option<(u32, PathBuf)>> = const { RefCell::new(None) };
}
fn waited() -> u32 { WAITED.with(Cell::get) }
fn wait(d: Duration) {
    assert_eq!(d, Duration::from_millis(200));
    let n = WAITED.with(|w| { w.set(w.get() + 1); w.get() });
    LET_GO.with(|l| if let Some((at, path)) = &*l.borrow() { if n == *at { allow(path, true); } });
}
/// Sets (or takes away) the right to write; the right to read stays. SQLite gives the log files it
/// makes beside a file the mode of that file, so they follow it.
fn allow(path: &Path, writing: bool) {
    for name in [path.to_owned(), beside(path, "-wal"), beside(path, "-shm")] {
        if name.exists() { set_mode(&name, writing); }
    }
}
#[cfg(unix)]
fn set_mode(path: &Path, writing: bool) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(if writing { 0o600 } else { 0o400 })).unwrap();
}
#[cfg(not(unix))]
fn set_mode(path: &Path, writing: bool) {
    let mut mode = fs::metadata(path).unwrap().permissions();
    mode.set_readonly(!writing);
    fs::set_permissions(path, mode).unwrap();
}

/// A folder with records in it, and the credential store that holds their key.
struct Pc { dir: tempfile::TempDir, vault: Vault, store: One, typed: String }
impl Pc {
    fn new(with_records: bool) -> Pc {
        WAITED.with(|w| w.set(0));
        LET_GO.with(|l| *l.borrow_mut() = None);
        let dir = tempfile::tempdir().unwrap();
        let mut vault = Vault::acquire(dir.path()).unwrap();
        vault.steps.wait = wait;
        let store = One::default();
        let mut typed = String::new();
        if with_records {
            let pending = vault.begin().unwrap();
            typed = pending.words().join(" ");
            vault.finish(&pending, &typed, false, &store).unwrap();
        }
        Pc { dir, vault, store, typed }
    }
    fn records(&self) -> PathBuf { self.dir.path().join(DB) }
    /// The records can be read but not written, as when a program holds them.
    /// False where this account can write anyway (a superuser), and then there is nothing to test.
    fn hold(&self) -> bool {
        allow(&self.records(), false);
        let holds = File::options().write(true).open(self.records()).is_err();
        if !holds { allow(&self.records(), true); }
        holds
    }
    fn let_go_at(&self, wait: u32) { LET_GO.with(|l| *l.borrow_mut() = Some((wait, self.records()))); }
    fn start(&self) -> Result<Start, VaultError> { self.vault.start(&self.store) }
}
fn same(r: Result<Start, VaultError>) -> VaultError { match r { Err(e) => e, Ok(_) => panic!("expected an error") } }

#[test]
fn records_held_for_a_moment_are_waited_for_and_then_open() {
    let pc = Pc::new(true);
    if !pc.hold() { return; }
    pc.let_go_at(2);
    assert!(matches!(pc.start(), Ok(Start::Open(o)) if o.sheet_ok && o.key_saved));
    assert_eq!(waited(), 2, "held twice, free the third time");
}

#[test]
fn records_that_stay_held_end_in_their_own_error_after_the_whole_wait_and_stay_as_they_are() {
    let pc = Pc::new(true);
    let before = fs::read(pc.records()).unwrap();
    if !pc.hold() { return; }
    assert_eq!(same(pc.start()), VaultError::InUse);
    assert_eq!(waited(), WAITS, "three seconds: 15 waits of 200 ms");
    assert_eq!(fs::read(pc.records()).unwrap(), before, "nothing was changed");
    // Press Try again once the other program lets go: the same start, and it opens.
    allow(&pc.records(), true);
    assert!(matches!(pc.start(), Ok(Start::Open(_))));
}

#[test]
fn held_records_with_a_log_left_behind_are_waited_for_too() {
    // A log of a crash means SQLite must be let to undo it: that path opens the file for writing at once.
    let pc = Pc::new(true);
    fs::write(pc.dir.path().join("records.harvest-journal"), b"").unwrap();
    if !pc.hold() { return; }
    pc.let_go_at(1);
    // Empty log: SQLite finds nothing to undo and the records open.
    assert!(matches!(pc.start(), Ok(Start::Open(_))));
    assert_eq!(waited(), 1);
}

#[test]
fn nothing_that_is_not_a_held_file_is_waited_for() {
    // Damaged.
    let pc = Pc::new(true);
    fs::write(pc.records(), vec![7u8; 4096]).unwrap();
    assert_eq!(same(pc.start()), VaultError::Damaged);
    assert_eq!(waited(), 0, "damaged");
    // A key that does not belong.
    let pc = Pc::new(true);
    let other = One::default();
    assert!(matches!(pc.vault.start(&other), Ok(Start::NeedsCode { why: Why::Missing, .. })));
    assert_eq!(waited(), 0, "a missing key");
    *other.0.borrow_mut() = Some([9; 32]);
    assert!(matches!(pc.vault.start(&other), Ok(Start::NeedsCode { why: Why::Mismatch, .. })));
    assert_eq!(waited(), 0, "a wrong key");
    // A newer version says so twice: the number and the first byte of the key row.
    let pc = Pc::new(true);
    Connection::open(pc.records()).unwrap().execute_batch("PRAGMA user_version=99; UPDATE keyslot SET body=CAST(x'09' || substr(body,2) AS BLOB)").unwrap();
    assert_eq!(same(pc.start()), VaultError::Newer(99));
    assert_eq!(waited(), 0, "a newer version");
    // No records at all, and records that are gone.
    let pc = Pc::new(false);
    assert!(matches!(pc.start(), Ok(Start::FirstRun)));
    fs::write(pc.dir.path().join("records.harvest set aside 1"), b"old").unwrap();
    assert_eq!(same(pc.start()), VaultError::RecordsGone);
    assert_eq!(waited(), 0, "missing records");
}

#[test]
fn only_what_a_held_file_looks_like_is_called_held() {
    use rusqlite::ffi::{Error, SQLITE_BUSY, SQLITE_CANTOPEN, SQLITE_CORRUPT, SQLITE_FULL, SQLITE_IOERR, SQLITE_LOCKED, SQLITE_NOTADB, SQLITE_READONLY};
    let said = |code| sql_error(rusqlite::Error::SqliteFailure(Error::new(code), None));
    for held in [SQLITE_CANTOPEN, SQLITE_BUSY, SQLITE_LOCKED, SQLITE_READONLY] { assert_eq!(said(held), VaultError::InUse, "{held}"); }
    for damaged in [SQLITE_NOTADB, SQLITE_CORRUPT] { assert_eq!(said(damaged), VaultError::Damaged, "{damaged}"); }
    // A full disk, and any other fault, stay what they were.
    for other in [SQLITE_FULL, SQLITE_IOERR] { assert_eq!(said(other), VaultError::Io, "{other}"); }
}

#[test]
fn records_that_cannot_be_written_are_never_taken_for_open_ones() {
    // SQLite opened the file read-only without saying so: the open must name it at once.
    let pc = Pc::new(true);
    if !pc.hold() { return; }
    let key = match pc.store.0.borrow().as_ref() { Some(k) => DataKey::from_bytes(*k), None => panic!("no key") };
    assert_eq!(open_records(&pc.records(), &key).err(), Some(VaultError::InUse));
    fs::write(pc.dir.path().join("records.harvest-journal"), b"").unwrap();
    assert_eq!(open_records(&pc.records(), &key).err(), Some(VaultError::InUse), "the way for a log left by a crash");
}

// ---- the other ways to open the records ----

#[test]
fn recover_waits_for_a_held_file_like_the_start() {
    let pc = Pc::new(true);
    if !pc.hold() { return; }
    pc.let_go_at(2);
    assert!(matches!(pc.vault.recover(&pc.typed, &pc.store), Ok(o) if o.sheet_ok));
    assert_eq!(waited(), 2);
    assert!(pc.hold());
    assert_eq!(pc.vault.recover(&pc.typed, &pc.store).err(), Some(VaultError::InUse));
    assert_eq!(waited(), 2 + WAITS);
}

#[test]
fn keeping_the_records_here_waits_for_a_held_file() {
    let pc = Pc::new(true);
    if !pc.hold() { return; }
    pc.let_go_at(2);
    let rows = look_at(&pc.records()).unwrap();
    let key = DataKey::from_bytes(pc.store.0.borrow().unwrap());
    let row = rows.slot.clone().unwrap();
    let keys = Keys { id: rows.id, row, docs: Arc::new(pc.vault.docs(&key)), key };
    let kept = pc.vault.keep_here(keys, Carry::No, &[], &pc.store, &|_, _| true, Vec::new());
    assert!(matches!(kept, Ok(r) if r.kept_live), "opens once it is let go");
    assert_eq!(waited(), 2);
}

thread_local! { static BORN: RefCell<Option<PathBuf>> = const { RefCell::new(None) }; }
/// The restored file takes its name, and a scanner looks at it just then.
fn held_when_named(from: &Path, to: &Path, real: fn(&Path, &Path) -> io::Result<()>) -> io::Result<()> {
    real(from, to)?;
    if to.file_name().is_some_and(|n| n == DB) {
        allow(to, false);
        BORN.with(|b| *b.borrow_mut() = Some(to.to_owned()));
        LET_GO.with(|l| *l.borrow_mut() = Some((2, to.to_owned())));
    }
    Ok(())
}

#[test]
fn a_restored_file_that_a_scanner_holds_just_after_its_rename_is_waited_for() {
    let (target, words, _) = super::tests::backed_up();
    let found = crate::backup::Backup::find(target.path()).unwrap();
    let pc = Pc::new(false);
    let mut vault = pc.vault;
    vault.steps.link = |a, b| held_when_named(a, b, |a, b| fs::hard_link(a, b));
    vault.steps.rename = |a, b| held_when_named(a, b, |a, b| fs::rename(a, b));
    let done = vault.restore(&found, &words, &One::default(), &|_, _| true);
    assert!(matches!(done, Ok(r) if !r.kept_live), "the restore opens the records");
    assert!(BORN.with(|b| b.borrow().is_some()), "the file was held after its rename");
    assert_eq!(waited(), 2);
}

// ---- the lock file ----

thread_local! { static OPENS: Cell<u32> = const { Cell::new(0) }; static OPEN_FREE_AT: Cell<u32> = const { Cell::new(0) }; }
/// Held by a scanner until the call number `OPEN_FREE_AT`, with Windows ERROR_SHARING_VIOLATION.
fn scanned(path: &Path) -> io::Result<File> {
    let n = OPENS.with(|o| { o.set(o.get() + 1); o.get() });
    if n < OPEN_FREE_AT.with(Cell::get) { return Err(io::Error::from_raw_os_error(32)); }
    (REAL.lock_open)(path)
}
fn locking(free_at: u32, open: fn(&Path) -> io::Result<File>) -> (tempfile::TempDir, Steps) {
    WAITED.with(|w| w.set(0));
    OPENS.with(|o| o.set(0));
    OPEN_FREE_AT.with(|f| f.set(free_at));
    let mut steps = REAL;
    steps.wait = wait;
    steps.lock_open = open;
    (tempfile::tempdir().unwrap(), steps)
}

#[test]
fn a_lock_file_held_by_a_scanner_is_waited_for() {
    let (dir, steps) = locking(3, scanned);
    assert!(Vault::acquire_with(dir.path(), steps).is_ok());
    assert_eq!((OPENS.with(Cell::get), waited()), (3, 2));
}

#[test]
fn a_lock_file_that_stays_held_ends_in_its_own_error_after_the_whole_wait() {
    let (dir, steps) = locking(u32::MAX, scanned);
    assert_eq!(Vault::acquire_with(dir.path(), steps).err(), Some(VaultError::InUse));
    assert_eq!(waited(), WAITS);
    // Access refused counts the same: it is what a scanner's hold looks like to a program that writes.
    let (dir, steps) = locking(0, |_| Err(io::ErrorKind::PermissionDenied.into()));
    assert_eq!(Vault::acquire_with(dir.path(), steps).err(), Some(VaultError::InUse));
    assert_eq!(waited(), WAITS);
}

#[test]
fn a_lock_file_that_cannot_be_opened_for_another_reason_is_not_waited_for() {
    let (dir, steps) = locking(0, |_| Err(io::Error::other("made to fail")));
    assert_eq!(Vault::acquire_with(dir.path(), steps).err(), Some(VaultError::Io));
    assert_eq!(waited(), 0);
}

#[test]
fn another_running_harvest_is_busy_at_once() {
    let dir = tempfile::tempdir().unwrap();
    let _first = Vault::acquire(dir.path()).unwrap();
    let (_, steps) = locking(0, scanned);
    assert_eq!(Vault::acquire_with(dir.path(), steps).err(), Some(VaultError::Busy));
    assert_eq!(waited(), 0, "a program that is running is not waited for");
}

/// On Windows only: another handle on the real file, as the test helper of run 51853893172 (step
/// E17d) held it. Not run on the other systems. Every handle that is still open when the next hold
/// begins is closed first: an open records handle has write access, and a hold that shares only
/// reading would then be refused by Windows (a sharing violation) before the start even began.
#[cfg(windows)]
mod windows_held {
    use super::*;
    use std::os::windows::fs::OpenOptionsExt;
    use std::sync::mpsc::{channel, Receiver};
    use std::thread::JoinHandle;

    /// `share`: 1 is FILE_SHARE_READ (others may read, nobody may write), 0 shares nothing.
    fn hold(path: &Path, share: u32) -> File { File::options().read(true).write(true).share_mode(share).open(path).unwrap() }

    /// Lets go when told, or after `at_most` (a bound, so that a test cannot hang).
    fn holder(path: &Path, share: u32, at_most: Duration, release: Receiver<()>) -> JoinHandle<()> {
        let held = hold(path, share);
        std::thread::spawn(move || {
            let _ = release.recv_timeout(at_most);
            drop(held);
        })
    }

    fn real(pc: Pc) -> (tempfile::TempDir, Vault, One) {
        let mut vault = pc.vault;
        vault.steps.wait = std::thread::sleep;
        (pc.dir, vault, pc.store)
    }

    #[test]
    fn records_held_for_about_a_second_open() {
        let pc = Pc::new(true);
        let (dir, vault, store) = real(pc);
        let (_keep, release) = channel::<()>();
        let holding = holder(&dir.path().join(DB), 1, Duration::from_secs(1), release);
        let began = Instant::now();
        let started = vault.start(&store);
        let took = began.elapsed();
        holding.join().unwrap();
        assert!(matches!(started, Ok(Start::Open(_))), "held for about a second: opens");
        assert!(took < Duration::from_secs(10), "it did not wait for ever: {took:?}");
        // The records handle of `started` is closed here, before the temp folder goes.
        drop(started);
    }

    #[test]
    fn records_held_for_good_say_so_after_about_three_seconds_whatever_they_share() {
        let pc = Pc::new(true);
        let (dir, vault, store) = real(pc);
        // Others may read: every look is quick, and the count of waits ends it. Nothing shared:
        // SQLite itself retries for 1.4 s at every look, and only the clock ends it in time.
        for (share, longest) in [(1, 12), (0, 8)] {
            let (stop, release) = channel::<()>();
            let holding = holder(&dir.path().join(DB), share, Duration::from_secs(60), release);
            let began = Instant::now();
            let started = vault.start(&store);
            let took = began.elapsed();
            stop.send(()).unwrap();
            holding.join().unwrap();
            assert_eq!(started.err(), Some(VaultError::InUse), "share mode {share}");
            assert!(took >= Duration::from_secs(2) && took < Duration::from_secs(longest), "share mode {share}: {took:?}");
        }
        // Let go: Try again opens, and its handle is closed again before the temp folder goes.
        let again = vault.start(&store);
        assert!(matches!(again, Ok(Start::Open(_))));
        drop(again);
    }
}
