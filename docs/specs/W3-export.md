# W3-export: what goes to the accountant

Plan: `docs/plan/PLAN.md` D3, D6, D8, D10, D15, D24, section 4 (behaviours 1, 7, 8, 11, 12, 14), gates G2, G5, G11, section 11. Builds on `W2-filing` (sections 6 to 11), `W2-workbooks` (sections 2 to 7), `W1-intake` (store, folders, threads) and `W3-screens` (sections 1 to 5, 9, 10). Written 2026-12-24 by reading `main` at bff0d94. No code of it was run; section 14 says what was tried. This file is public: every name, heading, amount and layout in it is invented, and nothing here says what the owner's papers hold or lack.

**Goal.** At the end of a year he clicks once and has two files: the workbook his accountant knows, and one zip with the papers behind it. The first version works from statements and lists alone. Tax forms, receipts, mileage and the Reports screen do not exist yet; what would come from them is left out, and the first sheet says so. Nothing is invented to fill a place.

**Words.** Those of `W3-screens`: "payment", "shop", "statement", "file", "sorted". New here: "paper" for a file in the packet, "your accountant". No text blames him or gives tax advice.

## 1. Settled here, with the reason

| Choice | Why |
|---|---|
| The core makes a *plan* of the whole export in memory, a pure function of the records, the layout and the day. Two writers turn it into files | One place decides what is in it. The screen, the workbook, the packet and the tests read the same plan |
| His layout is taken from one of his own past workbooks, by the reader that is on `main` | G11 without a word of his layout in a public repository (section 2) |
| Every payment stands on exactly one sheet, in one row, with *how often* 1 | Only a row that is one payment leads to one place on a paper (G5) |
| HARVEST adds one sheet in front, "Start here", and its own columns only to the right of his | His tabs, columns and total cells stay where they are |
| Every export is read back, before it counts, by the reader of past workbooks | A file that is wrong never gets its name |
| Files get new names each time. Nothing is ever written over | He may have sent the old one, or have it open in Excel |
| HARVEST writes to a folder. Google's own app does the rest (D15) | No sign-in, no network. The design's "You sign in to Google when the export runs" is wrong and goes |
| An export goes ahead with open items. This replaces the sentence of `W2-filing` section 5 that it "stops while a charge is held for one of the last two reasons" | Such a payment stands on "Not sorted" and in no total, so nothing counts twice. Stopping would keep the whole year from him for one question |

## 2. The workbook in his layout

### 2.1 Which workbook the layout comes from
Of the workbooks in use (`Answers::books_in_use`): the newest of a year **before** the exported one; else none, and the built-in layout is used (2.5). A workbook of the same year is not proposed, because it is often an unfinished copy. He can pick any other one, or "HARVEST's own layout", in the options; the pick is kept for that year. If the stored file cannot be opened at that moment, HARVEST does not change the layout silently: section 9, "layout not there".

### 2.2 What is taken over
`read::book::layout(bytes) -> Result<Layout, BookError>` reads the same cells as `read` and uses the same proofs (`shape.rs`): sums and products decide, never a word. It also reads sheets whose amounts are all zero, since a category without payments last year may have some this year.

| Taken over | How it is known |
|---|---|
| The sheets, their order and names | as they stand. The year of the old workbook in a name or title, as four digits, becomes the exported year |
| What each sheet is: *Lines*, *Columns*, *Overview*, *Unknown* | *Overview* first: at least 3 numbers, from at least 3 different sheets, each equal to the cent to a total that exactly one other sheet has. Then `shape.rs`. The reader may call an overview *Columns*; here this rule wins |
| The title: words of row 1; the row of headings: the row over the first line of the sum | words of at most 60 characters, without a run of 4 or more digits other than a year |
| The place of the total cell, above or below, and the label beside it | the sum that covers the products (*Lines*), or the row of sums (*Columns*). Of several in a *Lines* sheet, the first |
| Which column is the shop, the day, "paid with", the price, how often, the amount | shop, day, price, how often and amount as `shape.rs` finds them. "Paid with": the column of words of which at least a third hold the ending of one of his accounts. The note: the first headed column of words right of the amount |
| Where last year's sum ended | an open end below the last line is kept, so the accountant can add rows |

*Sheets with the same row of headings are judged together*, because a sheet with two payments proves little by itself. What is still not known is not filled, and HARVEST uses a column of its own for it (section 4).

**Never taken over:** any amount, day, shop, name or note of an old line; any number at all; comments, pictures, links, hidden sheets; colours, fonts and widths (the reader does not give them; HARVEST sets plain ones by the kind of column). A test plants a word in each such place and looks for it in the finished file.

### 2.3 What goes where
*A category finds its sheet* by his answers about headings (`h:Heading`), else by an equal name (compared as in `W2-workbooks` section 6), in this order: a *Lines* sheet; a column of a *Columns* sheet; else a **new sheet** in the form of 2.5, behind his last category sheet, in the order of his category list. Of two sheets that mean one category, the first gets the payments.

| Sheet of the old workbook | This year |
|---|---|
| *Lines* with a category | its payments, a row each |
| *Lines* or *Columns* with nothing to put there: a category without payments, a heading that is "no cost of the business", the second sheet of one category, or a list by columns whose categories all have a sheet of their own | the tab, its headings and its total cell, showing 0.00 |
| *Overview* | 2.4 |
| *Unknown* | the tab at its place, its title, and one line: "HARVEST does not know what belongs on this sheet. Nothing was copied from last year." |
| Hidden | left out, and named under "Start here" |

"Start here" names each tab that is empty for another reason than "no payments". A category that is only for his own overview (`not_counted`) gets its sheet like any other, and stands apart from income and costs on "Start here".

*Names of sheets:* at most 31 characters, none of `[ ] : \ / ? *`, no apostrophe at an end, not "History", all different without regard to capitals; else cut, and "(2)" is added. His own sheets keep their name if HARVEST's would be the same.

