# W3-help: "Report a problem", "Start over" and "How it works"
Plan: `docs/plan/PLAN.md` D2, D15, D18, D19, D21 to D24, section 3 (Network), gates G6, G7, section 11. Builds on `W0-shell`, `W1-intake` (sections 5 to 7), `W1-updater`, `W2-workbooks`, `W3-screens` (8.2, 9, 13) and `W3-export` (5.1, 7.3). Written 2026-12-25, reworked once after an independent review, by reading `main` at 2b270b7. Nothing was run; section 11 says what is not known. This file is public: every name and amount in it is invented.

**Goal.** He can ask for help without giving anything away, begin again without losing anything, and read in plain words what HARVEST does with his papers.

**What it cannot do.** HARVEST sends no report by itself and cannot see whether an email went out. It does not notice by itself that it crashed. "Start over" is no way to delete records: a copy stays on the PC and in the backup. "How it works" says what this version does, not what is planned.

**Words.** Those of `W3-screens`: "payment", "shop", "statement", "file", "sorted". The maintainer is "the person who looks after HARVEST", as in `messages.ts`.

## 1. Settled here, with the reason
| Choice | Why |
|---|---|
| The report is one text field that holds the whole email. What stands in it is what goes | "He sees exactly what it holds" (D18) is then true by construction |
| The app writes the first text, from fixed lists. The page only names the screen and the code | A shop or a file name cannot slip in through a screen |
| **HARVEST says nothing about a crash at the next start** | It catches panics on purpose and goes on (`intake/read.rs`, `take.rs`, `engine.rs`). A note of one, a power cut and a Windows shutdown look alike, so it would sometimes say it stopped when it did not |
| **Records are never exchanged in a running app.** A note says what is to be done; HARVEST closes and opens again; the next start does it before anything else | No thread, command or update can be in the middle of something. A kill at any step is one case: a start with the note there |
| The new records have the same key, store id and recovery sheet | The stored files are sealed with that key, and his paper stays good |
| The old records are set aside whole and never written to. Going back is the same exchange the other way | One piece of code, and nothing to repair |
| Numbers that may be with his accountant go along when he starts over or goes back; a restore gives back the backup and only raises the floors over them (section 5) | "P12" must be one paper for good |
| "How it works" is fixed text. A test ties each sentence to its place in the code | A change there fails the test, and somebody has to read the sentence again |
| The film becomes one still picture | It is true, and needs no clock, slider or rule for less movement |

# Part 1: Report a problem
## 2. The email
```
To:       (the maintainer's address)
Subject:  HARVEST problem report

What happened:

-- HARVEST wrote the lines below. They hold none of your amounts, names or file names. --
HARVEST 0.1.4 on Windows, build 26100
Screen: Settings
Message: backup_failed
Backup: backup_failed
Files waiting to be read: 3
```
| Line | From | Left out when |
|---|---|---|
| Version, system | `commands::build()`, which gains the build number from `windows-version` (in the lock file already) | never |
| Screen | a fixed list: the ids of `ScreenId`, `detail`, `setup`, `recover`, `restore`, `problem`, `updates` | not in the list |
| Message | a code from the lists of `worker::Code`, `intake::Code`, the filing codes and the update codes | none, or not in a list |
| Backup, files waiting | `Status.backup.code`, `Status.to_read` | the records are not open |

Not in it: the layout of a statement (it can say which bank), a day, the ending of an account, the sheet number, any id, any text of an error. On `setup`, `recover` and `restore` only the screen and the code are passed, never what he typed.

- **Open my email program:** the app builds `mailto:` with the address, the subject and the text, percent-encoded with `%0D%0A` for a new line, and hands it to Windows with `ShellExecuteW`. The page gives only the text, never an address or a link. At most **1,800** encoded characters; the first text needs under 700. More: `report_long`.
- **No email program:** Windows answers an error, or shows its own "choose an app" window, which looks like success. So "Copy the text" and the address always stand there.
- HARVEST keeps no copy and does not note that a report was made.
- **HARVEST does not start at all:** there is no window, so no report. The message box (`COULD_NOT_START` in `webview.rs`, and its test, which holds the text word for word) becomes: "HARVEST could not start. Restart the computer and try again. If this comes back, call the person who looks after HARVEST. Nothing has been deleted."

