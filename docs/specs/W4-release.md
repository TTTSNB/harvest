# W4-release: from "built" to "he uses it"

Plan: `docs/plan/PLAN.md` waves W4 and W5, gates G1 to G12. Builds on `W1-updater`, `W1-intake`, `W3-export`, `W3-forms` and `W3-help`. Written 2026-12-25 by reading `main` at 9d85154, its workflow runs and the repository's settings. Nothing was built or run for it. This file is public: every example is invented, and nothing here says what the owner's papers hold or lack.

**Goal.** The owner has a first version he can trust, soon. The maintainer has tried what could hurt him, was there for the first hour, and can put a fault right without a visit.

**Words.** "He" is the owner. "You" is the maintainer. *To be built* marks a command or file that does not exist yet. "The test PC" is a Windows 11 x64 computer that is not his (question 2).

**The way there:** finish the open pages, prove the figures on your Mac, rehearse a release, publish 0.1.0 **for the test PC only**, publish 0.1.1, update the test PC with it, then install 0.1.1 at his desk. So his first program has already come through a real update.

## 1. What is missing

### 1.1 Gates
| Gate | Proved already | Missing |
|---|---|---|
| G1 statements | the readers' tests; `harvest-cli read <folder>` prints counts and ends with 0 only if nothing is refused | one signed run over all his papers, the exceptions named. **T6** |
| G1b exports | `exports.rs`; `private_exports.rs` for one card | the same run |
| G1c overlap | invented data only | statements, lists, and both, on his papers. **T6** |
| G2a sources | `past-check` joins the lines of his workbooks to payments and writes `pairs.tsv` for you | lines without a payment are counted, not put into classes, and nothing takes your signature. **T7** |
| G2b result | nothing. `harvest-cli export` files no answers, so every payment lands on "Not sorted" | the comparison itself. **T7** |
| G3 audit | rows without a payment are counted | the list by year, both ways. **T7** |
| G4 filing | not needed yet: `LEARNED_MAY_START` is `false`, so nothing files itself from history | nothing for the first version. It stays `false` |
| G5 trace | `every_number_has_a_source` (`export_plan.rs`), on invented data | the same over his papers. **T6** |
| G6 records | 1,000 killed writes (J5); 200 killed intakes (`windows-kills`); Mac and Windows restore each other's backup (`restore` in `ci.yml`) | **no backup and no restore was ever made in the installed app** (E5 stops before it). **T4** |
| G7 privacy | the guard in `ci.yml`; `fetch` scans the installer; `network_crates.sh`; E1 sees the page's own requests | what the running program connects to. **T5** |
| G8 windows | install without rights, first run, intake, sorting and update on a hosted server. Export in the installed app: pull request 81, not merged | **no run on Windows 11, none with SmartScreen, none by an ordinary user who then updates.** Section 5 |
| G9 design | approved | nothing |
| G10 coverage | 95% on both systems in `ci.yml` and `app.yml` | nothing |
| G11 export | his totals are formulas and are read back | the layout of his workbook and the Drive copy are stage B of `W3-export`. Not in the first version (question 1, answered 2026-12-25) |
| G12 effort | `harvest-cli effort` | a target you wrote down before the run. **T7** |

### 1.2 The way to him
| Thing | Today | Missing |
|---|---|---|
| Signing keys | `crates/update/keys/main.pub` and `spare.pub` are empty, so updates are off and `release.py tag` refuses | yours, section 3 A |
| Repository settings | immutable releases off, no tag rule, no secret `HARVEST_HELP_ADDRESS`, Pages off, no variable `PAGES_ON` | the same |
| `release.yml` | never ran. No tag, no release, no `docs/releases/` | the rehearsal |
| The rehearsal | would have stopped: `release.yml` wants the secret in the throwaway repository too. Built (T3): `rehearse` names it at its first stop and asks GitHub; it also makes a second version and tries the way back | the run itself, section 3 B |
| `main` | the job `speed` failed in each of the last three runs of `ci` on `main` that were not cancelled by the next merge, 9d85154 included: once `check_a_year_list`, twice `his_workbooks_within_budget` ("the reader's step" took 1.30 s and 1.45 s, budget 1 s). `tag` wants `ci` **and** `app` green for the very commit | **T1**, and no merges while a release is made |
| Installer | icon, name and version of the *program* are right | Windows' list of apps would name the publisher **"github"** (the default is the second part of the identifier). The installer file has the plain icon of its toolkit. No check of shortcuts. **T2** |
| Inbox | made in `Documents` | if OneDrive copies Documents, his statements go to the internet without a word. The export keeps out of it (`exporting/files.rs`), the inbox does not. **T8** |
| Download page | built (T10), never published | the browser's words (trial 3) |
| `README.md` and the repository's description | `README.md` is right about what is read (T10); it still says "nothing to install yet", true until step 20. The description on GitHub says "turns a year of statements, receipts and tax forms into an organized workbook", which is untrue of the first version | after step 20, change the sentence in `README.md`; you change the description: `gh repo edit TTTSNB/harvest --description "..."` |
| Email | written (T12), outside the repository | the names, the telephone number and the address of HARVEST; it goes out in step 25 |
| Google's Drive app | never tried (`W1-intake` 9, trials a to g). `docs/measurements/drive-on-windows.md` does not exist | section 5. **Trial 2 can change code, so it comes first** |

### 1.3 Work of W3 that has to be in before the first tag
Pull requests 81 and 82; H3, H4, H5, H6 (`W3-help`); F1b (`W3-forms`). F1b matters: today Tax forms and Reports say only "This screen is not ready yet.", and one photo keeps a year from ever being done.

**The first published version freezes the records.** A new kind of record after it needs the next model version, and an older HARVEST then cannot open them. So H3 and H4 merge before 0.1.0. What comes later may still add terms, by the rule in `W3-forms` 7.

## 2. Tasks
Each is one builder, one branch from `main`, tests first, an independent review. The commands to run are those at the end of section 12 of `W3-export`. S is one short sitting, M a long one.

