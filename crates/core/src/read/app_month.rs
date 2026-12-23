//! `app-month`: one month of a payment app. Title rows, a row with the beginning balance, the
//! transactions, and a row with the ending balance. A fee is inside its total.
use super::{
    export::{Columns, Dates, Form, Sheet, Word},
    Proof,
};

pub(super) const SHEET: Sheet = Sheet {
    id: "app-month",
    proof: Proof::Balanced,
    needed: &[
        "",
        "ID",
        "Datetime",
        "Type",
        "Status",
        "Note",
        "From",
        "To",
        "Amount (total)",
        "Amount (tip)",
        "Amount (fee)",
        "Funding Source",
        "Destination",
        "Beginning Balance",
        "Ending Balance",
        "Statement Period … Fees",
        "Disclaimer",
    ],
    width: None,
    money: &[Columns { amount: "Amount (total)", fee: Some("Amount (fee)"), net: None, without: &[] }],
    amount: Form::Spaced,
    fee: Some(Form::Spaced),
    net: None,
    balance: Some(Form::Dollar),
    dates: Dates::IsoClock,
    date: "Datetime",
    posted: None,
    reference: Some("ID"),
    kind: Some("Type"),
    words: &[("Payment", Word::Payment), ("Standard Transfer", Word::Transfer), ("Instant Transfer", Word::Transfer)],
    status: Some(("Status", &["Complete", "Issued"])),
    currency: None,
    account: None,
    // By the sign and the kind of the row.
    describe: &[],
    first_only: false,
};
