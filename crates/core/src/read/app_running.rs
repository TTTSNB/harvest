//! `app-running`: a payment app's activity with a running balance for each currency. He picks the
//! columns, so there are three sets of money cells and any other column may stand beside them.
use super::{
    export::{Columns, Dates, Form, Sheet, Word},
    Proof,
};

pub(super) const SHEET: Sheet = Sheet {
    id: "app-running",
    proof: Proof::Running,
    needed: &["Date", "Time", "TimeZone", "Name", "Type", "Status", "Currency", "Balance"],
    width: None,
    money: &[
        Columns { amount: "Gross", fee: Some("Fee"), net: Some("Net"), without: &[] },
        Columns { amount: "Amount", fee: Some("Fees"), net: Some("Total"), without: &[] },
        Columns { amount: "Amount", fee: None, net: None, without: &["Gross", "Fee", "Net", "Fees", "Total"] },
    ],
    amount: Form::Plain,
    fee: Some(Form::Plain),
    net: Some(Form::Plain),
    balance: Some(Form::Plain),
    dates: Dates::Slashed,
    date: "Date",
    posted: None,
    reference: Some("Transaction ID"),
    kind: Some("Type"),
    words: &[
        ("Mobile Payment", Word::Payment),
        ("General Payment", Word::Payment),
        ("Express Checkout Payment", Word::Payment),
        ("Website Payment", Word::Payment),
        ("PreApproved Payment Bill User Payment", Word::Payment),
        ("Mass Pay Payment", Word::Payment),
        ("Payment Refund", Word::Payment),
        ("General Card Deposit", Word::Transfer),
        ("General Withdrawal", Word::Transfer),
        ("Bank Deposit to…", Word::Transfer),
        ("Account Hold for Open Authorization", Word::Hold),
        ("Reversal of General Account Hold", Word::Hold),
        ("General Currency Conversion", Word::Conversion),
    ],
    status: Some(("Status", &["Completed", "Pending"])),
    currency: Some("Currency"),
    account: None,
    describe: &["Name", "Item Title", "Type"],
    first_only: false,
};
