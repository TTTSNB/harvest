//! Which files of a folder to take. Pure: the folder is listed, and the time told, from outside.
//! Nothing here opens, writes, renames or removes a file.
use std::{collections::HashMap, io};

/// How far a sweep goes: folders below the chosen one, and files.
pub const DEPTH: usize = 16;
pub const FILES: usize = 20_000;
/// How long a file must stand still, and a dropped one be old, in seconds.
pub const STILL: i64 = 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sort {
    File,
    Folder,
    /// A link or a junction: never followed.
    Link,
    /// A file or folder whose name is not text, so it cannot be asked for. The name carries
    /// replacement characters.
    Unnamed,
}

/// One entry of a folder, as its listing says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub name: String,
    pub sort: Sort,
    /// A hidden or system file.
    pub hidden: bool,
    pub stamp: Stamp,
}

/// What tells that a file may have changed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stamp {
    pub size: u64,
    /// Time changed, in the finest unit the system gives.
    pub changed: i64,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Listing {
    /// Paths below the chosen folder, parts joined by `/`, in order of name.
    pub files: Vec<(String, Stamp)>,
    /// Every part was listed. Only then is anything forgotten.
    pub complete: bool,
    /// There is more than a sweep takes in.
    pub too_many: bool,
    /// Entries whose names are not text, with replacement characters: he is told of each.
    pub unnamed: Vec<String>,
}

/// What earlier sweeps of one folder saw of files not yet due: the stamp, and since when.
#[derive(Default)]
pub struct Settling(HashMap<String, (Stamp, i64)>);

/// Whether a name is not a finished file, or not his. `.harvest-part` is what an export of HARVEST is
/// called while it is written (`docs/specs/W3-export.md` section 6.3, wall 2).
pub fn passed_over(name: &str, sort: Sort) -> bool {
    let name = name.to_ascii_lowercase();
    let ends = |endings: &[&str]| endings.iter().any(|e| name.ends_with(e));
    // Google's unfinished folders begin with a dot, as every hidden name does.
    name.starts_with('.') || match sort {
        Sort::Link => true,
        Sort::Folder | Sort::Unnamed => false,
        Sort::File => {
            name.starts_with("~$") || name == "desktop.ini" || name == "thumbs.db"
                || ends(&[".tmp", ".part", ".partial", ".crdownload", ".sealed", ".harvest", ".harvest-part"])
        }
    }
}

/// Lists a folder and what is in it. `list` is given a path below the chosen folder, `""` for the
/// folder itself.
///
/// # Errors
/// The folder itself cannot be listed.
pub fn walk(mut list: impl FnMut(&str) -> io::Result<Vec<Item>>) -> io::Result<Listing> {
    let mut out = Listing { complete: true, ..Listing::default() };
    let mut folders = vec![(String::new(), 0)];
    while let Some((folder, depth)) = folders.pop() {
        let mut items = match list(&folder) {
            Ok(items) => items,
            Err(e) if folder.is_empty() => return Err(e),
            Err(_) => {
                out.complete = false;
                continue;
            }
        };
        items.sort_by(|a, b| a.name.cmp(&b.name));
        let mut below = Vec::new();
        for item in items {
            if item.hidden || passed_over(&item.name, item.sort) {
                continue;
            }
            let path = if folder.is_empty() { item.name } else { format!("{folder}/{}", item.name) };
            match item.sort {
                Sort::Folder if depth < DEPTH => below.push((path, depth + 1)),
                Sort::File if out.files.len() < FILES => out.files.push((path, item.stamp)),
                Sort::Unnamed if out.unnamed.len() < FILES => out.unnamed.push(path),
                _ => (out.too_many, out.complete) = (true, false),
            }
        }
        folders.extend(below.into_iter().rev());
    }
    out.files.sort_by(|a, b| a.0.cmp(&b.0));
    out.unnamed.sort();
    Ok(out)
}

