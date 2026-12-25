//! H1 of docs/specs/W3-help.md. Every name, shop, amount and address here is invented.
use super::*;
use std::{cell::RefCell, fs, path::Path};

const ADDRESS: &str = "help@example.org";

fn pc() -> Machine {
    Machine { version: "0.1.4".to_owned(), system: System::Windows, number: Some(26100), records: Some(Records { backup: "backup_failed".to_owned(), to_read: 3 }) }
}
fn about(screen: &str, code: Option<&str>) -> About { About { screen: screen.to_owned(), code: code.map(str::to_owned) } }

/// What the page and the records could hold that is his, as his files, shops and paths have it.
const HIS: &[&str] = &[
    "Fieldway Market", "SignPost Ads", "Anna Example", "Dr. Anna Example-Rivera", "$823.01", "1,204.55", "-17.30",
    "C:\\Users\\Anna Example\\Documents\\Fieldway Market statement 2025-03.pdf", "/Volumes/Anna Example/Taxes/SignPost Ads.xlsx",
    "\\\\fileserver\\share\\Invented Bank Visa x-5678.pdf", "Invented Bank Visa ending 5678", "statement_2025_03 (1).pdf",
    "failed to open C:\\Users\\Anna Example\\HARVEST Inbox\\Fieldway Market.pdf: The system cannot find the file (os error 2)",
    "panicked at 'Fieldway Market: index out of bounds' src/intake/take.rs:88", "Anna's Café – Zürich 東京 😀", "line one\nline two\r\nline three",
    "NUL\0inside", "100% sure & more=1 #tag \"quoted\" 'single'", "ünïcödé Pâté Shop", "Rent to Bob Invented, unit 4B",
];
/// Words of the fixed text, which a private text must never be mistaken for.
const OURS: &[&str] = &["settings", "documents", "overview", "backup_failed", "tax_forms", "taxForms", "problem", "detail", "to_read", "io"];

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn pick<'a, T>(&mut self, of: &'a [T]) -> &'a T { &of[(self.next() % of.len() as u64) as usize] }
}

/// A text his files could make: pieces of his, glued to our words and to each other.
fn his_text(rng: &mut Rng) -> String {
    let mut out = String::new();
    for _ in 0..=(rng.next() % 4) {
        match rng.next() % 4 {
            0 => out.push_str(rng.pick(OURS)),
            1 => out.push_str(rng.pick(&[" ", "\n", "\t", ": ", "/", "\\", "\u{200b}", "\0"])),
            _ => out.push_str(rng.pick(HIS)),
        }
    }
    out
}

fn texts_of(about: &About) -> String { first_text(about, &pc()) }

/// The lines the report may be made of, whatever it is given.
fn allowed(line: &str) -> bool {
    let after = |start: &str| line.strip_prefix(start);
    let name = |n: &str| SCREENS.iter().any(|(_, name)| *name == n);
    let code = |c: &str| CODES.contains(&c);
    line.is_empty()
        || line == "What happened:"
        || line == "-- HARVEST wrote the lines below. They hold none of your amounts, names or file names. --"
        || line == "HARVEST 0.1.4 on Windows, build 26100"
        || after("Screen: ").is_some_and(name)
        || after("Message: ").is_some_and(code)
        || after("Backup: ").is_some_and(code)
        || after("Files waiting to be read: ").is_some_and(|n| n == "3")
}

// ---- the text ----

/// Would fail if anything but the lists, the version, the system and two numbers could come out.
#[test]
fn a_report_holds_only_its_lists() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for round in 0..4000 {
        let (screen, code) = (his_text(&mut rng), his_text(&mut rng));
        let given = about(&screen, (round % 5 != 0).then_some(code.as_str()));
        // The records and the version are fed his text too: they come from code, but the report must not trust that.
        let mut machine = pc();
        if round % 3 == 0 {
            machine.records = Some(Records { backup: his_text(&mut rng), to_read: 3 });
        }
        let text = first_text(&given, &machine);
        for line in text.lines() {
            assert!(allowed(line), "round {round}: {line:?} is not of the lists");
        }
        for private in HIS.iter().filter(|p| p.len() > 3) {
            assert!(!text.contains(private), "round {round}: {private:?} came out");
        }
        // The errors of failed steps and the name of the last screen, as they would be written.
        assert!(!text.contains("Fieldway") && !text.contains("Anna") && !text.contains("SignPost"), "round {round}");
        assert!(!text.chars().any(|c| c == '\0' || c == '\t' || c == '\r'));
    }
}

