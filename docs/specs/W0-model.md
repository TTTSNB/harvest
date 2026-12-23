# W0-model: the ontology, its shapes, and the layer that writes facts

Plan: `docs/plan/PLAN.md` D5, D10, D12, D14, section 3 (Records, Model, Shapes), section 4, gates G1c, G5, G6. Measured basis: `docs/measurements/store-and-shapes.md`. Written 2026-12-22, reworked once the same day after an independent review. This file is public. Every example in it is invented.

**For the owner or his accountant to confirm; nothing waits for it.** A charge belongs to the tax year of the day it was made, not the day it was posted or the card was paid. Section 5 has the rule, in one function. G2b will show whether his past workbooks did the same.

## 1. Goal
One proven statement, one answer by the owner, or one undo becomes one small change set. It is checked before it reaches the journal, and every number in it leads back to a place on a page or to an answer with a reason. A document can be replaced or taken out, and that can be undone too.

One builder, one part. It starts when the reader (`W0-reader` Part B) is on `main`, because its types are the input here.

**Settled here, with the reason**

| Choice | Why |
|---|---|
| Facts in force are stored on the transaction; what they rest on is stored beside them and only ever added to | Totals and shapes stay simple, and the facts in force can always be worked out again and compared |
| Everything he decides is an answer: filings, corrections, pairings, accounts, documents, undos | One order and one undo for all of them |
| A business share, a split and a plain filing are one thing: a `Filing` | One sum rule covers all three |
| A transaction keeps its IRI when its amount, date or source changes | His answers point to it and must survive a new reading |
| Everything about a transaction sits in one graph | A year can later be loaded alone (layout Y) |
| Review items and coverage months are worked out, not stored | A stored list can disagree with the facts |

## 2. Files
| File | Content |
|---|---|
| `crates/core/ontology/harvest.ttl` | Classes and properties of section 3, each with `rdfs:label` and `rdfs:comment`, and `owl:versionInfo "1"` |
| `crates/core/ontology/shapes.ttl` | Shapes of section 7 |
| `crates/core/src/model/mod.rs` | `Model`: open, check, commit, errors |
| `.../model/{vocab,ids,lit}.rs` | IRI constants, each with the version it came in; id types; literals to and from RDF |
| `.../model/{state,pair}.rs` | Facts in force (section 6); pairing lines with transactions (section 5). Both are pure functions |
| `.../model/{build,query}.rs` | Change sets; reads |
| `.../model/{shapes,check}.rs` | Shapes on touched nodes (ported from `spikes/store/src/check.rs`); placement and whole-store checks |
| `crates/core/src/graph.rs` | Add `commit_with`, `len` and `is_empty` to `Records`; nothing else changes |
| `crates/core/src/read/mod.rs`, `fixtures/synthetic/readings.txt` | `pub const VERSION: u32 = 1;`, and one line with that number and a SHA-256 of everything read from the committed fixtures |
| `crates/core/tests/{model,model_shapes,model_speed}.rs` | Tests of section 10 |
| `crates/core/Cargo.toml`, `Cargo.lock`, `THIRD-PARTY.md` | `shacl-rust = "=0.2.12"`, `regex = "1"` and `oxigraph = "=0.5.14"` (the forms in section 6 were tried on that version), with licences |
| `.github/workflows/ci.yml` | `workflow_dispatch`, and one step for the speed test in release mode, on `main` or when started by hand |

GitHub offers a start by hand only once the trigger is on `main`. The orchestrator puts it there first, alone. The spike on branch `spike/w0-store` is a model to copy from, not a dependency.

## 3. Vocabulary
Prefixes: `h:` `https://github.com/TTTSNB/harvest/ns#`, `s:` `https://github.com/TTTSNB/harvest/shapes#`, `id:` `https://github.com/TTTSNB/harvest/id/`, `prov:` `http://www.w3.org/ns/prov#`. Nothing ever fetches these addresses.

From PROV-O, only `prov:Entity`, `prov:Activity` (in the ontology file), `prov:used`, `prov:wasGeneratedBy` and `prov:endedAtTime` (also in the records). PROV makes `Entity` and `Activity` disjoint, so a reading (activity) and the statement it produced (entity) are two nodes, and an answer is an activity. The records hold only `h:` classes in `rdf:type`; the PROV superclasses are stated once, in the ontology.

| Class | Properties (1 unless stated) |
|---|---|
| `h:Document` | `h:fileName` (1 or more), `h:addedAt`, `h:byteCount`, `h:mediaType`, `h:pageCount` (0 or 1); in force: `h:currentReading` (0 or 1) |
| `h:Reading` | `prov:used` document, `prov:endedAtTime`, `h:number`, `h:readerVersion`, `h:method` (`"text"`), `h:confidence`, `h:under` answers (0 or more). Proven: `h:layout`, `h:proof` (`"balanced"`, `"total-only"`). Refused: `h:refusal`, and where known `h:refusedAt` (a region) and `h:against` (another document) |
| `h:Statement` | `prov:wasGeneratedBy`, `h:confirmedBy` (0 or more), `h:account`, `h:from`, `h:to`, `h:setAside` (regions, 0 or more) |
| `h:Line` | one printed charge: `prov:wasGeneratedBy`, `h:confirmedBy` (0 or more), `h:printedKind`, `h:region` (the printed row), `h:pairedWith` transaction, `h:pairedBy` rule, `h:follows` an older line (0 or 1), `h:partedFrom` a transaction (0 or 1); as plain text `h:reference`, `h:merchantCode`, `h:card` (0 or 1 each) |
| `h:Value` | `h:of` a line or statement, `h:text` as printed, `h:region`, and exactly one *fact* below. A printed total also has `h:printedKind` |
| `h:Account` | `h:label` (0 or 1). Its endings are those printed on its statements |
| `h:Category` | `h:label`, `h:kind` (`"income"`, `"expense"`, `"not-counted"`) |
| `h:Transaction` | in force: `h:account`, and either `h:line` (its current lines, 1 or more), `h:date`, `h:amount`, `h:filing` (0 or 1), `h:held` (0 or 1), or only `h:held "no-source"` |
| `h:Part` | `h:partOf` filing, `h:amount`, `h:use`, `h:category` (only for `"business"`) |

