//! `app-list`: a payment app's list without balances. The fee has no sign and always lowers the net.
use super::{
    export::{Columns, Dates, Form, Sheet, Word},
    Proof,
};

pub(super) const SHEET: Sheet = Sheet {
    id: "app-list",
    proof: Proof::Listed,
    needed: &[
        "Date",
        "Transaction ID",
        "Transaction Type",
        "Currency",
        "Amount",
        "Fee",
        "Net Amount",
        "Status",
        "Notes",
        "Account",
    ],
    width: Some(14),
    money: &[Columns { amount: "Amount", fee: Some("Fee"), net: Some("Net Amount"), without: &[] }],
    amount: Form::Dollar,
    fee: Some(Form::Lowering),
    net: Some(Form::Dollar),
    balance: None,
    dates: Dates::IsoZone,
    date: "Date",
    posted: None,
    reference: Some("Transaction ID"),
    kind: Some("Transaction Type"),
    words: &[("P2P", Word::Payment), ("Account Notifications", Word::Payment), ("Withdrawal", Word::Transfer)],
    status: Some(("Status", &["COMPLETE"])),
    currency: Some("Currency"),
    account: Some("Account"),
    describe: &["Name of sender…", "Notes", "Transaction Type"],
    first_only: false,
};