### 2.4 The overview sheet
Last year's stored values say what its cells mean. A number that equals, to the cent, the total of exactly one other sheet, and is not zero, becomes a link to that sheet's total cell of this year: `='Supplies'!G1`. The sheet's own `SUM` formulas stay, with their results worked out by HARVEST. Words of at most 40 characters stay if they head a column with a number or begin a row with one. **Every other number is left empty.** "Start here" says: "On the sheet Overview, 12 cells are left empty. HARVEST does not know how you worked them out." and names their rows.

So this sheet can be incomplete, and "Start here" always has the full table of categories. A sum over a cell left empty would look finished and be too low: if a `SUM` covers such a cell, the words "without the empty cells" stand in the first free cell to its right.

### 2.5 The built-in layout
For a first year, a new category, or by his choice. One *Lines* sheet for each category that has a payment; incomes first, then costs, in the order of his list. Row 1: the category, and at the right "Total" with the sum. Row 2, headings: Shop or person, Day, Paid with, Amount, How often, Total, Note, then HARVEST's own. Lines from row 3. *How often* is always 1; it is there because the reader proves a sheet by `price x how often`, and because an export has to be readable after "Start over" (section 7.4).

## 3. Formulas and cells

**Crate: `rust_xlsxwriter` `=0.107.0`, no default features.** Looked at in its source and in the crate index on 2026-12-24:

| | Licence | `unsafe` | Brings | Verdict |
|---|---|---|---|---|
| `rust_xlsxwriter` 0.107.0 | MIT or Apache-2.0 | none in its source | only `zip` `^9.0`, which the core has at `=9.10.1` | **chosen.** Formula with a stored result, custom properties, a fixed creation time, quote prefix. Its files are compared with Excel's by its author, which our CI cannot do |
| `umya-spreadsheet` | MIT | not looked at | about 20 crates, encryption and images among them | reads and writes whole workbooks; far more than needed |
| `xlsxwriter` 0.6 | Apache-2.0 | wraps a C library | C code to compile | no gain |
| Our own, with `zip` | ours | none | nothing | about 600 lines, and Excel's "repair" message would be ours to find by hand |

No network code was found in its source. `tools/network_crates.sh` must still pass, `cargo tree` must show one `zip`, and the pull request gives the growth of the installer; over 1 MB: stop and report. Only `export/xlsx.rs` names the crate.

- **Amounts.** Cents to a number of two decimals; the file then holds the shortest text of it, which is exact. Format `$#,##0.00`, negative with a minus.
- **Totals** are plain `SUM` over the column, never `ROUND(SUM(..))`: the reader, and his eye, know `SUM`. The stored result is the core's figure, written from cents as text. A program that adds again in binary drifts far below half a cent: 0.00000002 over 12,000 amounts that sum to 17.9 million.
- **The amount of a line** is `=E3*F3` with its result stored, as `price x how often`.
- **A sheet with fewer than 3 payments** gets empty lines with the product formula up to 3, or the reader could not know it.
- **Total above:** `SUM` from the first line to the last, or to where the old one ended if that is further. **Total below:** in the old row; only if there are more payments than lines does it move down, to the row under the last one.
- **Days** are real dates, format `mm/dd/yyyy`, 1900 calendar.
- **Text is always written as text**, never through a call that guesses. Text beginning with `=`, `+`, `-`, `@`, a tab or a carriage return also gets the quote prefix, so that it stays text when somebody edits the cell. Characters that XML forbids and marks that turn the direction of writing are removed. Over 1,000 characters: cut, with "…". A run of seven or more digits is cut to "…" and the last four, as everywhere (`cut_paper`).
- **No** macro, link to a file or web address, picture, comment, hidden sheet, hidden row, protection or conditional format. So no program has anything to warn about. Headings are frozen; each sheet prints on the width of one page with its headings repeated.
- **The same twice.** The creation time is the time of the click. The same plan and time give the same bytes.

## 4. What stands in a row

One row for each *piece* with the place `Business(category)` (`Ledger`, section 6 of `W2-filing`), by day, then shop, then id. Sums are the core's signs turned for the reader: money paid is positive on a sheet of costs, money received on one of income; a refund is negative on its category's sheet, with "Refund" in the note.

| What | In his column, if the layout has it; else HARVEST's own |
|---|---|
| Shop or person | the first text of the newest line; a check: the payee he typed |
| Day | the day in force |
| Paid with | the name of the account and its ending: "Checking 4417" |
| Amount, how often, total | the piece, 1, the product |
| Note | his reason, for a split, a change or an entry of his |

HARVEST's own columns come after the last headed column of the sheet, always in this order: *Day* and *Paid with* if he has no such column; **Whole payment** and **Share**, only filled for a split: "612.40" and "50% for the business"; **Changed**: "The statement says 913.70. Changed by the owner." with the reason; **Paper**; **Where**; **Tax line**, if switched on (section 8).

- *Paper* is the short number of 5.1, "P12". *Where* is "page 2", or "line 37" in a list. If several files show the payment, the first is named here, and the note has "also P14, page 1".
- *Share* is worked out from the two amounts, two decimals at most. A dollar split with an uneven share says "306.20 of 612.40" instead. The amount in the row is always the core's, never a product with a share.
- *Filed by* is no column. It is no use to the accountant, and it is in the app.

**The trace (G5).** Each number of the plan carries where it is from, and a test follows every one:
```rust
pub enum From { Paper(Vec<(DocumentId, Spot)>), Answer { id: AnswerId, reason: String, paper: Option<(DocumentId, Spot)> }, Pieces(Vec<(TransactionId, Money)>), Cells(Vec<CellAt>) }
```
A line leads to a paper, or to his answer with its reason and the paper beside it. A total leads to its cells. A figure of "Start here" that has no list in the workbook (personal, moved) leads to its pieces, and those to their papers, in the app.

**Not sorted**, a sheet behind his: every piece that is `NotFiled`, `Held` or `Waiting`, by day, with Day, Shop or person, Paid out, Received, Paid with, Why it is open, Paper, Where. Two sums, equal to `open_sum`. "Why" uses the words of `messages.ts` without a question: "Not sorted yet", "Waiting for a statement of Card 8820", "Filed in two ways", "Two files show different amounts".

