# W3-forms: Tax forms and Reports

Plan: `docs/plan/PLAN.md` D2, D3, D6, D10, D17, section 4 (behaviours 5, 8, 11 to 14), gates G5, G7, G10, section 11. Builds on `W0-reader`, `W0-model`, `W2-filing`, `W1-intake`, `W3-screens` (sections 1, 5, 6, 8, 11, 13) and `W3-export` (5.2 to 5.4, 7.1, 7.3, 14). Written 2026-12-25 by reading `main` at e807f74; nothing was run. This file is public: every name and amount in it is invented, and nothing here says what the owner's papers hold or lack.

**Goal.** *Tax forms:* the figures printed on his yearly forms stand in his accountant's workbook, each looked at by him beside its page, next to what his own payments say. *Reports:* sums of his payments that Overview does not give, each opening the payments behind it.

**What it cannot do.** It does not say which form is right, what is taxable, what may be deducted or whom he must send a form. A form never changes a total. It cannot know a form he never gave it.

**Three stages.**

| Stage | He has | When |
|---|---|---|
| **Before** | Both screens say what is true today; one dead end on Overview is opened; one privacy hole is closed. No new record is stored | before his first real papers (F1) |
| **A** | He says what a paper is and types the few figures of a form beside its page. Reports. Both in the export | the first update, about two weeks later |
| **B** | HARVEST knows a form by its printed number and year, finds the figures, marks them on the page and proposes them | a later update |

**Why typing comes before reading.** A year has a handful of forms with one to three figures each: a few minutes. Typing also works for a scan or a photo, which no reader here can read. A reader has to cope with every issuer's own layout, and a wrong figure that already stands there is confirmed more easily than typed. So A gives nearly all of the worth with little of the risk, and B adds to it without changing a record of A.

**Words.** Those of `W3-screens` and `W3-export`. New: "form"; "figure" for a box of a form that HARVEST keeps; "payer" for who paid him. Never "1099 income", "deductible", "reportable", "must".

## 1. What is there today (checked in the code)

| Paper | Today |
|---|---|
| Any PDF that is no statement: a form, a bill | `read::read` answers `UnknownLayout`. Kept; "Stored"; the text is "HARVEST does not know this kind of file." No form is known by name anywhere |
| A scanned PDF | `Engine::pages` answers `NoText` or `HiddenText`: the same words. `Engine::picture` can still draw it, and `page_image` hands it to the page |
| A photo | `kind::of` says `Later`; `State::Waiting`. It cannot be drawn: `Intake::page_image` takes PDFs only |
| All of these, for the year | `Model::waiting_documents` names them, `Ledger::complete` puts each in **every** year as `Open::Document`, and so `papers` and `sorted` are false for ever |
| In the export | "Not read by HARVEST": in the complete packet, without a name in the workbook |
| The screens Tax forms and Reports | `NotReady`: "This screen is not ready yet." |

**Two faults, both for stage Before.**
1. *A dead end.* One form or photo is enough, and no year can ever be "sorted". Overview then says "No question is left. What 2025 still waits for is under Needs your attention.", with the button **Add documents**; there stands "A file has not been read yet, or could not be."; Documents says to do "Nothing". "Stop counting" is offered only for a file that counts (`inForce` in `Documents.tsx`), so there is no way out.
2. *A tax number passes.* `cut::long_numbers` cuts 7 digits in a row, or groups of 4 to 6. A social security number, `000-12-3456`, is groups of 3, 2 and 4, so it stays whole in a file's name, a payee, a reason or a payment's text, on the screen and in the workbook. `pictures::cut`, a second rule of the same kind, lets it pass in a table's cells too.

## 2. Settled here, with the reason