| # | Task | Size | Files | Needs |
|---|---|---|---|---|
| **T1** | `main` is green and stays so | S | `crates/core/tests/model_exports.rs`, `app/src-tauri/src/filing/speed_tests.rs`, and the code they time | nothing |
| **T2** | The installer as he meets it | S | `app/src-tauri/tauri.conf.json`, `app/smoke/windows.ps1`, `app/src-tauri/src/webview.rs` | question 3 (answered: `TTTSNB`) |
| **T3** | The rehearsal goes through (built) | S | `tools/release.py`, `tools/test_release.py`, `docs/specs/W1-updater.md` 7 | nothing |
| **T4** | Backup, Recycle Bin and restore in the installed app | M | new `app/smoke/backup.mjs`; `app/smoke/windows.ps1` | pull request 81 (`choose.ps1` picks a folder in the system's window), T2 |
| **T5** | What the program connects to | S | new `app/smoke/network.ps1`, `app/smoke/windows.ps1`, new `docs/measurements/network.md` | T4 |
| **T6** | Acceptance, first half: papers | M | new `crates/cli/src/accept.rs`, its `main.rs`, `lib.rs`, new `tests/accept.rs` | nothing |
| **T7** | Acceptance, second half: his workbooks | M | the same, new `crates/cli/src/accept/books.rs` | T6 |
| **T8** | The inbox keeps out of OneDrive | S | `app/src-tauri/src/intake_commands.rs`, `exporting/files.rs`, tests | H4 merged |
| **T9** | Pictures made by a script | M | job `pictures` in `.github/workflows/app.yml`, `app/smoke/pictures*.mjs` and `pictures.ps1`, `crates/synth` (`--family`); `docs/guide/pictures.mjs` cuts them for page, guide and email (T10, T11) | all of 1.3, T2 |
| **T10** | Download page, README (built) | S | `site/index.html`, `README.md`, `tools/test_site.py`, `ci.yml`, `pages.yml` | the pictures of T9 |
| **T11** | His guide (built) | S | `docs/guide/`; `pages.yml`, `ci.yml` | the pictures of T9 |
| **T12** | The email (written) | S | outside the repository | step 24 |
| **T13** | The specifications say what is true | S | `PLAN.md`, `W3-export`, `W1-updater`, `W1-intake` | the answers to section 7 |

**Order.** Now, side by side: T1, T3, T6, and trial 2 of section 5 by you. Then T2, then T4, then T5. T7 after T6, and its runs start at once, because they find the faults that matter. T8 after H4. When all of 1.3 is in: T9, T10, T11. T12 last. T13 any time.
**Never side by side:** T2, T4, T5, T9 and H6 (`app/smoke/`); T6 with T7; T8 with H3 or H4; T10 with T11.
**From the green build of the release commit to `confirm`, nothing is merged,** also no work of the second contributor. A merge cancels the run that `tag` waits for.

### What each has to do, and what fails if it is wrong
**T1.** The reader's step missed twice by a third or more: treat it as the code. `check_a_year_list` missed once: run the same commit several times and see whether it is the code or the runner. Code: make it faster. Runner: measure as the scroll step does (up to three times, one must pass, all printed). A budget is raised only with your word (done once, 2026-12-25: the reader's step for a year of 4,000 payments 2 s, and new beside it 1 s for a year of his own size). *Fails if wrong:* `release.py tag` refuses on release day.

**T2.** `bundle.publisher`, `copyright`, `shortDescription`, `nsis.installerIcon` and `uninstallerIcon` (the `icon.ico` there is). The publisher must be right in 0.1.0: the installer remembers its folder under that name. The box of a failed start gets the sentence of `W3-help` 2 ("If this comes back, call the person who looks after HARVEST."), which was not built.
`windows.ps1` checks after the install: in the uninstall key `DisplayName` HARVEST, `DisplayVersion` equal to `Cargo.toml`, `Publisher`, `DisplayIcon`; one shortcut in the Start menu and one on the desktop, both leading to `harvest.exe`. After an uninstall both are gone, and these stay: `HARVEST Records`, `HARVEST Updates`, the inbox, the exports, the backup, the key in Windows. *Fails if wrong:* he sees a program by "github", or an uninstall takes his records.

**T3.** `rehearse` says at its first stop: set the secret with `gh secret set HARVEST_HELP_ADDRESS -R <repository>`, and asks GitHub whether it is there (`gh secret list` gives names only) before it goes on. After `confirm` it makes a second version, publishes it, and tries the way back of section 3 E: the first version is "latest" again and `update.json` of the newest address is the old one. It prints what GitHub answers, since nobody knows whether that is allowed with immutable releases. *Fails if wrong:* the first bad release has no stated answer.

**T4.** On the runner, after the steps there are: choose a backup folder; "Back up now"; "Check backup"; tick the Recycle Bin, and the statements that count leave the inbox and can be brought back; close; move `HARVEST Records` away and delete the key; start; "I have a backup"; the eight words; the same totals and the same number of files as before. The words are never printed. A second run in another Windows account, if the runner allows it. *Fails if wrong:* a PC breaks and the sheet opens nothing. This is the worst thing that can happen to him.

**T5.** While the smoke test runs, note once a second the remote addresses of `harvest.exe` and of its web view (`Get-NetTCPConnection`, by process). `harvest.exe`: GitHub's only, none before the first screen. The web view: Microsoft's only; which ones goes into the file. *Fails if wrong:* "How it works" says something untrue about his privacy. A connection shorter than a second can be missed; the file says so.

**T6.** `harvest-cli accept --folder DIR` *(to be built)*, macOS only, like `past-check`. DIR is outside the repository and holds `targets.txt` (written before the run), `papers/`, `books.tsv`, `signed.tsv` (exceptions you have signed, each with a reason) and an empty `out/`, refused by the rules of `refuse_out`. On the screen one line for each check: its name, counts, `yes` or `no`. Never a name, an amount, a day or a path, also not in an error. What you have to read goes to `out/`. It ends with 0 only if every line says yes. Checks: every statement proves itself or is signed (G1); balances chain; an unknown layout is refused (G1b); each account and month has one total from statements, from lists and from both (G1c); every number of the plan of 2023, 2024 and 2025 leads to a place whose text reads as that value (G5); two exports are the same bytes. *Tests:* the invented family passes; one changed cent, one missing page and one signed line that fits nothing each give `no`; every name and amount of the family is searched for in the output.

