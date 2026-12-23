//! HARVEST updates (docs/specs/W1-updater.md, Part A): the signed list, what to do with it, the
//! download, what is kept on disk and the start check. No clock is read and no environment
//! variable; all times are given by the caller.
pub mod decide;
pub mod fetch;
pub mod shelf;
pub mod signed;
pub mod start;
pub mod state;

/// The maintainer's public keys, main and spare, as `tauri signer` writes them.
const BUILT_IN: [&str; 2] = [
    include_str!("../keys/main.pub"),
    include_str!("../keys/spare.pub"),
];

/// The keys a list may be signed with. Empty until both are built in: updates are then off.
pub fn keys() -> Vec<&'static str> {
    both(BUILT_IN)
}

fn both(keys: [&str; 2]) -> Vec<&str> {
    if keys.iter().any(|key| key.trim().is_empty()) {
        return Vec::new();
    }
    keys.to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_keys_or_none() {
        assert_eq!(both(["one\n", "two"]), ["one\n", "two"]);
        for missing in [["", "two"], ["one", " \n"], ["", ""]] {
            assert!(both(missing).is_empty(), "{missing:?}");
        }
        assert_eq!(keys(), both(BUILT_IN));
    }
}
