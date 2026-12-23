//! `pay-list`: payments made through a service, as date, type, description and amount. A minus is
//! money he paid.
use super::{
    export::{Columns, Dates, Form, Sheet, Word},
    Proof,
};

pub(super) const SHEET: Sheet = Sheet {
    id: "pay-list",
    proof: Proof::Listed,
    needed: &["Date", "Type", "Description", "Amount"],
    width: Some(4),
    money: &[Columns { amount: "Amount", fee: None, net: None, without: &[] }],
    amount: Form::Micro,
    fee: None,
    net: None,
    balance: None,
    dates: Dates::Written,
    date: "Date",
    posted: None,
    reference: None,
    kind: Some("Type"),
    words: &[("Payment", Word::Payment)],
    status: None,
    currency: None,
    account: None,
    describe: &["Description", "Type"],
    first_only: true,
};