- **Facts of a line:** `h:made`, `h:posted` (dates), `h:description` (one value for each printed row, ordered by region), `h:amount`. **Of a statement:** `h:previousBalance`, `h:newBalance`, `h:printedTotal`, `h:reportTotal` (money), `h:opening`, `h:closing` (dates), `h:accountEnding`. Shapes hold each printed day to `xsd:date`.
- A reference, merchant code and card ending are text on the line, and the printed row is their place on the page: no total rests on them.
- **`h:printedKind`:** the reader's `Kind` in lower case with hyphens. **`h:number`:** the journal row that added the reading or answer, an order no clock can disturb.
- Confidence and method belong to the reading: 1 for proven text, 0 for a refusal. OCR will put its own `h:confidence` on each value. A page is a number inside a region, not a node.

**Answers.** Each is of class `h:Answer` and one class below, and has `h:number`, `prov:endedAtTime`, `h:by` (`"owner"`), `h:click` (the same on everything he settled with one click), `h:reason` (0 or 1), and `h:about`. The target may be a node of any class; the class of answer says which.

| Class | About | Says |
|---|---|---|
| `h:Filing` | transaction | `h:use`: `"business"` with `h:category`; `"personal"`; `"transfer"`; `"set-aside"` (not counted again, such as fuel covered by mileage); `"review"` (sent back); `"split"` (see the parts; reason required) |
| `h:Override` | transaction | one of `h:amount`, `h:date`; reason required |
| `h:Pairing` | line | `h:to` the transaction it belongs to: "these are one charge", or a transaction of its own: "these are two" |
| `h:AccountChoice` | document | `h:to` the account, also "this card continues that account" |
| `h:Replacement` | the old document | `h:to` the new document |
| `h:Removal` | document | take it out |
| `h:Undo` | none; `h:undoes` an answer, also an undo | an undo of an undo is a redo |

**Reserved**, and not in `harvest.ttl` until built: `Entry`, **the second counted class: a total with no statement line** (confirmed cash, an entry resting on a document, a workbook line, a tax-form box), counted beside transactions and never as a transaction, so `h:Transaction` keeps its need for a line; `Entity`, `entity`, `Cardholder`, `Counterparty`, `payee`; `Rule`, and `"rule"` and `"history"` for `h:by`; `TaxForm`, `Box`, `Confirmation`; `Receipt`, `partOfDocument`; `NoStatement`, `sensitive`. A later part adds terms and shapes and never changes the meaning of one above.

No SPARQL is written in Rust code: reads use `quads_for_pattern`, so no query is ever built from input.

## 4. Names and graphs
| Thing | IRI after `id:` |
|---|---|
| Document | `d/<64 hex>`: SHA-256 of the file. The same file again is the same document |
| Reading, account, category, transaction, part, answer, click | `r/`, `a/`, `c/`, `t/`, `p/`, `x/`, `k/` + `<32 hex>`: 16 random bytes |
| Statement, line | `r/<32 hex>/s`, `r/<32 hex>/l/<n>`, `n` from 1 in reading order |
| Value | the line or statement, then `/<fact>`; description rows add `/<n>`, printed totals `/<kind>` |
| The records themselves; graphs | `records`; `g/shared`, `g/<year>` |

An IRI is a name: nothing is ever read out of it, and lists never depend on it where the facts differ. A transaction named after account, date and amount would change when a reader fault is fixed, and would merge two real charges that look alike.

**Graphs.** `g/shared`: documents, readings, statements and their values, answers about documents, accounts, categories, the version. `g/<year>`: each transaction with its *group*: every line that belongs to it, now or when last current, their values, the answers about it and its lines, their parts. An undo sits with what it undoes. The year is that of the transaction's `h:date`.
- A December purchase on a January statement is in December's year; its statement is in `g/shared`.
- If a date in force crosses the year end, the whole group moves in the same change set. A transaction without a source stays where it is.
- Nothing is in the default graph, and no node has statements in two graphs.

## 5. One statement
**Account.** Candidates are the accounts with a statement in force that prints this ending; if there are none, the accounts with a statement of this layout, because the card may have been replaced. One candidate with this ending and this layout: that one. Anything else is a question, except that a new account is opened without one only if there is no account yet, or if the reading prints an ending, no account has this ending or this layout, and every account has a statement in force that prints an ending. Otherwise `WhichAccount` names every account that could be it: those of this layout, those known only from papers without an ending, and those with no statement in force; a reading without an ending asks with all accounts. So a yearly report without a card number never leads, in either order, to a second account of the same card. His choice is an `h:AccountChoice`, and the reading made with it is `h:under` that answer. A layout stands for an issuer; an ending alone can belong to two cards.

**Seen before.** No change set if the document is out by a live answer; or its current reading has this `VERSION` or a later one and he gives no new account; or it was refused by this `VERSION` or a later one with the same refusal against the same document. A renamed copy therefore keeps its first name; this is intended.

**Two documents of one account with the same proof.** Each one is complete for its period, so they can show the same charge only if they are the same statement. The *period* here uses printed days only. `Reading::period` cannot be used as it stands: where no opening day is printed the reader takes 45 days, so each month would overlap the next.

| Periods | When | Then |
|---|---|---|
| Same | same last day, and same first day if both print one | lines pair by rule 2. If any line on either side stays unpaired: refuse with `replaces-statement` |
| Apart | the later one begins on or after the last day of the other. If its first day is not printed, count 10 days back from its last day | no line of one may pair with a line of the other |
| Overlapping | anything else | refuse with `overlaps-statement` |

