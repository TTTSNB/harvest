# W3-export: what goes to the accountant

Plan: `docs/plan/PLAN.md` D3, D6, D8, D10, D15, D24, section 4 (behaviours 1, 7, 8, 11, 12, 14), gates G2, G5, G11, section 11. Builds on `W2-filing` (sections 5 to 11), `W2-workbooks` (sections 2 to 7), `W1-intake` (store, folders, threads) and `W3-screens` (sections 1 to 5, 9, 10). Written 2026-12-24 by reading `main` at bff0d94, reworked the same day after an independent review. None of its code was run; section 14 says what was tried. This file is public: every name, heading, amount and layout in it is invented, and nothing here says what the owner's papers hold or lack.

**Goal.** At the end of a year he clicks once and has two files: a workbook for his accountant, and one zip with the papers behind it. It works from statements and lists alone. Tax forms, receipts, mileage and the Reports screen do not exist yet; what would come from them is left out, and the first sheet says so. Nothing is invented to fill a place.

**Two stages.** Stage A comes before the first release; stage B comes with the first update (decided 2026-12-25; before, both were to come before the release). What a stage does not do is not on the screen, or says so.

| Stage A: he can try it | Stage B |
|---|---|
| HARVEST's own layout; "Start here", "Not sorted", "Papers"; the complete packet; the folder on the PC; reading back; exporting again; it never comes back in | the layout of his past workbook (2.2 to 2.5, G11); answers about papers (5.4); the packet to send and the Drive copy (6.2); the tax-form line (section 8) |

A heading or line marked **(B)** belongs to stage B. All else is stage A.

**Words.** Those of `W3-screens`: "payment", "shop", "statement", "file", "sorted". New here: "paper" for a file in the packet, "your accountant". No text blames him or gives tax advice.

## 1. Settled here, with the reason

| Choice | Why |
|---|---|
| The core makes a *plan* of the whole export in memory, a pure function of the records, the layout and the day. Two writers turn it into files | One place decides what is in it. The screen, the workbook, the packet and the tests read the same plan |
| Every *piece* of a payment (`W2-filing` section 6) stands once, in one row, on the sheet of its category, with *how often* 1 | Only such a row leads to one place on a paper (G5). A payment that is not split is one piece |
| "Start here" is a sheet in front of all others; HARVEST's own columns stand only to the right of his | What is open is seen first. His tabs, columns and total cells stay where they are |
| Every export is read back before it counts, by the door of the reader of past workbooks | A file that is wrong never gets its name |
| Files get new names each time. Nothing is ever written over | He may have sent the old one, or have it open in Excel |
| HARVEST writes to a folder. Google's own app does the rest (D15) | No sign-in, no network. The design's "You sign in to Google when the export runs" goes |
| An export goes ahead with open items. The last sentence under "When a pair meets his earlier filing" in `W2-filing` section 5 ("The accountant's export stops while ...") is replaced by this | Such a payment stands on "Not sorted" and in no total, so nothing counts twice. Stopping would keep the whole year from him for one question |
| A total that HARVEST knows to be short is never written. The cell says why instead | An accountant believes a total |

## 2. The layout

### 2.1 HARVEST's own
One sheet for each category that has a payment; incomes first, then costs, then those only for his own overview, each in the order of his list. Row 1: the category, and at the right "Total" with the sum. Row 2, headings: Shop or person, Day, Paid with, Amount, How often, Total, Note, then the columns of section 4. Lines from row 3. A sheet of rows prints across the page; its headings and first column stay in view. *How often* is always 1: it is the form in which the reader of past workbooks knows a sheet, and the same writer serves the layout of stage B.

*Names of sheets,* in every layout: at most 31 characters, none of `[ ] : \ / ? *`, no apostrophe at an end, not "History", all different without regard to capitals; else cut, and "(2)" is added. An apostrophe inside a name is doubled where a formula names the sheet.

### 2.2 Which past workbook (B)
Of the workbooks in use (`Answers::books_in_use`, one for each year): the newest of a year **before** the exported one; else HARVEST's own layout. A workbook of the same year is not proposed: it may be an unfinished copy. He can pick another one, or HARVEST's own; that is an answer, `h:ExportLayout` (7.3), and holds for that year. If the stored file cannot be opened at that moment, HARVEST does not change the layout in silence: section 9, "Layout not there".

### 2.3 What is taken over (B)
`read::book::layout(bytes) -> Result<Layout, BookError>` reads the same cells as `read` and uses the same proofs (`shape.rs`): sums and products decide, never a word. It also reads sheets whose amounts are all zero.

| Taken over | How it is known |
|---|---|
| The sheets, their order and names | as they stand. The year of the old workbook in a name or title, as four digits, becomes the exported year |
| What each sheet is: *Overview*, *Lines*, *Columns*, *Unknown* | *Overview* first: at least 3 cells that are links or equal numbers by the rule of 2.5, to at least 3 sheets. Then as `shape.rs`. The reader may call an overview *Columns*; here this rule wins |
| The title: words of row 1. The row of headings: the row over the first line of the sum | words of at most 60 characters, without a run of 4 or more digits other than a year |
| The place of the total cell, above or below, and the label beside it | the sum that covers the products. If a sheet has several, the first; "Start here" then names the sheet: "Your sheet Supplies had two blocks. This year all is in the first." |
| Which column is the shop, the day, the price, how often, the amount | as `shape.rs` finds them. *Paid with*: the column of words of which at least a third hold the ending of one of his accounts. *Note*: the first headed column of words right of the amount |
| Where last year's sum ended | an open end below the last line is kept, so that the accountant can add rows |

*Sheets with the same row of headings are judged together,* because a sheet with two payments proves little by itself. A column that is still not known is not filled, and HARVEST uses one of its own.

**Never taken over:** any amount, day, shop, name or note of an old line; any number at all; comments, pictures, links to files, hidden sheets; colours, fonts and widths (the reader does not give them; HARVEST sets plain ones).

### 2.4 What goes where (B)
*A category finds its sheet* by his answers about headings (`h:Heading`), else by an equal name (compared as in `W2-workbooks` section 6). It must be a *Lines* sheet. Without one it gets a **new sheet** in the form of 2.1, behind his last category sheet. Of two sheets that mean one category, the first gets the payments. **A *Columns* sheet is never filled**; its categories have sheets like all others.

| Sheet of the old workbook | This year |
|---|---|
| *Lines* with a category | its rows; without a payment: headings, and the total 0.00 |
| *Lines* that is no cost of the business, or the second sheet of one category; *Columns* | the tab and its headings. The total cells are **left empty**, and under the headings stands "Listed on the sheet Supplies this year.", or "Listed on the sheets of the categories this year.", or "You said this is no cost of the business." |
| *Overview* | 2.5 |
| *Unknown* | the tab at its place, its title, and "HARVEST does not know what belongs on this sheet. Nothing was copied from last year." |
| Hidden | left out, and named on "Start here" |

0.00 stands only where a category truly has no payment. "Start here" names every tab left empty for another reason.

### 2.5 The overview sheet (B)
Last year's file says what its cells mean. A cell becomes a link to the total cell of a sheet, `='Supplies'!G1`, only if
- last year it was a formula that names nothing but that sheet's total cell; or
- it was a number, not zero, equal to the cent to the total of exactly one other sheet, **and** its row or its column has at least 3 such numbers, for 3 different sheets.

A lone equal number may be a fixed yearly figure that fits by chance: it is left empty. So is every other number. Words of at most 40 characters stay if they head a column with a number or begin a row with one, under the rule of 2.3 about digits.

**A sum is written only if it is whole.** A `SUM` of the overview is kept if every cell it adds is a link, or a kept sum, and if it reaches **each** sheet that holds payments of the kinds it adds (costs, incomes, or both) exactly once. Else its cell holds no number but the words "Not filled: Supplies $1,250.00 is not on this sheet. See Start here." (up to 3 names, then "and 2 more"). That covers a category new this year, one he renamed, and one that was zero last year. A sum of only some of his categories is left empty too: better empty than read as the whole.

