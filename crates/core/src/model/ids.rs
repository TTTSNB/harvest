//! Id types over checked IRIs. `parse` is the only way in from the screen. Nothing here prints a value.
use super::vocab::ID;
use oxigraph::model::NamedNode;
use std::{fmt, sync::Arc};

fn hex(text: &str, length: usize) -> bool {
    text.len() == length && text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `r/<32 hex>/l/<n>`, `n` from 1 without a leading zero.
fn line_form(rest: &str) -> bool {
    rest.split_once("/l/").is_some_and(|(reading, n)| {
        hex(reading, 32) && (1..=9).contains(&n.len()) && !n.starts_with('0') && n.bytes().all(|b| b.is_ascii_digit())
    })
}

macro_rules! id {
    ($name:ident, $prefix:literal, $rest:expr) => {
        #[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub struct $name(Arc<str>);
        impl $name {
            pub fn as_str(&self) -> &str {
                &self.0
            }
            pub fn parse(text: &str) -> Option<Self> {
                let rest = text.strip_prefix(ID)?.strip_prefix($prefix)?;
                let form: fn(&str) -> bool = $rest;
                form(rest).then(|| $name(text.into()))
            }
            #[allow(dead_code)] // not every id is looked up yet
            pub(crate) fn node(&self) -> NamedNode {
                NamedNode::new_unchecked(&*self.0)
            }
        }
        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str(concat!(stringify!($name), "(..)"))
            }
        }
    };
}

id!(DocumentId, "d/", |r| hex(r, 64));
id!(ReadingId, "r/", |r| hex(r, 32));
id!(LineId, "r/", line_form);
id!(AccountId, "a/", |r| hex(r, 32));
id!(CategoryId, "c/", |r| hex(r, 32));
id!(TransactionId, "t/", |r| hex(r, 32));
id!(AnswerId, "x/", |r| hex(r, 32));
id!(ClickId, "k/", |r| hex(r, 32));
id!(EntityId, "e/", |r| hex(r, 32));

pub(crate) fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl DocumentId {
    /// The document is the file's bytes: the same file again is the same document.
    pub fn of(sha256: &[u8; 32]) -> DocumentId {
        DocumentId(format!("{ID}d/{}", to_hex(sha256)).into())
    }
}