| Choice | Why |
|---|---|
| A form's figure stands beside the totals and never in them | The payments are in the totals already. Adding the form would count the same money twice (behaviour 13) |
| A figure counts only when he has typed or confirmed it; until then the cell is empty and says so | D3. An empty cell is asked about, a wrong one is believed |
| He says what a paper is: one answer for all kinds of paper, `h:PaperIs` | It ends the dead end, names the W-9s, gives the year, and takes the place of `h:PaperYear` and `h:Sensitive`, planned in `W3-export` 7.3 and not built. Three answers to one question would contradict each other |
| Such a paper does not stop a year from being done | A tax form or a bill has no payments that are missing from a total |
| His word on the kind and year stands above the reader's. That a file is a *statement* is decided by proof alone: if a later reader proves one, it counts, and he is told as in `W3-screens` 5.3 | His slip must not hide a statement |
| Only the figures of section 3. Names, addresses and numbers on a form are not read, not stored and not asked for | What is not read cannot leak. Who a form is from he picks from his own payments |
| No threshold is printed ("paid over ...") | It would be advice. Which limit holds depends on the year, on how he paid and on what kind of company was paid. The report says who was paid, how much and through which account: the facts his accountant decides on |
| No mileage | Section 5.3 |
| Reports are not printed or saved | The workbook has a sheet for each category with every payment. A second paper with sums can disagree with the one his accountant holds |
| No form is "expected" because one came last year (as in the design) | HARVEST has no record of last year's forms at first, and "not received" would look like a fact |

## 3. The forms

### 3.1 Kinds and figures

| Word stored | He reads | Figures (box) |
|---|---|---|
| `1099-k` | 1099-K, from a payment app or booking site | Gross amount (1a); Federal tax withheld (4) |
| `1099-int` | 1099-INT, interest from a bank | Interest income (1); Federal tax withheld (4) |
| `1099-nec` | 1099-NEC, paid to you for work | Nonemployee compensation (1); Federal tax withheld (4) |
| `1099-misc` | 1099-MISC, rent and other payments to you | Rents (1); Other income (3); Federal tax withheld (4) |
| `1098` | 1098, mortgage interest | Mortgage interest received (1); Mortgage insurance premiums (5) |
| `property-tax` | Property tax bill | none: the payment counts from the statement. The bill has no standard form |
| `other-form` | Another tax form (W-2, K-1, 1099-B, ...) | none: "Your accountant takes the figures from the form." |
| `w-9` | W-9, or another paper that shows somebody's tax number | none, ever |
| `no-statement` | A receipt, a bill or something else | none |

The box numbers are written from memory. **The maintainer compares this table with the published forms before F2 is merged,** for each year in the records; a box that has moved gets its own line for that year. A figure is money of zero or more. For every form he reads: "HARVEST keeps only these figures. Everything else is on the form, and your accountant gets the form."

D3 says that every form type is recognised and its boxes are read. This table is the narrower first version: personal forms are kept, named and sent along without figures.

### 3.2 What he does (stage A)
1. **What is this paper?** In Documents, on a file of the group "not read" (`export::group_of`), and on the screen Tax forms: the kinds of 3.1, and for all but the last two **Which tax year?** (the newest year that is over stands first; nothing is chosen for him). In Documents he can tick several files and say it once: one click, one undo.
2. **Who is it from?** For the five forms with figures: a list of payers (for a 1098: of shops and persons paid) from the groups of section 5, and "Somebody else, or I do not know". For a W-9: whom he paid. What is stored is a payment (`h:with`), and the group follows from it, as with rules; so no name is typed or stored twice.
3. **The figures.** The page at the left, as in Transaction detail (`Page.tsx`); at the right a field for each figure and "This box is empty on the form". **Save** stores what is filled in.

Two forms from one payer in one year may be a corrected copy. HARVEST says so, and he decides: "You have another 1099-K from STAYFINDER for 2025. If this one is marked Corrected, say of the older one that it is **not counted any more**." That is the kind `replaced`, offered only there: the paper stays in the packet, its figures leave the workbook.

### 3.3 What the form says and what the payments say
For a 1099-K and a 1098 with a payer and the first figure saved; for the others the two figures stand without a comment. His side is the sum of the pieces of that payer in the year on income categories (for a 1098: on cost categories), and apart from it what is not sorted. The core makes both.

| Case | He reads |
|---|---|
| 1099-K, form higher | "The form says $46,230.00. Your payments from STAYFINDER sorted as income are $41,607.00. The form is $4,623.00 higher. **That is usual.** The form counts what guests paid, before the site took its fees and gave money back, and it counts by the day they paid. Your statements show what reached you. HARVEST does not add the form to your income. Your accountant sees both figures." |
| 1099-K, equal | "The form and your payments from STAYFINDER are the same: $46,230.00." |
| 1099-K, payments higher | "Your payments from STAYFINDER are $310.00 higher than the form. Some may not belong on this form, or may be sorted in the wrong place. **Look at them**" |
| 1098 | "The form says $6,120.00 of interest. Your payments to this lender sorted as costs are $14,400.00. A payment to a lender usually also pays back part of the loan, and sometimes taxes and insurance. HARVEST cannot split it. Your accountant sees both figures." |
| Something of that payer is not sorted | then also: "3 more payments of $1,200.00 are not sorted yet." **Sort them** |
| No payer chosen | "Say who the form is from, and HARVEST shows your own payments beside it." |

