//! `bank-list`: a bank account's list of date, description and amount.
use super::{
    export::{Columns, Dates, Form, Sheet},
    Proof,
};

pub(super) const SHEET: Sheet = Sheet {
    id: "bank-list",
    proof: Proof::Listed,
    needed: &["Transaction Date", "Transaction Description", "Amount"],
    width: Some(3),
    money: &[Columns { amount: "Amount", fee: None, net: None, without: &[] }],
    amount: Form::Short,
    fee: None,
    net: None,
    balance: None,
    dates: Dates::Iso,
    date: "Transaction Date",
    posted: None,
    reference: None,
    kind: None,
    words: &[],
    status: None,
    currency: None,
    account: None,
    describe: &["Transaction Description"],
    first_only: false,
};