*T6 as built* (`crates/cli/src/accept.rs` the checks, `accept_run.rs` the run, `tests/accept.rs`; the same text is the help of the command, which any wrong call prints). The reading, records, ledger and plan are those of the app and of `past-check`: `read_papers` and `file_papers` in `main.rs` (each paper is read once and filed into four records of its own), `export::planned` and `export::proved`, `refuse_out`. Nothing is written but `out/`; the records live in a folder made for the run in the system's temporary folder (mode 0700) and go at its end, also after an error or a panic. No network crate is used.
- **DIR:** `papers/` (every statement PDF and list CSV, in any folders; never written to), `signed.tsv` (may be empty), `out/` (empty, refused by `refuse_out`), and `targets.txt`, `books.tsv`, which T6 does not open (T7 reads them). `harvest-cli accept --folder DIR [--pdfium LIB]`; exit 0 only if every line says yes, 1 if one says no, 2 if it could not run (fixed words on stderr).
- **`signed.tsv`:** `paper<TAB>sha256 of the file<TAB>reason` (a paper that is refused, has no known layout or is not filed) and `chain<TAB>sha256 of the statement after the break<TAB>reason`; `#` and empty lines are skipped; a reason is never empty; a thing is signed once. T7 adds its kinds in `accept::Sign`.
- **Screen (stdout):** a line for each check, `name count-name n ... [nothing 1] yes|no`, then `result yes|no`. `nothing 1` says the check had nothing to look at; it is then a no. Progress (stderr, counts only): `reading 26 of 400`, `filing 2 of 4`, `exporting 1 of 3`. Lines in order: `statements`, `exports` (files, proved, refused, signed, open), `layouts` (files, unknown, signed, open), `filing` (proved, filed, left, signed, open), `chain` (statements, accounts, pairs, broken, signed, open), `overlap` (accounts, months, both, differ), `trace` (years, planned, numbers, places, wrong), `repeat` (years, made, same), `signed` (lines, fit, stale). Example of a good run on the invented card: `statements files 35 proved 35 refused 0 signed 0 open 0 yes` ... `chain statements 35 accounts 1 pairs 34 broken 0 signed 0 open 0 yes` ... `trace years 3 planned 3 numbers 323 places 140 wrong 0 yes`, `repeat years 3 made 3 same 3 yes`, `result yes`. A bad one (a list that counts one payment otherwise): `filing proved 36 filed 35 left 1 signed 0 open 1 no`, `overlap ... differ 1 no`, `result no`.
- **`out/`:** one table for each line, `<name>.tsv`, always written, heading first, rows sorted, tabs. `statements`, `exports`, `layouts`, `filing`: file below `papers/`, sha256, problem, page, height on it, signed. `chain`: file, page, expected, found, closing day, the statement before, sha256, signed. `overlap`: a paper of the account, month, what statements, lists and both count. `trace`: year, what, sheet or paper, cell or page, expected, found. `repeat`: year, both sizes, first byte that differs. `signed`: lines that fit nothing.
- **After the first run on the real papers (T7):** `chain` counts a statement saved twice (same account, closing day and both balances, other bytes) as `again n` and goes on; two with one closing day and other balances stay a break. `filing` says for each paper not taken what the records answered: `asks-which-account`, `asks-something-else` or `refused`, no longer only `not-filed`. `trace` reads the amount of a list with the reader's own `read::printed` for the layout of that paper, and tells a truly other amount as it reads. `signed.tsv` takes `nothing<TAB>overlap<TAB>reason`, once, for `overlap` alone: with it a check that has no month both cover is a yes, and as soon as one is covered by both the line is stale (a no in `signed`) and the check is what it finds.
- **Limits:** a refusal gives its name and its place on the page, not expected and found: open the page. `trace` reads no answer of his (the command files none), so a place that is not printed text is a finding. A month counts as covered where a source's papers, joined where they meet, hold all its days.

**T7.** The same command goes on. For 2023, 2024 and 2025 it files each joined payment as his own workbook of that year has it, makes the plan, and compares.
- *G2a, G3:* each line of his workbook is in one class: joined, missing document, carried over, typed by hand, open. `out/lines-<year>.tsv` lists all but the joined. `yes` only when each stands in `signed.tsv`.
- *G2b:* for 2023 and 2024 the total of each category equals his, or the lines of the classes above make up the difference to the cent. `yes` only if nothing is left over. 2025 is compared with the lines entered that year.
- *G12:* decisions needed, against `targets.txt`.

*Tests:* the invented workbooks with one line of each class; a difference of one cent that no line explains gives `no`. *Fails if wrong:* his accountant gets a wrong total.
**A `no` is a finding, not an exception.** The builder gets counts and the class, never the paper. A fault in a reader is rebuilt with invented data first.

