# W3-help: "Report a problem", "Start over" and "How it works"
Plan: `docs/plan/PLAN.md` D2, D15, D18, D19, D21 to D24, section 3 (Network), gates G6, G7, section 11. Builds on `W0-shell`, `W1-intake` (sections 5 to 7), `W1-updater`, `W3-screens` (sections 8.2, 9, 13) and `W3-export` (5.1, 7.3). Written 2026-12-25 by reading `main` at e807f74. Nothing was run; section 12 says what is not known. This file is public: every name and amount in it is invented.

**Goal.** He can ask for help without giving anything away, begin again without losing anything, and read in plain words what HARVEST does with his papers.

**What it cannot do.** HARVEST sends no report by itself and cannot see whether an email went out. "Start over" is no way to delete records: a copy stays on the PC and in the backup. "How it works" says what this version does, not what is planned.

**Words.** Those of `W3-screens`: "payment", "shop", "statement", "file", "sorted". The maintainer is "the person who looks after HARVEST", as in `messages.ts`.

## 1. Settled here, with the reason
| Choice | Why |
|---|---|
| The report is one text field that holds the whole email. What stands in it is what goes, byte for byte | "He sees exactly what it holds" (D18) is then true by construction |
| The app writes the first text, from fixed lists. The page only names the screen and the code | A shop or a file name cannot slip in through a screen |
| Beside "Open my email program" there is always "Copy the text" and the address | Windows cannot tell HARVEST whether an email window really opened |
| Start over makes a **new journal under the same key, store id and recovery sheet** | The stored files are sealed with that key. His paper stays good, and there is no new sheet to print |
| The new journal begins with **what is carried over** (4.2), in one row, before the file has its name | Paper and export numbers must not be given twice. A journal of no rows would also count as the beginning of every other one (`head_at(0)` is the same for all; `restoring` in `vault.rs`) |
| The old journal is kept beside the new one, and one click goes back to it | Without it "undo" would mean a restore, which today works only when the records do *not* open (`may_restore` in `worker_restore.rs`) |
| The backup made before is marked, and never thinned out | `thin` in `backup.rs` keeps the newest 10 files and one for each month. One evening of answers after starting over would delete the very backup he was promised |
| Each sentence of "How it works" that can become false rests on a named fact in the code | Section 6 |

# Part 1: Report a problem
## 2. What the email holds
```
To:       (the maintainer's address)
Subject:  HARVEST problem report

What happened:

-- HARVEST wrote the lines below. They hold no amount, no name and no file. --
HARVEST 0.1.4 on Windows, build 26100
Screen: Settings
Message: backup_failed
Backup: backup_failed
Files waiting to be read: 3
Last time: did not close normally; crates/core/src/pdf.rs:212
```

| Line | From | Left out when |
|---|---|---|
| Version, system | `commands::build()`; the build number from `windows-version`, which is in the lock file already | never |
| Screen | a fixed list: the ids of `ScreenId`, `detail`, `setup`, `recover`, `restore`, `problem`, `updates` | not in the list |
| Message | a code from the lists of `worker::Code`, `intake::Code`, the filing codes and the update codes | none, or not in a list |
| Reason | only for a file that was not counted: the stored name of the refusal, such as `section-total`, and the row number if the text on screen shows one | no such file |
| Backup, files waiting | `Status.backup.code`, `Status.to_read` | the records are not open |
| Last time | section 3.3 | it closed normally |

**Not in it, though it would help:** the layout of a statement (it can say which bank), the day of a file, the ending of an account, the sheet number, any id, any text of an error. He can write such things himself.

Below the field: "Please do not add recovery words or whole account numbers. An email can be read by others on its way." Recovery words never come near: on `setup`, `recover` and `restore` only the screen and the code are passed.