"Start here" says both: "On your sheet Overview, HARVEST took 9 cells for the totals of sheets: B4 Supplies, B5 Candles, ..." and "12 cells there are left empty, because HARVEST does not know how you worked them out: ..." with the words that begin their rows.

## 3. Formulas and cells

**Crate: `rust_xlsxwriter` `=0.107.0`, no default features.** Looked at in its source and in the crate index on 2026-12-24; not built yet.

| | Licence | `unsafe` | Brings | Verdict |
|---|---|---|---|---|
| `rust_xlsxwriter` 0.107.0 | MIT or Apache-2.0 | none in its source | only `zip` `^9.0`, which the core has at `=9.10.1` | **chosen.** Formula with a stored result, custom properties, a fixed creation time, quote prefix. Its author compares its files with Excel's, which our CI cannot do |
| `umya-spreadsheet` | MIT | not looked at | about 20 crates, encryption and images among them | reads and writes whole workbooks; far more than needed |
| `xlsxwriter` 0.6 | Apache-2.0 | wraps a C library | C code to compile | no gain |
| Our own, with `zip` | ours | none | nothing | about 600 lines, and Excel's "repair" message would be ours to find by hand |

**First step of Task A1:** `cargo tree` shows one `zip`, `tools/network_crates.sh` passes, the source holds no `unsafe` and no network call. Otherwise, or if the installer grows by more than 1 MB: stop and report. Only `export/xlsx.rs` names the crate.

- **Amounts.** Cents to a number of two decimals; the file holds the shortest text of it, which is exact. Format `$#,##0.00`, negative with a minus.
- **Totals** are plain `SUM` over the column. The stored result is the core's figure, written from cents as text. A program that adds again in binary drifts far below half a cent: 0.00000002 over 12,000 amounts that sum to 17.9 million.
  A program that adds again, as Excel does when it opens the file, is welcome to; the stored result is for viewers that do not (previews, phones) and for our own reading back.
- **The amount of a line** is `=D3*E3` with its result stored, as `price x how often`.
- **Total above:** `SUM` from the first line to the last, or to where the old one ended if that is further. **(B) Total below:** in the old row; only if there are more payments than lines does it move, to the row under the last one.
- **Days** are real dates, format `mm/dd/yyyy`, 1900 calendar.
- **Text is always written as text**, never through a call that guesses. Text beginning with `=`, `+`, `-`, `@`, a tab or a carriage return also gets the quote prefix, so that it stays text when somebody edits the cell. Characters that XML forbids and marks that turn the direction of writing are removed. Over 1,000 characters: cut, with "…".
- **Long numbers** in shops, reasons and file names are cut to "…" and the last four. The function that does it is `hidden` in `app/src-tauri/src/filing/paper.rs`, in the app crate, where the core cannot call it. **Task A1 moves it, with its tests, to `crates/core/src/cut.rs`** as `pub fn long_numbers(text: &str) -> String`; `paper.rs` keeps `cut_paper` and calls it. One rule, one set of tests.
- **No** macro, link to a file or web address, picture, comment, hidden sheet or row, protection or conditional format, so no program has anything to warn about. Headings are frozen; each sheet prints on the width of one page, Letter, headings repeated, across the page where it has many columns and upright for "Start here". The print stops before the mark, which stands in the footer too with the page and the sheet name. **Looks:** one dark green accent on the font (titles, section headings), thin lines under headings and above totals, bold for the status line, no fill and no merged cell, so it prints the same in black and white; long words wrap and no row height is set; a count has a thousands mark; headings over figures stand to the right. All of it in the parts the file has already.
- **The same twice.** The creation time is the time of the click. The same plan and time give the same bytes.
- **Limits.** `read::book::open` takes 60 sheets and 300,000 cells with content for the whole file. A plan over either is refused before anything is written (`export_too_large`). 12,000 payments with 14 cells each are well inside.

## 4. What stands in a row

One row for each piece with the place `Business(category)`, by day, then shop, then id. Money paid is positive on a sheet of costs and on one only for his own overview, money received on a sheet of income. A piece the other way is negative, with "Money back" in the note on a sheet of costs or one only for his overview, and "Paid back" on a sheet of income (money paid back to someone, not money that came back). "Start here" says it under the table of the kind, if a total is below zero: costs "A total below zero: more came back than was paid."; income "A total below zero: more was paid back than came in."; nothing for the sheets kept apart.

| What | Holds |
|---|---|
| Shop or person | the first text of the newest line; for a check the payee he typed |
| Day; Paid with | the day in force; the name of the account and its ending: "Checking 4417" |
| Amount, how often, total | the piece, 1, the product |
| Note | his reason, for a split or a change; "Money back" or "Paid back"; where the rest of a split payment went: "Supplies 30.62; not for the business 20.62" (a category by its sheet, himself as "not for the business", other places in the words of "Start here"; for what is not sorted a sum only, never its shop), so that the rows of one payment add up to its whole |

HARVEST's own columns come after the last headed one, always in this order: (B: *Day* and *Paid with*, if he has no such column); **Whole payment** and **Share**, only for a split: the whole as a number, and "50% for the business", "50% of the payment, on this sheet" where it is also on another category's sheet, or "10.00 of 61.24" where the percent does not come out in two decimals; **Changed**: "The statement says 913.70. Changed by the owner."; **Paper**; **Where**; **Also on**, only on a sheet where a row needs it: "P2, page 1" (several: "P2, page 1; P9, line 4"); (B: **Tax line**, if switched on); and in the last heading the mark (6.3).

- *Paper* is the short number of 5.1, "P12". *Where* is "page 2", or "line 37" in a list.
- *Share* is worked out from the two amounts, two decimals at most; an uneven one says "306.20 of 612.40". The amount in the row is always the core's, never a product with a share.

**The trace (G5).** Each number of the plan carries where it is from, and a test follows every one:
```rust
pub enum From { Paper(Vec<(DocumentId, Spot)>), Answer { id: AnswerId, reason: String, paper: Option<(DocumentId, Spot)> }, Pieces(Vec<(TransactionId, Money)>), Cells(Vec<CellAt>) }
```
A line leads to a paper, or to his answer with its reason and the paper beside it. A total leads to its cells. A figure of "Start here" without a list in the workbook leads to its pieces, and those to their papers, in the app.

**Not sorted**, behind the category sheets: every piece that is `NotFiled`, `Held` or `Waiting`, by day: Day, Shop or person, Paid out, Received, Paid with, Why it is open, Paper, Where. Two sums, equal to `Totals.open`.

| `Place` | Why it is open |
|---|---|
| `NotFiled`; with `Row.sent_back` | Not sorted yet; Put back by the owner, to look at again |
| `Waiting(a)` | Waiting for a statement of {account} |
| `Held(Model(SourcesDisagree))`, `(SplitDiffers)`, `(NotAnswered)` | Two files show different amounts; Its amount changed after it was split; A question about its file is open |
| `Held(WhichPayment)`, `(WhichSource)` | May be the same as another payment; Not known which account it was paid from |
| `Held(FiledTwice)`, `(FiledButMoved)` | On two lists, sorted in two ways; Sorted, but a statement shows that the money was only moved |
| `Held(PayOrMoved)`, `(NotMine)`, `(NotShown(a))` | Pay from the business, or only moved; Sorted, but the account is said to be another's; {account} does not show it |

These rows are what he has not looked at yet, and some may be personal. So he is told before the click (section 9), and one tick, **"Send only their number and sum"**, takes the rows out: the sheet then says "142 payments are not sorted: $8,330.00 paid out, $310.00 received. The owner has the list." and holds the number, the paid-out sum and the received sum beside their words. (A payment of which one piece is sorted and one is not has the sorted piece on its category sheet with its shop; what is not sorted of it is only a sum in the note.) The tick is stored with the export and stands the same way the next time for that year; at first it is off.

