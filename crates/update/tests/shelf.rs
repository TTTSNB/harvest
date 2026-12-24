//! H1 of W1-updater section 8, and what the shelf does with names.
mod common;
use common::*;
use harvest_update::{
    shelf::Shelf,
    start::{hand_over, judge, on_start},
    state::{Kept, Pending, State},
};
use std::fs;
use std::path::Path;

/// Every file under `folder`, with `/` between the names.
fn files(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let name = entry.file_name().into_string().unwrap();
        if entry.path().is_dir() {
            found.extend(
                files(&entry.path())
                    .into_iter()
                    .map(|f| format!("{name}/{f}")),
            );
        } else {
            found.push(name);
        }
    }
    found.sort();
    found
}

fn put(folder: &Path, name: &str, data: &[u8]) {
    let path = folder.join(name);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, data).unwrap();
}

/// A folder holding these names, each with the installer of the version in the name.
fn holding(names: &[&str]) -> (tempfile::TempDir, Shelf) {
    let folder = tempfile::tempdir().unwrap();
    for name in names {
        let version = name.rsplit(' ').next().unwrap();
        let version = &version[..version.rfind('.').unwrap()];
        put(folder.path(), name, &installer(version));
    }
    let shelf = Shelf::new(folder.path());
    (folder, shelf)
}

fn pending(to: &str, back: &str) -> State {
    State {
        own: Some(kept(to)),
        pending: Some(Pending {
            from: v(back),
            to: v(to),
            back: kept(back),
            screen: "open".into(),
            starts: 0,
            going_back: false,
        }),
        ..State::default()
    }
}

fn own(version: &str) -> State {
    State {
        own: Some(kept(version)),
        ..State::default()
    }
}

/// As `own`, with the version seen to work.
fn proved(version: &str) -> State {
    State {
        proved: Some(v(version)),
        ..own(version)
    }
}

fn tidied(names: &[&str], running: &str, state: &State) -> Vec<String> {
    let (folder, shelf) = holding(names);
    shelf.tidy(&v(running), state).unwrap();
    // A second time changes nothing.
    let once = files(folder.path());
    shelf.tidy(&v(running), state).unwrap();
    assert_eq!(files(folder.path()), once);
    for name in &once {
        // Whatever was renamed still holds its own bytes.
        let version = name.rsplit(' ').next().unwrap();
        if let Some(dot) = version.rfind('.') {
            assert_eq!(
                fs::read(folder.path().join(name)).unwrap(),
                installer(&version[..dot]),
                "{name}"
            );
        }
    }
    once
}

#[test]
fn the_state_is_saved_and_loaded() {
    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::new(folder.path().join("HARVEST Updates"));
    assert_eq!(shelf.load(), State::default());
    let state = pending("0.1.2", "0.1.1");
    shelf.save(&state).unwrap();
    assert_eq!(shelf.load(), state);
    shelf.save(&own("0.1.2")).unwrap();
    assert_eq!(shelf.load(), own("0.1.2"));
    assert_eq!(
        files(folder.path()),
        ["HARVEST Updates/internal/state.json"]
    );
    // Damaged, or far too big to be a state file.
    let file = folder.path().join("HARVEST Updates/internal/state.json");
    for bytes in [
        b"{".to_vec(),
        [&b"{\"checked\":5}"[..], &vec![b' '; 2_000_000]].concat(),
    ] {
        fs::write(&file, bytes).unwrap();
        assert_eq!(shelf.load(), State::default());
    }
    // A folder that cannot be made is an error, not a panic.
    let blocked = Shelf::new(&file);
    assert!(blocked.save(&state).is_err());
}