## 3. How it goes
### 3.1 Opening the email
- **Open my email program:** the app builds `mailto:` with the address, the subject and the text of the field, percent-encoded with `%0D%0A` for a new line, and hands it to Windows with `ShellExecuteW`. The page gives only the text, never an address or a link. The window's own rules (`own_origin`, no new windows) stay as they are.
- **Length.** Programs cut or refuse long addresses, and the limit differs. HARVEST opens at most **1,800** encoded characters. The first text needs under 700. If he writes more, the button gives `report_long` and the way is "Copy the text".
- **No email program:** `ShellExecuteW` answers an error, or Windows shows its own "choose an app" window. The second looks like success. So the sentence about copying is always there, not only after a failure.
- **Copy the text** uses the page's clipboard. If that is refused, the text in the field is selected and he reads "Press Ctrl+C to copy it." HARVEST keeps no copy of the report and does not note that one was made.

### 3.2 The maintainer's address
It may not stand in the repository. It comes in when a release is built: `option_env!("HARVEST_HELP_ADDRESS")` in `report.rs`, set in `release.yml` from a repository **secret** of the same name, so that the log masks it.
- **It is not secret afterwards.** The installer is public, and anybody can read the address out of the program. So it must be a mailbox made for this purpose, never a private address (section 11, 1).
- `release.yml` stops before building if the secret is empty or is not one plain address. A test build and a build on a developer's machine have none; they show the form of the third row below.
- `tools/release.py` looks for email addresses in the installer (`private`). It has to be told this one, from the maintainer's own environment, and must refuse any other. The installer is compressed, so finding none there proves little. `proof.ps1` therefore also asks the *installed* program that it holds exactly one.

### 3.3 After a crash
Crash reports to Microsoft are off (`webview::exclude_from_crash_reports`) and stay off. HARVEST leaves itself two notes, plain text, in the records folder:
- `running.txt`, written just before the window opens and removed at `RunEvent::Exit`. Still there at a start: it did not close normally.
- `last-stop.txt`, written by a panic hook: the version, and file and line in HARVEST's own code. **Never the message of the panic,** which can hold data. A path outside `crates/` and `app/` is cut to its last name, because it can hold the name of whoever built it.

A power cut or a Windows shutdown can look the same as a crash. So he is told only if there is a `last-stop.txt`, or if a file was being read (`reading.sealed` still holds a mark at the start). Otherwise it is one line in his next report and nothing on screen. Both notes go when he presses **Report this** or **Dismiss**.

If HARVEST does not start at all there is no window, so no report. The message box (`COULD_NOT_START` in `webview.rs`) becomes: "HARVEST could not start. Restart the computer and try again. If this comes back, call the person who looks after HARVEST. Nothing has been deleted."

### 3.4 Where the link stands
**Report this** stands beside every refusal, in the shared places that draw them, not in each text: `Outcome` and `Note` in `Click.tsx`; the `look-failed` blocks; the error lines of `Settings`, `Documents`, `Questions`, `Restore`, `Recover`, `Setup`, `Updates` and the detail page; the panel of a file that was not counted; the notices at the top; `Problem`. It is a small link after the text, so that "Try again" stays the first button. In Settings there is a block of its own.

| State | He reads | Buttons |
|---|---|---|
| Settings, block "Help" | "If something is wrong or unclear, you can write to the person who looks after HARVEST. You see the whole email before anything is sent." | **Report a problem** / How HARVEST works |
| Dialog "Report a problem" | "This is the whole email. Change it as you like. Nothing is sent until you press Send in your own email program." Then *To*, *Subject*, the field, the sentence of section 2, and "If no email window opens, press Copy the text, and paste it into an email to {address}." | **Open my email program** / Copy the text / Close |
| The same, a build without an address | "This is the whole report. This copy of HARVEST has no address to send it to. Copy it and give it to the person who looks after HARVEST." | **Copy the text** / Close |
| Opened | "Your email program should be open now. Look at the email there and press Send." | the same |
| `report_no_program` | "Windows found no email program. Press Copy the text, and paste it into an email to {address}." | the same |
| `report_long` | "This is too long to open that way. Press Copy the text, and paste it into an email to {address}." | the same |
| Copied; could not copy | "Copied." / "Press Ctrl+C to copy it." | the same |
| Start, after a stop (3.3) | "HARVEST stopped unexpectedly last time. Everything you had saved is still here." and, if a file was being read, "It was reading a file. If that file stops it again, HARVEST will skip it." | Report this / Dismiss |

The dialog keeps focus, Escape is Close, focus returns to the link. What he typed is lost on Close, and is not kept on the disk.

