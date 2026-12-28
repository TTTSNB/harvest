//! The text of "Report a problem" and the one address it can open (docs/specs/W3-help.md part 1).
//!
//! The report is built from fixed words and numbers and nothing else: a screen or a code from the
//! page is looked up in a list and leaves no trace when it is not there. Nothing of his is cut out
//! of anything, so nothing of his can be left behind. Nothing here is logged.
use crate::worker::System;
use serde::{Deserialize, Serialize};

pub const SUBJECT: &str = "HARVEST problem report";

/// What the page says about where he is: only used to look something up.
#[derive(Debug, Clone, Deserialize)]
pub struct About { pub screen: String, pub code: Option<String> }

/// What the records say, when they are open.
#[derive(Debug, Clone)]
pub struct Records { pub backup: String, pub to_read: u32 }

impl Records {
    /// From the code and the count the status holds; a code that does not serialise as a word is none.
    pub fn new(backup: &impl Serialize, to_read: u32) -> Self {
        let backup = serde_json::to_value(backup).ok().and_then(|v| v.as_str().map(str::to_owned)).unwrap_or_default();
        Records { backup, to_read }
    }
}

/// This copy of HARVEST and the PC it runs on.
#[derive(Debug, Clone)]
pub struct Machine { pub version: String, pub system: System, pub number: Option<u32>, pub records: Option<Records> }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Code { ReportLong, ReportNoProgram }

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Text { pub address: Option<String>, pub subject: &'static str, pub text: String }

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Opened { #[serde(skip_serializing_if = "Option::is_none")] pub code: Option<Code> }

/// The longest `mailto:` handed over, in characters. Mail programs and Windows take about 2,000; this
/// leaves room, and the first text needs under 700 of it.
const LIMIT: usize = 1800;

/// The screens the page can name, with the words the report uses for them: the ids of `ScreenId`
/// and the ones that are not in the rail.
const SCREENS: &[(&str, &str)] = &[
    ("overview", "Overview"), ("documents", "Documents"), ("review", "Needs review"), ("transactions", "Transactions"),
    ("taxForms", "Tax forms"), ("reports", "Reports"), ("export", "Export for accountant"), ("settings", "Settings"),
    ("detail", "Transaction detail"), ("setup", "Set-up"), ("recover", "Recover"), ("restore", "Restore"),
    ("problem", "Problem"), ("updates", "Updates"), ("workbooks", "Your past workbooks"), ("help", "How it works"),
];

/// Every code of `worker`, `intake`, `filing`, `updates` and `exporting`: the words of the page's own messages,
/// which hold nothing of his. A test keeps this list equal to the five enums.
const CODES: &[&str] = &[
    "again_failed", "again_full", "again_not_now", "again_room", "again_waits", "also_changed", "also_changes", "app_name", "archive", "back_missing",
    "backup_failed", "backup_full", "backup_good", "backup_late", "backup_needed", "backup_no_sheet", "backup_none",
    "backup_not_found", "backup_place_missing", "backup_running", "bad_name", "bad_row", "bin_refused",
    "blank_workbook", "busy", "by_hand", "closed", "code_checksum", "code_count", "code_word", "copy_failed",
    "could_not_prepare", "counted_elsewhere", "cut_short", "damaged", "damaged_file", "day_not_possible",
    "days_reversed", "disk_full", "document_missing", "documents_missing", "does_not_add_up", "drive_slow",
    "drive_name_taken", "drive_no_answer", "drive_no_folder", "drive_other_backup", "drive_waiting", "earlier_gone", "empty", "empty_year", "export", "export_check", "export_fault", "export_full",
    "export_gone", "export_moved", "export_overlap", "export_place", "export_synced", "export_too_large", "fault",
    "file_question", "file_unread", "filed", "filed_but_moved", "filed_twice", "folder_missing", "gave_up",
    "gone_back", "google_link", "held", "in_use", "inbox_moved", "installer_blocked", "io", "key_not_saved", "later", "list_ends",
    "list_lost", "list_unread", "live_unread", "locked", "may_repeat", "mismatch", "missing", "name_blank",
    "name_long", "name_taken", "newer", "no_key_possible", "no_more_papers", "no_name", "no_paper", "no_rows",
    "no_way_back", "not_equal", "not_found", "not_genuine", "not_installed", "not_joined", "not_mine", "not_offered",
    "not_one_payment", "not_possible", "not_proven", "not_readable", "not_shown", "not_stored", "not_there",
    "nothing_chosen", "offline", "old_workbook", "other_party_perhaps", "other_spreadsheet", "out", "out_of_range",
    "overlaps", "own_export", "own_packet", "own_return", "part_stopped", "parted", "past_workbook", "paused",
    "pay_or_moved", "payee", "payee_long", "place_overlap", "place_synced", "place_unusable", "program", "question_changed",
    "read_newer", "reader_stopped", "reader_stuck", "reading_books", "reads_anew", "reason_long",
    "reason_needed", "records_fault", "records_gone", "records_held", "records_unread", "replaces", "report_disagrees",
    "resaved", "restored_live", "restored_missing", "restored_unread", "route", "rule", "rule_there",
    "rules_differ", "same_account", "same_days", "same_one", "same_shop", "settings_lost", "sheet_damaged",
    "sheet_wrong", "shortcut", "split_sum", "split_zero", "started", "started_over", "statement_not_read",
    "still_busy", "still_reading", "store_unavailable", "suggestion_changed", "table_sum", "table_too_large",
    "to_read", "too_big", "too_many_files", "turned", "two_of_a_year", "two_payments", "unavailable",
    "unknown_word", "unreadable", "updating", "waiting_answer", "waiting_paper", "watching", "went_back",
    "which_account", "which_payment", "which_source", "whose_account", "whose_card", "workbook_too_large",
    "wrong_code", "wrong_state", "year_out_of_range", "zero_amount",
];

/// The one address, put in when the program is built. Anything else than a plain address is none.
pub fn address() -> Option<&'static str> { option_env!("HARVEST_HELP_ADDRESS").filter(|a| plain(a)) }

/// One plain address: letters, digits and `._+-` before the `@`, dotted names after it. Nothing that
/// `mailto:` or a mail program could take for something else. `tools/release.py` and `release.yml` hold the same rule.
pub fn plain(address: &str) -> bool {
    let Some((local, domain)) = address.split_once('@') else { return false };
    let name = |part: &str| !part.is_empty() && part.len() <= 63 && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        && !part.starts_with('-') && !part.ends_with('-');
    let labels: Vec<&str> = domain.split('.').collect();
    let Some((end, names)) = labels.split_last() else { return false };
    (1..=64).contains(&local.len()) && local.bytes().all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
        && !names.is_empty() && names.iter().all(|l| name(l)) && (2..=24).contains(&end.len()) && end.bytes().all(|b| b.is_ascii_alphabetic())
}

/// The word of a list, or nothing: what is not exactly in it leaves no trace.
fn listed<'a>(list: &[&'a str], word: &str) -> Option<&'a str> { list.iter().copied().find(|w| *w == word) }