**Papers**, the last sheet: one line for each paper of the packet and each one left out: number, his file name, what it is, account, first and last day, payments in this workbook, folder in the packet, "Left out of this copy, because". The same list lies in the packet.

**No other list.** Personal payments, moved money and those of another company are only counted on "Start here". Their shops are nobody's business but his.

## 5. The packet

### 5.1 The number of a paper
Each document gets a number when it first goes into an export: 1, 2, 3, over all years, in the order of the first export (by first day, then time added, then id). It is stored (`h:paperNumber`) before any file is written and never changes, is never used again, and stays if the paper is taken out. An export that is stopped leaves its numbers behind; gaps mean nothing. So "P12" is the same paper in every export of every year.

### 5.2 Which papers belong to a year
1. Read and in force: its days touch the year, or a payment of this workbook or of "Not sorted" stands on it.
2. **Not dated**: every stored file that HARVEST could not read or does not read yet. It may be a receipt of this year. Included, except one whose name has exactly one number 20xx and that is another year; that one is listed under "Left out" and can be ticked in. His tick is an answer (`h:PaperYear`: this year, another, or none) and holds from then on.
3. Never: past workbooks, exports of HARVEST, papers he took out or replaced. They are listed under "Left out" with the reason.

### 5.3 Folders and names
```
2025 papers/
  Index of papers.xlsx                 the sheet "Papers", by the same writer
  Statements/Checking 4417/P3 march.pdf
  Statements/Personal only/Card 8820/P9 card.pdf
  Not read by HARVEST/P12 scan0007.jpg
```
"Personal only" holds the papers of accounts he said are only personal and on which no payment of this workbook or of "Not sorted" stands. Later folders, when their readers exist: `Receipts`, `Tax forms`, `Other people's tax numbers`. An empty folder is not made.

- *Name:* `P<number> <his name>`. The number in front makes two files of one name different, and names such as `CON` harmless.
- `< > : " / \ | ? *`, control characters and marks that turn the direction of writing become `_`; dots and spaces at the end go. The part before the ending is cut to 80 characters, never inside a character; a folder's name to 40; the whole path is at most 160, so that Windows can unpack it in a folder of his.
- No ending: the one of the stored type. An ending Windows would run (`.exe .js .vbs .bat .cmd .ps1 .hta .scr .lnk .msi`): `.txt` is added.
- The bytes are his, unchanged. A test compares the hash of each file.

### 5.4 Papers that may hold another person's tax number (behaviour 14)
HARVEST has no reader for forms yet, **so it cannot know which file is a W-9.** Until it can, the careful side holds for the Drive copy. Left out of it unless he ticks them:
- every paper HARVEST did not read ("Not read by HARVEST");
- every paper he has marked "holds another person's tax number" (`h:Sensitive`, an answer, set in the list of papers);
- the folder "Personal only" (section 13, question 2).

One tick adds each of these groups; the list opens for single ones. **No tick is remembered.** The index and the sheet "Papers" name each paper left out of the copy, so the accountant can ask for it. The packet on his PC has all of them.

### 5.5 Writing it
- `packet::write(&Plan, &dyn Papers, out: File, step) -> Result<Packet, ExportError>`, on a thread of its own. Papers are opened one at a time (`Docs::get`, at most 100 MB), written in pieces of 1 MB, and dropped before the next. PDF, pictures and Office files are stored as they are, text is packed small. Peak memory: the largest paper and 60 MB.
- A paper that is missing or damaged (`DocError`) does not stop the export. It is left out, the index says "The stored copy could not be opened", and the end of the export says so in the first line. If the backup has it, `Backup::fetch` is asked first.
- **Stop** is looked at before each piece. Progress is "12 of 57 papers", by papers, and never goes back.
- After writing, the zip is opened again and every entry read to its end (length and checksum).

## 6. Where it goes

### 6.1 The folder on this PC
`Documents\HARVEST Exports\2025`; he can change the first part (`Settings.exports`). **If Documents lies in OneDrive** (the resolved path is under a folder named by `OneDrive`, `OneDriveConsumer` or `OneDriveCommercial`), the default is `HARVEST Exports` in his user folder instead: the packet there is complete, papers with tax numbers included, and would otherwise be on the internet without a click of his. If he picks a folder in OneDrive himself, or one in a folder that Google's app copies (the drive or folder that holds his watched or export Drive folder), he reads: "This folder is copied to the internet by OneDrive. The complete packet may hold other people's tax numbers. Use it anyway?"

**Names**, the same number for both files of one export:
```
Rental 2025 workbook, Feb 20 2026.xlsx            Rental 2025 papers, Feb 20 2026.zip
Rental 2025 workbook, Feb 20 2026 (2).xlsx        Rental 2025 papers, Feb 20 2026 (2).zip
```
"Rental" is the name of the business if the records have one, cleaned as in 5.3 and cut to 40.

**Order of the steps**, so that no crash leaves a half file with a good name or an export nobody noted:
1. Store the paper numbers. 2. Write both files as `<16 hex>.harvest-part` in the year's folder, flushed. 3. Read both back (section 11). 4. Store `h:Export` with both hashes and names. 5. Give both files their names, never over another file. 6. The Drive copy.
- Stopped or failed before 4: the parts are removed, nothing is stored. Failed at 5: the export is undone and he is told.
- At a start, `.harvest-part` files of exactly this form in the export folder: those whose hash is in a stored export get their name; all others are removed. Only one HARVEST runs at a time, so none is still being written. The same in the Drive folder.
- *Full disk:* asked before (`GetDiskFreeSpaceExW`: the sum of all papers and 50 MB, twice if the Drive folder is on the same disk), and an error while writing says the same.
- *The folder is gone or read-only:* nothing is made elsewhere. *The old workbook is open in Excel:* it does not matter, since the new one has another name.