/// Would fail if a code were taken for another by its start, its end, its capitals or the spaces around it.
#[test]
fn a_code_counts_only_when_it_is_exactly_one_of_the_list() {
    for code in ["backup_failed ", " backup_failed", "BACKUP_FAILED", "backup_failed\n", "backup_faile", "backup_failed: C:\\Users\\Anna Example", "backup", "", "settings"] {
        assert!(!texts_of(&about("settings", Some(code))).contains("Message:"), "{code:?}");
    }
    for screen in ["Settings ", " settings", "SETTINGS", "settings\nFieldway Market", "", "Settings", "taxforms", "tax forms"] {
        assert!(!texts_of(&about(screen, None)).contains("Screen:"), "{screen:?}");
    }
}

/// The whole report, as he reads it. Would fail if a word or a line of it changed without somebody reading it again.
#[test]
fn one_whole_report() {
    let text = texts_of(&about("settings", Some("backup_failed")));
    let expected = "What happened:\n\n\n-- HARVEST wrote the lines below. They hold none of your amounts, names or file names. --\n\
HARVEST 0.1.4 on Windows, build 26100\nScreen: Settings\nMessage: backup_failed\nBackup: backup_failed\nFiles waiting to be read: 3\n";
    assert_eq!(text, expected);
}

/// Would fail if a line stood there with nothing behind it.
#[test]
fn what_is_not_known_leaves_its_line_out() {
    let mut machine = pc();
    machine.records = None;
    machine.number = None;
    machine.system = System::Macos;
    let text = first_text(&about("somewhere", Some("not a code")), &machine);
    assert!(text.ends_with("HARVEST 0.1.4 on macOS\n"), "{text}");
    for part in ["Screen:", "Message:", "Backup:", "waiting", "build"] {
        assert!(!text.contains(part), "{part}");
    }
    machine.version = "C:\\Users\\Anna".to_owned();
    assert!(first_text(&about("settings", None), &machine).contains("\nHARVEST on macOS\n"));
}

/// Would fail if the lists did not name every screen of the page and every code of the app: a
/// code left out is a report that cannot say what went wrong, one too many is one that never can be sent.
#[test]
fn the_lists_are_the_enums() {
    let names = |source: &str| -> std::collections::BTreeSet<String> {
        let body = source.split("pub enum Code {").nth(1).and_then(|rest| rest.split("\n}").next()).expect("the enum");
        let lines = body.lines().map(|l| l.split("//").next().unwrap_or_default());
        lines.flat_map(|l| l.split(',')).map(str::trim).filter(|n| !n.is_empty())
            .map(|name| name.char_indices().flat_map(|(at, c)| (c.is_ascii_uppercase() && at > 0).then_some('_').into_iter().chain([c.to_ascii_lowercase()])).collect())
            .collect()
    };
    let mut all = names(include_str!("worker.rs"));
    all.extend(names(include_str!("intake/mod.rs")));
    all.extend(names(include_str!("updates.rs")));
    all.extend(names(include_str!("filing/mod.rs")));
    all.extend(names(include_str!("exporting/mod.rs")));
    assert!(all.len() > 100);
    let listed: std::collections::BTreeSet<String> = CODES.iter().map(|c| (*c).to_owned()).collect();
    assert_eq!(listed, all);
    assert_eq!(CODES.len(), listed.len(), "a code is listed twice");
    // The page's own screens, from the file that draws the rail.
    let rail = include_str!("../../src/messages.ts").split("  screens: {").nth(1).and_then(|rest| rest.split('}').next()).expect("the screens");
    let ids: Vec<&str> = rail.lines().filter_map(|l| l.trim().split(':').next()).filter(|id| !id.is_empty()).collect();
    assert!(ids.contains(&"settings"), "{ids:?}");
    for id in ids {
        assert!(SCREENS.iter().any(|(listed, _)| *listed == id), "{id}");
    }
    for id in ["detail", "setup", "recover", "restore", "problem", "updates", "workbooks"] {
        assert!(SCREENS.iter().any(|(listed, _)| *listed == id), "{id}");
    }
}