For a yearly report the period is its printed range or its calendar year. A report made in June and one made in December for the same year therefore end in a question, not in a double count. The way out of both refusals is "this one replaces that one" (below).

**Pairing.** A line pairs with at most one transaction, and a transaction with at most one line of each document. `h:pairedBy` keeps the rule, so that a rule found weak later can be traced.
1. `"follows"`: *the document was read before.* The line takes the place of the old line whose amount region overlaps its own most, on the same page, in the last reading that showed one there. It gets `h:follows` that line and the same `h:pairedWith`. Places hold because the bytes are the same. Only lines shown by a reading whose `h:under` answers are all live are followed: a reading under an answer he took back never was. If the account is now another one and the transaction also has a line of another document, this rule does not apply, and the new line rests on `"parted"` and names that transaction in `h:partedFrom`: it is held as `"not-answered"` until he says whether it is one charge or two (below). Undoing the account choice restores everything. A replacement into another account does the same to the amounts the old statement shared with another paper.
2. *Another document*, same account, same amount as printed. Candidates are transactions by their current lines; if a transaction has none, by any line it ever had, so a charge whose document was taken out is recognised when another paper shows it. Never compare with a corrected amount. References present on both sides must be equal. A posting day that only the other side prints must lie in this statement's period.
   - a. `"reference"`: both have one. Days are not compared.
   - b. `"day"`: both have a day made, or both a posting day, and every such pair is equal.
   - c. `"undated"`: one is an undated fee or interest line and the other's day (made, else posted) lies in its period; or both are undated, of one kind, in the same period.
3. `"new"`: a transaction of its own. Two equal charges inside one document stay two.
- a, b and c run one after the other over all lines, each in reading order. Candidates with a current line come first, then by date, then by place on the page.
- **`may-repeat`:** a line would be new, but an unpaired transaction that rule 2 may consider has the same amount, and one side has only a day made and the other only a posting day. The error names each line and candidate. He answers "one charge" or "two", and the statement is filed with those `h:Pairing` answers. Such a line rests on `"new"`. Undoing "two" changes no total. Undoing "one" puts the line back on its own transaction, held as `"not-answered"`: nothing counts again until he answers "one" or "two" (`Decision::Pair`) or redoes. This holds for every "one charge" given while a paper was filed (the answer has the number of the reading); a `Decision::Pair` given later and undone goes back to what stood before it.

- **A charge held as `"not-answered"` always has a question he can answer** (`Model::may_be_one_with`): the transactions one of its lines may be one with, which are the one it was parted from and the ones "one charge" named before he took it back. Each is asked while another document than the line's own still shows it; when none does, nothing can count twice, so there is no question and no hold. Either answer ends the hold. "Two" is a charge of its own. "One charge" joins the two even across accounts, and is counted once; `accounts` does not count a charge he has said is one.
- **"One charge" said from either side settles the pair.** A live answer about any line of a transaction that names it ends the question for its other lines. "One charge" said from the other side, about a line that rests on transaction A, of the held transaction B that asks about A, moves B's waiting lines to A, where what he has already settled is.
- An older reader never files over a reading of a newer one, also when another account is given.
- **`report-disagrees`:** a yearly report and a statement of one account are both in force, both cover a day, and a line of that day on one side pairs with nothing on the other. The day is the posting day; where a layout prints only the day made, the last 10 days of the statement period are left out, because such a charge may be on the next statement. This is how a corrected amount shows itself. The error names each such line and, on the other side, the unpaired lines of the same day. He answers "one charge" or "two". One charge with two amounts is then held as `"sources-disagree"` until he gives the amount.
  - A line of the paper being filed is named by its number; a line of a paper already in force by its transaction (`Which::Held`). For the latter only "it is a charge of its own" can be said; anything else is refused. It is stored as an ordinary `h:Pairing` about that transaction's first current line, naming the transaction it already belongs to.
  - The rule passes over every line with a live `h:Pairing` about it or a line it follows, on either side, so an answered question is never asked again, also after a new reading. Undoing "two" changes no total, undoing "one" holds the line as under `may-repeat`; it is asked again when one of the two papers is next filed or read again. A line is named by its number in the reading being filed.

**Read again, nothing new.** If all of a line's facts, texts and regions and its transaction are the same as before, the new reading writes one quad: `h:confirmedBy` on the old line. The same goes for the statement. Only changed or new lines are written.

**Replace and take out.** `replace_change` files the new document in the same change set as an `h:Replacement` about the old one; the new reading is `h:under` that answer. The old document's lines are candidates in rule 2 whatever the periods; the rules in the table are then applied without it. Every other copy of the old statement in force (same account, same period, every line paired with it) is replaced in the same click, with an `h:Replacement` of its own. `remove_change` writes an `h:Removal`. Section 6 says what follows.

**Dates.** The date in force is his correction; else the first day made on a current line; else the first posting day; else the end of the statement period (`h:to`). `state::date` is the only place that decides this. A paper that adds a day made can so move a charge into another year without an answer; the export task must compare a year with what was exported before.

**Signs.** Money that leaves him is positive, money that comes in is negative, as card statements print it. A reader for bank accounts turns its signs before it gets here.

**A yearly report** (`"total-only"`) adds transactions like a statement, because its sum is proven. It never fills a coverage month.

**Refused files.** The document and a reading with `h:refusal` are stored, and no value. The name is `Refusal::name`, a PDF error (`damaged`, `locked`, `too-large`, `no-text`, `hidden-text`), `which-account`, `may-repeat`, `report-disagrees`, `replaces-statement`, `overlaps-statement`, or `rule-` plus the shape's name in lower case with hyphens. A refusal never changes `h:currentReading`. Intake waits until a file has stopped changing, because each different content is a document for good.

