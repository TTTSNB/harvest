# W3-forms: Tax forms and Reports

Plan: `docs/plan/PLAN.md` D2, D3, D6, D10, D17, section 4 (behaviours 5, 8, 11 to 14), gates G5, G7, G10, section 11. Builds on `W0-reader`, `W0-model`, `W2-filing`, `W1-intake`, `W3-screens` (sections 1, 5, 6, 8, 11, 13) and `W3-export` (5.2 to 5.4, 7.1, 7.3, 14). Written 2026-12-25 by reading `main` at e807f74, reworked the same day after an independent review; nothing was run. This file is public: every name and amount in it is invented, and nothing here says what the owner's papers hold or lack.

**Goal.** *Tax forms:* the figures printed on his yearly forms stand in his accountant's workbook, each looked at by him beside its page, next to what his own payments say. *Reports:* sums of his payments that Overview does not give, each opening the payments behind it.

**What it cannot do.** It does not say which form is right, what is taxable, what may be deducted or whom he must send a form. A form never changes a total. It cannot know a form he never gave it.

**Three stages.**

| Stage | He has | When |
|---|---|---|
| **Before** | Both screens say what is true today; files that cannot be read no longer keep a year from being done. No new kind of record | before the first release (F1b) |
| **A** | He says what a paper is and types the few figures of a form beside its page. Reports. Both in the export | the first update, about two weeks later |
| **B** | HARVEST knows a form by itself and proposes its figures | later, with a spec of its own (3.4) |

**Why typing comes before reading.** A year has a handful of forms with one to three figures each: a few minutes. Typing also works for a scan or a photo, which no reader here can read. A reader has to cope with every issuer's own layout, and a wrong figure that already stands there is confirmed more easily than typed. So A gives nearly all of the worth with little of the risk, and B adds to it without changing a record of A.

**Words.** Those of `W3-screens` and `W3-export`. New: "form"; "figure" for a box of a form that HARVEST keeps; "payer" for who paid him. Never "1099 income", "deductible", "reportable", "must".

## 1. What is there today (checked in the code)

| Paper | Today |
|---|---|
| A PDF of **no known layout**: a form, a bill | `read::read` answers `UnknownLayout`. Kept; "Stored"; "HARVEST does not know this kind of file." No form is known by name anywhere |
| A PDF or list whose layout **was** recognised, but a row, day, amount or label could not be read | Refused under another name (`unread-row`, `bad-amount`, `bad-date`, `date-outside-period`, `missing-label`, `label-conflict`, `overflow`, `ambiguous-layout`). For a PDF `code_of` (`listing.rs`) makes the same `not_readable` of it, and `export::group` the same "not read": HARVEST knew that it was a statement and does not say so |
| A scanned PDF | `Engine::pages` answers `NoText` or `HiddenText`: the same words. `Engine::picture` can still draw it, and `page_image` hands it to the page |
| A photo | `kind::of` says `Later`; `State::Waiting`. It cannot be drawn: `Intake::page_image` takes PDFs only |
| All of these, for the year | `Model::waiting_documents` names them (but for past and blank workbooks), `Ledger::complete` puts each in **every** year as `Open::Document`, and so `papers` and `sorted` are false for ever |
| In the export | "Not read by HARVEST": in the complete packet, without a name in the workbook |
| The screens Tax forms and Reports | `NotReady`: "This screen is not ready yet." |

**Two faults.**
1. *A dead end* (F1b). One form, photo, or PDF with a password is enough, also after a good copy was added, and no year can ever be "sorted". Overview then says "No question is left. What 2025 still waits for is under Needs your attention.", with the button **Add documents**; there stands "A file has not been read yet, or could not be."; Documents says to do "Nothing". "Stop counting" is offered only for a file that counts (`inForce` in `Documents.tsx`), so there is no way out. The records have one already: `leave_out_change` stores an `h:Removal` for a file that does not count, `waiting_documents` passes over it, and `count_again` takes it back. Only the questions of Documents use it.
2. *A tax number passes* (F1a, **being done in the branch `w3-tax-number`, no task here**). `cut::long_numbers` left a number like `000-12-3456` whole in names and texts.