HARVEST never calls the difference "fees": it does not know it. It proposes no booking for it.

### 3.4 Knowing a form by itself (stage B)
`read::form::read(&[Page])` runs only after `read::read` said `UnknownLayout`.

- **The number.** On one page: the word "Form" with the number of 3.1 beside it, or the number as a word of its own in the largest letters of the page; **and** the OMB number that belongs to this form. Both must agree. Other forms named in running text (the instructions on the back name many) decide nothing. Two kinds in one file, as in a bank's yearly bundle: "Several forms", and he says which.
- **The year** comes only from the words "calendar year" with a year beside or below them, or from a year printed alone at the title. **"Rev. January 2024" is the edition of the form, never its year.** A form printed "20" with a gap and "25" is read as one. None or two years: he is asked. A W-9 has no year.
- **A figure:** the box number followed by at least two of the words of its label; then exactly one amount below or right of it, before the next box. None, two, or two copies on the page that differ: no proposal, the field is empty, he types. For a 1099-K the twelve months (5a to 5l), if all are found, must add up to 1a; if they do not, 1a is not proposed.
- **Fields of a fillable PDF.** `page.text()` reads the page, not what stands in form fields, while the picture shows them. So such a figure is not proposed, he sees it on the page and types it.
- A proposal is never stored as his: the field shows it with "Read from the form. Compare it with the marked place.", and each figure has its own **Confirm**. There is no "Confirm all".
- Scans and photos stay as in stage A until there is a reader of pictures (OCR). Its figures would be proposals of the same kind, no more.

### 3.5 Tax numbers
- The reader has no field for a number, a name or an address, and gives none in an error, a log or `Debug`. Page text of a refused file is dropped, as today.
- `cut::long_numbers` also cuts three groups of 3, 2 and 4 digits that are parted by one mark each (`-`, a space, `\u{2010}` to `\u{2015}`) and have no digit beside them, to "…" and the last four. `pictures::cut` goes, and calls it: `W3-export` section 3 wanted "one rule" and there are two.
- The page picture shows whatever is printed on it. For a W-9 it is drawn only after **Show the page**, and dropped when he leaves it.
- *In the workbook* a `w-9` has no file name, nor has any file not read (as today). *In the packet* it lies in `Other people's tax numbers`; the other kinds of form in `Tax forms`.
- *In the packet to send and the Drive copy* (`W3-export` 5.4, stage B there) **every tax form is left out unless he ticks it** (behaviour 14), as two groups with a tick each: "your 6 tax forms" and "3 papers that show other people's tax numbers". Files nobody has named stay a third group.

## 4. The screen Tax forms
The approved layout: the table of forms on top; below it the page at the left and the figures at the right. "Received" becomes "Added". No row for a form that is only expected.

| State | He reads | Buttons |
|---|---|---|
| **Before** | "**HARVEST does not read tax forms yet.** That comes with a later update. Add your forms under Documents all the same, as a PDF if you can choose. HARVEST keeps them safely, and you will not have to add them again. Nothing printed on them is in any total. Until then your accountant takes the figures from the forms themselves." Once Export is in the app: "Your export puts the forms in the packet of papers." | Open Documents |
| No forms (A) | "No tax form of 2025 yet. When one comes, add it under Documents and say there what it is." | Add documents |
| Files nobody has named | above the table: "23 files were not read. Is one of them a tax form?" | **Show them** |
| Table | Form; From; Added; Status; Figures. Status: "To fill in", "Done", "Kept" (no figures), "Not counted any more". Figures: "2 of 2 done", "HARVEST keeps no figures of this form" | a row opens it |
| Head | "4 of 6 forms done" | |
| Form open | "Form page", "{file}, page 1 of 2"; right: "What is it", "Tax year", "From", each with **Change**; then the figures | Next page / Larger / Smaller |
| A figure, A | "Gross amount, box 1a", a field, "This box is empty on the form" | **Save** |
| A figure, B, proposed | the amount and "Read from the form. Compare it with the marked place." | **Confirm** / **Correct** |
| Not found, B | "HARVEST could not find this box. Please type it from the page." | **Save** |
| Saved | "$46,230.00. You typed this from the form on Feb 3, 2026." / "You confirmed this ..." / "Empty on the form" | **Change** / **Undo** |
| Typed other than proposed (B) | "HARVEST read $46,280.00 at the marked place. You are recording $46,230.00." | **Save** / Back |
| Not an amount | "Enter the amount as a number, like 5816.00." | |
| A photo | "HARVEST cannot show photos yet. Type the figures from the paper, or add the form as a PDF." | |
| Locked, damaged, copy missing | the words of `messages.ts` for that file; the fields stay usable | |
| W-9 open | "This paper shows somebody's tax number. HARVEST does not read it." and "Paid by you in 2025: J. ROWE, 6 payments, $1,080.00" | **Show the page** / Change |
| The comparison | under the figures, 3.3 | **Look at them** / **Sort them** |