## 6. Facts in force
`state.rs` works them out from what is stored. Every builder adds its nodes, works out the facts again for each document and transaction they touch, and writes the difference between the quads before and after. So a change set never removes something that is absent or adds something that is there.
- **Live answer:** no live `h:Undo` points to it. Where several live answers settle one thing, the owner's outrank any other `h:by`, then the highest `h:number` wins. A redone answer keeps its number.
- **Current reading of a document:** none if a live `h:Removal` or `h:Replacement` is about it. Otherwise the proven reading with the highest number whose `h:under` answers are all live. So a new document is in only while the replacement that brought it is live, and undoing an account choice goes back to the account before it. A new reading of the document by a newer `VERSION` is under the same answers.
- **Current line:** made or confirmed by a current reading. It belongs to the transaction of the live `h:Pairing` about it or a line it follows, else to its `h:pairedWith`.
- **Order of a transaction's lines:** `"balanced"` before `"total-only"`, then by number of the reading.
- **Amount:** the live override, else the first line's. **Account:** that of its lines' statements. **Filing:** the live one, unless it is `"review"` or its parts do not sum to the amount in force.

| `h:held` (first that applies) | When | Totals | Needs review |
|---|---|---|---|
| `"no-source"` | no current line. No date, amount, line or filing is in force; the answers stay | no | no |
| `"not-answered"` | a current line may be one with a transaction another document shows, and he has not said (section 5) | no | yes |
| `"sources-disagree"` | its lines give different amounts, and he has not corrected the amount | no | yes |
| `"split-differs"` | the live split does not sum to the amount in force | no | yes |

**Consequences**
- *No source* covers a document taken out, a replaced one, and a line a new reading no longer shows. Nothing needs his attention: the reading in force adds up to its printed totals without that line. When a source returns, so do the answers.
- A new reading moves `h:currentReading`; his override still wins. In a corrected statement, lines that pair keep their answers; the corrected line is a new charge and waits for an answer.
- Undoing A while a later B on the same fact is live changes nothing visible; undoing B then goes back to what stood before both.
- Split 12.50, correct the amount to 13.00: held. Undo the correction: the split counts again. This is why it is worked out and not stored as an answer.
- **Undo of a click** undoes those of its answers that are still live; `NothingToUndo` if none is. Any chosen answers of it can be undone alone. The undos share a new click, so undoing that click brings back exactly those.
- One undo or redo can be refused: if it would put two documents in force that the table in section 5 forbids together, `WouldConflict` names the other one, and he undoes that first.
- Nothing is erased. Only facts in force, labels, and the graph a group sits in are ever replaced, and the journal keeps what was there.
- **Start over** (a later part): after a backup, a fresh journal is fed from the stored documents. Every fact except his answers comes from those documents; accounts and pairings he had settled are asked again.

**Literals.** Every literal is made in `lit.rs`, in the form the store gives back, because removals are matched by line.

| Kind | Form | Example |
|---|---|---|
| Money | `xsd:decimal`: `-` if negative, whole part without leading zeros, then cents without trailing zeros; no point for whole amounts | `"12.5"`, `"12"`, `"-0.07"`, `"0"` |
| Date | `xsd:date`, no time zone | `"2025-12-05"` |
| Time | `xsd:dateTime`, UTC, whole seconds, `Z` | `"2026-01-05T10:00:00Z"` |
| Whole number | `xsd:integer` | `"4"` |
| Region | `xsd:string`: page, left, top, right, bottom as the reader's `Region` | `"2 5400 12000 9000 13100"` |
| Text | `xsd:string`, unchanged: not trimmed and not normalized | `"PRAIRIE GAS"` |

Money outside ±9,999,999,999.99 is refused. Reading money back takes at most two decimals and never goes through a float. The canonical form is not `Money`'s `Display`, which prints `12.50`. A region is one literal and not a node because it saves four statements on each of about 60,000 values.

## 7. Shapes
All targets are `sh:targetClass`. Every shape and property shape has its own IRI and one `sh:message` in plain words, which is what the owner reads. Every shape blocks: a warning that blocks nothing is a list on a screen.

| Shape | Rule | Catches |
|---|---|---|
| `Document`, `Category` | name or label not blank; time, size and type; `h:kind` from the list | a file without a name |
| `Reading` | one document, time, number, version, method; confidence 0 to 1; `h:under` answers | a reading of nothing |
| `ReadingOutcome` | `sh:or`: one proof and no refusal, or one refusal and no proof | a refused reading marked as proven |
| `Statement` | one account, `h:from`, `h:to`; each reading that made or confirmed it passes `Proven` | a statement from a refused reading |
| `Line` | the same for its readings; known kind and rule; one region, one `h:pairedWith`; an amount, by the path from line to value | **a total from an unproven reading** |
| `Value` | one `h:of`, `h:text`; one region matching `^[1-9][0-9]*( -?[0-9]+){4}$`; an account ending has 2 to 6 digits | **a number without a place on a page; a full account number** |
| `Money` (property shapes on every money property) | `xsd:decimal`, at most 10 digits and 2 decimals | `13.005` |
| `Transaction` | one account; at most one date, amount, filing; `h:held` from the list | two amounts in force |
| `Sourced` | `sh:or`: lines, date and amount and not `"no-source"`; or `"no-source"` and none of these and no filing | **a charge that counts without a source** |
| `OwnFiling` | the filing in force is about this transaction (`sh:sparql`) | a filing meant for another charge |
| `SplitSum` | the parts sum to the amount in force (`sh:sparql`) | 7.50 + 5.01 for 12.50 |
| `Answer` | one number, time, `h:by`, `h:click` | an answer without a time |
| `FilingForm` | `sh:or`: `"business"` with one category and no parts; another use with no category and no parts; `"split"` with two or more parts and a reason | business without a category |
| `PartForm` | one filing; an amount that is not zero; a category exactly when `"business"` | personal money in a category |
| `Override`, `OverrideFact` | about one transaction, a reason that is not blank; `sh:or`: an amount or a date | a correction without a reason |
| `Pairing`, `AccountChoice`, `Replacement`, `Removal`, `Undo` | `h:about`, `h:to` and `h:undoes` once each where section 3 has them, with the class named there | taking out a charge instead of a document |