### The address
`option_env!("HARVEST_HELP_ADDRESS")` in `report.rs`, set in `release.yml` from the repository **secret** of that name, so that the log masks it. It is never in the repository. After a release it is public all the same: anybody can read it out of the program.
- `release.yml` stops before building if the secret is empty or not one plain address. A build without it shows the third row below.
- `tools/release.py` already refuses an installer in which the guard's pattern for email addresses is found (`private`). It is told the one allowed address by the maintainer's own environment, takes exactly these bytes out before the check, and so refuses any other. Without that setting it stops.
- The installer is compressed, so finding none there proves little. `proof.ps1` also looks into the *installed* `harvest.exe`: exactly this address, and no other that fits the pattern.

## 3. Where the link stands, and what he reads
**Report this** is a small link after a refusal, so that "Try again" stays the first button. It is put into the shared places that draw refusals: `Outcome` and `Note` in `Click.tsx`; the `look-failed` blocks; the error lines of `Settings`, `Documents`, `Questions`, `Restore`, `Recover`, `Setup`, `Updates` and the detail page; the panel of a file that was not counted; the notices at the top; `Problem`.

| State | He reads | Buttons |
|---|---|---|
| Settings, block "Help" | "If something is wrong or unclear, you can write to the person who looks after HARVEST. You see the whole email first." | **Report a problem** / How it works |
| Dialog "Report a problem" | "This is the whole email. Change it as you like. Your email program or email website gets this text when it opens. It goes to the person who looks after HARVEST only when you press Send there." *To*, *Subject*, the field. "Please do not add recovery words or whole account numbers. An email can be read by others on its way." "If no email window opens, press Copy the text, and paste it into an email to {address}." | **Open my email program** / Copy the text / Close |
| The same, a build without an address | "This is the whole report. This copy of HARVEST has no address to send it to. Copy it and give it to the person who looks after HARVEST." | **Copy the text** / Close |
| Opened | "Your email program should be open now. Look at the email there and press Send. If nothing opened, press Copy the text and paste it into an email." | the same |
| `report_no_program` | "Windows found no email program. Press Copy the text, and paste it into an email to {address}." | the same |
| `report_long` | "This is too long to open that way. Press Copy the text, and paste it into an email to {address}." | the same |
| Copied; could not copy | "Copied." / the text is selected, and "Press Ctrl+C to copy it." | the same |

The dialog keeps focus, Escape is Close, focus returns to the link. What he typed goes when he closes it.

# Part 2: Start over
## 4. The exchange
### 4.1 What goes and what comes, in each direction
| Thing | Starting over | Going back to an earlier set |
|---|---|---|
| Answers: payments he sorted himself, splits, reasons, changed amounts, rules, shops joined | gone | those of then. Those given since are not in it |
| Accounts, their names and use; the company question; categories; what a past workbook's year and headings are | gone; asked again. The workbooks stay stored | those of then |
| "Stop counting" and "left out" of a file | gone: the file **is read and counted again**, or asked about | as then |
| Stored files | stay, and are read again | all stay, also those added since; these are read |
| The number of each paper; the numbers of past exports | stay, and are never given again | all, also those given since. (A restore of a backup is not this: it gives back the backup, and the floors keep the numbers out of reach) |
| Years begun (D24) | none | those of then |
| Years exported | none: nothing asks first because of an old export, and no new figure is compared with it. The files in his folder are not touched and no longer listed | those of then. An export made since only keeps its number |
| How sure HARVEST must be (D22) | **as it is now** | **as it is now,** not as then: it must never fall from "Never" to 90% in silence |
| A file that made HARVEST stop (`reader-stopped`, by this reader version) | stays set aside, or it would close the app twice more | as then; for files added since, as now |
| Half-typed answers, "Decide later", "Your last answers" (`page.sealed`); what he said of files not read yet (`Seen.said`) | gone | gone. He is told |
| Inbox, Drive folder, backup place, Recycle Bin tick; the list of files seen | stay: they belong to the PC, and without the list every file would be fetched from Drive again | stay |
| Recovery sheet, key in Windows | the same | the same |
| Backups | all stay; the one made just before is kept for good (4.4) | the same |
| Files in Drive and in the inbox | not touched | not touched |

