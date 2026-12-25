//! The command: counts and pass or fail, and nothing from the documents.
use harvest_synth::{make, Flaw, Plan, Shape};
use std::{
    path::{Path, PathBuf},
    process::{Command, Output},
};

const BIN: &str = env!("CARGO_BIN_EXE_harvest-cli");
const KEYS: [&str; 11] = [
    "files",
    "repeated",
    "not-pdf",
    "unreadable",
    "not-recognised",
    "statements-passed",
    "reports-passed",
    "exports-passed",
    "exports-listed",
    "refused",
    "lines",
];

fn library() -> PathBuf {
    let path = std::env::var_os("HARVEST_PDFIUM").map(PathBuf::from).unwrap_or_else(|| {
        let (target, name) = if cfg!(windows) {
            ("x86_64-pc-windows-msvc", "pdfium.dll")
        } else {
            ("aarch64-apple-darwin", "libpdfium.dylib")
        };
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../vendor/pdfium").join(target).join(name)
    });
    assert!(path.is_file(), "PDFium is missing; run: python3 tools/fetch_pdfium.py");
    std::path::absolute(path).unwrap()
}

fn command(args: &[&std::ffi::OsStr]) -> Command {
    let mut command = Command::new(BIN);
    command.args(args).env_remove("HARVEST_PDFIUM").env_remove("HARVEST_TEST_PANIC");
    command
}

fn run(path: &Path) -> Output {
    command(&["read".as_ref(), path.as_os_str(), "--pdfium".as_ref(), library().as_os_str()]).output().unwrap()
}

fn out(output: &Output) -> String {
    String::from_utf8(output.stdout.clone()).unwrap().replace("\r\n", "\n")
}

fn statement(shape: Shape, seed: u64, flaws: Vec<Flaw>) -> Vec<u8> {
    make(&Plan { shape, seed, closing: (2025, 6, 20), lines: 5, flaws, traits: vec![] }).pdf
}

fn locked() -> Vec<u8> {
    let key = "A".repeat(32);
    let plain = String::from_utf8(statement(Shape::TwoDateCard, 9, vec![])).unwrap();
    plain
        .replace("/Root 1 0 R>>", &format!("/Root 1 0 R/Encrypt <</Filter/Standard/V 1/R 2/Length 40/P -4/O({key})/U({key})>>>>"))
        .into_bytes()
}

/// The fixed list with these numbers, zeros elsewhere.
fn report(numbers: &[(&str, usize)], reasons: &[(&str, usize)], result: &str) -> String {
    let mut text: String = KEYS
        .iter()
        .map(|k| format!("{k} {}\n", numbers.iter().find(|n| n.0 == *k).map_or(0, |n| n.1)))
        .collect();
    for (reason, n) in reasons {
        text += &format!("refused-{reason} {n}\n");
    }
    text + &format!("result {result}\n")
}

fn fixed_line(line: &str) -> bool {
    if line == "result pass" || line == "result fail" {
        return true;
    }
    line.split_once(' ').is_some_and(|(name, n)| {
        !name.is_empty()
            && name.bytes().all(|b| b.is_ascii_lowercase() || b == b'-')
            && !n.is_empty()
            && n.bytes().all(|b| b.is_ascii_digit())
    })
}

#[test]
fn prints_only_the_fixed_lines() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/synthetic");
    let got = run(&fixtures);
    let text = out(&got);
    assert!(text.lines().count() >= 10 && text.lines().all(fixed_line), "{text}");
    assert_eq!(got.status.code(), Some(0), "{text}");
    assert!(text.ends_with("result pass\n") && got.stderr.is_empty(), "{text}");
    let number = |key: &str| text.lines().find_map(|l| l.strip_prefix(key)).unwrap().trim().parse::<usize>().unwrap();
    // Five PDFs, six exports, and no PDF: three workbooks (two past ones, and an export of HARVEST that
    // LibreOffice saved again), and two texts of no layout: `readings.txt` and the note of how that export was made.
    assert_eq!((number("files "), number("statements-passed "), number("reports-passed ")), (16, 4, 1));
    assert_eq!((number("exports-passed "), number("exports-listed "), number("not-pdf ")), (2, 4, 5));
    assert!(number("lines ") > 100, "{text}");
}

