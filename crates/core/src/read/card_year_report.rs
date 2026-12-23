//! `card-year-report`: a yearly report. Each line has two full dates, a description and an amount. It
//! prints one total for everything and no balances.
use super::{
    walk::{recognises, right, walk, Column, Dates, Kinds, LabelAt, List},
    Draft, Label, Layout, Proof, Refusal, Rules,
};
use crate::rows::Row;

const HEADER: &[(&str, Option<Column>)] = &[
    ("Transaction", Some(Column::Made)),
    ("Date", None),
    ("Posted", Some(Column::Posted)),
    ("Date", None),
    ("Description", Some(Column::Description)),
    ("Amount", Some(Column::Amount)),
];
const LABELS: &[LabelAt] = &[
    right(Label::ReportTotal, "Total"),
];
const LIST: List = List {
    header: HEADER,
    recognise: &["Spending Report", "Spending By Category", "Total Amount"],
    labels: LABELS,
    headings: &[],
    ends: &[],
    page_ends: &[],
    card: Some("Card ending in"),
    sub_headings: &[],
    fixed: &[],
    aside: &[],
    aside_header: &[],
    code: None,
    code_rest: "",
    indent: 200,
    total: Some("Total"),
    year: Some("Spending Report"),
    marks: &[],
    dates: Dates::Written,
    kinds: Kinds::Sign,
    offset: 600,
    description_lead: 600,
    amount_lead: 4_000,
};

pub(super) struct CardYearReport;

impl Layout for CardYearReport {
    fn id(&self) -> &'static str {
        "card-year-report"
    }
    fn rules(&self) -> Rules {
        Rules { proof: Proof::TotalOnly, required: &[Label::ReportTotal], signed_totals: true }
    }
    fn recognises(&self, pages: &[Vec<Row>]) -> bool {
        recognises(&LIST, pages)
    }
    fn read(&self, pages: &[Vec<Row>]) -> Result<Draft, Refusal> {
        walk(&LIST, pages)
    }
}
