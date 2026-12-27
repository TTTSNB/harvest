# W1-intake: stored documents, the queue, watched folders, backup and restore

Plan: `docs/plan/PLAN.md` D7, D9, D14 to D20, section 3 (Records, Documents, Backups, Intake), section 4, gates G6 to G8. Builds on `W0-shell` (keys, worker), `W0-reader` and `W0-model`; `W1-updater` uses its backup. Written and reworked 2026-12-22, after an independent review. This file is public. Every example in it is invented.

**Questions for the owner: none.** Two points for the maintainer:
- A changed file: he is asked only when the new content collides with something in force (`Replaces`, `Overlaps`, `MayRepeat`, `ReportDisagrees`). Many people save every month under the same name. Nothing can count twice without a question.
- `trash` 5.4.2, which moves inbox files to the Recycle Bin, calls itself its final release. Section 3 says why it is still the right choice.

## 1. Goal and parts
A file on his PC is sealed, recorded, read, and backed up, without a click. HARVEST can be closed, killed or unplugged at any moment, and no document is lost or counted twice.

| Part | What | Needs on `main` |
|---|---|---|
| **0. Journal** (section 4) | compressed rows, a log that is always emptied | nothing new. Built first |
| **A. Store and backup** (5, 6) | sealed documents, kinds, backup, restore, slot repair; core only | Part 0, `W0-model` |
| **B. Engine** (7 to 10) | sweeps, queue, reader thread, commands, contract files | Part A |
| **C. Screens** (11, 12) | Documents, Settings, status bar, questions, restore screen, inbox emptying | Part B |

One builder takes one part. Tests come first and are seen to fail on their assertion. **Coverage: 95% of lines in every new file with logic in Parts 0, A and B**, `app/src-tauri/src/intake/` included; Part B adds that step to `app.yml`.

**First steps on GitHub's Windows machine.** Each runs before the code that rests on it, by hand-started workflow. Results go to `docs/measurements/intake-on-windows.md`.

**What was kept (2026-12-25).** That file was never written, and the figures of this table were not kept. The workflow runs of 2026-12-23 and 2026-12-24 were read (`gh run list`, `gh run view --log`, read only): the runs of the branches `probe/*` (screens, ledger, workbook generator, list of work, pictures, exports, the stopped installer) and `spike/*` did other work, and the logs of three `app` runs of `w1/intake-engine` and `w1/intake-screens` hold no line of a backup cycle, a read-only or FAT32 or exFAT disk, a drag, or the Recycle Bin. No time, memory or wait of this table is known from them, and nothing is written down here that was not seen. What exists on Windows: the store at 500,000 triples (`docs/measurements/store-and-shapes.md`). Backup and restore in the installed app: `app/smoke/backup.mjs` (`W4-release` T4). The rows above are still to be run, or dropped by a decision.

| Part | Try | If it fails |
|---|---|---|
| A | one backup cycle at the S1 size (500,000 triples) while another connection commits: time, peak memory, longest wait of a commit | over 10 seconds: backups every 15 minutes instead of 2 minutes after a change |
| A | a read-only backup folder on a write-protected virtual disk: `find` and restore | stop and report: restore must not need to write there |
| A | virtual disks with FAT32 and exFAT: write, flush, rename, 10,000 sealed files, a failed hard link | refuse that kind of disk, with `place_unusable` |
| B | files and a folder dropped on the installed window, with its real settings, by a small helper that drags them: do the paths reach Rust? | "Choose files" only. If the runner cannot drag at all, it joins the hand list in section 9 |
| B | the installed app reads one committed statement with the bundled PDFium | stop and report |
| C | `trash`: an ordinary file; one held open as in section 11; the bin switched off for the drive; a file larger than the bin | held: the hidden subfolder of section 11. Deleted for good in any case: no Recycle Bin; files move to a subfolder `Added to HARVEST` of the inbox, which is not swept |

**Settled here, with the reason**

| Choice | Why |
|---|---|
| Order is always: sealed file, journal row, reading, backup, Recycle Bin | A crash leaves work to finish, never a fact without its document |
| The queue is not stored. A document without a reading by this reader version is still to be read | A stored queue can disagree with the records. After an update that reads more, old files queue themselves |
| Each sealed file holds its own name and date | One without a journal row is taken in at the next start. "Start over" can rebuild from the files alone |
| Folders are swept on a timer, without change notifications | Microsoft documents that notifications can be dropped and that the program must then list the folder; so the sweep is needed anyway |
| The page asks for the status once a second. No events | The page has no permission to listen, and a lost event cannot leave a wrong number on screen |
| PDFium stays in the app for now | Section 8 |

## 2. Files
| File | Part | Content |
|---|---|---|
| `crates/core/src/journal.rs`, `graph.rs` | 0, A | 0: `append`, `replay`, `Records::load`. A: `head_at`, `mend_slot`, passed through by `Records` |
| `crates/core/src/docs.rs`, `kind.rs`, `backup.rs`; `vault.rs` | A | sealed files; what a file is; backup, check, find. `Opened::docs`, `restore`, `RecordsGone`, more names to sweep |
| `crates/core/src/model/{build,query,ids}.rs` | A | section 5, "Additions to the model" |
| `crates/core/Cargo.toml`; `tests/{journal,docs,backup}.rs`; `fixtures/backup-1/` | 0, A | crates; tests; the committed backup |
| `crates/core/src/sweep.rs` | B | which files to take: a pure function |
| `app/src-tauri/src/intake/{mod,take,read,places,settings}.rs` | B | threads, reading, folders, settings |
| `app/src-tauri/src/{worker,commands,main}.rs`, `Cargo.toml`, `tauri.windows.conf.json`, `tauri.macos.conf.json` | B | wiring; PDFium as a bundled resource, from `tools/fetch_pdfium.py` |
| `app/src/contract/{intake,documents,settings,questions,restore}.json` | B | written by a test, as in `W0-shell` A2 |
| `app/src/screens/{Documents,Settings,Restore}.tsx`, `shell/StatusBar.tsx`, `messages.ts`, tests; `app/src-tauri/src/recycle.rs` | C | section 11 |
| `app/smoke/`, `.github/workflows/app.yml` | A, B, C | first steps; coverage; section 12 |

**Order in `main` and at the start**, for this spec and `W1-updater` alike: crash-report settings; Tauri with the single-instance plugin first; then in `setup` the updater's start check; the worker; the window. Intake starts when the worker's screen becomes `open`. `Session` then holds a `Model`, made from `Opened::records`.

## 3. New crates
| Crate | Version, licence | Why | Settings |
|---|---|---|---|
| `zstd` | `=0.13.3`, MIT; with `zstd-safe` and `zstd-sys`, BSD | compressed rows; the version measured in S1. 0.13.6 changes its licence to BSD-3-Clause and is not needed. Compiles C, as `rusqlite` already does | `default-features = false`: no old formats, no dictionary builder |
| `rfd` | `=0.18.0`, MIT | the system's "choose" windows, called from Rust, so the page never gets a path or a permission. On macOS from the main thread | `default-features = false` |
| `trash` | `=5.4.2`, MIT | the Recycle Bin. This version uses `ITransferSource::RecycleItem`, which leaves a file alone when it cannot be recycled. The usual call, `IFileOperation::DeleteItem`, then deletes for good, as its source explains | `default-features = false`, `coinit_apartmentthreaded`; on macOS `DeleteMethod::NsFileManager` |
| `serde_json` | 1, MIT or Apache-2.0 | settings; a test dependency today, and in the tree through Tauri | |

