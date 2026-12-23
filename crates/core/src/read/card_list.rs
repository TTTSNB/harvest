//! `card-list`: a card's list of charges, each with the day made and the day posted.
use super::{
    export::{Columns, Dates, Form, Sheet, Word},
    Kind, Proof,
};

pub(super) const SHEET: Sheet = Sheet {
    id: "card-list",
    proof: Proof::Listed,
    needed: &["Transaction Date", "Post Date", "Description", "Category", "Type", "Amount", "Memo"],
    width: Some(7),
    money: &[Columns { amount: "Amount", fee: None, net: None, without: &[] }],
    amount: Form::Plain,
    fee: None,
    net: None,
    balance: None,
    dates: Dates::Slashed,
    date: "Transaction Date",
    posted: Some("Post Date"),
    reference: None,
    kind: Some("Type"),
    words: &[
        ("Sale", Word::Is(Kind::Purchase)),
        ("Payment", Word::Is(Kind::Payment)),
        ("Return", Word::Is(Kind::Credit)),
        ("Fee", Word::Is(Kind::Fee)),
    ],
    status: None,
    currency: None,
    account: None,
    describe: &["Description", "Type"],
    first_only: true,
};