**Nothing is lost by doing it twice.** The records he leaves go on a list, `Settings.earlier`, each with its day and its head, and each has its own **Go back**. A second start over adds a line; so does going back. The set he goes back to leaves the list, because he is in it. The set-aside files stay on the disk. If the settings are lost, the list is too; the kept backups remain.

### 4.2 In the running app
1. The word is checked in the app as well. `updates_app::refuse` turns the command away while an update installs, as every changing command.
2. `Intake::rest`; not quiet in time: `still_busy`. Then the backup as before an update (`backup_before_update`): good, with nothing unread. It is marked as kept.
3. The note `start-over.txt` is written into the records folder and flushed: "begin", or "back" with the length and head of the set he chose; and how often a start has tried. It is plain text and holds nothing of his.
4. The records and their lock are let go (`let_go_for_update`), as an update does. Then HARVEST ends and opens again.

An update is opened again by its installer (`/R`). Here Tauri's `request_restart` does it: on `Exit` it first gives up the single-instance name, then starts the program anew (read in the source of `tauri` 2.13.1 and of the plugin). Letting go of the records' lock *before* is ours to do, or the new program would find it held. If any of the steps 1 to 3 fails, `Intake::resume`, and nothing has changed.

### 4.3 At the next start
`Session::start` in `worker.rs` takes the folder's lock (`Vault::acquire`). If the note is there, `Vault::exchange` runs next, before `Vault::start` looks at the records. `main.rs` asks for it as the worker's first job, so every other command waits behind it, and there is no intake yet. No restore is finished at a start today; this is the place where one would be. The updater's own check (`at_start`) comes before: it opens no records, and must run first, because it ends the program if an installer is still at work. The note then waits for the next start.

| # | Step | Killed here, the next start finds |
|---|---|---|
| 1 | One more try is counted in the note, flushed | the note: begins again |
| 2 | The other set is built as `again.<writer>.new`. *Begin:* a new journal with the key rows of the old one. *Back:* a copy of the set-aside file whose length and head fit. Both get what goes along (section 5). Closed as one file, flushed; opened again: key, both proofs, `check::all`, every document and number. Its SHA-256 goes into the note, flushed; then it gets the name `records.harvest.next` | the old records and perhaps an unfinished file, which is swept (`WORKING` gains `again`): begins again |
| 3 | The old records are set aside, by the names `records.harvest`, `-wal`, `-shm`, `-journal`, in this order, as `Vault::set_aside` does it for a restore | `.next` and some of the old names: goes on with those left |
| 4 | None of the four names may be there. Then `.next` gets the name `records.harvest` by `name_it`, which never goes over a file | `.next` and no records: goes on here. Records whose bytes have the SHA-256 of the note: this step is done, and a `.next` that is still there is only its second name and goes |
| 5 | The note says "exchanged", flushed, before anything opens the new records, since opening can change their bytes. `page.sealed` is removed; the records open as always; `Seen.said` is emptied and `Settings.earlier` brought up to date | the new records and "exchanged": does this step again, and never the exchange a second time |
| 6 | The note is removed, last | |

- **No kill leaves him without records:** from step 3 to 4 there is no `records.harvest`, but the note and a proved `.next` are there, and the start finishes before it looks for records. So neither `records_gone` nor the set-up can appear. `set_aside` and `name_it` keep their rule that no file is ever replaced.
- **Flushed:** every file before it gets a name, the folder after every rename (`flush_dir`; on Windows that does nothing, so there it counts that each state between two renames is a row of this table).
- **It cannot be done** (disk full, set not found, no key from Windows, three tries): only before step 3. The unfinished file and the note go, the old records open, and he reads `again_failed` or `earlier_gone`.
- **A scanner holds a file in step 3 or 4,** longer than the retries of `vault.rs`: the problem screen with `again_waits` and **Try again**, which runs the same steps (`Session::retry`).

### 4.4 Backups of several sets
- `Backup::keep(&Good)` writes `<name of the records file>.keep` beside the file, with one line: "HARVEST keeps this backup. Please do not delete it." `thin` never removes such a file and does not count it among its ten. Without this, one evening of answers would push out the backup he was promised.
- `Found` gains `kept`. The list of a restore says beside it "made before you started over or went back". After an exchange the usual backup follows by itself, since the head is another one, so the newest is the set he uses.
- If he restores a kept one over other records, he gets the known question `parted`. That is right: they have gone different ways.

