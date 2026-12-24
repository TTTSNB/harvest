# W1-exports: read exports of payment apps, a bank account and a card

Plan: `docs/plan/PLAN.md` D5, D14, section 3 (Readers, Transfers), section 4 (1 to 4), gates G1b, G1c, G2, G5. Builds on `W0-reader`, `W0-model` and `W1-intake`. Written 2026-12-23, reworked once the same day after an independent review. This file is public. Every example in it is invented, and layouts are named by shape.

**Questions for the owner: none.** In `pay-list` a minus is money he paid (confirmed by the maintainer on the real file).

## 1. Goal and parts
A CSV export files into the records like a statement: each amount leads back to a row and a cell, each charge has one identity however many papers show it, and every answer can be undone. A file that proves less than a statement says so, and one that proves nothing is asked about once.

| Part | What | Needs on `main` |
|---|---|---|
| **A. Reader** (sections 3 to 5) | table reader, six layouts, proof, generator, command | `W0-reader` |
| **B. Model** (6 to 8) | cells as places, new proofs and kinds, pairing of exports, accounts, acceptance | Part A with E10b done; `W0-model` merged and its fix task closed. The builder reads `check.rs` and `pair.rs` again and reports any difference from section 7 before writing tests |
| **C. Questions** (9) | queue, wording, "are these the same account?" | Part B, `W1-intake` Part B |

One builder takes one part. Tests come first and are seen to fail on their assertion.

**Settled here, with the reason**

| Choice | Why |
|---|---|
| Our own strict table reader, about 80 lines, no crate | `csv` 1.4.0 accepts an open quote at the end of a cut file, text after a closing quote, and a lone carriage return, and it skips blank lines, which would shift row numbers (tried, section 12) |
| Every row is a line with a kind, or is set aside and shown | Nothing is dropped in silence, and the stored lines still add up to the stored balances |
| Money he holds is a negative balance | One equation and one sign rule for cards, apps and banks |
| An export covers only the days its rows show | A cut file cannot claim days it does not have |
| Exports may overlap; statements may not | An export begins and ends wherever he clicked. Its rows pair one by one |
| The app row says who was paid, so it is the charge; the bank or card row that fed the app only moves money | One rule for every app, whoever paid it in |

## 2. Files
| File | Content |
|---|---|
| `crates/core/src/table.rs` | bytes to rows of cells; nothing about money |
| `crates/core/src/read/{app_month,app_running,app_list,bank_list,card_list,pay_list}.rs` | one list of headings, words and forms for each layout (`app-running` has three forms in one file) |
| `crates/core/src/read/export.rs` | the walk they share, amount and date forms |
| `crates/core/src/read/{mod,prove}.rs` | the types of section 8, `read_table`, the new proofs |
| `crates/core/src/model/{intake,facts,pair,state,check,query,build,vocab}.rs`, `ontology/{harvest,shapes}.ttl` | Part B |
| `crates/core/src/model/same.rs` | Part C: two accounts that look like one |
| `crates/synth/src/table.rs`, `fixtures/synthetic/*.csv` | generator, and one ordinary file for each layout |
| `crates/core/tests/{table,exports,model_exports,private_exports}.rs`, `crates/cli/src/main.rs` | tests; the command |

No new crate, so `Cargo.lock` and `THIRD-PARTY.md` do not change.

## 3. The table reader
`table::rows(bytes) -> Result<Vec<Record>, Refusal>`. A record has its number and its cells as text, exactly as in the file after quotes are taken off: not trimmed, never evaluated.
- **Number:** counted from 1 as a spreadsheet shows it. Title rows and blank lines count; a line break inside quotes does not.
- **Quotes:** a quote may only begin a cell. Inside, `""` is a quote, and commas and line breaks are text. After the closing quote comes a comma, a line end or the end of the file. Anything else is `BadTable`.
- **Line ends:** CRLF or LF, also mixed. A lone carriage return outside quotes is `BadTable`. A last row without a line end is accepted.
- **Encoding:** UTF-8, with or without the mark at its start. Anything else is `Resaved`: no exporter here writes it, a spreadsheet program does.
- **Separator:** the comma. If no layout matches, but one would with `;` or a tab as the separator, that is `Resaved`.
- **Width:** from the heading row on, each row that is not blank has as many cells as the heading. A short last row, or an open quote at the end of the file, is `CutShort`; any other difference is `BadTable`.
- **Size:** over 20,000,000 bytes, 200,000 rows or 250,000 cells is `TooLarge`; cells are counted while reading. Reading 20 MB takes 0.08 s on the Mac.

**Saved again by a spreadsheet program.** Such a file has lost digits for good: a 19-digit id becomes `3.5E+18`, a date changes its form. No second form is accepted. In an id column, a cell such as `3.5E+18` or `4E+18`, or a file in which every id of 16 or more digits has only zeros after its 15th, is `Resaved`. A date in another form than the layout's is `BadDate`, and its text for the owner gives the same advice.

**Formulas** are text. `=1+1` in an amount cell is `BadAmount`; in a note it is a note. The workbook export (W3) must write every such text as text.

## 4. Layouts
**Recognition.** Among the first five rows, one holds the layout's *needed headings*, each exactly once, compared after trimming spaces at both ends. A heading with a service's name in it is matched by its other words (`Statement Period … Fees`). Layouts without a balance must also have exactly the number of columns given; for `app-month` the balance decides, and 19 or 22 is not required. Exactly one layout must match; none is `UnknownLayout`, two is `AmbiguousLayout`. After a match every problem is a refusal, never "unknown". Before one there is no other refusal: a text whose headings are not found is `UnknownLayout` whatever its quotes, line ends, encoding or size, so the headings are looked for leniently. File names are not looked at.