/// Would fail if the backup line came from anything but the code the status holds.
#[test]
fn the_records_say_their_code_and_their_count() {
    let records = Records::new(&crate::intake::Code::BackupFailed, 7);
    assert_eq!((records.backup.as_str(), records.to_read), ("backup_failed", 7));
    assert_eq!(Records::new(&7, 1).backup, "", "not a word: no line");
    assert_eq!(Records::new(&Some("x"), 1).backup, "x");
    let machine = Machine { records: Some(Records::new(&"C:\\Users\\Anna", 2)), ..pc() };
    let text = first_text(&about("settings", None), &machine);
    assert!(text.ends_with("Files waiting to be read: 2\n") && !text.contains("Backup:"), "{text}");
}

// ---- the address and the mail ----

fn decode(encoded: &str) -> String {
    let bytes = encoded.as_bytes();
    let mut out = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            out.push(u8::from_str_radix(&encoded[at + 1..at + 3], 16).expect("two hex digits"));
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    String::from_utf8(out).expect("utf-8")
}

/// The three parts of a `mailto:` this makes, decoded.
fn parts(url: &str) -> (String, String, String) {
    let rest = url.strip_prefix("mailto:").expect("a mailto");
    let (to, query) = rest.split_once("?subject=").expect("subject");
    let (subject, body) = query.split_once("&body=").expect("body");
    assert!(!body.contains(['&', '?', '#']) && !subject.contains(['&', '?', '#']));
    (to.to_owned(), decode(subject), decode(body))
}

/// Would fail if what the program is handed were not, letter for letter, what he reads.
#[test]
fn the_address_opens_what_is_shown() {
    let shown = [
        "plain", "What happened:\n\nA&B=C 100% #1 \"quoted\" 'single' <tag> a+b ?x /y \\z ~ - _ . ! * ( )", "line\r\nbreak\rand\nmore", "é ü 東京 😀 Anna's Café",
        "Fieldway Market paid $823.01 to C:\\Users\\Anna Example\\x.pdf", "", "%41 %zz %", "   spaces   ",
    ];
    for text in shown {
        let url = mail(ADDRESS, text).expect("short enough");
        assert!(url.is_ascii() && !url.contains([' ', '\n', '\r', '"', '<', '>', '\\']), "{url}");
        let (to, subject, body) = parts(&url);
        assert_eq!((to.as_str(), subject.as_str()), (ADDRESS, SUBJECT));
        let lines = |t: &str| t.replace("\r\n", "\n").replace('\r', "\n");
        assert_eq!(lines(&body), lines(text), "{text:?}");
        // A new line is the two bytes mail programs expect.
        assert_eq!(body.matches('\n').count(), body.matches("\r\n").count());
    }
}

fn head() -> usize { mail(ADDRESS, "").expect("empty").len() }

/// Would fail if a long text were cut, or let through, or the limit moved.
#[test]
fn too_long_is_said() {
    let room = LIMIT - head();
    assert_eq!(LIMIT, 1800);
    let fits = "a".repeat(room);
    assert_eq!(mail(ADDRESS, &fits).map(|url| url.len()), Ok(LIMIT));
    assert_eq!(mail(ADDRESS, &format!("{fits}a")), Err(Code::ReportLong));
    // Letters that take six characters each count as six.
    assert_eq!(mail(ADDRESS, &"é".repeat(room / 6)).map(|url| url.len()), Ok(head() + room / 6 * 6));
    assert_eq!(mail(ADDRESS, &"é".repeat(room / 6 + 1)), Err(Code::ReportLong));
    assert_eq!(mail(ADDRESS, &"\n".repeat(room / 6 + 1)), Err(Code::ReportLong));
    assert_eq!(mail(ADDRESS, &"😀".repeat(500)), Err(Code::ReportLong));
}

/// Would fail if the text of a report with every line in it did not leave room for what he writes.
#[test]
fn the_text_made_here_leaves_room_to_write() {
    let mut machine = pc();
    machine.version = "999.999.999".to_owned();
    machine.number = Some(4_294_967_295);
    machine.records = Some(Records { backup: "workbook_too_large".to_owned(), to_read: u32::MAX });
    let text = first_text(&about("taxForms", Some("restored_missing")), &machine);
    let used = mail(ADDRESS, &text).expect("fits").len() - head();
    assert!(used < 700, "{used}");
}

