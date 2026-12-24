//! `harvest-cli effort` from papers to figures (F19): counts only, and nothing of a charge.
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