| Layout | Needed headings | Columns | Amount, date as printed |
|---|---|---|---|
| `app-month` | first cell blank, `ID`, `Datetime`, `Type`, `Status`, `Note`, `From`, `To`, `Amount (total)`, `Amount (tip)`, `Amount (fee)`, `Funding Source`, `Destination`, `Beginning Balance`, `Ending Balance`, `Statement Period … Fees`, `Disclaimer` | 19 or 22 | `+ $1,250.00`, `- $40.00`; `2025-03-04T10:15:00` |
| `app-running` | `Date`, `Time`, `TimeZone`, `Name`, `Type`, `Status`, `Currency`, `Balance`, and one of: `Gross`, `Fee`, `Net`; `Amount`, `Fees`, `Total`; `Amount` alone | any | `-40.00`; `03/04/2025` |
| `app-list` | `Date`, `Transaction ID`, `Transaction Type`, `Currency`, `Amount`, `Fee`, `Net Amount`, `Status`, `Notes`, `Account` | 14 | `-$40.00`; `2025-03-04 10:15:00 EST` |
| `bank-list` | `Transaction Date`, `Transaction Description`, `Amount` | 3 | `- $40.5`; `2025-03-04` |
| `card-list` | `Transaction Date`, `Post Date`, `Description`, `Category`, `Type`, `Amount`, `Memo` | 7 | `-40.00`; `03/04/2025` |
| `pay-list` | `Date`, `Type`, `Description`, `Amount` | 4 | `-40.000000`; `Mar 04, 2025` |

- **Forms are exact for each layout.** Commas may group by three. `bank-list` drops zeros at the end, so there two, one or no decimals are read. `pay-list` must have six decimals, the last four zero. Elsewhere two decimals are required. The `$` is as shown. Balances have a form of their own: in `app-month` `$1,250.00` or `-$40.00`, in `app-running` as the amount. Everything goes through one function, `read::printed(layout, cell, text)`, which `check::all` uses too.
- **Days** are the printed day. A time zone is never applied.
- In `app-running` any other column is allowed, because the user picks columns there and the running balance proves the amounts. Headings are matched whole, so a second `Balance …` column is not confused with `Balance`.

**Rows with an amount.** Each becomes a line. `reference` is the id cell, if it is not blank. `made` is the day; only `card-list` has `posted` too. `description` takes, in this order and each with its own cell, what is not blank:

| Layout | Description |
|---|---|
| `app-month` | the other side (`To` when he pays, `From` when he receives), `Note`; for a transfer, `Type` and `Destination` |
| `app-running` | `Name`, `Item Title`, `Type` |
| `app-list` | the heading beginning `Name of sender`, `Notes`, `Transaction Type` |
| the others | `Description`, else `Type` |

**Special rows**
- `app-month`: the title row holds his name in the app between `(@` and `)`; this is `Draft::holder`, required. The first row after the heading holds the beginning balance and no id. The last holds the ending balance, the fees and the disclaimer. Both are required, so this layout cannot be cut without notice. A row without an id elsewhere is `UnreadRow`.
- **Fees.** In `app-running` and `app-list` a fee that is not zero is a line of its own, of kind `Fee`, with the same day and id and the place of the fee cell; the other line carries the amount before the fee. On a row that is `Pending` or a `Hold`, the fee line has that kind too. In `app-month` a fee makes no line: the printed total already holds fee, tip and tax (measured: only then does the balance fit), and the line is that total. Its fee cell, if not zero, is kept on the line as `fee`, for W2. Tip and tax are not kept.
- **Zero.** An export row whose amount and fee are both zero changes nothing. It is set aside. A file without any line is `NoRows`.
- **Row sum.** Where a net or total column exists, amount plus signed fee must equal it, else `RowSum`. `app-list` prints the fee without a sign; it always lowers the net.
- **Other currencies.** Only `USD` rows become lines. In `app-running` rows of another currency are set aside, and their own balance must continue too. In the other layouts a currency that is not `USD` is `UnknownWord`.
- **Conversion.** A `General Currency Conversion` row in USD is what a foreign purchase cost him. If exactly one row in another currency, not itself a conversion, has the same date and time, its name joins the description with its own cell, and the kind is `Paid` or `Received`. Otherwise the kind is `Other`.

## 5. What a row means
**Signs.** As in `W0-model`: money that leaves him is positive, money that comes in is negative. So every layout here turns its sign, `card-list` included. `text` keeps what is printed. Balances of money he holds turn too: 100.00 in the app is stored as -100.00. Then previous balance plus lines equals new balance everywhere.

**Kinds.** Six are added to `Kind`. A kind is what the paper says, never a filing.

| Kind | From | Shown as | Asks him? |
|---|---|---|---|
| `Paid`, `Received` | app payments, bank rows, `pay-list`; by sign | Paid, Received | yes |
| `Transfer` | types `Standard Transfer`, `Instant Transfer`, `General Card Deposit`, `General Withdrawal`, `Withdrawal`, and those beginning `Bank Deposit to` | Moved between your accounts | no |
| `Hold` | `Account Hold for Open Authorization`, `Reversal of General Account Hold` | Held and released | no |
| `Pending` | status `Pending`, unless the type is a transfer or a hold | Not final yet | no |
| `Other` | a type that is not on the layout's list | HARVEST does not know this kind of row | yes |
| `Purchase`, `Payment`, `Credit`, `Fee` (exist) | `card-list`: `Sale`, `Payment`, `Return`, `Fee` | as before | as before |

- Payment types: `app-month` `Payment`; `app-running` `Mobile Payment`, `General Payment`, `Express Checkout Payment`, `Website Payment`, `PreApproved Payment Bill User Payment`, `Mass Pay Payment`, `Payment Refund`; `app-list` `P2P` (and `Account Notifications`, whose rows are zero and are set aside); `pay-list` `Payment`.
- **An unknown type** does not refuse the file: the balance or his acceptance covers the amount, and no rule may file `Other`. **An unknown status** does: it says whether money moved at all. Known: `Complete`, `Issued`; `Completed`, `Pending`; `COMPLETE`. Anything else is `UnknownWord`.
- A bank row is `Paid` or `Received` even if its text looks like a card payment. No name is ever used here; W2 finds the other side.
- `Kind::asks()` is false for `Transfer`, `Hold` and `Pending`. They have their own slots in `year_totals`, are never in "Needs review", and are never filed by a rule. This is behaviour 2 of the plan.
- **Not final for good.** A charge is *left pending* while all its current lines are `Pending`, he has not filed it, and no line of the account with the same id has a kind that asks. Each account with such charges has one item: "2 payments in *App* were not final when you downloaded. Download a newer export to count them." A transfer that is pending is a `Transfer` and is not in it.

