//! `harvest-cli past-check` and `harvest-cli accept` are the maintainer's, on a Mac. On any other system
//! they say so.
#![cfg(not(target_os = "macos"))]
use std::process::Command;

#[test]
fn they_run_on_a_mac_only() {
    for command in ["past-check", "accept"] {
        let done = Command::new(env!("CARGO_BIN_EXE_harvest-cli")).arg(command).output().expect("starts");
        assert_eq!(done.status.code(), Some(2));
        assert!(done.stdout.is_empty());
        assert_eq!(String::from_utf8_lossy(&done.stderr).trim_end(), format!("{command} runs on macOS only"));
    }
}