**Papers**, the last sheet: number, his file name, what it is, account, first and last day, number of payments in this workbook, folder in the complete packet. **It says nothing about which copy holds what.** A paper that HARVEST did not read, or (B) one that he marked, has no file name here, because the name may say whose it is: its line says "Not read by HARVEST. The owner has its name." A list that was read and holds no payment is named, as 7.1 names it ("List, no payments in it"). A paper that a row cites and that is not in the packet (its stored copy cannot be opened, or it is one of those of 5.2 point 3) is listed too, and says so in the folder column: "Not in the packet: ...". One sentence stands on top: "All of these are in the complete packet unless their line says otherwise. A packet that was sent has a list of its own."

**No other list.** Personal payments, moved money and those of another company are only counted on "Start here".

## 5. The packet

### 5.1 The number of a paper
Each document gets a number when it first goes into an export: 1, 2, 3, over all years, by first day, then time added, then id. It is stored (`h:paperNumber`) before any file is written, never changes, is never given again, and stays if the paper is taken out. An export that is stopped leaves its numbers behind; gaps mean nothing. So "P12" is one paper in every export of these records. "Start over" and "Go back" (D19, `W3-help` 4 and 5) carry the numbers of every paper and every export over, and a restore raises the floors above what was given since, so that a number is never given twice.

### 5.2 Which papers belong to a year
1. Read and in force: its days touch the year, or a payment of this workbook or of "Not sorted" stands on it.
2. **Not dated:** every stored file that HARVEST could not read or does not read yet. All of them, since one may belong to this year. **(B)** One whose name has exactly one number 20xx, and that is another year, is left out unless he ticks it.
3. Never: past workbooks, exports of HARVEST, papers he took out or replaced. The index of the complete packet lists them with the reason.

### 5.3 Folders and names
```
2025 papers/
  harvest-export.txt                   the mark (6.3), always the first entry
  Statements/Checking 4417/P3 march.pdf
  Statements/Personal only/Card 8820/P9 card.pdf
  Not counted/P7 april.pdf             the groups "not counted" and "needs an answer" of 7.1
  Not read by HARVEST/P12 scan0007.jpg the groups "not read" and "empty"
  Index of papers.txt                  always the last: it says what really went in (plain text: it opens on any PC, and no name in it can be a formula)
```
"Personal only" holds the papers of accounts he said are only personal and on which no payment of this workbook or of "Not sorted" stands. Later folders, when their readers exist: `Receipts`, `Tax forms`, `Other people's tax numbers`. An empty folder is not made.

- *Name:* `P<number> <his name>`. The number in front makes two files of one name different, and names such as `CON` harmless.
- His name stays as it is here, long numbers too: he and his accountant know the file by it, and the statement shows the number anyway. Only `< > : " / \ | ? *`, control characters and marks that turn the direction of writing become `_`; dots and spaces at the end go. The part before the ending is cut to 80 characters (never inside a code point; an accent may be parted from its letter); a folder's name to 40; the whole path inside the zip to **120** UTF-16 units, so that Windows can unpack it (the sum is in 6.1). If the path is too long, the folder names are shortened first (to 20, 12, 8, 4 characters), his own file name last. Signs nobody sees (zero-width signs, soft hyphen) become `_`; a no-break space or an ideographic space at the end goes like a space. "é" as one sign and as two make two folders that look the same; nothing falls on anything.
- *Ending:* decided on the finished name: the text after its last dot, any length, in lower case. One that Windows would run or hide gets `.txt` behind it, and the index says so under that paper: `.exe .js .vbs .bat .cmd .ps1 .hta .scr .lnk .msi .com .pif .jar .vbe .jse .wsf .wsh .reg .url .scf .inf .cpl .msc .chm .hlp .xll .iso .img .vhd .vhdx .gadget .application .appref-ms .settingcontent-ms .library-ms .search-ms .psm1 .psd1 .msix .appx`. Macro files (`.docm .dotm .xlsm .xltm .xlam .pptm`) stay as they are, since his accountant must open them; the index says "can hold a macro". A name whose own ending is none of those of papers (`pdf jpg jpeg png gif tif tiff webp heic txt csv zip doc docx xls xlsx xlsm ppt pptx rtf odt ods xml json htm html eml msg ofx qfx qbo`), such as "Dr.Smith", gets the one of the stored type.
- The bytes are his, unchanged.

### 5.4 Papers that may hold another person's tax number (behaviour 14) (B)
HARVEST has no reader for forms yet, **so it cannot know which file is a W-9.** Until it can, the careful side holds. The packet to send leaves out, unless he ticks them:
- every paper in "Not read by HARVEST" (what is in "Not counted" was known as a statement or a list of a bank, and goes along);
- every paper he has marked "holds another person's tax number" (`h:Sensitive`, an answer, set in the list of papers);
- the folder "Personal only".

One tick adds each group; the list opens for single ones. **No tick is remembered.** The index of the packet to send names what is in it, and then one line for each other paper: "A paper left out, P14." No file name of such a paper goes to Drive, in the index or in the workbook.

### 5.5 Writing it
- `packet::write(..)` on a thread of its own. Papers are opened one at a time (`Docs::get`, at most 100 MB), written in pieces of 1 MB, and dropped before the next. PDF, pictures and Office files are stored as they are, text is packed small. A packet over 4 GB is written in the zip64 form, which Windows opens.
- A paper that is missing or damaged (`DocError`) does not stop the export. It is left out, the index says "The stored copy could not be opened", and the end of the export says so first. The export does not fetch it from the backup: it writes nothing into the store.
- **Stop** is looked at before each piece. Progress is "12 of 57 papers", and never goes back.
- After writing, the zip is opened again and every entry read to its end (length and checksum).

## 6. Where it goes

### 6.1 The folder on this PC
`Documents\HARVEST Exports\2025`; he can change the first part (`Settings.exports`). **If Documents lies in OneDrive** (its resolved path is under a folder named by `OneDrive`, `OneDriveConsumer` or `OneDriveCommercial`), the default is `HARVEST Exports` in his user folder: the packet is complete and would else be on the internet without a click of his. If he picks a folder in OneDrive himself, or in the folder of his that Google's app copies, he is asked first: "This folder is copied to the internet by {OneDrive}. The packet holds everything, also papers that may show other people's tax numbers. Use it anyway?"

**The folder is checked at every export, the default too,** with `settings::place` against the inbox, the watched folder, the backup and the records: his inbox may be Documents itself. If one lies in the other: `export_overlap`.

