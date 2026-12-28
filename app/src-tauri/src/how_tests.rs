//! H5 of docs/specs/W3-help.md: every sentence of "How it works" (`app/src/screens/help/how.json`) rests on a
//! place in the code, and a change there fails the test that names the sentence. Each `match` below has no
//! catch-all, so a new kind of file, proof, step or suggestion does not compile until somebody has read the
//! sentence again. Every name and amount is invented.
use crate::intake::read::{reader_for, With};
use harvest_core::{
    file::{
        history::{Side, Suggestion},
        ledger::{Step, LEARNED_MAY_START},
    },
    kind,
    read::{book, Proof, FORMS_READ},
};
use serde::Deserialize;
use std::collections::BTreeSet;

const HOW: &str = include_str!("../../src/screens/help/how.json");
const MESSAGES: &str = include_str!("../../src/messages.ts");
const UPDATE_MESSAGES: &str = include_str!("../../src/updateMessages.ts");

#[derive(Deserialize)]
struct Question { id: String, question: String, answer: String }
#[derive(Deserialize)]
struct Sorted { key: String, says: String }
#[derive(Deserialize)]
struct How { questions: Vec<Question>, sorting: Vec<Sorted> }

fn how() -> How { serde_json::from_str(HOW).expect("how.json") }
fn said(id: &str) -> String { how().questions.into_iter().find(|q| q.id == id).unwrap_or_else(|| panic!("no sentence `{id}`")).answer }

/// One sentence of the page. A sentence in the file with no value here, and a value here with no sentence, both fail.
#[derive(Debug, Clone, Copy)]
enum Id { Online, Reads, Books, NotYet, Checks, Files, Suggests, Never, Inbox, Check, Export, Where, Network, Ai }
const ALL: [Id; 14] = [Id::Online, Id::Reads, Id::Books, Id::NotYet, Id::Checks, Id::Files, Id::Suggests, Id::Never, Id::Inbox, Id::Check, Id::Export, Id::Where, Id::Network, Id::Ai];
fn name(id: Id) -> &'static str {
    match id {
        Id::Online => "online", Id::Reads => "reads", Id::Books => "books", Id::NotYet => "not_yet", Id::Checks => "checks", Id::Files => "files",
        Id::Suggests => "suggests", Id::Never => "never", Id::Inbox => "inbox", Id::Check => "check", Id::Export => "export", Id::Where => "where",
        Id::Network => "network", Id::Ai => "ai",
    }
}

/// Fails with the sentence, so that whoever changed the code reads it again.
fn holds(id: Id, what: &str, ok: bool) {
    assert!(ok, "How it works, `{}`: «{}» is no longer true: {what}", name(id), said(name(id)));
}

/// Would fail if the file had a sentence nothing here checks, or the other way round, or one twice.
#[test]
fn the_page_says_exactly_what_is_checked() {
    let ids: Vec<String> = how().questions.into_iter().map(|q| q.id).collect();
    let checked: Vec<&str> = ALL.iter().map(|id| name(*id)).collect();
    assert_eq!(ids, checked);
    assert!(how().questions.iter().all(|q| !q.question.is_empty() && (q.id == "files" || !q.answer.is_empty())));
}

/// "Is HARVEST a chatbot?" Would fail if a network crate came into the core, if the app got one of its own, or if the updater could reach a host but GitHub.
#[test]
fn online_nothing_leaves_but_the_update_check() {
    let id = Id::Online;
    let script = include_str!("../../../tools/network_crates.sh");
    for line in ["check harvest-core ''", "check harvest-app 'native-tls schannel ureq'", "check harvest-update 'native-tls schannel ureq'"] {
        holds(id, &format!("tools/network_crates.sh no longer says `{line}`"), script.contains(line));
    }
    let hosts = harvest_update::fetch::GITHUB.hosts;
    holds(id, "the updater may reach a host that is not GitHub's", hosts == ["github.com", ".githubusercontent.com"]);
    for (file, toml) in [("the app", include_str!("../Cargo.toml")), ("the core", include_str!("../../../crates/core/Cargo.toml"))] {
        for crate_ in ["ureq", "reqwest", "hyper", "attohttpc", "curl", "isahc", "minreq", "surf", "native-tls", "rustls", "tungstenite", "openssl"] {
            let held = toml.lines().any(|l| l.split(['=', ' ']).next() == Some(crate_));
            holds(id, &format!("{file} holds the network crate {crate_}"), !held);
        }
    }
}