## 2. Settled here, with the reason

| Choice | Why |
|---|---|
| A form's figure stands beside the totals and never in them | The payments are in the totals already. Adding the form would count the same money twice (behaviour 13) |
| A figure counts only when he has typed or confirmed it; until then the cell is empty and says so | D3. An empty cell is asked about, a wrong one is believed |
| He says what a paper is: one answer for all kinds of paper, `h:PaperIs` | It ends the dead end, names the W-9s, gives the year, and takes the place of `h:PaperYear` and `h:Sensitive`, planned in `W3-export` 7.3 and not built. Three answers to one question would contradict each other |
| Such a paper does not stop a year from being done, but **it is never passed over in silence:** Overview and the first sheet always keep one quiet line, "12 files are kept that you said are no statements." | One wrong tick could hide the only statement of a card. To warn only when "its account is nowhere else" cannot be made sure: a file nobody has read has no account and no days to compare. A line that always stands needs no such guess |
| His word holds only while HARVEST itself knows nothing better. A named file that a later reader recognises as a statement counts, or is asked about, like any other, and he is told | His slip must not hide a statement |
| Only what HARVEST did not recognise at all may be called a receipt, a bill or a form. What it knew as a statement or list has its own words and is never "nothing to do" | Else a statement goes missing with HARVEST's own blessing |
| **Leave this file out**, one button for "I added a better copy" and for "Not needed": the `h:Removal` there is today | No new record before the first release. It is not offered for a photo or an unknown PDF: those do not hold the year, and a file left out is not in the packet |
| Only the figures of section 3. Names, addresses and numbers on a form are not read, not stored and not asked for | What is not read cannot leak. Who a form is from he picks from his own payments |
| No threshold is printed ("paid over ...") | It would be advice. Which limit holds depends on the year, on how he paid and on what kind of company was paid. The report says who was paid, how much and through which account: the facts his accountant decides on |
| No mileage | Section 5.3 |
| Reports are not printed or saved, and have no chart | The workbook has a sheet for each category with every payment. A second paper with sums can disagree with the one his accountant holds |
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

The box numbers are written from memory. **The maintainer compares this table with the published forms before F2 is merged,** for each year in the records; a box that has moved gets its own line for that year. A figure is money of zero or more. For every form he reads: "HARVEST keeps only these figures. Everything else is on the form, and your accountant gets the form." D3 asks for every form with its boxes; this is the narrower first version.

### 3.2 What he does (stage A)
1. **What is this paper?** In Documents and on the screen Tax forms, on a file whose state is `Waiting` without a reader for its kind, or a refusal of `Group::NotRead` (a PDF with a password too); never one he left out, one still to be read, or one known as a statement. The kinds of 3.1, and for all but the last two **Which tax year?** (the newest year that is over stands first; nothing is chosen for him). Several files ticked together can only be named `no-statement`; their names are listed before **Save**. One click, one undo.
2. **Who is it from?** For the five forms with figures: a list of payers (for a 1098: of shops and persons paid) from the groups of section 5, and "Somebody else, or I do not know". The line "HARVEST cannot tell who" (5.1) is not offered. For a W-9: whom he paid. What is stored is a payment (`h:with`), and the group follows from it, as with rules; so no name is typed or stored twice.
3. **The figures.** The page at the left, as in Transaction detail (`Page.tsx`); at the right a field for each figure and "This box is empty on the form". **Save** stores what is filled in.

Two forms from one payer in one year may be a corrected copy. HARVEST says so, and he decides: "You have another 1099-K from STAYFINDER for 2025. If this one is marked Corrected, say of the older one that it is **not counted any more**." That is the kind `replaced`, offered only there: the paper stays in the packet, its figures leave the workbook.

### 3.3 What the form says and what the payments say
For a 1099-K and a 1098 with a payer and the first figure saved; for the others the two figures stand without a comment. His side is the sum of the pieces of that payer in the year on income categories (for a 1098: on cost categories), and apart from it what is not sorted. The core makes both.