*T7 as built* (`crates/cli/src/accept/books.rs` the checks, pure; `accept_run.rs` `workbooks` the run; `tests/accept_books.rs` the faults, `tests/accept.rs` the command). His workbooks are read as `past-check` reads them (`past::open_books`, `past::said`, `Books::past_rows`: one join of every line, with all the workbooks in use), his answers go in as the app takes them, and the plan of each year is the one `export::planned` makes: nothing is added to the totals.
- **DIR, new or changed:** `books.tsv` (as for `past-check`: `book<TAB>path<TAB>year`, a path that is not absolute lies below DIR; `heading<TAB>heading<TAB>category`, an empty category says "no cost of the business"; two spellings of one category, as compared, are one) and `targets.txt` (`decisions<TAB>year<TAB>most`, a year once) are read by the run, before anything is opened; if one is missing or not in its form it is told in words (`books.tsv cannot be read`, `line 2 of the books file is not in its form`, the same for `targets.txt`) and the exit is 2. `signed.tsv` takes two kinds more: `line<TAB>mark<TAB>reason` and `payment<TAB>mark<TAB>reason`. The mark is a sha256 over the year, the sheet and cell, heading, name, day as written, amount, how often and the class of a line, or over the year, day, amount, shop and category of a payment (the nth of those that are alike): it changes when the line does, and is in the table beside it.
- **Answers, one after another:** for each year in order, each line that is joined files each of its payments with `answer_change` and `Decision::File`, one change to a click: `Whole(Business(category))`, or `Whole(Personal)` where the heading is "no cost of the business". A line with a heading that books.tsv has no word for is left, and said (`unsaid`). An answer the records refuse is counted and told (`refused`) and is a no. No split is made: a payment that two of his lines share is joined to neither, and stays a payment and two lines that he signs. Before a year is answered, G12 is counted for it with `effort::list` and `effort::count`, the answers being those of the year's own workbook and the workbooks of that year and the later years held out, so that the earlier years' labels and filings are what teach.
- **Classes, each line in one:** `joined` (the join gave it payments), `missing` (money paid, and no payment of exactly its amount is on any paper of the year or the month before or after it that no line is joined to: its paper is missing), `unsure` (the same, but one is: the names do not fit; `lines-<year>.tsv`, column `near`, gives up to three, the same day first, with day, name, paper and place; the join is not changed), `carried` (left over from the workbook of the year before), `typed` (an estimate, a shared bill, a sum, a refund, a line in two categories: no payment can be joined), `open` (more than one payment could be it, or it more than one line). A line with no amount is counted (`empty`) and in no class: it can change no total. A line under a heading that is no cost is listed, with its class, and needs no signature. A payment HARVEST counts as his cost (`Place::Business` of a category that is a cost) that no line of that category is joined to is a `payment`; for the last year, one after the day of his last dated line is `later`, listed and not asked for.
- **The comparison (G2b), for each category of each year:** his figure is the sum of his totals (`Total.says`), HARVEST's the total the plan's sheet of the category keeps in its first row. The difference is explained by the lines that no payment is joined to (taken off) and the payments that no line is joined to (put on). What is left is a no, never "other". Not as it should be, each also a no and each a row of `spots.tsv`: a total that is not what its cells add up to; his total that is not what his lines add up to (a refund of the wrong sign, a line counted twice, a line in two categories, which is read in the first only); a joined line that is not what its payments are, or whose payment HARVEST counts elsewhere (told where); a payment joined to more than one line; the plan's total that is not what its payments add up to. Both years of a turn of the year are told twice, once for the payment and once for the line.
- **Screen**, after `repeat` and before `signed`: `workbooks years 3 without 0 lines 412 empty 3 outside 0 unsaid 0 unused 0 refused 0 unplanned 0 yes` (no is: a year without a workbook, a heading without a word, a sheet with amounts that no total of his fits, such as one whose total is typed as a number, until he signs it as a `line` by the mark in `workbooks.tsv`, an answer refused, a plan not made, no line); `lines lines 412 joined 380 missing 11 unsure 10 carried 4 typed 6 open 1 payments 3 signed 35 left 0 yes` (left: what is not joined and not signed, both ways); `totals years 3 categories 27 equal 20 explained 7 wrong 0 yes`; `effort years 3 targets 3 decisions 61 over 0 yes` (over: a year above its target, without a count, without a target, or with an answer that fits no charge). `signed` now holds the lines and payments too. A bad run: `lines ... left 2 no`, `totals ... explained 6 wrong 1 no`, `result no`. A run with no books.tsv to speak of: each of the four says `nothing 1 no`.
- **Signing hundreds:** `class<TAB>year<TAB>missing|unsure|carried|open|typed<TAB>count<TAB>cents<TAB>reason` covers all the lines of that class of that year that are left once those signed one by one are taken off: exactly that many, of exactly that sum in cents (`lines.tsv` gives both as `left` and `left-cents`). It is held to a mark of the year, class, count and sum, so it is stale (a no in `signed`) as soon as either changes. A payment HARVEST counts, and a total that is wrong, are never signed by class.
- **`out/`:** `workbooks.tsv` (year, what, sheet, cell, text, mark), `lines.tsv` (year, class, lines, cents, left, left-cents), `totals.tsv` (year, category, his, harvest, difference, by-lines, left, ok; the largest left first), `effort.tsv` (year, decisions, target, clicks, after 10, 25 and 50, held, answers for held, rows without a charge, ok), `lines-<year>.tsv` for each year (class, sheet, cell, text, day, heading, category, his, harvest, paper, page, mark, signed, near: every line that is not joined and every payment that no line is joined to, the largest first), `spots.tsv` (year, category, what, sheet, cell, expected, found, difference, paper, page; the largest difference first). Nothing but counts is on the screen; the words and amounts are in the tables only.
- **Not proved:** the real workbooks and the real papers (the maintainer runs it); a line in two categories is read in the first only, so its second category shows as a no with the place of its total; `trace` still reads no answer of his, because the answers made here change no amount.

**T8.** The default inbox takes the rule of the exports: if Documents lies in OneDrive, `HARVEST Inbox` is made in his user folder. If he picks a folder there himself, he is asked as in `W3-export` 6.1. *Fails if wrong:* his bank statements are copied to a cloud he did not choose.