*Documents,* the panel of a file not read. **Before:** "Stored safely. HARVEST could not read it as a statement." and "Nothing to do, if it is a receipt, a bill or a tax form: HARVEST keeps it. If it is a statement, download it again from your bank and add that." **A** adds "What is this paper?" with **Save**. Ticks above the list: "Say what these 12 files are". The note: "12 files: a receipt, a bill or something else." with **Undo**. Status then: "Tax form", "Paper with a tax number", "Kept".

*Overview.* **Before,** if the open items of the year are only files not read (each `Open::Document` whose row in Documents has the code `later`, `not_readable` or `export`): "**Everything HARVEST could read of 2025 is sorted.** 23 files are kept but were not read. If one of them is a statement, its payments are missing here." with **Look at these files** (Documents), and no **Add documents**. If anything else is open, the text of today. Under "Needs your attention": "23 files were not read." in place of "A file has not been read yet, or could not be." Step 3 keeps "Comes with a later update", and its note becomes "Add the forms under Documents. HARVEST keeps them." **A:** step 3 "4 of 6 forms done" and **Open Tax forms**; the panel "Tax forms and schedules" lists them, at most eight.

*Keyboard and reading aloud:* `W3-screens` section 10. The mark of a figure has an outline and the pointer "Box 1a". At 1024 the page stands under the figures. What he typed is kept in `kept.ts` until it is saved.

## 5. Reports

### 5.1 What Overview has already
Costs by category and income by category, each with its sum and a way into Transactions, and all that is missing. Reports does not repeat them. It gives what is not there: *when* and *who*.

| Tab | Lines | Columns |
|---|---|---|
| **Costs by month** | each cost category; last "All costs", equal to `Totals.expenses` | Jan to Dec, Year |
| **Who paid you** | each payer with money on an income category; last "All income", equal to `Totals.income` | Payer, Payments, First and last day, Amount, On a form |
| **Who you paid** | each shop or person with money on a cost category; a list on top: "All categories" or one of them; last the sum, equal to that category's | Shop or person, Payments, Paid with, Amount, W-9 |

- *Contractors* is "Who you paid" with his category for them chosen: HARVEST cannot know which one that is, and he keeps the choice for the next time. "W-9" says "P14" if he has said so of a paper (3.2), else nothing; the foot then says "HARVEST has a W-9 for 1 of 2." It never says "missing" or "you need".
- *Donations* are a category "Only for my own overview". They stand on Overview under "Not in these totals". No list of their own.
- *On a form:* "1099-K", if a form names this payer.
- A payer or shop is one **merchant** of the ledger (`Ledger.merchants`): names he joined are one line. A check goes by the payee he typed, capitals and spaces aside. No name: one line "No name on the statement".
- A piece counts in the month of its day in force. Money back is taken off where it came back; a cell below zero reads "$12.00 back". An empty cell is empty, not 0.00.
- No chart. Twelve figures in a row are read as fast, and a share of costs has no use for his accountant.

### 5.2 The way to the payments
A line or cell opens Transactions with exactly its payments. The page keeps only the *key* of the line (`tx.behind`, for example `costs|<category>|3`); `report_behind` gives the ids. Above the list stands: "**Supplies, March 2025: $612.40 in 14 payments.** Part of a payment that was split may belong elsewhere." (the second sentence only if one is split) and **Show all payments**. The sum is the core's; the page adds nothing. The other filters work inside the list. If an answer has emptied the line since: "Nothing is left in this line. Something was sorted in another way."

