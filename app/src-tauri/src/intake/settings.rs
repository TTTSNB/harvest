//! What belongs to this PC and not to the records: the folders, and what has been seen in them.
//! Both are kept sealed in the records folder. `seen` only saves reading: without it every file
//! is read again and nothing doubles, because a document is known by its hash.
use super::Code;
use harvest_core::{
    docs::{DocError, Docs, Small},
    model::{self, ids::{AccountId, DocumentId}},
    money::Money,
    sweep::Stamp,
    vault::{Left, Wanted},
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{collections::{BTreeMap, BTreeSet}, fs, path::{Path, PathBuf}};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LastGood {
    pub at: i64,
    pub length: i64,
    pub head: [u8; 32],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Settings {
    pub inbox: Option<PathBuf>,
    pub watched: Option<PathBuf>,
    pub paused: bool,
    pub backup: Option<PathBuf>,
    pub good: Option<LastGood>,
    /// Where the rolling check of the backup goes on.
    pub next: String,
    pub empty_inbox: bool,
    /// Where exports go; none: the default (W3-export 6.1).
    pub exports: Option<PathBuf>,
    /// The folders an export was written into and may have left parts in, each until nothing it speaks
    /// of is left: a start, and the next export, look there. One folder that is away (a stick that is
    /// not in) does not hold up another.
    #[serde(deserialize_with = "notes")]
    pub exporting: Vec<PathBuf>,
    /// The records he left when he started over or went back, each with its day and its head (W3-help
    /// 4.1). They stay on this PC, set aside, and each can be gone back to. Lost with the settings.
    pub earlier: Vec<LastGood>,
    /// Where the first steps stand: 3, or 0 for finished. Absent in older files (`first_step`).
    pub first: Option<u8>,
}

impl Settings {
    /// Where the first steps stand now: 3, or 0 for finished (W5-first-start 5.2). Where it was never
    /// written, a backup place that is set wins, so that nobody who already uses HARVEST is led through it;
    /// then no document in the records means the first steps are still to come.
    pub fn first_step(&self, has_documents: bool) -> u8 {
        match self.first {
            Some(step) => if step == 3 { 3 } else { 0 },
            None if self.backup.is_none() && !has_documents => 3,
            None => 0,
        }
    }
}

/// What was kept before there was a list: none, one folder, or the list.
fn notes<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Vec<PathBuf>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Kept {
        None(()),
        One(PathBuf),
        Many(Vec<PathBuf>),
    }
    Ok(match Kept::deserialize(from)? {
        Kept::None(()) => Vec::new(),
        Kept::One(folder) => vec![folder],
        Kept::Many(folders) => folders,
    })
}
/// How a file that was looked at ended.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Outcome {
    /// Stored: the document of this hash.
    Document([u8; 32]),
    NotTaken(Code),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SeenFile {
    size: u64,
    changed: i64,
    pub outcome: Outcome,
    /// He has read why it was not taken; a new entry, as for a changed file, says it again.
    #[serde(default)]
    pub dismissed: bool,
    /// Looked at again at the next sweep, though the file has not changed: what said "a zip file" before
    /// HARVEST could tell its own packet (`Seen::renewed`).
    #[serde(default)]
    pub recheck: bool,
}
impl SeenFile {
    pub fn new(stamp: Stamp, outcome: Outcome) -> SeenFile { SeenFile { size: stamp.size, changed: stamp.changed, outcome, dismissed: false, recheck: false } }
    pub fn stamp(&self) -> Stamp { Stamp { size: self.size, changed: self.changed } }
}

/// Which folder a path is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folder { Inbox, Watched }

#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Seen {
    inbox: BTreeMap<String, SeenFile>,
    watched: BTreeMap<String, SeenFile>,
    /// Dropped files and folders not yet taken in.
    pub dropped: Vec<PathBuf>,
    /// Every path ever dropped or chosen: nothing there is moved to the bin.
    pub was_dropped: Vec<PathBuf>,
    /// Inbox files moved to the bin, by path, noted before they move. One found again at its path
    /// was put back by him and stays.
    pub binned: BTreeMap<String, [u8; 32]>,
    /// Documents whose file he has put back.
    pub put_back: BTreeSet<[u8; 32]>,
    /// What he said of a document that is not filed yet, by document.
    pub said: BTreeMap<String, Said>,
    /// How far the list was brought up to what the program knows now (`renewed`).
    pub looked: u32,
}

/// The account he chose for a document, or the document whose account it is to share.
#[derive(Debug, Clone, PartialEq)]
pub enum Noted {
    Account(model::Account),
    /// "A new one" for several files is one account: the one the first of them makes.
    As(DocumentId),
}

/// What he said of a document, as it is used.
pub type Chosen = (Noted, Option<model::Listing>);