**T9.** *Built* (branch `w4/pictures`): the job `pictures` of `app.yml`, started by hand with the input `pictures` (a new workflow file could not be started from a branch before it is on main; this way it can, and no other job runs with it). It builds the installer as the `windows` job does, installs it, makes the invented household with `synth --family <folder> --seed 2025 --year 2025` (a card with twelve statements, a bank list, a payment app's list, one past workbook, one photo, one download that stopped halfway; 180 payments at 29 shops, and the moves between his accounts (12 top-ups of the app, 11 payments of the card, which HARVEST pairs and asks him about once each), one top-up that stands on two lists, one payment that wants a split; the same bytes for the same seed and year; every paper proven by the reader in `crates/core/tests/family.rs`), and runs `app/smoke/pictures.ps1`. That moves the clock of the runner to a fixed day while the program runs, because the program prints the day of the machine where no cut can leave it out (the Added column of Documents, the last backup in the bar at the foot, the names of an export); with the input `clock` off it leaves the clock alone and `pictures.mjs` lists each picture that names the real day. `pictures.mjs` goes through set-up (no picture is taken before Overview shows; the camera refuses, `app/src/picturescript.test.tsx` holds it; the eight words are typed back and never printed), feeds the inbox, answers until about 70 percent of the money is sorted (one rule, one split, one paper that needs him, the shop of the review picture left open), chooses a backup folder, backs up, and takes at 1280 by 800 with device scale 2: Overview, Documents, Needs review with a question open, the detail of a payment with the mark on its page, Export, Settings with Backup, "How it works"; and the four of the guide, in its names and cuts. Then it runs one export for the dialog of the guide. The window above the bar at the foot is the cut of the pictures of the page. The artifact `harvest-pictures` holds `site/`, `guide/` and `pictures.json`, which lists every picture that names a day or the user of the machine; the run ends red if there is one. *Fails if wrong:* the page shows a program he does not have.

**Run it.** (1) `gh workflow run app.yml --ref <branch> -f pictures=true` (add `-f clock=false` to leave the clock alone); (2) `gh run download <id> -n harvest-pictures -D /tmp/pictures`; (3) `node docs/guide/pictures.mjs /tmp/pictures` makes every picture of the page, the guide and the email in its size and cut (once before: `npm ci --prefix docs/guide`); (4) the builder looks at each picture and commits them; (5) to try it without Windows: `npm --prefix app run build && node app/smoke/pictures.mjs --standin app/dist /tmp/shots` takes what a page with canned answers gives (not the detail, not the program).

**T10.** *Built.* The page: what HARVEST does, three pictures (Overview, Needs review, one payment on its statement), what it reads and what it only keeps, installing with the three warnings in their order, his records, "By hand", and for whoever wants it the guide, `Get-FileHash`, all versions and the source. The browser's warning is told without its words until trial 3 gives them; then page and guide page 3 change together. `node docs/guide/pictures.mjs <folder>` makes all pictures of the page, the email and the guide from those of T9, and holds every cut. `tools/test_site.py` (in `ci.yml`) holds the rules, each seen to fail: nothing from elsewhere, no script, the sentences that protect him, one download only, "By hand" as in `W1-updater` 10, the internet as in `how.json`. `pages.yml` prints the guide and runs the check with `--release`: nothing goes out while a file is missing. *Fails if wrong:* he stands before a warning nobody told him of.

**T11.** *Built.* The ten-page guide in `docs/guide` takes the place of the two sheets planned here: what it is, setting it up, using it, how it works, year after year; "By hand" is on page 10. `FACTS.md` names the source of each sentence; `print.mjs` makes the PDF and says FAULT if a page is too full. The PDF is not in the repository: `pages.yml` prints it to `site/guide.pdf` when the page goes out, and `ci.yml` on a pull request that touches the guide or the page (artifact `guide`). You bring it on paper.

**T12.** *Written, and rewritten 2026-12-28.* It sends him to the setup page (`site/setup.html`), which he follows alone, says what to have ready, names the two warnings he will meet and the one at which he stops, and gives the number to call. Its pictures and links come from the page, so it goes out only after step 24 (step 25). Hold its sentences against the program once more that day.

**T13.** *Done 2026-12-25.* `W3-export`, "Both come before the release": stage A only, stage B with the first update. `PLAN.md` G8: a Windows 11 x64 PC that is not his, in place of a virtual machine; "with real ones" stays open (question 2). G11, D3 and D6: stage B and the reading of tax forms come with updates. `W1-updater` 13: which trials are dropped (section 5), and the virtual machine is the test PC. `W1-intake`: `intake-on-windows.md` was never written, and the logs of the runs of 2026-12-23 and 2026-12-24 do not hold the figures of its table; the spec now says so, and the rows are still to be run or dropped by a decision.

## 3. Release day
All commands run on your Mac. Use a clone of its own, because the worktrees hold `main` already:
```
gh repo clone TTTSNB/harvest ~/harvest-release && cd ~/harvest-release && git config core.hooksPath tools/hooks
```
A fresh clone has no address for commits of its own. Before the first commit set your GitHub no-reply address, the one that ends in `@users.noreply.github.com`: `git config user.email <that address>`. The privacy guard stops a commit or a push made from another one.
**`draft` and `publish` are yours alone.** `python3 tools/release.py --dry-run <command> <version>` shows what a command would do.

### A. Once: keys and settings
| # | Do | You should see | If not |
|---|---|---|---|
| 1 | `gh auth status` | the account TTTSNB is the active one | `gh auth switch`, then `gh auth setup-git` |
| 2 | Choose the mailbox for "Report a problem" (section 7, question 4). `gh secret set HARVEST_HELP_ADDRESS -R TTTSNB/harvest`, and type the address. On the Mac, in each terminal for a release: `export HARVEST_HELP_ADDRESS=<the address>` | `gh secret list -R TTTSNB/harvest` names it | without it `release.yml` and `fetch` stop |
| 3 | `mkdir -m 700 ~/harvest-keys`; `npm --prefix app ci`; in `app/`: `npm run tauri signer generate -- -w ~/harvest-keys/main.key`, then on an encrypted drive `npm run tauri signer generate -- -w /Volumes/<encrypted drive>/spare.key` | each asks for a password; use two long ones, kept in the password manager and on paper | nothing is lost: make them again |
| 4 | Keep a second copy of the spare elsewhere, and the main key apart from both | each key in two places, none beside its password | do not go on. With both keys lost he can never update again without a visit |
| 5 | Copy only `main.key.pub` to `crates/update/keys/main.pub` and `spare.key.pub` to `crates/update/keys/spare.pub`; pull request | in its `app` run the log has `ok  proof: a release build` and no line `skipped: keys/main.pub is empty` (or `spare.pub`) | the file is empty, or not the `.pub` one |
| 6 | GitHub, Settings, General, Releases: **Enable release immutability** | ticked | |
| 7 | Settings, Rules, Rulesets, New **tag** ruleset: active, target `v*`, no bypass, "Restrict updates" and "Restrict deletions" | `python3 tools/release.py --dry-run prepare 0.1.0` refuses nothing | it names the setting that is missing |
| 8 | Two-factor sign-in for you and the second contributor, who can also write to `main` and so to the download page | you both say so | the signature protects updates, not the page |

### B. Once: the rehearsal (needs T3)
| # | Do | You should see | If not |
|---|---|---|---|
| 9 | In the terminal with `HARVEST_HELP_ADDRESS` exported: `gh repo create <your account>/harvest-rehearsal --public`, then `python3 tools/release.py rehearse <your account>/harvest-rehearsal`. Before it makes anything it checks that `git`, `gh`, `npm`, `node` (22.22.2 or newer) and `cargo` are there, that the address is in the environment, and that the repository is public and empty | **First stop:** it prints the two settings and the one command for the secret, `printf %s "$HARVEST_HELP_ADDRESS" | gh secret set HARVEST_HELP_ADDRESS -R <repository>` (the address is never shown). After Enter it asks GitHub for the secret's name and for the two settings, and says "Not yet: ..." and waits again until all are there. Then it runs `prepare`, and stops for `ci` and `app`, and later for the installer on the test PC | it names the step, the folder of its files and the command to go on by hand from there (`python3 tools/release.py <step>` in its `src` folder), or to begin again: delete the repository, move the two folders it names away |
| 10 | Install its first file on the test PC in a Windows account made only for this, so that nothing of it is there when 0.1.0 comes. Open it; remove the account afterwards | HARVEST opens. (It asks the real address for updates; that is expected) | stop: this is a finding |
| 11 | Then `rehearse` makes a second version, publishes it, and says in one sentence each what GitHub answered: that the newest address gives the second list; then the way back of E: `gh release edit v<first> --latest`, and that the newest address gives the first list again. From you it wants, for each version: an Enter when `ci` and `app` are green, an Enter at the installer, the version typed (`draft` asks for it), and an Enter at the signer's password (the key of the rehearsal has none). If GitHub refuses (nobody knew whether immutable releases allow it), it says so, tries `gh release edit v<second> --prerelease` instead, and says that this is how the row of E must be answered; if that is refused too, it says that only the next version number is left. At the end it says "The rehearsal went through, and the way back of 3 E is: ..."; then delete the repository and the two folders it names | the sentences. A way that is not the row of E: write it into E, and into `W1-updater` 7 | |

### C. Each release. First 0.1.0, for the test PC only
**2026-12-28:** the tag v0.1.0 was made, but its build failed: the smoke test of `release.yml` did not know the help address. A number is not used twice, so read 0.1.1 for 0.1.0 and 0.1.2 for 0.1.1 below.

| # | Do | You should see | If not |
|---|---|---|---|
| 12 | Say "no merges" to everybody. `git switch main && git pull` | `git status` is clean | |
| 13 | `git switch -c release-0.1.0`; `python3 tools/release.py prepare 0.1.0`; write 1 to 8 plain sentences in `docs/releases/0.1.0.json`; commit, push, pull request, merge | "Now write the notes ..." | it says which setting or number is wrong |
| 14 | `git switch main && git pull`. Wait: `gh run list -R TTTSNB/harvest --branch main -L 4`. On 25 December `ci` on `main` took 37 to 39 minutes, so plan for that | `ci` and `app` green for this commit | cancelled: `gh run rerun <number>`. Red: mend it by a pull request, and wait again |
| 15 | `python3 tools/release.py tag 0.1.0` | nothing is printed when it worked. `git ls-remote --tags origin v0.1.0` shows the tag, and `gh run list -R TTTSNB/harvest --workflow release.yml -L 1` shows a run of `release` | "is not green": step 14 |
| 16 | `git fetch origin tag v0.1.0 && git switch --detach v0.1.0`; `python3 tools/release.py fetch 0.1.0` | it waits, then prints the SHA-256 | build failed by chance: `gh run rerun`. For a reason: this number is used up; go on with the next |
| 17 | Put `~/harvest-releases/0.1.0/HARVEST-setup.exe` into the maintainer's Google Drive and download it on the test PC (the user's PC gets it from the download page, step 2 of section 4). PowerShell: `Get-FileHash HARVEST-setup.exe`. Install, open, make a sheet, add an invented statement, close, open | the same SHA-256 as on the Mac (`shasum -a 256`); Settings says 0.1.0; it opens without a question | stop. Do not sign. The next number carries the repair |
| 18 | `python3 tools/release.py draft 0.1.0`; type the version; path `~/harvest-keys/main.key`; its password | "A draft of v0.1.0 is on GitHub." | it says what does not fit. Nothing is public |
| 19 | `python3 tools/release.py publish 0.1.0`. **It cannot be undone, and it does not ask again:** the version is public as soon as the command runs | "Now: release.py confirm" | nothing is public: do what it says |
| 20 | `python3 tools/release.py confirm 0.1.0`, then `git switch main` | "public and right" | wait some minutes, repeat. If it stays: section E |

