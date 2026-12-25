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
            "reader-stopped" => Code::ReaderStopped,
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
        let rows: Vec<DocRow> = ids.chunks(PART).flat_map(|part| {
            let part = part.to_vec();
            self.shared.desk.his(move |m| m.rows_of(&part)).unwrap_or_default()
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
        rows.into_iter().map(|row| DocumentRow {
            code: code_of(&row, &missing),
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
            ("unknown-layout", Code::NotReadable), ("no-text", Code::NotReadable),
            ("resaved", Code::Resaved), ("old-workbook", Code::OldWorkbook), ("past-workbook", Code::PastWorkbook),
            ("blank-workbook", Code::BlankWorkbook), ("other-spreadsheet", Code::OtherSpreadsheet), ("workbook-too-large", Code::WorkbookTooLarge),
        ] {
            assert_eq!(code_of(&row(name), &HashSet::new()), code, "{name}");
        }
    }
}
