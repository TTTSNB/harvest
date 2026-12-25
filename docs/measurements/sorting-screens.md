# The sorting screens: speed, sizes and the smoke test (W3-screens task 15)

All data is invented. Budgets are those of `docs/specs/W3-screens.md` "Speed": 12,000 payments in 8 accounts, 95th percentile, release build, the hosted Windows runner (`windows-latest`). A missed budget stops the work and is reported; it is not hidden by a spinner.

The figures below are of the hosted Windows runner, at commit d6dac3e of `main`, 2026-12-25. Those of a Mac say nothing of it and are not recorded here.

## What is measured where

| What | Budget | Records' part (cargo, job `speed` of `ci.yml`) | Page's part (smoke test, job `windows` of `app.yml`) |
|---|---|---|---|
| A click until the note stands: change, `todo`, `year` | 600 ms | `a_click_within_budget`, line `one filing, then todo and year` | not separate: the page only prints what it was given |
| `accept` of 300 payments, until the note stands | 2 s | `a_click_within_budget`, line `accept of 300` (the slowest of 10 is held to the budget) | as above |
| `todo` | 300 ms | `a_click_within_budget` (4,000 payments of one year), `a_todo_of_one_year_of_12000_payments_within_budget` (12,000 in one year), `todo_of_within_budget` (the page's list, with the three years looked at) | none |
| `year` | 60 ms | `a_click_within_budget`, `a_todo_of_one_year_of_12000_payments_within_budget` | none |
| `would` | 150 ms | `a_click_within_budget` (it was printed; now held to the budget) | none |
| `transactions` with all 12,000 in one year, until the rows show | 1 s | `a_todo_of_one_year_of_12000_payments_within_budget`, line `transactions, 12,000 in one year` (new) | step `Speed`, line `rows:` |
| A key in the search | 50 ms | none | step `Speed`, line `search:` |
| A scroll step | 16 ms | none | step `Speed`, line `scroll:` |
| `detail` | 100 ms | `a_detail_within_budget` | none |
| The picture of a page | 700 ms; 1.5 s while a file is read | `a_picture_within_budget` (new): width 1,500, alone and with another file read on the same PDF library | none |
| Changing the year, until Needs review shows | 700 ms | `changing_the_year_within_budget` (new): `todo` and `year` of each of three years in turn | step `Speed`, line `changing the year` |

The tests of the records' part are named `…within_budget`, so the filter of `ci.yml` (`within_budget -- --ignored`) runs them without a change of the job. The job runs on `main` and by hand.

### What the page's part is, and is not
- **The house.** Rows, a key and a scroll step need 12,000 rows in the page. Putting 12,000 payments into the installed app through its inbox means reading about 290 statements, which cannot be shown to take a minute (E5 allows three minutes for 20 files). So the smoke test answers the page's own request for `transactions` with 12,000 invented payments, where the page sends it (`fetch`), set up before the page starts (`register.mjs`, `houseScript`), and the page does the rest as it does. The Rust part of that answer is the line `transactions, 12,000 in one year` above. **Each part has the whole 1 s as its limit; their sum is read by hand** from the two logs into the table below. No split of the second was invented.
- **Rows:** from the click on "Transactions" in the rail until the grid says 12,001 rows and two frames have been drawn.
- **A key:** the browser's own event timing, from the key to the next picture. It reports no key under 16 ms and rounds to 8 ms; a key not reported counts as 0. 19 keys are typed.
- **A scroll step:** from the scroll event to the change of the rows in the page, over 40 turns of the mouse wheel. It does not include the browser's layout and paint, which the page cannot see. The step also asserts that the page holds fewer than 80 row elements and that at least 10 of the 40 steps changed the rows. The runner is a shared machine: the same page took 8 ms in one run and 28 ms in the next. So the step is measured up to three times and one of them must be inside the budget; all are printed.
- **Changing the year** is measured on the records of the smoke test's own house (the invented statements of E5, well under 1,000 payments): from the change of the year box until nothing in the page has changed for 300 ms. The records' part at full size is the cargo test above. It is not the sum of the two.
- `app/smoke/standin.mjs` runs the same code against the built page in a browser on a Mac, with a stand-in for the app's commands, so that the code can be tried without Windows (`npm --prefix app run build && node app/smoke/standin.mjs`).

## The figures of the Windows runner

Run `cargo test --locked --release -p harvest-app within_budget -- --ignored --nocapture --test-threads=1` (the job `speed`) and the job `windows`; the lines are printed in their logs.

| What | Budget | Records' part | Page's part | Together |
|---|---|---|---|---|
| A click: change, `todo`, `year` (95th) | 600 ms | 132 ms | not separate | 132 ms |
| `accept` of 300 (slowest of 10) | 2 s | 519 ms | not separate | 519 ms |
| `todo`, 12,000 in one year (95th) | 300 ms | 38 ms | none | 38 ms |
| `todo`, 4,000 in one year (95th) | 300 ms | 15 ms | none | 15 ms |
| `year`, 12,000 in one year (95th) | 60 ms | 7 ms | none | 7 ms |
| `would` (95th) | 150 ms | 42 ms | none | 42 ms |
| `transactions`, rows shown | 1 s | 23 ms | 80 ms | 103 ms |
| A key in the search (95th) | 50 ms | none | 16 ms | 16 ms |
| A scroll step (95th) | 16 ms | none | 7.5 ms | 7.5 ms |
| `detail` (95th) | 100 ms | 0.2 ms | none | 0.2 ms |
| A picture of a page, alone (95th) | 700 ms | 7 ms | none | 7 ms |
| A picture of a page, while a file is read (95th) | 1.5 s | 8 ms | none | 8 ms |
| Changing the year | 700 ms | 35 ms (95th, 12,000 payments) | 99 ms (the smoke test's own few) | not a sum |

## Sizes and keyboard (E10)

`app/smoke/fit.mjs`, for each of: the question "Your accounts and cards", the split form, Transactions with a payment open, the detail of one payment, and every screen of the rail (Overview, Documents, Needs review, Transactions, Tax forms, Reports, Export for accountant, Settings, which holds the block "Your accounts"):
- nothing is wider than the window and nothing scrolls sideways, at 1024 by 700 and at 512 by 700 (the page at 200% text);
- Tab reaches every visible button that is enabled (inside the dialog while one is open).

A fault of this kind does not stop the other steps: it is printed as `FAULT E10 …`, a picture is kept, and the test ends with exit code 1 and the list.

## Faults found in the screens

None open. The first run found that the table "Statement coverage" scrolled sideways at 512 wide; it now stands in two rows of six months there, and E10 passes at both sizes.

## By hand, on the Windows 11 machine (the plan's list, not done by the smoke test)

Narrator through one shop and one split; Windows text size at 200%; the display at 150%, where the digits of the page must be sharp; high contrast; "Update now" with half a split; a full disk during a filing. Also not driven by the smoke test: the block of 5.1 (a click that changes a second year he has begun). The house needs two begun years and a shop that is in both; E6 only shows that no block comes up before a second year is begun, and no step measures the size of the block.