# Part 2: Start over
## 4. What goes and what stays
### 4.1 Thing by thing
| Thing | After starting over | Why |
|---|---|---|
| All answers: how payments were sorted, splits, reasons, changed amounts and days, rules, "the same payment", shops joined, who was paid by check | gone | D19 |
| His accounts, their names and what each is used for; the company question; "no statement for these days" | gone; asked again as the statements are read | They are answers |
| Categories | gone | They came from his answers or his past workbooks. He may be starting over because of them |
| Which year a past workbook is, what its headings mean | gone; asked again. The workbook stays stored | the same |
| "Stop counting" and "left out" of a file | gone: the file **is read and counted again**, or asked about. He is told the number | They are answers. Said before the word, because it is the one effect nobody expects |
| Stored files, with name and day added | stay, and are read again | D19 |
| **How sure HARVEST must be** (D22) | stays | It is a safety setting. Falling back in silence from "Never" to 90% would let HARVEST do more than he allowed |
| The number of each paper (`h:paperNumber`) | stays on its paper | "P12" in a file his accountant has must stay that paper (`W3-export` 5.1) |
| The numbers of past exports, for each year | stay used: the next export of 2025 is number 4 if there were 3 | the same; the mark in a file holds that number |
| "2025 was exported" | gone: the year is open again, and nothing asks first because of it (D24) | Every figure starts anew. A comparison with categories that no longer exist would mislead |
| The export files in his folder | not touched. HARVEST no longer lists them | They are his |
| A file that made HARVEST stop (`reader-stopped`, by this reader version) | stays set aside | Else it would close the app twice more |
| Half-typed answers, "Decide later", "Your last answers" (`page.sealed`); what he said of files not yet read (`Seen.said`) | gone | `W3-screens` 13: old drafts would come back |
| Inbox, Drive folder, backup place, Recycle Bin tick; the list of files seen | stay | They belong to the PC. Without the list, every file would be fetched from Drive again |
| Recovery sheet, key in Windows | the same; the old sheet opens the new records too | section 1 |
| Files in Drive, in the inbox, in the backup | not touched | D19 |

### 4.2 What is carried over
`model::carry::change(from: &Carried)` makes **one row**, the first of the new journal: each document (name, day added, size, type, paper number, and `reader-stopped` where it stands); the certainty as an answer, always written, so that the row is never empty; and for each past export an `h:Export` with its year, number, hashes and names, without figures, **and at once its undo**. `next_export` and the guard already count undone exports, and `Ledger::exported` does not. So no new term and no new shape are needed; the model version stays 1.

The documents come from the old records and not from the sealed files, as `W1-intake` had foreseen ("can rebuild from the files alone"): the sealed files hold no paper number, and a document whose sealed file is missing would lose its row and its number.

### 4.3 The steps, and what a kill leaves
Before the first: the word is checked again in the app, and the flag that holds commands back during an update (`installing`) is taken, so that an update and this can never run together. Then `Intake::rest`; not quiet in time: `still_busy`.

| # | Step | Killed after it, the next start shows |
|---|---|---|
| 1 | A backup, as before an update (`backup_before_update`), good and with nothing unread. Beside its records file an empty file `<its name>.keep`; `thin` passes over every records file that has one | the old records, with one more backup |
| 2 | The records close. The new journal is built as `again.<writer>.new`: key rows copied, the carried row, closed as one file. Read back: it opens with the key, both key proofs hold, `check::all` finds nothing, and documents and numbers equal the old ones | the old records. The unfinished file is swept (`WORKING` gains `again`) |
| 3 | `Settings.before` = day, length and head of the old journal | the old records. The note fits the live journal, so it is dropped |
| 4 | `records.harvest` gets a second name, `records.harvest set aside <n>`: a hard link, or where there is none a flushed copy. No `-wal`, `-shm` or `-journal` may be left | the old records; the second name does no harm |
| 5 | The new file is renamed over `records.harvest`: **one step, no moment without records** | the new records. Files are read again |
| 6 | `page.sealed` and `Seen.said` are emptied; the new journal is opened, a new `Intake` is started, the flag is let go | the new records. What belonged to the old ones is known by its history (below) |
| 7 | Two minutes after the reading ends the usual backup runs, since the head is another one | |

