//! `ocr private` on a synthetic folder, inside the sandbox command. Mac only.
#![cfg(target_os = "macos")]
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::SystemTime;

const PROFILE: &str = r#"(version 1)(allow default)(deny network*)(deny file-write* (require-not (literal "/dev/null")))"#;
const SECRETS: [&str; 6] = ["1234.56", "2026-03-14", ".jpg", "labels", "SECRET", "HARVEST-RESULT"];

fn folder(dir: &Path, pictures: u32) {
    let mut labels = String::from("file,total,date\n");
    let grey = image::RgbImage::from_pixel(60, 80, image::Rgb([200, 200, 200]));
    for i in 1..=pictures {
        grey.save(dir.join(format!("{i:03}.jpg"))).unwrap();
        labels.push_str(&format!("{i:03}.jpg,1234.56,2026-03-14\n"));
    }
    fs::write(dir.join("labels.csv"), labels).unwrap();
}

fn run(dir: Option<&Path>) -> Output {
    let mut c = Command::new("sandbox-exec");
    c.args(["-p", PROFILE, env!("CARGO_BIN_EXE_ocr"), "private"]).env("HARVEST_PRIVATE_ENGINE", "noisy");
    if let Some(d) = dir {
        c.env("HARVEST_PRIVATE_RECEIPTS", d);
    } else {
        c.env_remove("HARVEST_PRIVATE_RECEIPTS");
    }
    c.output().unwrap()
}

fn text(o: &Output) -> String {
    format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr))
}

fn assert_silent_about_the_folder(out: &str, dir: &Path) {
    for s in SECRETS {
        assert!(!out.contains(s), "prints {s:?}: {out}");
    }
    assert!(!out.contains(dir.to_str().unwrap()), "prints the folder: {out}");
}

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..").canonicalize().unwrap()
}

/// Every file of the repository with its size and time, without build output.
fn snapshot(dir: &Path, out: &mut Vec<(PathBuf, u64, SystemTime)>) {
    for e in fs::read_dir(dir).unwrap().map(|e| e.unwrap()) {
        let name = e.file_name();
        if ["target", "cache", "out", ".git"].iter().any(|n| name == *n) {
            continue;
        }
        let m = e.metadata().unwrap();
        if m.is_dir() {
            snapshot(&e.path(), out);
        } else {
            out.push((e.path(), m.len(), m.modified().unwrap()));
        }
    }
    out.sort();
}

fn refuses(dir: Option<&Path>, why: &str) {
    let o = run(dir);
    let out = text(&o);
    assert_eq!(o.status.code(), Some(1), "{why}: {out}");
    assert!(out.contains("private: refused:") && out.contains(why), "expected {why:?}: {out}");
    if let Some(d) = dir {
        assert_silent_about_the_folder(&out, d);
    }
}

#[test]
fn prints_percentages_only_with_a_corrupt_picture_and_a_noisy_child() {
    let t = tempfile::tempdir().unwrap();
    folder(t.path(), 20);
    fs::write(t.path().join("007.jpg"), b"not a picture SECRET").unwrap();
    let mut before = Vec::new();
    snapshot(&repository(), &mut before);
    let o = run(Some(t.path()));
    let out = text(&o);
    assert_eq!(o.status.code(), Some(0), "{out}");
    // The noisy engine always answers with the true total, and the corrupt picture counts as none.
    assert!(out.contains("noisy: total right 95%, total wrong 0%, date right 95%, date wrong 0%"), "{out}");
    assert!(out.contains("private: some pictures could not be read"), "{out}");
    assert_silent_about_the_folder(&out, t.path());
    let mut after = Vec::new();
    snapshot(&repository(), &mut after);
    assert!(before == after, "the repository changed");
}

#[test]
fn refuses_each_listed_case() {
    refuses(None, "no folder is set");
    refuses(Some(Path::new("/nonexistent/SECRET-folder")), "the folder cannot be opened");

    let inside = repository().join("spikes/ocr/src");
    refuses(Some(&inside), "the folder is inside the repository");
    let t = tempfile::tempdir().unwrap();
    let link = t.path().join("link");
    std::os::unix::fs::symlink(&inside, &link).unwrap();
    refuses(Some(&link), "the folder is inside the repository");

    let few = tempfile::tempdir().unwrap();
    folder(few.path(), 19);
    refuses(Some(few.path()), "fewer than 20 pictures");

    let none = tempfile::tempdir().unwrap();
    folder(none.path(), 20);
    fs::remove_file(none.path().join("labels.csv")).unwrap();
    refuses(Some(none.path()), "a label is missing or unreadable");
    fs::write(none.path().join("labels.csv"), "file,total,date\n001.jpg,1234.56,2026-03-14\n").unwrap();
    refuses(Some(none.path()), "a label is missing or unreadable");
    for bad in ["001.jpg,SECRET,2026-03-14", "001.jpg,1234.56,14 March", "001.jpg,1234.56"] {
        folder(none.path(), 20);
        let all = fs::read_to_string(none.path().join("labels.csv")).unwrap();
        fs::write(none.path().join("labels.csv"), all.replace("001.jpg,1234.56,2026-03-14", bad)).unwrap();
        refuses(Some(none.path()), "a label is missing or unreadable");
    }
}
