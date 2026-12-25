//! The documents as the page lists them. This reads every file's record, so it is asked for only
//! when the list is shown, and made a part at a time: the queue never needs it.
use super::{engine::Intake, locked, read, settings::{Folder, Outcome}, Code};
use harvest_core::{model::{DocRow, State}, read::{Method, Proof}};
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// How many rows the worker makes in one job. All 400 at once take it 40 ms on a fast computer
/// and about 150 on his; a part is a tenth of that.
const PART: usize = 40;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DocumentRow {
    pub id: String,
    #[serde(serialize_with = "crate::filing::cut_paper")]
    pub name: String,
    /// Seconds since 1970.
    pub added: i64,
    /// The media type that the content shows.
    pub kind: String,
    pub code: Code,
    pub period: Option<[String; 2]>,
    pub lines: u32,
    pub account: Option<String>,
    /// He put its file back into the inbox after it was moved to the bin.
    pub put_back: bool,
    /// The inbox held it under more than one name, as far as that is known.
    pub copy: bool,
    /// Another file took its place: it is out, but not because he left it out.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub replaced: bool,
    /// The row of a table that keeps it out.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row: Option<u32>,
    /// Rows of a counted table that another paper shows too.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub known: Option<u32>,
    /// Rows of it that are not counted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aside: Option<u32>,
    /// Payments that were not final when the file was made.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pending: Option<u32>,
    /// What was checked, for a file that is counted.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub checked: Option<&'static str>,
}

fn code_of(row: &DocRow, missing: &HashSet<[u8; 32]>) -> Code {
    if missing.contains(&row.id.sha256()) { return Code::DocumentMissing; }
    match &row.state {
        State::In(_) => Code::Filed,
        State::Out(_) => Code::Out,
        State::Waiting if read::reader_for(&row.media_type).is_some() => Code::ToRead,
        State::Waiting => Code::Later,
        State::Refused { name, .. } if row.media_type == "text/csv" && of_a_table(name).is_some() => {
            of_a_table(name).unwrap_or(Code::NotReadable)
        }
        State::Refused { name, .. } => match name.as_str() {
            "not-proven" => Code::NotProven,
            "which-account" => Code::WhichAccount,
            "may-repeat" => Code::MayRepeat,
            "report-disagrees" => Code::ReportDisagrees,
            "replaces-statement" => Code::Replaces,
            "overlaps-statement" => Code::Overlaps,
            "locked" => Code::Locked,
            "damaged" => Code::DamagedFile,
            "resaved" => Code::Resaved,
            "old-workbook" => Code::OldWorkbook,
            "past-workbook" => Code::PastWorkbook,
            "blank-workbook" => Code::BlankWorkbook,
            "other-spreadsheet" => Code::OtherSpreadsheet,
            "workbook-too-large" => Code::WorkbookTooLarge,
            "own-export" => Code::OwnExport,
            "reader-stopped" => Code::ReaderStopped,
            // The reader knew what it was: a statement with a row, a day, an amount or a label it could not read.
            "missing-label" | "label-conflict" | "bad-date" | "date-outside-period" | "bad-amount" | "unread-row" | "overflow" | "no-rows"
            | "ambiguous-layout" | "cut-short" | "bad-table" | "unknown-word" => Code::StatementNotRead,
            "section-total" | "total" | "balance" | "row-sum" | "broken-chain" => Code::DoesNotAddUp,
            n if n.starts_with("rule-") => Code::Rule,
            _ => Code::NotReadable,
        },
    }
}

/// The words for why a table was not read; `None`: the words of any file.
fn of_a_table(name: &str) -> Option<Code> {
    Some(match name {
        "unknown-layout" | "ambiguous-layout" => Code::Export,
        "resaved" | "bad-date" => Code::Resaved,
        "cut-short" => Code::CutShort,
        "bad-table" | "bad-amount" | "unread-row" | "missing-label" => Code::BadRow,
        "unknown-word" => Code::UnknownWord,
        "row-sum" | "broken-chain" | "balance" => Code::TableSum,
        "no-rows" => Code::NoRows,
        "too-large" => Code::TableTooLarge,
        _ => return None,
    })
}

