//! Slot 1: the raw data key in the system credential store, one entry per store.
use harvest_core::journal::DataKey;
use harvest_core::slot::StoreId;
use harvest_core::vault::{SecretStore, StoreError};
use keyring_core::{Entry, Error};
use zeroize::Zeroizing;

pub struct OsStore;

/// `Ok(None)` only for "no such entry": a passing fault must not look like a lost key.
fn read(got: keyring_core::Result<Vec<u8>>) -> Result<Option<DataKey>, StoreError> {
    match got {
        Ok(bytes) => {
            let bytes = Zeroizing::new(bytes);
            let key: [u8; 32] = bytes.as_slice().try_into().map_err(|_| StoreError::Malformed)?;
            Ok(Some(DataKey::from_bytes(key)))
        }
        Err(Error::NoEntry) => Ok(None),
        Err(_) => Err(StoreError::Unavailable),
    }
}

/// The login keychain. A "Deny" on its prompt comes back as a failure, not as a missing entry.
#[cfg(target_os = "macos")]
fn entry(id: &StoreId) -> keyring_core::Result<Entry> {
    use keyring_core::api::CredentialStoreApi;
    let account = format!("data-key-{}", id.hex());
    apple_native_keyring_store::keychain::Store::new()?.build("io.github.tttsnb.harvest", &account, None)
}

/// A generic credential that stays on this computer: the store's default, `Enterprise`, can roam.
#[cfg(windows)]
fn entry(id: &StoreId) -> keyring_core::Result<Entry> {
    use keyring_core::api::CredentialStoreApi;
    let target = format!("HARVEST/data-key/{}", id.hex());
    let modifiers = std::collections::HashMap::from([("target", target.as_str()), ("persistence", "Local")]);
    windows_native_keyring_store::Store::new()?.build("HARVEST", "data-key", Some(&modifiers))
}

/// No store on any other system.
#[cfg(not(any(windows, target_os = "macos")))]
fn entry(_: &StoreId) -> keyring_core::Result<Entry> { Err(Error::NoDefaultStore) }

impl SecretStore for OsStore {
    fn load(&self, id: &StoreId) -> Result<Option<DataKey>, StoreError> {
        read(entry(id).and_then(|e| e.get_secret()))
    }
    fn save(&self, id: &StoreId, key: &DataKey) -> Result<(), StoreError> {
        entry(id).and_then(|e| e.set_secret(key.expose())).map_err(|_| StoreError::Unavailable)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fault() -> Box<dyn std::error::Error + Send + Sync> { "made to fail".into() }
    fn outcome(got: keyring_core::Result<Vec<u8>>) -> Result<Option<[u8; 32]>, StoreError> {
        read(got).map(|key| key.map(|k| *k.expose()))
    }

    #[test]
    fn only_a_missing_entry_reads_as_no_key() {
        assert_eq!(outcome(Err(Error::NoEntry)), Ok(None));
        assert_eq!(outcome(Ok(vec![7; 32])), Ok(Some([7; 32])));
        assert_eq!(outcome(Ok(vec![7; 31])), Err(StoreError::Malformed));
        assert_eq!(outcome(Ok(vec![])), Err(StoreError::Malformed));
        for e in [
            Error::PlatformFailure(fault()),
            Error::NoStorageAccess(fault()),
            Error::NoDefaultStore,
            Error::BadStoreFormat("x".into()),
            Error::Invalid("x".into(), "y".into()),
            Error::Ambiguous(vec![]),
            Error::NotSupportedByStore("x".into()),
        ] {
            assert_eq!(outcome(Err(e)), Err(StoreError::Unavailable));
        }
    }

    /// Removes the test's entry even when an assertion fails.
    struct Remove(StoreId);
    impl Drop for Remove {
        fn drop(&mut self) {
            let _ = entry(&self.0).and_then(|e| e.delete_credential());
        }
    }

    #[test]
    #[ignore = "writes to the real credential store"]
    fn a1_a_real_credential_is_saved_loaded_and_deleted() {
        let id = StoreId::random().expect("random");
        let _remove = Remove(id);
        let load = || OsStore.load(&id).map(|key| key.map(|k| *k.expose()));
        assert_eq!(load(), Ok(None));
        assert_eq!(OsStore.save(&id, &DataKey::from_bytes([0x5a; 32])), Ok(()));
        assert_eq!(load(), Ok(Some([0x5a; 32])));
        assert_eq!(OsStore.save(&id, &DataKey::from_bytes([0xa5; 32])), Ok(()));
        assert_eq!(load(), Ok(Some([0xa5; 32])));
        #[cfg(windows)]
        assert_eq!(entry(&id).and_then(|e| e.get_attributes()).expect("attributes")["persistence"], "Local");
        entry(&id).and_then(|e| e.delete_credential()).expect("delete");
        assert_eq!(load(), Ok(None));
    }
}