### 6.2 The copy in his Drive folder
A tick in the options, off each time, so that he starts each copy himself (D6). The first time he picks the folder (`Settings.exports_drive`). The workbook is copied as it is. The packet is copied as it is if nothing is left out; else a second zip without the papers of 5.4 is written, with its own index, and "to share" in its name. Both are written as `.harvest-part`, read back and renamed. He reads: "Copied to your Google Drive folder. Google's own app uploads it when this PC is online. HARVEST cannot see when that is done."

If the copy fails, the export on the PC stands. The end of the export says so, with **Try the copy again**.

### 6.3 It never comes back in as papers
Three walls, each tested alone:
1. **Folders.** `Which` gains `Exports` and `ExportsDrive`. `settings::place` already refuses a folder inside or around another one, links resolved; both new folders join its list in both directions, so a later change of the inbox, watched or backup folder is refused too: "This folder is inside the one HARVEST watches for new files. The export would come back in as new papers. Please choose another."
2. **Names.** The sweep passes over `*.harvest-part`.
3. **The mark.** Each workbook has the line "HARVEST export 2025-3, 9f3a21c7" at the end of "Start here" (year, number, and the first 8 hex digits of `SHA-256("harvest-export-1" || store id || year || number)`), and the same as a custom property. A zip has a first entry `harvest-export.txt` with that line. The line in the sheet is still there after Excel or Google has saved the file again.

| He drops | Found by | He reads |
|---|---|---|
| an export workbook, also one changed and saved again | the mark, and its `h:Export` in these records, in force or taken back | "This is a workbook HARVEST made for 2025. It is kept. Nothing in it is counted, and HARVEST knows all of it already." Stored as `own-export` |
| the same after "Start over", or from other records | the mark, but no such `h:Export` | it is a past workbook like any other (`W2-workbooks`), and helps him sort again |
| a packet (zip) | the first entry | "This is a packet HARVEST made. Its papers are here already. Nothing was taken in." Not stored |
| papers unpacked from a packet | their hash | "already here", as today |

`own-export` is left out of `waiting_documents`, as `past-workbook` is, and is offered neither under "Your past workbooks" nor as a layout.

## 7. What is unfinished, and exporting again

### 7.1 Said before the click and on the first sheet
One function makes the list for both: `export::open_items(&Books, year) -> Vec<OpenItem>`, each with its count, amounts and **what it touches**. The screen gives each a link.

| Item, from | He and his accountant read | Touches |
|---|---|---|
| `NotFiled`, `Held` | "139 payments are not sorted: $8,210.00 paid out, $310.00 received. They are on the sheet Not sorted and in no total." | "Any cost or income may be higher." Which category is not said: that would be a guess |
| `Waiting` | "3 payments, $120.00, wait for a statement of Card 8820." | as above |
| `Missing::Days` | "Card 8820: no statement for Aug 1 to Aug 31, 2025." | "What was paid with Card 8820 in these days is missing from every total." |
| `Missing::Break` | "Checking 4417: the balance does not carry over between Mar 31 and Apr 1. A statement may be missing." | the same |
| `Whose` | "HARVEST was not told what Card 5521 is used for." | "Its payments are not sorted by a rule for the account." |
| a stored file with code `does_not_add_up`, `table_sum` or `not_proven` | "march.pdf does not add up to its own printed totals. None of it is counted." | "What is on it is missing from every total. HARVEST cannot say for which year." |
| other files that wait or could not be read | "23 files were not read by HARVEST. They are in the packet, and no figure comes from them." | "Receipts paid in cash are not in this workbook." |
| **an account only personal, with a business payment on it** (`Ledger::quiet_gaps`, new) | "Card 8820 is marked only personal, but 3 payments on it are filed for the business, $212.40. HARVEST does not ask for its missing statements: Mar 1 to Mar 31." | "More payments for the business may be on them." |
| `NotOver` | "2025 is not over yet." | "All figures are up to today." |
| own return not answered | "HARVEST was not told whether the rental files its own tax return." | "Money between the owner and the business is listed apart: $900.00." |
| always, until each part exists | "Not in this workbook yet: figures from tax forms, receipts and mileage." | |

With nothing open but the last line it says: "Nothing is open. All statements HARVEST knows of are here, and every payment is sorted."

### 7.2 "Start here"
Top to bottom, in one column of plain sentences with two small tables: what this is, for which year, made on which day, from which layout; **Income** and **Costs** with a line for each category (number of payments, total as a link to its sheet, suggested tax line if on) and a `SUM` of each block; "Kept apart: not in income or costs"; **What is open**, as above; **Not in these totals**: Personal, Moved between accounts, Not counted again, Not final yet, Another company's, Between you and the business (number and sum); **What changed since the last export** (7.3); tabs left empty and why; how to find a paper: "P12, page 2 means: the file whose name begins with P12 in the packet, page 2."; the mark.

**Checked before anything is written:** the sum of the rows of each category equals `Year.places`; the blocks equal `Totals.income` and `Totals.expenses`; "Not sorted" equals `Totals.open`; every piece of the year is in exactly one of the sheets, "Not sorted", and the figures "Not in these totals" (a twin counts as named). If not: `export_fault`, nothing is written, and the text offers "Report a problem" once that exists.

### 7.3 Again
A year may be exported any number of times. Each export is stored:

| Term, in `g/shared` | Properties | Says |
|---|---|---|
| `h:paperNumber`, on a document | a whole number, once, never changed | 5.1 |
| `h:Export`, an answer about nothing | `h:year`, `h:number` (1, 2, 3 of that year), `h:workbookHash`, `h:packetHash`, `h:fileName` (2), `h:layout` (document, 0 or 1), `h:form` (0 or 1), `h:toDrive`, `h:figure` (nodes with `h:category` or `h:place`, `h:count`, `h:amount`) | what he may have sent |
| `h:PaperYear`, `h:Sensitive`, about a document | `h:year` (0 or 1); nothing | 5.2, 5.4 |
| `h:TaxLine`, about a category | `h:form`, `h:year`, `h:line` | section 8 |