`rusqlite`'s feature `backup` moves to a normal dependency. `cargo tree` for both systems shows no network crate below any of these, and there is no network call in the source of `rfd` or `trash`. `trash` is unmaintained from now on: keep the exact version; if it ever fails to build, copy its one function (MIT) into a file of ours.

# Part 0: journal

## 4. Compressed rows and an empty log
**Payload.** Today a row's payload starts with the length of its removals as eight bytes, so its first byte is always 0. That byte now says what follows:
```
0      as today, uncompressed. Old rows stay readable for good
1      length of the plain payload (u32 big-endian) || one zstd frame, level 3
other  the row does not decode: damaged
```
`append` compresses, then seals. It keeps the plain form only if that starts with 0 and is not longer. `replay` hands out plain payloads. The chain and the sealing do not change. A change over 64 MiB is refused before anything is written. When reading, a stated length over 64 MiB is refused before memory is taken, and the frame must give exactly that length. `user_version` stays 1: no build has been released that knows only the old form.

**Loading**, decision J1 of `store-and-shapes.md`. The bulk loader is fast and cannot remove. First pass: check each row, note the subject, predicate and graph of each removed line, keep the row compressed. Second pass: load the added lines through the bulk loader, but set aside every line in a noted place. Last: apply those and all removals in row order. **Never match a removal by its text**, as the spike did: the store keeps one form of a number, so a row may remove `91.3` where an earlier one added `91.30`, and a text match would bring the removed amount back. `Journal::open` keeps its own check; that second reading costs little on compressed rows.

**The log.** After each commit `append` runs `PRAGMA wal_checkpoint(TRUNCATE)`, so `records.harvest` alone is complete and its `-wal` is empty. **Set the busy timeout to 0 for this one statement:** `rusqlite` waits 5 seconds by default, and while a backup reads, every answer would wait that long. "Busy" is not an error: the next commit empties the log, and the end of each backup asks for it once more. A checkpoint that fails otherwise is ignored too: the change is already safe in the log. Opening the file leaves one page in the log, so a copy is taken by SQLite's backup and never by copying the file. Before a change is written it is read back and compared, because a row that cannot be read would close the whole file.

**Tried** on the Mac with the core's own journal, invented data, 492,000 triples in 7,100 rows: the old way opened in 2.5 s, this way in 1.8 s with the same graph, 20 of the rows being old ones. Emptying the log took 4 ms, 10 ms at worst; beside an open reader it waited 5.2 s with the default timeout and nothing without. The S1 data, more like real records, shrank from 390 to 50 MB.

| Id | Kind | Test and exact expectation |
|---|---|---|
| J1 | happy | a file written by the code before this part (kept as bytes in the test) gives the same rows and graph; new rows are added to it |
| J2 | property | 300 seeded histories, lines removed and added again included: the graph equals row-by-row application |
| J3 | negative | a frame cut at any byte, a length too high, too low or above the limit, first byte 2, each correctly sealed: `Damaged`, no panic, nothing allocated for the length alone. A change of 64 MiB and one byte: refused, the journal unchanged |
| J4 | edge | after each of 50 commits the `-wal` is absent or empty, and a copy of `records.harvest` alone opens with every row. With a second connection inside a read, 20 commits succeed with the busy timeout at 0 during the checkpoint (read back, not timed); afterwards one commit empties the log |
| J5 | crash | killed at a random moment, 1,000 runs (G6): every row whose `append` returned is there |

**Done when** the commands in `ci.yml` pass on the Mac and on both systems in CI; `journal.rs` and `graph.rs` come off the coverage exception list there and reach 95%.

# Part A: store and backup

## 5. The document store
**Place.** `documents` inside the records folder. One file per document, `<64 hex>.sealed`. Nothing is ever deleted from it in this version. **Name.** `SHA-256("harvest-document-name-1" || data key (32) || SHA-256 of the file (32))`. A plain hash as the name would let anyone who has the same file show that he holds it. File sizes and dates stay visible; accepted.

**Bytes**, version 1:
```
note   = time added (i64 seconds, big-endian) || file name (UTF-8)
plain  = file bytes || note || length of note (u32 big-endian)
sealed = XChaCha20-Poly1305(data key, nonce = 24 random bytes, plain, associated data = "harvest-document-1" || name (32 raw bytes))
file   = 0x01 || nonce (24) || tag (16) || ciphertext
```
The note is at the end so that sealing works in one buffer. The name in the associated data catches two files swapped on disk. The same cipher and key as the journal; each use has its own associated-data text.

**Known answer**, computed in Rust with `chacha20poly1305` 0.10.1 and separately in Python with PyNaCl. Data key `44`x32, nonce `33`x24, file `%PDF-1.4 invented`, added 1767607200, name `card 2025-01.pdf`. If your code gives anything else, the code is wrong: stop and report.
```
SHA-256 = d3dd4eff6b51659883754487ab7a122ab89ccecc30afad6c7e34947decefbb3f
name    = 54a2c0c844d367585adfb9294644b4ac61741f6b44a24fdc2d1cc945805fbfd3
file    = 01 || 33 x 24 || a520c1bb2331e779d5d7b041827b9fcc || e746765cc59c40011197e2fff3ab3d3e4260d3e54876df7fe4ffaaa160d8c553c0c9816bda699f5e326260ac4d
```

**Put.**
1. If the final name exists and opens, done: it is the same file. If it exists and does not open, go on and replace it.
2. Write `<name>.<writer>.new`, flush, rename to the final name, flush the final file, and on macOS the folder. While Windows says the file is busy (sharing or lock violation, access denied), try again as `vault.rs` does, reads included. `<writer>` is 24 hex digits, new for each write: the first 16 are one random value per run of the program. Two threads that put the same file never write one file. `put` says done only after the file under the final name was read back and opened.
3. Only then may a journal row name the document.

**Crash or damage**

| Left behind | Next start |
|---|---|
| `<64 hex>.<writer>.new` of an earlier run, or `<64 hex>.new` | removed. Only these exact forms. One whose writer belongs to this run is left: the writer may still be at work |
| a sealed file without a row (an *orphan*) | opened; if key, name and hash fit, its row is written with the name and date from its note. If it does not open, it stays and is not counted: it may belong to other records |
| a row without its sealed file, or with a damaged one | cannot come from a crash in this order. Fetched from the backup if one is within reach. Otherwise put again when the file is seen: `seen` entries of a missing document are ignored, and `put` runs for a known hash while its document is missing. Until then `document_missing` on its row. Facts read from it stay |

The start compares names only, which is one folder listing. Contents are checked when read, when backed up, and by "Check backup". A document that does not open when read counts as missing from then on.