/// "What does it read?" Would fail if a reader took another kind of file, or a layout were added or taken away.
#[test]
fn reads_card_statements_and_lists() {
    let id = Id::Reads;
    for (media, with) in [("application/pdf", With::Pdf), ("text/csv", With::Table)] {
        holds(id, &format!("{media} is no longer read by {with:?}"), reader_for(media) == Some(with));
    }
    // The match is the point: a new reader does not compile until this has been read.
    let kinds = |with: With| match with { With::Pdf => "PDF", With::Table => "CSV", With::Book => "workbook" };
    holds(id, "the kinds of reader changed", [With::Pdf, With::Table, With::Book].map(kinds) == ["PDF", "CSV", "workbook"]);
    let pdf = include_str!("../../../crates/core/src/read/mod.rs");
    holds(id, "the PDF layouts are not three card layouts any more", pdf.contains("const LAYOUTS: [&dyn Layout; 3] =") && pdf.contains("[&two_date_card::TwoDateCard, &one_date_card::OneDateCard, &card_year_report::CardYearReport]"));
    let lists = include_str!("../../../crates/core/src/read/export.rs");
    holds(id, "the lists are not those of a bank, a card and payment apps any more", lists.contains("[&app_month::SHEET, &app_running::SHEET, &app_list::SHEET, &bank_list::SHEET, &card_list::SHEET, &pay_list::SHEET]"));
}

/// "What does it do with my workbooks of past years?" Would fail if workbooks went to another reader, or an old one were no longer told to be saved again.
#[test]
fn books_teach_labels_and_count_nothing() {
    let id = Id::Books;
    holds(id, "an .xlsx is not read as a workbook", reader_for(kind::WORKBOOK) == Some(With::Book));
    holds(id, "an old Office file is not met by the workbook reader", reader_for(kind::OLD_OFFICE) == Some(With::Book));
    holds(id, "an old file is no longer named", book::Outcome::Old.name() == "old-workbook");
    holds(id, "Documents no longer says that no amount of a past workbook is counted", MESSAGES.contains("past_workbook: 'A workbook of a past year. HARVEST learns from it which shops you filed. No amount in it is counted.'"));
    holds(id, "Documents no longer tells him to save an old file again as .xlsx", MESSAGES.contains("old_workbook: 'This is an old Office file or one with a password. If it is a spreadsheet: open it in Excel, choose Save As, \"Excel Workbook (.xlsx)\""));
}

/// "What can it not read?" Would fail if forms or invoices were read (`FORMS_READ`), if a picture got a reader, or if another PDF layout came.
#[test]
fn not_yet_is_stored_and_not_read() {
    let id = Id::NotYet;
    holds(id, "forms are read now: the first reader of them turns FORMS_READ", !FORMS_READ);
    for bytes in [&b"\xff\xd8\xff\xe0jpeg"[..], &b"\x89PNG\r\n\x1a\nrest"[..]] {
        let found = kind::of(bytes);
        holds(id, &format!("{} is no longer only stored", found.media_type), found.class == kind::Class::Later && reader_for(found.media_type).is_none());
    }
    let pdf = include_str!("../../../crates/core/src/read/mod.rs");
    holds(id, "a PDF layout beyond the three of cards was added: bank statements may be read now", pdf.contains("const LAYOUTS: [&dyn Layout; 3] ="));
    holds(id, "Documents no longer says that such a file is stored safely", MESSAGES.contains("not_readable: 'Stored safely. HARVEST does not know this kind of file.'"));
}

