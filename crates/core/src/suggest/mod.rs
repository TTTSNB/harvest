//! Suggests business or personal for a charge, from his own past answers at the same merchant.

#[cfg_attr(not(test), allow(dead_code))]
mod prior;
#[cfg_attr(not(test), allow(dead_code))]
mod tail;
mod text;
pub use text::merchant_key;