| Case | He reads |
|---|---|
| 1099-K, form higher | "The form says $46,230.00. Your payments from STAYFINDER sorted as income are $41,607.00. The form is $4,623.00 higher, and HARVEST cannot tell why. Usual reasons are the fees the site keeps, money given back to guests, days counted in another way, and a share paid to somebody else. If you expected them to be the same, look for payouts to an account HARVEST does not have. HARVEST does not add the form to your income. Your accountant sees both figures." |
| 1099-K, equal | "The form and your payments from STAYFINDER are the same: $46,230.00." |
| 1099-K, payments higher | "The form says $46,230.00. Your payments from STAYFINDER sorted as income are $46,540.00, $310.00 higher. Some may not belong on this form, may be sorted in the wrong place, or came in another way than through this site. **Look at them**" |
| 1098 | "The form says $6,120.00 of interest. Your payments to this lender sorted as costs are $14,400.00. A payment to a lender usually also pays back part of the loan, and sometimes taxes and insurance. HARVEST cannot split it. Your accountant sees both figures." |
| Something of that payer is not sorted, or statements of the year are missing | this first: "3 more payments of $1,200.00 are not sorted yet." **Sort them** / "Some statements of 2025 are missing, so payments may be too." |
| No payer chosen | "Say who the form is from, and HARVEST shows your own payments beside it." |

### 3.4 Knowing a form by itself (stage B): a spec of its own
It is written after a count on real forms, on the maintainer's Mac, counts only. What it has to keep:
- The number on the form and the OMB number must agree; forms named in running text decide nothing.
- **"Rev. January 2024" is the edition of the form, never its year.** No year, or two: he is asked.
- One amount at a box, or no proposal. The twelve months of a 1099-K, if all are found, add up to box 1a, or 1a is not proposed.
- `page.text()` does not give what stands in the fields of a fillable PDF, while the picture shows it.
- A proposal is never stored as his. Each figure has its own **Confirm**, beside its mark on the page. What he typed in stage A stays above it. Scans and photos wait for the reader of pictures.

### 3.5 Tax numbers
- Nothing on a form is read, and page text of a refused file is dropped, as today.
- `cut::long_numbers` cuts tax numbers (F1a). `pictures::cut` calls it first and keeps its one rule more, for twelve digits or more in groups of any length, and the length of a cell. Which marks and shapes count is settled in that branch, with the samples of the review.
- The page picture shows whatever is printed on it. For a W-9 it is drawn only after **Show the page**, and dropped when he leaves it.
- *In the workbook* a `w-9` has no file name, nor has any file not read (as today). *In the packet* it lies in `Other people's tax numbers`; the other kinds of form in `Tax forms`.
- *In the packet to send and the Drive copy* (`W3-export` 5.4, stage B there) **every tax form is left out unless he ticks it** (behaviour 14), as two groups with a tick each: "your 6 tax forms" and "3 papers that show other people's tax numbers". Files nobody has named stay a third group.

## 4. The screen Tax forms
The approved layout: the table of forms on top; below it the page at the left and the figures at the right. "Received" becomes "Added". No row for a form that is only expected.

| State | He reads | Buttons |
|---|---|---|
| **Before** | "**HARVEST does not read tax forms yet.** That comes with a later update. Add your forms under Documents all the same, as a PDF if you can choose. If one asks for a password, save a copy without it and add that. HARVEST keeps them safely, and you will not have to add them again. Your export puts them in the packet of papers. Nothing printed on them is in any total. Until then your accountant takes the figures from the forms themselves." | Open Documents |
| No forms (A) | "No tax form of 2025 yet. When one comes, add it under Documents and say there what it is." | Add documents |
| Files nobody has named | above the table: "23 files were not read. Is one of them a tax form?" (the files of 3.2 point 1) | **Show them** |
| Table | Form; From; Added; Status; Figures. Status: "To fill in", "Done", "Kept" (no figures), "Not counted any more". Figures: "2 of 2 done", "HARVEST keeps no figures of this form" | a row opens it |
| Head | "4 of 6 forms done" | |
| Form open | "Form page", "{file}, page 1 of 2" (only the name if the pages are not known); right: "What is it", "Tax year", "From", each with **Change**; then the figures | Next page / Larger / Smaller |
| A figure | "Gross amount, box 1a", a field, "This box is empty on the form"; if it is no amount: "Enter the amount as a number, like 5816.00." | **Save** |
| Saved | "$46,230.00. You typed this from the form on Feb 3, 2026." / "Empty on the form" | **Change** / **Undo** |
| A photo | "HARVEST cannot show photos yet. Type the figures from the paper, or add the form as a PDF." | |
| Locked, damaged, copy missing | the words of `messages.ts` for that file; the fields stay usable | |
| W-9 open | "This paper shows somebody's tax number. HARVEST does not read it." and "Paid by you in 2025: J. ROWE, 6 payments, $1,080.00" | **Show the page** / Change |
| The comparison | under the figures, 3.3 | **Look at them** / **Sort them** |