#[test]
fn h1_a_file_changed_by_one_byte_is_not_held() {
    let (folder, shelf) = holding(&["HARVEST 0.1.2.exe"]);
    let path = folder.path().join("HARVEST 0.1.2.exe");
    let held = shelf.hold(&kept("0.1.2")).expect("held");
    assert_eq!(held.path(), path);
    drop(held);
    let mut data = installer("0.1.2");
    data[100] ^= 1;
    fs::write(&path, &data).unwrap();
    assert!(shelf.hold(&kept("0.1.2")).is_none());
    data[100] ^= 1;
    data.push(0);
    fs::write(&path, &data).unwrap();
    assert!(shelf.hold(&kept("0.1.2")).is_none());
    // Missing, or something that is no file.
    assert!(shelf.hold(&kept("0.1.3")).is_none());
    fs::create_dir(folder.path().join("HARVEST 0.1.3.exe")).unwrap();
    assert!(shelf.hold(&kept("0.1.3")).is_none());
    // Every place a kept installer can be, and the first that is right.
    for name in [
        "Go back to HARVEST 0.1.4.exe",
        "internal/HARVEST 0.1.4.setup",
    ] {
        put(folder.path(), name, &installer("0.1.4"));
        assert_eq!(
            shelf.hold(&kept("0.1.4")).unwrap().path(),
            folder.path().join(name)
        );
        fs::write(folder.path().join(name), b"damaged").unwrap();
    }
    assert!(shelf.hold(&kept("0.1.4")).is_none());
    // The right length with other bytes, but the right hash of those: the length counts too.
    let wrong = Kept {
        size: 3,
        ..kept("0.1.2")
    };
    assert!(shelf.hold(&wrong).is_none());
}

#[cfg(windows)]
#[test]
fn h1_a_held_file_cannot_be_written_renamed_or_deleted() {
    let (folder, shelf) = holding(&["HARVEST 0.1.2.exe"]);
    let path = folder.path().join("HARVEST 0.1.2.exe");
    let held = shelf.hold(&kept("0.1.2")).expect("held");
    assert!(fs::OpenOptions::new().write(true).open(&path).is_err());
    assert!(fs::rename(&path, folder.path().join("moved")).is_err());
    assert!(fs::remove_file(&path).is_err());
    drop(held);
    fs::remove_file(&path).unwrap();
}

#[test]
fn move_up_names_the_way_back_and_brings_the_new_one_up() {
    let (folder, shelf) = holding(&["HARVEST 0.1.1.exe", "internal/HARVEST 0.1.2.setup"]);
    shelf.move_up(&kept("0.1.2"), &kept("0.1.1")).unwrap();
    assert_eq!(
        files(folder.path()),
        ["Go back to HARVEST 0.1.1.exe", "HARVEST 0.1.2.exe"]
    );

    // On top of an unproved one: the older way back stays, the one in between steps down.
    put(
        folder.path(),
        "internal/HARVEST 0.1.3.setup",
        &installer("0.1.3"),
    );
    shelf.move_up(&kept("0.1.3"), &kept("0.1.1")).unwrap();
    assert_eq!(
        files(folder.path()),
        [
            "Go back to HARVEST 0.1.1.exe",
            "HARVEST 0.1.3.exe",
            "internal/HARVEST 0.1.2.setup"
        ]
    );

    // A way back that was just fetched.
    let (folder, shelf) = holding(&[
        "internal/HARVEST 0.1.1.setup",
        "internal/HARVEST 0.1.2.setup",
    ]);
    put(
        folder.path(),
        "Go back to HARVEST 0.1.0.exe",
        &installer("0.1.0"),
    );
    put(folder.path(), "notes of his own.txt", b"his");
    shelf.move_up(&kept("0.1.2"), &kept("0.1.1")).unwrap();
    assert_eq!(
        files(folder.path()),
        [
            "Go back to HARVEST 0.1.1.exe",
            "HARVEST 0.1.2.exe",
            "internal/HARVEST 0.1.0.setup",
            "notes of his own.txt"
        ]
    );
}