**Limits.** 100,000,000 bytes for one file; larger ones are not taken in (`too_big`). A file is held once in memory while sealed. At most three are open at a time (section 7), so 300 MB at worst and a few MB as a rule. Measured on the maintainer's Mac: 100 MB hashed in 0.36 s, sealed in 0.33 s, opened in 0.31 s.

**Kinds**, from the content. `kind::of(&[u8]) -> Kind { media_type, class }`.

| Class | Content | What happens |
|---|---|---|
| Read now | `%PDF-` in the first 1,024 bytes | stored, read |
| Later | JPEG, PNG, TIFF, WebP, GIF, HEIC and HEIF (`ftyp` with `heic`, `heix`, `hevc`, `mif1`, `msf1`); zip holding `[Content_Types].xml` and `xl/` or `word/`; old Office files (`D0 CF 11 E0`); text without zero bytes | stored, waits for its reader |
| Unknown | anything else | stored, shown as not readable: nothing is dropped |
| Not taken | see below | stays where it is, listed with the reason |

- The stored type only sorts and labels. **Every reader decides from the bytes**, now and later, and never from `h:mediaType`, which is a guess made once.
- Not taken: 0 bytes (`empty`); other zip, RAR and 7z (`archive`; W1 does not unpack, he is asked to); programs, `MZ` (`program`); Windows shortcuts, by the first 20 bytes of the link format (`shortcut`); Google's `.gsheet`, `.gdoc`, `.gslides`, `.gform`, `.gdraw` (`google_link`). The last are the one case decided by name, before opening: they hold only a link, and opening one on Google's drive may fail.
- Not listed at all, because they are not finished files or not his: hidden and system files, names beginning with `~$` or `.`, `desktop.ini`, `Thumbs.db`, endings `.tmp`, `.part`, `.partial`, `.crdownload`, folders `.tmp.driveupload` and `.tmp.drivedownload`, and HARVEST's own `.sealed` and `.harvest` files.
- A PDF with an unknown layout, or with no text, is not a fault: it is a receipt, a form or a scan. It is stored, gets its refused reading, and shows as waiting. A locked or damaged PDF is stored too and says what to do.

**Additions to the model** (`W0-model` has no way to record a file that nobody has read)
```rust
pub fn store_change(m: &Model, f: &File, cx: &mut Context) -> Result<Option<Built>, BuildError>;  // the h:Document alone; None if known
// Refused gains `Stopped`, name "reader-stopped". State gains `Waiting`: no reading.
pub struct DocRow { pub id: DocumentId, pub name: String, pub added: Time, pub bytes: u64, pub media_type: String, pub state: State,
    pub period: Option<[Date; 2]>, pub lines: u32, pub account: Option<AccountId>, pub read_by: Option<u32> }   // highest h:readerVersion
fn documents(&self) -> Vec<DocRow>;                      // Model; by time added, then name, then IRI
impl DocumentId { pub fn of(sha256: &[u8; 32]) -> Self; pub fn sha256(&self) -> [u8; 32]; }
```
`statement_change` and `refused_change` on a document stored this way add what is missing (`h:pageCount`, the reading) and keep its first name and `h:addedAt`. For an orphan, `Context::now` is the time in its note. `DocumentId::sha256` is the one exception to "nothing is ever read out of an IRI". No new term, so the model version stays 1.

```rust
// docs.rs
pub struct Docs { /* folder, key, file steps */ }        // Send + Sync, shared as Arc; no Debug; the key is wiped on drop
pub struct Sealed { pub bytes: Vec<u8>, pub name: String, pub added: i64 }
pub enum DocError { Missing, Damaged, TooBig, Full, Io }
impl Docs {
    pub fn put(&self, sha256: &[u8; 32], bytes: Vec<u8>, name: &str, added: i64) -> Result<(), DocError>;
    pub fn get(&self, sha256: &[u8; 32]) -> Result<Sealed, DocError>;          // key, name and hash all checked. For the reader now, the page view in W3
    pub fn look(&self, known: &[[u8; 32]]) -> Result<Look, DocError>;          // names only; removes *.new
    pub fn adopt(&self, orphan: &Orphan) -> Result<([u8; 32], Sealed), DocError>;
    pub fn keep(&self, what: Small, plain: &[u8]) -> Result<(), DocError>;     // small sealed files: Settings, Seen, Reading (section 7)
    pub fn kept(&self, what: Small) -> Result<Option<Vec<u8>>, DocError>;      // Damaged is an answer, not an end
}
pub struct Look { pub orphans: Vec<Orphan>, pub missing: Vec<[u8; 32]> }
```
`keep` writes `settings.sealed`, `seen.sealed` and `reading.sealed` in the records folder: the same layout and steps, with associated data `"harvest-settings-1"`, `"harvest-seen-1"` or `"harvest-reading-1"`. `Vault` makes `Docs` inside `start`, `finish`, `recover` and `restore`; no new way to the raw key is added.

## 6. Backup and restore
**What it is.** A folder `HARVEST backup 3F9A-C1B2` (the number on his sheet) in a place he chooses:
```
documents/<first 2 hex>/<64 hex>.sealed                  the same bytes as in the store
records 2026-12-22 140233 00001234 9f3a21c7.harvest      a complete copy of the records: UTC time, journal length, first 8 hex digits of the head hash
```
Sealed files never change, so only new ones are copied; one large archive would send everything to Drive each time. The 256 subfolders are there because a FAT32 folder holds only about 9,300 such names. A records file carries both key rows, so this folder and the recovery sheet open everything. No key and no plain name is in it.

**Two histories.** After a restore, or "Start over", one folder holds files of two journals, and length says nothing about order. The time in the name does: `make` uses the clock, or one second after the newest name there if the clock is behind it. `find` orders by that time and by nothing else, newest first, and shows date and time of each; older ones appear under "Earlier backups". The hash in the name keeps apart two files of one length.

**One backup** (`make`), on its own thread with its own read-only connection.
1. **Sheet first.** If the live slot-2 proof does not hold, look for a good row (below) and mend it. If there is none, stop: `NoSheet`. Every records file that is ever written can therefore be opened by the sheet.
2. Copy the records with SQLite's online backup, all pages in one step, to `backup.<writer>.new` in the records folder. Set `journal_mode=DELETE` on it and close it, so that it is one file.
3. Prove that copy: it opens with the data key, its chain is whole, its head equals the live head at that length (`head_at`, asked from the worker), the slot-2 proof holds on it. An equal head proves equal rows, so the same graph; no second graph is built.
4. Only now ask the worker for the list of documents. It may hold a few more than the copy, never fewer. For each one not at the destination: open it (this proves it), write `<name>.new`, flush, rename, read back, compare. Check that all are there with the right size.
5. **Rolling check:** open 20 documents of the backup, going on by name from where the last backup stopped. A bad one is copied again.
6. Copy that file, a piece at a time and compared, to the destination in the same way, last. Then old `.new` files there are removed: only those more than 24 hours older than the records file just written, because another computer may be writing to the folder now. The time is the folder's own; core has no clock.
7. Save time, length, head and place in the settings. Keep the newest 10 records files and the newest of each of the last 12 months; delete others of exactly this name form, never the newest one, and never one marked `.keep` (the backup made just before "Start over" or "Go back", `W3-help` 4.4), which is not counted among the ten. Documents in the backup are never deleted.