**Documents, Before.** By the code of the file:

| Code | He reads | To do; button |
|---|---|---|
| `not_readable`, now only for `unknown-layout`, `no-text`, `hidden-text`, and a PDF too long to read | "Stored safely. HARVEST does not know this kind of file." | "Nothing to do, if it is a receipt, a bill or a tax form: HARVEST keeps it. If it is a statement, download it again from your bank and add that." |
| **`statement_not_read`**, new: every other refusal of a reader without a code of its own. Status "Not counted", one of `STEP`; `export::group` says "not counted" | "This looks like a statement, but HARVEST could not read all of it. Nothing in it is counted." | "Download a fresh copy from your bank and add it. If that gives the same message, tell the person who looks after HARVEST." **Leave this file out** |
| the other codes of `STEP`; `table_too_large`, `no_rows`, `export`, `other_spreadsheet`, `workbook_too_large` | as today | as today, and **Leave this file out**, with "For a file you have replaced with a better copy, or do not need. HARVEST keeps it, but it is not in the packet for your accountant." |
| `out` | "Left out. Nothing in it is counted." | **Take it back in**, for "Count again" (`count_again`): some of these never counted |

The note: "locked.pdf is left out." with **Undo**. **A** adds "What is this paper?" (3.2). Status then: "Tax form", "Paper with a tax number", "Kept".

**Overview, Before.** If only files are open in the year (`Open::Document`), their codes decide. (If the year is not over either, "2025 is not over yet." follows the sentence.) Until `documents()` has answered, "HARVEST is reading your questions." stands.

| Among them | He reads | Button |
|---|---|---|
| a code of `ASKED` | the text of today | |
| else a code of `STEP`, or `table_too_large` | "**Everything HARVEST could read of 2025 is sorted.** 2 files need a step from you. If you have added a better copy, or do not need a file, leave it out." | **Look at these files** |
| else only files not read | "**Everything HARVEST could read of 2025 is sorted.** 23 files are kept but were not read. If one of them is a statement, its payments are missing here." | **Look at these files** |

- If `checks` is above zero, the sentence ends "2 things are left to check below." Step 2 is then "Done"; step 1 "In progress" with "23 files not read". **Add documents** stands only for missing days or a break in a balance.
- *Quiet lines,* at the end of "Needs your attention", closing nothing: "23 files were not read."; "3 files are left out. Nothing in them is counted." (the code `out`, but not a file that another one replaced: `DocumentRow` gains `replaced`, known as in `stored` of `rows.rs`); from A on "12 files are kept that you said are no statements." with **Look at them**. While one of the last two stands, a finished year reads "Everything of 2025 is sorted." and never "All its statements are here."
- Step 3 keeps "Comes with a later update"; its note is "Add the forms under Documents. HARVEST keeps them." **A:** "4 of 6 forms done", **Open Tax forms**, and the panel "Tax forms and schedules" with at most eight.

*Keyboard and reading aloud:* `W3-screens` section 10. At 1024 the page stands under the figures. What he typed is kept in `kept.ts` until it is saved.

## 5. Reports

### 5.1 What Overview has already
Costs by category and income by category, each with its sum and a way into Transactions, and all that is missing. Reports does not repeat them. It gives what is not there: *when* and *who*.