#[test]
fn move_up_changes_nothing_unless_both_are_there_and_right() {
    let names = ["HARVEST 0.1.1.exe", "internal/HARVEST 0.1.2.setup"];
    for damaged in names {
        let (folder, shelf) = holding(&names);
        fs::write(folder.path().join(damaged), b"damaged").unwrap();
        assert!(shelf.move_up(&kept("0.1.2"), &kept("0.1.1")).is_err());
        assert_eq!(files(folder.path()), names);
    }
    let (folder, shelf) = holding(&names);
    assert!(shelf.move_up(&kept("0.1.3"), &kept("0.1.1")).is_err());
    assert!(shelf.move_up(&kept("0.1.1"), &kept("0.1.1")).is_err());
    assert_eq!(files(folder.path()), names);
}

#[test]
fn tidy_puts_the_names_right_for_a_pending_update() {
    let want = ["Go back to HARVEST 0.1.1.exe", "HARVEST 0.1.2.exe"];
    let state = pending("0.1.2", "0.1.1");
    // A crash before, between and after the two renames.
    for names in [
        ["HARVEST 0.1.1.exe", "internal/HARVEST 0.1.2.setup"],
        [
            "Go back to HARVEST 0.1.1.exe",
            "internal/HARVEST 0.1.2.setup",
        ],
        ["Go back to HARVEST 0.1.1.exe", "HARVEST 0.1.2.exe"],
        [
            "internal/HARVEST 0.1.1.setup",
            "internal/HARVEST 0.1.2.setup",
        ],
    ] {
        assert_eq!(tidied(&names, "0.1.2", &state), want, "{names:?}");
    }
    // Not installed, while the one before it was not proved either.
    assert_eq!(
        tidied(
            &[
                "Go back to HARVEST 0.1.1.exe",
                "HARVEST 0.1.3.exe",
                "internal/HARVEST 0.1.2.setup"
            ],
            "0.1.2",
            &state
        ),
        [
            "Go back to HARVEST 0.1.1.exe",
            "HARVEST 0.1.2.exe",
            "internal/HARVEST 0.1.3.setup"
        ]
    );
    // What should be up is nowhere: what is there stays, and there is still one of each.
    assert_eq!(
        tidied(
            &[
                "HARVEST 0.1.1.exe",
                "HARVEST 0.1.3.exe",
                "HARVEST 0.1.4.exe"
            ],
            "0.1.2",
            &state
        ),
        [
            "Go back to HARVEST 0.1.1.exe",
            "HARVEST 0.1.4.exe",
            "internal/HARVEST 0.1.3.setup"
        ]
    );
    // A second copy of the way back, and a way back that is not the pending one.
    assert_eq!(
        tidied(
            &[
                "HARVEST 0.1.1.exe",
                "Go back to HARVEST 0.1.1.exe",
                "Go back to HARVEST 0.1.0.exe",
                "internal/HARVEST 0.1.2.setup"
            ],
            "0.1.2",
            &state
        ),
        // Kept out of sight, not deleted: nothing is while the update is unproved.
        [
            "Go back to HARVEST 0.1.1.exe",
            "HARVEST 0.1.2.exe",
            "internal/HARVEST 0.1.0.setup"
        ]
    );
    // A way back that is pending but nowhere: the one that is there stays in sight.
    assert_eq!(
        tidied(
            &["Go back to HARVEST 0.1.0.exe", "HARVEST 0.1.2.exe"],
            "0.1.2",
            &state
        ),
        ["Go back to HARVEST 0.1.0.exe", "HARVEST 0.1.2.exe"]
    );
    // A damaged copy under the "Go back" name gives way to the right one; so does a right one
    // that is already there, to the second copy under the plain name.
    for damaged in ["Go back to HARVEST 0.1.1.exe", "HARVEST 0.1.1.exe"] {
        let (folder, shelf) = holding(&[
            "HARVEST 0.1.1.exe",
            "Go back to HARVEST 0.1.1.exe",
            "HARVEST 0.1.2.exe",
        ]);
        fs::write(folder.path().join(damaged), b"damaged").unwrap();
        shelf.tidy(&v("0.1.2"), &state).unwrap();
        let back = shelf.hold(&kept("0.1.1")).expect("the right one is kept");
        assert_eq!(
            back.path(),
            folder.path().join("Go back to HARVEST 0.1.1.exe"),
            "{damaged}"
        );
        assert_eq!(
            files(folder.path())
                .iter()
                .filter(|n| n.ends_with(".exe"))
                .count(),
            2
        );
    }
}