**Release check (G7).** "How it works" says that HARVEST asks GitHub for updates, which is true only of a build with the keys. `release.py tag` and `draft` refuse empty keys (`keys()`), so every released version has them; `prepare` does not look. On the test PC of step 17, the installed 0.1.0 must show the Updates screen in Settings: if it does not, that build had updates off and the page is untrue of it. A run of `network.ps1 -Updates` over the release build (`docs/measurements/network.md`) is the measured form of this check.

### D. Then 0.1.1, the one he gets
| # | Do | You should see | If not |
|---|---|---|---|
| 21 | Mend what the test PC showed. Steps 12 to 20 with 0.1.1. In step 17 install it in a **second Windows account**, so that the 0.1.0 of the first stays | as above | |
| 22 | Test PC, first account, HARVEST 0.1.0: Settings, "Check now", read the notes, "Update now" | within a few minutes 0.1.1 opens with its note, the same records, no question. In `%LOCALAPPDATA%\HARVEST Updates` is one program | **he does not get HARVEST until this works.** Mend; 0.1.2 is then his |
| 23 | GitHub, Settings, Pages, Source: **GitHub Actions**. `gh variable set PAGES_ON --body yes -R TTTSNB/harvest`; `gh workflow run pages.yml -R TTTSNB/harvest` | https://tttsnb.github.io/harvest/ shows the page | `gh run list --workflow pages.yml -R TTTSNB/harvest` |
| 24 | On the test PC, download from that page and go through every warning (trial 3) | the words are those on the page; the SHA-256 is that of your Mac | correct the page first |
| 25 | Now send the email (T12): fill in the marked places, open its two links and look at its three pictures, and send it from the address he knows | he goes through the setup page, and calls when he wants to; section 4 | a link or picture is dead: step 23, and `python3 tools/test_site.py --release`, which needs the printed guide: first `npm ci --prefix docs/guide --ignore-scripts && node docs/guide/print.mjs site/guide.pdf` |
| 26 | Say "merges are open again" | | |