- **A lost document blocks nothing.** If one is missing or damaged both here and in the backup, the rest goes on, the records file is written, and the backup is good for everything it holds. `Good::missing` counts such documents; they show on their own rows and as `documents_missing`, not as a failed backup.
- **"Backed up" means** that the live head at the remembered length equals the remembered head. The length alone could belong to another history. A restore clears the memory and starts a backup.
- **When.** Two minutes after the last change, when nothing is being taken in or read; every 15 minutes during a long intake; after a start with changes not backed up; on "Back up now"; when the updater asks. If the place is gone: `backup_place_missing`, tried again every minute without a sound. After 7 days without a good backup the status bar warns.
- **Where.** He chooses; HARVEST proposes nothing. Refused, with `place_overlap`: a folder inside, or around, the records folder, the inbox or the watched folder. A separate folder in Google Drive is allowed. "Good" then means written and read back there; Google's app uploads it when it is online, and the text says so.
- **Check backup** (a button): opens every sealed file and mends bad ones, copies the newest records file here, loads it and runs `check::all`. This builds a second graph beside the live one: about 216 MB more at 500,000 triples (S1), and an estimated 7 seconds on Windows. The updater does not call it.
- **Nothing in the backup folder is ever opened with SQLite.** SQLite writes beside a file it opens, and fails on a protected disk. Every records file is first copied to `restore.<writer>.new` in the records folder and opened there. `find` reads names only.
- **Slot repair.** `good_slot` copies records files here, newest first, and returns the first slot-2 row of the same store whose proof stands under the data key. It is a function inside `backup.rs`. The worker writes it through the journal's own connection, so no second writer exists. His paper works again and he does nothing. A new sheet, for when no backup has the row, stays reserved.

**A document that cannot be read here.** `make` reads through every local document it does not open, so that one that cannot be read is counted in `unread` each time, never passed in silence. `fetch` and `check`, when the backup has a proved copy, rename the unreadable file to `<name>.<writer>.aside` (never replace or delete it) and put the good copy in its place; if that fails it gets its name back and stays `unread`.

**Restore.** Offered on the set-up screen ("I have a backup") and on `damaged`, `no_key_possible` and `records_gone`.
1. He picks the folder and types the eight words. Copy the newest records file to `restore.<writer>.new`; the words open its slot 2 and give the data key. **A file of the backup that cannot be read is never passed over in silence,** here or in step 3: the answer is `FileUnread { file }`, and he may go on by leaving that file out of the list.
2. **The records here first.** If `records.harvest` is here, this key fits its store proof, and it opens with a whole chain, compare its chain with that of the file of step 3, by `head_at`. Nothing is written while looking.
   - The head here is a row of the file's chain and the file has more rows: the file is the same history further on. Go on with steps 4 to 6, which set the records here aside.
   - The file's head is in the chain here (equal included), or no file of the backup loads: only keys were lost. Mend slot 2, save slot 1, fetch missing documents, open the records here.
   - Neither: the two have gone different ways. Change nothing and answer `Parted { here, backup }`, each with its number of rows, the head at that length and the latest time written in it, so that the screen can ask him.
   - `records.harvest` is here and cannot be read after the retries: change nothing and answer `LiveUnread { backup }`.
   - **His answer** is `restore_parted(side, shown, …)`, with the figures he was shown. `Here` keeps the records here: key saved, key row mended, missing documents fetched, opened with his words (`Unread` if they cannot be read). `Backup` sets them aside, unread if need be, and restores; if the rows or the head of either side are no longer those shown, nothing changes and the answer is `Parted` or `LiveUnread` with the new figures. A rename that fails is `Io`.
3. Check the chain of `restore.<writer>.new`, load the graph (one at a time in memory) and run `check::all`. If anything fails, take the next older file. If every file fails only in `check::all`, take the newest and show `records_fault`. `Restored` says which file was used and names every newer one that was passed over, and why: damaged, newer, faulty.

**A newer version** is believed only when two things say it: in one file both `user_version` and the first byte of the key row, or two files (the one looked at and the next older). One alone may be a flipped bit, so that file is passed over and named. If no file is left to restore from, the answer is `Newer`. This holds for the live file too: `user_version` or the key row alone is damage, so `start` leads to the way back and `restore` sets the file aside. The model's version is sealed with the records and is believed by itself. A later format therefore raises both `user_version` and the first byte of the key row.

**A file that cannot be read** (busy after the retries, or a read error) is not damaged and its document is not missing: `BackupError::Unread` and `VaultError::Unread` say "could not be read now", and `Good`, `Checked` and `Restored` count such documents as `unread`. A backup with `unread` above 0 is not complete: try again. An unread records file of the backup stops a restore and is named.
4. Copy each listed document into `documents`, proved. Good ones already there are skipped, so an interrupted restore continues. He sees "12 of 400".
5. Save slot 1 and read it back. Set aside, each if it exists and in this order, `records.harvest`, `-wal` and `-shm`, as `records.harvest set aside <n>`, `... <n>-wal`, `... <n>-shm`. The main file goes first, because it would open without its log as an older state without a warning. A log found alone gets the number of the last file set aside. Nothing is deleted.
6. Refuse to go on while any of the three names exists. Then give the copy its name, by link or rename as in `Vault::finish`.

**A normal start and recovery write nothing before they have checked.** The records file is opened and its chain verified on a connection that cannot write, and only then on one that can. The one exception is a file with a `-journal` beside it, which SQLite must be let to roll back.

**No records file, but a sealed document or a set-aside file:** `start` answers `RecordsGone`, not `FirstRun`, and `begin` answers `WrongState`. So a crash between steps 4 and 6 never leads to a new, empty set-up. `start` also removes `backup.new` and `restore.new`, each with `-wal`, `-shm` and `-journal`.