/// "How does it know it read a statement right?" Would fail if a kind of proof were added, or if a list without a total were counted without his word.
#[test]
fn checks_add_up_or_wait_for_his_word() {
    let id = Id::Checks;
    let by = |proof: Proof| match proof {
        Proof::Balanced | Proof::Running | Proof::TotalOnly => "what is printed",
        Proof::Listed => "his word",
    };
    holds(id, "the proofs changed", [Proof::Balanced, Proof::Running, Proof::TotalOnly, Proof::Listed].map(by) == ["what is printed", "what is printed", "what is printed", "his word"]);
    let build = include_str!("../../../crates/core/src/model/build.rs");
    holds(id, "a list without a total no longer needs his word", build.contains("a list without a total needs his word that it is complete"));
    holds(id, "a statement that does not add up is no longer said to be not counted", MESSAGES.contains("does_not_add_up: 'Not counted."));
    let proof = include_str!("../../../crates/core/src/read/prove.rs");
    holds(id, "the proof of a statement tolerates a difference", proof.contains("No absolute values, no tolerance"));
}

/// "What does it sort by itself?" Would fail if a step of the ledger were added, or if one of the five lines had no step.
#[test]
fn files_one_line_for_each_step() {
    let id = Id::Files;
    // No catch-all: a new step does not compile until a line is written for it, or none is.
    let line = |step: &Step| match step {
        Step::Filed(_) => Some("filed"),
        Step::Always(_) => Some("always"),
        Step::Account(_) => Some("account"),
        Step::Pair(_) | Step::Route(_) | Step::Paper => Some("moved"),
        Step::Nothing => Some("nothing"),
        Step::Learned(..) => None,
    };
    holds(id, "nothing is said of Nothing", line(&Step::Nothing) == Some("nothing") && line(&Step::Paper) == Some("moved"));
    holds(id, "HARVEST may file from what it learned now (`LEARNED_MAY_START`): say so, with its limit", !LEARNED_MAY_START);
    // In the order the ledger takes them (`Ledger::place`): paired money, his filing, the account, his rule, the rest.
    let keys: Vec<String> = how().sorting.iter().map(|s| s.key.clone()).collect();
    holds(id, "the lines of the page are not the steps of the ledger, in its order", keys == ["moved", "filed", "account", "always", "nothing"]);
    holds(id, "a line is empty", how().sorting.iter().all(|s| !s.says.is_empty()));
}

/// "Does it make suggestions?" Would fail if a suggestion were filed without his word, or looked beyond his own past.
#[test]
fn suggests_from_his_own_past_and_files_nothing() {
    let id = Id::Suggests;
    let offers = |s: &Suggestion| match s {
        Suggestion::Usual { .. } | Suggestion::Once { .. } => true,
        Suggestion::NoSuggestion(_) | Suggestion::New => false,
    };
    let usual = Suggestion::Usual { side: Side::Personal, times: 3 };
    holds(id, "the kinds of suggestion changed", offers(&usual) && usual.offer().is_some() && !offers(&Suggestion::New) && Suggestion::New.offer().is_none());
    holds(id, "HARVEST files by a suggestion without his accepting it (`LEARNED_MAY_START`)", !LEARNED_MAY_START);
    let history = include_str!("../../../crates/core/tests/history.rs");
    holds(id, "the test that past workbooks only suggest is gone", history.contains("fn past_workbook_rows_suggest_and_nothing_else"));
    let suggest = include_str!("../../../crates/core/tests/suggest.rs");
    holds(id, "the test that an accepted suggestion alone never files is gone", suggest.contains("fn accepted_suggestions_alone_never_file"));
    let ledger = include_str!("../../../crates/core/src/file/history.rs");
    holds(id, "a suggestion is looked up by more than his filings and past workbooks", ledger.contains("pub fn suggested(c: &Seen, of_merchant: &[Filed], past: &[Past]) -> Suggestion"));
}

