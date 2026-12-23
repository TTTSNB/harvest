//! The recovery code: eight words that stand for 80 random bits and an 8-bit check.
use crate::journal;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// The BIP-39 English list. Its first four letters identify every word.
const LIST: &str = include_str!("bip39-english.txt");

pub struct RecoveryCode(Zeroizing<[u8; 10]>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CodeError {
    #[error("the code is eight words, not {0}")]
    Count(usize),
    /// Counted from 1.
    #[error("word {0} is not on the list")]
    Word(usize),
    #[error("one of the words is wrong")]
    Checksum,
}

fn checksum(e: &[u8; 10]) -> u8 {
    Sha256::new().chain_update(b"harvest-recovery-1").chain_update(e).finalize()[0]
}
/// Where a typed word stands in the list: the whole word, or exactly its first four letters.
fn index(typed: &str) -> Option<usize> {
    LIST.lines().position(|w| w.eq_ignore_ascii_case(typed) || (typed.len() == 4 && w.get(..4).is_some_and(|s| s.eq_ignore_ascii_case(typed))))
}
/// Every character that is not an ASCII letter separates words.
fn tokens(typed: &str) -> impl Iterator<Item = &str> {
    typed.split(|c: char| !c.is_ascii_alphabetic()).filter(|t| !t.is_empty())
}

impl RecoveryCode {
    pub fn random() -> Result<Self, journal::Error> {
        let mut e = Zeroizing::new([0u8; 10]);
        getrandom::fill(e.as_mut()).map_err(|_| journal::Error::Random)?;
        Ok(RecoveryCode(e))
    }
    pub fn from_entropy(e: [u8; 10]) -> Self { RecoveryCode(Zeroizing::new(e)) }
    pub(crate) fn entropy(&self) -> &[u8; 10] { &self.0 }

    /// Lower case, as in the list.
    pub fn words(&self) -> [&'static str; 8] {
        let mut bytes = Zeroizing::new([0u8; 16]);
        bytes[5..15].copy_from_slice(self.0.as_ref());
        bytes[15] = checksum(&self.0);
        let n = Zeroizing::new(u128::from_be_bytes(*bytes));
        std::array::from_fn(|i| LIST.lines().nth((*n >> (77 - 11 * i)) as usize & 0x7ff).unwrap_or_default())
    }

    pub fn parse(typed: &str) -> Result<Self, CodeError> {
        let count = tokens(typed).count();
        if count != 8 { return Err(CodeError::Count(count)); }
        let mut n = Zeroizing::new(0u128);
        for (i, t) in tokens(typed).enumerate() {
            *n = (*n << 11) | index(t).ok_or(CodeError::Word(i + 1))? as u128;
        }
        let bytes = Zeroizing::new(n.to_be_bytes());
        let mut e = Zeroizing::new([0u8; 10]);
        e.copy_from_slice(&bytes[5..15]);
        if checksum(&e) != bytes[15] { return Err(CodeError::Checksum); }
        Ok(RecoveryCode(e))
    }

    /// Whether `typed` is exactly the two words of pair `pair` (1 to 4), in order.
    pub fn pair_matches(&self, pair: u8, typed: &str) -> bool {
        if !(1..=4).contains(&pair) || tokens(typed).count() != 2 { return false; }
        let words = self.words();
        let start = usize::from(pair - 1) * 2;
        tokens(typed).zip(&words[start..start + 2]).all(|(t, w)| index(t).is_some_and(|i| LIST.lines().nth(i) == Some(*w)))
    }
}
