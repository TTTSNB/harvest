//! H1 of W1-updater section 8, and what the shelf does with names.
mod common;
use common::*;
use harvest_update::{
    shelf::Shelf,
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

fn tidied(names: &[&str], state: &State) -> Vec<String> {
    let (folder, shelf) = holding(names);
    shelf.tidy(state).unwrap();
    // A second time changes nothing.
    let once = files(folder.path());
    shelf.tidy(state).unwrap();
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
        assert_eq!(tidied(&names, &state), want, "{names:?}");
    }
    // Not installed, while the one before it was not proved either.
    assert_eq!(
        tidied(
            &[
                "Go back to HARVEST 0.1.1.exe",
                "HARVEST 0.1.3.exe",
                "internal/HARVEST 0.1.2.setup"
            ],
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
            &state
        ),
        ["Go back to HARVEST 0.1.1.exe", "HARVEST 0.1.2.exe"]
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
        shelf.tidy(&state).unwrap();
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
            &own("0.1.2")
        ),
        ["HARVEST 0.1.2.exe"]
    );
    // Not installed, and gone back: the way back gets its own name again; the new one is kept below.
    assert_eq!(
        tidied(
            &["Go back to HARVEST 0.1.1.exe", "HARVEST 0.1.2.exe"],
            &own("0.1.1")
        ),
        ["HARVEST 0.1.1.exe", "internal/HARVEST 0.1.2.setup"]
    );
    // Nothing known about what he has: nothing is deleted.
    assert_eq!(
        tidied(
            &[
                "Go back to HARVEST 0.1.1.exe",
                "HARVEST 0.1.2.exe",
                "internal/HARVEST 0.1.0.setup"
            ],
            &State::default()
        ),
        [
            "HARVEST 0.1.2.exe",
            "internal/HARVEST 0.1.0.setup",
            "internal/HARVEST 0.1.1.setup"
        ]
    );
    // His only program stays one he can open by hand.
    assert_eq!(
        tidied(&["Go back to HARVEST 0.1.1.exe"], &State::default()),
        ["HARVEST 0.1.1.exe"]
    );
    assert_eq!(
        tidied(&["Go back to HARVEST 0.1.1.exe"], &own("0.1.5")),
        ["HARVEST 0.1.1.exe"]
    );
    assert_eq!(
        tidied(
            &["HARVEST 0.1.1.exe", "HARVEST 0.1.2.exe"],
            &State::default()
        ),
        ["HARVEST 0.1.2.exe", "internal/HARVEST 0.1.1.setup"]
    );
    // A way back newer than what he has is not thrown away.
    assert_eq!(
        tidied(
            &["Go back to HARVEST 0.1.3.exe", "HARVEST 0.1.2.exe"],
            &own("0.1.2")
        ),
        ["HARVEST 0.1.2.exe", "internal/HARVEST 0.1.3.setup"]
    );
}

#[test]
fn tidy_clears_what_a_crash_left_and_leaves_other_files() {
    let folder = tempfile::tempdir().unwrap();
    let shelf = Shelf::new(folder.path().join("not there yet"));
    shelf.tidy(&State::default()).unwrap();
    let shelf = Shelf::new(folder.path());
    put(folder.path(), "HARVEST 0.1.2.exe", &installer("0.1.2"));
    put(folder.path(), "internal/HARVEST 0.1.3.part", b"half");
    put(
        folder.path(),
        "internal/before 0.1.2/records.harvest",
        b"copy",
    );
    put(folder.path(), "HARVEST setup.exe", b"not a name of ours");
    put(folder.path(), "HARVEST 0.1.2-rc.exe", b"not a name of ours");
    shelf.tidy(&own("0.1.2")).unwrap();
    assert_eq!(
        files(folder.path()),
        [
            "HARVEST 0.1.2-rc.exe",
            "HARVEST 0.1.2.exe",
            "HARVEST setup.exe",
            "internal/before 0.1.2/records.harvest"
        ]
    );
}