- `Vault::set_aside` as it is today moves the file away first. A kill there would lead to `records_gone` and to the recovery sheet. Hence the link in step 4.
- **The name of a history** is the first 8 bytes, in hex, of the head after row 1. It is kept with `page.sealed` and in `Seen`. If it is another one than that of the open records, drafts and `said` are dropped. `remember` carries it as well: the page still holds old drafts in memory and sends them when it goes (`keeper.flush` in `kept.ts`); the app takes no text of another history. An empty name, from before this change, fits.
- **Failure in steps 1 to 5:** the old records open again, the intake goes on, nothing has changed.
- **In the open app** the intake sits in a `OnceLock` (`intake_commands::Open`) and can never be replaced. It becomes a small holder that can. A restart of the program was not chosen: the old one still holds the lock and the single-instance name while the new one starts.

### 4.4 Going back
**Go back to my earlier answers** stands in Settings as long as `Settings.before` stands and a set-aside file with that head is there. It has no end date, since HARVEST deletes no set-aside file. It needs no sheet, because the key is the same.

The same steps, the other way round: a backup with `.keep`; a copy of the set-aside file; one added row with what has come since (new documents, paper numbers, export numbers); the swap. So a statement added after starting over stays, and no number is given twice in this direction either. What he answered since is not in it. The records he leaves are set aside too. If the backup place cannot be reached, going back goes ahead and says so: both sets of records lie on this PC.

**If the PC is lost:** the backup folder holds files of both histories. "I have a backup" offers the newest first and the marked one under "Earlier backups" (`Backup::find` sorts by time only). If he restores the old one while the new records are there, he gets the known question `parted`. That is right: they *have* gone different ways.

## 5. The screen
The last block of Settings, "Start over". Counts come from `again_look`.

| State | He reads | Buttons |
|---|---|---|
| Block | "Clear all your answers and begin again. Your files stay, and HARVEST reads them again." | **Start over** |
| Nothing answered yet | "You have not answered anything yet, so there is nothing to clear." | |
| No backup place (`backup_none`) | "HARVEST makes a backup first. Choose a place for backups, then come back here." | Choose a place |
| Dialog "Start over?" | "**This clears** all your answers: 412 sorted payments, 14 rules, 9 categories, and what you said about 5 accounts. HARVEST will ask you again." "**This stays:** your 57 stored files, your folders and backups, your recovery sheet, and how sure HARVEST must be before it files by itself. Files in Google Drive are not touched." "**Good to know:** HARVEST makes a backup first, and you can go back later in Settings. A copy of your records stays on this PC, so this does not delete them." | |
| with files taken out | "3 files you had taken out will be read and counted again." | |
| with exports | "Your accountant may have your workbook of 2025. A new one will show other figures until everything is sorted again." | |
| with missing files | "2 stored files are missing. Their payments will be gone until you add those files again." | |
| the word | "To go on, type CLEAR." | **Make a backup and start over** (off until the word stands there) / Cancel |
| Running | "Making a backup." / "Clearing your answers." / "Opening your records." "Please leave HARVEST open." | |
| Done, on Overview | "You have started over. HARVEST is reading your 57 files again. If you change your mind, choose Go back to my earlier answers in Settings." | Dismiss |
| Block afterwards | "You started over on Dec 25, 2026. Your answers from before are kept." | **Go back to my earlier answers** / Start over |
| Dialog "Go back to your earlier answers?" | "HARVEST opens your records as they were on Dec 25, 2026, 2:14 PM. Files you added since then stay. The answers you gave since then will not be in them." | **Go back** / Cancel |
| Gone back | "Your earlier answers are back." and if so "HARVEST could not make a backup first, because the backup place could not be reached. Both sets of records are kept on this PC." | Dismiss |

The word is compared without regard to capitals and spaces at the ends. Cancel has the focus when the dialog opens. "Undo" is not said anywhere: Undo is one click for one answer.