| Tab | Lines | Columns |
|---|---|---|
| **Costs by month** | each cost category; last "All costs", equal to `Totals.expenses` | Jan to Dec, Year |
| **Who paid you** | each payer with money on an income category; last "All income", equal to `Totals.income` | Payer, Payments, First and last day, Amount, On a form |
| **Who you paid** | each shop or person with money on a cost category; a list on top: "All categories" or one of them; last the sum, equal to that category's | Shop or person, Payments, Paid with, Amount, W-9 |

- *Contractors* is "Who you paid" with his category for them chosen: HARVEST cannot know which one that is, and he keeps the choice for the next time. "W-9" says "Yes" and opens the paper if he has named one (3.2), else nothing (a paper has a number only from its first export on; the workbook gives it); the foot then says "HARVEST has a W-9 for 1 of 2." It never says "missing" or "you need".
- *Donations* are a category "Only for my own overview". They stand on Overview under "Not in these totals". No list of their own.
- A payer or shop is one **merchant** of the ledger (`Ledger.merchants`): names he joined are one line. A check goes by the payee he typed, capitals and spaces aside. All others, a text without a word in it or a check without a payee: one line "HARVEST cannot tell who".
- A piece counts in the month of its day in force. Money back is taken off where it came back; a cell below zero reads "$12.00 back". An empty cell is empty, not 0.00.
- `count` counts payments, each once in a line, also in the last one. Overview counts the parts of a split payment, so the two counts can differ; only the sums must be equal.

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
- **A sheet "Tax forms"** behind "Not sorted", only if the year has a form: Form, From, Box, What it is, Amount, How it came here, Paper, Where. *How:* "Typed by the owner from the form" / "Empty on the form" / "Not filled in: see the form". No sum and no link into the totals.
- Below it for each 1099-K and 1098 with a payer the two figures: "Payments of STAYFINDER in this workbook: $41,607.00. A form often counts before fees and refunds." On top one sentence: "These figures are printed on forms. They are not added to any total of this workbook."
- *What is open* (`export::open_items`): "2 tax forms have figures that are not filled in." It counts as open. The line of 7.1 there becomes "Not in this workbook yet: receipts and mileage." Two standing lines, not counted as open: "12 files are kept that the owner said are no statements. HARVEST did not read them." and, from F1b on, "3 files were left out by the owner. Nothing in them is counted."
- A paper he named is no longer "not read by HARVEST": it leaves that line and that folder, stands on "Papers" as "1099-K for 2025, named by the owner", and goes only into the packet of its year. A W-9, and any paper without a year, goes into every year's.
- A figure saved after an export: "Changed since your export", through one more kind of figure in `h:Figure` (`form`, count and sum of the first figures).

## 7. Records
All in `g/shared`, additive, each an answer that one Undo takes back. The latest counts.

| Term | Properties | Says |
|---|---|---|
| `h:PaperIs`, about a document | `h:paperKind` (a word of 3.1, or `replaced`), `h:year` (0 or 1), `h:with` (0 or 1: a payment) | 3.2 |
| `h:BoxSaid`, about a document | `h:paperKind`, `h:box`, `h:amount` (0 or 1; none: empty on the form) | a figure. It counts only while the paper is of that kind |

