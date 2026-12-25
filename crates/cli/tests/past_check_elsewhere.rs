//! `harvest-cli past-check` is the maintainer's, on a Mac. On any other system it says so.
#![cfg(not(target_os = "macos"))]
use std::process::Command;

#[test]
fn it_runs_on_a_mac_only() {
    let done = Command::new(env!("CARGO_BIN_EXE_harvest-cli")).arg("past-check").output().expect("starts");
    assert_eq!(done.status.code(), Some(2));
    assert!(done.stdout.is_empty());
    assert_eq!(String::from_utf8_lossy(&done.stderr).trim_end(), "past-check runs on macOS only");
}