| Failed (`Code`) | He reads |
|---|---|
| `backup_place_missing`, `backup_full`, `backup_failed`, `backup_no_sheet` | the text of the code, then "HARVEST did not start over. Nothing has changed." |
| `still_busy` | "HARVEST is still reading a file. Try again in a few minutes. Nothing has changed." |
| `disk_full` | "There is not enough room on this disk. Nothing has changed." |
| `again_failed` | "HARVEST could not start over. Your records are as they were." **Report this** |
| `before_gone` | "HARVEST cannot find or open your records from before on this PC. They are also in your backup of Dec 25, 2026. Please tell the person who looks after HARVEST." **Report this** |

# Part 3: How it works
## 6. Facts and sentences
`tauri/how.rs` holds one function, `facts() -> Facts`. Each fact is **computed from the code it is about**, never typed in. A test writes `how.json` from it, as for the other contract files. The page shows a sentence only if its fact says so. The page's words are one record over all facts, so a new fact without words does not compile.

| Fact | Its place in the code | The test that fails |
|---|---|---|
| `reads`: statement, list | `intake::read::reader_for`, asked for every type `kind::of` can give | `every_kind_has_its_sentence`: a new reader without words |
| `receipts`, `forms`, `workbooks` | the same; false on `main` today | the same |
| `steps` | the variants of `ledger::Step`: every way a payment can get a place | `each_step_is_said`: a `match` without a catch-all |
| `learned` | `ledger::LEARNED_MAY_START` (false) | `what_files_by_itself_is_said` |
| `percentages` | whether the ledger makes a `Suggester` (`W2-suggest`); a constant beside it, false today | the same |
| `checked` | the variants of `read::Proof` | `each_proof_has_its_sentence`: a `match` without a catch-all |
| `network` | the hosts of `Rules` in `crates/update`, and the expected lines of `tools/network_crates.sh` | `only_the_update_goes_online`: another host or crate |
| `model` | no such crate and no setting; false | the same |
| `export`, `drive_copy` | whether the commands `export_start` and `export_copy` are registered in `main.rs` | `how_knows_every_command` |
| `watched_only_read` | the test I4 of `W1-intake` is named beside it | I4 |

## 7. The page
**Where:** a new line "How it works" in the rail under APPLICATION, below Settings, and the link in the block "Help". The rail of the approved design does not have it, but section 11 of the plan asks for the page in the app, and he will look for it there. Art: winter, as Settings.

**The words**, top to bottom, for today's facts. *Italics*: which fact a sentence needs.
- **HARVEST is not a chatbot.** It does not send your records to ChatGPT or any other online AI. Reading, sorting and adding up all happen on your own PC, in fixed steps that can be checked.
- **Watch it work** (the animation)
- **What does it read today?** Bank and card statements as PDF, and lists of payments downloaded as CSV, if it knows their layout. *reads*
  Not yet: photos and paper receipts, invoices, tax forms, and Excel workbooks. HARVEST stores them safely and reads them when an update can. *receipts, forms, workbooks: each word goes when its fact turns true*
- **How does it know it read a statement right?** It adds up every line and compares the result with the totals or balances printed on it. If they differ, nothing of that statement is counted, and Documents says so. *checked: Balanced, Running, TotalOnly*
  Some lists print no total. Then HARVEST shows you what it read and counts it only when you say the list is complete. *checked: Listed*
- **What does it file by itself?** It follows what you told it: a shop you said "always" for, and an account you said is only personal. It also sees when money only moved between your own accounts. Everything else waits for you in Needs review. *learned false*
  If you filed a shop before, HARVEST suggests the same again and says how often you did. It looks in your own past answers. It does not guess from what a shop sells. *percentages false*
- **What does it never do by itself?** It never counts a statement that does not add up, never pays or moves money, never sends anything to your accountant, and never changes or deletes files in your Google Drive folder. It gives no tax advice.
- **Can I check its work?** Yes. Every payment shows the page or row it came from. The original is kept. You can take back every answer.
- **Where are my records?** On this PC, locked with a key that Windows keeps for you, and in the backup place you chose. Your recovery sheet opens the backup if this PC is lost. If your backup place is a Google Drive folder, the locked backup is uploaded by Google's own app.
- **What goes over the internet?** (the sentence `github` of `updateMessages.ts`, unchanged) *network*
  The Microsoft component that draws HARVEST's window may send Microsoft basic diagnostic data. HARVEST turns off what it can. Google Drive is handled by Google's own app. HARVEST only looks at the folder on this PC. If you report a problem, you send that email yourself. HARVEST adds no amount, no name and no file.
