# W2-workbooks: read the past yearly workbooks for what he decided

Plan: `docs/plan/PLAN.md` D3, D5, D6, D21 to D25, gates G2 to G5, section 5. Builds on `W1-exports` (cells as places), `W1-intake` (queue, reader thread), `W2-filing` (`history`, `Books`, `categories_change`). Written 2026-12-24, reworked after an independent review; names of files and functions are those of `main` with Part D of `W2-filing`. This file is public. Every layout is described in general words, every shop, heading and amount is invented, and nothing here says what the owner's workbooks hold or lack.

## 1. Goal, and what it cannot do
He drops his old workbooks in like any other file. HARVEST finds the rows, learns which shop he filed under which category, and offers that when he sorts a year.

| Settled here | Why |
|---|---|
| A workbook brings **labels, never amounts**. No total of any year rests on one | Behaviour 4 of the plan; G2 would otherwise compare a workbook with itself |
| Its rows are not in the records. They are read from the stored file at each start | `W2-filing` section 3. A better reader then needs no migration |
| A layout is recognised by its **sums**, not by its words | His own totals say which cells he counted. No heading of his has to stand in the code |
| A row gives a label only through a join to a payment, or because its text has the merchant key of a shop on his papers. A join needs amount **and** name | Any other row could mean several shops, and two payments of one amount in one week are common |
| A workbook moves a payment to another place in one way only, by a stored answer, never in an exported year, and in a year he has begun only after he said yes | Section 7 |

**What to expect.** This helps with the shops that are both in a workbook and on a paper, by the same text or by a payment found again. All other shops are as new as without it, so his first year still has many new shops. A workbook of costs says nothing about personal payments, and *an absence is never read as "personal"* (behaviour 7). How much of a year it helps with is measured by `past-check` (section 8) before anything is shown to him.

## 2. Recognising a workbook of a year
Files arrive as in `W1-intake`: known by their hash, stored unchanged. In `kind::of` the spreadsheet type and the old Office type move from "Later" to "Read now", and `reader_for` gains `With::Book` for both. File names, endings and sheet names decide nothing here.

**What a file can be**, first that applies. Each is stored by `refused_change`: the document and its outcome, no value and no statement, which is exactly true, since nothing in it counts as a payment. `Refused` gains `Book(Outcome)`, stored with `Method::Table`.

| Found | Stored name | `Code`, tone in the list | He reads |
|---|---|---|---|
| Old Office form, or a password (both begin with the same bytes) | `old-workbook` | `old_workbook`, wants | This is an old Office file or one with a password. If it is a spreadsheet: open it in Excel, choose Save As, "Excel Workbook (.xlsx)", without a password, and add that file. |
| Not a whole file, or its parts are not those of an `.xlsx` | `damaged` (exists) | `damaged_file` | the text that is there |
| Over a limit of section 3 | `workbook-too-large` | `workbook_too_large`, plain | This spreadsheet is too large to be read safely. The file is kept. |
| Its first sheet has the headings of an export layout (`layout_of` over its first five rows) | `resaved` (exists) | `resaved` | the text that is there |
| At least one sheet of the shape *Columns*, or two of *Lines* (section 4), with an amount that is not zero | `past-workbook` | `past_workbook`, good | A workbook of a past year. HARVEST learns from it which shops you filed. No amount in it is counted. |
| The same row of sums or the same products, but every amount is empty or zero | `blank-workbook` | `blank_workbook`, plain | This workbook has no amounts in it yet. |
| None of these | `other-spreadsheet` | `other_spreadsheet`, plain | HARVEST does not know this kind of spreadsheet. The file is kept. |

- `code_of` in `listing.rs` names each of them; today an unknown name becomes "could not be read", and `resaved` is known for `text/csv` only. `too-large` stays the word for a table.
- **Not a gap in a year.** `waiting_documents` (`model/books.rs`) leaves out documents whose state is `past-workbook` or `blank-workbook`. Today each refused file keeps every year from being complete. The other names stay in it: such a file may hold payments, and he can take it out.
- `read::VERSION` goes up by one with Task 8, as for any new reader.

**One screen, "Your past workbooks"**, one line for each `past-workbook`, one button for all:

> **costs-old.xlsx** · year [2021 ▾] · 300 rows with a category · 2 sheets not used ▸ · *Not a workbook of mine*

- **The year** is proposed, never settled without him: four digits 20xx in the file name, if there is exactly one such number; else the year of more than half of the days in its rows; else empty. If the name and the days differ, the line says: "The name says 2021, most dates in it are from 2020."
- **Two versions.** Only if he gives two workbooks the same year: "You have two workbooks for 2021. Which is the last one?" with the day each was added, its number of rows and how many rows only it has. No default, and nothing is stored before he picks. The other says "Not used: another workbook of 2021 is". A proposed year never makes two files versions.
- "Not used" lists each sheet left out with its reason: *no totals that fit*, *a summary of other sheets*, *no amounts*, *hidden*. The document page also lists each number that stands in a category column outside his sums as *not in your total*.

## 3. Reading the file
**Crate: `calamine` `=0.40.0`, `default-features = false`** (MIT, reader only). Chosen over `umya-spreadsheet` 3.1.1, which loads whole workbooks and brings encryption and images, and over a reader of our own, where dates would be ours to get wrong. It streams cells, has no `unsafe` in its own source, runs no macro, opens no link and calls no network. These rules hold in `read/book/open.rs`, the only file that names the crate:

1. **Before the crate sees the file**, walk the container with the same `zip` version: at most 1,000 parts, no part named twice, no two sheets reading one part, and at most 50,000,000 bytes in all **as really unpacked**, counted while unpacking into nothing. Sizes written in the file are not believed.
2. **Only `Xlsx`, only the streaming reader** (`next_cell_with_formula_metadata`), one pass a sheet. Never `worksheet_range`: two cells at opposite corners would make it take memory for all between. Never the crate's own detection of the form. **A shared formula** has its text only in its first cell; the others come as `SharedDerived { shared_index }`. Keep the first cell and its text for each index of the sheet, and get the text of the others with the crate's `expand_shared_formula(text, first, this)`, counted from 0. An index without a first cell before it is no formula. Never `next_cell_with_formula`, which also spreads array formulas.
3. At most 60 sheets, 1,048,576 rows, 16,384 columns, 2,000,000 cells visited, 300,000 cells with content, 32,767 characters a cell and 8,192 a formula; 50,000,000 characters in all for the texts of formulas, as they stand and as written out for shared ones, counted before each is kept or made. For all sum checks of a workbook together (section 4) at most 5,000,000 cells added. Over a limit: `TooLarge`, nothing kept.
4. Every read, also at start, runs in the reader thread of `W1-intake` section 8, under its started-mark, `catch_unwind` and the 60 seconds.