All additive, in the form and with the shapes of `W2-filing` section 3, **model version 1**. If a release has gone out before Task 3 merges: stop and report.

*What changed* compares the figures of the last export with today's, on the screen before the click, and on "Start here": "Since the export of Feb 20, 2026: Supplies was $1,210.00 (14 payments), is $1,250.00 (15). Not sorted: 12 payments fewer." Nothing changed: "No figure has changed since the export of Feb 20, 2026." Which single payments changed is left for later: the state of then can be made again from the journal, at the cost of a second graph in memory.

**What "exported" means.** A year is exported while an `h:Export` of it is in force.
- `Ledger::begun(year)` becomes "begun or exported" (its comment already asks for it), so D24 asks before another year's answer changes it. Sorting in the exported year itself asks nothing; the Export screen and Overview say "Changed since your export of Feb 20".
- `Books::past_due(&exported)` gets the exported years from `Ledger::exported()`: no workbook ever moves a payment there.
- A new paper that changes an exported year is told afterwards, as today, with "You have exported 2025 before this."
- **"It was only a try"** beside an export takes the answer back (`undo`). The year is then not exported. The files stay; HARVEST deletes nothing in his folders.

**A year cannot be closed** in v0.1. D24 asks before every change from another year, and each export says what is new. A lock would mean one more state and one more refusal on every screen, for something he can see anyway. The door of `W2-filing` section 6 stays open.

## 8. The suggested tax-form line (D10)
Off by default: "No column. I will ask my accountant." He can choose Schedule E or Schedule C, once, here or in Settings; the choice is kept.

- **The lists** are files in the repository, `crates/core/src/export/lines/<form>-<year>.txt`: number, words, income or cost, and in the first line the title and year of the form they were copied from. The builder copies them from the form published by the IRS; **the maintainer compares each with the form before it is merged.** A list holds for its year only. No list for the exported year: the choice is off, with "HARVEST does not have the 2026 form yet. Your accountant will know the line." An older list is never used in its place.
- **The line of a category.** HARVEST proposes one only if the words fit by the first two steps of `W2-workbooks` section 6 (equal, or one begins with the first word, of 4 or more letters, of the other) and exactly one line does. All others stand as "Choose, or leave it to your accountant". The table on the screen has a list for each category, and one **Save** stores them. Only stored lines go into the workbook. A new year asks again, with last year's choice proposed if number and words are unchanged.
- **In the workbook:** a column on "Start here", and the same line in *Tax line* of each row, headed "Schedule E line (suggested, for your accountant to confirm)".
- **The rental's own return** (`own_tax_return`). *Not answered:* the choice is there, and the line under it says "If the rental files its own tax return, your accountant uses another form." *Yes:* the choice is off: "You said the rental files its own tax return. HARVEST has no list for that form." *No:* as described. HARVEST never says which form is right.

## 9. The screen
The approved layout: heading with the last export and the button at the right; left "1. Workbook" (table: Sheet, What it holds, Rows, Total, Tax line) and "2. Papers" (counts by folder); right, 420 wide, "Still open" and "Options". It is read once from `export_look`, and again when the records change. The page works out no figure.

| State | He reads | Buttons |
|---|---|---|
| Reading | "HARVEST is putting the list together." after one second | |
| No papers of the year | "There is nothing of 2025 yet. Add your statements first." | Add documents |
| Papers, but nothing sorted | "No payment of 2025 is sorted yet. The workbook would have no figures." The table stands below | Start sorting / Export anyway |
| Files are being read | "HARVEST is still reading 12 files. Export when it is done, or their payments will be missing." | Export anyway |
| Open items | Heading "Still open", below it "You can export now. Your accountant will see this list on the first sheet." and the lines of 7.1, each with its link | **Export 2025 for accountant** |
| Nothing open | "Nothing is open for 2025." | the same |
| Layout | "Same layout as your 2024 workbook." / "HARVEST's own layout: you have not added a workbook of an earlier year." | Change |
| Layout not there | "Your 2024 workbook cannot be opened right now, so its layout cannot be used." | Try again / Use HARVEST's own layout |
| Exporting | In place of the button: a bar and "Writing the workbook", "Papers: 12 of 57", "Checking both files", "Copying to your Google Drive folder". "You can go on working. What you change now is not in this export." | Stop |
| Stopping, stopped | "Stopping." / "Stopped. No file was made." | |
| Done | Dialog "Your export is ready": the two names with what is in them; the folder; the Drive copy or "Nothing has left this PC."; "7 things are still open. They are listed on the sheet Start here." | **Open folder** / Done |
| Done, a paper missing | the first line of that dialog: "2 papers could not be put in: march.pdf, scan0007.jpg. HARVEST's copies cannot be opened." | Open Documents |
| Done before | "Last export: Feb 20, 2026, 2:14 PM." and the sentence of 7.3; "Earlier exports" opens the list, each with **Open folder** and **It was only a try** | |
| Files gone | in that list: "The files are not in that folder any more." | |

| Failed (`Code`) | He reads |
|---|---|
| `export_full` | "There is not enough room on this disk. The export needs about 640 MB. No file was made." |
| `export_place` | "HARVEST cannot write to {folder}. Is the drive connected? No file was made." **Choose another folder** |
| `export_check` | "HARVEST read the new workbook back, and it was not right. It was thrown away. Nothing of yours has changed." **Try again** |
| `export_fault` | "The figures of 2025 do not fit together, so HARVEST made no export. Nothing of yours has changed." |
| `export_moved` | "Something changed while you were looking at this. Please look at the list again, then export." |
| `export_drive` | "The export on this PC is complete. The copy to your Google Drive folder did not work." **Try the copy again** |
| `updating` | as is. An update waits until an export has ended or been stopped, and says so |

*Options*, in this order: Layout; Tax-form line (section 8); "Saved on this PC" with **Change** and "The packet here is always complete."; "Copy to your Google Drive folder" (tick), below it, only when ticked, "Left out of the copy" with the groups of 5.4, each a tick with its number: "Include the 23 files HARVEST has not read. One of them may show another person's tax number."; "Papers" opens the list of 5.2 with the ticks "belongs to 2025" and "holds another person's tax number".