## 5. Numbers are given once
`model/carry.rs` has two ways. `Carried::of(model)` takes from one set of records: each document (name, day added, size, type, paper number, `reader-stopped`), each export (year, number, hashes, names), the certainty and the two floors. `bring(model, carried)` adds to another set, which has no name yet, what is not there: documents, numbers, each missing export **followed by its undo in one change**, and the floors. `next_export` and the guard count undone exports, `Ledger::exported` does not. If a number is held already, the one that is there stands, and the other paper gets a new one at its next export.

There are two floors on the records node, both model version 1: `h:papersAbove` (no paper is given a number at or below it) and `h:exportsAbove` (the same for the exports of every year). `numbers_change` starts above the first and `next_export` above the second.

| Way | What is brought |
|---|---|
| Starting over | `bring` into the new journal, and the certainty, always written, so that the journal is never empty: one of no rows counts as the beginning of every other (`head_at(0)`) |
| Going back | `bring` from the records he leaves, and their certainty if it differs |
| Starting over again | the same; each set has all numbers of the ones before |
| **Restoring a backup** | **no paper and no export is brought.** The restored records are what the backup held. Only the floors are raised, to the highest number known from the records here (if they open with the key) and from every file of the backup folder newer than the one taken, and only if the restored records would otherwise give out a number at or under it. So a paper that is added again gets a new number. The same when he keeps the records here (`Side::Here`) |
| A restore where the records here do not open, or a newer file cannot be read, is gone, or is slow | what was given there is not known: the floors **leap**. The papers go on 1,000 above the highest known, the exports 20 above. `Restored.leapt` says so, and the screen after the restore has one quiet line, "New papers are numbered from P1013 on, so that no number is used twice." A mere raise says nothing. Gaps mean nothing (`W3-export` 5.1) |

Rows that only set a floor do not part two histories: the comparison of the records here with the backup leaves them out, in both directions. Newer files are read one at a time, only for their highest numbers, with a `step` between them that can stop the restore. If the floors cannot be written, the restore fails the ordinary way before anything here is replaced.

The new terms cost nothing before the first release (model version 1), and a version after it. **If a release has gone out before H2 merges: stop and report.**

## 6. The screen
The last block of Settings, "Start over". Counts come from `again_look`.

| State | He reads | Buttons |
|---|---|---|
| Block | "Clear all your answers and begin again. Your files stay, and HARVEST reads them again." | **Start over** |
| with earlier sets | "Your records from before are kept on this PC:" and a line for each: "As they were on Dec 25, 2026, 2:14 PM" | Go back to these |
| Nothing answered yet (none of the five numbers) | "You have not answered anything yet, so there is nothing to clear." | |
| Only what no number counts | "**This clears** all your answers: the ones that are not counted here, such as how you answered about your company, a changed amount, shops you joined, or a file you took out. HARVEST will ask you again." | **Start over** |
| No backup place | "HARVEST makes a backup first. Choose a place for backups, then come back here." | Choose a place |
| Dialog "Start over?" | "**This clears** all your answers: 412 payments you sorted yourself, 14 rules, 9 categories, what you said about 5 accounts, and your other answers. HARVEST will ask you again." "**This stays:** your 57 stored files, your folders and backups, your recovery sheet, and how sure HARVEST must be before it files by itself. Files in Google Drive are not touched." "HARVEST makes a backup first. You can go back later in Settings. A copy of your records stays on this PC, so this does not delete them." | |
| files taken out; an export; missing files, each only if so | "3 files you had taken out will be read and counted again." / "Your accountant may have your workbook of 2025. A new one will show other figures until everything is sorted again." / "2 stored files are missing. Their payments will be gone until you add those files again." | |
| the word | "To go on, type CLEAR." | **Make a backup and start over** (off until the word stands there) / Cancel |
| Dialog "Go back to these records?" | "HARVEST opens your records as they were on Dec 25, 2026, 2:14 PM. Files you added since then stay. The answers you gave since then will not be in them; they are kept as a set of their own. Half-typed answers are not kept." | **Make a backup and go back** / Cancel |
| Backup running | "Making a backup." | |
| Before it closes | "HARVEST now closes and opens again by itself. If it is not back after two minutes, open it yourself." | |
| At the start, until the records open | "HARVEST is putting your records in order. This takes about a minute. Please leave it open." | |
| Done, a notice at the top | "You have started over. HARVEST is reading your files again. If you change your mind, you can go back in Settings." / "Your records from before are open again." | |

