//! How the place is known (docs/specs/W5-first-start.md section 4): a pure function over what Windows shows.
use super::limit::{Gate, Outcome};
use std::{path::{Path, PathBuf}, sync::Arc, time::Duration};

pub struct Drive {
    pub root: PathBuf,
    pub name: String,
    pub file_system: String,
}

pub trait Google: Send + Sync {
    fn drives(&self) -> Vec<Drive>;
    fn folders(&self, root: &Path) -> Option<Vec<String>>;
    fn installed(&self) -> bool;
    fn running(&self) -> bool;
}

#[derive(Debug, PartialEq)]
pub enum State {
    /// The folder My Drive, by the name the drive shows it with.
    Ready(PathBuf),
    Several,
    NotRecognised,
    Missing,
    NotReady,
}

/// The folders that are called "My Drive".
const MY_DRIVE: [&str; 1] = ["My Drive"];

/// Why a look could not be finished.
enum Stop {
    Hung,
    Refused,
}

/// The state of Google's app, or `None` when an earlier look has not returned and this one is not allowed.
/// Every call that touches the drive runs through `gate`, with `limit`; one that does not answer makes the state "not ready".
pub fn look(google: &Arc<dyn Google>, gate: &Gate, limit: Duration) -> Option<State> {
    match seek(google, gate, limit) {
        Ok(state) => Some(state),
        Err(Stop::Hung) => Some(State::NotReady),
        Err(Stop::Refused) => None,
    }
}

fn ask<T: Send + 'static>(google: &Arc<dyn Google>, gate: &Gate, limit: Duration, call: impl FnOnce(&dyn Google) -> T + Send + 'static) -> Result<T, Stop> {
    let google = Arc::clone(google);
    match gate.run(limit, move || call(google.as_ref())) {
        Outcome::Done(answer) => Ok(answer),
        Outcome::Hung => Err(Stop::Hung),
        Outcome::Refused => Err(Stop::Refused),
    }
}