#[test]
fn counts_and_exit_codes() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let empty = run(root);
    assert_eq!((out(&empty), empty.status.code()), (report(&[], &[], "fail"), Some(1)));

    let good = statement(Shape::OneDateCard, 1, vec![]);
    std::fs::write(root.join("good"), &good).unwrap(); // known by its content, not its name
    let one = run(root);
    let lines = make(&Plan { shape: Shape::OneDateCard, seed: 1, closing: (2025, 6, 20), lines: 5, flaws: vec![], traits: vec![] })
        .truth
        .lines
        .len();
    let numbers = [("files", 1), ("statements-passed", 1), ("lines", lines)];
    assert_eq!((out(&one), one.status.code()), (report(&numbers, &[], "pass"), Some(0)));
    // A single file works as well as a folder.
    assert_eq!(run(&root.join("good")).status.code(), Some(0));

    std::fs::write(root.join("locked.pdf"), locked()).unwrap();
    let with_locked = run(root);
    let numbers = [("files", 2), ("unreadable", 1), ("statements-passed", 1), ("lines", lines)];
    assert_eq!((out(&with_locked), with_locked.status.code()), (report(&numbers, &[], "fail"), Some(1)));

    let inner = root.join("inner");
    std::fs::create_dir(&inner).unwrap();
    std::fs::write(inner.join("copy.pdf"), &good).unwrap();
    std::fs::write(inner.join("notes.pdf"), b"just notes").unwrap();
    std::fs::write(inner.join("other.pdf"), statement(Shape::TwoDateCard, 2, vec![Flaw::UnknownLayout])).unwrap();
    std::fs::write(inner.join("wrong.pdf"), statement(Shape::TwoDateCard, 3, vec![Flaw::NewBalanceWrong])).unwrap();
    std::fs::write(inner.join("year.pdf"), statement(Shape::CardYearReport, 4, vec![])).unwrap();
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(root.join("good"), inner.join("link.pdf")).unwrap();
        std::os::unix::fs::symlink(root, inner.join("loop")).unwrap();
    }
    let mixed = run(root);
    let numbers = [
        ("files", 7),
        ("repeated", 1),
        ("not-pdf", 1),
        ("unreadable", 1),
        ("not-recognised", 1),
        ("statements-passed", 1),
        ("reports-passed", 1),
        ("refused", 1),
        ("lines", lines + 5),
    ];
    assert_eq!((out(&mixed), mixed.status.code()), (report(&numbers, &[("balance", 1)], "fail"), Some(1)));
}

#[cfg(unix)]
#[test]
fn what_cannot_be_opened_is_unreadable() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    let (file, inner) = (folder.path().join("shut.pdf"), folder.path().join("shut"));
    std::fs::write(&file, b"%PDF-").unwrap();
    std::fs::create_dir(&inner).unwrap();
    for path in [&file, &inner] {
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o0)).unwrap();
    }
    let got = run(folder.path());
    std::fs::set_permissions(&inner, std::fs::Permissions::from_mode(0o700)).unwrap();
    assert_eq!(out(&got), report(&[("files", 2), ("unreadable", 2)], &[], "fail"));
}

/// Another program has the file open and shares it with nobody.
#[cfg(windows)]
#[test]
fn a_file_in_use_is_unreadable() {
    use std::os::windows::fs::OpenOptionsExt;
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("busy.pdf");
    std::fs::write(&file, b"%PDF-").unwrap();
    let held = std::fs::OpenOptions::new().read(true).share_mode(0).open(&file).unwrap();
    let got = run(folder.path());
    drop(held);
    assert_eq!(out(&got), report(&[("files", 1), ("unreadable", 1)], &[], "fail"));
}

#[test]
fn leaks_nothing() {
    const MARK: &str = "ZQXMARKER";
    let marked = |seed, flaws| {
        let text = String::from_utf8(statement(Shape::TwoDateCard, seed, flaws)).unwrap();
        // Same length, so no offset moves.
        assert!(text.contains("ONLINE PAYMENT THANK YOU"));
        text.replace("ONLINE PAYMENT THANK YOU", &format!("{MARK} PAYMENT THANK Y")).into_bytes()
    };
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join(format!("{MARK}-folder"));
    std::fs::create_dir(&root).unwrap();
    let clean = |output: &Output, code: i32| {
        let said = [out(output), String::from_utf8_lossy(&output.stderr).into_owned()].concat();
        assert!(!said.contains(MARK) && !said.contains("MARKER") && !said.contains("panic"), "{said}");
        assert!(!said.is_empty());
        assert_eq!(output.status.code(), Some(code), "{said}");
    };
    std::fs::write(root.join(format!("{MARK}-good.pdf")), marked(1, vec![])).unwrap();
    clean(&run(&root), 0);
    std::fs::write(root.join(format!("{MARK}-bad.pdf")), marked(2, vec![Flaw::NewBalanceWrong])).unwrap();
    std::fs::write(root.join(format!("{MARK}-locked.pdf")), locked()).unwrap();
    clean(&run(&root), 1);

    // Could not run: no such path, a library that is missing or altered, arguments that make no sense.
    let library = library();
    let altered = folder.path().join(format!("{MARK}-library"));
    std::fs::write(&altered, MARK).unwrap();
    let nowhere = root.join(format!("{MARK}-nowhere"));
    let args: [&[&std::ffi::OsStr]; 6] = [
        &["read".as_ref(), nowhere.as_os_str(), "--pdfium".as_ref(), library.as_os_str()],
        &["read".as_ref(), root.as_os_str(), "--pdfium".as_ref(), nowhere.as_os_str()],
        &["read".as_ref(), root.as_os_str(), "--pdfium".as_ref(), altered.as_os_str()],
        &["read".as_ref(), root.as_os_str(), MARK.as_ref()],
        &[MARK.as_ref()],
        &[],
    ];
    for args in args {
        clean(&command(args).output().unwrap(), 2);
    }

    // A file that makes the reader panic, with its own first row as the message.
    let only = folder.path().join(format!("{MARK}-panic.pdf"));
    std::fs::write(&only, marked(3, vec![])).unwrap();
    let got = command(&["read".as_ref(), only.as_os_str(), "--pdfium".as_ref(), library.as_os_str()])
        .env("HARVEST_TEST_PANIC", MARK)
        .output()
        .unwrap();
    clean(&got, 1);
    assert_eq!(out(&got), report(&[("files", 1), ("refused", 1)], &[("internal", 1)], "fail"));
}