**Paid straight from a bank or a card.** Some app payments never touch the app's balance. The paper names the other account: in `app-month` as `Funding Source` or `Destination`, in `app-list` as an `Account` ending in a space and four digits. That cell is kept on the line as `through`. The cell that decides in `app-month` is `Funding Source` when money goes out and `Destination` when it comes in. If it is blank or ends in ` balance`, the row moves the app's balance and `through` is empty; if it names something else, the row does not, and `through` is that name. The other of the two cells never decides: a transfer out names the bank in `Destination` and leaves `Funding Source` blank.

**Proof**, in `prove.rs`, which stays the only maker of a `Reading`

| Proof | Layouts | Must hold | What it cannot see |
|---|---|---|---|
| `Balanced` | `app-month` | beginning balance + lines without `through` = ending balance | an altered row that has `through`; an altered fee, tip or tax cell |
| `Running` | `app-running` | for each currency, each balance = the one before + net, in file order | rows cut off cleanly at either end; the first row's amount, unless a net column repeats it |
| `Listed` | `app-list`, `bank-list`, `card-list`, `pay-list` | each row reads exactly, and row sums hold | rows cut or altered anywhere |

A failed step in `Running` is `BrokenChain` at the later row. There is one formula for each layout, no tolerance and no second try. The period of an export is the first and last day on its rows, set-aside rows left out.

**What follows for him**
- `Balanced` and `Running` file without a question. The document page says what was checked: "Every row continues the balance. HARVEST cannot tell whether rows are missing before 3 January or after 20 December." Rows with `through` carry "The balance in this file does not cover this payment."
- `Listed` waits for one answer per file (section 7). The coverage calendar (W2) treats an export's days as covered only between its first and last row, so a cut end shows as a gap. It also compares the last balance of one running export with the first of the next.

## 6. Places, terms and shapes
**A cell is a `Region`.** `page` is the sheet, 1 for a CSV. `left` is the column and `top` the row, both from 1; `right` and `bottom` are one more. So row 14, column 9 is `"1 9 14 10 15"`. The literal, the order of lines, the row as the union of its cells, and "same place as before" all work unchanged: a cell overlaps itself by 1 and its neighbours by 0. Imported workbooks (W2) can use the same form.
- The reading says which it is: `h:method` is `"table"` instead of `"text"`. Anyone who shows a region asks the reading first.
- `Source` gains `Cell`. The page view opens the stored file with `table::rows` and shows the heading and the row; the heading is not stored.

**No records exist yet**, so `MODEL_VERSION` stays 1 and the terms below join version 1. If records exist when Part B merges, they come in as version 2. Nothing changes the meaning of an old term.

| Term | Use |
|---|---|
| `h:method "table"` | an export. In the model, `Paper::export` |
| `h:proof "running"`, `"listed"` | section 5 |
| six words of `h:printedKind` | `paid`, `received`, `transfer`, `hold`, `pending`, `other` |
| `h:fee` | fact of a line: the fee inside an `app-month` total. No total rests on it |
| `h:through` | on a line, text: the account that paid, as printed |
| `h:firstBalance` | fact of a statement: the balance printed on the row of the first line of a running export (a row set aside above it moved nothing). `h:newBalance` is the last one |
| `h:accountName` | fact of a statement: his name in the app, as printed |
| `h:Acceptance` | answer about a document: "this file is complete", with the figures he saw: `h:rows`, `h:out`, `h:into` (both money without a sign) |
| `h:NotAccount` | answer about a document, `h:to` an account: "this file is not from that account" |
| `h:by "rule"` | on an `h:AccountChoice` made by rule 3 of section 7 (reserved in `W0-model`) |

**Shapes.** The lists of methods, proofs, kinds and `h:by` grow. `Acceptance` is about one document and has its three figures once each. `NotAccount` is about one document and to one account. `h:through` is at most one and not blank. New, with target `h:Reading`, in the form of `OwnFiling`:
```sparql
# AcceptedList      h:reads ( h:proof ), ( h:under rdf:type )
SELECT $this WHERE { $this h:proof "listed" . FILTER NOT EXISTS { $this h:under ?a . ?a a h:Acceptance } }
```
Message: "A list without a total needs his word that it is complete."

```sparql
# AcceptedListAbout      h:reads ( prov:used ), ( h:under rdf:type ), ( h:under h:about )
SELECT $this WHERE { $this prov:used ?d ; h:under ?a . ?a a h:Acceptance . FILTER NOT EXISTS { ?a h:about ?d } }
```
Message: "The word a list is counted on is about that file."

**`check::all`.** In a reading of method `table`, each amount, fee, previous, new and first balance is read back with `read::printed` for its layout and cell, and compared after the turn of sign. For method `text` the rule stays as it is. Sums: `Balanced` leaves out lines with `h:through`. For `Running`, first balance plus the lines below the first line's row equals the new balance. `Listed` has no sum; the `rows`, `out` and `into` of the acceptance its reading is under are those of its lines (`acceptance`).

## 7. Filing an export
**Account.** In this order; the first that applies decides.
1. His choice, or the account the document already has.
2. *A name is printed* (`app-month`). An account whose papers in force print this name and this layout: that one. No account with this layout: a new one. Otherwise `WhichAccount`.
3. *Nothing is printed.* Candidates are the accounts that ever had a paper of a *kin* layout. None: a new account. Otherwise the file's lines are tried against each candidate by pairing rule 2. It is that account, by rule, when all of this holds; else `WhichAccount`, even for one candidate, because a second account of the same service is common:
   - at least 3 lines pair with one candidate, and none with another;
   - they are at least two thirds of the file's lines on the days that both cover;
   - the file does not reach the threshold of section 9 against any other account, kin or not.

   The rule writes an `h:AccountChoice` with `h:by "rule"`. The document shows it, and he can undo it or choose another. After an undo the rule is not tried on that file again: he is asked.