#[test]
fn tidy_without_a_pending_update() {
    // Proved: the way back is deleted, and older downloads with it.
    assert_eq!(
        tidied(
            &[
                "Go back to HARVEST 0.1.1.exe",
                "HARVEST 0.1.2.exe",
                "internal/HARVEST 0.1.0.setup"
            ],
            "0.1.2",
            &proved("0.1.2")
        ),
        ["HARVEST 0.1.2.exe"]
    );
    // Not installed, and gone back: the way back gets its own name again; the new one is kept below.
    assert_eq!(
        tidied(
            &["Go back to HARVEST 0.1.1.exe", "HARVEST 0.1.2.exe"],
            "0.1.1",
            &proved("0.1.1")
        ),
        ["HARVEST 0.1.1.exe", "internal/HARVEST 0.1.2.setup"]
    );
    assert_eq!(
        tidied(&["Go back to HARVEST 0.1.1.exe"], "0.1.1", &proved("0.1.1")),
        ["HARVEST 0.1.1.exe"]
    );
    // A way back newer than what is proved is not thrown away.
    assert_eq!(
        tidied(
            &["Go back to HARVEST 0.1.3.exe", "HARVEST 0.1.2.exe"],
            "0.1.2",
            &proved("0.1.2")
        ),
        ["HARVEST 0.1.2.exe", "internal/HARVEST 0.1.3.setup"]
    );
}

#[test]
fn tidy_deletes_and_hides_nothing_unless_the_running_version_is_proved() {
    let names = [
        "Go back to HARVEST 0.1.1.exe",
        "HARVEST 0.1.2.exe",
        "internal/HARVEST 0.1.0.setup",
    ];
    // A blank state, a state that lost `pending`, and one that records another version.
    for state in [
        State::default(),
        own("0.1.2"),
        proved("0.1.1"),
        proved("0.1.3"),
    ] {
        assert_eq!(tidied(&names, "0.1.2", &state), names, "{state:?}");
    }
    let two = ["HARVEST 0.1.1.exe", "HARVEST 0.1.2.exe"];
    assert_eq!(tidied(&two, "0.1.2", &State::default()), two);
    assert_eq!(
        tidied(&["Go back to HARVEST 0.1.1.exe"], "0.1.5", &own("0.1.5")),
        ["Go back to HARVEST 0.1.1.exe"]
    );
}

#[test]
fn tidy_clears_what_a_crash_left_and_leaves_other_files() {
    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::new(folder.path().join("not there yet"));
    shelf.tidy(&v("0.1.2"), &State::default()).unwrap();
    let shelf = Shelf::new(folder.path());
    put(folder.path(), "HARVEST 0.1.2.exe", &installer("0.1.2"));
    put(folder.path(), "internal/HARVEST 0.1.1.part", b"half");
    // May be arriving right now.
    put(folder.path(), "internal/HARVEST 0.1.2.part", b"half");
    put(folder.path(), "internal/HARVEST 0.1.3.part", b"half");
    put(
        folder.path(),
        "internal/before 0.1.2/records.harvest",
        b"copy",
    );
    put(folder.path(), "HARVEST setup.exe", b"not a name of ours");
    put(folder.path(), "HARVEST 0.1.2-rc.exe", b"not a name of ours");
    shelf.tidy(&v("0.1.2"), &proved("0.1.2")).unwrap();
    assert_eq!(
        files(folder.path()),
        [
            "HARVEST 0.1.2-rc.exe",
            "HARVEST 0.1.2.exe",
            "HARVEST setup.exe",
            "internal/HARVEST 0.1.2.part",
            "internal/HARVEST 0.1.3.part",
            "internal/before 0.1.2/records.harvest"
        ]
    );
}