```rust
// backup.rs. Times are given by the caller; core has no clock.
pub struct Backup { /* folder */ }
pub enum BackupError { PlaceMissing, Full, NoSheet, Records, Stopped, Io }
pub struct Good { pub at: i64, pub length: i64, pub head: [u8; 32], pub copied: u32, pub missing: u32, pub next: String /* where the rolling check goes on */ }
pub trait Live { fn head_at(&self, length: i64) -> Option<[u8; 32]>; fn documents(&self) -> Vec<[u8; 32]>; fn mend_slot(&self, row: SlotRow) -> bool; }   // asks the worker
impl Backup {
    pub fn at(place: &Path, id: &StoreId) -> Backup;
    pub fn find(chosen: &Path) -> Result<Vec<Found>, BackupError>;             // the place or the backup folder itself
    pub fn make(&self, records: &Path, docs: &Docs, live: &dyn Live, from: &str, now: i64, go_on: &dyn Fn() -> bool) -> Result<Good, BackupError>;
    pub fn check(&self, records: &Path, docs: &Docs, live: &dyn Live, go_on: &dyn Fn() -> bool) -> Result<Checked, BackupError>;   // mended, missing, findings
    pub fn holds(&self, docs: &Docs, sha256: &[u8; 32]) -> bool;                 // opens that one file now
}
pub struct Found { pub sheet: String, pub made: i64, /* path */ }              // sheet number from the folder's name
// vault.rs
pub struct Opened { /* as before */ pub docs: Arc<Docs> }                        // VaultError gains RecordsGone
pub struct Restored { pub opened: Opened, pub missing: u32, pub kept_live: bool, pub fault: bool, pub unread: u32, pub used: Option<Found>, pub passed_over: Vec<(Found, Passed)> }
pub struct History { pub rows: i64, pub head: [u8; 32], pub last: Option<i64> }
pub struct Shown { pub here: Option<History>, pub backup: History }   // here: None when the records here could not be read
pub enum Side { Backup, Here }                                        // VaultError gains Parted { here, backup }, LiveUnread { backup }, FileUnread { file }
impl Vault {
    pub fn restore(&self, from: &[Found], typed: &str, s: &dyn SecretStore, step: &dyn Fn(u32, u32) -> bool) -> Result<Restored, VaultError>;
    pub fn restore_parted(&self, side: Side, shown: &Shown, from: &[Found], typed: &str, s: &dyn SecretStore, step: &dyn Fn(u32, u32) -> bool) -> Result<Restored, VaultError>;
}
// journal.rs, and passed through by Records and Model. The heads of all rows stay in memory: 32 bytes each
pub fn head_at(&self, length: i64) -> Option<[u8; 32]>;    pub fn mend_slot(&mut self, row: &SlotRow) -> Result<(), Error>;
```

**A backup every later version must open:** `fixtures/backup-1/`: a small backup of invented data with the words of `W0-shell` section 8, made once by an ignored test and committed with Part A. No later version may change it; a new form gets a `backup-2` beside it.

**Tests, Part A.** File steps go through a private table, as in `vault.rs`, so each can fail.

| Id | Kind | Test and exact expectation |
|---|---|---|
| D1 | happy, property | the known answer, both ways. 500 seeded contents and names (0 to 3 MB, odd Unicode): `get` gives the same bytes, name and time; no file in the folder holds the plain name, the file's hash in hex or raw, or any 16 bytes of the content |
| D2 | negative | one flipped bit in each field, a cut file, two files swapped, another key: `Damaged`, never bytes |
| D3 | crash | stop `put` after each step: afterwards `look` gives nothing or one orphan; `adopt` gives name, time and hash; putting it again leaves one file |
| D4 | edge | the same content twice: one file. A damaged one is replaced. An orphan of another key is left. Only `<64 hex>.new` is removed, not `notes.new`. 100,000,000 bytes pass, one more is `TooBig`; no space is `Full`, and no `.new` is left |
| K1 | happy, property | one hand-made start of each kind, with a wrong extension each time, gives its class; 20,000 random and cut inputs: no panic |
| M1 | happy | `store_change`, then `statement_change` with another name and a later `now`: one `h:addedAt` and one name, both the first; otherwise the export equals `statement_change` alone, apart from ids and row numbers; twice gives `None`; `Waiting` becomes `In` |
| B1 | happy, G6 | 30 statements, answers and an image; back up; restore into an empty folder with an empty secret store and the eight words: the same graph export, the same SHA-256 list from `get`, `check::all` empty |
| B2 | happy, edge | a second backup copies one new document and one records file, and leaves the bytes and times of all others. A commit between each pair of steps: the result equals the graph at the length it names |
| B3 | crash | stop at each step of `make`: every file `find` offers restores with each document the live store held at that length; the next `make` succeeds |
| B4 | crash | stop at each step of `restore`, between the renames of step 5 too, from an empty folder and from damaged records with a log: `start` gives `Damaged` or `RecordsGone`, never `FirstRun`, or opens; a second restore finishes; set-aside files keep their bytes |
| B5 | negative | one sealed file lost here and there: `Good` with `missing` 1, three later backups are good, a restore says 1. Newest file damaged: the older one. A `check::all` finding in all: the newest, with `fault`. Wrong words: `WrongCode`, nothing changed |
| B6 | edge | after `find`, a failed and a full restore, the backup folder has the same names, bytes and times; all three work on a read-only folder. Place gone, full, or removed half way: the named error, live files unchanged |
| B7 | edge | 40 backups over 14 months keep the 10 newest and one for each of 12 months, and every foreign file. With a clock set back a year the new file is still first and is kept |
| B8 | negative | slot 2 damaged: a backup in reach mends it before the copy and the old words open the new file; none in reach: `NoSheet` and no file is written |
| B9 | edge | back up at length 150; restore the file of length 120; add rows to 150: "backed up" is false until the next backup, and `find` puts the new history first |
| B10 | happy | slot 2 damaged and slot 1 gone, 5 answers newer than the backup: restore keeps the live file, all 5 answers, and both slots work |
| B11 | edge | one byte changed in a document of the backup, size and time kept: mended within (documents / 20) + 1 backups, and at once by `check` |
| B12 | contract | `fixtures/backup-1` restores to the graph hash and document hashes written beside it |

**Done when** the commands of `W0-model` section 10 pass on the Mac (without the speed test) and CI passes on both systems. In CI a backup made on each system is restored on the other (G6): each job uploads one, and a later job opens the other's.

# Part B: engine

## 7. From seen to done
**Where each state is kept.** Seen, settling, waiting for Google Drive, not taken: memory, with the outcome in `seen.sealed`. To be read, read, set aside, asking something: the records alone (no reading by this `read::VERSION`; `h:currentReading`; `h:refusal`; the refusals `which-account`, `may-repeat`, `report-disagrees`, `replaces-statement`, `overlaps-statement`). Backed up: section 6.

`seen.sealed` holds, for each folder and relative path, the size, the time changed, and the outcome (the document or the reason). It saves reading, and with Drive downloading, everything at each start. It is only a memory aid: without it all files are read again and nothing doubles, because a document is known by its hash. It also holds dropped paths not yet taken in. Written at most every 10 seconds, and when a batch ends.

**Threads.** The worker (exists) owns the vault and the model, builds and commits; it never opens a watched file or a PDF. One taker serves the inbox and dropped files, two the watched folder, so a download that hangs never holds up the inbox. One reader takes one stored document at a time through PDFium and `read()`. One thread makes backups. **All intake threads together have at most one job waiting at the worker**, and each job is one commit. So a click waits for one statement at most: 150 ms by the budget of `W0-model`, plus building the change and one disk write, which nobody has timed yet.

**One file**
1. A sweep lists the folder. A file whose size and time equal `seen` is skipped. Otherwise it must show the same size and time in two sweeps, at least 10 seconds apart. Dropped files are taken at once if they were last changed over 10 seconds ago; a dropped folder is walked by the same rules.
2. In the inbox only: open it once while refusing writers, and close it. If Windows says another program is writing: `in_use`, next sweep. In the watched folder nobody is ever refused; there step 3 and the two sweeps must do. Then open it with all sharing allowed.
3. Read to the end, 100,000,001 bytes at most. Length and time, asked from the open file before and after, must agree with each other and with the bytes read (Microsoft documents that listed values "may not be current"). Otherwise start again at the next sweep.
4. Kind, hash, `put`, `store_change`, `seen`. A known hash whose document is there changes nothing and counts as "already here".
5. The reader takes the oldest stored document that still needs reading: `statement_change` and commit, or `refused_change`. With 400 files he soon sees that all are stored, and then the reading advance.