An account he has said this file is not from (`h:NotAccount`, while it stands) is chosen by no rule: not by the printed name, not by the card ending of a statement, not by pairing. He is asked.

The kin of a layout is itself; `card-list` and the three card layouts are kin of each other. **One change for statements:** today `by_rule` asks about every account that shows no ending. It now leaves out accounts whose papers are all exports of layouts that are not kin, or each new card would be asked about once an app is in the records.

**Acceptance.** For `Listed`, when the account is settled: `NotProven`, with the figures of section 9, if the document has no live acceptance with exactly the `rows`, `out` and `into` of this reading and the intake's `accepted` does not carry exactly these three (`ends` is not compared). His word is the figures he was shown: a word about other figures is no word, nothing is written and he is shown the new ones. Otherwise an `h:Acceptance` with these figures is written and takes the place of an older one in `h:under`. So undoing it takes the file out, a new reading with the same figures is not asked about, and one with other figures leaves the old reading in force until he answers.

**Pairing.** Rules 1 to 3 of `W0-model` section 5 hold, with these changes:
- **Classes.** `Hold` pairs only with `Hold`, `Transfer` only with `Transfer`, and every other kind only with every other kind. `may_consider` refuses the rest, so no rule and no question joins them. The type decides `Transfer` and `Hold` before the status is looked at. So a transfer that is `Pending` in one export and `Completed` in the next is a `Transfer` in both, and a pending payment and its final row are in one class.
- **Pending rows.** A pending row and its final row in a later export pair by id, else by day. Rules a, b and c each run first where line and charge are both pending or both not, then for the rest. Otherwise, with one pending and one final row of 40.00 on a day, the final row of the other export could take the pending charge and count a second time.
- **Amounts of one charge:** a line of kind `Pending` or `Hold` says what was expected. Beside a line of another kind it gives no amount and cannot make the charge `"sources-disagree"`, so a payment that came to another figure than its hold or pending row counts once, with its own figure.
- **Order of a transaction's lines:** those whose kind asks first, then those that are not `Pending` or `Hold`, then by proof (`balanced`, `running`, `total-only`, `listed`), then by number. `Row::kind` is the first line's, so a charge stops being pending as soon as one paper says so.
- *The table of periods* applies only when neither paper is an export and both have the same proof. Exports are never "apart" and never refused as `Replaces` or `Overlaps`.
- **`report-disagrees`** stays as it is for a statement and a report. It now also applies to every pair of papers of one account in which one is an export and whose days meet. There `sure(paper)` gives the days a paper surely covers: for a statement and a report as today; for an export the days after its first and before its last, because it may begin or end in the middle of a day. For a paper that prints only the day made, its last 10 days are left out too. A line is *alone against one other paper* when its charge has no current line on that paper; the result is kept per pair of papers, not per reading. It is asked about if its day is a sure day of the other paper, or if that paper has a line that day which is alone against this one. Lines of different classes, or with two references that differ, are never offered as one charge and do not count here.
- Lines of kind `Hold` and `Pending` are never asked about: they come and go between two exports. Nor is a line whose amount and day stand on the other paper as a `Hold` that is alone: the hold became the payment.
- If a fee equals its payment, both have one id and one amount. Both files list the payment first, so each finds its own.

**The cases of the plan**

| Papers | Pairs by | Result |
|---|---|---|
| A card's list beside its statements | day (made and posted both equal); undated fee | each charge once. In a month without a statement the list's lines are new |
| A year export beside monthly ones | id; without ids, the day | once |
| The same export taken in June and December | id or day | once, no question. The later file adds its new rows |
| Two equal charges in one list, two on the statement | day, one to one | two |
| 13.00 in the list, 12.50 on the statement, same day | nothing | `ReportDisagrees` |

**What he can see of it.** `DocRow` gains `known` (lines whose charge another paper in force shows) and `aside`: "139 rows: 120 were already here, 19 are new. 2 rows are not counted." So no row vanishes by being paired.

**Speed.** For an export, candidates of a line are looked for by its day, its reference and the undated lines, as `candidates` does today for a line with two days, and not by amount over all years. This is safe while no layout prints only a posting day. A list can hold a year: 700 lines are about 0.2 s of checks on the Mac by the figure in `W0-model`, so perhaps 0.75 s on Windows, once per file. That is accepted. The answer "Yes, the same account" files each moved list again and writes it: 1.8 s was measured on the hosted Windows runner for a list of 700 rows among 12,000 charges (2026-12-23), of which the comparison was 0.07 s. It is one click for a pair of accounts, so 2.5 s is accepted; no part of the comparison holds other clicks for more than 50 ms. If E16 passes 1.5 s the change must be split, which is a new design: stop and report.

**Between accounts: what W2 must do.** Nothing in this task links two accounts.

| Money | One side | Other side | W2 files |
|---|---|---|---|
| Bank or card into the app | app `Transfer`, negative | bank `Paid` or card `Purchase`, the opposite amount | both as `Transfer` |
| App to the bank | app `Transfer`, positive | bank `Received`, the opposite amount | both as `Transfer` |
| Card payment | card `Payment`, negative | bank `Paid`, the opposite amount | both as `Transfer` |
| App payment straight from a bank or card | app line with `through`, 50.00 | bank or card line, also 50.00 | the app line stands; the other is `SetAside` |
| `pay-list` payment | `pay-list` `Paid`, 50.00 | bank `Paid`, also 50.00 | the `pay-list` line stands; the other is `SetAside` |

1. Same amount to the cent, two accounts of one entity, at most 5 days apart, one line to one line. More than one possible partner, or `through` digits that fit another account: ask.
2. `through` names the account: its last four digits are compared with the endings of the accounts. For an account without an ending he says once which one is meant.
3. **His answer wins.** If the bank or card line is already filed as business, W2 does not touch it; it sets the app line aside and shows both. If both are filed as business, that is a question, and the export for the accountant stops until it is answered.
4. A transfer without a partner is never spending. It makes a "missing document" item for the other account.
5. No rule may file a line that has a possible partner before 1 to 3 are done with it.

