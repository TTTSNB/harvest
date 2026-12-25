# Help: what is proved where, and what only a person can try (W3-help task H6)

All data is invented. Nothing below was run on Windows when this was written: the smoke steps were written on a Mac, checked with `node --check`, and the page's part was run by `app/smoke/standin.mjs` there. The figures of the runner are filled in from its log; until then this says what each step looks for, not what it found.

## What is proved where

| Step | What it proves | Where | Run by |
|---|---|---|---|
| Ten restarts | The installed test build comes back from `request_restart` ten times, each start within 90 s of the one before, with one program only; the last start has its window and opens the records | `again.mjs` `restartTen`, called at the end of `update.mjs` (the job `windows-update`, test build: the only one that has the probe) | the job; at most 180 s |
| **E16** the report | "Open my email program" starts a stand-in registered for `mailto:` (this user only, `mailto.ps1`) with a link to the address of the dialog, with the subject of the dialog and exactly its text; no file name, shop or amount of the invented family is in the text, in the dialog or in the link | `report.mjs`, called by `walk.mjs` after the backup steps (job `windows`) | the job |
| The same, page only | The dialog hands over exactly the text in its field; with an address it has "Open my email program", without one only "Copy the text" | `standin.mjs` `reportSteps` | a Mac: `node app/smoke/standin.mjs` |
| **E17** start over and go back | Four rounds with the family the earlier steps filed: *a* the dialog's numbers (sorted payments, rules, categories, accounts, stored files) are those noted; `clea` leaves the button off, ` Clear ` turns it on; the app closes and comes back by itself with one `harvest.exe`; answers 0; files, certainty, key and backup place stay; every payment is read again. *b* "Go back to these": by itself again, and the note equals the first note (`difference` of `backup.mjs`: payments, their filing, figures, certainty, files). *c* start over killed in step 2. *d* go back killed between steps 3 and 4 (below). After *c* and *d* the start opens whole records, says "You have started over." or "Your records from before are open again." and the records agree with it; nothing of the exchange (note, `.next`, `again.*.new`) is left. At the end the records are equal to the first note | `startover.mjs` with `catch.ps1`, called by `walk.mjs` after E16, before E3 | the job |
| **E18** How it works | At 1024 by 700: no element wider than the window, none cut off by its own box, no sideways scroll; each of the questions in the list takes the focus to its heading, which is in the window, with an answer under it | `help.mjs`, called by `report.mjs` (installed app) and `standin.mjs` (Mac) | both |
| Budget | E16 to E18 together took no more than 180 s | `walk.mjs` `helping` | the job |

The jobs of `app.yml` change in three ways: the `windows` build gets an invented help address (`help@example.org`, see below), the smoke step 21 minutes instead of 18, and the update step 28 instead of 25, with its own folder of pictures. A failed step prints `FAULT <id>: looked for …`, takes a picture of the window (never with the eight words: the words are typed by `type` and the field is emptied before a picture of a failed step) and lets the next step go on. E3 and E5 find the app closed, the records as the first run made them, and the key.

## What the first Windows run found (h6a)

- **A fault of HARVEST, mended:** the dialog said "3 sorted payments" where two were sorted. `Cleared::of` counted every filing answer ever, also those changed or taken back, and every account that reading a statement made. It now counts the payments with a filing in force (a split is one), the accounts he said something of that still holds (whose it is, who paid it, the paper he put on it, his own name for it), and `is_none` is true for records that were only read. Tests: `tests/carry.rs`, the last three.
- **Steps that took the rest with them:** a failed E17a left its dialog open and E17b to E17-end failed at once. Each step now begins by cancelling an open dialog, and by ending and starting the app if Overview does not come back in 20 s.
- **E16** got no link in 60 s. The step now first asks Windows to open a link of its own with the stand-in, so that a fault of the registration is told from one of HARVEST, and its failure says what the page said, whether that probe arrived, what is registered, and which windows are open. The stand-in is registered the way the Default apps page wants a program (ProgID, Capabilities with `URLAssociations`, `RegisteredApplications`, the `mailto` class with `OpenWithProgids`) and all of it is taken away again. Microsoft's documents say a program registered like this is only a candidate and the person chooses it in Windows; so without a `UserChoice` Windows may ask which program, and that is what the probe will show.

## What the second Windows run found (51839017999)

- **E17 passed whole:** the dialog's numbers are those noted; "Go back to these" gives the first records again, equal in payments, filing, files and totals; both kills hit their moment (the one between steps 3 and 4 on the second try) and the next start opened whole records and said so. E16 to E18 took 77 s.
- **E16, what cannot be tried on this machine:** a link that the test opened by itself did not reach the stand-in either, though it was registered completely. So the step tries what it can (the text, the address, the answer of the dialog) and says NOT TESTED HERE for the rest. The rest is number 10 of the trials by hand (W4-release, section 5). HARVEST was told by Windows that the link was taken, and nothing opened; so the dialog now also says what to do if nothing opened.