#[test]
fn a_panic_is_counted_and_the_next_file_is_still_read() {
    let folder = tempfile::tempdir().unwrap();
    // Sorted first: the report's title is the marker.
    std::fs::write(folder.path().join("a.pdf"), statement(Shape::CardYearReport, 2, vec![])).unwrap();
    std::fs::write(folder.path().join("b.pdf"), statement(Shape::OneDateCard, 2, vec![])).unwrap();
    let got = command(&["read".as_ref(), folder.path().as_os_str()])
        .env("HARVEST_PDFIUM", library())
        .env("HARVEST_TEST_PANIC", "Spending Report")
        .output()
        .unwrap();
    let text = out(&got);
    assert!(text.starts_with("files 2\n") && text.contains("statements-passed 1\n"), "{text}");
    assert!(text.contains("refused 1\n") && text.contains("refused-internal 1\n"), "{text}");
    assert_eq!(got.status.code(), Some(1));
}

#[test]
fn the_first_library_source_that_is_set_is_the_only_one_tried() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(folder.path().join("a.pdf"), statement(Shape::OneDateCard, 2, vec![])).unwrap();
    let missing = folder.path().join("nothing-here");
    let read = |args: &[&std::ffi::OsStr], variable: Option<&Path>| {
        let mut all: Vec<&std::ffi::OsStr> = vec!["read".as_ref(), folder.path().as_os_str()];
        all.extend_from_slice(args);
        let mut command = command(&all);
        if let Some(value) = variable {
            command.env("HARVEST_PDFIUM", value);
        }
        command.output().unwrap().status.code()
    };
    let library = library();
    assert_eq!(read(&["--pdfium".as_ref(), library.as_os_str()], Some(&missing)), Some(0));
    assert_eq!(read(&["--pdfium".as_ref(), missing.as_os_str()], Some(&library)), Some(2));
    assert_eq!(read(&[], Some(&missing)), Some(2));
    if cfg!(debug_assertions) {
        assert_eq!(read(&[], None), Some(0), "a debug build finds vendor/");
    }
    // A library beside the program comes before vendor/, and an altered one is refused.
    let program = folder.path().join(Path::new(BIN).file_name().unwrap());
    std::fs::copy(BIN, &program).unwrap();
    let beside = folder.path().join(library.file_name().unwrap());
    let run_copy = || {
        Command::new(&program).arg("read").arg(folder.path().join("a.pdf")).env_remove("HARVEST_PDFIUM").output().unwrap()
    };
    std::fs::write(&beside, b"not the library").unwrap();
    assert_eq!(run_copy().status.code(), Some(2));
    std::fs::copy(&library, &beside).unwrap();
    assert_eq!(run_copy().status.code(), Some(0));
}

/// A PDF too large to take in is refused before it is read, so its copy is not even `repeated`.
#[test]
fn a_pdf_over_200_mb_is_unreadable() {
    let folder = tempfile::tempdir().unwrap();
    for name in ["a.pdf", "b.pdf"] {
        let mut file = std::fs::File::create(folder.path().join(name)).unwrap();
        std::io::Write::write_all(&mut file, b"%PDF-1.4\n").unwrap();
        file.set_len(200 * 1024 * 1024 + 1).unwrap();
    }
    let got = run(folder.path());
    assert_eq!(out(&got), report(&[("files", 2), ("unreadable", 2)], &[], "fail"));
}

