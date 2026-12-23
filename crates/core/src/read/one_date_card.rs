//! `one-date-card`: each line has one `MM/DD` date (made), a description and an amount. Credits start
//! with `-`. Opening and closing dates are printed. Lines are grouped under section headings.
use super::{
    walk::{recognises, right, walk, Column, Dates, Kinds, LabelAt, List, Place},
    Draft, Kind, Label, Layout, Proof, Refusal, Rules,
};
use crate::rows::Row;

const HEADER: &[(&str, Option<Column>)] = &[
    ("Transaction", Some(Column::Made)),
    ("Merchant", Some(Column::Description)),
    ("Description", None),
    ("Amount", Some(Column::Amount)),
];
const LABELS: &[LabelAt] = &[
    right(Label::Account, "Account Number:"),
    right(Label::Opening, "Opening/Closing Date"),
    LabelAt { label: Label::Closing, words: "Opening/Closing Date", place: Place::Right, pick: 1 },
    right(Label::PreviousBalance, "Previous Balance"),
    right(Label::Total(Kind::PaymentOrCredit), "Payment, Credits"),
    right(Label::Total(Kind::Purchase), "Purchases"),
    right(Label::Total(Kind::CashAdvance), "Cash Advances"),
    right(Label::Total(Kind::BalanceTransfer), "Balance Transfers"),
    // As one layout's font encodes it.
    right(Label::Total(Kind::BalanceTransfer), "B`alance Transfers"),
    right(Label::Total(Kind::Fee), "Fees Charged"),
    right(Label::Total(Kind::Interest), "Interest Charged"),
    right(Label::NewBalance, "New Balance"),
];
const LIST: List = List {
    header: HEADER,
    recognise: &["ACCOUNT ACTIVITY", "Opening/Closing Date", "Previous Balance", "New Balance"],
    labels: LABELS,
    headings: &[
        ("PAYMENTS AND OTHER CREDITS", Kind::PaymentOrCredit),
        ("RETURNS AND OTHER CREDITS", Kind::PaymentOrCredit),
        ("PURCHASE", Kind::Purchase),
        ("PURCHASES AND REDEMPTIONS", Kind::Purchase),
        ("PURCHASES", Kind::Purchase),
        ("CASH ADVANCES", Kind::CashAdvance),
        ("BALANCE TRANSFERS", Kind::BalanceTransfer),
        ("FEES CHARGED", Kind::Fee),
        ("INTEREST CHARGED", Kind::Interest),
    ],
    ends: &["Totals Year-to-Date", "INTEREST CHARGES"],
    page_ends: &["Statement Date:"],
    card: Some("Card ending in"),
    sub_headings: &["ACCOUNT ACTIVITY"],
    fixed: &["TOTAL FEES FOR THIS PERIOD", "TOTAL INTEREST FOR THIS PERIOD"],
    aside: &["SHOP WITH POINTS ACTIVITY"],
    code: None,
    code_rest: "",
    indent: 2_500,
    total: None,
    year: None,
    marks: &["&"],
    dates: Dates::MonthDay,
    kinds: Kinds::Terms {
        payment: &["PAYMENT", "PMT", "THANK"],
        fee: &["FEE", "FEES"],
        interest: &["INTEREST CHARGE"],
        combined: true,
        account_first: false,
    },
    offset: 600,
    description_lead: 8_000,
    amount_lead: 4_000,
};
const REQUIRED: &[Label] = &[
    Label::PreviousBalance,
    Label::NewBalance,
    Label::Opening,
    Label::Closing,
    Label::Account,
    Label::Total(Kind::Purchase),
    Label::Total(Kind::CashAdvance),
    Label::Total(Kind::BalanceTransfer),
    Label::Total(Kind::Fee),
    Label::Total(Kind::Interest),
    Label::Total(Kind::PaymentOrCredit),
];

pub(super) struct OneDateCard;

impl Layout for OneDateCard {
    fn id(&self) -> &'static str {
        "one-date-card"
    }
    fn rules(&self) -> Rules {
        Rules { proof: Proof::Balanced, required: REQUIRED, signed_totals: true }
    }
    fn recognises(&self, pages: &[Vec<Row>]) -> bool {
        recognises(&LIST, pages)
    }
    fn read(&self, pages: &[Vec<Row>]) -> Result<Draft, Refusal> {
        walk(&LIST, pages)
    }
}