**Questions.** With three cards of one bank, every statement of the second card asks for its account. He must not be asked 24 times.
- `which-account` questions with the same layout and printed ending are shown as one: "Which account is the card ending 4417?" The answer goes in with the oldest document.
- When the queue is empty and something was filed, answered, undone or removed since, each document set aside with a question is tried once more without him. So the other 23 file themselves. It ends, because each round needs a new commit.
- What a question needs (ending, lines, candidates) is not stored. It is worked out by reading the document again, also after a restart.
- *Replaces* and *overlaps*: "This one replaces it" (`replace_change`), or "Leave it out". *May repeat* and *report disagrees*: for each line, "one charge" or "two". For a charge on a paper already in force (`Which::Held`) the only answer is "It is a charge of its own".

**Changes and restarts**
- **A changed file** has another hash, so it is a new document and the old one stays in force. If they collide, the question above names both; if not, both count. If the earlier content was never in force (a half-finished download), nothing is asked. **A copy** such as `name (1).pdf`, and a **renamed or moved** file, is known by its hash if equal; if not, the same rule holds. **A removed** file changes nothing; its `seen` entry goes only after a sweep in which the whole folder could be listed.
- **After an update** nothing here writes to the records until the update is proved (`W1-updater`, section 5): no orphan is adopted, nothing is taken in, read or backed up. So an update that never shows a screen can be taken back.
- **Restart.** `Docs::look`, adopt orphans, then the queue as worked out from the records. Nothing asks him anything.
- **For the updater:** `Intake::rest()` takes nothing new, ends the file in hand, and answers when all threads are quiet.
- **Failures.** Disk full: intake pauses, `disk_full`, tried each minute. `Stale`: build again, once. `Rejected`: `refused_change` with the rule. `Broken` or a journal error: intake stops and the problem screen `io` appears.

## 8. A file that crashes the reader
Files are taken in by themselves, so one bad attachment could close HARVEST at every start, for a person who cannot find out which file it is. Hence a **started-mark**: before each read, `reading.sealed` gets the document, the reader version and how often it was started, and is flushed. The outcome, or an ordinary close, clears it. A document started twice without an outcome is not started again: it is set aside as `reader-stopped`, until a newer reader version. A read that lasts over 60 seconds counts as both starts at once, and closing the app then does not clear the mark. `catch_unwind` around the read turns a panic into `reader-stopped` directly.

**What this costs.** PDFium runs in the reader thread, in the app. A crash inside it closes the app, at most twice for one file. A file that never finishes stops all reading, and an update, until he restarts; everything else goes on, and `reader_stuck` tells him so. PDFium also sits in the process that holds the data key. A separate reader process would remove all three; it is postponed to W4. To keep it easy: the reader thread gets its pages through one trait, `trait Pages { fn pages(&self, pdf: &[u8]) -> Result<Vec<Page>, PdfError>; }`, nothing else calls `Engine`, and `read()` and `prove` take only `Page`s.

## 9. Folders
- **Local inbox.** `HARVEST Inbox` in Documents, made when the records first open; in his user folder if Documents lies in OneDrive (the rule of `W3-export` 6.1, `exporting::files::default_inbox`; `W4-release` T8). One he has already stays where it is. Settings says if a cloud copies it, and a folder he picks in one is asked about first. Swept every 10 seconds.
- **Watched folder.** Any folder he picks, meant for one in Google Drive. Swept every 30 seconds and on "Look now". HARVEST opens files in it only for reading. No code path takes a watched folder and writes, renames or deletes.
- **A sweep** goes into subfolders, at most 16 deep and 20,000 files; beyond that it takes what it has listed and says `too_many_files`. Links and junctions are not followed (std recognises them from the listing; cloud placeholders do not count as links), so nothing outside the chosen folder is read. If any part cannot be listed, the sweep adds files but forgets none. Changing the folder clears its `seen` entries.

**What is known about Google Drive for desktop on Windows** (*documented*: official page read 2026-12-22; *inferred*; *try*: the trial with this letter below)

| Claim | Basis |
|---|---|
| Streaming: files are "on a virtual Drive on your computer", local space is used only for files in use, and "Files can only be accessed when Drive for desktop is running". Mirroring: an ordinary folder that also works when the app is not running. The letter can be changed | documented, Drive Help 13401938 and 16631477 |
| Opening and reading a cloud-only file downloads it; the read waits until the bytes arrive | documented in general ("available offline when accessed"); that a plain read works the same: inferred, try a |
| Listing the folder downloads nothing | inferred: Rust fills size, time and type from the listing (read in the source of std 1.98.1) and opens no file. Try a |
| Change notifications can be lost: on overflow "the entire contents of the buffer are discarded", and a file system may not support them | documented, `ReadDirectoryChangesW`. On Google's drive, users report missing ones. Not needed here |
| With the app stopped or the network off, a read of a cloud-only file fails, or waits for good | unknown; try c. A waiting read cannot be stopped from Rust's std |
| Mirror mode uses `.tmp.driveupload` and `.tmp.drivedownload` folders | reported by users, not by Google; try b |

**When the watched folder does not answer.** Letter gone, app not running, folder moved or renamed: `folder_missing`; nothing is forgotten, and each sweep tries again. A file that cannot be read, or takes over 2 minutes, shows as waiting for Google Drive and is tried again every 10 minutes; others go on in the second thread. If both threads hang: `drive_slow`. The same holds when offline. Network shares follow the same rules, untested.

**Settings** (`settings.sealed`, JSON): inbox path, watched path and paused, backup place, last good backup (time, length, head), where the rolling check stands, whether the inbox empties itself (default no, and no after the settings are lost). They belong to this PC, not to the records, so a restore on a new PC asks for the folders again. If damaged: defaults, and `settings_lost`. New folders must exist, open, and not overlap one another; links in the chosen path are resolved first.

**By hand**, on the Windows 11 machine of G8 with Google's app and a test account, or on a real PC. Results go to `docs/measurements/drive-on-windows.md`. Trial e comes as soon as Part A is merged, through a small ignored test; the others before the first release.

| | Do | Expect |
|---|---|---|
| a | streaming; put 20 invented PDFs in the folder from another device; watch the app's cache over 5 sweeps with intake paused; then switch it on | the cache does not grow while listing; all 20 stored with the right hashes |
| b | mirroring; upload a 90 MB PDF from another device and list the folder each second, hidden files too | note temporary names; exactly one document is stored |
| c | quit Google's app during a download, then again with the network off; start it again; change the drive letter | whether the read fails or waits; the window answers; then all files taken once; the letter: choose again, all "already here". If reads wait for good, folder reads need a way to be cancelled before release |
| d | rename, edit and delete in Drive on the web while HARVEST reads | nothing in Drive is changed by HARVEST: compare file list and version history; Google's app reports no sync error |
| e | backup place in Drive, streaming; make, check, restore on a second machine | good, the same hashes. If not, allow only mirrored or ordinary folders |
| f | the inbox in a Documents folder that OneDrive manages, and with "Controlled folder access" on | files are taken and moved to the bin. If refused, make the inbox in his user folder |
| g | 400 files at once, streaming and mirrored | time and memory; the window stays usable |