/// "What does it never do?" Would fail if the watched folder could be written to, or something could leave but the update check.
#[test]
fn never_touches_drive_and_never_sends() {
    let id = Id::Never;
    for (file, source) in [("take.rs", include_str!("intake/take.rs")), ("listing.rs", include_str!("intake/listing.rs"))] {
        for call in ["remove_file", "fs::rename", "fs::write", "to_bin", "File::create", "remove_dir"] {
            holds(id, &format!("intake/{file} calls {call}: it may change the Drive folder"), !source.contains(call));
        }
    }
    let emptying = include_str!("intake/emptying.rs");
    holds(id, "the Drive folder is no longer barred from the Recycle Bin", emptying.contains("barred.extend(watched)"));
    holds(id, "the Recycle Bin takes files that are not of the inbox", emptying.contains("seen.folder(Folder::Inbox)") && !emptying.contains("folder(Folder::Watched)"));
    holds(id, "an uncounted statement is not said to be uncounted", MESSAGES.contains("does_not_add_up: 'Not counted."));
    let commands = include_str!("main.rs");
    for send in ["export_send", "export_mail", "export_upload", "export_copy"] {
        holds(id, &format!("there is a command {send}"), !commands.contains(send));
    }
    makes_two_folders_and_nothing_else(id);
}

/// The source of a file of this program without its tests: from the `#[cfg(test)]` that stands before `mod tests`, on.
fn without_tests(source: &str) -> &str {
    let lines: Vec<&str> = source.lines().collect();
    let mut at = 0;
    for (n, line) in lines.iter().enumerate() {
        let next = lines[n + 1..].iter().find(|l| !l.trim_start().starts_with("#["));
        if line.trim() == "#[cfg(test)]" && next.is_some_and(|l| l.trim_start().starts_with("mod tests")) { return &source[..at]; }
        at += line.len() + 1;
    }
    source
}

/// Every source file of the program but its test files, as `(name below src, source without its tests)`.
fn program() -> Vec<(String, String)> {
    fn walk(dir: &std::path::Path, base: &std::path::Path, found: &mut Vec<(String, String)>) {
        for entry in std::fs::read_dir(dir).expect("src").flatten() {
            let path = entry.path();
            let name = path.strip_prefix(base).expect("below").to_string_lossy().replace('\\', "/");
            if path.is_dir() {
                walk(&path, base, found);
            } else if name.ends_with(".rs") && !name.ends_with("tests.rs") && !name.ends_with("fixture.rs") {
                found.push((name, without_tests(&std::fs::read_to_string(&path).expect("source")).to_owned()));
            }
        }
    }
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    walk(&base, &base, &mut found);
    found
}