**Until W2 exists** nothing files itself, and every slot of `year_totals` keeps its kind. The same 50.00 can stand under `Paid` for the app and `Paid` for the bank, both "not filed". So: no screen and no export may add slots of different kinds, and no release to the owner carries this reader without W2's matching. `docs/plan/PLAN.md` already puts screens in W3.

## 8. Interfaces
```rust
// table.rs
pub struct Record { pub number: u32, pub cells: Vec<String> }                // no text in Debug
pub fn rows(bytes: &[u8]) -> Result<Vec<Record>, Refusal>;
pub fn looks_like_text(bytes: &[u8]) -> bool;                                // no zero byte, and not a PDF

// read/mod.rs
pub enum Method { Text, Table }
pub enum Proof { Balanced, Running, TotalOnly, Listed }                      // in the order of trust
pub enum Kind { /* the eight */ Paid, Received, Transfer, Hold, Pending, Other }
impl Kind { pub fn asks(self) -> bool; }
pub struct Line { /* as before */ pub through: Option<Traced<String>>, pub fee: Option<Traced<Money>> }
pub struct Step { pub currency: String, pub net: Money, pub balance: Traced<Money> }
pub struct Draft { /* as before */ pub holder: Option<Traced<String>>, pub steps: Vec<Step> }   // steps: every row of app-running, not turned
pub enum Refusal { /* as before */ NoRows, CutShort, BadTable(Region), Resaved, TooLarge, UnknownWord(Region), RowSum(Region), BrokenChain(Region) }
impl Reading { pub fn method(&self) -> Method; pub fn holder(&self) -> Option<&Traced<String>>; pub fn first_balance(&self) -> Option<&Traced<Money>>; }
pub fn read_table(bytes: &[u8]) -> Result<Reading, Refusal>;                 // `read(pages)` stays for PDF
pub enum Cell { Amount, Fee, Net, Balance }
pub fn printed(layout: &str, cell: Cell, text: &str) -> Option<Money>;       // as printed, not turned
pub fn kin(layout: &str) -> &'static [&'static str];

// model
pub struct Intake<'a> { /* as before */ pub accepted: Option<Listing>, pub click: Option<&'a ClickId> }     // accepted: the figures he was shown; one click over several files, each its own change
/// Files again under `to`, all in one change set and one click. The error names the file; nothing is written.
/// A reading must be of the file it is given with (`OtherReading`): of the same layout and method, and, unless the
/// reader is newer than the one in force, saying what the paper in force says. A list keeps his word while its
/// figures are the same; else `NotProven`.
pub fn move_change(m: &Model, files: &[Intake], to: &AccountId, cx: &mut Context) -> Result<Built, (usize, BuildError)>;
pub struct Listing { pub rows: u32, pub out: Money, pub into: Money, pub ends: [u32; 2] }        // rows: lines; ends: first and last line in the file, the earlier day first
// BuildError gains NotProven(Listing), OwnAccount and OtherReading; Refused gains NotProven, name "not-proven"
// Decision gains NotAccount(DocumentId, AccountId)
// Source gains Cell { document, line, row: u32, column: u32, text: String }
// DocRow gains known: Option<u32>, aside: u32, pending: Option<u32> (charges left pending; None: could not be read), method: Option<Method>, proof: Option<Proof>

// model/same.rs (Part C)
pub struct LookAlike { pub file: DocumentId, pub accounts: [AccountId; 2], pub days: [Date; 2], pub same: u32, pub lines: [u32; 2], pub examples: Vec<[TransactionId; 2]> }  // the file's account first; at most 5
fn look_alikes(&self, touched: &[AccountId]) -> Result<Vec<LookAlike>, QueryError>;                 // Model
```
`OwnAccount`: `NotAccount` was given the account the file is on. `read::VERSION` goes to 2 with Part A, and `readings.txt` gets its line. `Paper::total_only` becomes `proof` and `export`; every place that asks `total_only` is gone over by hand (`pair`, `intake`, `check`, `state`).

**Refusals in plain words**

| Name | He reads |
|---|---|
| `unknown-layout` | HARVEST does not know this kind of table yet. The file is kept. You can report it, so that it can be added. |
| `resaved`, and `bad-date` in a table | This file seems to have been opened and saved in a spreadsheet program, which changes numbers and dates. Please download it again and add it without opening it. |
| `cut-short` | This file stops in the middle of a row. Please download it again. |
| `bad-table`, `bad-amount`, `unread-row` | Row 14 of this file cannot be read safely. Nothing from this file was counted. + |
| `unknown-word` | Row 14 uses a word HARVEST does not know, so it cannot tell whether the money moved. + |
| `row-sum`, `broken-chain`, `balance` | The amounts in this file do not add up at row 14 (for `balance`: to the balance it prints). + |
| `no-rows`; `too-large` | This file has no payments in it. This file is too large for HARVEST to read, so nothing from it is counted. Download a shorter time, for example one year, and add that file. |

`+` stands for: "The file is kept. Please download it again. If a fresh download gives the same message, you can report it."

**Command.** `harvest-cli read` also tries files for which `looks_like_text` holds. Such a file that is `UnknownLayout` counts as `not-pdf`, as today, because folders hold many texts. The fixed list gains `exports-passed` and `exports-listed` after `reports-passed`. Both count toward `pass`. The rule on output stands: no name, date, amount or text.

## 9. Part C: questions
**Kinds of file.** The `W1-intake` class "Read now" gains text for which `looks_like_text` holds. An unknown table is stored, gets its refused reading, and shows as waiting. The queue's list of questions gains `not-proven`.