/// Every installer kept anywhere, by its bytes.
fn installers(folder: &Path) -> std::collections::BTreeSet<Vec<u8>> {
    files(folder)
        .iter()
        .filter(|n| n.ends_with(".exe") || n.ends_with(".setup"))
        .map(|n| fs::read(folder.join(n)).unwrap())
        .collect()
}

fn visible(folder: &Path) -> Vec<String> {
    files(folder)
        .into_iter()
        .filter(|n| n.ends_with(".exe"))
        .collect()
}

/// A moment of an update: what is on the disk, what runs, and the way back if the version that
/// runs is in truth unproved.
struct Moment {
    folder: tempfile::TempDir,
    shelf: Shelf,
    running: &'static str,
    unproved: Option<&'static str>,
}

/// `over` an update that was itself installed and never proved. The steps: marked, handed over,
/// installed and started, started again, going back chosen, gone back, proved before `tidy`.
fn moment(over: bool, step: usize) -> Moment {
    let (folder, shelf) = holding(&["HARVEST 0.1.0.exe"]);
    let mut state = proved("0.1.0");
    let go = |state: &mut State, from: &str, to: &str| {
        put(
            folder.path(),
            &format!("internal/HARVEST {to}.setup"),
            &installer(to),
        );
        let back = shelf
            .way_back(&v(from), state)
            .unwrap_or_else(|| kept(from));
        hand_over(state, &v(from), kept(to), back, "open", &[])
    };
    let (from, to) = if over {
        ("0.1.1", "0.1.2")
    } else {
        ("0.1.0", "0.1.1")
    };
    if over {
        let back = go(&mut state, "0.1.0", "0.1.1");
        shelf.move_up(&kept("0.1.1"), &back).unwrap();
        on_start(&v("0.1.1"), &mut state);
    }
    let back = go(&mut state, from, to);
    let mut running = from;
    let mut unproved = over.then_some("0.1.0");
    if step > 0 {
        shelf.move_up(&kept(to), &back).unwrap();
    }
    if step > 1 {
        running = to;
        unproved = Some("0.1.0");
        on_start(&v(to), &mut state);
    }
    match step {
        3 => {
            on_start(&v(to), &mut state);
        }
        4 => state.pending.as_mut().unwrap().going_back = true,
        5 => {
            state.pending.as_mut().unwrap().going_back = true;
            running = "0.1.0";
            unproved = None;
        }
        6 => {
            assert!(judge(&v(to), "open", &mut state));
            unproved = None;
        }
        _ => {}
    }
    shelf.save(&state).unwrap();
    Moment {
        folder,
        shelf,
        running,
        unproved,
    }
}

const DAMAGE: [&str; 21] = [
    "the file lost",
    "the file cut",
    "format",
    "newest",
    "taken_back",
    "failed",
    "proved",
    "checked",
    "check_failed",
    "own",
    "pending",
    "note",
    "pending/from",
    "pending/to",
    "pending/back",
    "pending/screen",
    "pending/starts",
    "pending/going_back",
    "pending/back/version",
    "pending/back/size",
    "pending/back/sha256",
];

/// Damages the saved state: one field, or the whole file.
fn damage(folder: &Path, what: &str) {
    let file = folder.join("internal/state.json");
    match what {
        "the file lost" => fs::remove_file(file).unwrap(),
        "the file cut" => fs::write(file, b"{\"format\":1,\"pen").unwrap(),
        path => {
            let mut value: serde_json::Value =
                serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
            let mut at = &mut value;
            for name in path.split('/') {
                if at.is_null() {
                    return;
                }
                at = &mut at[name];
            }
            *at = serde_json::json!("damaged");
            fs::write(file, value.to_string()).unwrap();
        }
    }
}