impl Intake {
    pub fn documents(&self) -> Vec<DocumentRow> {
        // The order first, then the rows a part at a time: an answer of his goes in between.
        let ids = self.shared.desk.his(|m| m.queue().into_iter().map(|d| d.id).collect::<Vec<_>>()).unwrap_or_default();
        let rows: Vec<(DocRow, bool)> = ids.chunks(PART).flat_map(|part| {
            let part = part.to_vec();
            self.shared.desk.his(move |m| m.rows_of(&part).into_iter().map(|row| { let replaced = m.replaced(&row.id); (row, replaced) }).collect::<Vec<_>>()).unwrap_or_default()
        }).collect();
        let missing = locked(&self.shared.missing).clone();
        let day = |d: harvest_core::read::Date| format!("{:04}-{:02}-{:02}", d.year, d.month, d.day);
        let (names, put_back) = {
            let seen = locked(&self.shared.seen);
            let inbox = seen.folder(Folder::Inbox).iter()
                .filter_map(|(path, file)| if let Outcome::Document(d) = file.outcome { Some((d, path)) } else { None });
            let names: HashSet<([u8; 32], &String)> = seen.binned.iter().map(|(path, d)| (*d, path)).chain(inbox).collect();
            let mut count: HashMap<[u8; 32], u32> = HashMap::new();
            for (d, _) in names { *count.entry(d).or_default() += 1; }
            (count, seen.put_back.clone())
        };
        rows.into_iter().map(|(row, replaced)| DocumentRow {
            code: code_of(&row, &missing),
            replaced,
            put_back: put_back.contains(&row.id.sha256()),
            copy: names.get(&row.id.sha256()).is_some_and(|n| *n > 1),
            id: row.id.as_str().to_owned(),
            name: row.name,
            added: row.added.0,
            kind: row.media_type,
            period: row.period.map(|[from, to]| [day(from), day(to)]),
            lines: row.lines,
            account: row.account.map(|a| a.as_str().to_owned()),
            row: row.at,
            known: row.known.filter(|_| row.method == Some(Method::Table)),
            aside: Some(row.aside).filter(|n| *n > 0),
            pending: row.pending.filter(|n| *n > 0),
            checked: row.proof.map(|p| match p {
                Proof::Balanced => "balanced",
                Proof::Running => "running",
                Proof::TotalOnly => "total",
                Proof::Listed => "listed",
            }),
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use harvest_core::model::ids::DocumentId;

    #[test]
    fn each_reason_a_file_was_set_aside_has_its_code() {
        let row = |name: &str| DocRow {
            id: DocumentId::of(&[1; 32]), name: String::new(), added: harvest_core::model::lit::Time(0), bytes: 1,
            media_type: "application/pdf".to_owned(), state: State::Refused { name: name.to_owned(), against: None },
            period: None, lines: 0, account: None, read_by: None,
            known: None, aside: 0, pending: None, method: None, proof: None, at: None,
        };
        for (name, code) in [
            ("which-account", Code::WhichAccount), ("may-repeat", Code::MayRepeat), ("report-disagrees", Code::ReportDisagrees),
            ("replaces-statement", Code::Replaces), ("overlaps-statement", Code::Overlaps), ("locked", Code::Locked),
            ("damaged", Code::DamagedFile), ("reader-stopped", Code::ReaderStopped), ("total", Code::DoesNotAddUp),
            ("section-total", Code::DoesNotAddUp), ("balance", Code::DoesNotAddUp), ("rule-one-fact", Code::Rule),
            ("unknown-layout", Code::NotReadable), ("no-text", Code::NotReadable), ("hidden-text", Code::NotReadable), ("too-large", Code::NotReadable),
            ("resaved", Code::Resaved), ("old-workbook", Code::OldWorkbook), ("past-workbook", Code::PastWorkbook),
            ("blank-workbook", Code::BlankWorkbook), ("other-spreadsheet", Code::OtherSpreadsheet), ("workbook-too-large", Code::WorkbookTooLarge),
            ("own-export", Code::OwnExport),
        ] {
            assert_eq!(code_of(&row(name), &HashSet::new()), code, "{name}");
        }
    }
    fn refused_row(name: &str, media: &str) -> DocRow {
        DocRow {
            id: DocumentId::of(&[1; 32]), name: String::new(), added: harvest_core::model::lit::Time(0), bytes: 1,
            media_type: media.to_owned(), state: State::Refused { name: name.to_owned(), against: None },
            period: None, lines: 0, account: None, read_by: None,
            known: None, aside: 0, pending: None, method: None, proof: None, at: None,
        }
    }

    /// Would fail if a PDF of a layout that was known, with a row or a day or an amount that could
    /// not be read, were still called a file of a kind HARVEST does not know (where the page says
    /// "Nothing to do, if it is a receipt"), or if one of a kind it does not know were called a statement.
    #[test]
    fn a_statement_that_failed_is_not_called_a_receipt() {
        use harvest_core::export::{open::group_of, Group};
        for name in ["unread-row", "bad-amount", "bad-date", "date-outside-period", "missing-label", "label-conflict", "overflow", "ambiguous-layout", "no-rows"] {
            let row = refused_row(name, "application/pdf");
            assert_eq!(code_of(&row, &HashSet::new()), Code::StatementNotRead, "{name}");
            assert_eq!(group_of(&row.state, &row.media_type), Group::NotCounted, "{name}: the export says it is not counted");
        }
        for name in ["unknown-layout", "no-text", "hidden-text", "too-large"] {
            let row = refused_row(name, "application/pdf");
            assert_eq!(code_of(&row, &HashSet::new()), Code::NotReadable, "{name}");
            assert_eq!(group_of(&row.state, &row.media_type), Group::NotRead, "{name}");
        }
        // A table keeps its own words; what it has none for is a statement not read too.
        for (name, code) in [("date-outside-period", Code::StatementNotRead), ("label-conflict", Code::StatementNotRead), ("overflow", Code::StatementNotRead), ("unread-row", Code::BadRow), ("too-large", Code::TableTooLarge)] {
            assert_eq!(code_of(&refused_row(name, "text/csv"), &HashSet::new()), code, "{name}");
        }
    }

    /// Would fail if a name the core can store, for any kind of file, were left to the words "HARVEST
    /// does not know this kind of file" although the reader knew what the file was.
    #[test]
    fn every_stored_name_has_its_words() {
        for media in ["application/pdf", "text/csv", "application/zip", "image/jpeg"] {
            for name in every_stored_name() {
                let code = code_of(&refused_row(&name, media), &HashSet::new());
                if code == Code::NotReadable {
                    assert!(["unknown-layout", "no-text", "hidden-text", "too-large"].contains(&name.as_str()), "{name} as {media} says it is of an unknown kind");
                }
            }
        }
    }

    /// The words of the status column, as the page has them.
    fn statuses() -> std::collections::HashMap<String, String> {
        let words = include_str!("../../../src/messages.ts");
        let block = words.split("filed: 'Read'").nth(1).and_then(|b| b.split("} as Record").next()).expect("the status words");
        let mut out = std::collections::HashMap::from([("filed".to_owned(), "Read".to_owned())]);
        for pair in block.trim_start_matches(',').split(',') {
            let Some((key, label)) = pair.split_once(':') else { continue };
            out.insert(key.trim().to_owned(), label.trim().trim_matches('\'').to_owned());
        }
        out
    }

    /// Every name a refusal can be stored under, each variant of each kind once. The `match`es
    /// name every variant, so that a refusal that is new does not compile until it is here, and
    /// its group is looked at.
    fn every_stored_name() -> Vec<String> {
        use harvest_core::{model::Refused, pdf::PdfError, read::{book::Outcome, Refusal}, rows::Region};
        let at = Region { page: 1, left: 0, top: 0, right: 1, bottom: 1 };
        let readers = [
            Refusal::UnknownLayout, Refusal::AmbiguousLayout, Refusal::MissingLabel(harvest_core::read::Label::Closing), Refusal::LabelConflict(harvest_core::read::Label::Closing),
            Refusal::BadDate(at), Refusal::DateOutsidePeriod(at), Refusal::BadAmount(at), Refusal::UnreadRow(at), Refusal::SectionTotal(harvest_core::read::Kind::Purchase),
            Refusal::Total, Refusal::Balance, Refusal::Overflow, Refusal::NoRows, Refusal::CutShort, Refusal::BadTable(at), Refusal::Resaved, Refusal::TooLarge,
            Refusal::UnknownWord(at), Refusal::RowSum(at), Refusal::BrokenChain(at), Refusal::OwnExport,
        ];
        let reader = |r: &Refusal| match r {
            Refusal::UnknownLayout => 0, Refusal::AmbiguousLayout => 1, Refusal::MissingLabel(_) => 2, Refusal::LabelConflict(_) => 3, Refusal::BadDate(_) => 4,
            Refusal::DateOutsidePeriod(_) => 5, Refusal::BadAmount(_) => 6, Refusal::UnreadRow(_) => 7, Refusal::SectionTotal(_) => 8, Refusal::Total => 9,
            Refusal::Balance => 10, Refusal::Overflow => 11, Refusal::NoRows => 12, Refusal::CutShort => 13, Refusal::BadTable(_) => 14, Refusal::Resaved => 15,
            Refusal::TooLarge => 16, Refusal::UnknownWord(_) => 17, Refusal::RowSum(_) => 18, Refusal::BrokenChain(_) => 19, Refusal::OwnExport => 20,
        };
        assert_eq!(readers.iter().map(reader).collect::<std::collections::BTreeSet<_>>(), (0..21).collect());
        let pdfs = [PdfError::Damaged, PdfError::Locked, PdfError::TooLarge, PdfError::NoText, PdfError::HiddenText];
        let pdf = |e: &PdfError| match e { PdfError::Damaged => 0, PdfError::Locked => 1, PdfError::TooLarge => 2, PdfError::NoText => 3, PdfError::HiddenText => 4 };
        assert_eq!(pdfs.iter().map(pdf).collect::<std::collections::BTreeSet<_>>(), (0..5).collect());
        let books = [Outcome::Past, Outcome::Blank, Outcome::Other, Outcome::Old, Outcome::Damaged, Outcome::TooLarge];
        let book = |o: &Outcome| match o { Outcome::Past => 0, Outcome::Blank => 1, Outcome::Other => 2, Outcome::Old => 3, Outcome::Damaged => 4, Outcome::TooLarge => 5 };
        assert_eq!(books.iter().map(book).collect::<std::collections::BTreeSet<_>>(), (0..6).collect());
        let other = DocumentId::of(&[2; 32]);
        let mut all: Vec<Refused> = readers.into_iter().map(Refused::Reader).collect();
        all.extend(pdfs.into_iter().map(Refused::Pdf));
        all.extend(books.into_iter().map(Refused::Book));
        all.extend([
            Refused::WhichAccount, Refused::MayRepeat, Refused::ReportDisagrees, Refused::Replaces(other.clone()), Refused::Overlaps(other),
            Refused::Rule("OneFact"), Refused::Rule("TwoRowsOfOneDay"), Refused::Stopped, Refused::NotProven,
        ]);
        let kind = |r: &Refused| match r {
            Refused::Reader(_) => 0, Refused::Pdf(_) => 1, Refused::WhichAccount => 2, Refused::MayRepeat => 3, Refused::ReportDisagrees => 4, Refused::Replaces(_) => 5,
            Refused::Overlaps(_) => 6, Refused::Rule(_) => 7, Refused::Stopped => 8, Refused::NotProven => 9, Refused::Book(_) => 10,
        };
        assert_eq!(all.iter().map(kind).collect::<std::collections::BTreeSet<_>>(), (0..11).collect());
        all.iter().map(Refused::name).collect()
    }

    /// Would fail if a file the export puts in a group were shown on the Documents screen under
    /// another word: "Not counted", "Needs an answer", or what is neither, for each name the core
    /// can store, for a table and for a file of any other kind, and for what is not a refusal.
    #[test]
    fn groups_say_what_documents_says() {
        use harvest_core::export::{open::group_of, Group};
        let status = statuses();
        let names = every_stored_name();
        assert!(names.len() >= 40, "{} names", names.len());
        let row = |state: State, media: &str| DocRow {
            id: DocumentId::of(&[1; 32]), name: String::new(), added: harvest_core::model::lit::Time(0), bytes: 1,
            media_type: media.to_owned(), state, period: None, lines: 0, account: None, read_by: None,
            known: None, aside: 0, pending: None, method: None, proof: None, at: None,
        };
        let mut seen = std::collections::HashSet::new();
        for media in ["application/pdf", "text/csv", "application/zip", "image/jpeg"] {
            let mut states: Vec<State> = names.iter().map(|n| State::Refused { name: n.clone(), against: None }).collect();
            states.extend([State::Waiting, State::Out(harvest_core::model::ids::AnswerId::parse(&format!("{}x/{}", harvest_core::model::vocab::ID, "1".repeat(32))).expect("an id"))]);
            for state in states {
                let (code, group) = (code_of(&row(state.clone(), media), &HashSet::new()), group_of(&state, media));
                let key = serde_json::to_value(code).expect("a code").as_str().expect("a word").to_owned();
                let shown = status.get(&key).unwrap_or_else(|| panic!("the screen has no word for {key}")).as_str();
                let why = format!("{state:?} as {media}: the screen says {shown:?}");
                assert_eq!(group == Group::NotCounted, shown == "Not counted", "{why}");
                assert_eq!(matches!(group, Group::NeedsAnswer | Group::NotProven), shown == "Needs an answer", "{why}");
                assert_eq!(group == Group::Empty, code == Code::NoRows, "{why}");
                assert_eq!(group == Group::NotProven, matches!(&state, State::Refused { name, .. } if name == "not-proven"), "{why}");
                seen.insert(group_name(group));
            }
        }
        // Every group was seen for a refusal, and a file read is counted.
        assert_eq!(seen.len(), 5, "{seen:?}");
        assert_eq!(group_of(&State::In(harvest_core::model::ids::ReadingId::parse(&format!("{}r/{}", harvest_core::model::vocab::ID, "1".repeat(32))).expect("an id")), "application/pdf"), Group::Counted);
    }

    fn group_name(g: harvest_core::export::Group) -> &'static str {
        use harvest_core::export::Group;
        match g { Group::Counted => "counted", Group::NotCounted => "not counted", Group::NeedsAnswer => "needs an answer", Group::NotProven => "not proven", Group::Empty => "empty", Group::NotRead => "not read" }
    }
}