**Names.** The two packets must not be mistaken for each other, and the complete one looks like the thing to send. So its name says what it is for:
```
Rental 2025 workbook, Feb 20 2026.xlsx                        for his accountant
Rental 2025 ALL papers, keep for yourself, Feb 20 2026.zip    complete, stays with him
Rental 2025 papers to send, Feb 20 2026.zip                   (B) for his accountant, by 5.4
```
A second export of one day has "(2)" behind the day in all its names. "Rental" is the name of the business if the records have one, cleaned as in 5.3 and cut to **20**. The sum that Explorer needs: `C:\Users\` 9 + a user name of 20 + `\Documents\HARVEST Exports\2025\` 32 + the folder of the zip (20 business name + 48 `2025 ALL papers, keep for yourself, Feb 20 2026` + 4 for " (2)") + 1 + the path inside the zip 120 = 254, and Windows takes 259. A user name longer than 25 breaks it, and `packet.rs` holds the 120. The day is his local one, from the app's clock (`clock::on`), handed to the core; the core reads no clock.

**Order of the steps**, so that no crash leaves a half file with a good name, or an export nobody noted:
1. Store the paper numbers. Note the folder in `Settings.exporting`. 2. Write both files as `<16 hex>.harvest-part` there, flushed. 3. Read both back (section 11). 4. Store `h:Export` with both hashes and names. 5. Give both files their names, never over another file. 6. Clear `Settings.exporting`. (B: 7. The copy to send.)
- Stopped or failed before 4: the parts are removed, nothing else is stored. Failed at 5: the export is undone and he is told.
- At a start with `Settings.exporting` set, HARVEST looks in that one folder, also if he has chosen another since: a part whose hash is in a stored export gets its name; all others are removed. It works before the first intake and says nothing unless a name could not be given.
- *Full disk:* asked before (`webview::free_space`: the papers and 50 MB), and an error while writing says the same. *The folder is gone or read-only:* nothing is made elsewhere. *The old workbook is open in Excel:* it does not matter, the new one has another name.

### 6.2 The packet to send, and the copy in his Drive folder (B)
A tick in the options, off each time, so that he starts each copy himself (D6). The first time he picks the folder (`Settings.exports_drive`). HARVEST writes there the workbook, the same bytes, and "papers to send" with its own index (5.4). Both go through `.harvest-part`, are read back and renamed. He reads: "Copied to your Google Drive folder. Google's own app uploads it when this PC is online. HARVEST cannot see when that is done."

- If it fails, the export on the PC stands, with **Try the copy again**. A part left in that folder by a crash is removed at the next start.
- The workbook was made with the marks of that day. If he has marked another paper since, its name may stand in it: the copy is refused, `export_marks`, and he exports again.

### 6.3 It never comes back in as papers
Three walls, each tested alone:
1. **Folders.** `Which` (in `intake/engine.rs`) gains `Exports` (B: and `ExportsDrive`), and `Intake::choose` checks them against the others in both directions, so a later change of the inbox, watched or backup folder is refused too: "This folder is inside the one HARVEST watches for new files. The export would come back in as new papers. Please choose another."
2. **Names.** `sweep::passed_over` gains the ending `.harvest-part`.
3. **The mark,** from the very first export on: "HARVEST export 2025-3, 9f3a21c7" (year, number, and the first 8 hex digits of `SHA-256("harvest-export-1" || store id || year || number)`). It stands at the end of "Start here" and in the last heading of **every** sheet HARVEST writes, the index too, so that a file made of a few of its tabs is still known. The same as a custom property; in a zip, in its first entry. The line in a sheet is still there after Excel or Google has saved the file again.

| He drops | Found by | He reads |
|---|---|---|
| an export workbook or an index, also changed and saved again, also from other records | the mark on any sheet | "This is a workbook HARVEST made for 2025. It is kept. Nothing in it is counted or learned." Stored as `own-export` |
| a packet (zip) | its first entry | "This is a packet HARVEST made. Its papers are here already. Nothing was taken in." Not stored |
| papers unpacked from a packet | their hash | "already here", as today |

A file with the mark is **never** a past workbook: HARVEST would take its own sorting as his. `own-export` is left out of `waiting_documents`, as `past-workbook` is, goes into no packet, and is offered nowhere as a layout.

## 7. What is unfinished, and exporting again

### 7.1 Said before the click and on the first sheet
One function makes the list for both: `export::open_items(&ExportRows) -> Vec<OpenItem>`. Each line says only what the core gives.

| From | He and his accountant read | What it touches |
|---|---|---|
| `Place::NotFiled`, `Place::Held(_)` | "139 payments are not sorted: $8,210.00 paid out, $310.00 received. They are in no total." | "Costs and income may be higher or lower." |
| `Place::Waiting(a)` | "3 payments, $120.00 paid out, wait for a statement of Card 8820. They are in no total." | the same |
| `Place::NotFinal` | "3 payments were still pending on their list, $214.10 in all. They are not in these totals. A newer list from the same place shows whether they went through." One: "1 payment was still pending on its list, $20.00. It is not in these totals. A newer list from the same place shows whether it went through." Money that would come in is said apart: "$100.00 paid out, $20.00 received" | |
| `Open::Missing(Missing::Days(a, from, to))` | "Card 8820: no statement for Aug 1 to Aug 31, 2025." | "Payments of Card 8820 in these days are missing from every total." |
| `Open::Missing(Missing::Break(a, from, to))` | "Checking 4417: the balance does not carry over between Mar 31 and Apr 1." | "Payments may be missing from every total." |
| `Cover::list_ends(year)` (the year or years that the assumed days after the last row lie in, so a list that ends on Dec 31 is a matter of the next year), for accounts used for the business | "The list of Checking 4417 ends on Dec 20. HARVEST was not told whether the account was used after that day." | "Payments may be missing from every total." |
| `Open::Whose(a)`, with `Ledger::quiet_gaps` | "HARVEST was not told what Card 5521 is used for." and, if there is anything open on it, "It has no statement for Mar 1 to Mar 31, a balance that does not carry over between Jan 31 and Feb 1 and a list that ends on Dec 20." | "Costs of the business on it may be missing." |
| `Ledger::quiet_gaps`, an account only personal with business money on it | "Card 8820 is marked only personal, but 3 payments on it are sorted as costs, $212.40 paid out. It has no statement for Mar 1 to Mar 31, and HARVEST does not ask for it." What came back is said apart ("$212.40 paid out and $10.00 received back"), income is never called a cost ("…, and 2 payments on it are sorted as income, $500.00 received"), and everything open on the account is in the second sentence: missing days, a balance that does not carry over, a list that ends early. A "$" amount in a sentence never carries a minus | "More costs of the business may be on it." |
| `Open::Document`, group *not counted* | "2 files are not counted: P7 april.pdf, P9 list.csv. HARVEST could not read them safely, or they do not add up." | "What is on them is missing from every total." |
| the same, group *needs an answer* | "1 file waits for an answer: P11 june.csv." For `not-proven`: "P11 june.csv prints no total, and HARVEST was not told that the list is complete." | "Nothing in it is counted until then." |
| the same, group *empty* (`no-rows`) | "P13 may.csv has no payments in it." | |
| the same, group *not read* | "23 files were not read by HARVEST." | "If one of them is a statement, its payments are missing from every total." |
| `Open::NotOver` | "2025 is not over yet." | "The figures go up to the last statements." |
| `Answers::own_tax_return` is `None` | "HARVEST was not told whether the rental files its own tax return." | `Year.you_and_business`: "Money between the owner and the business is in no total: $900.00." |
| always, until each part exists | "Not in this workbook yet: figures from tax forms, receipts and mileage." | |

**The groups of `Open::Document`** come from the stored name of the refusal and the media type, in one function `export::group`. *Needs an answer:* `not-proven`, `which-account`, `may-repeat`, `report-disagrees`, `replaces-statement`, `overlaps-statement`. *Not counted:* `section-total`, `total`, `balance`, `row-sum`, `broken-chain`, `rule-…`, `resaved` (also as a spreadsheet), and for a table also `bad-date`, `cut-short`, `bad-table`, `bad-amount`, `unread-row`, `missing-label`, `unknown-word`, `too-large`. *Empty:* `no-rows`. *Not read:* `State::Waiting` and every other name, one that is new included. A test in the app walks through every name the core can store and compares the group with the status the Documents screen shows (`code_of`, `messages.ts`): "Not counted", "Needs an answer", or another. File names are given for the first two groups only, five at most, then "and 3 more".

**Then the accounts,** always: "This workbook rests on: Checking 4417, Jan 1 to Dec 31, 2025; Card 8820, Jan 1 to Jul 31 and Sep 1 to Dec 31, 2025. Is an account missing here? HARVEST can only know of those it was given." "Nothing is open for the accounts listed here." is said only when no line of a kind that is open exists, and nothing the ledger lists is left without a line. It is decided from the facts, never from how many lines there are: the kind of each line says whether it is open (`Line::is_open`), so that a new kind of line does not compile without the choice. Every kind but the three standing lines (what the workbook does not hold yet, what it rests on, and this one) is open, an empty file and a year that is not over included.

### 7.2 "Start here"
Top to bottom: the title with the year, the day it was made and what HARVEST is; **one status line** that says whether the figures are final ("Not final: 9 things are open. ...", the count of the lines that are open, and how many payments are not sorted; or "Nothing is open for the accounts listed below."); **Totals**: **Income** and **Costs** with a line for each category (number of payments, total as a link to its sheet, B: the tax line) and a `SUM` of each; "Kept apart: not in income or costs", with paid out and received apart (`Totals.own_only`); **What is open**, and the accounts; **Not in these totals** (lines, paid out, received); **What changed since the last export** (7.3, in "lines": a payment split over two categories is one payment and two lines); (B: what was done with his sheets); **How to read this workbook**: what each sheet is, "P12, page 2 means: the file whose name begins with P12 in the packet of papers, page 2.", and last "Layout: HARVEST's own."; the mark. A category is named as its sheet is, so that two of one name are told apart.

| `Place` | On "Start here", under "Not in these totals" |
|---|---|
| `Personal`; `SetAside`; `NotFinal`; `OtherBooks` | Personal; Not counted again; Not final yet; Another company's: number and sum each |
| `Moved` | Moved between accounts; below it "of these, between the owner and the business" (`you_and_business`) and "on the way at the end of the year" (`on_the_way`) |
| `Twin` | "12 rows are the same payment as a row on another list. They are counted there." No sum |

**Checked before anything is written:** the rows of each category sum to `Year.places`; the two blocks equal `Totals.income` and `Totals.expenses`; "Not sorted" equals `Totals.open`; and a `match` over `Place` without a catch-all puts every piece of the year in exactly one of: a category sheet, "Not sorted", the table above. If not: `export_fault`, and nothing is written.

### 7.3 Again
A year may be exported any number of times. What is stored, in `g/shared`:

| Term | Properties | Says |
|---|---|---|
| `h:paperNumber`, on a document | a whole number, once, never changed | 5.1 |
| `h:Export`, an answer about nothing | `h:year`, `h:number` (1, 2, 3 of that year), `h:workbookHash`, `h:packetHash`, `h:fileName` (2), `h:onlySums` (the tick of section 4), `h:figure` (nodes with `h:category` or `h:place`, `h:count`, `h:amount`) | what he may have sent |
| (B) `h:ExportLayout`, about nothing | `h:year`, `h:document` (0 or 1; none: HARVEST's own) | 2.2 |
| (B) `h:PaperYear`, `h:Sensitive`, about a document | `h:year` (0 or 1; none: no year); nothing | 5.2, 5.4 |
| (B) `h:TaxForm`, about nothing; `h:TaxLine`, about a category | `h:form` (0 or 1; none: no column); `h:form`, `h:year`, `h:line` | section 8 |

The latest answer counts, and each can be undone. All additive, in the form and with the shapes of `W2-filing` section 3, **model version 1**. If a release has gone out before a task that adds a term merges: stop and report.

*What changed* compares the figures of the last export in force with today's, before the click and on "Start here": "Since the export of Feb 20, 2026: Supplies was $1,210.00 (14 payments), is $1,250.00 (15). Not sorted: 12 payments fewer." Or: "No figure has changed since the export of Feb 20, 2026." The first export has no such line. Which single payments changed is left for later.

**What "exported" means.** A year is exported while an `h:Export` of it is in force.
- `Ledger::begun(year)` becomes "begun or exported", as its comment asks, so D24 asks before another year's answer changes it. Sorting in the exported year itself asks nothing; the Export screen and Overview say "Changed since your export of Feb 20".
- `Books::past_due(&exported)`, which comes with `W2-workbooks` Task 6, gets its years from `Ledger::exported()`: no workbook ever moves a payment there.
- A new paper that changes an exported year is told afterwards, as today, with "You have exported 2025 before this."
- **"It was only a try"** beside an export takes the answer back (`undo`). The files stay; HARVEST deletes nothing in his folders.

**A year cannot be closed** in v0.1. D24 asks before every change from another year, and each export says what is new. The door of `W2-filing` section 6 stays open.

## 8. The suggested tax-form line (D10) (B)
Off by default: "No column. I will ask my accountant." He can choose Schedule E or Schedule C, here or in Settings; that is the answer `h:TaxForm`.

- **The lists** are files in the repository, `crates/core/src/export/lines/<form>-<year>.txt`: number, words, income or cost, and in the first line the title and year of the form they were copied from. The builder copies them from the form the IRS publishes; **the maintainer compares each with the form before it is merged.** A list holds for its year only. No list for the exported year: the choice is off, with "HARVEST does not have the 2026 form yet. Your accountant will know the line." An older list is never used in its place.
- **The line of a category.** HARVEST proposes one only if the words fit by the first two steps of `W2-workbooks` section 6 and exactly one line does. All others stand as "Choose, or leave it to your accountant". One **Save** stores the table (`h:TaxLine`), and only stored lines go into the workbook. A new year asks again, with last year's choice proposed if number and words are unchanged.
- **In the workbook:** a column on "Start here", and *Tax line* in each row, headed "Schedule E line (suggested, for your accountant to confirm)".
- **The rental's own return** (`own_tax_return`). *Not answered:* the choice is there, with "If the rental files its own tax return, your accountant uses another form." *Yes:* it is off: "You said the rental files its own tax return. HARVEST has no list for that form." *No:* as described. HARVEST never says which form is right.

## 9. The screen
The approved layout: heading with the last export and the button at the right; left "1. Workbook" (Sheet, What it holds, Rows, Total; B: Tax line) and "2. Papers" (counts by folder); right, 420 wide, "Still open" and "Options". It is read once from `export_look`, and again when the records change. The page works out no figure.

| State | He reads | Buttons |
|---|---|---|
| Reading | "HARVEST is putting the list together." after one second | |
| No papers of the year | "There is nothing of 2025 yet. Add your statements first." | Add documents |
| Nothing sorted | "No payment of 2025 is sorted yet. The workbook would have no figures." | Start sorting / Export anyway |
| Files are being read | "HARVEST is still reading 12 files. Export when it is done, or their payments will be missing." | Export anyway |
| Open items | "Still open", below it "You can export now. Your accountant will see this list on the first sheet.", and the lines of 7.1, each with a link to its screen | **Export 2025 for accountant** |
| Payments not sorted | with the above, always in view beside the button: "142 payments are not sorted. Your accountant will get a list of them, with day, shop and amount." and the tick "Send only their number and sum" | |
| Nothing open | "Nothing is open for the accounts HARVEST knows of." | the same |
| Layout | A: "In HARVEST's own layout. The layout of your earlier workbook comes with a later update." B: "Same layout as your 2024 workbook." or "HARVEST's own layout." | B: Change |
| Layout not there (B) | "Your 2024 workbook cannot be opened right now, so its layout cannot be used." | Try again / Use HARVEST's own layout |
| Exporting | a bar and "Writing the workbook", "Papers: 12 of 57", "Checking both files" (B: "Copying to your Google Drive folder"). "You can go on working. What you change now is not in this export." | Stop |
| Stopping, stopped | "Stopping." / "Stopped. No file was made." | |
| Done | Dialog "Your export is ready". **"For your accountant:"** the workbook (B: and "papers to send", if made). **"For you to keep:"** the packet: "It holds everything, also 23 files HARVEST has not read and your personal statements. Do not send it as it is." A: "A packet made for sending comes with a later update. If your accountant asks for a paper, take that one out of the packet." Then "Nothing has left this PC.", or the sentence of 6.2; and "7 things are still open. They are listed on the sheet Start here." | **Open folder** / Done |
| Done, a paper missing | the first line of that dialog: "2 papers could not be put in: march.pdf, scan0007.jpg. HARVEST's copies cannot be opened." | Open Documents |
| Done before | "Last export: Feb 20, 2026, 2:14 PM." and the sentence of 7.3; "Earlier exports" opens the list, each with **Open folder** and **It was only a try**. Files gone: "The files are not in that folder any more." | |

| Failed (`Code`) | He reads |
|---|---|
| `export_full` | "There is not enough room on this disk. The export needs about 640 MB. No file was made." |
| `export_place` | "HARVEST cannot write to {folder}. Is the drive connected? No file was made." **Choose another folder** |
| `export_overlap` | the sentence of 6.3. **Choose another folder** |
| `export_too_large` | "This year is too large for one workbook. No file was made. Please tell the person who looks after HARVEST." |
| `export_check` | "HARVEST read the new files back, and they were not right. They were thrown away. Nothing of yours has changed." **Try again** |
| `export_fault` | "The figures of 2025 do not fit together, so HARVEST made no export. Nothing of yours has changed. Please tell the person who looks after HARVEST." |
| `export_moved` | "Something changed while you were looking at this. Please look at the list again, then export." |
| (B) `export_drive`; `export_marks` | "The export on this PC is complete. The copy to your Google Drive folder did not work." **Try the copy again** / "You marked a paper after this export was made. Please export again, then copy." |

*Options.* A: "Saved on this PC" with **Change**. B adds Layout, Tax-form line, "Copy to your Google Drive folder" and, when ticked, "Left out of the packet to send" with the groups of 5.4 ("Include the 23 files HARVEST has not read. One of them may show another person's tax number."), and "Papers", the list with "belongs to 2025" and "holds another person's tax number".

*Keyboard and reading aloud:* as `W3-screens` section 10. The table is one stop for Tab. The tick about unsorted payments and the button come before the options. The bar is `role="progressbar"`; steps are said once each through one `role="status"`, papers at every tenth; failures are `role="alert"`. The dialog keeps focus, Escape is Done, focus returns to the button. On another screen the note at the bottom says "Your 2025 export is ready." with **Show**. *Sizes:* at 1100 by 700 both columns fit, the table scrolls in itself, the button is in view. Up to 1150 wide the right column is 340. At 1024, and with text at 200%, one column: button, still open, options, workbook, papers.

## 10. Interfaces
Outlines; Task A1 writes the types with all fields, since A4, A5 and A7 share them.
```rust
// crates/core/src/export/   no clock, no network; files only through what the caller gives
pub struct Asked { pub year: i32, pub now: Time, pub today: Date, pub only_sums: bool, pub mark: Mark, pub gone: BTreeSet<DocumentId> }    // gone: stored copies known to be missing
pub struct ExportRows { pub pieces: Vec<Piece>, pub papers: Vec<YearPaper>, pub accounts: Vec<YearAccount>, pub categories: Vec<(CategoryId, String, CategoryKind)>,
    pub year: Year, pub totals: Totals, pub complete: Complete, pub quiet: Vec<QuietGap>, pub ends: Vec<(AccountId, Date)>, pub own_return: Option<bool>, pub last: Option<PastExport> }