/// "It makes these two folders only when you press Use my Google Drive." Would fail if a folder were made anywhere that is not listed, if the
/// code that makes his folders could take, change or remove a file, or if anything but the press could reach it.
fn makes_two_folders_and_nothing_else(id: Id) {
    let files = program();
    assert!(files.len() > 40 && files.iter().any(|(name, _)| name == "first/make.rs"), "the sources were not read");
    // Where a folder is made, and how often.
    let allowed = [("intake/engine.rs", 1), ("exporting/files.rs", 1), ("recycle.rs", 1), ("updates.rs", 2), ("first/make.rs", 1)];
    for (name, source) in &files {
        let made = source.matches("create_dir").count() + source.matches("DirBuilder").count();
        let wanted = allowed.iter().find(|(file, _)| file == name).map_or(0, |(_, n)| *n);
        holds(id, &format!("{name} makes {made} folders, and {wanted} are allowed"), made == wanted);
    }
    // The code of the first start touches his Drive for no other purpose.
    let calls = ["remove_", "rename", "write", "File::create", "create_dir_all"];
    for (name, source) in files.iter().filter(|(name, _)| name.starts_with("first/")) {
        for call in calls {
            holds(id, &format!("{name} holds {call}"), !source.contains(call));
        }
        holds(id, &format!("{name} reads the environment"), !source.contains("env::") && !source.contains("var_os"));
    }
    let find = |name: &str| files.iter().find(|(file, _)| file == name).map(|(_, source)| source.as_str()).expect(name);
    let make = find("first/make.rs");
    holds(id, "it is given anything but the two names", make.contains("Papers => \"HARVEST papers\"") && make.contains("Backup => \"HARVEST backup\"") && make.matches("fs::create_dir(path)").count() == 1);
    holds(id, "the folders are made by a function that is given a name", make.contains("pub(super) fn prepare(disk: &dyn Disk, place: &Path, plan: &DrivePlan, anyway: bool, stop: &AtomicBool)"));
    // It reaches no settings and no intake: a call that comes back late can change nothing but an empty folder.
    for reach in ["Intake", "settings::save", "change("] {
        holds(id, &format!("first/make.rs holds {reach}"), !make.contains(reach));
    }
    let makers: Vec<&str> = files.iter().filter(|(_, source)| source.contains("disk.make(") || source.contains("fn make(&self")).map(|(name, _)| name.as_str()).collect();
    holds(id, &format!("{makers:?} make a folder through the disk"), makers == ["first/make.rs"]);
    holds(id, "the disk and the real one are public beyond the first start", make.contains("pub(super) trait Disk") && make.contains("pub(super) struct Real;") && !make.contains("pub trait") && !make.contains("pub struct"));
    let callers: Vec<&str> = files.iter().filter(|(_, source)| source.contains("make::prepare(")).map(|(name, _)| name.as_str()).collect();
    holds(id, &format!("{callers:?} call what makes the folders"), callers == ["first/mod.rs"]);
    holds(id, "something but the press of Use my Google Drive reaches it", find("first/mod.rs").matches("pub fn use_drive(").count() == 1 && find("first_commands.rs").matches("use_drive(").count() == 1);
    // No stand-in for Google's app is in a release: the one that answers is the one that asks Windows.
    let stand_ins: Vec<&str> = files.iter().filter(|(_, source)| source.contains("impl Google for")).map(|(name, _)| name.as_str()).collect();
    holds(id, &format!("{stand_ins:?} stand in for Google's app in a release"), stand_ins == ["first/windows.rs"]);
    // One address, and the function that opens it is given none.
    let addresses = files.iter().map(|(_, source)| source.matches("\"https://support.google.com").count()).sum::<usize>();
    holds(id, "the program holds more or less than one address of Google", addresses == 1);
    holds(id, "the page of Google is opened with an address that is handed in", include_str!("webview.rs").contains("pub fn open_google_page() -> bool { shell_open(crate::first::GOOGLE_PAGE) }") && find("first_commands.rs").contains("pub async fn google_page() -> Result<Page, ()>"));
}

/// "Does it delete my files?" Would fail if the inbox were emptied without his tick.
#[test]
fn inbox_only_when_ticked() {
    let id = Id::Inbox;
    let settings = include_str!("intake/settings.rs");
    holds(id, "the tick is no longer off at first", settings.contains("assert!(!Settings::default().empty_inbox, \"nothing leaves a folder until he says so\")"));
    let emptying = include_str!("intake/emptying.rs");
    holds(id, "files leave the inbox without the tick", emptying.contains("if !settings.empty_inbox { return false; }"));
    holds(id, "files leave before they are backed up", emptying.contains("backup.holds(") && emptying.contains("Only a file whose"));
    holds(id, "files go somewhere but the Recycle Bin", include_str!("recycle.rs").contains("trash"));
}