**A cell** is a place, its text, and one of `Money`, day, words, nothing.
- **Money.** The file holds binary fractions. A number becomes cents at once, from its 15 significant digits, which is what an office program shows (a stored 2.8749999999999996 is 2.88): rounded, half away from zero, and marked *rough* if it was more than 0.000001 away from a whole cent. No later step uses a fraction, except the two factors of a product.
- **Days.** A real date, by the crate, for both calendars. As text only `2025-03-04`, `3/4/25` and `03/04/2025`, month first. Anything else is words, never guessed.
- **Merged cells** hold their value in the first cell. A **hidden sheet** is not used. Hidden rows are read like others, since the streaming reader does not report them: a known limit. An **error value**, or a formula without a stored result, is nothing. HARVEST never works out a missing result.
- **Back to the cell (G5).** A cell is a `Region` as in `W1-exports` section 6: `page` the sheet from 1, `left` the column, `top` the row.
- **What is kept.** In the records: the document, its outcome, his answers. The rows are in memory only. None goes into a log or an error; `Debug` of every type here prints counts only.

## 4. From sheet to rows
A *sum* is a formula that adds cells of its own sheet: `SUM` over a range or a list of cells, or cells joined by `+`. A *product* is `a*b`, `PRODUCT(a,b)`, or any other function of exactly two cells whose stored result equals their product to the cent. A formula written out for a cell that shares it can be wrong where a sheet name looks like a cell (`Q1!B2` one row down reads `Q2!B3`): so a formula with a `!` is *other* for sums and products, whatever name it reads; one whose shift would leave the sheet is no formula at all (`open.rs`). A parser of about 100 lines reads these; every other formula is *other*, also a sum that names more than 255 cells or ranges (a spreadsheet program takes no more, and a longer one is a file made to be heavy). Nothing is evaluated: the stored result is used.

**A sum fits** when it equals the total of the cells it names to the cent, plus half a cent for each rough one. Each sum adds the cells of the columns it names, under the limit of section 3: every cell added counts for it, and a column with nothing in the rows costs 1. Only formulas are sums; a typed total is a number like any other.

| Shape, tested in this order | Recognised by | A row |
|---|---|---|
| **Summary** | half or more of its formulas point to other sheets; or more than half of its sums run along rows; or at least half of its amounts that are not zero equal, to the cent, a total found on another sheet of the workbook; or a row of 5 or more sums of columns of which at least 3, and half, are totals found on at least 3 other sheets (a typed overview by month, whose columns are the totals of the sheets of the categories). One sum along a row beside a row of column sums is a grand total and decides nothing. **Not a summary:** a list of payments with the total of each line at its end, where every such sum is the sum of its line and the sums of the columns are proved too: its lines are rows. A hidden sheet is not used: its sums and its title say nothing of the others | none: it repeats other sheets |
| **Columns**: a column for each category | a row in which at least 5 cells are sums over the column they stand in, each with words at most 2 cells **over its first line** (or over the sum, where it stands on top), and only where nothing is there, at most 2 cells under the lowest of the sum and its lines. What stands under a total is never taken before what stands over its lines: a note under the totals is no category, and two blocks one over the other each have their own headings; of those that are not zero at least 3, and at least half, fit. **Once one sheet of a workbook is *Columns*, every sheet with the same row of 5 or more column sums, at least 1 that fits and none that fails, is *Columns* too** | each line the sums cover with an amount: its category is the column that holds the amount |
| **Lines**: a sheet for each category, a line for each shop or bill | on at least 3 rows one column is the product of two others (amount and how often), and one sum covers that column | each such row, and every other number of that column that the same sum counts: a result typed over its formula is a line like the others, a number without its factors an estimate. The category is the words in the sheet's first row, or the sheet's name if there are none or another sheet has the same words. A cell of words in row 1 directly left of a cell that holds a number or a formula names that number (`Total:`) and is no part of the title, if other words are left: `Pottery supplies | | Total: | =SUM(..)` is "Pottery supplies" |
| anything else | | none: *no totals that fit* |

**Rows are the lines the sums cover.** A number in a category column outside them is no row. The total may stand above or below.

**Which cell is what**
- *Whom:* among the columns left of the amounts, the words column with the most different texts; if no column there has 3 different texts, the same among the columns to the right.
- *Carried down:* in *Lines* a row without a name takes the name of the nearest row above it that has one, within the same run of rows that the sheet's sum covers; a row with a name of its own starts a new run. In *Columns* an empty name is no name.
- *When:* the first cell with a day. *Paid with:* a words cell whose digits are the ending of one of his accounts (4 to 6 digits, `W2-filing` section 5).
- *How often:* in *Lines*, the factor that is a whole number from 1 to 60 on most rows. 13.40, 5 times, is five payments of 13.40.

**Rows without a label**, whatever else is true: amounts in two categories; no amount or zero; the amount is a sum, or points to another sheet; a product with a factor between 0 and 1 (a shared bill); *how often* is not a whole number (an estimate); a row against the direction of the sheet, which is the sign of all its amounts together (a refund). Each has its `Sort`, so the counts show them.

**When a total does not agree** the rows stay, because a label is not an amount. The document page says: "Sheet 3, Pottery: your total is 1,210.00, its rows add up to 1,198.50. No amount from this workbook is counted."

## 5. Joining rows to payments
`past::join` is pure, gives the same result for any order of its input, is worked out in full, and is never stored.

**Bounds.** A row that could be more than 64 charges (of its amount, year and name) is `Open` and keeps none of them, and no other row gets one of them either. More than 50,000 rows or 100,000 charges are not joined at all: nothing is `To` and no label is made. The work is counted (`past::join_counted`) and a test holds it to a few steps for each row and charge, not their product.

**Which payments.** Charges with a source, whose day in force is in the workbook's year. Not: held by the model, `Hold`, `Pending`, another company's account, or a side of a settled `Load` or `Card` pair. Of a `Behind` pair the row that stands, never its twin. If the row names one of his accounts, only charges of that account.

**Turn of the year.** Where more than half of a workbook's days are of the year he gave it, `join` takes a day of the year after as the same day of the workbook's year.

