//! Records engine for HARVEST. No screen, network or clock access lives here.
pub mod backup;
pub mod cut;
pub mod docs;
pub mod export;
pub mod file;
pub mod graph;
pub mod journal;
pub mod kind;
pub mod model;
pub mod money;
pub mod pdf;
pub mod read;
pub mod rows;
pub mod recovery;
pub mod slot;
pub mod suggest;
pub mod sweep;
pub mod table;
pub mod vault;

/// Whether rows of past workbooks, with their amounts, can leave the core. Only the check on the
/// maintainer's Mac turns it on; a test of the app holds it false.
pub const HAS_CHECK: bool = cfg!(feature = "check");