*Keyboard and reading aloud:* as `W3-screens` section 10. The table of sheets is one stop for Tab. The export button is reached before the options. The bar is `role="progressbar"`; steps are said once each through one `role="status"`, papers at every tenth. Failures are `role="alert"`. The dialog keeps focus, Escape is Done, and focus returns to the button. If he is on another screen when it ends, the note at the bottom says "Your 2025 export is ready." with **Show**.

*Sizes:* at 1100 by 700 both columns fit, the table scrolls in itself, and the button is never below the edge. Up to 1150 wide the right column is 340. At 1024, and with text at 200%, one column: button, still open, options, workbook, papers.

## 10. Interfaces
```rust
// crates/core/src/export/   no clock, no network; files only through what the caller gives
pub struct Plan { pub year: i32, pub sheets: Vec<PlanSheet>, pub papers: Vec<PlanPaper>, pub open: Vec<OpenItem>, pub figures: Vec<Figure>, pub mark: String }
pub struct PlanSheet { pub name: String, pub what: What, pub rows: u32, pub total: Option<Money>, pub cells: Vec<PlanCell> }
pub enum Cell { Text(String), Money(Money), Count(u32), Day(Date), Product { price: At, times: At, is: Money }, Sum { areas: Vec<Area>, is: Money }, Link { sheet: usize, at: At, is: Money } }
pub fn plan(rows: &ExportRows, layout: &Layout, asked: &Asked, now: Time) -> Result<Plan, ExportError>;     // pure; Debug of all these prints counts only
pub fn workbook(p: &Plan) -> Result<Vec<u8>, ExportError>;      pub fn index(p: &Plan) -> Result<Vec<u8>, ExportError>;     // xlsx.rs
pub fn prove(p: &Plan, bytes: &[u8]) -> Result<(), ExportError>;                                              // reads it back
pub mod packet { pub trait Papers { fn get(&self, d: &DocumentId) -> Result<Vec<u8>, DocError>; }  pub fn write(..); pub fn made_by_harvest(zip: &[u8]) -> bool; }
// read/book/layout.rs
pub fn layout(bytes: &[u8]) -> Result<Layout, BookError>;       pub fn mark(grids: &[Grid]) -> Option<Mark>;
// file/ledger.rs, model/
impl Ledger { pub fn exported(&self) -> &BTreeSet<i32>; pub fn quiet_gaps(&self, y: i32) -> Vec<(AccountId, (u32, Money), Vec<Missing>)>; }     // Input gains `exported`
impl Books { pub fn export_rows(&self, y: i32) -> Result<ExportRows, QueryError>; }      // pieces, texts, reasons, on_paper: one pass over each predicate, not a query for each payment
// Decision gains Export(..), PaperYear(DocumentId, Option<i32>), Sensitive(DocumentId), TaxLine(CategoryId, Form, i32, String); files.rs: numbers_change(m, &[DocumentId], cx)
```
```ts
export_look({ year }): Read<ExportView>            // sheets, papers by folder, open, last, changed, options, bytes, seen
export_papers({ year }): Read<{ papers: PaperLine[] }>
export_start({ year, seen, drive, include: ('not_read' | 'marked' | 'personal' | string)[], open_ok: boolean }): { code?: string }
export_status(): { step: string; done: number; of: number; result?: ExportDone | { code: string } }     // asked once a second, as intake_status
export_stop(); export_copy({ number, year, include }); export_folder({ year, number })                    // opens the folder with explorer.exe; the page never gets a path to open
paper_says({ document, year?, sensitive?, on }): Filed;  tax_lines({ form, year, lines, on }): Filed;  choose_layout({ year, document | null })
```
`seen` is a token of the plan's figures and open items: if they have moved, `export_moved`, and nothing is written. `export_start`, `export_copy`, `paper_says` and `tax_lines` go into `CHANGING` of `updates_app.rs`; `export_look`, `export_papers`, `export_status`, `export_stop` and `export_folder` into `HARMLESS`. The plan is made in one job on the records' thread; everything after it runs on the export thread. `Intake::rest` also asks that thread to end what it has in hand.

## 11. Reading it back
`export::prove` opens the finished bytes with `read::book::open` and compares cell by cell with the plan, to the cent: each row's shop, day, price, how often and amount; each total, its formula, its stored result, and the cells it names added up again; each link and the total it points to; "Not sorted" and "Start here"; no text of the plan came back as a formula; the mark is there. The index is read the same way. Any difference: `export_check`.

**It compares cells, not shapes.** `read::book::read` takes a sheet for a summary when half of its amounts equal a total found elsewhere. A category with one payment, whose total is also the whole block on "Start here", looks just like that, and an honest export would be refused. That `read` finds the rows of category sheets again is a test over invented years (Task 5), with this one exception named in it.

This proves the file against our own reader, not against Excel. Section 12, Task 10 has the hand check.

## 12. Tasks
Each is one builder, one sitting, one branch from `main`, with an independent review. Tests come first and are seen to fail on their assertion. New files have 95% of lines covered on both systems. `core/` is `crates/core/src/`, `tauri/` is `app/src-tauri/src/`, `page/` is `app/src/`. All test data comes from `harvest_synth`; no layout in it may be modelled on a real one, and the maintainer looks at them by eye.

