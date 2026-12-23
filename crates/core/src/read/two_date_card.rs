//! `two-date-card`: each line has two `MM/DD` dates (made, posted), an optional 17-character reference,
//! a description and an amount. Credits end in `-`. A merchant code may be printed below the line. The
//! closing date is printed.
use super::{
    walk::{recognises, right, walk, Column, Dates, Kinds, LabelAt, List},
    Draft, Kind, Label, Layout, Proof, Refusal, Rules,
};
use crate::rows::Row;

const HEADER: &[(&str, Option<Column>)] = &[
    ("TRANS", Some(Column::Made)),
    ("POST", Some(Column::Posted)),
    ("REFERENCE", Some(Column::Reference)),
    ("DESCRIPTION", Some(Column::Description)),
    ("AMOUNT", Some(Column::Amount)),
];
const LABELS: &[LabelAt] = &[
    right(Label::Account, "Account #"),
    right(Label::Closing, "Statement closing date"),
    right(Label::PreviousBalance, "Previous balance"),
    right(Label::Total(Kind::Payment), "Payment received on"),
    right(Label::Total(Kind::Payment), "Total payments received"),
    right(Label::Total(Kind::Credit), "Credits"),
    right(Label::Total(Kind::Purchase), "Purchases"),
    right(Label::Total(Kind::CashAdvance), "Cash advances"),
    right(Label::Total(Kind::Fee), "Late and overlimit fees"),
    right(Label::Total(Kind::Interest), "Finance charges"),
    right(Label::NewBalance, "New balance"),
];
const LIST: List = List {
    header: HEADER,
    recognise: &["Statement closing date", "Previous balance", "New balance"],
    labels: LABELS,
    headings: &[],
    ends: &["Your finance charges"],
    page_ends: &["(continued on next page)", "Account #"],
    card: Some("Card number:"),
    sub_headings: &["Your transactions"],
    fixed: &[],
    aside: &[],
    aside_header: &[],
    code: Some("MCC:"),
    code_rest: "MERCHANT ZIP:",
    indent: 200,
    total: Some("Total"),
    year: None,
    marks: &[],
    dates: Dates::MonthDay,
    kinds: Kinds::Terms {
        payment: &["PAYMENT", "PMT", "THANK"],
        fee: &["LATE FEE", "OVERLIMIT FEE"],
        interest: &["*FINANCE CHARGE*"],
        combined: false,
        account_first: true,
    },
    offset: 600,
    description_lead: 600,
    amount_lead: 4_000,
};
const REQUIRED: &[Label] = &[
    Label::PreviousBalance,
    Label::NewBalance,
    Label::Closing,
    Label::Account,
    Label::Total(Kind::Purchase),
    Label::Total(Kind::CashAdvance),
    Label::Total(Kind::Fee),
    Label::Total(Kind::Interest),
    Label::Total(Kind::Credit),
];

pub(super) struct TwoDateCard;

impl Layout for TwoDateCard {
    fn id(&self) -> &'static str {
        "two-date-card"
    }
    fn rules(&self) -> Rules {
        // Payment and credit totals are printed without a sign.
        Rules { proof: Proof::Balanced, required: REQUIRED, signed_totals: false }
    }
    fn recognises(&self, pages: &[Vec<Row>]) -> bool {
        recognises(&LIST, pages)
    }
    fn read(&self, pages: &[Vec<Row>]) -> Result<Draft, Refusal> {
        walk(&LIST, pages)
    }
}