- **An update loses nothing.** *What he gave before* is stored unchanged. `unread` (`intake/read.rs`) takes up every PDF read by an older `read::VERSION`, so a reader that comes later reads the forms already there; statements are read again too, and his answers survive that (behaviour 6). *Terms:* if a release has gone out, they come `since` the next `MODEL_VERSION`, and the first use raises the number in the records (`Model::versioned`). An older HARVEST then does not open them (`OpenError::Newer`); a backup is made before each update (D17). F2 checks that the way back to the old version (`update_go_back`) is not offered once the number has risen, or says so first; how that works was not examined.
- `waiting_documents` leaves out a document with a `PaperIs` in force **only while its state is `Waiting` or a refusal of `Group::NotRead`.** With any other refusal it waits like every file, and his word stands beside the question: "You called this file a receipt." `Model::forms` passes over a document that counts.
- *He is told* when a named file turns out to be a statement: a line in `also_changed` of its own (`other_years` in `intake/mod.rs` speaks only of other years), "You called {file} a receipt. HARVEST can read it now: it is a statement, and it counts." with **Look at it** and **Dismiss**.
- These answers stand on the paper in Documents, with **Change** and **Undo**, and not in Settings: there would be one for every receipt.
- Answers about papers move no figure of a year, so 5.1 of `W3-screens` never asks (`figures` in `change.rs` passes over `What::Complete`).
- **The trace (G5).** A typed figure is an entry of his: the answer and the paper, without a place on it.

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
pub struct FormRow { pub document: DocumentId, pub kind: PaperKind, pub year: Option<i32>, pub with: Option<TransactionId>, pub said: BTreeMap<&'static str, Option<Money>> }
impl Model { pub fn forms(&self) -> Result<Vec<FormRow>, QueryError>; }          // Debug of all these prints counts only
// Decision gains PaperIs { documents, kind, year, with } and BoxSaid { document, box_, amount }
```
```ts
report({ year }): Read<ReportView>;  report_behind({ year, line }): Read<{ count: number; sum: string; charges: string[] }>
forms({ year }): Read<FormsView>      // forms, unnamed (number of files), compare: { form, paid, open } in core figures; pages of the open form
paper_is({ documents, kind, year, with, on }): Filed;   box_said({ document, box, amount | null, on }): Filed
```
Names (`Who.name`, files) go through `cut_paper`. `pages` comes from `Engine::page_count` when a form is opened: a scan is stored without it (`read.rs`), and a file that does not open has none. **Leave this file out** is `remove_document`: `Ask::Remove` takes `leave_out_change` where the file does not count. Into `CHANGING` of `updates_app.rs`: `paper_is`, `box_said`. Into `HARMLESS`: the others. The page picture is `page_image`, unchanged. Refusals: `not_there`, `bad_amount`, `not_that_kind` (the paper is a statement that counts, or its kind has no such box: "This changed while you were looking. Please look again.").

## 9. When something goes wrong

| Case | What happens |
|---|---|
| He calls a real statement "a receipt" | It stays kept. If another statement of that account was read, its missing days are still open. **If not, HARVEST cannot know of the account:** therefore the quiet line on Overview and on the first sheet. Documents shows "Kept" with **Change** |
| He leaves out a statement with a password and forgets the copy | The same, with the line "3 files are left out." |
| He takes the wrong year | The form stands in the other year; the note says "Added to the tax forms of 2024." |
| The payment that names the payer is gone (its file was taken out) | "From" is empty again, the figures stay, the comparison asks who it is from |

## 10. Tasks
Each is one builder, one sitting, one branch from `main`, with an independent review. Tests first, seen to fail on their assertion; 95% of lines of new files. `core/` is `crates/core/src/`, `tauri/` is `app/src-tauri/src/`, `page/` is `app/src/`. Forms for tests come from the seeded generator only, drawn by us with invented payers and numbers beginning with `000` (F3 adds the first, new `crates/synth/src/form.rs`); no published form is copied into the repository.

| # | Stage | Task | Size | Files | Needs |
|---|---|---|---|---|---|
| **F1b** | **Before** | True words, a code for a statement not read, the way out. **The last page task before the first release** | M | `page/screens/{NotReady,Overview,Documents}.tsx`, `overviewWords.ts`, `messages.ts`, `ipc.ts`, `contract/documents.json`; `tauri/intake/{listing,mod,questions}.rs`, `tauri/filing/change.rs`; `core/export/open.rs`, `core/model/files.rs`; tests | pull request 65; `W2-workbooks` Tasks 8 and 9; `W3-export` A9 and A10 |
| **R1** | A | The sums and what is behind them; commands | M | new `core/file/report.rs`, `core/file/{mod,ledger}.rs`, `tauri/filing/views.rs`, `filing_commands.rs`, `main.rs`, `updates_app.rs`, new `page/reportIpc.ts`, `contract/report.json` | nothing |
| **R2** | A | The screen Reports; `tx.behind` in Transactions | M | new `page/screens/reports/*`, `page/screens/transactions/{filters,Transactions}`, `App.tsx` | R1, F1b |
| **F2** | A | The answers: `PaperIs`, `BoxSaid`, undo, `waiting_documents`; the lines of `W3-export` 5.4 and 7.3 that they replace | M | new `core/model/papers.rs`, `core/model/{vocab,answer,said,books,build}.rs`, `ontology/*.ttl`, `docs/specs/W3-export.md` | the box table checked |
| **F3** | A | Commands: list, compare, say; the line for a named file that is a statement | M | new `tauri/filing/forms.rs`, `tauri/intake/mod.rs`, `tauri/filing/{call,change}.rs`, `filing_commands.rs`, `main.rs`, `updates_app.rs`, `contract/forms.json`, `page/formsIpc.ts` | F2, R1 |
| **F4** | A | The screen Tax forms; "What is this paper?" in Documents; Overview step 3 | L | new `page/screens/forms/*`, `Documents.tsx`, `Overview.tsx`, `App.tsx`, `kept.ts` | F3, R2 |
| **F5** | A | Sheet, open item, folders | M | `core/export/{mod,open,plan,packet,prove}.rs`, `core/file/ledger.rs` (`export_rows`), tests | F2, R1; `W3-export` A6, A8 |
| **F6** | A | Smoke test and speed | S | `app/smoke/walk.mjs`, `docs/measurements/forms.md` | F4, F5 |

**Order:** (F1a, the cut of tax numbers, is done in `w3-tax-number`) F1b, the release, then R1 with F2; R2 with F3; F4 with F5; F6.
**Side by side:** R1 with F2; R2 with F3; F4 with F5. **Never side by side:** R1 with F3 (`filing_commands.rs`, `main.rs`, `updates_app.rs`); R1 with F5 (`ledger.rs`); R2 with F4 (`App.tsx`); F1b with any other page task; F2 with `W3-export` B3, B4 and B6 (`model/`); F5 with its A6, A8 and B2. `W3-export` B4 shrinks to the list of papers and uses `PaperIs`.

### What each has to prove
The commands to run are those at the end of section 12 of `W3-export`.

**F1b.** `a_statement_that_failed_is_not_called_a_receipt`: a PDF of a known layout with one bad row: fails if Documents says "Nothing to do", or Overview or the first sheet counts it as not read. `every_stored_name_has_its_words`, on the list `every_stored_name` in `listing.rs`: fails for a refusal of a reader that is `not_readable` but for the four named, and if `groups_say_what_documents_says` parts. `each_code_has_its_sentence`: one case for each code, a locked file and `other_spreadsheet` by name: fails with the wrong row of the table, or with **Add documents**. `a_question_stands_first`: one `not_proven` among them. `a_locked_file_left_out_lets_the_year_go_on`: fails if `complete` still holds it, if **Take it back in** does not bring it back, or if a figure moves. `what_is_left_out_is_still_said`: fails if Overview then says "All its statements are here.", or the first sheet has no line. `a_receipt_has_no_leave_out`. `both_steps_agree_with_the_sentence`, with two checks open.

**R1.** `the_report_equals_the_totals`, over 300 households with splits, refunds, twins and moved money: fails if All costs, All income or the sum of one category differs by a cent from `Ledger::totals` and `year`. `every_cell_is_what_is_behind_it`: fails if `behind_line` gives another sum, a payment that has no piece there, or a `count` that is not the length of the list. `joined_shops_are_one_line`; `a_check_goes_by_its_payee`; `money_back_lowers_its_month`: fail if it lowers the month of the purchase. `a_twin_is_in_no_line`.

**R2.** Every row of 5.4 and each tab from `report.json`; a look that fails has the words of `W3-screens` 5.2. `a_cell_opens_exactly_its_payments`: fails if one more row is shown. `the_line_is_kept_as_a_key`: fails if `remember` is sent a list of ids. The word "W-9" never stands with "missing".

**F2.** Shapes and undo, as K14 of `W2-workbooks`. `a_named_paper_ends_the_wait`: fails if `complete(2025)` still holds it, or if undo does not bring it back. `a_statement_cannot_be_named_away`: a document in force: fails if it is stored, or a total moves. `a_figure_of_another_kind_does_not_count`: 1099-K to 1099-INT and back. `no_answer_about_a_paper_moves_a_figure`: `preview` over the households: fails if any `What` but `Complete` is there, or if `complete` has not changed after `commit`. `the_only_statement_of_a_card_named_a_receipt`: fails if Overview says that all statements are here, or the first sheet does not count the file. `a_named_file_that_now_asks_is_open`: `PaperIs`, then the refusal `which-account`: fails if `complete` does not hold it. `only_an_unread_file_can_be_named`: left out, still to be read, known as a statement: `not_that_kind`. `records_without_these_terms_open`: the committed backup of `fixtures/backup-1`.

**F3.** `compare_is_the_sum_of_the_report`: fails if it differs from the line of R1. Payments higher, equal, lower; something open. `every_call_is_held_back_in_an_update`. `twelve_files_are_one_click`: fails if one undo leaves any. `a_filled_field_is_in_the_picture`, **first of all, since stage A rests on it:** fails if the pixels at a filled field of a made PDF are those of the empty form; then stop and report. `a_scan_has_its_pages`. `a_named_statement_is_told`: read by a newer reader: fails without its line.

**F4.** Every row of the table of section 4, with its words and what its buttons send. `nothing_is_chosen_for_him`: fails if a kind or year is set at first. `a_w9_is_drawn_only_on_a_click`: fails if `page_image` is asked before. Typed text is there after a restart; focus goes to the next figure after **Save**. `a_photo_has_its_fields`.

**F5.** `a_form_is_in_no_total`: the plan with and without forms: fails if any cell of another sheet but "Start here" and "Papers" differs. `an_open_figure_is_empty_and_said`. `a_w9_has_no_name_in_the_workbook`: every byte, unpacked, is searched. `a_named_paper_goes_into_its_year_only`. `prove` finds one changed cent on the new sheet.

**F6.** On the installed Windows app: an invented form is dropped in and named, its figure typed; it is on the sheet of the export; a cell of Reports opens its payments; after killing the app the half-typed figure is there. Speed on the hosted runner, 12,000 payments: `report` 150 ms, `forms` with 40 forms 100 ms, a click on 100 files 1 s.


## 11. What must be there first, and what can wait
**Before he uses HARVEST with his real papers: F1b, and the cut of `w3-tax-number`.** Both screens may say "comes with a later update" as long as they also say what happens to his forms meanwhile. His forms are kept, are in the complete packet, and touch no figure. Neither part is needed to sort payments or to export.

**Can come two weeks later without loss:** all the rest. Reports stores nothing. The answers of stage A are new and rest on documents stored today. Files he adds now are the same bytes then, and need not be added again.

**Until then two things are weaker, and are said:** the first sheet has the line "Not in this workbook yet: figures from tax forms, receipts and mileage."; and a W-9 cannot be told from other files not read, so the last dialog of the export (`W3-export` section 9, not built yet) is to say of the packet "Do not send it as it is."

## 12. Decisions left

| # | Who, by when | Question | Recommendation |
|---|---|---|---|
| 1 | The maintainer, before the first release | D3 puts the reading of forms into v0.1. May the first version go out with F1b alone, typing in the next update and reading after it? | Yes. His accountant has the forms themselves; a hurried reader could put a wrong figure in front of both |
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

## 14. Risks
- *He types a wrong figure.* It stands in no total, the page is beside it, and for a 1099-K and a 1098 his payments stand under it. The accountant has the form.
- *He leaves a receipt or a form out.* The button is not offered for them; a locked form is the exception, and its text says that the file is then not in the packet.
- *A payout may be missing, and the reasons under a 1099-K calm him.* So both figures and the difference stand first, HARVEST says that it cannot tell why, and it names the account it may not have.
- *The payer's name on a bank statement* may be that of a processor who pays for several sites. The group is then too large; "Look at them" shows it.
- *Nothing here was run.* That a form field shows in the picture and not in the text is read from the code of `pdf.rs` and `pdfium-render`; F3 proves it first.
