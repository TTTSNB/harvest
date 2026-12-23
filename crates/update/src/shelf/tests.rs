//! H2 of W1-updater section 8: after each step, and after a crash inside each, the folder is in
//! order. A "crash" is the n-th rename or delete failing, and everything after it.
use super::Shelf;
use crate::start::{hand_over, judge, on_start};
use crate::state::{Kept, State};
use semver::Version;
use sha2::{Digest, Sha256};
use std::fs;

fn v(text: &str) -> Version {
    text.parse().unwrap()
}

fn data(version: &str) -> Vec<u8> {
    format!("invented installer of {version}").into_bytes()
}

fn kept(version: &str) -> Kept {
    let data = data(version);
    Kept {
        version: v(version),
        size: data.len() as u64,
        sha256: Sha256::digest(&data).into(),
    }
}

/// The programs he sees.
fn programs(shelf: &Shelf) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(&shelf.folder)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .filter(|n| n.ends_with(".exe"))
        .collect();
    names.sort();
    names
}

fn counts(shelf: &Shelf, at: &str) {
    let names = programs(shelf);
    assert!((1..=2).contains(&names.len()), "{at}: {names:?}");
    let back = names.iter().filter(|n| n.starts_with("Go back")).count();
    assert!(back <= 1, "{at}: {names:?}");
}

#[derive(Debug, Clone, Copy)]
enum Outcome {
    Proved,
    NotInstalled,
    WentBack,
}

struct Pc {
    shelf: Shelf,
    state: State,
    running: &'static str,
}

impl Pc {
    fn download(&self, version: &str) {
        let internal = self.shelf.folder.join("internal");
        fs::create_dir_all(&internal).unwrap();
        fs::write(
            internal.join(format!("HARVEST {version}.setup")),
            data(version),
        )
        .unwrap();
    }

    /// Fails from the `n`-th rename or delete on, runs `step`, and says whether it was reached.
    fn crashing<T>(&mut self, n: usize, step: impl FnOnce(&mut Pc) -> T) -> bool {
        self.shelf.fail_after.set(n);
        step(self);
        let reached = self.shelf.fail_after.get() == 0;
        self.shelf.fail_after.set(usize::MAX);
        reached
    }

    /// The next start: what was saved is what counts.
    fn start(&mut self, at: &str) {
        self.state = self.shelf.load();
        on_start(&v(self.running), &mut self.state);
        self.shelf.save(&self.state).unwrap();
        self.shelf.tidy(&v(self.running), &self.state).unwrap();
        self.check(at);
    }

    fn check(&self, at: &str) {
        counts(&self.shelf, at);
        let mine = format!("HARVEST {}.exe", self.running);
        let names = programs(&self.shelf);
        match &self.state.pending {
            Some(p) => {
                let back = format!("Go back to HARVEST {}.exe", p.back.version);
                assert_eq!(names, [back, mine], "{at}");
                assert!(
                    self.shelf.hold(&p.back).is_some(),
                    "{at}: the way back is right"
                );
            }
            None => assert_eq!(names, [mine], "{at}"),
        }
    }

    fn update(&mut self, to: &'static str) {
        self.download(to);
        let back = self.state.pending.as_ref().map(|p| p.back.clone());
        let back = back.unwrap_or_else(|| kept(self.running));
        let back = hand_over(
            &mut self.state,
            &v(self.running),
            kept(to),
            back,
            "open",
            &[],
        );
        self.shelf.save(&self.state).unwrap();
        let _ = self.shelf.move_up(&kept(to), &back);
    }

    fn finish(&mut self, to: &'static str, outcome: Outcome) {
        match outcome {
            Outcome::Proved => {
                self.running = to;
                on_start(&v(to), &mut self.state);
                assert!(judge(&v(to), "open", &mut self.state));
            }
            Outcome::NotInstalled => {
                on_start(&v(self.running), &mut self.state);
            }
            Outcome::WentBack => {
                on_start(&v(to), &mut self.state);
                let pending = self.state.pending.as_mut().unwrap();
                pending.going_back = true;
                let back = pending.back.version.to_string();
                self.running = ["0.1.0", "0.1.1", "0.1.2"]
                    .into_iter()
                    .find(|v| *v == back)
                    .unwrap();
                on_start(&v(self.running), &mut self.state);
            }
        }
        self.shelf.save(&self.state).unwrap();
        let _ = self.shelf.tidy(&v(self.running), &self.state);
    }
}

/// A PC on 0.1.0 with its installer kept; `unproved` also has 0.1.1 installed and not proved.
fn pc(unproved: bool) -> (tempfile::TempDir, Pc) {
    let folder = tempfile::tempdir().unwrap();
    fs::write(folder.path().join("HARVEST 0.1.0.exe"), data("0.1.0")).unwrap();
    let state = State {
        own: Some(kept("0.1.0")),
        proved: Some(v("0.1.0")),
        ..State::default()
    };
    let mut pc = Pc {
        shelf: Shelf::new(folder.path()),
        state,
        running: "0.1.0",
    };
    pc.shelf.save(&pc.state).unwrap();
    if unproved {
        pc.update("0.1.1");
        pc.running = "0.1.1";
        pc.start("installed");
    }
    (folder, pc)
}

#[test]
fn h2_two_programs_at_most_after_every_step_and_every_crash_inside_one() {
    use Outcome::*;
    let mut crashes = 0;
    for unproved in [false, true] {
        for outcome in [Proved, NotInstalled, WentBack] {
            // Without a crash, then a crash at each rename or delete of each step.
            for (step, at) in [(0, 0)]
                .into_iter()
                .chain((1..=2).flat_map(|s| (1..12).map(move |n| (s, n))))
            {
                let what = format!("unproved {unproved}, {outcome:?}, step {step}, crash at {at}");
                let (_folder, mut pc) = pc(unproved);
                let to = if unproved { "0.1.2" } else { "0.1.1" };
                if step == 1 {
                    if !pc.crashing(at, |pc| pc.update(to)) {
                        continue;
                    }
                    crashes += 1;
                    counts(&pc.shelf, &what);
                    // Restarted before the hand-over: nothing was installed.
                    pc.start(&what);
                    continue;
                }
                pc.update(to);
                counts(&pc.shelf, &what);
                let names = programs(&pc.shelf);
                assert!(
                    names.contains(&format!("HARVEST {to}.exe")),
                    "{what}: {names:?}"
                );
                if step == 2 {
                    if !pc.crashing(at, |pc| pc.finish(to, outcome)) {
                        continue;
                    }
                    crashes += 1;
                    counts(&pc.shelf, &what);
                } else {
                    pc.finish(to, outcome);
                }
                pc.start(&what);
            }
        }
    }
    assert!(crashes >= 15, "{crashes}");
}