## 10. Commands
All go through `commands.rs` as in `W0-shell`. No answer holds a full path: a folder is shown by its last two names, `My Drive › HARVEST`. Test A3 of `W0-shell` covers the new answers too.

| Command | Answer |
|---|---|
| `intake_status()` | `Status`, from a shared value; never waits for the worker |
| `documents()` | `[{ id, name, added, kind, code, period?, lines, account? }]` |
| `add_files()` | opens the system window; `{ code: "started" \| "nothing_chosen" }`. Dropped files and folders arrive in Rust, by the window's drop event |
| `look_now()`, `set_paused({ paused })` | `Status` |
| `settings()`, `choose_place({ which: "inbox" \| "watched" \| "backup" })`, `forget_place({ which: "watched" })`, `set_empty_inbox({ on })` | `Settings`, or `{ code }` |
| `questions()`, `answer({ id, answer })` | `[{ id, code, name, other?, ending?, files, accounts?, lines? }]`; `{ click }` or `{ code }` |
| `remove_document({ id })`, `undo({ click })` | `{ click }` or `{ code }` |
| `backup_now()`, `check_backup()` | `Status` |
| `restore_look()`; `restore({ made, typed })`; `restore_step()` | `{ sheet, made: [..] }`, newest first; `AppState`, or `{ code, at? }` as for `recover`; `{ done, of }`, without waiting for the worker |

```rust
pub struct Status { pub found: u32, pub stored: u32, pub to_read: u32, pub read: u32, pub repeated: u32, pub now: Option<String>,   // file name
    pub not_taken: Vec<NotTaken>, pub questions: u32, pub inbox: Place, pub watched: Option<Place>, pub backup: BackupState, pub pause: Option<Code> }
pub struct NotTaken { pub name: String, pub code: Code }   pub struct Place { pub label: String, pub state: Code, pub waiting: u32 }
pub struct BackupState { pub label: Option<String>, pub code: Code, pub at: Option<i64>, pub late: bool, pub missing: u32 }
```
`found`, `stored`, `read` and `repeated` count since the queue was last empty. Ids from the page go through the `parse` functions of the model.

**Tests, Part B.** Folders are temporary; clock, listing and `Pages` are given from outside. Statements come from `harvest-synth`.

| Id | Kind | Test and exact expectation |
|---|---|---|
| I1 | happy | 60 mixed files, 5 of them twice under other names: 55 documents; statements filed; year totals equal those of the generator |
| I2 | crash | stop after each boundary (seen, sealed, row written, read, filed, `seen` written, backed up), then start: the graph equals an unbroken run, apart from ids, times and order; one row for each hash |
| I3 | crash | a separate process takes in 40 files and is killed at a random moment, 200 seeds: reopened and finished, the same documents and totals each time. Killed twice while reading one chosen file: the third start sets it aside as `reader-stopped` and reads the next |
| I4 | property | 300 seeded histories of create, grow, rename, copy, replace, delete, folder gone and restart, against a simple model: every content that stood still for two sweeps is stored exactly once; no totals double; the source folder's names, bytes and times never change |
| I5 | edge | a file still growing, one held open by a writer, one changed while read: not taken, then taken once with its final bytes. Each "not taken" kind gives its code and no document. A link or junction to a folder outside is not entered |
| I6 | edge | a higher `read::VERSION`: documents with an unknown layout queue themselves; answers stay. `seen.sealed` lost: all read again, no new row. `settings.sealed` damaged: defaults and the notice. One sealed file deleted: back after the next start from the unchanged watched file, without a click |
| I7 | happy | three cards of one layout, 12 statements each: at most one question for each new ending, and after its answer all are filed |
| I8 | edge | the same path with a corrected statement: `replaces-statement`, totals unchanged until he answers; then the new one counts; undo brings the old one back. The same path with the next month: both filed, no question. A `Which::Held` entry is answered "a charge of its own" and not asked again |
| I9 | edge | both folder takers hang: inbox files are still stored, status and an answer come at once, `drive_slow`. While 200 statements are read, 50 answers are given: none waits behind more than one intake job, counted, not timed |
| I10 | negative | disk full, `Rejected`, `Stale`, `Broken`: the behaviour of section 7, each once |
| P1 | negative | a `Pages` that panics: `reader-stopped`, the next file is read. One that never returns: after 60 seconds of the given clock `reader_stuck`; inbox files are still stored and answers still given; after a restart it is set aside. An ordinary close during a read, twice: the file is read at the third start |
| C1 | happy | all answers written to the contract files; no answer holds a full path or an error text |

**Done when** the commands of `W0-model` section 10 (without the speed test) and of `W0-shell` section 17 pass on the Mac, 95% coverage included, and the jobs of `ci.yml` and `app.yml` on both systems. The list of forbidden crates is the one in `W1-updater` section 3; without its part, `ureq`, `native-tls` and `schannel` must be absent too. The pull request also reports time and peak memory for 400 invented statements on the Windows runner. This is a report, not a pass line. Private check on the maintainer's Mac: his real files through a folder; counts only, in chat only.

# Part C: screens

## 11. What he sees
The approved screens, smallest useful version. No sorting, filters, page view, coverage grid or drag highlight: these are W3.
- **Documents:** the drop box with "Choose files"; one progress line; "Needs you" (questions, and files that need a step from him); then the table: name, type, period, added, lines, status. A click opens the panel "What this status means" and "What to do", with "Stop counting" where the document is in force and "Count again" where it is left out. After each answer: "Undo".
- **Settings:** Backup (place, last backup, "Back up now", "Check backup", "Change"); Inbox folder (label, "Change", the Recycle Bin tick); Google Drive folder ("Choose folder", "Pause", "Stop using this folder").
- **Status bar:** inbox and Drive state, last backup, and while busy "Adding 37 of 400". **Rail:** the number of questions beside Documents.
- **Restore:** "I have a backup" on the set-up screen, and a button on the three problem screens; the word field of the recovery screen, with its content protection.

**Emptying the inbox.** Only a file that HARVEST has read and counted goes to the Recycle Bin: its document is in force. Photos, workbooks, unknown files, those set aside and those with an open question stay in the inbox, because he cannot open the stored copy from HARVEST yet. Also required: the document's row is inside the backed-up history (section 6), and `Backup::holds` opens its copy now.
- Open the file with sharing for reading and deleting only, hash it, and keep it open until the bin has it, so nobody can save over it in between. If `trash` cannot move a file held this way: move it to a hidden subfolder of the inbox first, hash it there, and send that to the bin, or move it back.
- The function accepts only a path inside the inbox, with links resolved. If the bin refuses, the file stays and the reason shows once. It is off until he ticks it. There is one way, on every system: the file is moved into the hidden folder `.harvest-bin` of the inbox (hidden attribute on Windows; refused if it is a link), proved there through the open file to be the stored one, and only then sent to the bin, or moved back. A file he puts back, from the bin's "Restore" (into `.harvest-bin`, from where it comes home under its name, or "name (2)") or straight into the inbox, stays for good, and its document says so. While the Drive folder cannot be resolved, nothing moves. A file that could not be proved is not tried again until the inbox has taken it anew.

