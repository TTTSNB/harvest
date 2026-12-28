# W5-first-start: one guided first start

Builds on `W0-shell` (keys, sheet), `W1-intake` 6, 9 and 11 (backup, folders, restore), `W3-help` (report, "How it works") and `W4-release` 4. How HARVEST is packaged and delivered is `W5-store`. Written 2026-12-27 against `main` at fd84c97, revised the same day after an independent review and the first trials (`docs/measurements/drive-on-windows.md`, "the trials" below). Nothing of it is built. This file is public: every example is invented.

**Goal.** The owner sets HARVEST up himself, in another city, with the maintainer on the phone. As few decisions as possible, and on the good path no visit to Settings.

**Words.** "He" is the owner. "The maintainer" is on the phone and sees nothing of his screen. "Google's app" is Google Drive for desktop. "The two folders" are `HARVEST papers` and `HARVEST backup`. "The place" is the folder My Drive in which they lie.

**Two parts.** Sections 1 to 9 are the **first delivery**: what must be there before he gets HARVEST. Section 10 is **Later**: it reaches him as an update.

## 1. Decided, with the reason
1. **One press for Drive.** "Use my Google Drive" is his word for all of it: find, make two folders, set both, make the first backup. If Google's app is missing or not ready the press still holds, and HARVEST goes on by itself once it is ready. It is not kept over a restart.
2. **Two folders, side by side**, named `HARVEST papers` and `HARVEST backup`, made by the same press. The backup may not lie in the watched folder (`PlaceOverlap`). 3.1 says before he presses who can read which.
3. **"I have a backup" comes before the words**, on a screen of its own.
4. **HARVEST starts no other program and never sees his sign-in.** It opens one fixed web page and looks at what Windows shows of Google's app.
5. **Certainty before convenience.** HARVEST makes folders only in a place it has recognised by the rules of section 4. In every other case he chooses the folders.
6. **Mirroring** (Google's app keeping an ordinary folder instead of a drive) is not recognised. Choosing the folder once is enough for the first version.
7. **Two small things are in the first delivery because he is alone at the PC:**
   - *One press prints two sheets.* Nobody beside him notices that there is only one, and a sheet cannot be printed again later.
   - *"I have a backup" before the words.* Otherwise he sees eight new words on a new PC and may print a sheet that opens nothing he has. Nobody beside him would see it.

   Both change `Setup.tsx`, which gets the numbers for the phone anyway.

## 2. The good path
| Step | He does | Clicks |
|---|---|---|
| 1 | Start | 1 |
| 2 | Print two sheets; Print in the window of Windows; types two words; Go on | 3 |
| 3 | Use my Google Drive; reads the result; Go on | 2 |

**Six clicks and two typed words**, then Overview. On the call one more: Check backup. This holds with Google's app installed, signed in with one account, and streaming (its default). It rests on trial E8: if `afterprint` does not come in the installed app, he presses Go on once more, and it is seven. If Google's app is missing: one click more in HARVEST, and Google's own installer and sign-in.

His papers are then added as today, with `Add documents`. The guided steps for them are in section 10.

## 3. The screens, with their words
Words are written for Windows; `say` makes the Mac's. They stand in `screens/first/words.ts`; the sentences of codes stand in `messages.ts` with the others. The frame is that of today's set-up (`Frame`, `.steps` at the side); no new look.

**On every step**
- At the side: `FIRST STEPS`, then `1 Welcome`, `2 Recovery sheet`, `3 Google Drive`, each with `Done`, `Current` or nothing.
- Under the buttons, always at the same place: `On the phone? Say: step 3.1.` A number never gets a second meaning; a new screen gets a new number.
- Beside it the link `Report a problem`.

### Step 1, Welcome
**1.1** Title `Welcome to HARVEST`. Text `HARVEST keeps your tax records on this PC. Setting it up takes a few steps. You can stop after step 2 and go on another day.`
Buttons: `Start` (primary), `I have a backup`. Below the second: `For a new PC, or if HARVEST was here before. Have your recovery sheet ready.`
"I have a backup" opens the restore screens of today. They get numbers: **R.1** choose the folder, **R.2** the eight words, **R.3** two versions of the records, **R.4** a file that could not be read, **R.5** working.

### Step 2, Recovery sheet
**2.1** Title `Print your recovery sheet`. Text `If this PC breaks, your backup and this sheet open your records on a new one. Nobody can replace the sheet, and HARVEST cannot print it again later. HARVEST prints it twice. Keep both away from the PC, one of them in another building.`
The sheet as today. Buttons: `Print two sheets` (primary), `I have no printer`, `Go on`.
Below: `If you close HARVEST during this step, it shows new words next time. Then destroy the sheets you printed before.`

**2.2** After printing. Title `Look at your two sheets`. Text `Are all eight words on both? Then type two of them here, so that HARVEST knows you have the sheet.` Field `The {first|second|third|fourth} pair of words`.
Buttons: `Go on` (primary), `Print again`, `Show the words again`.

**2.3** After "I have no printer", or "Go on" without printing. Title `Write the words on paper`. The sheet stays on the screen. Text `Write all eight words and the sheet number on paper, twice. The words stay here until you press the button.` Buttons: `I have written them` (primary), `Print two sheets`.

**2.4** Title `Type the words from your paper`. The words are gone from the screen. Field `All eight words from your paper`. Buttons: `Go on` (primary), `Show the words again` (back to 2.3).

The print style draws the sheet twice, `Copy 1 of 2` and `Copy 2 of 2`, each on its own page. On `afterprint` the page goes to 2.2; `Go on` stands there also if that event does not come. Closing the print window without printing looks the same to HARVEST, so 2.2 asks him to look and does not say "printed". The words, their number and the rule "all eight if nothing was printed" stay as they are.

### Step 3, Google Drive
| No. | When | Title and text | Buttons |
|---|---|---|---|
| 3.1 | nothing pressed yet | `Use your Google Drive`. `HARVEST makes two folders in your Google Drive.` `HARVEST papers: put statements there, also from your phone, and HARVEST adds them. These files are not locked: whoever can open your Google account can read them.` `HARVEST backup: locked copies of your records. They open only with your recovery sheet. They use your Drive storage.` | `Use my Google Drive` (primary), `Not now` |
| 3.2 | pressed, app missing | `Google Drive is not on this PC yet`. `Press the button. Google's page opens in your browser. Download Google Drive there, install it and sign in. If Google asks whether to copy other folders of this PC, HARVEST needs none of them. Then come back here: HARVEST goes on by itself.` | `Open Google's page` (primary), `Not now` |
| 3.3 | pressed, app there, not ready | `Google Drive is not ready yet`. `Open Google Drive from the Start menu and sign in, if it asks you to. HARVEST goes on by itself when it is ready.` After two minutes, added: `Still waiting? You can choose the folders yourself, or press Not now and do this another day.`, and the button `Open Settings` | `Not now` |
| 3.6 | working | `Setting up your Google Drive`. One line at a time: `Making the folders.` `Making the first backup.` After one minute in the second: `The backup goes on by itself.` | none; after that minute `Go on` |
| 3.7 | folders set, first backup made | `Your Google Drive is set up`. `Two folders are there: HARVEST papers and HARVEST backup. The first backup is made. Google's app uploads it when you are online. HARVEST cannot see whether it has. Open HARVEST backup on your phone: it should hold a folder.` | `Go on` (primary), `Check backup` |
| 3.8 | it did not work; the sentence says why (section 6) | `Google Drive is not set up yet`, or, if the folders are set, `The folders are there. The backup is not.` | those of section 6 |

3.4 and 3.5 are kept for section 10; until then both cases lead to 3.8.

**One way out.** `Not now` is the only one in 3.1 to 3.5 and in 3.8. It opens Overview. The status bar says as today that there is no backup, and the next start opens 3.1 again until a backup place is set.

**The papers folder was already chosen** in Settings: it stays, and only the backup folder is made. 3.7 then says `HARVEST backup is there, and the first backup is made. HARVEST still reads your papers from {label}.`

**Check backup in 3.7.** From his press until the answer: `Checking the backup.` Then the line of section 5.3, or 3.8 if the check found something.

## 4. How the place is known
`first/look.rs` is a pure function over a trait `Google` (what Windows shows), so that every row has a test without Google's app. The trait gives: each drive with its letter, name and file system; the folders at a root; whether the app is installed; whether it runs. It reads neither the settings, databases nor logs of Google's app.

| Fact | From | Standing |
|---|---|---|
| Streaming puts files on a virtual drive and is the default; up to four accounts; the letter can change; the drive uses a FAT file system | Google's Drive Help 13401938, 13470231, 10838124, 16631477; "Advanced Drive for desktop configuration" | documented |
| One account, signed in: a drive named `Google Drive`, `FAT32`, type fixed; at its root `My Drive`, `Shared drives` and hidden folders; process `GoogleDriveFS`; an uninstall entry in `HKEY_LOCAL_MACHINE` with `DisplayName` `Google Drive` | E1 | measured |
| `PerAccountPreferences` in the registry does **not** say where the drive is | E1 | measured; so it is not used |
| HARVEST's folder check takes folders on that drive; the backup is made there and goes on after Google's app was stopped | E2, E3 | measured |
| The names with several accounts; `My Drive` in other languages; signed out | | open: section 9 |

**The rules, in this order**
1. *Candidates:* drives whose name begins with `Google Drive` and whose file system is `FAT` or `FAT32`.
2. *A candidate counts* only if the process runs, its root lists in time, **and** exactly one folder there has a known name of "My Drive". The list of names holds `My Drive`; another language is added only after E5 has shown it.
3. One counts: **ready**. Several: **several**. Some list in time and none counts: **not recognised**.
4. No candidate, or none lists: neither installed nor running: **missing** (3.2). Otherwise **not ready** (3.3). Signed out, starting and hanging cannot be told apart for sure, and what he has to do is the same.

**Looking.** Only while step 3 is on the screen and he has pressed; every three seconds; one look at a time. After "ready" one more look, three seconds later, must give the same root before anything is made: a drive that has just appeared may still be filling (E6).

**Time limits.** Google's drive can hang. Every call that touches it, in `look` and in `drive_use`, runs through `first/limit.rs`: on a thread of its own, with a limit of five seconds for looking and fifteen for making. This covers the drive's name, the root listing, `create_dir`, and the check with `settings::place`. A call that does not return is left alone, and the state is "not ready". A new look is allowed when the old one returns, or after 60 seconds. The settings are never changed inside such a call, so one that comes back late changes nothing but an empty folder, which the next press finds.

**What the page gets:** the state and nothing else. No path, letter, name of a drive or account.

## 5. What is changed, in which order
### 5.1 The safe change of settings
Today `Intake::change` (`intake/engine.rs`) changes the live settings and then saves. If the save fails, memory keeps the new places, and a backup is made in a place that the next start does not know. New order, under the one lock: clone, change the clone, save the clone, and only then put it in place of the live one. If the save fails nothing has changed.
- `choose` and `forget_watched` drop what is known of the old place (`drop_watched`, `backups.forget`) only after the save. `forget` also drops a question asked before (`asked`).
- A backup that ends after the place was changed notes `good` only if `settings.backup` is still the place it was made in. Today it would mark the new place as backed up.

### 5.2 `first`
```rust
/// Where the first steps stand: 3, or 0 for finished. Absent in older files.
pub first: Option<u8>,
```
**Absent, in this order:** a backup place is set: finished. No document in the records: step 3. Otherwise finished. So a set place wins, and nobody who already uses HARVEST is led through it.

**Written:** 3 by `Not now` and, in the same change as the places, by `drive_use`. 0 by `Go on` in 3.6 and 3.7, by choosing a backup folder in Settings, and after every restore. **After a restore step 3 does not open**: HARVEST makes no folder there, and the places come back with the restore (section 10 A), so he chooses nothing in Settings unless the page says so. "Start over" keeps the settings, so it stays finished.

**3 with a backup place set** (HARVEST was closed in between): 3.6 while there is no good backup, 3.8 if it failed, 3.7 once there is one.

### 5.3 "Check backup" answers
Today a good check leaves only the time of the last backup on the screen (the trials). `BackupState` gets `checked`, held in memory by `Backups`: when a check last came to its end without a fault (the time at its end), how many documents it mended, and whether a newer copy of the records did not open (`Checked::mended`, `Checked::damaged`). Every other end of a check clears it, and so does another place. After a restart it is not known, and nothing is said.

| Found | Line under the state of the backup, in Settings and in 3.7 |
|---|---|
| nothing | `Checked Dec 27, 2026 at 4:45 PM. No fault found.` |
| documents mended | `Checked Dec 27, 2026 at 4:45 PM. {n} documents were copied again. The backup is whole.` |
| a newer copy that does not open | `Checked Dec 27, 2026 at 4:45 PM. The newest copy of your records did not open, an earlier one did. Press Back up now, then Check backup again.` In 3.7 without the last sentence, and with the button `Back up now` |

A fault, a missing document and a check that could not end keep their words of today. The line stands in a `role="status"`.

### 5.4 One press: `drive_use`
One at a time: a flag is taken before the first step and given back also after a panic. A second call, and a `drive_look` meanwhile, answer `working`.
1. Look again (section 4). Not ready any more: answer with the new state, change nothing. A backup place is already set: `wrong_state`.
2. If `HARVEST backup` is there: does it hold a folder of another sheet (`HARVEST backup 1111-1111`, the form of `sheet_of` in `crates/core/src/backup.rs`) and none of this one? Then stop **before anything is made**, `drive_other_backup`. With "Use it anyway" the call comes again with `anyway` and goes on; both sheets then lie side by side, and neither touches the other.
3. For each of the two names (only the backup if the papers folder is set and stays): a folder is there: use it. Something else: `drive_name_taken`. Not there: `fs::create_dir`, never `create_dir_all`, never a file. If it answers "already exists", look again and use it if it is a folder.
4. Check both with `settings::place` against the records, the inbox, the exports and each other.
5. **One** `Intake::change`: `watched`, `paused = false`, `backup`, `good = None`, `next = ""`, `first = 3`. One sealed file is replaced once, so the two are never set apart.
6. Ask for the backup with the request there is (`backup_now`). E3: the first backup is made when a place is chosen. The page follows it in `intake_status`.

| Stopped | What is there | Next start |
|---|---|---|
| during step 2 of the screens | no records; what an unfinished set-up left is removed as today | 1.1, new words |
| after a folder was made, before 5 | one or two empty folders, no setting | 3.1; the press finds and uses them |
| after 5, before the backup is good | both places set | 3.6; the backup is due by itself (`turn_backup`) |
| in 3.7 | a good backup | 3.7 |

### 5.5 Commands
| Command | Does |
|---|---|
| `first_view` | whether step 3 opens now |
| `first_at(step)` | writes 3 or 0; anything else is `wrong_state` |
| `drive_look` | one look: `missing`, `not_ready`, `several`, `not_recognised`, `ready`, `working` |
| `drive_use(anyway)` | 5.4; joins `CHANGING` in `updates_app.rs`, so that it is refused during an update |
| `google_page` | opens the one address; takes no argument |

**The page of Google:** `https://support.google.com/drive/answer/10838124#windows&zippy=%2Cinstall-on-windows`, "Use Google Drive for desktop", opened at "Install on Windows", where the button is (tried 2026-12-28 in Edge; without the ending he has to look for it far down). No direct link to the installer: he should see that it comes from Google. `open_mail` stays as it is and still refuses everything but `mailto:`.

## 6. What can go wrong
Four new codes of `intake::Code`: `drive_other_backup`, `drive_name_taken`, `drive_no_folder`, `drive_no_answer`. They join the list in `report.rs`, `ipc.ts` and `messages.ts`; the tests there hold the lists equal.

| No. | What | Sentence | Buttons besides `Not now` |
|---|---|---|---|
| 2.1 | the print window does not open or report back | none | `Go on`, `I have no printer` |
| 2.2, 2.4 | the words do not match; Windows does not save the key | `sheet_wrong`, `code_*`, `store_unavailable`, as today | the form stays |
| 3.2 | the browser does not open | `Your browser did not open. Type this address there: support.google.com/drive/answer/10838124` | `Open Google's page` |
| 3.8 | `several`, `not_recognised` | `HARVEST could not tell which folder is your main Google Drive folder, so it made nothing. Press Open Settings. Under Backup, press Choose a place, make a folder called HARVEST backup in your Google Drive and choose it. Under Google Drive folder, press Choose folder and do the same with HARVEST papers.` | `Open Settings` (primary), `Try again` |
| 3.8 | `drive_other_backup` | `There is already a backup here, of sheet {n}. If that is yours, do not go on. Press Back and call the person who looks after HARVEST.` | `Back` (to 3.1), `Use it anyway`, two equal buttons |
| 3.8 | `drive_name_taken` | `There is a file called {name} where the folder should be. Give the file another name, then press Try again.` | `Try again` |
| 3.8 | `drive_no_folder` | `Google Drive did not let HARVEST make a folder. Open your Google Drive in Explorer and look whether it opens. Then press Try again.` | `Try again` |
| 3.8 | `drive_no_answer`: a limit of section 4 ran out while making | `Google Drive did not answer. Nothing was set. Press Try again.` | `Try again` |
| 3.8 | `place_overlap`, `place_unusable`, `disk_full`, `io` | as today | `Try again`, `Open Settings` |
| 3.8 | folders set, backup not good: `backup_place_missing`, `backup_failed`, `backup_full`, `records_fault`, `documents_missing` | as today in Settings; the backup is tried again by itself | `Try again` (makes the backup) |
| 3.7 | Google does not upload | **HARVEST cannot see it.** 3.7 says so and how to look | |

Every sentence of 3.8 has `Report this` below it. `{name}` is one of the two constants.

**Why "Back" does not lead to "I have a backup".** After step 2 the records are open, and restore is refused then (`may_restore` in `worker_restore.rs`). A sentence that sends him to that button would be wrong. Way back on the phone: close HARVEST, rename the folder `HARVEST Records` (where it lies: `W5-store` 2.3) to `HARVEST Records old`, start again, and press `I have a backup` on 1.1. Nothing is deleted. Section 10 A makes a button of it.

## 7. What HARVEST promises, and what holds it
**`how.json`, `never`** becomes:

> It never counts a statement that does not add up. It never pays or moves money. It never sends anything to your accountant. It never changes or deletes files in the papers folder it reads. In HARVEST backup it keeps its own locked copies and removes old ones. It makes these two folders only when you press Use my Google Drive. It gives no tax advice.

**`settings.driveNote`:** `HARVEST reads these files and never changes or deletes them`. `stopNote` stays.
**`network`** gets, after "Google Drive is handled by Google's own app.": `If you ask for it, HARVEST opens Google's page in your browser.` The same words go into `site/index.html` in the same change; `tools/test_site.py` holds the two equal.

**`how_tests.rs`** (`never_touches_drive_and_never_sends`, which today looks at `take.rs`, `listing.rs`, `emptying.rs` and `main.rs`) keeps all it checks and gets more. Each must be seen to fail once.
- *All of `app/src-tauri/src/` is scanned* for `create_dir` and `DirBuilder`, test files and what follows `#[cfg(test)] mod tests` left out. Allowed, with their number: `intake/engine.rs` 1 (the inbox), `exporting/files.rs` 1 (exports), `recycle.rs` 1, `updates.rs` 2, `first/make.rs` 1. A file that is not in the list fails.
- `first/make.rs` holds none of `remove_`, `rename`, `write`, `File::create`, `create_dir_all`. It is given only the two constants, and only `drive_use` calls it. The other files of `first/` hold none of these calls.
- *A release has no stand-in for Google:* outside tests there is one `impl Google for`, in `first/windows.rs`, and `first/` reads no environment variable.
- *One address:* the program holds one constant that begins with `https://support.google.com`, and the function that opens it takes no argument.

## 8. On the phone
The number says which screen he sees. This table goes on the maintainer's sheet.

| He says | It means | Ask |
|---|---|---|
| 1.1 | nothing is made yet | "Was HARVEST ever on a PC of yours?" Yes: `I have a backup` |
| 2.1 to 2.4 | no records yet; closing gives new words | the question about both sheets, below |
| 3.2, 3.3 | Google's app is missing, or not ready | "Do you see Google Drive in the Start menu? Does it ask you to sign in?" |
| 3.6 | working | wait; after a minute he can go on |
| 3.7 | folders set, first backup made | "Open HARVEST backup on your phone. Is there a folder in it?" Then: "Press Check backup. What does the line say?" |
| 3.8 | it did not work | "Read me the sentence below the title." |
| R.1 to R.5 | restoring | "Which number is on your sheet?" |

**Asked on every call, whatever went well:** "Do you have two sheets in your hand, with all eight words on both? Where will each of them be tonight?" He never reads the words aloud.

**Do not end the call before:** the line of the check says `No fault found.`, a folder is seen in `HARVEST backup` on the phone, and both sheets have their places.

**What cannot be taken off his hands:** the sheets; Google's download, sign-in and second factor; seeing that the backup is online, which only the phone or the web shows; fetching his papers from each bank, card and app.

**Accessibility.** Each screen begins with its `h1`, which takes the focus when the number changes, and only then. Lines that change by themselves stand in one `role="status"`, refusals in `role="alert"`; a look that finds nothing new says nothing. The page goes on by itself only after printing and after his press in step 3, never away from 3.7. The step at the side has `aria-current="step"`. At 200% text and in 1024 by 700 nothing is cut off. The sheets print on Letter and A4, one copy to a page.

## 9. Packages of the first delivery
One builder each, one branch from `main`, the named tests first and seen to fail, an independent review, and the commands at the end of `W3-export` 12.

**Order:** 1, 2 and 3 side by side; then 4; then 5; then 6. No two that run side by side touch the same file.

### Package 1: the safe change, `first`, the answer of the check
- **Files:** `intake/{engine,settings,backups}.rs`, `intake/{engine_tests,contract_tests}.rs`, `contract/intake.json`, `ipc.ts`, `messages.ts`, `screens/Settings.tsx`, `settings.test.tsx`.
- **First failing tests**
  - **F3** *a save that fails changes nothing:* both places in one `change`, and `choose` for each folder, with a save that is made to fail. Memory has the old places, the reloaded file has the old places, and after a turn of the backup there is **no file in the new place**.
  - **F4** *a backup that ends late:* the place is changed while a backup runs. `good` stays empty, and the next turn makes one in the new place.
  - **F5** *`first` absent:* the three cases of 5.2, with "place set and no document" giving finished; an older file opens; after "Start over" still finished; `choose` of a backup folder writes 0.
  - **F6** *the check answers:* the three rows of 5.3 with their literal sentences; a fault, another place and a restart leave no line.
- **Accepted when** these are green, and on the test PC "Check backup" on the Google drive shows `No fault found.`

### Package 2: looking
- **Files:** new `app/src-tauri/src/first/{mod,look,limit,windows}.rs`, `main.rs` (`mod first;`), `Cargo.toml` (features of `windows` only, no new crate). On other systems the answer is "missing".
- **First failing tests**
  - **F1** one table of invented PCs with the exact state for each: **the measured PC** (`G:`, `Google Drive`, `FAT32`, fixed, `My Drive`, `Shared drives` and hidden folders, process and uninstall entry there): ready; the same without the process; without "My Drive"; with two known names; `NTFS`; a USB stick called `Google Drive` without "My Drive"; a drive called `My Google Drive`; two such drives; no drive with and without the app installed.
  - **F2** a stand-in that blocks at each call of the trait: the answer comes within the limit; a look is refused while the old one hangs, allowed once it returns, and allowed after 60 seconds on an injected clock.
- **Accepted when** on the test PC the state is right with the app missing, quit, signed out and signed in.

### Package 3: steps 1 and 2, the numbers
- **Files:** `screens/Setup.tsx`, `screens/Restore.tsx` (numbers only), `print.css`, new `screens/first/{words.ts,Step.tsx}`, `App.test.tsx`, `restore.test.tsx`, `help.test.tsx`, `app/smoke/{walk,backup,pictures}.mjs` (the new buttons, two copies of the sheet).
- **First failing tests**
  - **F7** two copies in print, each on its page, and the words in no other printed element; without printing all eight are asked; the words are on the screen in 2.3 and not in 1.1, 2.2 and 2.4; `afterprint` leads to 2.2, and without it `Go on` does.
  - **F8** each number with its title, **as literal strings in the test**, not taken from `words.ts`; none twice; the focus moves only when the number changes.
- **Accepted when** the maintainer holds two sheets from a real printer, out of the installed app (E8).

### Package 4: making (after 1 and 2)
- **Files:** `first/{mod,make}.rs`, new `first_commands.rs`, `intake/{mod,engine}.rs`, `main.rs`, `updates_app.rs`, `commands.rs` (after a restore `first` is 0), `webview.rs`, `report.rs`, `crates/core/src/backup.rs` (the sheets in a place, by name), `how.json`, `how_tests.rs`, `site/index.html`, `ipc.ts`, `messages.ts`, new `contract/first.json`.
- **First failing tests**, on real temporary folders
  - **F9** *makes no folder:* `drive_use` in every state but ready leaves the whole tree byte-identical: names, contents, and no new entry. The same for `drive_other_backup` and `wrong_state`.
  - **F10** none, one or both folders there; a file with the name; a folder that cannot be written; a folder that appears between the look and `create_dir` is used. What was in them has the same bytes after. After a failure put in at each step of 5.4 the settings are the whole old or the whole new ones, and a second press ends with two folders, not four.
  - **F11** two calls at once: the second answers `working`, and one change is made. After a panic in the first a third call works. A stand-in that blocks in `create_dir` gives `drive_no_answer` and no change.
  - **F12** another sheet: stops, with its number; with `anyway` the files of the other are untouched and a backup of this one lies beside it. This sheet's own folder: no question.
  - **F13** section 7. No answer of the five commands holds a path, a letter, or the name of a drive: checked over `first.json` and over an invented PC whose drive name holds an address.
  - **F14** after a restore, also of records without a document, `first` is 0 and nothing is made.
- **Accepted when** one press on the test PC makes two folders and a good backup.

### Package 5: step 3 on the page (after 3 and 4)
- **Files:** new `screens/first/Drive.tsx` and its test, `screens/first/words.ts`, new `firstIpc.ts`, `App.tsx`, `App.test.tsx`, `messages.ts` (the old set-up words go), `app/smoke/*.mjs` where a start before the first paper now opens 3.1.
- **First failing tests**, all with literal strings
  - **F15** each row of 3.1 to 3.8 and of section 6 for its state, with title, sentence and buttons; `Not now` once in 3.1, 3.2, 3.3 and 3.8, and no other way out there but `Open Settings` where the tables name it.
  - **F16** the press holds from "missing" to "ready" without a second one; without a press "ready" makes nothing; leaving the step ends the looking.
  - **F17** 3.7 appears only when the backup is good, and holds no word of a check until there was one.
- **Accepted when** the maintainer accepts the screens beside the approved look.

### Package 6: proof, and the words he reads (after 5)
- **Files:** `app/smoke/`, `docs/guide/` (pages 3, 4 and 9 where a sentence or a button is no longer true, `FACTS.md`), `site/` ("Install Google's Drive app first" goes), `docs/measurements/drive-on-windows.md`, `W4-release.md` section 4 (it becomes the call of section 8).
- **First failing test:** **F18**, the installed app on the runner, where Google's app is not there: 1.1 to 2.2, 3.1, the press, 3.2 for real, `Not now`, Overview; started again: 3.1.
- **Accepted when** F18 is green, the trials below marked "before" have an answer, and somebody who has not seen it goes through section 2 once on the test PC, the maintainer on the phone and out of sight.

### Trials still open
| | Do | Decides | When |
|---|---|---|---|
| **E1**, rest | signed out; then a second account | that signed out gives "not ready" and two accounts "several" | before |
| **E6** | second Windows account, sign in to Google, list `G:\My Drive` each second from the moment `G:` is there; `HARVEST backup` exists online | whether three seconds are enough. If not, the wait grows; otherwise a second folder of the same name is made | before |
| **E7** | as a user without administrator rights: 3.2, download, install, sign in. Write down each window | the words of 3.2 and of the guide | before |
| **E8** | `window.print()` in the installed app: does `afterprint` come after Print and after Cancel, and not before? Two pages? | six clicks or seven; the `afterprint` step goes if it comes too early | before |
| **E9** | from the package of `W5-store`: drives, process, uninstall entry, making the folders, a backup, opening the page | whether a packaged HARVEST sees and does the same | before |
| **E4**, **E5** | "Mirror files"; the Google account, then Windows, in German and Spanish | section 10 B | later |

Results go to `docs/measurements/drive-on-windows.md`, without account names and addresses.

## 10. Later
Tests first as above. A to D go one after the other: A, B and C share `first_commands.rs`, B and D `Overview.tsx`, C and D `App.tsx`. The guide in E can run beside any of them.

### A. Restore
- `Look in my Google Drive` is the primary button of R.1, with the states of section 4. It makes nothing. Not found: `HARVEST found no backup in this Google Drive. Is it the right account? If you have just signed in, wait a minute and try again. You can also choose the folder yourself.`
- **R.1 lists every sheet found**, each with its number and the day of its latest backup: `Which number is on your sheet?` Today `restore_look` keeps only the sheet of the newest file. Until then he can choose the folder of the other sheet itself; that already works (`Backup::find`).
- **After a restore the places come back in one change, and no folder is made.** `backup` becomes the parent of the sheet's folder that the used file lies in. `watched` becomes the folder `HARVEST papers` beside that parent, only if it exists. A place that is set and can be reached stays. If the file's folder does not have the form `HARVEST backup {sheet}`, nothing is set.
- **Built (`first_commands.rs`, `restore_places`).** After a restore the page's answer carries the labels of what is on again (`Report.places`); the page adds "Backups go to {label} again." and, if so, "HARVEST reads new papers from {label} again.", or "Choose a place for the backup in Settings." `first` stays 0. A place comes back only if it lies in Google's My Drive as `first::Drive` finds it (Ready), My Drive itself included; a copy in Downloads, on a stick or on another disk sets nothing, and neither does a drive that is not ready in time. A place he had and can reach stays. If the drive does not answer, the answer holds no `places` and the page says nothing. The look runs through a `Gate` with a limit, and a call that comes back late changes nothing. Where the backup place in force holds the file used, that file and the newest file of its folder get the `.keep` note (`Backup::keep_found`) before anything can thin them; the intake that opens during a restore holds its backup turns (`RestoreHold`, at most 60 s) until the places are in order, however the step ends. If a note cannot be written the new backup place is not set; for a place he had, backups stay held for the run until he chooses the place again. A backup is then asked for. A person who restores ten times keeps one to two records files for each restore (one if he chose the newest), and no document of a backup is ever removed (`backup.rs`: only unfinished copies and the records files `thin` names). Two PCs that write to the same sheet's folder count each other's files among the ten; HARVEST is meant for one PC at a time.
- From `drive_other_backup` a button `I have a backup`, while the records hold no document: the records just made are set aside, not deleted, and R.1 opens.
- *Files:* `worker_restore.rs`, `commands.rs`, `first_commands.rs`, `Restore.tsx`, `contract/restore.json`. *Tests:* two sheets, both listed and each restored; `HARVEST papers` there and not there; tree byte-identical after the restore. *Accepted when* a restore on a second Windows account ends with both places set.

### B. Several accounts, his own choice, another place
- **3.4** `Which Google Drive?` `This PC has more than one. Choose the account you also use on your phone.` One button for each, with the name Windows shows and its letter. That name can hold his address, so it goes nowhere else: not into the report, a log or the settings. The page sends back a number that is valid for this look only.
- **3.5** `Show HARVEST your Google Drive`. `Press the button and choose your main Google Drive folder. It is often called My Drive. HARVEST makes its two folders in it.` `Choose the folder`. This also serves mirroring. Command `drive_pick`.
- **What he points to himself is not called Google Drive.** 3.7 then says `Two folders are in the folder you chose`, without the sentences about Google's app and the phone, unless section 4 recognises the place. If the folder is on the same volume as the records, this stays in "Needs your attention": `Your records and your backup are on the same drive of this PC. If it breaks, both are gone, unless another program copies that folder.`
- **A place that is set and cannot be reached** is replaced only after a question that names both folders: `Use the new folders instead?` `HARVEST cannot reach {old backup folder} and {old papers folder}. It would use HARVEST backup and HARVEST papers in your Google Drive from now on. Nothing in the old folders is deleted.` `Yes`, `No`, two equal buttons. Only the folders that change are named.
- *Files:* `first/`, `first_commands.rs`, `screens/first/Drive.tsx`, `Settings.tsx` (`inDrive`), `Overview.tsx`. *Accepted when* E4 and E5 are answered and each row is seen on the test PC.

### C. Steps 4 and 5: his papers
- **4.1** `Add your workbooks of past years`. `If you kept your books in Excel, add those files first. HARVEST learns from them where you filed each shop. No amount in them is counted. Have an old .xls file? Open it in Excel and save it as .xlsx first.` `Choose files`, `I have none`. **4.2** the counts that are not zero: `{n} workbooks read.` `{n} still being read.` `{n} need a step from you. Documents tells you which.` `Go on`, `Choose more files`.
- **5.1** `Add your statements and lists`. `Cards: the statements as PDF, all months of the year.` `Bank accounts: the list of payments, downloaded from the bank's website as CSV. HARVEST cannot read a bank statement as PDF yet.` `Payment apps: the list, downloaded as CSV.` `Add a list as you got it. If Excel opens and saves it, Excel changes dates and numbers, and HARVEST does not count it.` `Choose files`, `I will add them later`.
- **5.2** `What is here, and what is missing`: the counts, then one line for each year and account with gaps, `2025, card ending 0000: missing March, April.` Always last: `HARVEST can only name what is missing from accounts it has seen. Think of each card, bank account and payment app you used.` The gaps are those of Overview (`missingOf`, `lacking`), not a second reckoning, and wait until all files are read.
- `first` then also takes 4 and 5, and the good path has twelve clicks. *Files:* `screens/first/`, `App.tsx`, `first_commands.rs`. *Accepted when* the invented household goes through both.

### D. The quiet reminder, and the way back
- Overview, "Needs your attention", while no backup place is set: `Your records are only on this PC. A backup protects them.` `Use my Google Drive`. A line like the others: no window, no sound, no count of days. The line `backup_none` in Documents gets the same button. Once it is there, `Not now` no longer opens 3.1 at each start.
- Settings, under Help: `First steps`, which opens step 3; nothing that is set is asked again.
- **Report a problem** gets three lines from fixed words: `First steps: 3.8` (or `finished`), `Papers folder: set` or `not set`, `Backup folder: set` or `not set`. A number that is not in the list leaves no trace.
- *Files:* `Overview.tsx`, `Documents.tsx`, `screens/help/Block.tsx`, `App.tsx`, `report.rs`. *Tests:* an address or a path handed in as a number leaves no trace; the text stays under its limit.

### E. The rest
- **A cloud named rightly:** `copied_by` and the note `inDrive` go by the names "My Drive" and "Google Drive" in the path and miss others. They then use the root that section 4 recognised. *Files:* `exporting/files.rs`, `intake/{settings,engine}.rs`, `Settings.tsx`.
- **3.6 and 3.7 on the runner:** a stand-in for Google over an ordinary folder, in the `test-updates` build only; `proof.ps1` shows that a release does not hold it, and the list of section 7 names it.
- **Guide:** new pictures of 1.1, 2.1, 3.1 and 3.7; the rest of pages 4 and 9.

## 11. Risks
- *Google changes what section 4 reads.* It is measured, not promised. Then the state is "not recognised", and he chooses the folders: slower, never wrong.
- *Two folders of one name in Drive* (E6). Google allows it. HARVEST uses the one it finds by path; nothing is lost, but he may see two on his phone.
- *He believes the backup is online when it is not.* 3.7 says what HARVEST knows, and the call checks it.
- *Google's app offers to copy folders of the PC.* If he lets it copy Documents, his inbox is copied too. 3.2 says that HARVEST needs none; E7 shows Google's words.
- *The check of the backup reads through Google's app*, which may give the files from its own copy on the PC. "No fault found" says that the copies are whole, not that they are online.