**Five numbers.** `Cleared` has the four of the dialog and `other`: his live answers (his own hand, not taken back) of every kind that no number counts, the filings on payments whose paper is gone, and exports in force. `carry::KINDS` names, for each class of the records, the number that counts it or that it stays, and `every_kind_of_answer_is_counted_by_a_number_of_the_start_over_or_stays_by_name` fails for a class that is in no row. "Payments you sorted yourself" are the payments with his own filing in force; payments placed by a rule, by what he said of an account or by HARVEST from his earlier filings are cleared too and are in "rules", "accounts" or "other answers", so the number is smaller than the share on Overview. `other` is told in a word, never as a number.

The word is compared without regard to capitals and spaces at the ends. Cancel has the focus when a dialog opens. "Undo" is not said here: Undo is one click for one answer.

| Failed (`Code`) | He reads |
|---|---|
| `backup_place_missing`, `backup_full`, `backup_failed`, `backup_no_sheet` | the text of the code, then "Nothing has changed." |
| `still_busy`; `disk_full` | "HARVEST is still reading a file. Try again in a few minutes. Nothing has changed." / "There is not enough room on this disk. Nothing has changed." |
| `again_failed` | "HARVEST could not do this. Your records are as they were." **Report this** |
| `again_waits` | "HARVEST has not finished putting your records in order, because another program is using a file. Press Try again. Nothing has been deleted." |
| `records_held` (problem screen at the start, with **Try again**) | "HARVEST cannot open your records right now, because another program is using a file. Wait a moment, then press Try again. If this is still so after you restart the PC, tell the person who looks after HARVEST. Nothing has been deleted." |
| `earlier_gone` | "HARVEST cannot find or open those records on this PC. They should also be in the backup made on Dec 25, 2026, in the backup place you had then. Please tell the person who looks after HARVEST." **Report this** |

# Part 3: How it works
## 7. The page
A new line "How it works" in the rail under APPLICATION, below Settings, and the link in the block "Help". The approved rail does not have it; section 11 of the plan asks for the page. Art: winter. The text covers `main` plus the export of stage A (`W3-export` A8, A9) and the page "Your past workbooks", which are in branches; it is built after both are merged.

The words are in `page/screens/help/how.json`, each with an id. The page draws the file. `tauri/how_tests.rs` reads the same file and holds, for each id, the check of the third column. A `match` there has no catch-all, so a new kind does not compile until somebody has looked at the sentence.