/// Before the name of the document whose account is shared.
const AS: &str = "of:";

/// What he said of a document that is not filed yet, as it is kept, and his word that a list is complete: its rows and
/// what left him and came in, in cents. Kept so that a restart does not lose his answer.
#[derive(Debug, Default, Clone, PartialEq, Serialize, Deserialize)]
pub struct Said {
    pub account: Option<String>,
    pub word: Option<(u32, i64, i64)>,
}
/// What `Seen::renewed` brings the list up to.
const LOOKED: u32 = 1;

impl Seen {
    /// A list kept by a program that did not know its own packets: each file that was left where it was as
    /// "a zip file" is looked at once more, so that a packet he had dropped in before counts as what it is.
    /// What he had dismissed stays dismissed if the answer is the same (`take::note`).
    pub fn renewed(mut self) -> Seen {
        if self.looked < LOOKED {
            for file in self.inbox.values_mut().chain(self.watched.values_mut()) {
                file.recheck |= file.outcome == Outcome::NotTaken(Code::Archive);
            }
            self.looked = LOOKED;
        }
        self
    }
    pub fn folder(&self, which: Folder) -> &BTreeMap<String, SeenFile> {
        match which { Folder::Inbox => &self.inbox, Folder::Watched => &self.watched }
    }
    pub fn folder_mut(&mut self, which: Folder) -> &mut BTreeMap<String, SeenFile> {
        match which { Folder::Inbox => &mut self.inbox, Folder::Watched => &mut self.watched }
    }
    /// Adds what was kept to what has been noted since: the newer note of a file wins.
    pub fn merge(&mut self, kept: Seen) {
        for (path, file) in kept.inbox { self.inbox.entry(path).or_insert(file); }
        for (path, file) in kept.watched { self.watched.entry(path).or_insert(file); }
        for path in kept.dropped {
            if !self.dropped.contains(&path) { self.dropped.push(path); }
        }
        for path in kept.was_dropped {
            if !self.was_dropped.contains(&path) { self.was_dropped.push(path); }
        }
        for (path, hash) in kept.binned { self.binned.entry(path).or_insert(hash); }
        self.put_back.extend(kept.put_back);
        for (document, said) in kept.said { self.said.entry(document).or_insert(said); }
        self.looked = self.looked.max(kept.looked);
    }
    pub fn choice(&self, sha256: &[u8; 32]) -> Chosen {
        let Some(said) = self.said.get(DocumentId::of(sha256).as_str()) else { return (Noted::Account(model::Account::ByRule), None) };
        let account = match said.account.as_deref() {
            None => Noted::Account(model::Account::ByRule),
            Some("new") => Noted::Account(model::Account::New),
            Some(a) => match a.strip_prefix(AS) {
                Some(first) => DocumentId::parse(first).map_or(Noted::Account(model::Account::ByRule), Noted::As),
                None => Noted::Account(AccountId::parse(a).map_or(model::Account::ByRule, model::Account::Existing)),
            },
        };
        // The ends are not compared: his word is the figures.
        let word = said.word.map(|(rows, out, into)| model::Listing { rows, out: Money::from_cents(out), into: Money::from_cents(into), ends: [1, rows] });
        (account, word)
    }
    /// Whether a new account is still to be made for this document.
    pub fn new_for(&self, sha256: &[u8; 32]) -> bool {
        self.choice(sha256).0 == Noted::Account(model::Account::New)
    }
    /// Notes what he said; `false`: that was already noted, or there is nothing to note.
    pub fn note_choice(&mut self, sha256: &[u8; 32], (account, word): &Chosen) -> bool {
        let account = match account {
            Noted::Account(model::Account::ByRule) => None,
            Noted::Account(model::Account::New) => Some("new".to_owned()),
            Noted::Account(model::Account::Existing(a)) => Some(a.as_str().to_owned()),
            Noted::As(first) => Some(format!("{AS}{}", first.as_str())),
        };
        let said = Said { account, word: word.map(|l| (l.rows, l.out.cents(), l.into.cents())) };
        if said == Said::default() { return false; }
        let key = DocumentId::of(sha256).as_str().to_owned();
        self.said.insert(key, said.clone()) != Some(said)
    }
    /// The document is done with. `false`: nothing was noted of it.
    pub fn forget_choice(&mut self, sha256: &[u8; 32]) -> bool {
        self.said.remove(DocumentId::of(sha256).as_str()).is_some()
    }
}

/// Why something kept is not to be had.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// It is there and will never be made out.
    Damaged,
    /// It cannot be read now.
    Unreadable,
}