### 5.3 Mileage: left out
Behaviour 13 and the design work out miles from filed purchases, one trip for each shop and day, with distances he types. A statement shows that a shop was *paid*: often on a later day, online, or on the way to somewhere else. That is no proof that he drove. A total of miles would be a guess that looks like a record. HARVEST gives none. Question 2 asks how he does it today.

### 5.4 States

| State | He reads | Buttons |
|---|---|---|
| **Before** | "**The reports come with a later update.** Overview has your income and your costs by category today, and each opens its payments." | Open Overview |
| Nothing sorted | "No payment of 2025 is sorted yet, so there is nothing to add up." | Start sorting |
| Something is open | above the table: "139 payments are not sorted: $8,210.00 paid out, $310.00 received. They are in none of these lines." | Sort them |
| Statements missing | "Some statements of 2025 are missing. Overview lists them." | Open Overview |

## 6. What the accountant gets (stage A)
- **A sheet "Tax forms"** behind "Not sorted", only if the year has a form: Form, From, Box, What it is, Amount, How it came here, Paper, Where. *How:* "Typed by the owner from the form" / (B) "Read by HARVEST, confirmed by the owner" / "Read as 46,280.00, corrected by the owner" / "Empty on the form" / "Not filled in: see the form". No sum and no link into the totals.
- Below it for each 1099-K and 1098 with a payer the two figures: "Payments of STAYFINDER in this workbook: $41,607.00. A form usually counts before fees and refunds." On top one sentence: "These figures are printed on forms. They are not added to any total of this workbook."
- *What is open* (`export::open_items`): "2 tax forms have figures that are not filled in." It counts as open. The line of 7.1 there becomes "Not in this workbook yet: receipts and mileage."
- A paper he named is no longer "not read by HARVEST": it leaves that line and that folder, stands on "Papers" as "1099-K for 2025, named by the owner", and goes only into the packet of its year. A W-9, and any paper without a year, goes into every year's.
- A figure saved after an export: "Changed since your export", through one more kind of figure in `h:Figure` (`form`, count and sum of the first figures).

## 7. Records
All in `g/shared`, additive, each an answer that one Undo takes back. The latest counts.

| Term | Properties | Says |
|---|---|---|
| `h:PaperIs`, about a document | `h:paperKind` (a word of 3.1, or `replaced`), `h:year` (0 or 1), `h:with` (0 or 1: a payment) | 3.2 |
| `h:BoxSaid`, about a document | `h:paperKind`, `h:box`, `h:amount` (0 or 1; none: empty on the form) | a figure. It counts only while the paper is of that kind |
| (B) on a reading refused as `tax-form` | `h:paperKind`, `h:year`; `h:Value` nodes with `h:box`, amount, text, region | what the reader proposes |

- **An update loses nothing.** *What he gave before* is stored unchanged. `unread` (`intake/read.rs`) takes up every PDF read by an older `read::VERSION`, so B raises it by one and the forms already there are read; statements are read again too, and his answers survive that (behaviour 6). *Terms:* if a release has gone out, they come `since` the next `MODEL_VERSION`, and the first use raises the number in the records (`Model::versioned`). An older HARVEST then does not open them (`OpenError::Newer`); updates go forward only, with a backup before each (D17).
- `waiting_documents` leaves out a document with a `PaperIs` in force and, from B on, the refusal `tax-form`.
- Answers about papers move no figure of a year, so 5.1 of `W3-screens` never asks (`figures` in `change.rs` passes over `What::Complete`).
- **The trace (G5).** A typed figure is an entry of his: the answer, the paper, no place. A confirmed one has the place too, and its text must read back as the value.