**Wording.** One plain text for each code, in the order of the codes; the words sync, hash and format never appear.

| Code | Text |
|---|---|
| `adding`; `reading` | Adding {stored} of {found}. You can keep working. / All files are stored. Reading {read} of {total}. |
| `up_to_date`; `filed` | Everything in your folders has been added. / Read. It adds up to the totals printed on it. |
| `to_read`; `later`; `not_readable` | Stored. HARVEST will read it in a moment. / Stored safely. HARVEST cannot read this kind yet and will do so after an update. / Stored safely. HARVEST does not know this kind of file. |
| `does_not_add_up` (every other reader refusal); `rule` | Not counted. What was read does not match the totals printed on it. Download a fresh copy and add it. / Not counted. HARVEST made a mistake with this file. Please tell the person who looks after HARVEST. |
| `locked`; `damaged_file` | This PDF needs a password. Open it, save a copy without the password, and add that. / This file is damaged. Download it again and add the new copy. |
| `reader_stopped`; `reader_stuck` | Stored safely, but this file could not be opened. Download it again and add the new copy. / HARVEST is stuck on one file. Close HARVEST and open it again; it will then skip that file. |
| `document_missing`; `documents_missing` | The stored copy is missing. Add this file again. Its figures are still here. / {n} stored documents are missing. They are marked in Documents. Everything else is backed up. |
| `which_account`; `may_repeat`; `report_disagrees` | This statement shows a number ending {ending} that HARVEST has not seen before. Is it one of your accounts? / A charge in this file looks like one already in your records. Is it the same charge, or did you pay twice? |
| `replaces`; `overlaps`; `out` | {name} looks like a newer copy of {other}. Only one of them can count. / {name} covers some of the same days as {other}. Only one of them can count. / Left out. Nothing in it is counted. |
| `empty`; `too_big`; `program`; `archive` | This file is empty. / This file is too large to add. / This is a program, not a document. / This is a zip file. Open it and add the files inside. |
| `shortcut`; `google_link` | This is a shortcut, not a file. Add the file it points to. / This is a link to a Google file. Open it, choose File, Download, and add the download. |
| `in_use`; `disk_full` | Another program is still using this file. HARVEST will add it afterwards. / The disk is full. Free some space; HARVEST then goes on by itself. |
| `watching`; `paused`; `folder_missing` | Watching for new files. / Paused. New files are not being added. / HARVEST cannot find this folder. Is Google Drive running? HARVEST keeps trying. |
| `drive_waiting`; `drive_slow`; `too_many_files` | Waiting for Google Drive to download {n} files. / Google Drive is not answering. HARVEST keeps trying. / This folder holds more files than HARVEST can watch. Choose a smaller one. |
| `place_overlap`; `place_unusable` | This folder is already used by HARVEST for something else. Choose another. / HARVEST cannot use this folder. Choose another. |
| `settings_lost`; `bin_refused` | HARVEST no longer knows which folders to use. Choose them again in Settings. Your records are not affected. / This file is stored in HARVEST, but the copy in your inbox folder could not be moved to the Recycle Bin. You can delete that copy yourself. |
| `backup_none`; `backup_good` | No backup yet. Choose a place in Settings. / Last backup {when}. (in Drive also: Google Drive uploads it when you are online.) |
| `backup_running`; `backup_late`; `backup_place_missing`; `backup_full` | Making a backup. / No backup for {days} days. Check that the backup place can be reached, then press Back up now. / The backup folder cannot be reached. / The backup place is full. |
| `backup_no_sheet`; `backup_failed` | No backup can be made, because your recovery sheet no longer opens these records. Please tell the person who looks after HARVEST. / The last backup did not work. HARVEST will try again. Earlier backups are still there. |
| `records_gone`; `restored_live` | HARVEST cannot find its records file, but your stored documents are here. Restore the records from a backup. Nothing has been deleted. / Your records were still here and are open again, with everything in them. |
| `records_fault`; `backup_not_found`; `restored_missing` | Your records are back, but one check failed. Please tell the person who looks after HARVEST. / There is no HARVEST backup in this folder. / Your records are back. {n} documents were not in the backup. |

## 12. Tests and done, Part C
| Id | Kind | Test and exact expectation |
|---|---|---|
| U1 | happy, edge | each contract file shows the right rows, texts and numbers; every code has wording and no other wording exists; no text holds "sync", "hash" or "format". Status is asked once a second only while the window is visible, never two requests at once; focus and scroll stay when numbers change |
| U2 | happy, negative | one answer for each kind of question, then undo; a refused answer keeps the form. Restore: wrong words keep the form; the words leave the page on success |
| R1 | crash | inbox: stop before and after each condition; a file that is not in force, not in the backup or in one of another history, changed since, outside the inbox, or reached through a link is never moved. Saving over it during the hash fails or leaves it in the inbox |
| E5 | happy, Windows | installed app: 20 invented files into the inbox; all stored, statements filed, backup made, with the tick set, the inbox files are in the Recycle Bin and can be restored from it, and then stay; uninstall keeps `documents`. Killed during intake and started again: the same result. Restored in a second Windows account with the eight words |

Done when `npm --prefix app run check`, `build` and `test`, the commands of section 10 and all jobs of `app.yml` pass, the maintainer accepts the screens beside the review page, and trials a to g are written down.

## 13. Out of scope, facts and risks
**Out of scope:** the reader process (W4); OCR, photos and HEIC decoding, workbooks, CSV, forms, receipts; unpacking archives; splitting one scan; page view and saving a stored file out again; a new recovery sheet; a backup while closing; several watched folders; deleting a stored document.

**Verified 2026-12-22** on the Mac: the known answer in two languages, and again by the reviewer; sealing speed; online backup of the real `Journal` during writes (five copies of 40 MB, each whole and one file; the slowest commit took 49 ms); Part 0 as described in section 4; versions, licences and trees of the crates; `trash`'s use of `RecycleItem`, and std's folder listing, link test, sharing modes and rename on Windows (read in the source). **Not verified:** anything on Windows or Google's drive; the interfaces have not been compiled; the time for 400 files.

**Risks**
- *Google's drive behaves differently.* Sweeping and plain reading is the least one can ask of a file system. If trial a or e fails, the fallback is mirror mode, set at the first install, where the maintainer is present.
- *Flushing a rename on Windows* is not documented to survive a power cut. A row could then lack its sealed file: the start notices it, the backup or the file itself brings it back, backups go on, and inbox originals stay until the backup holds the document.
- *Same size and same time, other content:* not noticed; only a program that resets a file's time does this. *A half-copied file that stands still for two sweeps* is stored as a damaged document and stays listed; the finished file is stored beside it and counts.
- *A slot row damaged before the first backup* leaves no way to a good backup until a new sheet can be made. He is told at once; his PC still opens the records.
- *Size of a backup.* About 13 MB for each records file at 500,000 triples, by the S1 figures, and up to 22 of them, beside the documents. In Drive this uses his storage. The first advice is a separate folder in his Google Drive; a USB drive still works.