#[test]
fn any_one_damaged_field_or_a_lost_state_keeps_every_installer_that_was_visible() {
    for over in [false, true] {
        for step in 0..=6 {
            for what in DAMAGE {
                let m = moment(over, step);
                let path = m.folder.path();
                damage(path, what);
                let at = format!("over {over}, step {step}, {what}");
                let (seen, all) = (visible(path), installers(path));
                let running = v(m.running);
                let mut state = m.shelf.load();
                on_start(&running, &mut state);
                m.shelf.save(&state).unwrap();
                m.shelf.tidy(&running, &state).unwrap();
                if state.pending.is_some() || state.proved.as_ref() != Some(&running) {
                    assert_eq!(installers(path), all, "{at}: nothing is deleted");
                    for name in seen.iter().filter(|n| n.starts_with("Go back")) {
                        assert!(
                            visible(path).contains(name),
                            "{at}: {name} {:?}",
                            visible(path)
                        );
                    }
                }
                if let Some(back) = m.unproved {
                    // Once the new version is installed, nothing he sees changes at all. Before
                    // that, `tidy` may still put away the one that did not install.
                    if (2..=4).contains(&step) {
                        assert_eq!(visible(path), seen, "{at}");
                    }
                    // And an update started now keeps the same way back.
                    assert_eq!(m.shelf.way_back(&running, &state), Some(kept(back)), "{at}");
                }
                assert!(!visible(path).is_empty(), "{at}");
            }
        }
    }
}

#[test]
fn the_way_back_is_the_pending_one_the_one_on_disk_or_his_own() {
    let (_folder, shelf) = holding(&["Go back to HARVEST 0.1.1.exe", "HARVEST 0.1.2.exe"]);
    let way = |running: &str, state: &State| shelf.way_back(&v(running), state);
    assert_eq!(
        way("0.1.2", &pending("0.1.2", "0.1.0")),
        Some(kept("0.1.0"))
    );
    assert_eq!(way("0.1.2", &State::default()), Some(kept("0.1.1")));
    assert_eq!(way("0.1.2", &own("0.1.2")), Some(kept("0.1.1")));
    assert_eq!(way("0.1.2", &proved("0.1.2")), Some(kept("0.1.2")));
    assert_eq!(way("0.1.1", &proved("0.1.1")), Some(kept("0.1.1")));
    assert_eq!(way("0.1.1", &State::default()), None);
    // Over a way back that is older than the version that runs, only an `open` screen proves.
    let mut state = State::default();
    hand_over(
        &mut state,
        &v("0.1.2"),
        kept("0.1.3"),
        kept("0.1.1"),
        "problem",
        &[],
    );
    assert_eq!(state.pending.unwrap().screen, "open");
}

/// Where `tidy` has nothing to go by, the names still follow the version that runs: its installer
/// has the plain name, nothing above it is offered, and nothing is deleted.
#[test]
fn true_names_follow_the_running_version_without_a_record() {
    let named = |names: &[&str], running: &str, state: &State| {
        let (folder, shelf) = holding(names);
        shelf.true_names(&v(running), state).unwrap();
        let once = files(folder.path());
        shelf.true_names(&v(running), state).unwrap();
        assert_eq!(files(folder.path()), once);
        once
    };
    // A hand-over of 0.1.2 that did not come about.
    let left = ["Go back to HARVEST 0.1.1.exe", "HARVEST 0.1.2.exe"];
    assert_eq!(
        named(&left, "0.1.1", &State::default()),
        ["HARVEST 0.1.1.exe", "internal/HARVEST 0.1.2.setup"]
    );
    // A way back that is older stays, and a newer "Go back" file does not.
    let both = [
        "Go back to HARVEST 0.1.0.exe",
        "Go back to HARVEST 0.1.3.exe",
    ];
    assert_eq!(
        named(&both, "0.1.1", &State::default()),
        [
            "Go back to HARVEST 0.1.0.exe",
            "internal/HARVEST 0.1.3.setup"
        ]
    );
    // With a record, `tidy` decides.
    assert_eq!(named(&left, "0.1.1", &proved("0.1.1")), left);
    assert_eq!(named(&left, "0.1.1", &pending("0.1.2", "0.1.1")), left);
}