| # | Task | Files | Needs |
|---|---|---|---|
| 1 | The writer | new `core/export/{mod,xlsx}.rs` with the types of section 10, `core/lib.rs`, `crates/core/Cargo.toml`, `THIRD-PARTY.md`, `tests/export_xlsx.rs` | nothing |
| 2 | The layout | new `core/read/book/layout.rs`, `core/read/book/{mod,shape}.rs` (shared parts become `pub(super)`; no result of `read` changes), new `core/export/builtin.rs`, `crates/synth/src/workbook.rs` (overview with links and typed copies, an unknown sheet, planted words), `tests/export_layout.rs` | 1 (types) |
| 3 | The records | `core/model/{said,vocab,build,answer,files}.rs`, `ontology/*.ttl`, `core/file/ledger.rs` (`exported`, `begun`, `quiet_gaps`), `docs/specs/W2-filing.md` (the sentence of section 1), tests | `W2-workbooks` Task 6 merged (`ledger.rs`, `past_due`) |
| 4 | The rows | `core/model/query.rs` or a new `core/model/rows.rs`, `core/file/ledger.rs` (`export_rows` only), new `core/export/open.rs` (7.1), tests | 3 |
| 5 | The plan | new `core/export/{plan,start,prove}.rs`, new `crates/cli/src/export.rs` and one line in its `main.rs`, `tests/export.rs` | 1, 2, 4 |
| 6 | The packet | new `core/export/packet.rs`, `tests/export_packet.rs` | 1 |
| 7 | The app: folders and running | new `tauri/exporting/{mod,run,files}.rs`, new `tauri/export_commands.rs`, `tauri/intake/{settings,engine}.rs` (`Which`, the overlap, `rest`), `tauri/{main,updates_app}.rs`, new `page/exportIpc.ts`, new `page/contract/export.json` | 5, 6 |
| 8 | It does not come back | `core/kind.rs`, `core/sweep.rs`, `core/read/book/layout.rs` (`mark`), `core/model/books.rs` (`waiting_documents`), `tauri/intake/{read,take,listing}.rs`, `page/messages.ts` | 7, and `W2-workbooks` Task 8 merged |
| 9a | The page | new `page/screens/export/{Export,Running,Done}.tsx`, `words.ts`, `export.css`, `page/App.tsx` and `page/screens/Overview.tsx` (step 4: one line each) | 7 (contract) |
| 9b | Options, papers, tax lines | new `page/screens/export/{Options,Papers,Lines}.tsx`, new `core/export/lines.rs` and `lines/*.txt`, `tauri/export_commands.rs` | 9a |
| 10 | Speed, sizes, smoke test | `core/tests/export_speed.rs`, `app/smoke/walk.mjs`, `docs/measurements/export.md` | all |

**Side by side:** 1 with 3; 2 with 6 and with 4; 8 with 9a. **Never side by side:** 3 and 4 (`ledger.rs`); 3 with `W2-workbooks` Tasks 5 and 6; 7 with `W2-workbooks` Tasks 8 and 9 (`main.rs`, `updates_app.rs`, `intake/`); 8 with `W2-workbooks` Tasks 8 and 9. `W2-workbooks` Task 7 meets only the command line's `main.rs`, where each adds a line. `detail.rs` is not touched: what the trace needs is `OnPaper`, which the core has.

### What each has to prove
**1.** `text_is_never_a_formula`: `=1+1`, `+5`, `-7`, `@SUM(1)`, tab, 40,000 characters, an XML-forbidden character, `_x000D_`, a mark that turns writing: read back as text, as section 3 says. `money_is_exact`: 20,000 seeded amounts and their sum read back to the cent, none *rough*. `the_result_is_stored` for sum, product and link. `same_plan_same_bytes`. `days_are_days`, 1990-01-01 and 2999-12-31. `nothing_to_warn_about`: the parts of the file are listed by name, and no other may be there. *Done when* the pull request has the growth of the installer and the crate list.

**2.** `each_part_of_a_layout_is_found`, for every shape, trait and total place of the generator: order, names, headings, columns, total cell equal the truth of the plan. `a_sheet_without_amounts_keeps_its_form`. `sheets_with_one_row_of_headings_help_each_other`. `the_overview_is_known_by_its_totals`: linked and typed; two totals that are equal leave the cell empty; 2 such numbers make no overview. `words_decide_nothing`, a property. `nothing_of_last_year_comes_along`: a word planted in every cell that is not taken over. `read_is_unchanged`: every test of `book.rs`, untouched.

**3.** The shapes and undo of each new answer, as K14 of `W2-workbooks`. `a_number_is_given_once`: taken out, put back, two exports, one stopped: the same number. `an_exported_year_is_asked_first`, also if he never filed a payment in it; after "only a try" it is not. `no_workbook_moves_an_exported_year`. `a_personal_card_with_a_cost_on_it_is_named`: 3 payments and a missing March; without a business payment nothing is said.

**4.** `every_piece_is_in_it_once`, over the households of `todo_tests.rs`. `the_same_as_asking_one_by_one`: each row equals `on_paper`, `trace` and `history`. `each_open_item_has_its_words`, one case for each line of 7.1; a new kind of `Open` without a line does not compile.

**5.** `the_export_equals_the_ledger`, a property over 300 households with splits, refunds, fees, twins, moved money, each layout and none: 7.2's checks, and `prove`. `the_reader_finds_the_payments_again`: `read` gives the rows and totals of each category sheet, but for the exception of section 11. `one_payment_alone_is_no_fault`: a year with a single payment exports. `every_number_has_a_source` (G5): each `From` is followed to a region whose text reads back as the value, to an answer with a reason, or to such a sum. `each_category_finds_its_place`, one case for each line of 2.3. `total_cells_stay` (G11): the same cell above; the same below, and moved only with more lines. `a_split_shows_whole_share_and_result`. `prove_sees_a_wrong_cell`: one changed cent, a missing row, a formula for a text: each refused. The command `harvest-cli export --year Y --out DIR` holds to the folder rules of `past-check`, prints counts only, and gives the same bytes twice for a given `--now`.

**6.** `the_bytes_are_his`: hashes of 200 papers. `names_are_safe`, one case for each rule of 5.3, among them two files of one name, `CON.pdf`, a name of 300 characters with letters of 4 bytes, `invoice.pdf.exe`. `a_lost_paper_is_named_not_fatal`. `stop_leaves_nothing`. `a_full_disk` after each piece, by a writer that fails. `one_paper_at_a_time`: a `Papers` that counts what is alive. The copy lacks exactly what it says it lacks.