pub struct Piece { pub charge: TransactionId, pub place: Place, pub amount: Money, pub whole: Money, pub day: Date, pub shop: String, pub account: AccountId, pub reason: Option<String>,
    pub printed: Option<Money>, pub sent_back: bool, pub on: Vec<(DocumentId, Spot)>, pub answer: Option<AnswerId>, pub also: Vec<CategoryId> }        // printed: only if he changed it
pub struct Plan { pub year: i32, pub sheets: Vec<PlanSheet>, pub papers: Vec<PlanPaper>, pub open: Vec<OpenItem>, pub figures: Vec<Figure>, pub mark: Mark }
pub enum Cell { Text(String), Money(Money), Count(u32), Day(Date), Product { price: At, times: At, is: Money }, Sum { areas: Vec<Area>, is: Money }, Link { sheet: usize, at: At, is: Money } }
pub fn plan(rows: &ExportRows, layout: &Layout, asked: &Asked) -> Result<Plan, ExportError>;                  // pure. Debug of all these types prints counts only
pub fn workbook(p: &Plan) -> Result<Vec<u8>, ExportError>;      pub fn prove(p: &Plan, bytes: &[u8]) -> Result<(), ExportError>;
pub trait Papers { fn get(&self, d: &DocumentId) -> Result<Vec<u8>, DocError>; }                             // the app: DocumentId::sha256, Docs::get, Sealed::bytes
pub fn write(p: &Plan, leave_out: &BTreeSet<DocumentId>, from: &dyn Papers, out: File, step: &dyn Fn(u32, u32) -> bool) -> Result<Packet, ExportError>;   // packet.rs; false: stop
// read/book/mark.rs: mark(&[Grid]) -> Option<Mark>, on any sheet; made_by_harvest(zip) -> Option<Mark>.   read/book/layout.rs (B): layout(bytes)
impl Ledger { pub fn exported(&self) -> &BTreeSet<i32>; pub fn quiet_gaps(&self, y: i32, kind_of: impl Fn(&CategoryId) -> CategoryKind) -> Vec<QuietGap>; }   // `exported` is read from the exports in force. QuietGap: account, whether whose is still open, costs and income (each: how many, out, in), missing days, breaks, list ends
impl Books { pub fn export_rows(&self, y: i32) -> Result<ExportRows, QueryError>; }                           // the reasons and the files in one pass each; where a payment is printed one payment at a time, as `on_paper` does (the time is in `docs/measurements/export.md`, A11)
// Decision gains Export(..); files.rs: numbers_change(m, &[DocumentId], cx). B: ExportLayout, PaperYear, Sensitive, TaxForm, TaxLine
```
```ts
export_look({ year }): Read<ExportView>            // sheets, papers by folder, open, accounts, last, changed, only_sums, bytes, seen
export_start({ year, seen, only_sums, open_ok }): { code?: string }                                        // B: drive, include
export_status(): { step: string; done: number; of: number; result?: ExportDone | { code: string } }        // asked once a second, as intake_status
export_stop(); export_folder({ year, number })                                                             // opens the folder with explorer.exe; the page never gets a path
// B: export_copy({ year, number, include }); export_papers({ year }); paper_says(..), tax_form(..), tax_lines(..), choose_layout({ year, document | null, on }): Filed
```
`seen` is `export::seen(&ExportRows) -> String`: a hash of the figures of the year and the lines of 7.1, made as if no paper had a number yet, so that it is the same before and after the numbers are stored. If it has moved, `export_moved`, and nothing is written. Into `CHANGING` of `updates_app.rs`: `export_start` (B: `export_copy`, `paper_says`, `tax_form`, `tax_lines`, `choose_layout`). Into `HARMLESS`: the others. The plan is made in one job on the records' thread; the rest runs on the export thread. **While an export runs `Intake::rest` answers false**, so an update is put off as today (`still_busy`); neither stops the other.

## 11. Reading it back
`export::prove` opens the finished bytes with `read::book::open` and compares cell by cell with the plan, to the cent: each row's shop, day, price, how often and amount; each total, its formula, its stored result, and the cells it names added up again; each link and the total it points to; "Not sorted" and "Start here"; no text of the plan came back as a formula; the mark on every sheet. The index is read the same way. Any difference: `export_check`. It proves the file against the plan. A wrong *plan* is caught by the checks of 7.2 and, by another path, by E12: both stay.

**It compares cells, not shapes.** `read::book::read` is made for his files and does not know every honest export again:
- a sheet with fewer than 3 payments is no list for it (`LINES` in `shape.rs`);
- on a sheet with fewer than 3 different shops it finds no names;
- a sheet of which half the amounts equal a total elsewhere is a summary for it, such as a category with one payment.

A test (Task A6) holds that `read` finds the rows and totals of all other category sheets, on data that has each of these three, and names them. If it misses a fourth: stop and report, never widen the list alone.

## 12. Tasks
Each is one builder, one sitting, one branch from `main`, with an independent review. Tests come first and are seen to fail on their assertion. New files have 95% of lines covered on both systems. `core/` is `crates/core/src/`, `tauri/` is `app/src-tauri/src/`, `page/` is `app/src/`. Test data comes from `harvest_synth` and `crates/core/tests/common/house.rs`; no layout in it may be modelled on a real one. Every test of a day or time is given its clock.

| # | Task | Files | Needs |
|---|---|---|---|
| **A1** | The writer, and the ground for the others | new `core/export/mod.rs` with the types of section 10, `xlsx.rs`, and every other file of `core/export/` empty and named in `mod.rs`; new `core/cut.rs`, `tauri/filing/paper.rs` (section 3); `core/lib.rs`, `crates/core/Cargo.toml`, `THIRD-PARTY.md`, `tests/export_xlsx.rs` | nothing |
| **A2** | Records: `paperNumber`, `Export`, its undo | `core/model/{said,vocab,build,answer,files}.rs`, `ontology/*.ttl`, `tests/export_said.rs` | nothing |
| **A3** | Ledger: `exported`, `begun`, `quiet_gaps`; the sentence in `docs/specs/W2-filing.md` section 5 | `core/file/ledger.rs`, `core/model/books.rs`, tests | A2; `W2-workbooks` Task 6 merged |
| **A4** | The rows and the open items | new `core/model/rows.rs`, `core/export/open.rs`, `core/file/ledger.rs` (`export_rows`), tests | A1, A3 |
| **A5** | The plan in HARVEST's own layout | `core/export/{plan,start,builtin}.rs`, `tests/export_plan.rs` | A4 |
| **A6** | Reading back, and the command line | `core/export/prove.rs`, new `crates/cli/src/export.rs`, its `main.rs`, `lib.rs`, tests | A5 |
| **A7** | The complete packet | `core/export/packet.rs`, `tests/export_packet.rs` | A1 |
| **A8** | The app: folder, the six steps, crash, stop, commands | new `tauri/exporting/{mod,run,files}.rs`, new `tauri/export_commands.rs`, `tauri/intake/{settings,engine}.rs`, `tauri/{main,updates_app}.rs`, new `page/exportIpc.ts`, new `page/contract/export.json` | A6, A7 |
| **A9** | The page | new `page/screens/export/{Export,Running,Done}.tsx`, `words.ts`, `export.css`; `page/App.tsx`, `page/screens/Overview.tsx` (step 4) | A8 |
| **A10** | It does not come back | new `core/read/book/mark.rs`, `core/{kind,sweep}.rs`, `core/model/books.rs`, `tauri/intake/{read,take,listing}.rs`, `page/messages.ts` | A8; `W2-workbooks` Task 8 merged |
| **A11** | Smoke test E11 to E15, and measuring | `app/smoke/walk.mjs`, `core/tests/export_speed.rs`, `docs/measurements/export.md` | A9, A10 |
| **B1** | Reading a layout | new `core/read/book/layout.rs`, `core/read/book/{mod,shape}.rs` (parts become `pub(super)`; no result of `read` changes), `crates/synth/src/workbook.rs`, `tests/export_layout.rs` | A1 |
| **B2** | Placing the year in it, and the overview | `core/export/{plan,start}.rs`, new `core/export/{place,overview}.rs`, tests | A6, B1 |
| **B3** | Which layout: the answer, the command, the option | `core/model/*`, `ontology/*.ttl`, `tauri/export_commands.rs`, `page/screens/export/Options.tsx` | A9, B2 |
| **B4** | Answers about papers, and their list | the same places, `page/screens/export/Papers.tsx`, `core/export/plan.rs` | A9, B2 |
| **B5** | The packet to send, and the Drive folder | `core/export/packet.rs`, `tauri/exporting/*`, `tauri/intake/{settings,engine}.rs`, `page/screens/export/*` | B4 |
| **B6** | The tax-form line | new `core/export/lines.rs`, `lines/*.txt`, `core/model/*`, `page/screens/export/Lines.tsx` | A9, B2 |
| **B7** | G11, budgets, the hand checks | as A11 | all |

**Side by side:** A1 with A2, today; A7 with A3, A4, A5, A6; A9 with A10; B1 with all from A2 on. **Never side by side:** A3 with A4 (`ledger.rs`); A3 with `W2-workbooks` Task 6; A6 with its Task 7 (the command line's `main.rs`, `lib.rs`); A8 and A10 with its Tasks 8 and 9 (`main.rs`, `updates_app.rs`, `intake/`, `messages.ts`); B3, B4, B5 and B6 with each other (`model/`, `export_commands.rs`). `detail.rs` is not touched.

### What each has to prove
**A1.** `text_is_never_a_formula`: `=1+1`, `+5`, `-7`, `@SUM(1)`, tab, 40,000 characters, an XML-forbidden character, `_x000D_`, a mark that turns writing. `money_is_exact`: 20,000 seeded amounts and their sum read back to the cent, none *rough*. `the_result_is_stored`, for sum, product and link. `a_sheet_with_an_apostrophe_can_be_linked`. `sheet_names_are_allowed`, one case for each rule of 2.1. `same_plan_same_bytes`. `days_are_days`. `nothing_to_warn_about`: the parts of the file are listed by name, no other may be there. The tests of `hidden` pass where they now stand.

**A2.** The shapes and undo, as K14 of `W2-workbooks`. `a_number_is_given_once`: taken out, put back, two exports, one stopped: the same number.

**A3.** `an_exported_year_is_asked_first`, also if he never sorted a payment in it; after "only a try" it is not. `no_workbook_moves_an_exported_year`. `a_quiet_account_is_named`: only personal with 3 costs and a missing March; without a cost nothing; without an answer its missing days.

**A4.** `every_piece_is_in_it_once` and `the_same_as_asking_one_by_one` (`on_paper`, `trace`, `history`), over seeded houses. `papers_of_a_year`: days that touch it, a payment of it on a paper of another year, each kind of undated file, each kind that never goes in. `each_open_item_has_its_words`: one case for each line of 7.1, each `Why` of section 4, and each name a refusal can have; a new kind of `Open`, `Place` or `Why` does not compile without a line. In the app: `groups_say_what_documents_says`.

**A5.** `the_export_equals_the_ledger`, a property over 300 households with splits, refunds, fees, twins and moved money: the checks of 7.2. `every_number_has_a_source` (G5): each `From` is followed to a region whose text reads back as the value, to an answer with a reason, or to such a sum. `a_split_shows_whole_share_and_result`, also over two categories. `only_sums_names_no_shop`: no shop of an unsorted payment is anywhere in the workbook. `an_unread_paper_has_no_name_in_the_workbook`. `what_changed_is_read_from_what_was_stored`: a real plan is stored through `Decision::Export`, records reopened, one payment sorted: the sentence of 7.3 with both figures; nothing sorted: "No figure has changed"; first export: none.

*For A5, from the review of A4:* `plan()` is a fault (`export_fault`) when `rows.for_year` is not `asked.year`, and when a paper of the workbook has no number (`YearPaper.number`, `Piece.on`): never "P" and never an empty cell. `Piece.answer` is the answer a piece rests on (`From::Answer`); `Year.on_the_way` has no pieces, so its trace is `From::Pieces` of the charges that are on the way. Read the comment of `QuietGap.whose_open`, not a name. `PastExport.day` is `None` where the records say none: no sentence of 7.3 then names a day. `rows.ends` are those of accounts used for the business; the lists of the others are in their `QuietGap`.

**A6.** `prove_sees_a_wrong_cell`: one changed cent, a missing row, a formula for a text, a sheet without the mark. `the_reader_finds_the_payments_again`, as section 11. `one_payment_alone_is_no_fault`. `harvest-cli export --year Y --papers DIR --out DIR --now SECONDS` files the papers into records of its own, as `effort` does, prints counts only, and gives the same bytes twice; it refuses an `--out` that is not empty or lies in a git folder. (`past-check` of `W2-workbooks` Task 7 has the longer rules; whichever comes second takes them from the first.) `harvest-cli book-totals FILE` prints the total cells of a file with the mark, and refuses any other.

**A7.** `the_bytes_are_his`: hashes of 200 papers. `names_are_safe`, one case for each rule of 5.3, among them two files of one name, `CON.pdf`, 300 characters with letters of 4 bytes, `invoice.pdf.exe`. `a_lost_paper_is_named_not_fatal`. `stop_leaves_nothing`. `a_full_disk` after each piece. `one_paper_at_a_time`, by a `Papers` that counts what is alive.

**A8.** `a_real_plan_goes_through_both_writers`: records, plan, workbook and packet; every "P12" of the workbook is a file of the zip. `a_crash_at_each_step`: one named case for each of the six, also with another folder chosen since: no part, no half file with a good name, no stored export without its files. `an_old_export_keeps_its_bytes`. `two_on_one_day`. `the_default_folder_is_checked_too`: the inbox is Documents. `folders_refuse_each_other`, in every pair and through a link. `documents_in_onedrive`. `a_click_waits_for_no_paper`: a payment sorted during the packet is stored at once and is not in the export. `an_update_is_put_off`. What Windows alone can say (free space, a rename refused) goes through a small trait, so that each answer has a test on both systems.

**A8, the order of an export, from the review of A4.** In one job on the records' thread: (1) `export_rows`, then `export::seen(&rows)`, and compare it with the token the page sent (`seen`): different, `export_moved`, nothing is written; (2) `numbers_change` for the papers of the plan, committed; (3) `export_rows` again, then `plan`, then the writers. Nothing else may be committed between (1) and (3). The token never holds a paper number, so the first export of a paper is not "moved" by the numbers it is about to get. `export_look` does not give out the numbers that will be taken: another export of another year could take them first. `export_start` does not store a number before it has compared the token.

**A9.** Every row of the two tables of section 9 is drawn from `export.json`, with its words, its buttons and what they send. The number of unsorted payments and the tick are in view before the click, at 1100 and 1024 by 700. The dialog keeps "For your accountant" and "For you to keep" apart. The bar never goes back; steps are said once; focus as described. Nothing of stage B is on the screen but the one sentence about the layout and the one about a packet to send.

*For A10, from the review of A4:* `Model::waiting_documents` (`model/books.rs`) leaves `own-export` out as it leaves `past-workbook` and `blank-workbook` out, or every export he drops back into the inbox is "1 file was not read by HARVEST." on the next one.

**A10.** Each line of the table in 6.3, each wall alone; a file made of one copied tab; the index; the workbook after LibreOffice has saved it again (made once by hand from invented data, in `fixtures/synthetic/`).

**B1.** `each_part_of_a_layout_is_found`, for every shape, trait and total place of the generator. `sheets_with_one_row_of_headings_help_each_other`. `the_overview_is_known_by_its_totals`: links and typed; two equal totals leave the cell empty; **a lone number that equals a total stays empty**; 2 such numbers make no overview. `words_decide_nothing`, a property. `nothing_of_last_year_comes_along`: a word planted in every cell that is not taken over. Every test of `book.rs` untouched.

**B2.** `an_overview_total_is_never_too_low`: a category new this year, one renamed, one that was zero last year, one linked twice, two sheets of one category: no number in the cell, and the words. `each_category_finds_its_place`, one case for each line of 2.4. `total_cells_stay` (G11): the same cell above; the same below, moved only with more lines. The property of A5 over each layout.

**B3.** `which_layout`: the newest earlier year; one of the same year is not proposed; none; a pick, its undo, another year unchanged; a workbook that cannot be opened. **B4.** `a_name_with_another_year_is_left_out`, two years in a name are not; his tick wins and holds. **B5.** `the_copy_lacks_exactly_what_it_says`; `no_name_of_a_left_out_paper_reaches_drive`: every byte of both files is searched, unpacked, for the name; a mark set after the export; ticks and the Drive tick are off after a restart. **B6.** A year without a list; two fitting lines propose none; nothing unsaved goes in; the three answers about the own return.

### Speed
Hosted Windows runner, release build, 95th percentile, 12,000 payments in one year, 600 papers of 600 MB together. A11 measures and reports; from B7 on a missed budget is: stop and report.

| What | Budget |
|---|---|
| `export_look`; the plan on the records' thread | 1.5 s; 1 s, the longest a click waits |
| Workbook written; read back | 3 s; 3 s |
| Packet written and checked; **Stop** until "Stopped" | 60 s; 1 s |
| Memory above what the open app has | 250 MB for the workbook; the largest paper and 60 MB for the packet |

### Smoke test, on the installed Windows app (after E10)
- **E11** The invented family: export 2025 with open items. Both files are in the folder under their names, and the dialog names the open ones. **Open folder** really opens that folder in Explorer, also where the folder's name holds a comma and a space (the path is given without `\\?\` and in quotes), and also with the folder on a stick that is then pulled during E15: the note stays, and the next start deals with the part.
- **E12** `harvest-cli book-totals` on the runner: each category's total equals, to the cent, the figure Overview shows for it.
- **E13** Export again: two more files, the first two unchanged, "No figure has changed". Sort one payment, export: the category is named with both figures.
- **E14** Drop the workbook, the zip and the whole unpacked packet into the inbox: no figure moves, no new paper, each has its words of 6.3.
- **E15** Stop in the middle of the packet: the folder is as before.
- **By hand**, at the end of each stage: the workbook in Excel, LibreOffice and Google Sheets: no warning, no repair, the same totals after a forced recalculation, text beginning with `=` still text. The zip unpacked with Windows Explorer; once one over 4 GB. (B) With Google's own app one copy arrives in Drive (G11), and nothing is taken in.
- **On the maintainer's Mac**, `#[ignore]` (B): G11 and G2b against the private acceptance file. Counts only.

```
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p harvest-core -p harvest-cli -p harvest-app
cargo test --locked --release -p harvest-core --test export_speed -- --ignored --nocapture
npm --prefix app run check && npm --prefix app run build && npm --prefix app run test
bash tools/network_crates.sh && python3 tools/privacy_guard.py --all --require-denylist
```

## 13. Still open
Nothing here stops stage A.

| # | Who, by when | Question | Recommendation |
|---|---|---|---|
| 1 | Elliott, before Task B2 | Two working assumptions, unless overruled: "Start here" stands before his own first tab, so G11 reads "his tabs, in his order, after Start here"; and each payment stands once, on its category's sheet, so a past workbook's list with a column for each category stays empty | Keep both. If his accountant misses such a list, it can be filled later |
| 2 | Owner, before Task B5 | Should "papers to send" also be made on the PC, for mailing, without Drive? | Yes, with the same ticks. Else he may mail the complete one |
| 3 | Owner, on the screen of stage A | Are the statements of cards that are only personal of any use to his accountant? | No: only in his own packet, and in the one to send if he ticks them |
| 4 | Elliott, before Task B6 is merged | Compare the lists of tax-form lines with the published forms | One sitting for each form and year. Without it B6 ships without the lists, and the choice says so |

## 14. Room left, what was tried, risks
**Room left.** *Tax forms:* a sheet of confirmed boxes, their folders, a W-9 known by its reader and not by his mark, one more `OpenItem`. *Receipts:* a second paper in *Paper*, and entries without a payment, marked so (behaviour 11); `From` and `PlanPaper` allow both. *Reports:* mileage, totals for each contractor and donations as sheets behind his. *Later:* filling a list by columns; which payments changed since the last export; closing a year; colours and widths of his workbook; learning from an export after "Start over" (the export is not asked about after one: `W3-help` 4.1).

**Tried 2026-12-24.** A draft made by the Python sister of the chosen crate, with 12,000 invented payments, a link to a sheet with `&` in its name, and texts beginning with `=`, `+`, `-` and `@`: LibreOffice opened it, showed the stored total and kept every such text as text. The drift of section 3 was measured there. The crate's source was searched for `unsafe` and network calls, with none found. **Not tried:** the crate itself, Excel, Google Sheets, any speed, and whether 2.3 and 2.5 find enough of a real workbook to be of use; B1 answers that before B2 is built.

**Risks**
- *He mails the complete packet.* Its name, the dialog and the first sheet speak against it; nothing can stop it. Until B5 there is no packet made for sending.
- *The overview is his own thinking.* HARVEST fills only what it can prove. Often that will be few cells and no grand total. "Start here" has every total.
- *A W-9 among files HARVEST did not read.* Nothing can tell him which one it is, so none goes to Drive by itself, and the text says why.
- *An account he never gave to HARVEST* cannot be named as missing. The list of accounts lets his accountant see it.
- *He sorts on after the export and sends the old file.* The names carry the day, and the screen says what has changed since.
- *The mark can be removed* by somebody who rebuilds the file. Then it is a past workbook like any other, brings labels only, and never an amount.