**Names agree.** First: is the row's text *bank text* or *his own words*? It is bank text if its `merchant::key` agrees (as below) with the key of any charge of any year, or if it holds a `*` or a run of 3 or more digits, or if it has two words or more and no small letter (he writes his own words as he writes; the bank writes capitals, and a copy of the bank's text whose own paper is missing must not be read as his words).
- *Bank text* agrees only with a charge whose key is equal, or whose name and its own are such that all the words of the shorter are the leading words of the longer, as `merchant::named` gives them (without the opening words of the bank, who took the card, and small words; `common` is made from the keys of the charge's account). One word alone leads only with 6 letters or more. `merchant::alike`, which asks "Same shop?", is wider, as a question may be (two equal words are enough), and stays as it is: a join files, so it may not use it. The rule below is not tried.
- *His own words* agree if one word of 4 or more letters does, **the whole word**, in capitals without accents and apostrophes. It must be a word of the **charge's** text, or up to 3 words of it that only spaces part, read as one; the charge's word may carry one S more than his (`Obrien` agrees with `O'BRIEN'S PUB`, as `Obriens` does; `Vans` does not agree with `VAN SERVICE`). Letters at the beginning of a longer word are no word: `Cedar` does not agree with `CEDARBROOK`, nor `with` with `WITHDRAWAL`. Example: "Cornercafe march" agrees with `CORNER CAFE 12`: `CORNERCAFE` is its first two words. "Rnercafe" does not. A hyphen or another sign parts words as a space does not: `Cornercafe` does not agree with `CORNER-CAFE`.
- A word does not count if its letters agree in this way with the texts of 10 or more different merchants of the charges, or if it stands in 10 or more different names of the workbook.
- **A name his rows prove** agrees with a merchant too. Over all workbooks in use, a name (in its compared form) is proved for a merchant if at least 3 of his rows with that name each have the exact day and the exact amount of a payment of that merchant, where that payment is the only one of that day and amount he may mean (any name; the card of the row, if it names one, decides which may be meant) and the row is the only row, of any name, with that day and amount; and the 3 have at least 2 different amounts. Rows that say several times prove nothing. So "Corner Cafe" agrees with `CRNR CF 88`, which shares no word with it. A name may be proved for several merchants, and is then no more than ambiguous. The proof is worked out once, before the rules, and nothing they do enters it; every rule uses a proved name as an agreeing name, and a row joined by year or n times still needs all those rules need. The rows that prove (of any merchant) must also be at least half of the name's dated rows that could be any payment at all, told by the exact day and amount alone: a dated row with no payment of that day and amount, by the account rule, counts neither for nor against, so that a missing paper unproves nothing, and a row with twins counts against. A row copied from the workbook of the year before counts for nothing. So three rows of twenty-three that a cash machine has prove nothing, and a shop the bank writes two ways, whose rows divide between two merchants, still proves both. Three rows are asked, not one, because a name is proved by coincidences of day and amount, which two can be by chance: a subscription (one price) and two payments of one price on one day prove nothing, whatever the names.

**The rules** run in this order, each over all rows. All need the same amount to the cent, and a joined charge leaves the search.

| | Condition | Result |
|---|---|---|
| (before each join) | **A nearer payment of the same amount is never passed over.** By day, a payment is taken only if no other payment of that amount that the row may be (the same account rule; whatever its name) lies **strictly** nearer to the row's day, unless that one is joined to another row: a pick of this turn that is **kept**, or a payment taken in an earlier turn. A pick that is refused owns nothing, so the picks that could be refused are asked again, all together each round, until none changes, at most 16 rounds; what is not settled then is `Open`, never a guess. The payments looked at are those of the amount in any year (the reach crosses 1 January), and also the held, pending, paired and another company's, which are given to `join` as *seen only* (`Payment.may_be` false): they can be the nearer one, can stand on the day of a proof, and are never joined. A row whose nearest payment is such a one is `Open`. The twin of a payment is the same payment and is not given. By year, where the row's own day lies outside the year: the same day read in the year of the workbook has no other such payment on it, unless it is another row's. An equal distance passes nothing over. A crowd of more than 64 such payments within the reach says yes. A row with no day has no nearer payment | else `Open` |
| by day | names agree, *how often* is 1, the row has a day, the charge is at most 5 days away; the only such charge for the row and the only such row for the charge | `To` |
| by year | names agree, *how often* is 1, the row has no day, or its day is outside the workbook's year; the only such charge in the year and the only such row | `To` |
| n times | names agree, the row says n times (2 or more), and the year has exactly n such charges, **all of one merchant**, and no second such row | `To`, all n |
| | names agree, but the numbers differ | `Open` |
| | nothing agrees | `Unmatched` |

- **One payment on two sheets.** Rows of one workbook with the same name, amount and day on different sheets are one row before the rules run, if they have the same heading. The day written two ways on the two sheets is still one day; the written day tells rows apart only where there is no day. With different headings each is `Open` and gives no label.
- **Carried over.** A workbook begun as a copy of the last one can still hold its rows. A row that is not `To` is `Carried` if the workbook in use for the year before has a row with the same heading, name, amount, how often and day text. It gives no label, or one old decision would count twice.
- The rules compare *headings* (the text of section 6), never categories: they run before he has said what a heading means.

**Labels.** A row gives one, for the category of its heading, if its sort is `Payment` and
1. it is `To`: one label for each charge, under the merchant of the charge; or
2. it is `Open` for another reason than two headings, or `Unmatched`, and its text has a key **equal** to that of a charge of any year, all such charges being of one merchant: one label under that merchant (`How::Key`); or else his name leads the shop's name, or the shop's name leads his, as bank text has it (`Account::find`: his words and the shop's, without the opening words of the bank and small words, the one the leading words of the other; **one word alone only with six letters, on either side**), and every shop for which that holds is of ONE merchant: one label under that merchant (`How::Word`); or else his name is proved (rule above) for exactly one merchant. One common word is no shop: `Bowen Tree` is not `COPPER TREE`, `Insurance` is not `PET INSURANCE CO`, `Dana` not `DANA POINT FUEL`. `Orla` with `ORLA 0042 SPRINGFIELD MO` gets none: nothing in the key tells `SPRINGFIELD` from a name, so a short name of one word is left out. A name that agrees with charges of two merchants gives none. The join rules keep their one word, because there the amount agrees too. A label by his word teaches the shop only; it joins nothing.

No other row gives a label. A join never files, never holds a charge and never changes a figure.

## 6. Categories
A *heading* is the text over or under a column, or that of a *Lines* sheet, compared without capitals, accents, spaces and punctuation, with `&` read as `and`.

**One screen, one click**, "Your categories": each heading of the workbooks in use that has a row and no answer yet, newest workbook first, with its years, number of rows, three most frequent shops, and one choice: one of his categories · a new category of this name · *no cost of the business*.

| Proposed | When, in this order |
|---|---|
| an existing category, or a heading of the newest workbook | the compared texts are equal |
| the same | one text begins with the first word, of 4 or more letters, of the other |
| the same | at least 3 shops, and at least half of the heading's rows, are at shops the newest workbook has under that one heading |
| a new category of this name | nothing of that |

- Two proposals at the same step are none: he picks. *No cost of the business* is never proposed.
- The click stores the new categories (`CategoryKind::Expense`) and one answer for each heading, all or nothing. It holds for all workbooks, those added later too.
- **Until he has answered, no row of that heading gives a label.**

## 7. What it feeds, and what happens without a click
**Suggestions.** `Ledger::suggestion` hands `Labels::of` to `history::suggested` in place of today's empty list, leaving out labels of charges he has filed himself, or one purchase would count twice. So a shop his workbooks file one way, twice or more, stands in his list of shops filed before (`Todo.suggested`), ticked and with one button. What he accepts is stored as today (`h:offered`) and is never a checked row. `history::fits` and `Record` get nothing from a workbook. No suggestion changes a figure.

**The one way to move a payment.** On a card he said is only personal, step 8 of `W2-filing` section 6 files charges as `Personal`, unless his own filings say the shop is a cost. If only his workbooks say so, the charge should be asked about: a cost lost as personal gives no sign. **Step 8 does not read workbooks for this.** It reads a stored answer, `h:AskAgain` about that charge, and then gives `NotFiled` with the note `CardIsPersonal(category)`. So a place never depends on whether a workbook can be read today.

`Books::past_due(exported)` finds the charges that are `Personal` by step 8, whose suggestion with the labels is a business category, and that never had an `AskAgain`, live or undone. The reader thread asks for it when its queue is empty, every `past-workbook` has been read or has failed in this run, and the records or the labels have changed since the last time. Then (with at least one year looked at; the set is read inside the job that holds the records):

| The year of the charge | What happens |
|---|---|
| exported | nothing, ever. No export exists yet, so `exported` is an empty set until W3 passes the exported years |
| begun (D24; `Ledger::begun` of `W3-screens` section 5.1, which Task 6 adds as defined there if it is not on `main` yet), also any year he has looked at in this run (the page has asked for it; a look that carries a year counts, whatever it is for), also after he looks at another | nothing is stored. He is asked: "Your workbooks list 4 payments of 2024 as costs, on a card you said is only personal." with the changed figures. *Put them under "To sort"* stores the answers; *They are personal* stores that, and they are not asked about again |
| any other | stored in one click, and he is told (`also_changed`, with the workbook that gave most of them): "4 payments of 2022 are now under 'To sort': your workbooks list them as costs, and the card is only personal." with **Undo**. After Undo they stay personal for good |

**What happens without any click of his.** Before any unread paper, the reader takes each `past-workbook` whose rows are not in memory and hands them over with `set_book`; its outcome is stored again only if it differs.

| When | Places | Suggestions | He sees |
|---|---|---|---|
| Ordinary start | the ledger opens at once, from the records alone: all as he left it. **Until the page has asked for a year, the reader moves nothing:** he is about to see one | from his own filings; those of a workbook join them as each is read, before new papers are | "Reading your workbooks" in the status |
| A workbook cannot be opened at start | none moves | those of the other workbooks | `document_missing`, or it is tried again after 60 seconds, as for any stored file |
| It stops the reader twice | none moves | it gives no labels until the next reader version | `reader_stopped` on the document |
| `read::VERSION` rises | none moves by the reading; new findings go through `past_due` | from the new reading | the new outcome of the document. If it is no `past-workbook` any more, his answer about it stays and has no effect |
| New papers come, or one is taken out | as in `W2-filing`; then `past_due` | worked out again in the same step as the ledger | the table above |
| A workbook is taken out, or he gives it or a heading another meaning | none moves. What was put under "To sort" stays there until he files it or uses Undo | changed at once | the changed lists |

**Interfaces**
```rust
// read/book/{mod,open,sums,shape}.rs        no clock, no file, no network
pub enum Outcome { Past, Blank, Other, Old, Damaged, TooLarge }          // `Refused::Book`; name(): the stored names of section 2
pub enum BookError { Old, Damaged, TooLarge, Resaved }                   // Resaved is stored as `Refused::Reader(Refusal::Resaved)`
pub struct Book { pub outcome: Outcome, pub sheets: Vec<Sheet> }         // Past, Blank or Other
pub fn read(bytes: &[u8]) -> Result<Book, BookError>;
pub fn cell(bytes: &[u8], at: &Region) -> Result<Option<String>, BookError>;                 // for the page view and G5
pub struct Sheet { pub number: u32, pub name: String, pub shape: Shape, pub rows: Vec<PastRow>, pub totals: Vec<Total>, pub outside: Vec<Region> }  // outside: "not in your total"
pub enum Shape { Columns, Lines, NoTotals, Summary, NoAmounts, Hidden }                        // the last four: not used, no rows
pub struct PastRow { pub at: Region, pub name: Option<String>, pub day: Option<Date>, pub day_text: Option<String>, pub paid_with: Vec<String>,   // paid_with: runs of 4 to 6 digits
    pub heading: String, pub amount: Money, pub times: u32, pub sort: Sort }   // at: the cell of the amount; amount: of one payment, money out is positive; times: 1 or more
pub enum Sort { Payment, Several, Empty, Sum, Shared, Estimate, Refund }
pub struct Total { pub at: Region, pub heading: String, pub says: Money, pub adds: Money }

// file/past.rs        pure: plain structs in, plain structs out
pub struct RowId { pub document: DocumentId, pub sheet: u32, pub row: u32, pub column: u32 }
pub struct Row<'a> { pub id: RowId, pub year: i32, pub row: &'a PastRow }                    // year: the one he gave the workbook
pub struct Text { /* text and key, private */ }                                              // Text::new(text) reads the key; Text::known(text, Option<Key>): the ledger has read it. A text without a word has no key because it has none, never because it was left out
pub struct Payment { pub id: TransactionId, pub account: AccountId, pub day: Date, pub amount: Money, pub texts: Vec<Text>, pub merchant: u32 }   // amount: positive for money out, as `PastRow.amount`; the caller gives only charges a row may be (section 5)
pub struct Known { pub endings: Vec<(String, AccountId)> }                                   // `Input::endings`
pub enum Joined { To(Vec<TransactionId>), Open { two_headings: bool }, Carried, Unmatched }
pub fn join(rows: &[Row<'_>], charges: &[Payment], known: &Known) -> Vec<Joined>;            // one for each row, in the order given; `sort` other than Payment: Unmatched. A row on two sheets has the same `To` twice: equal answers of one unit are one payment
pub fn join_counted(rows: &[Row<'_>], charges: &[Payment], known: &Known) -> (Vec<Joined>, usize);   // and how many things it looked at
pub fn learn(rows: &[Row<'_>], charges: &[Payment], known: &Known, headings: &BTreeMap<String, CategoryId>) -> (Vec<Joined>, Labels);   // the answers and the labels of one run: the one way to make `Labels`, so that they are of the same rows
pub enum LabelId { Charge(TransactionId), Row(RowId) }
pub struct Label { pub id: LabelId, pub merchant: u32, pub year: i32, pub text: String, pub category: CategoryId, pub how: How }
pub enum How { DayAndName, NameAlone, Times, Key }                                            // by which rule the row was joined; `Key`: not joined, its text has a shop's key. Counted by the check, decides nothing
pub struct Shop { pub merchant: u32, pub name: String, pub business: Vec<(CategoryId, u32)>, pub years: Vec<i32> }   // name: the text most rows have
impl Labels {                                                                                // made by `learn` only; a heading he said is no cost of the business must be absent from `headings`
    pub fn all(&self) -> &[Label];
    pub fn of(&self, merchant: u32, filed: &dyn Fn(&TransactionId) -> bool) -> Vec<history::Past>;
    pub fn shops(&self) -> &[Shop];                                                          // most rows first
}
// file/ledger.rs
pub struct PastDue { pub year: i32, pub charges: Vec<(TransactionId, CategoryId)> }
impl Ledger { pub fn labels(&self) -> &Labels; }                                             // `Input.books: BTreeMap<DocumentId, Arc<Book>>` holds what the reader thread has read
impl Books {
    pub fn set_book(&mut self, document: DocumentId, book: Option<Arc<Book>>) -> Result<(), QueryError>;
    pub fn past_due(&self, exported: &BTreeSet<i32>) -> Result<Vec<PastDue>, QueryError>;
    #[cfg(feature = "check")] pub fn past_rows(&self) -> Vec<(RowId, i32, PastRow, Joined)>;     // the rows in use with their year and join
}
```
`Label` has no amount, so none can reach a figure. The books stand in the ledger's `Input`, as `asked` does, and `Labels` is made at the end of `Ledger::new`: so it can never lag, and no place can depend on it. **Which charges a row may be** (built in `ledger.rs` from the settled places, so a label may read a place and no place a label): not a `Hold` or `Pending`, money out, a merchant, and every piece of it `Business`, `Personal`, `SetAside` or `NotFiled`: so not held by the model, another company's, a side of a settled pair, nor a twin. **Texts** take their keys from `Input.keys` or from the keys the merchants of the ledger read, and are never read again. **`past_due`** also leaves out a shop he has a rule for, which is his own word like a filing; "never had an `AskAgain`" is read from every answer of that class, undone or not (`Model::asked_again_ever`). Step 8 reads `AskAgain` after his own filings and never a label. **Rows with amounts** leave `harvest-core` through `Books::past_rows()` only, behind its cargo feature `check`, which `harvest-cli` alone turns on. `harvest_core::HAS_CHECK` is `cfg!(feature = "check")`, and a test of `harvest-app` asserts it is false.

`W2-suggest` can take each label as a `PastCategory`, with `id` the text of the charge's IRI or of the `RowId`; that is a task of that spec.

**Answers.** Additive, in the form and with the shapes of `W2-filing` section 3, all in `g/shared`. They join **model version 1**: `MODEL_VERSION` on `main` is 1, no release has been made, and D25 keeps his real records out until this is done. If a release has gone out before Task 5 merges: stop and report.

| Term | Properties | Says |
|---|---|---|
| `h:PastBook`, about a document | `h:year` (0 or 1) | this is my workbook of that year; without a year: it is not one |
| `h:Heading`, about nothing | `h:text` (the compared form), `h:category` (0 or 1) | what a heading means in every workbook; without a category: no cost of the business |
| `h:AskAgain`, about a charge | `h:category` (0 or 1), `h:by` (0 or 1: `"workbook"`) | ask him about this charge, his workbooks say this category; without a category: he said it is personal. `h:by` where no click of his stored it |

The highest number wins for one document, one heading, one charge. Of several documents with one year, the one with the highest-numbered answer is used; the command stores the one he picked last. An answer about a document or charge that is gone is none until it is back. `Decision` gains `PastBook(DocumentId, Option<i32>)`, `Heading(String, Option<CategoryId>)` and `AskAgain(TransactionId, Option<CategoryId>)`; `BuildError` gains `YearOutOfRange` (not 1990 to 2999).

**Commands**, in the form of `W2-filing` section 11:
```ts
past(): Read<{ reading: number; books: BookLine[]; headings: HeadingLine[]; again: Again[] }>   // reading: workbooks still to be read
type BookLine = { document: string; name: string; added: number; year?: number; proposed?: number; dates_say?: number; rows: number; not_used: { sheet: string; why: string }[]; in_use: boolean; not_mine: boolean };
type HeadingLine = { heading: string; name: string; years: number[]; rows: number; shops: string[]; proposed?: { category: string } | { as: string } | { new: string } };   // as: another heading on this screen
type Again = { year: number; charges: string[]; changes: Change[]; seen: string };
choose_books({ books: { document: string; year: number | null }[]; last: string[] }): Filed     // last: the one he picked of each year with two; else `two_of_a_year`, with only_in: rows that each alone has
set_headings({ headings: { heading: string; to: { category: string } | { new: string } | null }[] }): Filed
say_again({ year: number; charges: string[]; ask: boolean; seen: string }): Filed               // the figures have moved: `also_changes`, nothing stored
```
`choose_books` and `set_headings` change no figure, so they take no `on`.

## 8. The check
On the maintainer's Mac only:
```
harvest-cli past-check --year YEAR --papers DIR --books FILE --out DIR
```
`--books` is a text file outside the repo: each workbook's path and year, then heading and category, tabs between. It stands in for his clicks. `--papers` is filed into records of its own, as `effort` does, and those are removed at the end. The command exists on macOS only (`cfg`); on Windows it prints "past-check runs on macOS only" and ends with code 2. **It refuses an `--out` folder** that is not empty, that others can read, that has a `.git` in it or in a folder above it, or that is, after links are followed, inside one of these of the home folder: `Desktop`, `Documents`, `Library/Mobile Documents`, `Library/CloudStorage`, `Dropbox`, `Google Drive`, `OneDrive`.

- **On screen**, counts only, no name, amount, heading, date or path, in a fixed order: workbooks by outcome; sheets by shape; rows by sort; totals that fit and that do not; rows by join rule, by key (`rows-key`), by word (`rows-word`), open, carried over, unmatched; labels joined, by key and by word (`labels-word`); shops. Then **the reach**: of the payments of `--year` that ask what they were for, the share, by number and by money in whole per cent, at a shop with a label from a workbook of an *earlier* year. Two runs give the same bytes.
- **In the folder**, `pairs.tsv`: each joined row with its rule, the year of its workbook, sheet, cell, text, day and amount, and the text, day and amount of the charge with its paper and page. The maintainer reads it. A text that begins with `=`, `+`, `-` or `@` gets a `'` before it. At its end, one line for each label by key or word: rule, year, sheet, cell, text, and the first text of that shop's payments under `payment`, so that he can see whether the two are one shop. Papers that fit several accounts by rule (`WhichAccount`) are filed to the account whose papers came first that the records accept, never the first of a list in the order of random ids, so that two runs give the same counts (`take`, shared with `effort`).

## 9. Generator
`harvest_synth::workbook::make(&BookPlan) -> MadeBook`, seeded; the truth (rows, cells, sorts, headings, joins) is written from the plan, never read from the file. It writes the container with the `zip` version `calamine` uses, and the XML by hand: a crate that writes good files cannot make the flaws below. Its layouts, headings and names are invented and **must not be modelled on the real ones**.

| Part of a plan | Values |
|---|---|
| Shape | `Columns` with the total above or below, 5 to 16 categories, one or several such sheets, some with one amount only; `Lines`; `Summary` by links, by sums along rows, or as a **typed copy of the other sheets' totals**; `Blocks` (months side by side, no sheet the reader knows); mixed in one workbook |
| Rows | bank text, own words, a name carried down over a block of 8, no name, names to the right of the amounts; days real, as text, as words, none, of the year before, **of the next year**; how often 1 to 12, and 2.5; refunds; shared bills; two categories; a number outside the sums |
| Traits | signs turned; 1904 dates; formulas shared down and to the right; a grand total along a row; a hidden sheet; merged titles; headings at the top only, or a note under each total; rows with a style and no content; two sheets with one title; one payment on two sheets; headings that change from year to year; begun as a copy of the year before; a year in the file name, right, wrong or none |
| Flaws | `CutFile`, `PartTwice`, `NoWorkbookPart`; `SizesLie`, `UnpacksTooLarge`, `TooManyCells`, `LongCell`, `WideSums` (many sums over whole columns), `WideShared` (one long shared formula over many cells), `ManyFormulas` (shared and other formulas too long only together), `SharedPart` (two sheets that read one part); `Password`, `OldForm`; `ResavedExport`; and, no error: `FarCorner` (cells at A1 and the last corner), `TotalWrong`, `NoResults`, `ErrorCells` |
| Family | `years`: 3 workbooks and the papers of `household` for the last two, with some papers left out, **shops that share a word of 5 letters, a shop the bank writes in two ways, a shop it shortens so that no word of it is his (`MARKET_SHORT`: his rows prove the name), another shortened in so few rows that they cannot (`STATIONER_SHORT`: only the nearer-payment rule protects them)**, and the truth of every join. A title row may also say its total (`BookTrait::TitleTotal`) |

## 10. Tasks
Each is one builder, one sitting, one branch, one pull request with an independent review. Tests come first and are seen to fail on their assertion. New files have 95% line coverage each, on Windows and Mac; an arm no test can reach is removed, not excluded. Each builder's brief says: every git command that changes something is its own call, with `git -C <absolute path>`. All start from `main` with Part D.

| Task | Files | Waits for |
|---|---|---|
| **1. Generator** | `crates/synth/src/{workbook,lib}.rs`, its `Cargo.toml`, two files in `fixtures/synthetic/`, `crates/cli/tests/read.rs` (it counts them) | nothing |
| **2. Open safely**, and all types of `read/book/` | `crates/core/src/read/book/{mod,open}.rs`, `read/mod.rs`, `Cargo.toml`, `THIRD-PARTY.md`, `tests/book_open.rs` | 1 |
| **3. Shapes** | `read/book/{mod,sums,shape}.rs`, `tests/{book,private_book}.rs` | 2 |
| **4. Join** | `file/{past,mod}.rs` (`join`, `Labels`), `tests/past_join.rs` | 1, 2 |
| **5. Answers** | `model/{said,vocab,build,answer,books,mod}.rs`, `ontology/*.ttl`, `tests/{model_said,books}.rs` | 2 |
| **6. Labels in the ledger** | `file/ledger.rs`, `model/books.rs`, `lib.rs`, `Cargo.toml` (`check`), `docs/specs/W2-filing.md` (step 8 and "no workbook rows yet"), `tests/{past,ledger_speed}.rs` | 3, 4, 5 |
| **7. The check** | `crates/cli/src/{past_check,main,lib}.rs`, its `Cargo.toml`, `tests/{past_check,private_past}.rs` | 6 |
| **8. Intake** | `core/src/kind.rs`, `read/mod.rs` (`VERSION`); in `app/src-tauri/src/`: `intake/{read,mod,listing,engine}.rs` and tests; in `app/src/`: `messages.ts`, `ipc.ts`, `screens/Documents.tsx`, `contract/*` | 6, and the figures of 7 |
| **9. His questions** | in `app/src-tauri/src/`: `filing/{call,change,views,mod,contract}.rs`, `intake/{read,filing_calls}.rs`, `filing_commands.rs`, `main.rs`, `updates_app.rs`; in `app/src/`: `ipc.ts`, `messages.ts`, `contract/*`, `sent.test.ts` | 8 |

3, 4 and 5 can be built side by side. 7 and 8 share no file, but 8 is merged only after the figures of 7 are accepted. The screens are drawn in W3.

**The spike of Task 2 is done** (2026-12-24, calamine 0.40.0 without default features, on Windows): `.xlsx` is read, hidden and very hidden sheets are named, 1900 and 1904 dates are right. A dependent cell of a shared formula gives no text of its own; `expand_shared_formula` gives it, for a sum shared across a row and a product shared down a column. Section 3 rule 2 says how. Task 2 holds each of these in a test.

**Tests**

| Id | Task | Test | Expect |
|---|---|---|---|
| K1 | 1 | `the_generator_is_seeded` | one seed, the same bytes on both systems; the truth of a plan written by hand equals the expected rows |
| K2 | 2 | `cells_by_hand` | one cell of each type: exact place, money, day. 64.069999999999993 is 64.07 and not rough; 7.345 is 7.35, rough; -7.345 is -7.35; both calendars give one day; `3/4/25` is 4 March; "monthly" is words; a formula without result is nothing |
| K3 | 2, 3 | `each_flaw_has_its_error` | `Old`: `OldForm`, `Password`. `Damaged`: `CutFile`, `PartTwice`, `NoWorkbookPart`, `SharedPart`. `TooLarge`: `SizesLie`, `UnpacksTooLarge`, `TooManyCells`, `LongCell`, `WideShared`, `ManyFormulas`, and in Task 3 `WideSums`. `Resaved`: `ResavedExport`. It asserts **work, not time**: a counter shows that unpacking stopped within one buffer of the limit, and that `FarCorner` visited two cells and reads well |
| K4 | 2 | `no_bytes_panic`, property | 20,000 cut, bit-flipped and spliced files: an answer or an error, no panic |
| K5 | 3 | `formulas_by_hand` | `SUM(C3:C9)`, `sum(C1,C4)`, `C1+C4`, `$C$1`, `=B3*C3`, `PRODUCT(B3,C3)`; an unknown function of two cells is a product if the result fits, else other; `SUM(X!A1)`, `SUM(C1*2)`, `IF(..)`, 5,000 brackets: other, no stack used up. A sum shared and shifted right, a product shared and shifted down: each cell its own cells |
| K6 | 3 | `each_shape_reads_whole` | every shape, trait and row of section 9: rows, sorts, headings, totals and cells equal the truth; `book::cell` gives back the text at each place. Among them: the typed copy of totals is a summary; a grand total along a row leaves *Columns*; a sheet with one amount is *Columns* beside a full one and *no totals that fit* alone; a block of 8 without names carries the name down, and not past the next name; names to the right; a number outside the sums is in `outside`; headings at the top only and a note under the totals (generator traits); two blocks one over the other, a typed overview of other sheets, a list of payments with a total at the end of each line, a hidden sheet that changes nothing on the others, and one sum of 900 areas (tests of their own in `book.rs`) |
| K7 | 3 | `words_decide_nothing`, property | every heading, title and sheet name replaced by random letters: the same shapes and rows |
| K8 | 3 | `a_wrong_total_is_told` | the rows stay, `says` and `adds` exact. More than half wrong: *no totals that fit*. A blank one: `Blank`. `Blocks`, and *Columns* whose totals are typed: `Other` |
| K9 | 4 | `join_by_hand` | one case for each line of the table in section 5. 5 days joined, 6 not. One cent off: unmatched. A day of the next year in a workbook of this one: joined. Two rows, one charge: open. 13.40 five times with 5 charges: five; with 4: open. A twin: the row that stands. An equal amount of another shop the same day: unmatched. A row that names a card: only its charges |
| K10b | 4 | `a_nearer_payment_of_the_same_amount_is_never_passed_over`, `a_name_his_rows_prove_agrees`, `what_could_prove_a_wrong_name`, `a_label_by_his_word_teaches_the_shop_and_joins_nothing`, `the_new_rules_keep_the_steps_linear` | each rule of the check of 2026-12-24 by hand, in both orders of the input; K11 holds no wrong join and no label of another shop over 500 families |
| K10 | 4 | `names_by_hand` | the two examples of section 5. His word at the start of a longer word of the charge (`Cedar`/`CEDARBROOK`, `with`/`WITHDRAWAL`, `Vans`/`VAN SERVICE`): no. Bank text that shares words with another shop (`CEDAR HILL HARDWARE`/`CEDAR HILL BAKERY`), also where its own paper is missing everywhere: no. A shop the bank writes in two ways, one the leading words of the other: yes. A word that is a whole word of the texts of 10 merchants: no; of 9: yes. The same for 10 and 9 names of the workbook. Also `n_times_means_one_shop` and `a_crowd_is_open_and_costs_little` |
| K11 | 4 | `any_order_gives_the_same`, property | 500 `years` families, rows and charges shuffled: equal; **no join that the truth does not have**, and at least 90 in 100 of those it has where row and paper both exist. The families are honest: one row in six has no day, and each row whose payment is on no paper (cash, or its paper is missing) meets a charge of the same amount and day at a shop with a like name that he did not list |
| K12 | 4 | `copied_rows_are_carried_over` | 40 rows not changed: 40 carried, no label; one of them really paid again in the year: joined |
| K13 | 4 | `labels_by_hand` | joined: the merchant of the charge. Not joined: an equal key gives a label, a key that only leads another does not, own words without a merchant do not, a key of two merchants does not. No heading answer: none. Each sort but `Payment`: none |
| K14 | 5 | `answers_and_shapes` | T1 to T4 and T14 of `W0-model` with the three classes; the new error; two documents with one year: the later answer; undo goes back to the other |
| K15 | 5 | `a_known_workbook_is_no_gap` | a year is complete with a `past-workbook` and a `blank-workbook` stored, and not with an `other-spreadsheet` |
| K16 | 6 | `labels_move_nothing`, property | 300 random sets of workbooks, answers and undos: `set_book` alone, `PastBook` and `Heading` change no place in any year; `Record` and `fits` are unchanged; the state equals `Books` opened afresh with the same workbooks |
| K17 | 6 | `asked_again_by_hand` | an only-personal card and a shop his workbooks call Pottery: `past_due` names it with its year. Stored: `NotFiled` with the note, also with **no workbook set**. Undone, or stored without a category: `Personal`, and never due again. His own filing wins. An exported year: never due. The shop filed personal by him elsewhere: not due |
| K18 | 6 | `his_answer_replaces_the_label` | a joined row says Pottery; he files the charge as Candles: `of` leaves it out; undo: it is back. Workbook taken out: labels gone; back: the same |
| K19 | 6 | `book_speed`, `#[ignore]`, release | the budgets below |
| K20 | 7 | `check_by_hand` | a `years` family: exact counts and reach, with the workbook of `--year` itself left out of the reach; no planted word on either stream; each reason to refuse `--out`: code 2, nothing written; a second run: the same bytes |
| K21 | 3, 7 | `private_book`, `private_past`, `#[ignore]` | on the Mac: targets in the private acceptance file, written before the run. Counts only |
| K22 | 8 | `each_spreadsheet_has_its_word` | each line of the table in section 2: stored name, `Code`, tone; none is "could not be read" |
| K23 | 8 | `a_workbook_that_cannot_be_read_at_start` | the sealed file is gone, or cannot be opened for a while: the ledger is open, every figure of every year as before, the other workbook's suggestions there, the code on the document; readable again: its suggestions are back |
| K24 | 8 | `a_workbook_that_stops_the_reader_at_start` | killed twice while reading it: `reader_stopped`, the other files are read, no figure changed; a higher version tries once more |
| K25 | 8 | `a_higher_reader_version_moves_no_place` | all workbooks read again; one is now `other-spreadsheet`: no figure changes, its answer is still there |
| K26 | 9 | `the_year_is_proposed` | name and days agree; differ: the name, with `dates_say`; no year in the name, or two: the days; neither: empty. Days of the next year do not change it |
| K27 | 9 | `two_versions_are_asked_about` | two files with one proposed year: no question. He gives both 2021: `two_of_a_year`, nothing stored; with `last`: that one is used |
| K28 | 9 | `headings_are_proposed` | one case for each line of section 6; two proposals at one step: none; one screen's click stores all or nothing |
| K29 | 9 | `a_begun_year_is_asked_first` | not begun: stored, told with a click to undo. Begun, also as the year at the top: nothing stored, `again` with its figures; `seen` of older figures: `also_changes`. The same after **new papers**, after a **higher reader version**, and not while a workbook waits to be read |
| K30 | 9 | `the_app_has_no_rows_with_amounts` | `HAS_CHECK` is false; no contract file holds a path or an amount of a workbook |

**Done when**, besides its tests and the commands of `W2-filing` section 12:
- **1:** the maintainer has compared the invented layouts with the real ones, by eye: none is a copy.
- **2:** the pull request gives the growth of the Windows installer, the output of `cargo tree` for the new crates, and **a list of the new crates that contain `unsafe`**, `atoi_simd` among them, each with what it is used for; `tools/network_crates.sh` passes. Over 1.5 MB more in the installer: stop and report.
- **3:** the maintainer has run the reader over the real workbooks (`private_book`). An exception is named and decided before Task 6 starts.
- **7:** the maintainer has read every pair of one year. A wrong pair means the rule for names in section 5 is made **tighter**, once; the reading of sheets is never loosened to gain joins. If one is still wrong after that: stop and report. The reach is at or over the floor the maintainer wrote down before the run; if not, Tasks 8 and 9 wait for a decision.
- **9:** the invented family goes from dropped files to `Todo.suggested` by commands alone.

**Speed**, 95th percentile on the Windows runner; if one is missed: stop and report. One workbook that unpacks to 2 MB, opened, checked and shaped: 150 ms. `join` and `Labels` in full, 6,000 rows and 12,000 charges: 30 ms, on top of the 40 ms of the ledger. One answer about workbooks: 300 ms. The start waits for no workbook, so S1 is not touched.

## 11. Decisions
**Decided 2026-12-24.** Old `.xls` files are not read: he is asked to save them again (section 2). This reader does not wait for a process of its own, on two conditions: every read, also at start, runs under the started-mark, and the cells added are limited (section 3). A workbook may put a charge of an only-personal card under "To sort", never in an exported year, and in a begun year only by D24 (section 7). Rows without a category and payments he did not list teach nothing in v0.1 (section 12). G2b compares as the plan says; this spec adds nothing to it.

**Left open.** Nothing waits for these but what is named.

- *Owner, on the screens:* which year each workbook is, which of two is the last one, and what each heading of an old year means today. Recommendation: HARVEST proposes, he confirms.
- *Maintainer, before Task 7 runs on real files:* the floor for the reach, under which Tasks 8 and 9 are not worth building now. Recommendation: write down one number for payments and one for money first, in the private acceptance file; if missed, look at nicknames (section 12) before the screens.
- *Maintainer, before Task 9 is merged:* who draws the screens. `W3-screens` does not have them, and D25 waits for them. Recommendation: one more page task there after Task 9, one page with the three parts of `past()`.

## 12. Later, facts and risks
**Later work**, each picked up only when its condition is true:

| Left out | Picked up when |
|---|---|
| A copied list whose totals beside it name single cells ("picked cells") | a real workbook that matters is `other-spreadsheet` for this reason |
| Nicknames learned from joined amounts | the reach is under its floor, and a run on the Mac shows they lift it without one wrong pair. Rule to start from: at least 3 rows on 3 days, nine tenths of the name's rows at one merchant, and labels only for the rows it joins |
| "Left without a category" as personal, after his click | he has filed a year and `suggest-check` still lacks personal answers. Only rows whose amount goes the way of the sheet's costs; no shop ticked at first |
| "Payments he did not list" as personal, after his click | the same, and he has said that workbook was finished. Never the newest workbook, never one with a carried-over row, nothing ticked at first, and never part of a percentage that can file |
| Which account a sheet is | labels are needed for each account, that is with one of the two lines above |
| Typed totals as proof of a sheet | a real sheet is *no totals that fit* only because its totals are typed |
| A message of its own for formulas saved without results; they are read as nothing | such a file turns up |
| `labels.tsv` for `suggest-check` and `effort` | `W2-suggest` Task 9 is built. Labels that rest on amounts are marked there and never count for G4 |
| The lists for G2a and G2b: unpaired rows with their reason, and each category's total made up to the cent | the export of W3 exists. They are needed before G2 is signed |
| A sealed copy of the rows, to read no workbook at start | reading them takes longer than he waits before sorting |

**For W3:** the export passes the exported years to `past_due` and adds them to `Ledger::begun`, and tests that no workbook moves a place in one.
**Out of scope:** amounts, income or mileage from a workbook as entries; months side by side and any sheet without sums; layouts he would explain by hand; `.xlsb`, `.ods`, Numbers; notes on cells and colours; writing workbooks (W3).

**Verified 2026-12-24** by reading source and with a draft in Python: what section 3 says of the crates; that the streaming reader has value and formula in one pass, and that opening a file reads all shared texts without a limit of its own, hence rule 1; that the shapes of section 4 can be found by sums alone. The spike of Task 2 compiled and ran what section 10 says of it. **Not verified:** no hostile file was tried; the size in the installer; all speeds; every threshold is chosen.

**Risks**
- *A wrong join teaches a wrong label.* Names must agree by the strict rule, nothing files from it, and he sees each shop before he accepts. K11 and the reading of all pairs of a year are the guard.
- *A shop that changed sides.* Labels of many years make a shop look mixed, and then nothing is suggested. That is the careful side.
- *A notice is lost when the app closes first*, as for papers (`W2-filing`, Part D). The payments stand under "To sort" with their note.