```sparql
# OwnFiling                                      h:reads ( h:filing h:about )
SELECT $this WHERE { $this h:filing ?f . FILTER NOT EXISTS { ?f h:about $this } }
# SplitSum     h:reads ( h:amount ), ( h:filing [ sh:inversePath h:partOf ] h:amount )
SELECT $this WHERE { $this h:amount ?total ; h:filing ?f . ?part h:partOf ?f ; h:amount ?amount }
GROUP BY $this ?total HAVING (SUM(?amount) != ?total)
```
In the file the IRIs are written in full. `h:reads` tells the walk which paths a rule uses, as in the spike.

**Writing shapes for `shacl-rust` 0.2.12** (tried 2026-12-22)
- A failed `sh:or` or `sh:sparql` is reported under its node shape. So each stands alone on its own node shape, or the message would be about the wrong rule.
- `sh:in` compares terms, not numbers. Write zero as `"0"^^xsd:decimal`; `0.0` never matches. `sh:pattern` on a decimal tests the stored form.
- It drops some malformed constraints in silence. Keep the spike's reader that stops at start-up on anything unknown, and add only `sh:message` to what it accepts. Shapes are parsed once per process, and that one graph is leaked on purpose.

**Before the journal.** `Model::commit` does this in one store transaction:
1. Refuse with `Stale` if the journal has grown since the change set was built.
2. Follow the removals to the touched nodes, apply the change, follow the additions (the spike's method).
3. Rust checks on the changed quads: each removal was there and each addition was not; each added quad reads back from the store as the same term; each predicate and class is in `vocab.rs`; a value has exactly one fact and a line one amount; each touched node is in one graph, and in the right one.
4. Shapes on the touched nodes. Any problem so far: roll back, write nothing, return `Rejected`.
5. Append the row, then commit the store transaction. If that last step fails, return `Broken`: the file is ahead of the screen, and the app must reopen.

**Speed with a yearly report for each card and year** (12,000 charges; building the change and steps 1 to 4, this Mac, 95th percentile): an answer 14 ms, a pairing or its undo 25 ms (it looks again at every line of the two papers it joins), a 60-line statement 60 ms, a 700-line report 600 ms; `check::all` under 4 s. A CI runner is allowed 3.6 times as much.

**Budget**, 95th percentile on the GitHub Windows runner, for steps 1 to 4, without the disk sync:

| Change set | Budget | Estimate |
|---|---|---|
| One answer, one undo | **50 ms** | 2 ms |
| A 60-line statement; replacing one; taking one out | **150 ms** | 62 ms; 74 ms; 12 ms |

A 60-line statement does not fit in 50 ms on Windows. Intake runs in the background behind a progress line, so 150 ms is not felt; a click is. The estimates are Mac figures times 3.6, the ratio of the spike's statement check on the two machines. Nothing here has run on Windows yet.

**What the owner sees.** A failed statement: nothing of it counts, `refused_change` stores the document, and Documents shows "Does not pass a check" with the shape's message. A failed answer: the dialog stays open with the message, and nothing changes. A `rule-` refusal is a fault in HARVEST, since the builders refuse bad input first; the page says so.

**What the shapes cannot say.** `check::all` runs every shape on the whole store and these checks. It runs in CI and before each backup; the full shapes took 2.0 s for 576,000 triples on the Mac, so perhaps 7 s on Windows. It never runs while he waits for a click. A finding stops the export and the backup's "good" mark, never the opening of the records.
- Each node is in the right graph: shapes see all graphs merged. Also in step 3.
- Facts in force equal what `state.rs` works out.
- Current lines add up to the printed totals of their statement. At intake `prove` guarantees it: only it can make a `Reading`.
- No transaction has two lines of one document, and no two documents in force break the table in section 5.
- `h:text` of each amount reads back as the value. For all other facts the reader's tests show it.

## 8. Interfaces
Ids are separate types over a checked IRI: `DocumentId`, `ReadingId`, `LineId`, `AccountId`, `CategoryId`, `TransactionId`, `AnswerId`, `ClickId`. Each has `as_str()` and `parse(&str) -> Option<Self>`, which accepts only the exact form in section 4; it is the only way in from the screen. No type here prints a value in `Debug`.
```rust
// graph.rs
impl Records {
    pub fn len(&self) -> i64;    pub fn is_empty(&self) -> bool;
    /// `check` runs before and after the change is applied, in one store transaction. The quads applied are the quads journaled. An error leaves no trace.
    pub(crate) fn commit_with<E>(&mut self, change: &Change, check: impl Check<E>) -> Result<i64, CommitError<E>>;
    /// The same without the journal: always rolled back.
    pub(crate) fn try_with<E>(&self, change: &Change, check: impl Check<E>) -> Result<(), CommitError<E>>;
}
pub(crate) trait Check<E> { fn before(&mut self, t: &Transaction<'_>) -> Result<(), E>; fn after(&mut self, t: &Transaction<'_>) -> Result<(), E>; }
pub enum CommitError<E> { Refused(E), Journal(journal::Error), Graph(String), Broken }

// model/mod.rs
pub struct Model { /* records, private */ }
impl Model {
    pub fn open(records: Records) -> Result<Model, OpenError>;
    pub fn check(&self, built: &Built) -> Result<(), WriteError>;            // steps 1 to 4, then rolls back: what the budget times
    pub fn commit(&mut self, built: Built) -> Result<i64, WriteError>;       // the row number
    pub fn records(&self) -> &Records;                                       // reading, export, backup
}
pub enum OpenError { Newer(i64), NoVersion, Graph(String) }
pub enum WriteError { Stale, Rejected(Vec<Breach>), Journal(journal::Error), Graph(String), Broken }
pub struct Breach { pub rule: Rule, pub node: String, pub message: &'static str }
pub enum Rule { Shape(&'static str), NotThere, AlreadyThere, NotCanonical, UnknownTerm, OneFact, Placement }

// model/build.rs. A builder reads the model and writes nothing.
pub struct Time(/* whole seconds since 1970, UTC */);
pub trait Mint { fn id(&mut self) -> Result<[u8; 16], journal::Error>; }     // random in the app, counted in tests
pub struct Context<'a> { pub now: Time, pub mint: &'a mut dyn Mint }
pub struct Built { /* change, journal length it was built on */ }            // made only here
impl Built { pub fn click(&self) -> Option<&ClickId>; pub fn answers(&self) -> &[AnswerId]; }
pub struct File<'a> { pub sha256: [u8; 32], pub name: &'a str, pub bytes: u64, pub media_type: &'a str, pub pages: Option<u32> }
pub enum Account { ByRule, New, Existing(AccountId) }                        // the last two are his choice, and stored as an answer
pub enum Pair { With(TransactionId), Own }                                   // one charge; two charges
pub enum Which { Line(u32), Held(TransactionId) }                            // a line of this file; a charge on a paper already in force
pub struct Intake<'a> { pub file: File<'a>, pub reading: &'a Reading, pub account: Account, pub pairs: &'a [(Which, Pair)] }   // the line, his answer
pub enum Refused { Reader(Refusal), Pdf(PdfError), WhichAccount, MayRepeat, ReportDisagrees, Replaces(DocumentId), Overlaps(DocumentId), Rule(&'static str) }

/// `None`: nothing new. A filed document with another account given is filed again under that account.
pub fn statement_change(m: &Model, i: &Intake, cx: &mut Context) -> Result<Option<Built>, BuildError>;
pub fn replace_change(m: &Model, old: &DocumentId, i: &Intake, reason: Option<&str>, cx: &mut Context) -> Result<Built, BuildError>;
pub fn remove_change(m: &Model, d: &DocumentId, reason: Option<&str>, cx: &mut Context) -> Result<Built, BuildError>;
pub fn refused_change(m: &Model, f: &File, why: Refused, cx: &mut Context) -> Result<Option<Built>, BuildError>;
pub fn category_change(m: &Model, label: &str, kind: CategoryKind, cx: &mut Context) -> Result<(CategoryId, Built), BuildError>;
pub enum CategoryKind { Income, Expense, NotCounted }

pub enum Use { Business(CategoryId), Personal, Transfer, SetAside }    pub enum Filing { Whole(Use), Split(Vec<(Use, Money)>), Review }
pub enum Decision { File(TransactionId, Filing), Amount(TransactionId, Money), Date(TransactionId, Date), Pair(LineId, Pair) }
pub struct Answer { pub decision: Decision, pub reason: Option<String> }
pub fn answer_change(m: &Model, answers: &[Answer], cx: &mut Context) -> Result<Built, BuildError>;   // one click
pub enum Undo<'a> { Click(&'a ClickId), Answers(&'a [AnswerId]) }            // of undos: a redo
pub fn undo_change(m: &Model, what: Undo, cx: &mut Context) -> Result<Built, BuildError>;
pub enum BuildError { WhichAccount(Vec<AccountId>), MayRepeat(Vec<(u32, TransactionId)>), ReportDisagrees(Vec<(Which, Vec<TransactionId>)>), Replaces(DocumentId), Overlaps(DocumentId),
    WouldConflict(DocumentId), AlreadyIn, NotIn, OtherAccount, SameDocument, TooLarge, Empty, Unknown, LabelTaken, SameFactTwice, ReasonNeeded,
    SplitTooFew, SplitZero, SplitSign, SplitSum { whole: Money, parts: Money }, NoSource, OwnOnly, NothingToUndo, Random, Graph(String) }

// model/query.rs, all methods of Model, all Result<_, QueryError>
pub enum QueryError { Unknown, Overflow, Damaged(&'static str), Graph(String) }
pub enum Fact { Amount, Date, Filing }    pub enum Current { Amount(Money), Date(Date), Filing(Option<Filing>), NoSource }
pub enum Source {
    Page { document: DocumentId, line: LineId, region: Region, text: String },
    PeriodEnd { document: DocumentId, region: Option<Region> },              // an undated fee; the region of the closing date, if printed
    Owner { answer: AnswerId, at: Time, reason: Option<String>, instead_of: Option<Box<Source>> },
    NotAnswered,                                                             // Fact::Filing only
}
pub enum Held { SourcesDisagree, SplitDiffers, NotAnswered }
pub struct Row { pub id: TransactionId, pub date: Date, pub amount: Money, pub account: AccountId, pub kind: Kind,
    pub description: Vec<String>, pub filing: Option<Filing>, pub held: Option<Held> }
pub enum Slot { Filed(Use), NotFiled(Kind), Held }
pub enum State { In(ReadingId), Refused { name: String, against: Option<DocumentId> }, Out(AnswerId) }   // the removal, replacement or undo that keeps it out
fn current(&self, t: &TransactionId, f: Fact) -> Current;    fn trace(&self, t: &TransactionId, f: Fact) -> Source;
fn lines(&self, t: &TransactionId) -> Vec<(LineId, DocumentId, &'static str)>;   // current lines and the rule or answer that put them there
fn transactions(&self, year: i32) -> Vec<Row>;                               // those with a source: by date, place on the page, IRI
fn year_totals(&self, year: i32) -> BTreeMap<Slot, (u32, Money)>;
fn behind(&self, year: i32, s: &Slot) -> Vec<(TransactionId, Money)>;        // sums exactly to that figure in `year_totals`
fn document(&self, d: &DocumentId) -> State;

// model/check.rs
pub fn all(m: &Model) -> Result<Vec<Finding>, QueryError>;                   // empty: all is well
pub struct Finding { pub what: &'static str, pub node: String }
```
- **Totals.** Every transaction with a source lands in exactly one slot: held, not filed, or by its filing (a split by its parts). Payments to a card are not special here: they stay under `NotFiled` by kind. Calling them transfers is W2's work.
- After `WhichAccount`, `MayRepeat`, `ReportDisagrees`, `Replaces`, `Overlaps` or `Rejected`, the caller stores the file with `refused_change` and asks him; the answer goes in with a new `statement_change` or `replace_change`.
- `OwnOnly`: "one charge" said of a charge named by `Which::Held`.
- `OtherAccount` and `SameDocument`: his pairing would join charges of two accounts, or two lines of one document. Accounts may differ only for a pair one of which asks about the other (section 5). `NoSource`: he answers about a charge that is not in force. `AlreadyIn`, `NotIn`: the new document is already in force, or the old one is not.
- Parts of a split have the sign of the whole. A split may replace the amount in the same click; the sum is then taken against the new amount.

## 9. Versions
- `id:records h:modelVersion` is in `g/shared`. Opening a store never writes it. The first change set of an empty journal adds `1`.
- Each term in `vocab.rs` carries the version it came in. `commit` raises the stored number, in the same row, when a change set first uses a term from a later version. Until then the previous build still opens the records, so a faulty update can be taken back.
- `open`: lower or equal, go on. Higher, `Newer`: the app stops with "These records were made by a newer version of HARVEST. Update the app to open them." An older build would leave the new facts out of its totals. No version in a journal that has rows, `NoVersion`: handled as damaged.
- A change that must rewrite old rows would need a backup first and a migration row. None exists.
- This number is apart from the journal's `user_version` (bytes) and `read::VERSION` (how files are read), which goes up whenever a layout may read a file differently. Reading old files again is started by a later part.

## 10. Tests
Statements come from `harvest-synth` or from hand-built `Draft`s passed to `prove`. Ids are counted, time is fixed. Tests are written first and seen to fail on their assertion. **T5 to T16 end with one shared check:** the journal loaded again gives the same export, and `check::all` is empty.

| Id | Test | Expect |
|---|---|---|
| T1 | `ontology_and_constants_agree` | the terms in `harvest.ttl` equal those in `vocab.rs`, both ways, and the version too; every `h:` term in `shapes.ttl` is declared; each shape that can be reported has its own IRI and one `sh:message` |
| T2 | `unknown_or_malformed_shapes_stop` | one bad shapes file for each refusal in the shape reader |
| T3 | `each_rule_has_a_breaking_and_a_passing_case` | for every shape in section 7, a small TriG pair with the verdict written by hand: exactly that node and shape, and none. A test fails when a shape has no breaking case |
| T4 | `touched_nodes_give_the_full_verdict`, property | 500 seeded change sets, a quarter broken: the same verdict as the shapes on the whole store. Every shape and every `h:reads` path is broken at least once |
| T5 | `literals_come_back_unchanged`, property | 200,000 amounts, the limits, every day of 2024 and odd texts: the same bytes and value from the store and N-Quads; `"12.50"` is `NotCanonical` |
| T6 | `a_statement_is_stored_whole` | each line, date, amount, total, region and text of the `Reading` is found; the totals equal the lines added in whole cents |
| T7 | `same_file_twice_changes_nothing` | `None`, also under another name, and after it was taken out |
| T8 | `overlap_counts_once` (G1c), property | statements and a yearly report of the same charges, repeats and an undated fee included: count and sum for each month are equal from statements, from the report, and from both in either order |
| T9 | `pairing_by_hand`, counts written by hand | made-only layout, 2.90 made on 30 December on the December and again on the January statement: 2 charges. The same with a yearly report showing both: 2. The same statement downloaded again as other bytes: no new charge. Two equal charges in one document: 2. Different references: 2. Closing days a month apart and no printed opening day: both filed. A period that overlaps: `Overlaps`. Reports made in June and December: `Replaces`. A report with 13.00 where the statement in force has 12.50 on that day: `ReportDisagrees`, in either order; "one charge": held, then 13.00 once he says so; "two": both. A charge made 8 days before closing, on a made-only statement's report only: filed, no question |
| T10 | `unlike_days_are_asked` | `MayRepeat` and nothing written; "one charge": 1; "two": 2; undo and redo of each. Undone "one": the line is held as `"not-answered"` and nothing counts twice |
| T11 | `corrected_statement` | one line 12.50, now 13.00: `Replaces`. After `replace_change`: 13.00 counts, 12.50 does not and is in no list; answers on the other lines hold. Undo: totals as before, the new document is out. Redo: replaced again. Taking out a statement and undoing it: the same |
| T12 | `answers_survive_a_new_reading` | `VERSION` 2 with another amount on one line: his amount and filing in force; after undo, the new reading's amount. **Quads added when nothing changed: at most one for each line, plus 15.** A line gone in version 2 and back in 3 is the same charge with its answers. A refused new reading changes no total. A corrected amount does not make a later paper's line a new charge |
| T13 | `account_choices` | a replaced card: `WhichAccount`, then "continues that account", and the next statement goes there by rule; a wrong choice changed: charges move with their answers; undone: back |
| T14 | `undo_restores_exactly`, property | 300 seeded chains of every kind of answer, undo and redo, whole clicks and parts, equal a simple list model: facts, graphs, totals. 45 more chains against a second list model that pairs while filing and knows `"not-answered"`. Each undo then redo changes nothing. An undone "one charge" given while filing is `"not-answered"`. An undo is refused only with `WouldConflict`: then `check::all` would have failed, or a paper put back would have a line of a pair neither joined nor answered |
| T15 | `held_split_comes_back`, `rule_never_outranks_owner` | split, correct, undo: as after the split; an answer with another `h:by` and a higher number loses |
| T16 | `year_change_moves_the_group` | after a date correction across the year end no quad of the group is in the old graph; undo brings all back. A December charge on a January statement is in December's year |
| T17 | `bad_answers_are_refused_by_name` | each `BuildError` once, except `Graph`, which the in-memory store cannot give |
| T18 | `nothing_is_written_when_refused` | after `Rejected`, `Stale`, `check`, and a failed append (a second connection holds the write lock): journal length, export and totals unchanged. `Broken`: a unit test in `graph.rs` passes a last step that fails, through a private function |
| T19 | `every_total_has_a_source` (G5), property | each slot equals the sum of `behind`; each part of it traces to a `Page` whose text parses to the value, or to `Owner`; the slots also equal those of a list model, and one year is worked out by hand |
| T20 | `versions` | newer; none; opening writes no row; a term marked version 2 in a test raises the number with its own row and not before |
| T21 | `whole_check_finds_damage` | written with `Records::commit`: a changed fact in force, a node in two graphs, two lines of one document on a charge, two overlapping statements, a total off by one cent: one finding each |
| T22 | `ids_from_the_screen_are_checked` | quotes, spaces, `>`, wrong prefix, capitals, wrong length: `None` |
| T23 | `check_within_budget`, `#[ignore]`, release | 12,000 charges, nine in ten filed, on 200 statements and 19 yearly reports without a card number. Building and checking: 300 answers, 300 pairing clicks, 300 undos of one, 300 statements their report already shows, 20 reports of 720 lines, 300 statements taken out, `check::all`; after a warm-up, 95th percentile within the speed targets of section 7. Prints median, 95th percentile, slowest and quad count |
| T24 | `a_changed_layout_needs_a_new_version`, since version 2 `every_pdf_reads_as_before` in `tests/exports.rs` | what is read from the committed fixtures hashes to the line in `readings.txt`; the failure text says to raise `read::VERSION` |

`tests/model_review.rs` holds the cases an independent review and a run with real papers found: accounts beside a report without a card number in every order, undone "one charge" answers, a paper moved to another account, an older reader, every copy replaced, the line a question names, a dead reading. 45 random chains of moves, new readings, removals and undos check that every held charge has a question and that either answer ends the hold. Two oracles hold the fast lookups to the slow ones on a few hundred random papers: candidates by day against by amount (`model_review.rs`), and the period table and `report-disagrees` against reading every paper (`model/oracle.rs`). Debug runs also compare the list of papers a filing puts together, and each kept paper, with a fresh read.

```
cargo clippy --locked -p harvest-core --all-targets -- -D warnings
cargo test --locked -p harvest-core
cargo test --locked --release -p harvest-core --test model_speed -- --ignored --nocapture
cargo llvm-cov --locked -p harvest-core --ignore-filename-regex 'core.src.(graph|journal|money)\.rs' --fail-under-lines 95 --fail-under-file-lines 95
python3 tools/privacy_guard.py --all --require-denylist
```

## 11. Done when
- All commands pass on the Mac, and CI passes on both systems. Every file in `model/` has 95% line coverage.
- T23 passes on the Windows runner, started by hand on the branch; its figures are added to `docs/measurements/store-and-shapes.md`.
- `cargo tree -e normal --target all -p harvest-core` lists no network crate (rule 7 of `W0-spikes.md`).

## 12. Out of scope, facts and risks
**Out of scope:** compressed payloads and the J1 loader; the intake loop and stored files; filing rules, entities, transfers, tax forms, workbooks, `Entry`; coverage months and history lists; screens; renaming or retiring a category; starting a new reading of old files; Start over.

**Verified 2026-12-22** in a scratch copy of the spike, `oxigraph` 0.5.14, `shacl-rust` 0.2.12, Mac, load average about 6:
- 200,000 amounts in the form of section 6, and both ends of `Money`'s range, come back from the store unchanged. `12.50` comes back as `12.5`, `12.0` as `12`, `-0` as `0`, `+00:00` as `Z`. Texts with quotes, line ends, combining accents, U+0000 and U+FFFD survive N-Quads.
- A draft of most shapes above gave the expected verdict on 28 change sets, among them removal, pairing, redo and no source, and the check on touched nodes agreed with the full check on each.
- On 576,000 triples, shapes and the Rust checks of step 3 together, except the vocabulary, one-fact and right-year lookups:

| Change set | Quads | Runs | Median | 95th percentile | Slowest |
|---|---|---|---|---|---|
| 60-line statement, all fields, two description rows | 2,394 | 300 | 15.2 ms | 17.2 ms | 22.5 ms |
| One filing | 10 | 300 | 0.43 ms | 0.55 ms | 0.83 ms |
| Taking out 60 lines | 300 | 150 | 2.8 ms | 3.3 ms | 5.6 ms |

- PROV-O terms, domains, ranges and the disjointness: read in `https://www.w3.org/ns/prov-o.ttl`. **Not verified:** builders, pairing and the interfaces have not been compiled or timed.

**Risks**
- *Windows time* rests on one ratio. If T23 misses, first run the plain property shapes of `Value` and `Money` in Rust on the added quads, with T4 as the proof; do not drop a rule.
- *Size.* About 48 triples for a filed charge, so 12,000 are above D14's 500,000. Opening took 1.9 of 5 seconds at that size. A statement and a report of the same charges store both sets of lines.
- *Rule 2a ignores days.* It assumes an issuer never uses a reference twice for one amount in one account. The private G1c run checks it, and `h:pairedBy` finds the charges.
- *A card month under 10 days* with no printed opening day is refused as overlapping.
- *A refused statement does not say which month it was for*, because `Refusal` carries no account or closing day. The approved "does not add up" mark in the month grid needs that from the reader. Listed for W1.
- *Rolled-back statements stay in memory* until the app restarts. Only refused change sets do this, and there are few.