/// The files to take now: not as `seen`, and the same in two sweeps `STILL` seconds apart.
pub fn due(listing: &Listing, seen: impl Fn(&str) -> Option<Stamp>, settling: &mut Settling, now: i64) -> Vec<(String, Stamp)> {
    let mut before = std::mem::take(&mut settling.0);
    let mut due = Vec::new();
    for (path, stamp) in &listing.files {
        if seen(path) == Some(*stamp) {
            continue;
        }
        let since = match before.remove(path) {
            // A clock set back starts the wait again.
            Some((then, since)) if then == *stamp && since <= now => since,
            _ => now,
        };
        settling.0.insert(path.clone(), (*stamp, since));
        if now - since >= STILL {
            due.push((path.clone(), *stamp));
        }
    }
    // What a sweep could not list keeps its wait.
    if !listing.complete {
        for (path, state) in before {
            settling.0.entry(path).or_insert(state);
        }
    }
    due
}

/// What `seen` may forget of the paths it holds.
pub fn gone<'a>(listing: &Listing, held: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    if !listing.complete {
        return Vec::new();
    }
    let here: std::collections::HashSet<&str> = listing.files.iter().map(|f| f.0.as_str()).collect();
    held.filter(|path| !here.contains(path)).collect()
}

/// Whether a dropped file, last changed at `changed` seconds, is old enough to take at once.
pub fn settled(changed: i64, now: i64) -> bool {
    now.saturating_sub(changed) > STILL
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_is_not_text_is_told_and_never_dropped() {
        let found = walk(tree(vec![("", vec![item("caf\u{fffd}.pdf", Sort::Unnamed), file("a.pdf"), item("2025", Sort::Folder)]), ("2025", vec![item("\u{fffd}", Sort::Unnamed)])])).expect("lists");
        assert_eq!(paths(&found), ["a.pdf"]);
        assert_eq!(found.unnamed, ["2025/\u{fffd}", "caf\u{fffd}.pdf"]);
    }

    fn stamp(size: u64) -> Stamp { Stamp { size, changed: 5 } }
    fn item(name: &str, sort: Sort) -> Item { Item { name: name.into(), sort, hidden: false, stamp: stamp(1) } }
    fn file(name: &str) -> Item { item(name, Sort::File) }
    /// A tree given as (folder, entries); a folder that is not named cannot be listed.
    fn tree(folders: Vec<(&'static str, Vec<Item>)>) -> impl FnMut(&str) -> io::Result<Vec<Item>> {
        move |at| folders.iter().find(|f| f.0 == at).map(|f| f.1.clone()).ok_or_else(|| io::ErrorKind::PermissionDenied.into())
    }
    fn paths(listing: &Listing) -> Vec<&str> { listing.files.iter().map(|f| f.0.as_str()).collect() }
    fn listing(files: &[(&str, u64)], complete: bool) -> Listing {
        Listing { files: files.iter().map(|f| (f.0.to_owned(), stamp(f.1))).collect(), complete, ..Listing::default() }
    }

    #[test]
    fn i5_what_is_not_a_finished_file_of_his_is_not_listed() {
        let not = [".hidden", "~$letter.docx", "Desktop.ini", "THUMBS.DB", "a.tmp", "a.PART", "a.partial", "a.crdownload", "a.sealed", "records.harvest", "0123456789abcdef.harvest-part", "B.HARVEST-PART"];
        let mut root: Vec<Item> = not.iter().map(|n| file(n)).collect();
        root.push(Item { hidden: true, ..file("system.pdf") });
        root.push(item("outside", Sort::Link));
        root.push(item(".tmp.driveupload", Sort::Folder));
        root.push(item(".tmp.drivedownload", Sort::Folder));
        root.extend([file("b.pdf"), file("a.gsheet"), item("2025", Sort::Folder), item("x.tmp", Sort::Folder)]);
        let found = walk(tree(vec![("", root), ("2025", vec![file("c.pdf")]), ("x.tmp", vec![file("d.pdf")])])).expect("lists");
        assert_eq!(paths(&found), ["2025/c.pdf", "a.gsheet", "b.pdf", "x.tmp/d.pdf"]);
        assert!(found.complete && !found.too_many);
    }

    #[test]
    fn a_part_that_cannot_be_listed_forgets_nothing() {
        let found = walk(tree(vec![("", vec![file("a.pdf"), item("locked", Sort::Folder)])])).expect("lists");
        assert_eq!(paths(&found), ["a.pdf"]);
        assert!(!found.complete && !found.too_many);
        assert!(gone(&found, ["locked/b.pdf", "old.pdf"].into_iter()).is_empty());
        assert!(walk(tree(vec![])).is_err(), "the folder itself");
        let whole = listing(&[("a.pdf", 1)], true);
        assert_eq!(gone(&whole, ["a.pdf", "old.pdf"].into_iter()), ["old.pdf"]);
    }

    #[test]
    fn a_sweep_takes_so_many_files_and_goes_so_deep() {
        let many = |n: usize| (0..n).map(|i| file(&format!("{i:05}.pdf"))).collect::<Vec<_>>();
        let found = walk(|_| Ok(many(FILES))).expect("lists");
        assert_eq!((found.files.len(), found.too_many, found.complete), (FILES, false, true));
        let found = walk(|_| Ok(many(FILES + 1))).expect("lists");
        assert_eq!((found.files.len(), found.too_many, found.complete), (FILES, true, false));
        // A folder in every folder, without end, and a file beside it.
        let found = walk(|_| Ok(vec![item("d", Sort::Folder), file("f.pdf")])).expect("lists");
        assert_eq!((found.files.len(), found.too_many, found.complete), (DEPTH + 1, true, false));
        assert_eq!(found.files.iter().map(|f| f.0.matches('/').count()).max(), Some(DEPTH));
    }

    #[test]
    fn i5_a_file_is_due_only_when_it_has_stood_still_for_ten_seconds() {
        let mut settling = Settling::default();
        let none = |_: &str| None;
        let mut at = |size, now| due(&listing(&[("a.pdf", size)], true), none, &mut settling, now).len();
        assert_eq!(at(1, 100), 0, "first sight");
        assert_eq!(at(1, 109), 0);
        assert_eq!(at(2, 110), 0, "it grew");
        assert_eq!(at(2, 119), 0);
        assert_eq!(at(2, 120), 1);
        assert_eq!(at(2, 130), 1, "until seen records it");
        assert_eq!(at(2, 50), 0, "the clock went back");
        assert_eq!(at(2, 60), 1);
        assert!(due(&listing(&[("a.pdf", 2)], true), |_| Some(stamp(2)), &mut settling, 200).is_empty(), "seen as it is");
        assert_eq!(due(&listing(&[("a.pdf", 3)], true), |_| Some(stamp(2)), &mut settling, 300).len(), 0);
        assert_eq!(due(&listing(&[("a.pdf", 3)], true), |_| Some(stamp(2)), &mut settling, 310), [("a.pdf".to_owned(), stamp(3))]);
    }

    #[test]
    fn a_wait_outlives_a_sweep_that_missed_the_file_only_if_it_was_not_complete() {
        for (complete, due_at_once) in [(false, 1), (true, 0)] {
            let mut settling = Settling::default();
            due(&listing(&[("a.pdf", 1)], true), |_| None, &mut settling, 0);
            due(&listing(&[], complete), |_| None, &mut settling, 5);
            assert_eq!(due(&listing(&[("a.pdf", 1)], true), |_| None, &mut settling, 10).len(), due_at_once);
        }
    }

    #[test]
    fn a_dropped_file_is_taken_once_it_is_older_than_ten_seconds() {
        assert!(!settled(100, 110));
        assert!(settled(100, 111));
        assert!(!settled(200, 100), "changed in the future");
    }
}