## 8. Interfaces
```rust
// crates/core/src/file/report.rs            pure, from Ledger; the page and the forms use the same groups
pub struct Cell { pub count: u32, pub sum: Money }
pub struct Report { pub months: Vec<(CategoryId, [Cell; 12], Cell)>, pub payers: Vec<Who>, pub paid: Vec<Who> }
pub struct Who { pub key: TransactionId, pub name: String, pub first: Date, pub last: Date, pub accounts: Vec<AccountId>, pub by: Vec<(CategoryId, Cell)>, pub all: Cell }  // key: its newest payment
impl Ledger { pub fn report(&self, y: i32, kind_of: impl Fn(&CategoryId) -> CategoryKind) -> Result<Report, QueryError>;
              pub fn behind_line(&self, y: i32, line: &Line, kind_of: impl Fn(&CategoryId) -> CategoryKind) -> Result<(Cell, Vec<TransactionId>), QueryError>; }
// crates/core/src/model/papers.rs
pub enum PaperKind { K1099, Int1099, Nec1099, Misc1099, F1098, PropertyTax, OtherForm, W9, NoStatement, Replaced }   // word(), figures() -> &[BoxOf { number, label }]
pub struct FormRow { pub document: DocumentId, pub kind: PaperKind, pub year: Option<i32>, pub with: Option<TransactionId>, pub said: BTreeMap<&'static str, Option<Money>>, pub read: Vec<Proposed> }
impl Model { pub fn forms(&self) -> Result<Vec<FormRow>, QueryError>; }          // Debug of all these prints counts only
// Decision gains PaperIs { documents, kind, year, with } and BoxSaid { document, box_, amount }
// crates/core/src/read/form/ (B)
pub fn read(pages: &[Page]) -> Result<Form, NoForm>;    pub struct Form { pub kind: PaperKind, pub year: Option<i32>, pub boxes: Vec<(&'static str, Traced<Money>)> }
```
```ts
report({ year }): Read<ReportView>;  report_behind({ year, line }): Read<{ count: number; sum: string; charges: string[] }>
forms({ year }): Read<FormsView>      // forms, unnamed (number of files), compare: { form, paid, open } in core figures
paper_is({ documents, kind, year, with, on }): Filed;   box_said({ document, box, amount | null, on }): Filed
```
Into `CHANGING` of `updates_app.rs`: `paper_is`, `box_said`. Into `HARMLESS`: the others. The page picture is `page_image`, unchanged. Refusals: `not_there`, `bad_amount`, `not_that_kind` (the paper is a statement that counts, or its kind has no such box: "This changed while you were looking. Please look again.").

## 9. When something goes wrong

| Case | What happens |
|---|---|
| He calls a real statement "a receipt" | It stays kept. Overview no longer names it, but the missing days of its account are still open, and Documents shows "Kept" with **Change** |
| He takes the wrong year | The form stands in the other year; the note says "Added to the tax forms of 2024." |
| The payment that names the payer is gone (its file was taken out) | "From" is empty again, the figures stay, the comparison asks who it is from |
| Two files hold one form (a photo and a PDF) | The sentence of 3.2. Nothing is added up over forms, so nothing counts twice |
| B proposes another figure than he typed in A | His stays. "HARVEST reads $46,280.00 at the marked place." with **Change** |

## 10. Tasks
Each is one builder, one sitting, one branch from `main`, with an independent review. Tests first, seen to fail on their assertion; 95% of lines of new files. `core/` is `crates/core/src/`, `tauri/` is `app/src-tauri/src/`, `page/` is `app/src/`. Forms for tests come from the seeded generator only, drawn by us with invented payers and numbers beginning with `000`; no published form is copied into the repository.

| # | Stage | Task | Size | Files | Needs |
|---|---|---|---|---|---|
| **F1** | **Before** | True words, the way out on Overview, the cut of tax numbers | S | `core/cut.rs`, `tauri/intake/pictures.rs`, `page/screens/{NotReady,Overview,Documents}.tsx`, `overviewWords.ts`, `messages.ts`, tests | pull request 65 merged |
| **R1** | A | The sums and what is behind them; commands | M | new `core/file/report.rs`, `core/file/{mod,ledger}.rs`, `tauri/filing/views.rs`, `filing_commands.rs`, `main.rs`, `updates_app.rs`, new `page/reportIpc.ts`, `contract/report.json` | nothing |
| **R2** | A | The screen Reports; `tx.behind` in Transactions | M | new `page/screens/reports/*`, `page/screens/transactions/{filters,Transactions}`, `App.tsx` | R1, F1 |
| **F2** | A | The answers: `PaperIs`, `BoxSaid`, undo, `waiting_documents`; the lines of `W3-export` 5.4 and 7.3 that they replace | M | new `core/model/papers.rs`, `core/model/{vocab,answer,said,books,build}.rs`, `ontology/*.ttl`, `docs/specs/W3-export.md` | the box table checked |
| **F3** | A | Commands: list, compare, say | S | new `tauri/filing/forms.rs`, `tauri/filing/{call,change}.rs`, `filing_commands.rs`, `main.rs`, `updates_app.rs`, `contract/forms.json`, `page/formsIpc.ts` | F2, R1 |
| **F4** | A | The screen Tax forms; "What is this paper?" in Documents; Overview step 3 | L | new `page/screens/forms/*`, `Documents.tsx`, `Overview.tsx`, `App.tsx`, `kept.ts` | F3, R2 |
| **F5** | A | Sheet, open item, folders | M | `core/export/{mod,open,plan,packet,prove}.rs`, `core/file/ledger.rs` (`export_rows`), tests | F2, R1; `W3-export` A6, A8 |
| **F6** | A | Smoke test and speed | S | `app/smoke/walk.mjs`, `docs/measurements/forms.md` | F4, F5 |
| **F7** | B | Forms in the generator; the reader | L | new `crates/synth/src/form.rs`, new `core/read/form/*`, `core/read/mod.rs` | F2 |
| **F8** | B | Proposals: intake, records, mark on the page | M | `tauri/intake/{read,listing}.rs`, `core/model/{intake,papers}.rs`, `page/screens/forms/*` | F4, F7 |