/// Would fail if anything but a plain address could be put into a `mailto:`.
#[test]
fn an_address_is_one_plain_address() {
    for good in [ADDRESS, "a@b.co", "first.last+tag@example.org", "x_y-z@sub-domain.example"] {
        assert!(plain(good), "{good}");
    }
    for bad in [
        "", "help", "help@", "@example.org", "help@example", "help@example.org ", " help@example.org", "help@example.org\n", "a b@example.org",
        "a@b@example.org", "help@example.org?subject=x", "help@example.org,other@example.org", "help@example.org;x", "help@exam%70le.org",
        "<help@example.org>", "Help <help@example.org>", "help@example..org", "help@.example.org", "help@example.org.", "he\"lp@example.org",
        "help@example.o", "help@-name.example", "помощь@example.org", &format!("{}@example.org", "a".repeat(65)),
    ] {
        assert!(!plain(bad), "{bad:?}");
        assert_eq!(mail(bad, "x"), Err(Code::ReportNoProgram), "{bad:?}");
    }
}

/// Would fail if the build held an address that is not a plain one: it would be used as it is.
#[test]
fn the_built_in_address_is_none_or_plain() {
    assert!(address().is_none_or(plain));
}

#[test]
fn the_page_gets_the_address_the_subject_and_the_text_and_no_more() {
    let said = text(&about("settings", None), Some(ADDRESS), &pc());
    assert_eq!((said.address.as_deref(), said.subject), (Some(ADDRESS), SUBJECT));
    assert_eq!(said.text, texts_of(&about("settings", None)));
    assert!(!said.text.contains('@'));
    for bad in [Some("not an address"), Some("help@example.org?x=1"), None] {
        assert_eq!(text(&about("settings", None), bad, &pc()).address, None, "{bad:?}");
    }
}

// ---- opening ----

/// Would fail if the program were handed anything but a `mailto:` made here, or were asked at all when there is no address.
#[test]
fn only_a_mailto_made_here_is_handed_over() {
    let seen = RefCell::new(Vec::new());
    let hand = |url: &str| { seen.borrow_mut().push(url.to_owned()); true };
    let shown = "What happened: it broke.\nFieldway Market ate my homework";
    assert_eq!(open(Some(ADDRESS), shown, hand), Opened { code: None });
    assert_eq!(*seen.borrow(), [mail(ADDRESS, shown).expect("fits")]);

    seen.borrow_mut().clear();
    let hand = |url: &str| { seen.borrow_mut().push(url.to_owned()); true };
    assert_eq!(open(None, shown, hand), Opened { code: Some(Code::ReportNoProgram) });
    let hand = |url: &str| { seen.borrow_mut().push(url.to_owned()); true };
    assert_eq!(open(Some("file:///etc/hosts?x@example.org"), shown, hand), Opened { code: Some(Code::ReportNoProgram) });
    let hand = |url: &str| { seen.borrow_mut().push(url.to_owned()); true };
    assert_eq!(open(Some(ADDRESS), &"x".repeat(5000), hand), Opened { code: Some(Code::ReportLong) });
    assert!(seen.borrow().is_empty(), "nothing was handed over: {:?}", seen.borrow());
}

/// Would fail if a refusal of the system were taken for success: he would wait for a window.
#[test]
fn no_mail_program_is_told() {
    assert_eq!(open(Some(ADDRESS), "x", |_| false), Opened { code: Some(Code::ReportNoProgram) });
}

// ---- the contract ----

/// Would fail if the answers the page reads were not what the real types serialise.
#[test]
fn c1_the_report_answers_are_in_the_contract_file() {
    let given = about("settings", Some("backup_failed"));
    let made = serde_json::json!({
        "text": text(&given, Some(ADDRESS), &pc()),
        "no_address": text(&given, None, &pc()),
        "opened": [Opened { code: None }, Opened { code: Some(Code::ReportLong) }, Opened { code: Some(Code::ReportNoProgram) }],
    });
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/contract/report.json");
    let written = serde_json::to_string_pretty(&made).expect("serialises") + "\n";
    for part in ["/Users", "C:", "\\\\", "Error", "Fieldway"] {
        assert!(!written.contains(part), "{part}");
    }
    assert_eq!(written.matches('@').count(), 1, "the one invented address, and nowhere else");
    if std::env::var_os("HARVEST_WRITE_CONTRACT").is_some_and(|v| v == "1") {
        fs::write(&path, &written).expect("writes the contract");
    }
    assert_eq!(fs::read_to_string(&path).unwrap_or_default(), written, "report.json differs from what the real types serialise");
}