- **Is there any AI in it?** No. *model false*

**When a fact changes**, its sentence is ready now:

| Fact | Then |
|---|---|
| `percentages` | instead of "If you filed a shop before ...": "Beside a suggestion you see a percentage, such as "83% likely Repairs". HARVEST works it out on this PC from your own earlier answers. It means: of 100 payments like this one, about 83 should belong there. It can be wrong, and it files nothing by itself." |
| `learned` | "HARVEST also files a payment by itself when your past answers were right often enough: at least {90}% of the time. You choose the limit in Settings, or Never." With Never: "You chose Never, so HARVEST files nothing from history." The last half sentence of `percentages` goes |
| `receipts` | the answer of the review page on faded receipts, and its second animation |
| `export` | "The workbook and the papers for your accountant are saved in a folder on this PC. You send them yourself." |
| `drive_copy` | "If you tick it, HARVEST also puts a copy in your Google Drive folder, and Google's app uploads it." |
| `model` | the answer of the review page on the optional helper |

**Not taken over from the review page,** because it is not true today: "or your past answers for it have been consistent enough to pass a strict test", the answers on receipts, tax forms and the AI helper, and uploading to Drive.

## 8. The animation
- **A bank statement:** the film of the review page (`pic` and `ROWS` in `docs/design/redesign/review/index.html`), 18 seconds, four steps, with its invented bank and shops. Three texts change: step 4 reads "It files a payment by itself only if you said "always" for that shop. Everything else waits in Needs review."; the closing words read "The other ten lines go the same way: filed if you said always, or you are asked."; "charge" becomes "payment". With `learned` the old words come back.
- **It cannot be copied as it is.** It builds text with `style='...'` inside, and the app's content policy (`style-src 'self'`) forbids that. It is drawn as React elements from the same function of time, with SVG attributes and classes.
- **A receipt or invoice:** the second button is there and stands off until `receipts` is true. Beside it: "Receipts and invoices: HARVEST stores them now and will read them after an update." No film of something it cannot do.
- **Less movement** (`prefers-reduced-motion: reduce`): it opens on the finished last picture and never plays by itself. The button **Play** is not shown; the four steps show the finished picture of each step at once. If he switches the setting while it plays, it stops there.
- It does not start by itself for anyone. **Play** starts it; it stops when he leaves the page or the window is hidden. The slider and the steps work by keyboard. The picture has a text of its own (`role="img"`), and the caption of a step is said once through `role="status"`. *Sizes:* at 1024 by 700 the picture is as wide as the column; at 200% text the steps stand below each other.

## 9. Interfaces
```rust
// tauri/report.rs: works without open records. Nothing it is given is logged
pub struct About { pub screen: String, pub code: Option<String>, pub reason: Option<String>, pub row: Option<u32> }   // each is looked up in its list; unknown: left out
pub fn first_text(about: &About, facts: &Machine) -> String;                 // Machine: version, system, build, backup code, waiting, last stop
pub fn mail(address: &str, text: &str) -> Result<String, Code>;              // ReportLong above 1,800
// crates/core
pub struct Carried { pub documents: Vec<CarriedDocument>, pub exports: Vec<ExportKept>, pub certainty: u8 }           // model/carry.rs
pub fn of(m: &Model) -> Result<Carried, QueryError>;   pub fn change(m: &Model, from: &Carried, cx: &mut Context) -> Result<Option<Built>, BuildError>;   // only what is not there yet
impl Vault {   // vault/again.rs. The caller has dropped the open records and made the backup
    pub fn begin_again(&self, key: &Docs, carried: &Carried, cx: &mut Context) -> Result<Opened, VaultError>;
    pub fn go_back(&self, key: &Docs, head: &[u8; 32], length: i64, carried: &Carried, cx: &mut Context) -> Result<Opened, VaultError>;
}
impl Backup { pub fn keep(&self, made: i64) -> Result<(), BackupError>; }    // the `.keep` file, read back
// tauri/intake/settings.rs: Settings.before: Option<LastGood>;  Seen.history: Option<String>
```
```ts
report_text({ about }): { address: string | null; subject: string; text: string }
report_open({ text }): { code?: 'report_long' | 'report_no_program' };   last_stop(): { reading: boolean } | null;   last_stop_read()
again_look(): Read<{ sorted; rules; categories; accounts; files; taken_out; missing; exported: number[]; backup?: Code; before?: { at: number } }>
again_start({ word }), again_back(): AppState | { code };   again_step(): { step: 'backup' | 'clear' | 'open' }
how(): Facts;   remember({ text, history })          // AppState gains `history`
```
`again_start` and `again_back` go into `CHANGING` of `updates_app.rs`; the others into `HARMLESS`.