**Order:** F1 now. Then R1 with F2; R2 with F3; F4 with F5; F6. B when A has been used on real forms.
**Side by side:** R1 with F2; R2 with F3; F4 with F5; F7 with anything. **Never side by side:** R1 with F3 (`filing_commands.rs`, `main.rs`, `updates_app.rs`); R1 with F5 (`ledger.rs`); R2 with F4 (`App.tsx`); F1 with `W3-export` A9 and A10 and with `W2-workbooks` Tasks 8 and 9 (`Overview.tsx`, `messages.ts`, `Documents.tsx`); F2 with `W3-export` B3, B4 and B6 (`model/`); F5 with its A6, A8 and B2. `W3-export` B4 shrinks to the list of papers and uses `PaperIs`.

### What each has to prove
Each line ends with what makes the test fail.

**F1.** `a_tax_number_is_cut`: `000-12-3456`, with spaces, with a long dash, inside a file's name: fails if one digit but the last four is left. `what_is_no_tax_number_stays`: a date, a telephone number, `CHECK 123 06/02`: fails if anything of them is cut. `a_table_and_a_name_are_cut_alike`: the cases of both old tests through one function; fails if `pictures.rs` has a rule of its own. *Page:* `files_not_read_do_not_say_add_documents`: a year with only such files open: fails without the new sentence, or with **Add documents**. `a_file_that_waits_for_an_answer_is_not_called_unread`: one `not_proven` among them: fails if the new sentence stands. `each_screen_says_what_is_true`: fails if "Your export puts" stands while the export screen is not in the app.

**R1.** `the_report_equals_the_totals`, over 300 households with splits, refunds, twins and moved money: fails if All costs, All income or the sum of one category differs by a cent from `Ledger::totals` and `year`. `every_cell_is_what_is_behind_it`: fails if `behind_line` gives another sum, or a payment that has no piece there. `joined_shops_are_one_line`; `a_check_goes_by_its_payee`; `money_back_lowers_its_month`: fail if it lowers the month of the purchase. `a_twin_is_in_no_line`.

**R2.** Every row of 5.4 and each tab from `report.json`; a look that fails has the words of `W3-screens` 5.2. `a_cell_opens_exactly_its_payments`: fails if one more row is shown. `the_line_is_kept_as_a_key`: fails if `remember` is sent a list of ids. The word "W-9" never stands with "missing".

**F2.** Shapes and undo, as K14 of `W2-workbooks`. `a_named_paper_ends_the_wait`: fails if `complete(2025)` still holds it, or if undo does not bring it back. `a_statement_cannot_be_named_away`: a document in force: fails if it is stored, or a total moves. `a_figure_of_another_kind_does_not_count`: 1099-K to 1099-INT and back. `no_answer_about_a_paper_moves_a_figure`: `preview` over the households: fails if any `What` but `Complete` is there. `records_without_these_terms_open`: the committed backup of `fixtures/backup-1`.

**F3.** `compare_is_the_sum_of_the_report`: fails if it differs from the line of R1. Payments higher, equal, lower; something open. `every_call_is_held_back_in_an_update`. `twelve_files_are_one_click`: fails if one undo leaves any.

**F4.** Every row of the table of section 4, with its words and what its buttons send. `nothing_is_chosen_for_him`: fails if a kind or year is set at first. `a_w9_is_drawn_only_on_a_click`: fails if `page_image` is asked before. Typed text is there after a restart; focus goes to the next figure after **Save**. `a_photo_has_its_fields`.

