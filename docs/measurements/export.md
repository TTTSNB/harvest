# The export: speed, memory and the smoke test (W3-export task A11)

All data is invented. Budgets are those of `docs/specs/W3-export.md` "Speed": 12,000 payments in one year, 600 papers of 600 MB together (one of 20 MB, the rest of 0.968 MB), 95th percentile, release build, the hosted Windows runner (`windows-latest`). At this stage the test **measures and reports**; from task B7 on a missed budget stops the work. The test prints `within` or `OVER` for each budget and never fails on it.

The figures of the runner are filled in from its log (job `speed` of `ci.yml`, the lines that begin with `budget`). Nothing is recorded below that a Mac measured: it says nothing of the runner.

## What is measured where

| What | Budget | Where | Line printed |
|---|---|---|---|
| `export_look`, the records' part: `export_rows`, `open_items`, `seen`, `changed_since` | 1.5 s | `export_speed.rs`, job `speed` | `export_look without the disk` |
| The plan on the records' thread: `export_rows`, `seen`, `export_rows`, `plan` | 1 s | the same | `the click's job` |
| Workbook written (bytes, file, flushed) | 3 s | the same | `workbook written` |
| Workbook read back and proved against the plan | 3 s | the same | `workbook read back and proved` |
| Packet written and read back by `packet::write` | 60 s | the same | `packet written and read back` |
| **Stop** until "Stopped" (from the first "no" of the step to the error, the file emptied) | 1 s | the same | `stop until stopped` |
| Memory above the heap the open app holds: workbook written; read back | 250 MB | the same, a counting allocator | `memory, workbook written`, `memory, workbook read back` |
| Memory above the heap: packet | the largest paper (20 MB) and 60 MB | the same | `memory, packet` |
| The same, as the app asks them | | none: the commands are thin shells (`exporting/`), and are not measured, as the other commands are not | |

What the test leaves out, and why it matters little: the part of `export_look` that asks the disk whether the files of earlier exports are still there; the commit of the numbers of new papers that begins a click; and the reading of each paper from its sealed copy (`Papers::get` here makes the bytes again, from a fixed seed, and is part of the packet's time). A packet of 572 MB is written to a temporary file on the disk of the machine.

Memory is the heap, counted by the test's own allocator only while a figure is taken (so that no time is spent on counting in the others). It is the most the heap held above what it held when the call began; the pages the system maps for the files are not in it.

## The figures of the Windows runner

From run 51861191208 on `main` (bc6cb79), 2026-12-25. One figure is over its budget: the plan on the records' thread. That is with 12,000 payments in one year; it takes the year's rows twice (`export_rows` before and after `seen`), and in that time another click waits. See the note below the table.

| What | Budget | Runner |
|---|---|---|
| `export_look`, records' part (95th) | 1.5 s | 0.72 s |
| The plan on the records' thread (95th) | 1 s | **1.44 s, over** |
| Workbook written (95th) | 3 s | 0.15 s |
| Workbook read back (95th) | 3 s | 0.12 s |
| Packet written and checked | 60 s | 6.2 s |
| Stop until stopped | 1 s | 0.013 s |
| Memory, workbook written | 250 MB | 13.8 MB |
| Memory, workbook read back | 250 MB | 8.7 MB |
| Memory, packet | 20 MB + 60 MB | 19.1 MB |

The plan needs the rows twice, before and after the numbers of new papers are stored. Making the second time cheaper (only the numbers have changed) is the first thing to try if a year of his ever comes near this size. Until then the figure is only reported (from B7 on a missed budget is red).

## The smoke test, in the installed app (E11 to E15)

`app/smoke/walk.mjs` (function `exporting`, after the sorting screens and before E3), with `export.mjs` for what the page shows, `choose.ps1` for the system's window "Select Folder", and `explorer.ps1` for the windows of Explorer. Each step prints `ok E1x …`, or `FAULT E1x: looked for …` with what it saw and a picture of the page, and the next one goes on; the test ends with exit code 1 and the list.

| Step | What it does | What it proves |
|---|---|---|
| E11 | Chooses `Documents\Smoke, Accountant` in the system's own window (`choose.ps1` sets the path and presses "Select Folder", with the messages of that window), exports 2025 with open items | The default folder is in Documents; both files stand in the folder under their names, both are zip files, no part is left; the dialog names the open things |
| E11 | "Open folder" | `Shell.Application` lists the windows of Explorer with their paths: one shows exactly `…\Smoke, Accountant\2025`, with a comma and a space in the name, without `\\?\` |
| E12 | Reads the totals out of the workbook | Each category of Overview is the total of the sheet of that name, to the cent. |
| E13 | Exports again | Two more files, named "(2)"; the first two have the same SHA-256 as before; the page said "No figure has changed" before the click |
| E13 | Files one more shop under "Smoke supplies", then exports | The page names the category with both figures before the click |
| E15 | Eight invented files of 40 MB go into the inbox, then an export is stopped once the first paper is in | The folder is exactly as before (names and sizes), no `.harvest-part`; the dialog and the stop are told by the Stop button if the page has drawn it by then, else by the command it sends |
| E15 | The app is killed in the middle of the packet and started again | Parts stood in the folder while it was killed; after the start none is left and the folder is as before |
| E14 | Drops the workbook, the packet and the whole unpacked packet into the inbox | No figure moves, no statement is read, no paper is stored twice; the packet and the workbook have their words |
| | The whole of E11 to E15 | It took no more than 170 s; the plan allows the job to grow by three minutes in all |

On the hosted runner on 2026-12-25 a stop in the middle of papers of 40 MB each took 0.2 s and 1.7 s, and E11 to E15 took 62 s together.

`app/smoke/standin.mjs` runs the page's part of E11, E13 and E15 against the built page in a browser on a Mac, with a stand-in for the commands (`export.mjs`, `standIn`): the names, the dialog, "Open folder" asking for the folder of the export, "No figure has changed", the two figures after a payment is sorted, and a Stop that leaves nothing stored.

### The cost in the job
- The totals of E12 are read by the smoke test itself. `harvest-cli`, which takes four minutes to build there, is built only on `main` and by hand, and then has to give the same totals.
- The inbox gets 320 MB of invented files for E15, which are stored sealed like any file; the step waits up to 150 s for them.

## By hand, on the Windows 11 machine (not done by the smoke test)

- The folder on a **stick that is pulled** during an export (E11, E15): the note stays, and the next start deals with the part. It needs a second drive that can go away in the middle of a write. A small VHD detached with `diskpart` while the packet is written would do it on the runner, and is more than the few lines the brief allows; it is not tried.
- The workbook in Excel, LibreOffice and Google Sheets: no warning, no repair, the same totals after a forced recalculation, text beginning with `=` still text. The zip unpacked with Windows Explorer; once one over 4 GB.
- "Open folder" with Explorer when the folder is on a network share (`\\?\UNC\` turned into `\\`).
