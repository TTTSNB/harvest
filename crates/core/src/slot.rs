//! Slot 2: the data key wrapped by the recovery code. Version 1 is frozen:
//! `01 || store id || m, t, p || salt || nonce || sealed data key`, 117 bytes.
use crate::journal::{self, DataKey};
use crate::recovery::RecoveryCode;
use argon2::{Algorithm, Argon2, Block, Params, Version};
use chacha20poly1305::{aead::{Aead, KeyInit, Payload}, XChaCha20Poly1305, XNonce};
use zeroize::{Zeroize, Zeroizing};

const VERSION: u8 = 1;
/// RFC 9106's second recommended option: KiB of memory, passes, lanes.
const M: u32 = 65536;
const T: u32 = 3;
const P: u32 = 4;
const HEAD: usize = 1 + 16 + 12 + 16;
const LEN: usize = HEAD + 24 + 48;

/// Names a store. Not secret.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StoreId([u8; 16]);
impl StoreId {
    pub fn random() -> Result<Self, journal::Error> {
        let mut b = [0u8; 16];
        getrandom::fill(&mut b).map_err(|_| journal::Error::Random)?;
        Ok(StoreId(b))
    }
    pub fn from_bytes(b: [u8; 16]) -> Self { StoreId(b) }
    pub(crate) fn bytes(&self) -> &[u8; 16] { &self.0 }
    pub fn hex(&self) -> String { self.0.iter().map(|b| format!("{b:02x}")).collect() }
    /// The number printed on the recovery sheet.
    pub fn sheet(&self) -> String {
        let [a, b, c, d, ..] = self.0;
        format!("{a:02X}{b:02X}-{c:02X}{d:02X}")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum SlotError {
    #[error("the recovery slot is damaged")]
    Damaged,
    #[error("the recovery slot was made by a newer version (format {0})")]
    Newer(u8),
    #[error("the recovery code does not open the slot")]
    WrongCode,
    /// The system could not supply random numbers, or the memory to derive the key.
    #[error("the system could not supply random numbers or memory")]
    Random,
}

/// Argon2's working memory, wiped when done.
struct Scratch(Vec<Block>);
impl Drop for Scratch {
    fn drop(&mut self) { for block in &mut self.0 { block.zeroize(); } }
}

fn cipher(code: &RecoveryCode, salt: &[u8]) -> Result<XChaCha20Poly1305, SlotError> {
    let params = Params::new(M, T, P, Some(32)).map_err(|_| SlotError::Random)?;
    let mut memory = Scratch(Vec::new());
    memory.0.try_reserve_exact(params.block_count()).map_err(|_| SlotError::Random)?;
    memory.0.resize(params.block_count(), Block::default());
    let mut kek = Zeroizing::new([0u8; 32]);
    Argon2::new(Algorithm::Argon2id, Version::V0x13, params)
        .hash_password_into_with_memory(code.entropy(), salt, kek.as_mut(), memory.0.as_mut_slice())
        .map_err(|_| SlotError::Random)?;
    Ok(XChaCha20Poly1305::new(kek.as_ref().into()))
}
fn bound(head: &[u8]) -> Vec<u8> { [b"harvest-slot2-1".as_slice(), head].concat() }

pub fn seal(id: &StoreId, key: &DataKey, code: &RecoveryCode) -> Result<Vec<u8>, SlotError> {
    let mut salt = [0u8; 16];
    let mut nonce = [0u8; 24];
    getrandom::fill(&mut salt).map_err(|_| SlotError::Random)?;
    getrandom::fill(&mut nonce).map_err(|_| SlotError::Random)?;
    let mut body = vec![VERSION];
    body.extend(id.0);
    for n in [M, T, P] { body.extend(n.to_be_bytes()); }
    body.extend(salt);
    let aad = bound(&body);
    let sealed = cipher(code, &salt)?.encrypt(XNonce::from_slice(&nonce), Payload { msg: key.expose(), aad: &aad }).map_err(|_| SlotError::Random)?;
    body.extend(nonce);
    body.extend(sealed);
    Ok(body)
}

/// What is visible without a code. Never runs Argon2, so a changed file cannot ask for huge memory.
pub fn inspect(body: &[u8]) -> Result<StoreId, SlotError> {
    match body.first() {
        Some(&VERSION) => {}
        Some(&v) if v > VERSION => return Err(SlotError::Newer(v)),
        _ => return Err(SlotError::Damaged),
    }
    let params = [M, T, P].map(u32::to_be_bytes).concat();
    if body.len() != LEN || body[17..29] != params[..] { return Err(SlotError::Damaged); }
    body[1..17].try_into().map(StoreId).map_err(|_| SlotError::Damaged)
}

pub fn open(body: &[u8], code: &RecoveryCode) -> Result<(StoreId, DataKey), SlotError> {
    let id = inspect(body)?;
    let (head, rest) = body.split_at(HEAD);
    let (nonce, sealed) = rest.split_at(24);
    let aad = bound(head);
    let plain = Zeroizing::new(cipher(code, &head[29..])?.decrypt(XNonce::from_slice(nonce), Payload { msg: sealed, aad: &aad }).map_err(|_| SlotError::WrongCode)?);
    let mut key = Zeroizing::new([0u8; 32]);
    if plain.len() != key.len() { return Err(SlotError::Damaged); }
    key.copy_from_slice(&plain);
    Ok((id, DataKey::from_bytes(*key)))
}