| id, question | He reads | Rests on, and what fails |
|---|---|---|
| `online` HARVEST is not a chatbot | "It does not send your records to ChatGPT or any other online AI. Reading, sorting and adding up all happen on your own PC, in fixed steps that can be checked." | `tools/network_crates.sh`: exactly the crates of the updater. Hosts of `Rules` in `crates/update/src/fetch.rs`: GitHub's only |
| `reads` What does it read? | "Bank and card statements as PDF, and lists of payments downloaded as CSV, if it knows their layout." | `reader_for` in `intake/read.rs`: a `match` over `With` |
| `books` | "Workbooks of past years, as .xlsx: it learns from them which shops you filed, and where. No amount in them is counted. An old .xls file has to be saved again in Excel first." | `With::Book`; `book::Outcome`; the test of `W2-workbooks` that no figure moves by a suggestion is named there |
| `not_yet` | "Not yet: photos and paper receipts, invoices, and tax forms. HARVEST stores them safely and will read them when an update can." | `reader_for` gives none for the picture types of `kind::of`. **Forms and invoices are PDF too,** so no code can tell: a constant `FORMS_READ = false` beside `LAYOUTS` in `read/mod.rs`, which the first reader of them turns |
| `checks` How does it know it read a statement right? | "It adds up the lines and compares the result with the totals or balances printed on it. If they differ, nothing of that statement is counted, and Documents says so. Some lists print no total. HARVEST counts those only after you say the list is complete." | a `match` over `read::Proof` |
| `files` What does it sort by itself? | the table below | a `match` over `ledger::Step` |
| `suggests` | "For a shop you filed before, here or in a past workbook, HARVEST can suggest the same again. It looks in your own past, not at what a shop sells. A suggestion counts only when you accept it." | `history::Suggestion`; `LEARNED_MAY_START` is false |
| `never` What does it never do? | "It never counts a statement that does not add up. It never pays or moves money. It never sends anything to your accountant. It never changes or deletes files in your Google Drive folder. It gives no tax advice." | test I4 of `W1-intake` (the watched folder is only read) is named there |
| `inbox` | "Only if you ticked it in Settings: files from your inbox folder go to the Recycle Bin once they are read and backed up." | `Settings.empty_inbox` is off by default |
| `check` Can I check its work? | "Yes. Every payment shows the page or row it came from. The original is kept. You can take back every answer." | the smoke test of the detail page |
| `export` What does my accountant get? | "A workbook and the papers behind it. HARVEST saves both in a folder on this PC, and you send them yourself. What is not sorted yet stands there as not sorted." | the commands in `main.rs`: `export_start` is there, `export_copy` is not |
| `where` Where are my records? | "On this PC, locked with a key that Windows keeps for you, and in the backup place you chose. Your recovery sheet opens the backup if this PC is lost. If that place is a Google Drive folder, Google's own app uploads the locked backup." | the tests of `W1-intake` part A |
| `network` What goes over the internet? | the sentence `github` of `updateMessages.ts`, unchanged. "The Microsoft component that draws HARVEST's window connects to Microsoft by itself, for example to look for its own updates, and may send Microsoft diagnostic data about how it runs. HARVEST turns off what it can. Your records are not sent there. Google Drive is handled by Google's own app. If you report a problem, you send that email yourself." | as `online`; gate G7 |
| `ai` Is there any AI in it? | "No." | `Cargo.lock` holds none of a named list of crates that run models |

| `Step` | In the answer to "What does it sort by itself?" |
|---|---|
| `Filed` | "What you file stays as you filed it." |
| `Always` | "A shop you said "always" for is filed that way, also next time." |
| `Account` | "Payments of an account or card you said is only personal are personal, unless you or your past workbooks filed that shop as a cost. Then HARVEST asks." |
| `Pair`, `Route`, `Paper` | "Money that only moved between your own accounts is set apart when the statements show it, or when a rule of yours says so. Payments that are not final yet, or wait for another statement, are kept out of the totals." |
| `Learned` | nothing, as long as `LEARNED_MAY_START` is false |
| `Nothing` | "Everything else waits for you in Needs review." |

**Ready for later,** to be put in by the task that makes it true:
- *Percentages* (`W2-suggest`): "Beside a suggestion you see a percentage, such as "83% likely Repairs". HARVEST works it out on this PC from your own earlier answers. It means: of 100 payments like this one, about 83 should belong there. It can be wrong."
- *Filing from history:* "HARVEST also files a payment by itself when your past answers were right often enough. You choose the limit in Settings, or Never."
- *Receipts, tax forms, the optional helper, the copy in Google Drive:* the answers of the review page, read again against the code of that day.

## 8. The picture
One still picture under the first answer, in three steps side by side, below each other at 200% text: **1. Read** (some lines of an invented statement), **2. Check** ("12 lines = $823.01. The bank printed $823.01."), **3. Sort or ask** ("Fieldway Market: you said always. Filed." and "SignPost Ads: no rule yet. HARVEST asks you."). Shops and figures are those of `ROWS` in `docs/design/redesign/review/index.html`. It is drawn as React elements with classes: the film there builds text with `style='...'`, which the content policy (`style-src 'self'`) forbids. It has a text of its own (`role="img"`). The film, and one for receipts, can come later.