/// Opening a pipe nobody writes to never returns.
#[cfg(unix)]
#[test]
fn a_pipe_is_unreadable_and_is_never_opened() {
    let folder = tempfile::tempdir().unwrap();
    let pipe = folder.path().join("pipe.pdf");
    assert!(Command::new("mkfifo").arg(&pipe).status().unwrap().success());
    let mut child = command(&["read".as_ref(), pipe.as_os_str(), "--pdfium".as_ref(), library().as_os_str()])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let started = std::time::Instant::now();
    while child.try_wait().unwrap().is_none() {
        if started.elapsed().as_secs() >= 30 {
            child.kill().unwrap();
            panic!("the command waits on the pipe");
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let got = child.wait_with_output().unwrap();
    assert_eq!((out(&got), got.status.code()), (report(&[("files", 1), ("unreadable", 1)], &[], "fail"), Some(1)));
}

/// E9: one of each, with words planted in names and cells that must not come out.
#[test]
fn the_command_says_only_counts() {
    use harvest_synth::table::{make_table, TableFlaw, TablePlan, TableShape};
    const MARK: &str = "ZQXMARKER";
    let export = |shape, seed, flaws: Vec<TableFlaw>| {
        let made = make_table(&TablePlan { shape, seed, lines: 4, traits: vec![], flaws });
        let lines = made.truth.lines.len();
        let mut text = String::from_utf8(made.csv).unwrap();
        for word in ["COPPER MEADOW MARKET", "BLUE KETTLE CAFE", "Robin Sample", "Jordan Invented", "Casey Placeholder", "Alex Madeup"] {
            text = text.replace(word, MARK);
        }
        (text.into_bytes(), lines)
    };
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join(format!("{MARK}-folder"));
    std::fs::create_dir(&root).unwrap();
    let put = |name: &str, bytes: &[u8]| std::fs::write(root.join(format!("{MARK}-{name}")), bytes).unwrap();
    let (month, month_lines) = export(TableShape::AppMonth(22), 1, vec![]);
    let (running, running_lines) = export(TableShape::AppRunning(41), 2, vec![]);
    let (bank, bank_lines) = export(TableShape::BankList, 3, vec![]);
    put("month.csv", &month);
    put("running", &running);
    put("bank.txt", &bank);
    put("notes.txt", format!("{MARK},notes\n1,2\n").as_bytes());
    put("binary", &[0, 1, 2, 3]);
    let clean = |output: &Output, code: i32| {
        let said = [out(output), String::from_utf8_lossy(&output.stderr).into_owned()].concat();
        assert!(!said.contains("MARKER") && !said.contains("panic"), "{said}");
        assert_eq!(output.status.code(), Some(code), "{said}");
    };
    let got = run(&root);
    let lines = month_lines + running_lines + bank_lines;
    let numbers = [("files", 5), ("not-pdf", 2), ("exports-passed", 2), ("exports-listed", 1), ("lines", lines)];
    assert_eq!(out(&got), report(&numbers, &[], "pass"));
    clean(&got, 0);

    // Texts that are no export, whatever their quotes and encoding.
    put("data.json", b"{\"a\": 1}\n");
    put("quoted.txt", b"he said \"no\" and caf\xe9\n");
    let got = run(&root);
    let numbers = [("files", 7), ("not-pdf", 4), ("exports-passed", 2), ("exports-listed", 1), ("lines", lines)];
    assert_eq!(out(&got), report(&numbers, &[], "pass"));

    put("broken.csv", &export(TableShape::AppRunning(15), 4, vec![TableFlaw::RowMissing(2)]).0);
    put("cut.csv", &export(TableShape::CardList, 5, vec![TableFlaw::CutInRow]).0);
    put("statement.pdf", &statement(Shape::OneDateCard, 2, vec![]));
    put("report.pdf", &statement(Shape::CardYearReport, 2, vec![]));
    // Over 20,000,000 bytes: an export is refused, other text is passed over.
    let large = |head: &str| {
        let mut bytes = head.as_bytes().to_vec();
        bytes.resize(20_000_001, b'x');
        bytes
    };
    put("large.csv", &large("Date,Type,Description,Amount\n"));
    put("large.log", &large(&format!("{MARK}\n")));
    let got = run(&root);
    let text = out(&got);
    for wanted in ["files 13\n", "not-pdf 5\n", "statements-passed 1\n", "reports-passed 1\n", "refused 3\n"] {
        assert!(text.contains(wanted), "{text}");
    }
    assert!(text.contains("refused-broken-chain 1\nrefused-cut-short 1\nrefused-too-large 1\nresult fail\n"), "{text}");
    clean(&got, 1);

    // A file that makes the reader panic, with its own first row as the message.
    let only = root.join(format!("{MARK}-bank.txt"));
    let got = command(&["read".as_ref(), only.as_os_str(), "--pdfium".as_ref(), library().as_os_str()])
        .env("HARVEST_TEST_PANIC", MARK)
        .output()
        .unwrap();
    clean(&got, 1);
    assert_eq!(out(&got), report(&[("files", 1), ("refused", 1)], &[("internal", 1)], "fail"));
}
