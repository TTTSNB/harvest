//! `harvest-cli effort` from papers to figures (F19): counts only, and nothing of a charge.
use harvest_synth::{make, Flaw, Plan, Shape};
use std::{
    path::{Path, PathBuf},
    process::Command,
};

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

/// Two shops on one bank list, and what he would answer for each.
#[test]
fn two_merchants_are_two_decisions_after_the_two_questions() {
    let dir = tempfile::tempdir().unwrap();
    let papers = dir.path().join("papers");
    std::fs::create_dir(&papers).unwrap();
    let list = "Transaction Date,Transaction Description,Amount\n\
        2025-03-01,SHOP ALDER,- $50.00\n\
        2025-03-02,SHOP BIRCH,- $30.00\n";
    std::fs::write(papers.join("list.csv"), list).unwrap();
    let answers = dir.path().join("answers.tsv");
    let rows = "2025-03-01\t5000\tChecking\tSHOP ALDER\tbusiness\tSupplies\n\
        2025-03-02\t3000\tChecking\tSHOP BIRCH\tpersonal\t\n";
    std::fs::write(&answers, rows).unwrap();

    let output = Command::new(env!("CARGO_BIN_EXE_harvest-cli"))
        .args(["effort", "--year", "2025", "--answers"])
        .arg(&answers)
        .arg("--papers")
        .arg(&papers)
        .arg("--pdfium")
        .arg(library())
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let out = String::from_utf8(output.stdout).unwrap().replace("\r\n", "\n");
    // Whose the account is and whether he files a return of his own, then ALDER and BIRCH.
    let wanted = "decisions 4\nclicks 4\nshare-after-10 100\nshare-after-25 100\nshare-after-50 100\n\
        held 0\nanswers-for-held 0\nrows-without-a-charge 0\n";
    assert_eq!(out, wanted);
    assert_eq!(output.stderr, b"");
}

fn effort(args: &[&std::ffi::OsStr]) -> (Option<i32>, String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_harvest-cli")).arg("effort").args(args).output().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap().replace("\r\n", "\n");
    (output.status.code(), text(output.stdout), text(output.stderr))
}

#[test]
fn what_cannot_be_counted_is_told_in_fixed_words() {
    let dir = tempfile::tempdir().unwrap();
    let papers = dir.path().join("papers");
    std::fs::create_dir_all(papers.join("more")).unwrap();
    let answers = dir.path().join("answers.tsv");
    std::fs::write(&answers, "2025-03-01\t5000\tChecking\tSHOP ALDER\tpersonal\t\n").unwrap();
    let library = library();
    let run = |answers: &Path| {
        let args = [
            "--year".as_ref(), "2025".as_ref(), "--answers".as_ref(), answers.as_os_str(),
            "--papers".as_ref(), papers.as_os_str(), "--pdfium".as_ref(), library.as_os_str(),
        ];
        effort(&args)
    };
    let (code, _, err) = effort(&["--year".as_ref()]);
    assert!(code == Some(2) && err.starts_with("usage:"), "{err}");
    let (code, _, err) = run(&dir.path().join("none.tsv"));
    assert_eq!((code, err.as_str()), (Some(2), "the answers file cannot be read\n"));
    // A picture, and a PDF that is none: nothing to file.
    std::fs::write(papers.join("picture.bin"), [0u8, 1, 2, 3]).unwrap();
    std::fs::write(papers.join("more/broken.pdf"), "%PDF-1.7 nothing").unwrap();
    let (code, out, err) = run(&answers);
    assert_eq!((code, out.as_str(), err.as_str()), (Some(2), "", "no paper could be filed\n"));
    // With a list beside them the figures are told, and how many papers were left.
    let list = "Transaction Date,Transaction Description,Amount\n2025-03-01,SHOP ALDER,- $50.00\n";
    std::fs::write(papers.join("more/list.csv"), list).unwrap();
    let (code, out, err) = run(&answers);
    assert!(code == Some(0) && out.starts_with("decisions "), "{err}");
    assert_eq!(err, "papers-not-filed 1\n");
    // A statement is filed; one that does not add up, and a list with an amount that is none, are left.
    let card = |flaws| make(&Plan { shape: Shape::TwoDateCard, seed: 3, closing: (2025, 6, 20), lines: 5, flaws, traits: vec![] }).pdf;
    std::fs::write(papers.join("card.pdf"), card(vec![])).unwrap();
    std::fs::write(papers.join("more/card.pdf"), card(vec![Flaw::LineOffByCent(1)])).unwrap();
    std::fs::write(papers.join("more/other.csv"), list.replace("$50.00", "$5x.00")).unwrap();
    let (code, out, err) = run(&answers);
    assert!(code == Some(0) && out.starts_with("decisions "), "{err}");
    assert_eq!(err, "papers-not-filed 3\n");
}

/// Two lists that may be one account, one of them twice, a file too large for a table, and a year no
/// paper is of.
#[test]
fn odd_folders_are_counted() {
    let dir = tempfile::tempdir().unwrap();
    let papers = dir.path().join("papers");
    std::fs::create_dir(&papers).unwrap();
    let head = "Transaction Date,Transaction Description,Amount\n";
    for (name, rows) in [
        ("a.csv", "2025-03-01,SHOP ALDER,- $50.00\n2025-03-09,SHOP BIRCH,- $30.00\n"),
        ("b.csv", "2025-03-05,SHOP CEDAR,- $20.00\n2025-03-20,SHOP MAPLE,- $10.00\n"),
        // Some rows of the first list again, and one more: whether they are the same payments only he can say.
        ("c.csv", "2025-03-01,SHOP ALDER,- $50.00\n2025-03-12,SHOP HAZEL,- $40.00\n"),
    ] {
        std::fs::write(papers.join(name), format!("{head}{rows}")).unwrap();
    }
    // The same file under another name is one paper: taken, and nothing is filed twice.
    std::fs::copy(papers.join("a.csv"), papers.join("copy.csv")).unwrap();
    std::fs::write(papers.join("large.csv"), head.repeat(21_000_000 / head.len() + 2_000)).unwrap();
    // Without the right to make a link there is none, and the rest holds as well.
    #[cfg(windows)]
    let _ = std::os::windows::fs::symlink_file(papers.join("a.csv"), papers.join("link.csv"));
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(papers.join("a.csv"), papers.join("link.csv")).unwrap();
        assert!(Command::new("mkfifo").arg(papers.join("pipe")).status().unwrap().success());
    }
    let answers = dir.path().join("answers.tsv");
    std::fs::write(&answers, "2025-03-01\t5000\tChecking\tSHOP ALDER\tpersonal\t\n").unwrap();
    let library = library();
    for year in ["2025", "2019"] {
        let args = [
            "--year".as_ref(), year.as_ref(), "--answers".as_ref(), answers.as_os_str(),
            "--papers".as_ref(), papers.as_os_str(), "--pdfium".as_ref(), library.as_os_str(),
        ];
        let (code, out, err) = effort(&args);
        assert!(code == Some(0) && out.starts_with("decisions "), "{year}: {err}");
        assert_eq!(err, "papers-not-filed 1\n", "{year}");
    }
    let output = Command::new(env!("CARGO_BIN_EXE_harvest-cli"))
        .arg("read")
        .arg(&papers)
        .arg("--pdfium")
        .arg(&library)
        .output()
        .unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("result "));
}