## The build without an address

The ordinary build has no help address (`HARVEST_HELP_ADDRESS` is a secret of `release.yml`, never in the repository). The dialog then says "This is the whole report. This copy of HARVEST has no address to send it to. Copy it and give it to the person who looks after HARVEST." It has no *To* and *Subject* lines, no "Open my email program", and the buttons **Copy the text** and **Close**. E16 looks for exactly that when the job gives it no address, and `standin.mjs` looks for it on a Mac.

The plan wants the other half tried too, so the `windows` job builds with an invented address, `help@example.org`, for that job only (the proof and the privacy guard let `example.org` pass). With it E16 reads the address from the dialog, compares it with the job's, and registers the stand-in. The proof step then also looks for that address in the installed `harvest.exe` and for no other. This proves the address gets into the program and no mail leaves the runner; the real address is looked at only by `release.yml` and `tools/release.py`.

## How the kills hit their moment

The released program has no hook for this, and the test build has none either (it has only the restart probe), so the moments are caught from outside, by names in the records folder alone (`catch.ps1`, never a file's content):

- **Step 2** (the other set is being built): a file `again.<mark>.new` is there. The helper looks again and again without a pause and ends `harvest.exe` the moment it sees one. This is reliable if building lasts longer than a few milliseconds, which it does: the new records are written, closed, opened, proved by `check::all` and hashed.
- **Between 3 and 4** (the old records set aside, the other set not yet named `records.harvest`): the moment is the time between two renames and is far shorter than the time to end a program. So as soon as `records.harvest.next` shows, the helper holds it open without the right to be renamed. Step 4 then waits and tries again, while step 3 ends; when `records.harvest` is gone and `.next` is held, the program is ended. If `.next` was named `records.harvest` before it could be held, the round says **MISSED** and the exchange goes on by itself.
- After a kill the step reads the names on the disk and says what it found (`note`, `records.harvest`, `.next`, number of unfinished files). If they are not those of the moment, the step fails with FAULT, so a kill at the wrong time proves nothing in silence. A missed round is put right by the other direction and tried again, three times at most. Three misses are a FAULT and a line **MISSED, so not proved** at the end.

**Not known until Windows has run it:** how often the hold wins the race with step 3 (a hold on `.next` could also stop the removal of its second name, `again.*.new`, one step before, if hard links gave it one; then the round ends in the wrong place and the step says so); whether retries of step 4 last until the program is ended. If the moment cannot be hit this way, the way left is a hook in the test build (`worker::again` has the probe as an example), which touches the exchange and is therefore not done here.

## What only a person can try

1. **The report with Outlook** (classic and new): the email opens with the whole text, the address and the subject; nothing is sent until he presses Send; the text is the one in the dialog, new lines kept.
2. **The report with Gmail in a browser** (Chrome and Edge, as the program for `mailto:`): the same; a text just under the limit (1,800 characters once encoded) opens, and a longer one says `report_long`.
3. **The report with no program for `mailto:`**: Windows says so or asks which program; the page says "Windows found no email program. Press Copy the text, …" and Copy works.
4. **Windows' own "choose an app" window** when a `mailto:` is opened the first time: it looks like success to the app (`ShellExecuteW` answers above 32); the dialog still shows the address and Copy.
5. **Start over by hand** with his real papers: the numbers in the dialog are those he expects; after the restart the files are read again for about a minute (the screen "Putting your records in order"); "Go back" brings his answers; what the words say is understood by someone who has not seen the plan.
6. **A restart that does not come** (kill the new program before its window opens): the page's words "If it is not back after two minutes, open it yourself" are true, and the records open whole at the next start by hand.
7. **A scanner holding a file** in step 3 or 4 (copy the records folder from a drive a sync program watches): the problem screen with "Try again", and `again_waits`.
8. **Escape, Tab and the screen reader** in both dialogs; focus back on the link he pressed.
9. **How it works** at 1024 by 700 and at 125% and 150% text size: nothing cut off; the picture under the first answer is readable.

## Corrections in other specs (made with this task)

- `W1-intake.md` 6: a backup marked `.keep` is not thinned and not counted among the ten. 13: "Start over" is no longer out of scope.
- `W3-export.md` 5.1 and 13: "Start over" is built; it and a restore keep every number from being given twice.
- `PLAN.md` 11: "How it works" is built, and Settings carries "Help" and "Start over".