## 9. Interfaces
```rust
// tauri/report.rs: works without open records. Nothing it is given is logged
pub struct About { pub screen: String, pub code: Option<String> }            // each is looked up in its list; unknown: left out
pub fn first_text(about: &About, pc: &Machine) -> String;   pub fn mail(address: &str, text: &str) -> Result<String, Code>;   // ReportLong
// core/model/carry.rs
pub struct Carried { pub documents: Vec<CarriedDocument>, pub exports: Vec<ExportKept>, pub certainty: u8, pub above: u32 }
pub fn of(m: &Model) -> Result<Carried, QueryError>;   pub fn bring(m: &mut Model, from: &Carried, with_certainty: bool, cx: &mut Context) -> Result<(), WriteError>;
// core/vault/again.rs. The note is read and written here; the caller holds the lock and has no records open
pub enum Wanted { Begin, Back { length: i64, head: [u8; 32] } }
impl Vault { pub fn want(&self, w: &Wanted) -> Result<(), VaultError>;   pub fn exchange(&self, s: &dyn SecretStore, cx: &mut Context) -> Result<Exchanged, VaultError>;   pub fn exchanged(&self) -> Result<(), VaultError>; }
pub enum Exchanged { NoNote, Done { wanted: Wanted, left: Option<LastGood> }, GivenUp(Why) }       // `exchanged` removes the note: step 6
impl Backup { pub fn keep(&self, good: &Good) -> Result<(), BackupError>; }   // Found gains `kept: bool`
```
```ts
report_text({ about }): { address: string | null; subject: string; text: string };   report_open({ text }): { code?: 'report_long' | 'report_no_program' }
again_look(): Read<{ sorted; rules; categories; accounts; files; taken_out; missing; exported: number[]; backup?: Code; earlier: { at: number; head: string }[] }>
again_start({ word }), again_back({ head }): { code: Code }      // 'started': HARVEST closes now
again_waiting(): boolean          // asked while app_state has not answered; does not wait for the worker
```
`again_start` and `again_back` go into `CHANGING` of `updates_app.rs`; the others into `HARMLESS`. What an exchange did is one of the `notices` of `AppState`.

## 10. Tests and tasks
Each test names what makes it fail. Step tests are unit tests beside the code, since the table of file steps in `vault.rs` is private to the crate; `crates/core/tests/carry.rs` holds the property. Days on screen are drawn with a given clock and a fixed zone.

**H1.** `a_report_holds_only_its_lists`, a property: shops, names, paths and amounts put into both fields of `About` never come out. `the_address_opens_what_is_shown`: read back out of the `mailto:`, with `&`, `%`, `#`, quotes, new lines and emoji. `too_long_is_said`. `a_release_has_one_address`: `test_release.py` with the allowed one, another one, both, and none set.

**H2.** `no_number_is_given_twice`, a property over 300 histories of new files, export, start over, go back, start over again, restore of any backup file with the records here good, behind, damaged or gone: no two papers with one number, no two exports of a year. `a_restore_leaps_when_it_cannot_know`, `a_restore_gives_back_the_backup_and_raises_the_floors_over_what_was_given_since`, and `a_newer_backup_after_a_restore_on_a_new_computer_is_not_a_way_of_its_own`. `nothing_of_his_answers_is_brought`: a new class in `vocab::class::ALL` fails until somebody decides about it. `a_kept_backup_is_never_thinned`: 40 backups later it is there, restores, and ten others are there too.

**H3.** `a_kill_at_every_step`: stopped after each file step, in both directions, with and without hard links and with a `-wal` left behind: the next start opens exactly the old or exactly the other set, never `RecordsGone` or `FirstRun`, and exactly one set more is on the list. `the_set_aside_file_keeps_its_bytes`. `three_tries_then_the_old_records`. `no_key_changes_nothing`. `a_held_file_waits_and_goes_on`. `old_drafts_and_said_are_gone`, killed before step 5 too. `every_command_waits`: a command sent at the start is answered from the new set. `never_beside_an_installer`: with the real `Updater`.

**H4.** `answers_come_out_the_same`: files, answers, start over, the same answers: equal totals. `the_drive_folder_is_not_read_again`. `never_stays_never`: the certainty in both directions. `twice_keeps_both`. Every row of section 6 from `again.json`; the button is off for "clea", on for " Clear ".

**H5.** `every_refusal_can_be_reported`: each shared place of section 3 has the link; on Setup, Recover and Restore the call holds no typed word. `how_tests.rs`. The page shows every id of `how.json` once, and no inline style.