/// The lines HARVEST writes, from fixed words and numbers. `about` and `pc.records` are only looked up.
pub fn first_text(about: &About, pc: &Machine) -> String {
    let mut text = String::from("What happened:\n\n\n-- HARVEST wrote the lines below. They hold none of your amounts, names or file names. --\n");
    let version = Some(pc.version.as_str()).filter(|v| v.len() <= 32 && v.starts_with(|c: char| c.is_ascii_digit()) && v.bytes().all(|b| b.is_ascii_alphanumeric() || b".+-".contains(&b)));
    let system = match pc.system { System::Windows => "Windows", System::Macos => "macOS" };
    text.push_str("HARVEST");
    if let Some(version) = version {
        text.push(' ');
        text.push_str(version);
    }
    text.push_str(" on ");
    text.push_str(system);
    if let Some(number) = pc.number {
        text.push_str(&format!(", build {number}"));
    }
    text.push('\n');
    if let Some((_, name)) = SCREENS.iter().find(|(id, _)| *id == about.screen) {
        text.push_str(&format!("Screen: {name}\n"));
    }
    if let Some(code) = about.code.as_deref().and_then(|c| listed(CODES, c)) {
        text.push_str(&format!("Message: {code}\n"));
    }
    if let Some(records) = &pc.records {
        if let Some(code) = listed(CODES, &records.backup) {
            text.push_str(&format!("Backup: {code}\n"));
        }
        text.push_str(&format!("Files waiting to be read: {}\n", records.to_read));
    }
    text
}

/// A `mailto:` that carries exactly `text`, new lines as the two bytes mail programs expect. Everything
/// but letters, digits and `-._~` is percent-encoded, so nothing in a text can become part of the address or another field.
pub fn mail(address: &str, text: &str) -> Result<String, Code> {
    if !plain(address) {
        return Err(Code::ReportNoProgram);
    }
    let mut url = format!("mailto:{address}?subject=");
    encode(&mut url, SUBJECT);
    url.push_str("&body=");
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\r' | '\n' => {
                if c == '\r' && chars.peek() == Some(&'\n') {
                    chars.next();
                }
                url.push_str("%0D%0A");
            }
            c => encode(&mut url, c.encode_utf8(&mut [0; 4])),
        }
    }
    if url.len() > LIMIT { Err(Code::ReportLong) } else { Ok(url) }
}

fn encode(url: &mut String, part: &str) {
    for byte in part.bytes() {
        if byte.is_ascii_alphanumeric() || b"-._~".contains(&byte) {
            url.push(char::from(byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
}

/// What the page is told: the address only if it is a plain one.
pub fn text(about: &About, address: Option<&str>, pc: &Machine) -> Text {
    Text { address: address.filter(|a| plain(a)).map(str::to_owned), subject: SUBJECT, text: first_text(about, pc) }
}

/// Hands one `mailto:` made here to `hand_over`, which says whether the system took it. A text that is
/// too long and a missing address are said before anything is handed over.
pub fn open(address: Option<&str>, text: &str, hand_over: impl FnOnce(&str) -> bool) -> Opened {
    let code = match address.map_or(Err(Code::ReportNoProgram), |a| mail(a, text)) {
        Err(code) => Some(code),
        Ok(url) => (!hand_over(&url)).then_some(Code::ReportNoProgram),
    };
    Opened { code }
}

#[cfg(test)]
#[path = "report_tests.rs"]
mod tests;