/// What is kept; none kept is the default.
fn kept<T: DeserializeOwned + Default>(docs: &Docs, what: Small) -> Result<T, Kept> {
    match docs.kept(what) {
        Ok(None) => Ok(T::default()),
        Ok(Some(text)) => serde_json::from_slice(&text).map_err(|_| Kept::Damaged),
        Err(DocError::Damaged) => Err(Kept::Damaged),
        Err(_) => Err(Kept::Unreadable),
    }
}
fn keep<T: Serialize>(docs: &Docs, what: Small, value: &T) -> Result<(), DocError> {
    // A path that is not Unicode cannot be written down.
    docs.keep(what, &serde_json::to_vec(value).map_err(|_| DocError::Io)?)
}

/// What the exchange of records leaves to the small files, once the new records are open: the
/// half-typed answers go, what he said of files not read yet goes, and the list of the records
/// he left is brought up to date. Each part can be done again, so a stop at any point is mended by
/// the next start. `false`: something could not be done now; the note stays, and the next start tries again.
pub fn after_exchange(docs: &Docs, wanted: Wanted, left: Option<Left>) -> bool {
    // The list is read before anything is wiped: if it cannot be read now, nothing is, and the note stays.
    let listed = load(docs);
    if matches!(listed, Err(Kept::Unreadable)) { return false; }
    // Once only: when the list holds these very records he left, this was done, and what he has typed since
    // is his. Records of the same head left at another time are another leaving.
    if let (Some(left), Ok(settings)) = (left, &listed) {
        if settings.earlier.iter().any(|e| (e.at, e.length, e.head) == (left.at, left.length, left.head)) { return true; }
    }
    if docs.forget(Small::Page).is_err() { return false; }
    match load_seen(docs) {
        Ok(mut seen) if !seen.said.is_empty() => {
            seen.said.clear();
            if save_seen(docs, &seen).is_err() { return false; }
        }
        Err(Kept::Unreadable) => return false,
        // Nothing said, or nothing to be made out of what was kept: nothing is brought along.
        _ => {}
    }
    match listed {
        Ok(mut settings) => !(bring_up_to_date(&mut settings.earlier, wanted, left) && save(docs, &settings).is_err()),
        // Settings that cannot be made out hold no list: there is nothing to bring up to date.
        Err(_) => true,
    }
}

/// The line he asked to go back to is on the list and the records are not on this PC: it goes off the list.
pub fn forget_earlier(docs: &Docs, length: i64, head: [u8; 32]) -> bool {
    let Ok(mut settings) = load(docs) else { return false };
    let before = settings.earlier.len();
    settings.earlier.retain(|e| !(e.length == length && e.head == head));
    settings.earlier.len() == before || save(docs, &settings).is_ok()
}

/// The set he goes back to leaves the list, because he is in it; the set he leaves joins it. Once only.
fn bring_up_to_date(list: &mut Vec<LastGood>, wanted: Wanted, left: Option<Left>) -> bool {
    let before = list.len();
    if let Wanted::Back { length, head } = wanted {
        list.retain(|e| !(e.length == length && e.head == head));
    }
    let mut changed = list.len() != before;
    if let Some(left) = left {
        match list.iter_mut().find(|e| e.length == left.length && e.head == left.head) {
            // The same records, left again: the line has the time of the last leaving.
            Some(line) => {
                changed |= line.at != left.at;
                line.at = left.at;
            }
            None => {
                list.push(LastGood { at: left.at, length: left.length, head: left.head });
                changed = true;
            }
        }
    }
    changed
}

pub fn load(docs: &Docs) -> Result<Settings, Kept> { kept(docs, Small::Settings) }
pub fn load_seen(docs: &Docs) -> Result<Seen, Kept> { kept::<Seen>(docs, Small::Seen).map(Seen::renewed) }
pub fn save(docs: &Docs, settings: &Settings) -> Result<(), DocError> {
    keep(docs, Small::Settings, settings)
}
pub fn save_seen(docs: &Docs, seen: &Seen) -> Result<(), DocError> {
    keep(docs, Small::Seen, seen)
}

/// The folder he chose, with its links resolved, if it can be used beside `others`: the records
/// folder and the folders already in use. None may lie inside another.
///
/// # Errors
/// `PlaceUnusable`: it is not a folder that opens. `PlaceOverlap`.
pub fn place(chosen: &Path, others: &[&Path]) -> Result<PathBuf, Code> {
    let found = fs::canonicalize(chosen).map_err(|_| Code::PlaceUnusable)?;
    fs::read_dir(&found).map_err(|_| Code::PlaceUnusable)?;
    for other in others {
        let other = fs::canonicalize(other).unwrap_or_else(|_| other.to_path_buf());
        if found.starts_with(&other) || other.starts_with(&found) || same_below(&found, &other) || same_below(&other, &found) {
            return Err(Code::PlaceOverlap);
        }
    }
    Ok(found)
}