## 10. Failure cases and tests
Each test names what makes it fail. Core file steps go through the private table of `vault.rs`, so that each can be stopped.

**H1, H2.** `a_report_holds_only_its_lists`: a property; shops, file names, paths and amounts put into every field of `About` never come out. `nothing_is_known_of_the_layout`: a refusal of each reader. `the_address_opens_what_is_shown`: the text read back out of the `mailto:` equals the field, with `&`, `%`, `#`, quotes, new lines and emoji. `too_long_is_said`. `a_panic_leaves_no_message`: a panic with an invented name in it, inside a contained job and on a thread of its own; the note holds a place in the code and nothing else. `a_normal_close_leaves_no_note`, an update's exit included. `a_release_has_one_address` (`release.yml`, `proof.ps1`). Page: `every_refusal_can_be_reported`: each shared place of 3.4 is drawn with a code and has the link; on Setup, Recover and Restore the call holds no typed word.

**H3.** `a_kill_at_every_step`: stop after each file step of 4.3, on a disk with and without hard links: the next `start` is always `Open`, never `RecordsGone` or `FirstRun`, with exactly the old graph or exactly the carried one. `no_number_is_given_twice`, a property over 300 histories of export, start over, new files, export, go back, export: no two papers with one number, no two exports of a year with one, also for a paper whose sealed file is missing. `nothing_of_his_answers_is_left`: the new graph holds, besides `Document`, only the certainty and undone exports; a new class in `vocab::class::ALL` fails until somebody decides about it. `the_sheet_opens_the_new_records`. `the_backup_from_before_is_never_thinned`: 40 backups later it is there and restores. `an_empty_journal_is_never_named`. `the_old_file_keeps_its_bytes`. `going_back_keeps_new_files`.

**H4.** `answers_come_out_the_same`: files, answers, start over, the same answers: equal totals. `a_late_thread_writes_nothing`: a job of the old intake after the swap is dropped. `old_drafts_do_not_come_back`: the page sends its text after the swap; a kill between steps 5 and 6. `what_he_said_of_an_unread_file_is_gone`. `a_file_that_stops_the_reader_is_not_started_again`. `never_with_an_update`: each while the other runs. `the_drive_folder_is_not_read_again`. `every_failure_leaves_the_old_records_open`, one case for each code. `the_word_is_asked_in_the_app_too`.

**H5.** Every row of section 5 from `again.json`. The button is off for "clea", on for " Clear ". Focus as described. After the swap no screen shows an old figure.

**H6.** The tests of section 6. `the_page_says_what_the_facts_say`: each fact both ways; every sentence of section 7 word for word. `less_movement_stands_still`: no frame is asked for. `the_film_needs_no_inline_style`: the drawn page has none in its markup. `no_word_about_what_is_not_built`: with today's facts "receipt" stands only under "Not yet" and at the switched-off button.

**H7**, on the installed Windows app: E16 a report opens a small stand-in registered for `mailto:`, and its text is the one shown. E17 start over with the invented family, killed once during step 2 and once after step 5; then go back. E18 "How it works" at 1024 by 700, and G7's network test while it is open. *By hand:* the report with Outlook, with Gmail in a browser as the `mailto:` program, and with none.

### Tasks
`core/` is `crates/core/src/`, `tauri/` is `app/src-tauri/src/`, `page/` is `app/src/`. One builder, one branch each, tests first, 95% of lines in new files. S is about a quarter, M a half, L a whole sitting.