/// Section 4, "the rules".
fn seek(google: &Arc<dyn Google>, gate: &Gate, limit: Duration) -> Result<State, Stop> {
    let candidates: Vec<Drive> = ask(google, gate, limit, |g| g.drives())?
        .into_iter()
        .filter(|d| d.name.starts_with("Google Drive") && (d.file_system.eq_ignore_ascii_case("FAT") || d.file_system.eq_ignore_ascii_case("FAT32")))
        .collect();
    let running = ask(google, gate, limit, |g| g.running())?;
    let (mut listed, mut counting) = (false, Vec::new());
    for drive in candidates.into_iter().filter(|_| running) {
        let root = drive.root.clone();
        let Some(names) = ask(google, gate, limit, move |g| g.folders(&root))? else { continue };
        listed = true;
        let mut mine = names.iter().filter(|n| MY_DRIVE.iter().any(|known| n.eq_ignore_ascii_case(known)));
        if let (Some(name), None) = (mine.next(), mine.next()) {
            counting.push(drive.root.join(name));
        }
    }
    if counting.len() > 1 { return Ok(State::Several); }
    if let Some(place) = counting.pop() { return Ok(State::Ready(place)); }
    if listed { return Ok(State::NotRecognised); }
    let installed = ask(google, gate, limit, |g| g.installed())?;
    Ok(if installed || running { State::NotReady } else { State::Missing })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{sync::{atomic::{AtomicU64, Ordering}, Condvar, Mutex}, time::Instant};

    /// Which call of the trait waits for `Hold::release`.
    #[derive(Clone, Copy, PartialEq)]
    enum Call { Drives, Folders, Installed, Running }

    #[derive(Default)]
    struct Hold { open: Mutex<bool>, changed: Condvar }

    impl Hold {
        fn wait(&self) {
            let mut open = self.open.lock().unwrap();
            while !*open { open = self.changed.wait(open).unwrap(); }
        }
        fn release(&self) {
            *self.open.lock().unwrap() = true;
            self.changed.notify_all();
        }
    }

    /// An invented PC.
    #[derive(Clone)]
    struct Pc {
        drives: Vec<(&'static str, &'static str, &'static str)>,
        /// What the root of a drive lists; a drive that is not here does not list.
        roots: Vec<(&'static str, Vec<&'static str>)>,
        installed: bool,
        running: bool,
        hold: Option<(Call, Arc<Hold>)>,
    }

    impl Pc {
        fn blocked(&self, call: Call) {
            if let Some((at, hold)) = &self.hold { if *at == call { hold.wait(); } }
        }
        fn arc(&self) -> Arc<dyn Google> { Arc::new(self.clone()) }
    }

    impl Google for Pc {
        fn drives(&self) -> Vec<Drive> {
            self.blocked(Call::Drives);
            self.drives.iter().map(|(root, name, fs)| Drive { root: (*root).into(), name: (*name).into(), file_system: (*fs).into() }).collect()
        }
        fn folders(&self, root: &Path) -> Option<Vec<String>> {
            self.blocked(Call::Folders);
            self.roots.iter().find(|(r, _)| Path::new(r) == root).map(|(_, names)| names.iter().map(|n| (*n).to_owned()).collect())
        }
        fn installed(&self) -> bool { self.blocked(Call::Installed); self.installed }
        fn running(&self) -> bool { self.blocked(Call::Running); self.running }
    }

    const LIMIT: Duration = Duration::from_secs(5);
    const SHORT: Duration = Duration::from_millis(100);

    /// What `E1` measured: one account, signed in.
    fn measured() -> Pc {
        Pc {
            drives: vec![("G:\\", "Google Drive", "FAT32")],
            roots: vec![("G:\\", vec!["My Drive", "Shared drives", ".shortcut-targets-by-id", "$RECYCLE.BIN"])],
            installed: true,
            running: true,
            hold: None,
        }
    }

    /// What "ready" holds: the folder My Drive, by the name the drive shows.
    fn place(root: &str, name: &str) -> PathBuf { Path::new(root).join(name) }

    fn seen(pc: &Pc) -> Option<State> { look(&pc.arc(), &Gate::default(), LIMIT) }

    #[test]
    fn the_state_of_each_invented_pc() {
        let usb = || ("E:\\", "Google Drive", "FAT32");
        let one_more = |mut pc: Pc, drive, names: Vec<&'static str>| { let root = drive_root(drive); pc.drives.push(drive); pc.roots.push((root, names)); pc };
        let rows: Vec<(&str, Pc, State)> = vec![
            ("the measured PC", measured(), State::Ready(place("G:\\", "My Drive"))),
            ("the process is not there", Pc { running: false, ..measured() }, State::NotReady),
            ("no My Drive", Pc { roots: vec![("G:\\", vec!["Shared drives", "Computers"])], ..measured() }, State::NotRecognised),
            ("two known names", Pc { roots: vec![("G:\\", vec!["My Drive", "my drive"])], ..measured() }, State::NotRecognised),
            ("a file system that is not a FAT", Pc { drives: vec![("G:\\", "Google Drive", "NTFS")], ..measured() }, State::NotReady),
            ("FAT, the old name", Pc { drives: vec![("G:\\", "Google Drive", "FAT")], ..measured() }, State::Ready(place("G:\\", "My Drive"))),
            ("a stick called Google Drive, no My Drive, the app there", Pc { drives: vec![usb()], roots: vec![("E:\\", vec!["Photos"])], ..measured() }, State::NotRecognised),
            ("the same, the app not there", Pc { drives: vec![usb()], roots: vec![("E:\\", vec!["Photos"])], installed: false, running: false, hold: None }, State::Missing),
            ("a drive called My Google Drive", Pc { drives: vec![("G:\\", "My Google Drive", "FAT32")], ..measured() }, State::NotReady),
            ("two such drives", one_more(measured(), ("H:\\", "Google Drive (2)", "FAT32"), vec!["My Drive"]), State::Several),
            ("the name in another case", Pc { roots: vec![("G:\\", vec!["my drive", "Shared drives"])], ..measured() }, State::Ready(place("G:\\", "my drive"))),
            ("two drives, one without My Drive", one_more(measured(), usb(), vec!["Photos"]), State::Ready(place("G:\\", "My Drive"))),
            ("a drive that does not list", Pc { roots: vec![], ..measured() }, State::NotReady),
            ("no drive, the app installed and running", Pc { drives: vec![], roots: vec![], ..measured() }, State::NotReady),
            ("no drive, the app installed, not running", Pc { drives: vec![], roots: vec![], running: false, ..measured() }, State::NotReady),
            ("no drive, the app not installed", Pc { drives: vec![], roots: vec![], installed: false, running: false, hold: None }, State::Missing),
        ];
        for (what, pc, state) in rows {
            assert_eq!(seen(&pc), Some(state), "{what}");
        }
    }

    fn drive_root(drive: (&'static str, &'static str, &'static str)) -> &'static str { drive.0 }

    /// The clock of the tests: seconds the test has set.
    fn clock() -> (Arc<AtomicU64>, Gate) {
        let seconds = Arc::new(AtomicU64::new(0));
        let read = Arc::clone(&seconds);
        (seconds, Gate::with_clock(move || Duration::from_secs(read.load(Ordering::SeqCst))))
    }

    #[test]
    fn a_call_that_hangs_ends_the_look_within_the_limit() {
        for call in [Call::Drives, Call::Folders, Call::Installed, Call::Running] {
            // `Installed` is only asked when nothing counts.
            let hold = Arc::new(Hold::default());
            let pc = if call == Call::Installed {
                Pc { drives: vec![], roots: vec![], hold: Some((call, hold.clone())), ..measured() }
            } else {
                Pc { hold: Some((call, hold.clone())), ..measured() }
            };
            let begun = Instant::now();
            assert_eq!(look(&pc.arc(), &Gate::default(), SHORT), Some(State::NotReady));
            assert!(begun.elapsed() < Duration::from_secs(3), "the look waited for the call");
            hold.release();
        }
    }

    #[test]
    fn a_look_is_refused_while_the_old_one_hangs_and_allowed_once_it_returns_or_after_60_seconds() {
        let (seconds, gate) = clock();
        let hold = Arc::new(Hold::default());
        let hanging = Pc { hold: Some((Call::Drives, hold.clone())), ..measured() }.arc();
        assert_eq!(look(&hanging, &gate, SHORT), Some(State::NotReady));
        assert_eq!(look(&hanging, &gate, SHORT), None, "the old one still hangs");
        seconds.store(59, Ordering::SeqCst);
        assert_eq!(look(&measured().arc(), &gate, SHORT), None, "59 seconds are not enough");
        // The old one returns: the next look is allowed (its thread needs a moment to let go).
        hold.release();
        let ends = Instant::now() + Duration::from_secs(5);
        let after = loop {
            let answer = look(&measured().arc(), &gate, LIMIT);
            if answer.is_some() || Instant::now() > ends { break answer; }
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(after, Some(State::Ready(place("G:\\", "My Drive"))));

        // A second hang, and this time the clock goes on.
        let again = Arc::new(Hold::default());
        let stuck = Pc { hold: Some((Call::Running, again.clone())), ..measured() }.arc();
        assert_eq!(look(&stuck, &gate, SHORT), Some(State::NotReady));
        seconds.store(59 + 59, Ordering::SeqCst);
        assert_eq!(look(&measured().arc(), &gate, SHORT), None);
        seconds.store(59 + 60, Ordering::SeqCst);
        assert_eq!(look(&measured().arc(), &gate, LIMIT), Some(State::Ready(place("G:\\", "My Drive"))));
        again.release();
    }
}