**Which account, grouped.** Rule 3 of section 7 asks often. Questions about one layout without a printed name are one question: "Which account are these 5 files from?" It lists the files, all ticked. He picks an account or "A new one. It is a different account.", and can untick files. All answers carry one `h:click`, so one undo takes back all. Nothing is chosen for him, also when there is one account only. "A new one" is one account for all of them, also when the program stops halfway: the first file is noted as new, the others as sharing the account of the first. If a click is done in part, he is told what stood in the way and can undo what was done; what was not reached keeps what he said. A noted account that no longer exists is forgotten.

**Is it complete.** Shown together with the account, when both are open: "This file lists 139 payments: paid 8,410.20, received 9,000.00. Its first is 3 January, RIVER HARDWARE, 12.00 and its last is 20 December, PRAIRIE GAS, 40.50. Look at the same list on the website: are these the first and the last, with none missing?" Answers: **Yes, it is complete: count it**, **No, something is missing: do not count it**, **Ask me later**. Both ends of the file are shown, because a cut inside the last amount (`- $40.5` for `- $40.55`) cannot be seen in any other way.

**Are these the same account?** The owner's safety net. If one account stands in the records twice, every charge counts twice.
- **What is compared.** One paper in force that prints no account ending, against each other account, unless a live `NotAccount` says it is not from there. This finds a whole account that exists twice, and also one list put on the wrong one of two cards that both have statements. The days are those that the file and papers of the other account both cover, by `h:from` and `h:to`. Lines of every kind count except `Hold` and `Pending`. Lines with `through` are left out: their twin on another account is expected. A line matches one line of the other account with the same signed amount and a like day equal (made with made, or posted with posted; else any of one's days with any of the other's).
- **Threshold.** Ask when at least two thirds of the lines *of each side* on those days match, and at least 3 match. If a side has fewer than 3 lines there, all lines of both must match, one at least.
- **Why two thirds.** Papers of one account show nearly all the same rows. An app that is fed by a card looks alike too: each payment stands on both, with the same sign. But the app also prints the money coming in, with the opposite sign, so at most half of its lines can match. Two thirds lies between one half and nearly all. "Of each" keeps out a busy card beside a quiet app. Transfers have opposite signs and never match.
- **Why not one equal charge.** Two round amounts on one day are common between a bank and an app. Such a question every week would teach him to click it away. One equal line asks only when it is all there is.
- **A question, never a block.** Both papers are filed. The question is not stored. It is worked out when the queue is empty and something was filed, answered or undone, only for pairs with an account that was touched, in one pass over each account's lines keyed by day and amount. While it is open, no rule files a line of either account.
- **He reads:** "18 of 19 rows in *list-2025.csv*, which is on your account *Card 4417*, are also on *Card 8820*, with the same day and amount. Is this file from *Card 8820*?" with up to five examples side by side. Several files between the same two accounts are one question: "Are these the same account?" Where the two accounts read alike, each side is named by its files, and the question ends "Do both come from the same account?" Where "Yes" files more than the files asked about, it says "All 3 files of that account will be counted with …". The buttons are **Yes, it is one account. I downloaded it two ways.** and **No. This file is not from …** (**No. These files are not from …**).
- **Yes:** the files asked about are filed again under the other account with `move_change`, one click for all. If no paper of their account prints an ending, and none that shares days with the other account stays under the threshold, its other files move along. No line is `parted` because of a paper that moves in the same change (as for `filing.old`), or two overlapping lists would leave a question on every row. If either account could move, the one with fewer papers does; with equal numbers, the one whose first paper was added later.
- **What "Yes" joins** is what was counted: the same matcher, the same order, each charge taken once. A moved line that was counted as the same joins that charge; every other line keeps its own. No pairing rule asks anything on the way, so `MayRepeat` and `report-disagrees` never stop a "Yes": where two papers disagree, both rows count, as they did before, and he is told (below). What he had said of a moved line was said of charges of the other account and does not hold in the new one. What two files in force may never do is still refused: two statements of one proof whose periods overlap cannot be joined. He reads the cause that applies, with the file or the two files it is about, and what he can do.
- **Two stay two, one stays one**, over all the files that move in one click: a charge of the target is joined by at most one charge of the old account, with all lines of that one.
- **"Ask me" (review) is no filing of its own:** his real filing goes along or stays, on whichever side it is; two real filings that differ go to review.
- **Owed to W2 Part D before any release:** on such a row he can say "this is that payment", and it then counts once. Until then the words promise no way to settle it.
- **What only one list shows is said.** `move_change` gives back, beside the change (`Built::lone`), the rows `report-disagrees` would have named: the same test on the same days. Nothing is refused for them. The answer then reads "Joined. 2 payments are only on one of the two lists. If one of them is the same payment with another amount, it is counted twice for now. You will find it again in the details of the file.", with up to five of them: day, name, amount, file. The document's panel lists every row of its file, in the order of the paper, under the line "1 payment is only on this list, although *june again.csv* covers the same days", worked out from the records (`Model::only_here`) and not stored; an undo takes it away. What he had said of a row before its file came to this account does not silence it. The question "which is it?" cannot be opened from there, because these rows are not held: resolving them is left to the review screen of W2 Part D, and until then the way to count one once is Stop counting on a file.
- **What he said follows the charge.** How he filed a charge that joins another, and an amount or a date he corrected, move to the charge that stays, each with its reason. Where the charge that stays says otherwise, it goes back to review. A reason moves too when the two filings are equal and the one that stays gives none. All of it is in the click, so one undo takes it back.
- **The answer** is judged against a comparison of the two accounts made for it, in parts; it waits for no comparison under way. The questions last found stay shown until the next comparison is done.
- **No:** one `NotAccount` for each file asked about, in one click. It is about the file and not the account: two cards are two accounts, and a later list can still land on the wrong one.

## 10. Generator
`harvest_synth::table::make(&TablePlan) -> Made`, seeded, with the truth beside the bytes: each row's day, signed amount, kind, id, cells, and whether it is set aside. The truth is written from the plan, never by reading the file. People, shops and handles come from the generator's invented lists.

