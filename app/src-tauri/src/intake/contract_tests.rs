//! C1: what the page is told, written by the real types to the files the page is tested with.
//! `HARVEST_WRITE_CONTRACT=1` rewrites them.
use super::{
    backups::Checked,
    engine::{label, BackupState, NotTaken, Place, SettingsView, Status},
    listing::DocumentRow,
    questions::{AccountChoice, Alike, Asked, Charge, Complete, Done, End, FileReply, ListFile, Question, Reply, LineReply, OnlyHere, OnlyOne},
    Code,
};
use crate::intake_commands::Or;
use serde::Serialize;
use std::{fs, path::Path};

fn contract(name: &str, made: impl Serialize) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/contract").join(name);
    let text = serde_json::to_string_pretty(&made).expect("serialises") + "\n";
    for part in ["/Users", "home", "C:", "\\\\", "Error"] {
        assert!(!text.contains(part), "{name} holds {part}");
    }
    if std::env::var_os("HARVEST_WRITE_CONTRACT").is_some_and(|v| v == "1") {
        fs::write(&path, &text).expect("writes the contract");
    }
    assert_eq!(fs::read_to_string(&path).unwrap_or_default(), text, "{name} differs from what the real types serialise");
}

#[test]
fn c1_the_contract_files_are_what_the_real_types_serialise() {
    let drive = label(Path::new("/home/someone/My Drive/HARVEST"));
    assert_eq!(drive, "My Drive \u{203a} HARVEST");
    let place = |label: &str, state, waiting| Place { label: label.to_owned(), state, waiting };
    let quiet = Status {
        found: 0, stored: 0, to_read: 0, read: 0, repeated: 0, changes: 0, adding: false, now: None, not_taken: vec![], questions: 0, workbooks: 0,
        inbox: place("Documents \u{203a} HARVEST Inbox", Code::Watching, 0), watched: None,
        backup: BackupState { label: None, code: Code::BackupNone, at: None, late: false, missing: 0, checked: None }, pause: None,
    };
    let refused = |name: &str, code| NotTaken { name: name.to_owned(), code, dismiss: None, folder: None };
    let codes = [
        Code::Empty, Code::TooBig, Code::Program, Code::Archive, Code::OwnPacket, Code::Shortcut, Code::GoogleLink, Code::InUse,
        Code::DiskFull, Code::Io, Code::BadName, Code::BinRefused, Code::Unreadable,
    ];
    let mut not_taken: Vec<NotTaken> = codes.iter().enumerate().map(|(n, c)| refused(&format!("invented {n}.bin"), *c)).collect();
    not_taken.push(NotTaken { dismiss: Some("00112233aabbccdd".to_owned()), folder: Some("invented folder".to_owned()), ..refused("invented gone.pdf", Code::NotFound) });
    let busy = Status {
        found: 400, stored: 390, to_read: 353, read: 37, repeated: 2, changes: 39, adding: true, now: Some("invented statement.pdf".to_owned()),
        not_taken,
        questions: 3, workbooks: 2, inbox: place("Documents \u{203a} HARVEST Inbox", Code::Watching, 1),
        watched: Some(place(&drive, Code::DriveWaiting, 2)),
        backup: BackupState { label: Some("Backups \u{203a} Stick".to_owned()), code: Code::BackupGood, at: Some(1_900_000_000), late: false, missing: 1, checked: Some(Checked { at: 1_900_000_100, mended: 2, damaged: true }) },
        pause: None,
    };
    let places = [Code::Watching, Code::Paused, Code::DriveWaiting, Code::DriveSlow, Code::FolderMissing, Code::TooManyFiles, Code::PartStopped];
    let backups = [
        Code::BackupNone, Code::BackupGood, Code::BackupRunning, Code::BackupLate, Code::BackupPlaceMissing, Code::BackupFull,
        Code::BackupNoSheet, Code::BackupFailed, Code::RecordsFault, Code::DocumentsMissing,
    ];
    let pauses = [Code::DiskFull, Code::Io, Code::ReaderStuck, Code::SettingsLost, Code::ListUnread, Code::ListLost, Code::PartStopped];
    let mut all = vec![quiet.clone(), busy];
    all.extend(places.map(|state| Status { watched: Some(place(&drive, state, 0)), ..quiet.clone() }));
    all.extend(backups.map(|code| Status { backup: BackupState { code, ..quiet.backup.clone() }, ..quiet.clone() }));
    all.extend(pauses.map(|code| Status { pause: Some(code), ..quiet.clone() }));
    contract("intake.json", all);

    let row = |n: u8, code, kind: &str| DocumentRow {
        id: format!("urn:harvest:document/{n:02}"), name: format!("invented {n}.pdf"), added: 1_900_000_000,
        kind: kind.to_owned(), code, period: None, lines: 0, account: None, put_back: false, copy: false, replaced: false, row: None,
        known: None, aside: None, pending: None, checked: None,
    };
    let stored = [
        Code::ToRead, Code::Later, Code::Export, Code::NotReadable, Code::DoesNotAddUp, Code::Rule, Code::Locked, Code::DamagedFile,
        Code::ReaderStopped, Code::DocumentMissing, Code::WhichAccount, Code::MayRepeat, Code::ReportDisagrees, Code::Replaces,
        Code::Overlaps, Code::Out, Code::StatementNotRead,
    ];
    let filed = DocumentRow {
        period: Some(["2025-02-21".to_owned(), "2025-03-20".to_owned()]), lines: 12, account: Some("urn:harvest:account/1".to_owned()), put_back: true, copy: true,
        known: Some(3), aside: Some(2), pending: Some(1), checked: Some("running"),
        ..row(0, Code::Filed, "application/pdf")
    };
    let mut rows = vec![filed];
    rows.extend(stored.iter().enumerate().map(|(n, c)| row(n as u8 + 1, *c, if *c == Code::Export { "text/csv" } else { "application/pdf" })));
    let tables = [
        Code::Export, Code::Resaved, Code::CutShort, Code::BadRow, Code::UnknownWord, Code::TableSum, Code::NoRows,
        Code::TableTooLarge, Code::NotProven,
    ];
    rows.extend(tables.iter().enumerate().map(|(n, c)| DocumentRow {
        name: format!("invented {n}.csv"), row: matches!(c, Code::BadRow | Code::UnknownWord | Code::TableSum).then_some(14),
        ..row(n as u8 + 20, *c, "text/csv")
    }));
    // A spreadsheet is a workbook of the new kind or the old; what it turned out to be has its words.
    let books = [Code::PastWorkbook, Code::BlankWorkbook, Code::OtherSpreadsheet, Code::OldWorkbook, Code::WorkbookTooLarge, Code::OwnExport, Code::ToRead];
    rows.extend(books.iter().enumerate().map(|(n, c)| DocumentRow {
        name: format!("invented {n}.xlsx"),
        ..row(n as u8 + 40, *c, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet")
    }));
    // A file that another took the place of is out too, but he did not leave it out.
    rows.push(DocumentRow { name: "invented replaced.pdf".to_owned(), replaced: true, ..row(60, Code::Out, "application/pdf") });
    contract("documents.json", rows);

    let settings = SettingsView { inbox: "Documents \u{203a} HARVEST Inbox".to_owned(), watched: None, paused: false, backup: None, empty_inbox: true, inbox_cloud: None, code: None };
    let chosen = SettingsView { watched: Some(drive.clone()), paused: true, backup: Some("Backups \u{203a} Stick".to_owned()), code: Some(Code::SettingsLost), ..settings.clone() };
    // An inbox he has in OneDrive, and Windows having moved Documents there after it was made.
    let cloud = SettingsView { inbox_cloud: Some("OneDrive"), code: Some(Code::InboxMoved), ..settings.clone() };
    let answered = |code| serde_json::json!({ "code": code });
    contract("settings.json", serde_json::json!({
        "settings": [settings, chosen, cloud],
        "refused": [answered(Code::PlaceOverlap), answered(Code::PlaceUnusable), answered(Code::NothingChosen), answered(Code::Started)],
        "asked": [Or::<SettingsView>::Asked { code: Code::PlaceSynced, service: "OneDrive" }, Or::<SettingsView>::Asked { code: Code::PlaceSynced, service: "Google Drive" }],
    }));

    let printed = || Some("INVENTED SHOP".to_owned());
    let charge = |n: u8| Charge { id: format!("urn:harvest:txn/{n}"), date: "2025-03-04".to_owned(), amount: "12.50".to_owned(), text: printed() };
    let asked = |line, held: Option<&str>| Asked { line, charge: held.map(str::to_owned), date: "2025-03-04".to_owned(), amount: "12.50".to_owned(), text: printed(), may_be: vec![charge(1)] };
    let question = |code, other: Option<&str>| Question {
        id: "urn:harvest:document/01".to_owned(), code, name: "invented.pdf".to_owned(), other: other.map(str::to_owned),
        ending: None, files: 1, accounts: None, lines: None, ask: "0123456789abcdef".to_owned(), other_id: None, batch: None, twin: None,
    };
    let questions = [
        Question {
            ending: Some("4417".to_owned()), files: 12,
            accounts: Some(vec![AccountChoice {
                id: "urn:harvest:account/1".to_owned(), ending: Some("1111".to_owned()), kind: Some("two-date-card".to_owned()),
                name: None, from: Some("2025-01-21".to_owned()), to: Some("2025-03-20".to_owned()),
            }]),
            ..question(Code::WhichAccount, None)
        },
        Question { lines: Some(vec![asked(Some(3), None), asked(None, Some("urn:harvest:txn/2"))]), ..question(Code::MayRepeat, None) },
        Question { lines: Some(vec![asked(Some(1), None)]), ..question(Code::ReportDisagrees, None) },
        question(Code::Replaces, Some("earlier.pdf")),
        question(Code::Overlaps, Some("earlier.pdf")),
    ];
    let end = |date: &str, text: &str, amount: &str| End { date: date.to_owned(), text: text.to_owned(), amount: amount.to_owned() };
    let listed = |n: u8| ListFile {
        id: format!("urn:harvest:document/{n:02}"), name: format!("invented {n}.csv"), ask: format!("00000000000000{n:02}"),
        complete: Some(Complete {
            rows: 139, out: "8410.20".to_owned(), into: "9000.00".to_owned(),
            first: end("2025-01-03", "RIVER HARDWARE", "12.00"), last: end("2025-12-20", "PRAIRIE GAS", "40.50"),
        }),
    };
    let account = |n: u8, kind: &str, ending: Option<&str>| AccountChoice {
        id: format!("urn:harvest:account/{n}"), ending: ending.map(str::to_owned), kind: Some(kind.to_owned()),
        name: None, from: Some("2025-01-03".to_owned()), to: Some("2025-12-20".to_owned()),
    };
    let mut questions = questions.to_vec();
    questions.push(Question {
        files: 2, accounts: Some(vec![account(1, "card-list", None)]),
        batch: Some(vec![listed(1), listed(2)]), ..question(Code::WhichAccount, None)
    });
    questions.push(Question { batch: Some(vec![listed(1)]), ..question(Code::NotProven, None) });
    questions.push(Question {
        id: "same:urn:harvest:account/1 urn:harvest:account/2".to_owned(),
        twin: Some(Box::new(Alike {
            files: vec!["invented.pdf".to_owned()], from: account(1, "card-list", Some("4417")), to: account(2, "two-date-card", Some("8820")),
            same: 18, rows: 19, examples: vec![[charge(1), charge(2)]],
            others: vec!["invented statement.pdf".to_owned()], moved: 2,
        })),
        ..question(Code::SameAccount, None)
    });
    let done = [
        Done::Click { click: Some("urn:harvest:click/1".to_owned()), changed: vec![] },
        Done::Click { click: None, changed: vec![] },
        Done::Refused { code: Code::WrongState },
        Done::Refused { code: Code::ReaderStuck },
        Done::Refused { code: Code::StillReading },
        Done::Partly { click: "urn:harvest:click/2".to_owned(), code: Code::DiskFull },
        Done::Joined {
            click: "urn:harvest:click/3".to_owned(), count: 6,
            only: vec![OnlyOne { date: "2025-03-04".to_owned(), amount: "12.50".to_owned(), text: printed(), file: "invented.csv".to_owned(), charge: "urn:harvest:txn/1".to_owned(), may_be: vec![] }],
        },
        Done::NotJoined { code: Code::SameDays, file: "invented.pdf".to_owned(), other: Some("invented statement.pdf".to_owned()) },
        Done::NotJoined { code: Code::ReadsAnew, file: "invented.csv".to_owned(), other: None },
        Done::Changed { code: Code::QuestionChanged, question: Box::new(question(Code::Replaces, Some("earlier.pdf"))) },
    ];
    let only = OnlyHere {
        only: vec![OnlyOne {
            date: "2025-03-04".to_owned(), amount: "-12.50".to_owned(), text: None, file: "invented.csv".to_owned(),
            charge: "urn:harvest:txn/1".to_owned(), may_be: vec![Charge { amount: "-13.00".to_owned(), ..charge(2) }],
        }],
        others: vec!["invented statement.pdf".to_owned()],
    };
    contract("questions.json", serde_json::json!({ "questions": questions, "done": done, "only": only }));

    // What the page sends.
    assert_eq!(serde_json::from_str::<Code>(r#""google_link""#).expect("reads"), Code::GoogleLink);
    let sent = |text: &str| serde_json::from_str::<Reply>(text).expect("reads");
    assert_eq!(sent(r#"{"account":"new"}"#), Reply::Account("new".to_owned()));
    assert_eq!(sent(r#"{"replace":false}"#), Reply::Replace(false));
    assert_eq!(sent(r#"{"one":null}"#), Reply::One(None));
    assert_eq!(sent(r#"{"same":true}"#), Reply::Same(true));
    let file = FileReply { id: "urn:harvest:document/01".to_owned(), ask: "0123".to_owned(), count: None };
    assert_eq!(
        sent(r#"{"files":{"account":null,"files":[{"id":"urn:harvest:document/01","ask":"0123","count":null}]}}"#),
        Reply::Files { account: None, files: vec![file] },
    );
    assert_eq!(sent(r#"{"lines":[{"line":1,"charge":null,"one":null}]}"#), Reply::Lines(vec![LineReply { line: Some(1), charge: None, one: None }]));
}