/// "Can I check its work?" Would fail if the page of a payment lost its page or its row, or an answer lost its Undo.
#[test]
fn check_shows_the_page_and_takes_back() {
    let id = Id::Check;
    let detail = |what: &str, source: &str| holds(id, &format!("{what} is gone from the detail page"), !source.is_empty());
    detail("the page of a statement", include_str!("../../src/screens/detail/Page.tsx"));
    detail("the row of a list", include_str!("../../src/screens/detail/Sheet.tsx"));
    holds(id, "an answer no longer has its Undo", include_str!("../../src/screens/detail/History.tsx").contains("onUndo(entry)"));
}

/// "What does my accountant get?" Would fail if HARVEST sent the export itself.
#[test]
fn export_is_saved_on_this_pc() {
    let id = Id::Export;
    let commands = include_str!("main.rs");
    holds(id, "there is no command to start an export", commands.contains("export_commands::export_start"));
    holds(id, "there is no command to choose the folder on this PC", commands.contains("export_commands::export_folder"));
    holds(id, "the unsorted payments no longer stand there as not sorted", include_str!("../../src/screens/export/words.ts").contains("not sorted. Your accountant will get a list of"));
}

/// "Where are my records?" Would fail if the key were kept elsewhere, or the backup were not sealed.
#[test]
fn where_the_records_and_the_key_are() {
    let id = Id::Where;
    holds(id, "the key is no longer in the system's credential store", include_str!("os_store.rs").contains("the system credential store"));
    holds(id, "the backup is no longer of sealed files", include_str!("../../../crates/core/src/backup.rs").contains("the sealed documents"));
    holds(id, "Settings no longer says that the recovery sheet and the folder open everything", MESSAGES.contains("Your recovery sheet and this folder open everything on a new PC."));
}