**7.** `a_crash_at_each_step`: killed after each step of 6.1, the next start leaves no part, no half file with a good name, and no stored export without its files. `an_old_export_keeps_its_bytes`. `two_on_one_day`. `folders_refuse_each_other`, in every pair and through a link. `documents_in_onedrive` moves the default. `a_click_waits_for_no_paper`: a filing during the packet is stored at once and is not in the export. `an_update_waits`. The contract holds every state of section 9.

**8.** The four lines of 6.3, each wall alone; the workbook also after LibreOffice has saved it again (a file made once by hand from invented data, in `fixtures/synthetic/`).

**9a, 9b.** Every row of the two tables of section 9 from `export.json`: its words, its buttons and what they send. The bar never goes back; steps are said once; focus as described; the tick for Drive is off after a restart; no figure is added up by the page; at 1100 and 1024 by 700 the button is in view. *Lines:* a year without a list turns the choice off; two fitting lines propose none; nothing unsaved is sent; the three answers about the own return.

### Speed
Hosted Windows runner, release build, 95th percentile, 12,000 payments (all in one year), 600 papers of 600 MB together. Over a budget: stop and report.

| What | Budget |
|---|---|
| `export_look`; the plan on the records' thread | 1.5 s; 1 s, the longest a click waits |
| Workbook written; read back | 3 s; 3 s |
| Packet written and checked | 60 s |
| **Stop** until it says "Stopped" | 1 s |
| Memory above what the open app has | 250 MB while the workbook is written; largest paper and 60 MB for the packet |

12,000 rows with 14 cells are within the reader's limit of 300,000 cells with content. If a year goes over it, `prove` reads sheet by sheet; the limit itself is not raised.

### Smoke test, on the installed Windows app (after E10)
- **E11** The invented family with its old workbook: export 2025 with open items. Both files are in the folder, and the dialog names the open ones.
- **E12** `harvest-cli book-totals FILE` (a few lines in Task 5, using `read::book::open`; it refuses a file without the mark) opens the exported workbook on the runner and reads each total cell. Each category's total equals, to the cent, the figure that Overview shows for it.
- **E13** Export again: two more files, the first two unchanged, "No figure has changed". File one payment, export: the changed category is named with both figures.
- **E14** Drop the workbook, the zip and one unpacked paper into the inbox: no figure moves, and each has its words of 6.3.
- **E15** Stop in the middle of the packet: the folder is as before.
- **By hand**, once for each release: open the workbook in Excel, LibreOffice and Google Sheets. No warning, no repair, the same totals after a forced recalculation, text beginning with `=` still text. Unpack the zip with Windows Explorer. With Google's own app: one copy arrives in Drive (G11), and nothing is taken in.
- **On the maintainer's Mac**, `#[ignore]`: the layout taken from the real workbook (G11) and G2b against the targets in the private acceptance file. Counts only.

```
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p harvest-core -p harvest-cli -p harvest-app
cargo test --locked --release -p harvest-core --test export_speed -- --ignored --nocapture
npm --prefix app run check && npm --prefix app run build && npm --prefix app run test
bash tools/network_crates.sh && python3 tools/privacy_guard.py --all --require-denylist
```

## 13. Decisions
Nothing here stops Tasks 1, 2, 3 and 6.

| # | Who | Question | Recommendation |
|---|---|---|---|
| 1 | Elliott, before Task 5 | His old workbook may list some payments on a sheet with a column for each category, beside sheets for each category. HARVEST puts every payment on its category's sheet, and that other list stays empty. The same totals, another place | Yes. Which account such a list was for is not known yet (`W2-workbooks` section 12). Take it up if the accountant misses it |
| 2 | Owner | Should statements of cards that are only personal go to the accountant? | In the packet on his PC yes, in their own folder; in the Drive copy only if he ticks them |
| 3 | Elliott, before Task 5 | "Start here" becomes the first tab, before his own | Yes. What is open must be seen first. G11 then reads: "his tabs, in his order, after Start here" |
| 4 | Owner, on the screen | The tax-form line: none, E or C | None, until his accountant has said so |
| 5 | Elliott, before Task 9b is merged | Compare the lists of lines with the published forms | One sitting for each form and year. Without it 9b ships without the lists, and the choice says so |

## 14. Room left, what was tried, risks
**Room left.**
- *Tax forms:* a sheet of confirmed boxes, the folder "Tax forms", "Other people's tax numbers" known by the reader and not by his mark; `W-2 boxes not confirmed` as one more `OpenItem`.
- *Receipts:* the folder, a second paper beside the statement in *Paper*, and entries without a payment, marked so (behaviour 11). `From` and `PlanPaper` already allow both.
- *Reports:* mileage, totals for each contractor and donations are sheets that a later plan adds behind his. An overview cell that rests on them is empty until then.
- *Later:* which payments changed since the last export; closing a year; colours and widths of his workbook.

**Tried 2026-12-24.** A draft made by the Python sister of the chosen crate, with 12,000 invented payments, a link to a total on a sheet with `&` in its name, and texts beginning with `=`, `+`, `-` and `@`: LibreOffice opened it, showed the stored total and kept every such text as text. The drift of section 3 was measured there. The crate's source was searched for `unsafe` and network calls, with none found. That sums and products place the title, headings, total cell and columns of a past workbook, and that an overview can be known by the totals it repeats, was checked with a short script on the maintainer's Mac. **Not tried:** the crate itself, Excel, Google Sheets, any speed.

**Risks**
- *The overview is his own thinking.* HARVEST fills only what it can prove, so cells he used to fill stay empty. "Start here" has every total; what is empty is named.
- *A W-9 among files HARVEST did not read.* Nothing can tell him which one it is. So none of them goes to Drive by itself, and the text says why.
- *He exports, sorts on, and sends the old file.* The names carry the day, and the screen says what has changed since.
- *Google Sheets opens a workbook in its own way.* The mark is also a line on a sheet for that reason; the hand check covers the rest.
- *A year of his with a layout the reader does not know* gets the built-in layout, which says so on the screen and on "Start here".
- *The tax-line lists grow old.* Without the list of its year the choice is off, never wrong.