### E. Taking back a bad release
A published version is never deleted: installed copies fetch their own installer from it.

| State | Do |
|---|---|
| A tag, no draft | Nothing. The number is used up; the repair gets the next one |
| A draft | `gh release delete v0.1.2 -R TTTSNB/harvest`. The tag stays. If only the draft was wrong, run `draft` again with the same number: it is not used up. If the installer was bad, the number is used up |
| Published, he has not updated | Call him: "Please do not press Update now." Then `gh release edit v0.1.1 -R TTTSNB/harvest --latest`: the page's button gives the good one again, and HARVEST ignores a list older than one it has seen. **Not tried with immutable releases; T3 tries it.** An offer HARVEST already shows may stay until it is started again |
| Published, he has updated, it does not open | The message box offers "Go back". If not: "By hand", with you on the phone |
| Published, he has updated, it opens but is wrong | There is no way back once it has proved itself. Publish the repair as the next version, today. Until then he waits; his records and the backup made before the update are there |
| The main key may be stolen | `W1-updater` 7, "If a key is lost or stolen" |

## 4. He sets it up, and you are there when he calls
**Changed 2026-12-28 by the maintainer:** he follows `site/setup.html` alone, from the download to the first papers, and calls when something is not as written. No Store and no paid certificate for now. What the maintainer used to watch over is held in other places: the setup page stops him at a virus warning, asks for "Check backup" and a look at the phone, and says that the first workbook goes to the accountant only after a call. The day after the email, call him if he has not called, and ask for the four things at the end of `docs/guide/call.md`. The table below is the order of that page, with what you can check if he does call.

You see nothing of his screen. Each screen has a number (`W5-first-start` 3); he says it, and you ask what is in `W5-first-start` 8. The sheet for you is `docs/guide/call.md`.

**Have ready.** You have: the SHA-256 of the installer on paper; paper; `call.md`; from your Mac, on paper, the *counts* of T6 for his papers (files, statements that count, files not read). He has: the setup page, a printer with paper, his phone, and the sign-in of his Google account with its second factor.

**During it.** Say each step; he does it; you ask what the check says.

| # | He says | Step | Check before you go on |
|---|---|---|---|
| 1 | | Ask: is a Windows update waiting? Is Smart App Control still off? Right-click Documents, Properties: is it in OneDrive? | with OneDrive: the inbox must be outside it (T8) |
| 2 | | He opens the download page and downloads. He reads you `Get-FileHash`; you compare it with your paper, **not with the page** | equal. If not: stop, and find out why |
| 3 | | He goes through the warnings as the setup page shows them, and installs | HARVEST in the Start menu; Settings shows the version |
| 4 | 1.1 to 2.4 | He presses Start, prints two sheets, types two words back. Ask: "Two sheets in your hand, all eight words on both? Where will each be tonight?" He never reads the words aloud | all eight words readable on both. One goes where his important papers are, one to another building, **neither beside the PC**. No photo |
| 5 | 3.1 to 3.7 | He presses Use my Google Drive. 3.2 or 3.3: Google's app, installed and signed in by him. 3.6: wait | 3.7. "Open HARVEST backup on your phone: is there a folder?" |
| 6 | 3.7 | Check backup. "What does the line say?" | `No fault found.` Say that the backup needs the internet and uses his Drive storage |
| 7 | | His past workbooks first. He says which year each is and what each heading means today | each is named with its year. An old `.xls` is saved again in Excel first |
| 8 | | The papers of 2023 to 2026, by "Choose files" | the counts are those of your paper. If not: look for the file, do not guess |
| 9 | | "Your accounts and cards": he answers, you only listen | no account is missing, none stands twice |
| 10 | | He sorts one shop, undoes it, sorts it again, and opens the page behind one amount | he tells you what he sees at each press, and the undo brought it back |
| 11 | | Export 2024. He reads you three totals; compare with his own workbook | what differs is unsorted or on the list you signed. He says which file he sends and which he keeps |
| 12 | | A file put into HARVEST papers from his phone | it stands under Documents a little later, and is still in Drive. **Say that photos are kept but not read yet** |
| 13 | | "Report a problem": he opens it, reads it, sends one to try | it arrives in the mailbox |
| 14 | | Restart the PC. He opens HARVEST alone | it opens without a question, with everything there; the backup has a newer time |

If the hour is short: 1 to 8 and 14 today, the rest next time. If he says 3.8, 3.2 or 3.3 and the table in `call.md` does not help, stop there and look at it on the next call.

**He is not finished before:** 3.7 is reached; "Check backup" says `No fault found.`; he has seen HARVEST backup with a folder in it on his phone; both sheets are put away. Otherwise do not let him go on alone; if a total he knows is wrong, or the counts of step 8 are not explained, say: "Do not send anything to your accountant yet."

**After a week,** a call, he reads aloud, no pictures by email:
- *Status bar:* the day of the last backup, and whether the backup folder can be reached. *Settings:* the version, the last check for updates.
- *Documents:* is there anything under "Needs you", or "Not counted"? *Overview:* is a month missing that he has?
- *Google Drive:* did the last file from the phone arrive?
- Ask: "What did you do that you were not sure about?" and "Where is your sheet?"
- What he says becomes the list for the next version. A wrong total goes before everything else.

## 5. What only a person can try
The worst first. All with invented papers, on the test PC. Each is under ten minutes of your hands once the PC is ready. Results go to `docs/measurements/by-hand-on-windows.md` *(to be written)*, with the version and the day.

