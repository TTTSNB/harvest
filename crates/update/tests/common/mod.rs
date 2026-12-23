//! Throwaway keys, signed lists and invented releases. Nothing here outlives a test run.
#![allow(dead_code)]
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use minisign::KeyPair;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

pub const APP: &str = "io.github.tttsnb.harvest";

pub struct Key(KeyPair);

impl Key {
    pub fn new() -> Self {
        Key(KeyPair::generate_unencrypted_keypair(minisign::KeyAlgorithm::Ed25519).unwrap())
    }

    /// The public key as `tauri signer` writes it: base64 of the minisign file.
    pub fn public(&self) -> String {
        B64.encode(self.0.pk.to_box().unwrap().into_string())
    }

    /// The signature file's text, before `tauri signer` wraps it in base64.
    pub fn sign_text(&self, data: &[u8], comment: &str) -> String {
        minisign::sign(None, &self.0.sk, data, Some(comment), None)
            .unwrap()
            .into_string()
    }

    /// `update.json` over `release`, with the comment `tauri signer` writes for `version`.
    pub fn update(&self, release: &[u8], version: &str) -> Vec<u8> {
        self.update_saying(release, &comment(version))
    }

    pub fn update_saying(&self, release: &[u8], comment: &str) -> Vec<u8> {
        wrap(release, &self.sign_text(release, comment))
    }
}

pub fn comment(version: &str) -> String {
    format!("timestamp:1930000000\tfile:release.json\tversion:{version}")
}

pub fn wrap(release: &[u8], signature_text: &str) -> Vec<u8> {
    let outer = json!({ "release": B64.encode(release), "signature": B64.encode(signature_text) });
    serde_json::to_vec(&outer).unwrap()
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn sha(data: &[u8]) -> [u8; 32] {
    Sha256::digest(data).into()
}

/// An invented `release.json` for an invented installer.
pub fn release_value(version: &str, installer: &[u8]) -> Value {
    json!({
        "format": 1, "app": APP, "version": version, "from": "0.1.0", "made": "2031-03-09",
        "commit": "0123456789abcdef0123456789abcdef01234567",
        "size": installer.len(), "sha256": hex(&sha(installer)),
        "notes": ["Statements from a second bank layout are read."],
    })
}

pub fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).unwrap()
}

/// A small repeatable generator, so that a failing case can be run again.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

pub fn v(text: &str) -> semver::Version {
    text.parse().unwrap()
}

/// What is kept of the invented installer of `version`.
pub fn kept(version: &str) -> harvest_update::state::Kept {
    let data = installer(version);
    harvest_update::state::Kept {
        version: v(version),
        size: data.len() as u64,
        sha256: sha(&data),
    }
}

pub fn installer(version: &str) -> Vec<u8> {
    format!("invented installer of {version}; ")
        .repeat(40)
        .into_bytes()
}