**F5.** `a_form_is_in_no_total`: the plan with and without forms: fails if any cell of another sheet but "Start here" and "Papers" differs. `an_open_figure_is_empty_and_said`. `a_w9_has_no_name_in_the_workbook`: every byte, unpacked, is searched. `a_named_paper_goes_into_its_year_only`. `prove` finds one changed cent on the new sheet.

**F6.** On the installed Windows app: an invented form is dropped in and named, its figure typed; it is on the sheet of the export; a cell of Reports opens its payments; after killing the app the half-typed figure is there. Speed on the hosted runner, 12,000 payments: `report` 150 ms, `forms` with 40 forms 100 ms, a click on 100 files 1 s.

**F7.** `the_edition_is_not_the_year`: "Rev. January 2024" on a form for 2025: fails with 2024. `instructions_decide_nothing`: a page that names five other forms. `one_amount_or_none`: two amounts at a box, copies that differ, months that do not add up: fails if a figure is proposed. `no_statement_is_a_form`: every fixture and 200 made statements. `a_number_never_leaves_the_reader`: a planted `000-12-3456` is searched for in `Debug`, the graph as text, every command's answer, the workbook and the log.

**F8.** `a_proposal_is_not_his`: fails if an export holds a figure he did not confirm. `the_mark_holds_the_figure`, at all four rotations. `his_figure_stays_when_the_reader_comes`: typed in A, then read by B. `forms_given_before_the_update_are_read_after_it`: fails if he has to add the file again.

The commands to run are those at the end of section 12 of `W3-export`.

## 11. What must be there first, and what can wait
**Before he uses HARVEST with his real papers: F1 only.** Both screens may say "comes with a later update" as long as they also say what happens to his forms meanwhile. His forms are kept, are in the complete packet, and touch no figure. Neither part is needed to sort payments or to export.

**Can come two weeks later without loss:** all the rest. Reports stores nothing. The answers of stage A are new and rest on documents stored today. Files he adds now are the same bytes then, and need not be added again.

**Until then two things are weaker, and are said:** the first sheet has the line "Not in this workbook yet: figures from tax forms, receipts and mileage."; and a W-9 cannot be told from other files not read, so the last dialog of the export (`W3-export` section 9, not built yet) is to say of the packet "Do not send it as it is."

## 12. Decisions left

| # | Who, by when | Question | Recommendation |
|---|---|---|---|
| 1 | The maintainer, before the first release | D3 puts the reading of forms into v0.1. May the first version go out with F1 alone, typing in the next update and reading after it? | Yes. His accountant has the forms themselves; a hurried reader could put a wrong figure in front of both |
| 2 | The owner, before mileage is taken up | Does he give his accountant miles today, and from what: a notebook, an app, a guess? | Leave it out. If he keeps a notebook, HARVEST can take its yearly figure as an entry of his with a reason |
| 3 | The maintainer, before F2 is merged | Compare the box numbers and words of 3.1 with the published forms, for each year in the records | One sitting. Without it F2 is not merged |
| 4 | The owner, with stage A | Does his accountant want the 1099-K as income with the site's fees as a cost, or only what reached him? | HARVEST books nothing by itself. It shows both figures; if the accountant wants the first, a later entry of his can say so (behaviour 11) |

## 13. Left out, and when it is picked up

| Left out | Picked up |
|---|---|
| Figures of W-2, K-1, 1099-B and others; the total of a property tax bill | when his accountant asks for one: a line in the table of 3.1 |
| Scans and photos read by themselves; showing a photo | with the reader of pictures |
| Mileage | after question 2 |
| Receipts: naming the shop, joining a payment | their own spec; `no-statement` does not stand in its way |
| "Expected: the 1099-K has not come yet" | after a full year of forms in the records |

## 14. Risks
- *He types a wrong figure.* It stands in no total, the page is beside it, and for a 1099-K and a 1098 his payments stand under it. The accountant has the form.
- *He never names his files.* Then all is as in stage Before: kept, sent along, said on the first sheet.
- *"That is usual" may calm him when a payout is missing.* So the figure of the difference always stands first, and missing statements are named on Overview apart from it.
- *The payer's name on a bank statement* may be that of a processor who pays for several sites. The group is then too large; "Look at them" shows it.
- *Nothing here was run.* That a form field shows in the picture and not in the text is read from the code of `pdf.rs` and `pdfium-render`; F7 proves it first. What the issuers' own layouts look like nobody has measured; B starts with counting, on the maintainer's Mac, how many real forms it would propose rightly, counts only.