| Part of a plan | Values |
|---|---|
| Shape | `AppMonth` (19 or 22 columns), `AppRunning` (10, 15 or 41), `AppList`, `BankList`, `CardList`, `PayList` |
| Traits | `Bom`, `Crlf`, `NoLastLineEnd`, `BreakInNote`, `QuotesInNote`, `Emoji`, `FormulaInNote`, `Fee`, `Tip`, `PaidByBank`, `PaidByCard`, `TransferOut`, `Hold`, `Pending`, `Conversion`, `ConversionAlone`, `ConversionTwoPartners`, `ZeroRow`, `NoId`, `RepeatedId`, `EqualRows`, `UnknownType`, `YearTurn`, `BlankLineAtEnd` |
| Flaws | `CutInRow`, `CutInQuote`, `CutAfterRow(n)`, `RowMissing(n)`, `AmountChanged(n)`, `IdsRounded`, `DatesReformatted`, `Windows1252`, `Semicolons`, `Tabs`, `BareQuote`, `ExtraCell(n)`, `UnknownStatus(n)`, `NetWrong(n)`, `HeadingRenamed`, `HeadingTwice`, `NoClosingRow` |
| Families | `card_family`: statements, a yearly report and a list of the same charges. `split`: one running export cut by days into parts that overlap or not, with or without ids. `fed_app`: an app, and the card and bank that feed it |

## 11. Tests
All model tests end with the shared check of `W0-model`: the journal loaded again gives the same export, and `check::all` is empty.

**Part A**

| Id | Test | Expect |
|---|---|---|
| E1 | `the_table_reader_by_hand` | the cases of section 12 and: mark at the start; CRLF and LF mixed; `"a ""b"" c"`; a break in quotes; row numbers after a title, a blank line and a break. Exact cells, numbers and refusals |
| E2 | `any_table_comes_back`, property | 2,000 seeded tables of odd texts, written with quotes where needed: the same cells |
| E3 | `each_layout_reads_whole` | each shape and width, each trait that fits it (`NoId` not on `AppMonth`): lines, days, amounts, kinds, ids, `through`, `fee`, cells and set-aside rows equal the truth. The text of the cell at each region, from `table::rows`, is the value's `text`. `AppMonth` with `Fee`: no `Fee` line. A conversion with no partner or two: `Other` |
| E4 | `each_flaw_has_its_name` | `CutInRow`, `CutInQuote`: `cut-short`. `CutAfterRow`: `missing-label` for `app-month`, a reading for the others. `RowMissing`, `AmountChanged`: `broken-chain` at that row, `balance` for `app-month`, a reading for lists. `IdsRounded`, `Windows1252`, `Semicolons`, `Tabs`: `resaved`. `DatesReformatted`: `bad-date`. `ExtraCell`, `BareQuote`: `bad-table`. `UnknownStatus`: `unknown-word`. `NetWrong`: `row-sum`. `HeadingRenamed`, `HeadingTwice`: `unknown-layout`. `NoClosingRow`: `missing-label`. `NoId` on `app-month`: `unread-row` |
| E5 | `no_single_change_passes_unseen`, property | one digit of one amount, fee or balance changed, or one inner row removed, in 500 files with a balance: refused each time, unless the row has `through`, is set aside, is the first of a running export, or the digit is in a fee, tip or tax cell of `app-month` |
| E6 | `amount_forms` | per layout, by hand: `- $40.5` is 40.50 only for `bank-list`; `-40.123400` is refused; `+ $1,250.00`; `=1+1`, `$-4.00`, an empty cell refused. The balance and fee forms of each layout; a bare `$40.00` is a balance in `app-month` and not an amount |
| E7 | `rows_paid_elsewhere_do_not_move_the_balance` | with `PaidByBank` and `TransferOut` together: it proves, `through` on the first only |
| E8 | `every_pdf_reads_as_before` | what is read from the PDF fixtures alone still hashes to the version 1 line of `readings.txt` |
| E9 | `the_command_says_only_counts` | exact output for a folder with one of each; planted words appear nowhere |
| E10 | `private_exports`, `#[ignore]`, on the maintainer's Mac | for each real file, the multiset of (day, amount before the turn of sign) over lines without fee lines, plus set-aside rows, equals the prototype's rows, and no line is `Other`. Prints layout names and counts, for each kind too |
| E10b | `private_list_beside_statements`, `#[ignore]`, same place | list rows that have a statement line with equal amount, day made and posting day. Prints matched, unmatched and the layout names only |

**Part B**

| Id | Test | Expect |
|---|---|---|
| E11 | `overlap_counts_once` for exports (G1c), property | `card_family`: statements, report, list, in every order and each subset that covers the year: the same count and sum per month. `split`: parts in any order equal the whole, with ids, and without them when cut between days |
| E12 | `exports_by_hand`, counts written by hand | the table of section 7, row by row. Two exports that meet within a day, other ids: 2 charges, no question. Pending, then final: one charge, kind `Paid`. The same in the other order: the same. A hold gone in the later export: no question. **Without ids:** a hold of 40.00 in the earlier export and a payment of 40.00 that day in the later one: two charges, the payment is `Paid` and in review, no question. A transfer out and a payment of one amount on one day, in two files that meet: two charges. One pending and one final row of 40.00 in one export, only the final row in the other, in either order: one `Paid`, one `Pending`. A transfer `Pending`, then `Completed`: one charge, `Transfer` |
| E13 | `accounts_of_exports` | first app: new, no question. Same printed name: by rule. Another name: asked. A second bank list: asked, with one candidate. A card list that shares no day with its one card: asked. One with 3 of 4 lines on that card: by rule, shown as such; undone: out, then asked and not taken by rule again. With 2 pairs, with 3 of 5, with a pair on a second card, or with the threshold of section 9 reached on another account: asked. A new card's statement when only an app and a bank list are known: a new account, no question. Undo of the choice: out |
| E14 | `a_list_waits_for_his_word` | `NotProven` with exact figures, and nothing written. Accepted: in. Undo: out, totals as before. Redo: in. A new `VERSION` with the same figures: still in, not asked. With other figures: `NotProven`, the old reading stays in force; accepted, then undone: the old reading again. `h:Acceptance` left out of the change set: `Rejected` by `AcceptedList` |
| E15 | `kinds_that_do_not_ask` | a year with transfers, holds and pending rows: each in its own slot; the sum of all slots equals the lines added in whole cents. A pending payment and no later file: `pending` is 1; after the later file, or once he files it: 0. A pending transfer: 0 |
| E16 | `check_a_year_list`, `#[ignore]`, release | on 12,000 transactions in 8 accounts: 700 lines of `app-running` with 20 amounts that repeat, building and checking, under 1.5 s; `look_alikes` for one touched account under 300 ms. 95th percentile, Windows runner; prints the median too |
| E17 | `every_amount_leads_to_its_cell` (G5), property | each `Source::Cell` read again from the bytes gives `text`, and `read::printed` gives the amount after the turn |
| E18 | `each_new_rule_breaks_once` | T1 to T4 of `W0-model` with the new terms and shapes; `whole_check` finds a changed amount on a line without `through` for `Balanced` and `Running` |