/// Whether `inner` or a folder above it is the very folder `outer`, by what the file system says and
/// not by the spelling of the path: a drive letter mapped twice, or a link, names one folder twice.
fn same_below(inner: &Path, outer: &Path) -> bool {
    inner.ancestors().any(|folder| same_file::is_same_file(folder, outer).unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::intake::fixture::Home;

    fn some() -> Settings {
        Settings {
            inbox: Some("in".into()), watched: Some("drive".into()), paused: true, backup: Some("stick".into()),
            good: Some(LastGood { at: 5, length: 3, head: [7; 32] }), next: "ab".into(), empty_inbox: false,
            exports: Some("papers".into()), exporting: vec!["papers/2025".into()],
            earlier: vec![LastGood { at: 9, length: 2, head: [8; 32] }], first: Some(3),
        }
    }

    #[test]
    fn settings_and_seen_come_back_as_they_were_kept() {
        let home = Home::new();
        assert_eq!(load(&home.docs), Ok(Settings::default()), "none kept is none lost");
        assert!(!Settings::default().empty_inbox, "nothing leaves a folder until he says so");
        save(&home.docs, &some()).expect("keeps");
        assert_eq!(load(&home.docs), Ok(some()));
        let mut seen = Seen::default();
        let stamp = Stamp { size: 4, changed: 9 };
        seen.folder_mut(Folder::Inbox).insert("a.pdf".into(), SeenFile::new(stamp, Outcome::Document([1; 32])));
        seen.folder_mut(Folder::Watched).insert("d/b.zip".into(), SeenFile::new(stamp, Outcome::NotTaken(Code::Archive)));
        seen.dropped.push("dropped".into());
        save_seen(&home.docs, &seen).expect("keeps");
        let back = load_seen(&home.docs).expect("reads");
        // Kept by a program that did not know its own packets: each zip is looked at once more.
        assert_eq!(back, seen.clone().renewed());
        assert!(back.folder(Folder::Watched)["d/b.zip"].recheck && !back.folder(Folder::Inbox)["a.pdf"].recheck);
        assert_eq!(back.folder(Folder::Watched)["d/b.zip"].stamp(), stamp);
    }

    #[test]
    fn i6_damaged_settings_and_seen_are_told_from_ones_that_cannot_be_read_now() {
        let home = Home::new();
        save(&home.docs, &some()).expect("keeps");
        save_seen(&home.docs, &Seen { dropped: vec!["x".into()], ..Seen::default() }).expect("keeps");
        for name in ["settings.sealed", "seen.sealed"] {
            let path = home.dir.path().join("records").join(name);
            let mut bytes = fs::read(&path).expect("is there");
            *bytes.last_mut().expect("bytes") ^= 1;
            fs::write(path, bytes).expect("writes");
        }
        assert_eq!(load(&home.docs), Err(Kept::Damaged));
        assert_eq!(load_seen(&home.docs), Err(Kept::Damaged));
        // Sealed and not what is expected there.
        home.docs.keep(Small::Settings, b"[1]").expect("keeps");
        assert_eq!(load(&home.docs), Err(Kept::Damaged));
        // A folder in its place: reading fails, and nothing says the file is bad.
        let path = home.dir.path().join("records").join("settings.sealed");
        fs::remove_file(&path).expect("removes");
        fs::create_dir(&path).expect("makes");
        assert_eq!(load(&home.docs), Err(Kept::Unreadable));
    }

    #[test]
    fn a_new_folder_must_exist_and_lie_neither_inside_nor_around_another() {
        let dir = tempfile::tempdir().expect("a folder");
        let at = |p: &str| dir.path().join(p);
        for p in ["records", "inbox/below", "free"] { fs::create_dir_all(at(p)).expect("makes"); }
        fs::write(at("a file"), b"x").expect("writes");
        let others = [at("records"), at("inbox")];
        let others: Vec<&Path> = others.iter().map(PathBuf::as_path).collect();
        assert_eq!(place(&at("free"), &others), Ok(fs::canonicalize(at("free")).expect("resolves")));
        for inside in ["inbox", "inbox/below", "records", "free/../inbox"] {
            assert_eq!(place(&at(inside), &others), Err(Code::PlaceOverlap), "{inside}");
        }
        assert_eq!(place(dir.path(), &others), Err(Code::PlaceOverlap), "around");
        assert_eq!(place(&at("not there"), &others), Err(Code::PlaceUnusable));
        assert_eq!(place(&at("a file"), &others), Err(Code::PlaceUnusable));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(at("inbox"), at("free/link")).expect("links");
            assert_eq!(place(&at("free/link"), &others), Err(Code::PlaceOverlap), "a link is resolved");
        }
    }
}