**H6**, on the installed Windows app: E16 a report opens a stand-in registered for `mailto:`, and its text is the one shown. E17 start over with the invented family, killed once in step 2 and once between 3 and 4; then go back. E18 "How it works" at 1024 by 700. *By hand:* the report with Outlook, with Gmail in a browser, and with no program.

`core/` is `crates/core/src/`, `tauri/` is `app/src-tauri/src/`, `page/` is `app/src/`. One builder, one branch each, tests first. 95% of lines in new files: `ci.yml` measures the core, `app.yml` the app, where `webview.rs`, `main.rs` and `worker.rs` are left out; so the call to Windows goes into `webview.rs` and nothing with logic does.

| # | Task | Size | Files | Needs |
|---|---|---|---|---|
| **H1** | Report: text and address | S | new `tauri/report.rs`, `page/contract/report.json`; `tauri/{main,commands,webview,updates_app}.rs`, `app/src-tauri/Cargo.toml`, `release.yml`, `tools/{release,test_release}.py`, `app/smoke/proof.ps1` | the secret, for a release only. **First step:** 1,800 characters through `ShellExecuteW` on Windows; which addresses `harvest.exe` holds today |
| **H2** | Numbers once, kept backups | M | new `core/model/carry.rs`, `crates/core/tests/carry.rs`; `core/{backup,vault}.rs`, `core/model/{files,said,vocab}.rs`, `crates/core/ontology/*.ttl`, `tauri/worker_restore.rs`, `page/screens/Restore.tsx`, `page/contract/restore.json`, `page/{ipc,messages}.ts` | nothing |
| **H3** | The exchange at a start | M | new `core/vault/again.rs`; `core/vault.rs`, `tauri/{worker,worker_update,main}.rs`, `tauri/intake/settings.rs` | H2. **First step:** `request_restart` in the installed app, ten times |
| **H4** | Start over and go back, on the screen | M | new `tauri/again.rs`, `page/screens/settings/Again.tsx`, `page/contract/again.json`; `tauri/{main,updates_app}.rs`, `tauri/intake/backups.rs`, `page/{App,screens/Settings}.tsx`, `page/{ipc,messages}.ts` | H1, H3 |
| **H5** | The report dialog and its links; How it works | M | new `page/screens/help/*`, `tauri/how_tests.rs`; the page files of section 3, `page/shell/Rail.tsx`, `page/{App,screens/Settings}.tsx`, `page/messages.ts`, `core/read/mod.rs` | H4; `W3-export` A9 and the page of past workbooks merged |
| **H6** | Smoke test, hand checks; sentences in other specs | S | `app/smoke/walk.mjs`, `docs/measurements/help.md`, `W1-intake` 6 and 13, `W3-export` 5.1, `PLAN.md` 11 | all |

**Order:** H1 and H2 side by side, then H3, H4, H5, H6 one after the other. **Never beside** H1, H3 or H4: `W3-export` A8 and A10 and the workbook branches (`main.rs`, `updates_app.rs`, `intake/settings.rs`); beside H2: anything in `vault.rs`, `backup.rs` or `model/`.

## 11. What is left, and what is not known
**For the maintainer:** choose a mailbox (since 2026-12-28 the maintainer's own, `W4-release`), which stays as long as any copy of the program is in use, since a published installer cannot be called back; store it as the secret `HARVEST_HELP_ADDRESS`, and in the environment of `tools/release.py`, before the first release. **For the owner:** nothing.

**Left out:** noticing a crash; a report with a picture or file (he can attach one himself); starting over for one year or one account; deleting set-aside records or kept backups; a new recovery sheet; the film.

**Not known until tried:** what email programs do with 1,800 characters; whether the page may write to the clipboard in the installed app; whether `request_restart` always brings HARVEST back (the text tells him what to do if not); how long an exchange takes on his PC.

**Risks**
- *He starts over to repair one wrong answer.* The dialog says how many answers go, before the word.
- *A newer reader refuses a statement that an older one had counted.* After starting over its payments are missing. Documents says why, and going back brings them again.
- *The PC is lost twice, with no backup in between:* both restores leap to the same number. Two minutes after a restore a backup is made, so this needs two losses in two minutes, or no backup place.
- *More than 1,000 papers (or 20 exports) numbered after the last backup* would pass the leap. The app warns after 7 days without a backup.