**Part C**

| Id | Test | Expect |
|---|---|---|
| E19 | `one_account_twice_is_asked` | a card list filed under a new account beside its statements: one `LookAlike` with exact numbers. "Yes": totals equal those of the statements alone plus uncovered months; one undo brings both accounts back. "No": not again for this file; undo: asked again. A list on the wrong one of two cards that both have statements: asked about that file, Yes moves that file only; after a "No" to an earlier file, a later wrong one is still asked about. Two overlapping lists on the wrong account: after Yes no charge is `not-answered`, slot `Held` is unchanged, one undo restores both. Equal numbers of papers: the later account moves |
| E20 | `different_accounts_are_left_alone`, property | 300 `fed_app` families, read from generated files, all payments fed by one card or bank, with and without `through`: no question. One equal round amount among 20 lines: none. One line each, equal: asked. A `pay-list` beside its bank with other bank rows: none |
| E21 | `grouped_questions` | five lists of one layout: one question; one click, five answers, one undo |
| E22 | `the_question_is_not_a_block` | with a `LookAlike` open, filing, answering and undo work, and both papers are in |

```
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p harvest-core -p harvest-synth -p harvest-cli
cargo test --locked --release -p harvest-core --test model_exports check_a_year_list -- --ignored --nocapture
HARVEST_PRIVATE_ROWS=<folder outside the repo> cargo test --locked -p harvest-core --test private_exports -- --ignored
cargo llvm-cov --locked -p harvest-core --fail-under-lines 95 --fail-under-file-lines 95
python3 tools/privacy_guard.py --all --require-denylist
```

**Done when**
- **A:** E1 to E9 pass on both systems. E10 is equal for every file; an exception needs a named reason and the maintainer's decision. **E10b reports 0 unmatched in months that have a statement, or the pairing rule for `card-list` is revised before Part B starts: stop and report.** New files have 95% line coverage each.
- **B:** E11 to E15, E17 and E18 pass; E16 is measured on Windows and added to `docs/measurements/store-and-shapes.md`; every test of `W0-model` passes with no expected value changed, else stop and report.
- **C:** E19 to E22 pass, and the wording of sections 8 and 9 is in the contract files of `W1-intake`.
- The privacy guard's private list holds the service names of these layouts, and passes.

## 12. Out of scope, facts and risks
**Out of scope:** matching between accounts, entities, the coverage calendar, filing rules (all W2); statements in PDF of a bank or an app; amounts in other currencies; spreadsheets; naming accounts on screen; the issuer's category column, which is not read; repairing a file saved again.

**Verified 2026-12-23** on the Mac with `csv` 1.4.0 and a draft of the strict reader:

| Input | `csv` | Strict |
|---|---|---|
| ends inside quotes; lone carriage return | accepts both | refused |
| `"x"y`; `5" pipe` without quotes | accepts both | refused |
| blank line | skips it, so the next row has the wrong number | counted |
| last row too short | error | error, by width |

- 20 MB, 312,500 rows: 0.08 s. A cell overlaps itself by 1 and its neighbours by 0 with the formula in `intake.rs`.
- Measured on real files, by the maintainer's script: the running balance continues on every pair of USD rows. The monthly equation holds for every file. Where a card's list and a statement overlap, amounts and days made agree.
- **Not verified:** whether the posting days of a card's list equal those of its statements (E10b); nothing here has been compiled against the model; the new SPARQL shape has not been run; the speed for 700 lines is worked out, not timed.

**Open points**
- *A pending row filed after its final row, under one id and another amount.* He is asked about the final charge with nothing beside it and can only say "its own"; in the other order he can say "one charge". It does not count twice, and he can join the two lines afterwards. Since Part C the question also offers the pending row of the file, so he can say "one charge" in this order too.
- *A question with nothing to compare.* Without ids, among equal rows of one day, a row can take the hold's payment instead of its own, and he is shown "held" charges with no other charge beside them; he can only say "its own". The counts are right. Part C must word the question for this case.
- *A pending row a newer export no longer shows* (cancelled, or final under another amount without an id) stays "left pending", and the advice to download a newer export never ends it. It never counts, so totals are safe. Whether it should end is the owner's to say.
- *A move with a newer reader's reading* can be checked only by layout and method, for that reader may read other figures.

**Risks**
- *The rule for the monthly balance* was run on every real file as written in section 5, and fits all of them. E10 repeats it with the finished code.
- *Forms not seen.* The one bank list shows only money going out. Money coming in is read as `$40.5` or `+ $40.5`; both can only mean one thing. No fee other than zero was seen in `app-list`; its row sum decides, and another sign is refused.
- *Two equal charges on one day at the seam of two lists without ids*, one in each file, become one charge. It needs an export that ends in the middle of a day. `known` on the document shows it, and "two" can be said of the line.
- *Not noticed at once:* a list cut cleanly at a row (only he can see it in the question, later the coverage calendar), and an altered row with `through` (until W2 finds no partner for it), or an altered fee in `app-month`.
- *Day of an app payment.* If a service prints times in another zone, a payment late on 31 December can fall into the next year. His correction of the date is the way out.