| # | Try | Passed when |
|---|---|---|
| 1 | **The PC is lost.** Backup in a Drive folder; quit Google's app in the middle of one backup, start it again, "Back up now". Then a second Windows account with Google's app signed in, and the printed sheet only: "I have a backup" | the same totals and files; the broken backup was named, "Check backup" finds no fault, and the next backup is good. This one must pass before the release |
| 2 | **Drive stops answering.** Streaming; quit Google's app during a download, then again with the network off; start it again. **Do this one now,** with the installer of a green `app` run on `main`: `gh run download <number> -R TTTSNB/harvest -n harvest-windows-installer` | HARVEST answers all the time and says that Drive is missing; afterwards every file is there once. *If a read hangs for good:* a way to give it up must be built before the release (`W1-intake` 9 c) |
| 3 | **Download as he does,** in Edge, from the real page (not from the maintainer's Drive), as a user without administrator rights | you reach the first screen with only the words on the page. Write each warning down |
| 4 | **Drive is only read.** 20 files from a phone or another PC; rename, edit and delete some on the web while HARVEST reads | the list and the version history in Drive show only your changes; each file is stored once |
| 5 | **The real update,** step 22, with the virus protection of Windows on | as there; no new warning. If one appears, the text at "Update now" must say so |
| 6 | **An update breaks off.** End the installer in Task Manager while it writes; open HARVEST by hand in between; then the page's "By hand", word for word | HARVEST opens with everything in it, and no word was missing |
| 7 | **The workbook** of the invented family in Excel, and in Google Sheets; recalculate (Ctrl+Alt+F9). Unpack the packet with Explorer | no warning and no repair; the totals stay to the cent; every file opens |
| 8 | **The sheet on paper,** on a real printer | one page, the words and the number, nothing else |
| 9 | **Drag** three files and a folder from Explorer onto the window | all are taken, once |
| 10 | **Report a problem** with Gmail in a browser, and with no email program | the whole text arrives; without a program the words of `report_no_program`, or "Copy the text" is found |
| 11 | **Windows display at 150%, text size at 200%:** Overview, one question, the detail of a payment | nothing is cut off; every button can be reached |

**Dropped for the first release:** Narrator and high contrast (he uses neither, as far as is known: ask him); a real power cut (6 breaks the program file in the same way); `harvest.exe` held open by another program (trial 5 of `W1-updater`; what he would see is not known, but the way out is "By hand", which 6 tries); mirroring (b: he gets streaming); 400 files at once (g); "Controlled folder access" (off unless somebody turned it on); a packet over 4 GB; Outlook; a full disk while sorting (tests hold it).

**When Microsoft's scanner stops the installer.** Seen on 27 December: one build, on the Windows 11 test PC; the builds before it were let through, `Trojan:Win32/Bearfoos.A!ml`. The ending `!ml` marks a guess of a trained model, which meets new programs without a signature more often; it is not proof of either. `app/smoke/scan.ps1` looks at every build in `app` and `release`. A flagged file is never handed out, and nobody is told to switch the protection off or to make an exception: compare its SHA-256 with that of the build, send it to Microsoft as the maintainer (https://www.microsoft.com/wdsi/filesubmission, "Software developer"), and wait for the answer. The lasting remedy is a signature: by the Store, or by a certificate of the maintainer's.

## 6. What waits
| Left out | When |
|---|---|
| The layout of his past workbook, the packet made for sending, the copy to Drive, the tax-form line (`W3-export` stage B) | first update, layout and packet to send first (question 1, answered 2026-12-25) |
| Reading tax forms; tax forms typed beside their page, Reports (`W3-forms` stage A) | a later update (decided 2026-12-25: the first version does not read tax forms) |
| Reading photos and receipts; reading forms by itself | later, each with its own spec |
| Filing by itself from history (G4) | after his answers of a year and a signed measurement |
| The local model; a reader process of its own; unpacking zip files | not before somebody misses them. The second is worth it if a file ever closes HARVEST |
| A code signing certificate | when Smart App Control is on, or a second person uses HARVEST |
| Several watched folders; the film on "How it works" | on request |

**Not left out, though it would be quicker:** the acceptance (T6, T7), the restore (T4 and trial 1), the update from a real 0.1.0 (step 22). They are what "he can trust it" means.

## 7. Questions for the maintainer
Answered by the maintainer on 2026-12-25 unless it says open.

| # | Question | Recommendation | Answer |
|---|---|---|---|
| 1 | `W3-export` puts its stage B before the release: his own workbook's layout and a packet made for sending. May the first version go out with stage A alone? | Yes. The figures are the same and each leads to its paper. Until B5, one rule stands on the screen and in the guide: send the workbook, keep the packet. T13 then changes `W3-export` and G11 | **Yes, 2026-12-25.** Stage A alone; stage B with the first update. T13 made the changes |
| 2 | On which Windows 11 x64 PC are section 5 and steps 10, 17 and 22 done? And G8 asks for real papers there: may that go? | A borrowed or rented one with a user that is no administrator, wiped afterwards; never his. An Arm machine on your Mac does for the pages, not for this list. Invented papers only: a rented PC is no place for his bank statements, and real ones meet Windows first on his own PC, in section 4, against the counts of your Mac | **The PC: answered, 2026-12-25.** A Windows 11 x64 PC with an Intel or AMD processor, own or borrowed, is there for the test before he gets anything. **Real papers on it: open;** the recommendation stands until it is answered |
| 3 | Which name does Windows show as the publisher of HARVEST? It cannot well be changed after 0.1.0 | `TTTSNB`: it is the name in the licence and in the address of the download, and tells nobody more than they can see already | **`TTTSNB`, 2026-12-25** |
| 4 | The mailbox for "Report a problem" (`W3-help` 11; step 2) | A mailbox made only for HARVEST | **The maintainer's own mailbox, 2026-12-28** (before that, on 2026-12-25: a new one only for HARVEST). Whoever has the program can read the address in it. Otherwise its address is a secret: it stands nowhere in the repository, only in the secret `HARVEST_HELP_ADDRESS` and in your environment |
| 5 | Does the first version read tax forms? (`W3-forms` 12, question 1) | F1b alone; typing in the next update, reading after it | **No, 2026-12-25.** They come in a later update. 1.3 stays as it is |

Still open from other specs, and not asked again here: the rest of `W3-forms` 12 and the other open questions of `W3-help`.

## 8. Risks
- *The acceptance finds a real fault late.* So T6 starts now, beside the last pages, and T7 at once after it.
- *Trial 2 ends badly.* The way out is known (mirroring, or giving up a read) but not built. It is tried first for this reason.
- *Windows takes the unsigned program away later.* Its reputation begins at zero with every version. Then "By hand" and a call; the lasting answer is a certificate.
- *He sends the complete packet.* Name, dialog, guide and step 10 speak against it; nothing can stop it before B5.
- *Nothing here was run.* That Windows would show "github" is read in the source of the pinned bundler (`tauri-bundler` 2.11.1), and that the rehearsal would stop is read in `release.yml` and `release.py`.