| # | Task | Size | Files | Needs |
|---|---|---|---|---|
| **H1** | Report: text, address, notes after a stop | M | new `tauri/report.rs`, `page/contract/report.json`; `tauri/{main,webview,updates_app}.rs`, `Cargo.toml`, `release.yml`, `tools/release.py`, `app/smoke/proof.ps1` | nothing. **First step:** 1,800 characters through `ShellExecuteW` on Windows; whether a shutdown leaves `running.txt` |
| **H2** | Report: dialog and links | M | new `page/screens/help/{Report.tsx,words.ts}`, `page/reportIpc.ts`; the files of 3.4 | H1 |
| **H3** | Core: carry, begin again, go back, keep | L | new `core/model/carry.rs`, `core/vault/again.rs`; `core/{vault,backup}.rs`, `tests/again.rs` | nothing |
| **H4** | App: the steps, a replaceable intake, histories | L | new `tauri/again.rs`; `tauri/{main,worker,intake_commands,updates_app}.rs`, `tauri/intake/{engine,settings,mod}.rs`, new `page/contract/again.json` | H3, H1; `W3-export` A8 merged |
| **H5** | Page: Start over, go back | M | new `page/screens/settings/Again.tsx`; `page/{kept,keptIpc,ipc}.ts`, `page/App.tsx`, `page/screens/Settings.tsx` | H4, H2 |
| **H6** | How it works | M | new `tauri/how.rs`, `page/contract/how.json`, `page/screens/help/{How,Film}.tsx`, `page/screens/help/howWords.ts`; `tauri/{main,updates_app}.rs`, `page/shell/Rail.tsx`, `page/App.tsx`, `page/messages.ts` | H1 |
| **H7** | Smoke test, hand checks, the sentences in other specs | S | `app/smoke/walk.mjs`, `docs/measurements/help.md`, `W1-intake` 6 and 13, `W3-export` 5.1, `PLAN.md` 11 | all |

**Order:** H1 and H3 today, side by side. Then H2 and H6; then H4; H5; H7. **Never side by side:** H1, H4 and H6 with each other or with `W3-export` A8 and A10 or the workbook tasks still in branches (`main.rs`, `updates_app.rs`); H2 with H5 (`Settings.tsx`); H5 with H6 (`App.tsx`); H3 with anything in `vault.rs` or `backup.rs`. **From here on** a task that turns a fact of section 6 true (receipts, forms, workbooks, percentages, export) changes the page in the same pull request; its test makes sure of it.

## 11. Decisions left
| # | Who, by when | Question | Recommendation |
|---|---|---|---|
| 1 | the maintainer, before H1 is merged | Which address stands in the released program? Anybody can read it there, and an installer once published cannot be called back | A new mailbox only for HARVEST, forwarding to the maintainer. Store it as the secret `HARVEST_HELP_ADDRESS` before the first release |

For the owner: nothing. All else is settled above and can be changed without cost before the release.

## 12. Left out, and what is not known
**Left out:** a report with a picture or a file attached (he can attach one himself); sending without an email program; starting over for one year or one account (Undo and "Take back all" in Settings do smaller things); deleting set-aside records or old backups; a new recovery sheet; the film for receipts (with their reader, W2 and W5).

**A hole this does not close:** restoring an *older* backup also brings back an older highest paper number and export number, so a number could be given a second time after a restore. It is there today without this spec. The marks of section 4.2 do not help, since the newer records may be gone. For whoever works on `W3-export` next: after a restore, begin the numbers 1,000 higher.

**Not known until tried:** what `ShellExecuteW` and common email programs do with 1,800 characters; whether the page may write to the clipboard in the installed app; whether Tauri reports `Exit` when Windows shuts down; a rename over a file with a second name while a virus scanner looks at it (the retries of `vault.rs` apply).

**Risks**
- *He starts over to repair one wrong answer.* The dialog names how many answers go, before the word.
- *A newer reader refuses a statement that an older one had counted.* After starting over its payments are missing. Documents says why, and going back brings them again.
- *The backup from before is damaged, and the PC is lost.* Then the next older file is taken, as in every restore, and he is told which.