/// "What goes over the internet?" Would fail if the update sentence of Updates changed, or what "turns off what it can" stands for (the crash reports, SmartScreen, the extensions, the window's features) were no longer turned off.
#[test]
fn network_is_the_update_check_and_what_microsoft_does() {
    let id = Id::Network;
    let github = said("network").split(" The Microsoft").next().unwrap_or_default().to_owned();
    holds(id, "the sentence about GitHub is not the one of Updates", UPDATE_MESSAGES.contains(&format!("github: '{github}'")));
    let webview = include_str!("webview.rs");
    holds(id, "the window's crash reports are no longer kept on this PC", webview.contains("set_is_custom_crash_reporting_enabled(true)"));
    holds(id, "the window's features are no longer turned down", webview.contains("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection"));
    // "HARVEST turns off what it can": the documented switch of SmartScreen, set on the window, and the other flags.
    holds(id, "the documented SmartScreen switch is no longer set to false", webview.contains("SetIsReputationCheckingRequired(false)"));
    holds(id, "the window no longer has the SmartScreen switch set", include_str!("main.rs").contains("webview::stop_reputation_checks"));
    holds(id, "the window's extensions are no longer off", webview.contains("set_are_browser_extensions_enabled(false)"));
    // "Your records are not sent there": the page can open no connection of its own. On the other systems it may reach the
    // program's own address of commands only; on Windows it reaches nothing, and its commands go by postMessage alone.
    let conf = include_str!("../tauri.conf.json");
    let windows_conf = include_str!("../tauri.windows.conf.json");
    holds(id, "the page's policy allows a connection that is not the program's own", conf.contains("connect-src ipc: https://ipc.localhost;") && conf.contains("connect-src ipc: https://ipc.localhost ws://localhost:1420;"));
    holds(id, "the page's policy still names the plain http address of the commands", !conf.contains("http://ipc.localhost") && !windows_conf.contains("http://ipc.localhost"));
    holds(id, "on Windows the page's policy allows a request for a command (or any connection)", windows_conf.contains("connect-src 'none';") && !windows_conf.contains("ipc.localhost"));
    holds(id, "on Windows the development page's policy allows more than its own server", windows_conf.contains("connect-src ws://localhost:1420;") && windows_conf.matches("connect-src").count() == 2);
    // A request of the page that got past the program's own answer must meet TLS, and no program of his without a certificate
    // authority this PC trusts can finish that handshake: so the page is served over https, every certificate error is
    // cancelled (never allowed, never left to the default), and no flag lets one pass.
    let main = include_str!("main.rs");
    holds(id, "the window is no longer served over https", main.contains(".use_https_scheme(true)"));
    holds(id, "the window no longer cancels every certificate error", main.contains("webview::cancel_certificate_errors") && webview.contains("add_ServerCertificateErrorDetected") && webview.contains("SetAction(COREWEBVIEW2_SERVER_CERTIFICATE_ERROR_ACTION_CANCEL)"));
    holds(id, "a certificate error is allowed, or left to the default, somewhere", webview.matches("SERVER_CERTIFICATE_ERROR_ACTION_").count() == 1 && webview.matches("SetAction(").count() == 1);
    for source in [main, webview, include_str!("worker.rs"), include_str!("updates_app.rs")] {
        for word in ["ignore-certificate-errors", "allow-insecure-localhost", "ignore-ssl-errors", "ignore-urlfetcher-cert-requests", "test-type", "ALWAYS_ALLOW"] {
            holds(id, &format!("the program mentions `{word}`"), !source.contains(word));
        }
    }
    for source in [main, include_str!("worker.rs"), include_str!("updates_app.rs")] {
        holds(id, "a certificate error is handled outside webview.rs", !source.contains("ServerCertificateErrorDetected"));
    }
    // Every window the program builds has the switch: the sources are read, so that a second window cannot be added without it.
    let mut builders = 0;
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/src")).expect("src").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.ends_with(".rs") || name.ends_with("_tests.rs") || name == "how_tests.rs" {
            continue;
        }
        let source = std::fs::read_to_string(entry.path()).expect("source");
        let made = ["WebviewWindowBuilder::new(", "WebviewBuilder::new(", ".add_child("].iter().map(|w| source.matches(w).count()).sum::<usize>();
        // The count of a test inside main.rs is not a window: tests build none.
        holds(id, &format!("{name} builds {made} windows and sets the https switch {} times", source.matches(".use_https_scheme(true)").count()), source.matches(".use_https_scheme(true)").count() == made);
        builders += made;
    }
    holds(id, "no window is built", builders == 1);
    holds(id, "the window's arguments hold more than the three features turned off", webview.matches("set_additional_browser_arguments(").count() == 1 && webview.contains("set_additional_browser_arguments(\"--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection\".into())"));
    holds(id, "the sentence no longer says that HARVEST turns off what it can", said("network").contains(" HARVEST turns off what it can. Your records are not sent there."));
    holds(id, "HARVEST sends the report itself", include_str!("report.rs").contains("hand_over"));
}

/// "Is there any AI in it?" Would fail if a crate that runs models came into the lock file.
#[test]
fn ai_no_crate_runs_a_model() {
    let id = Id::Ai;
    let lock = include_str!("../../../Cargo.lock");
    let packages: BTreeSet<&str> = lock.lines().filter_map(|l| l.strip_prefix("name = \"")?.strip_suffix('"')).collect();
    assert!(packages.len() > 100, "the lock file was not read");
    for crate_ in [
        "candle-core", "candle-nn", "candle-transformers", "ort", "ort-sys", "burn", "tch", "torch-sys", "tract-onnx", "tract-core", "llama-cpp-2",
        "llama_cpp", "rust-bert", "onnxruntime", "tokenizers", "async-openai", "openai", "openai-api-rs", "rig-core", "ollama-rs", "mistralrs", "dfdx",
        "linfa", "smartcore", "whisper-rs", "genai", "anthropic",
    ] {
        holds(id, &format!("{crate_} is in the lock file"), !packages.contains(crate_));
    }
}
