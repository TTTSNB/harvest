# W2-filing: accounts, money between accounts, filing, and what is missing

Plan: `docs/plan/PLAN.md` D5, D10, D16, D21, section 4 (1 to 13), gates G1c to G5, G12. Builds on `W0-model`, `W1-exports` and `W1-intake`. Written 2026-12-23. This file is public. Every example in it is invented, and shops and papers are named by shape.

**One question for the owner; nothing waits for it.** "Is the rental run in your own name, or does it have its own company and its own tax return?" *Recommended, and built unless he says otherwise:* money that moves between the business's accounts and his own is never a cost or income. It is listed apart as "Between you and the business", so his accountant sees it.

**One reading of the plan for the maintainer to confirm.** Behaviour 2 says that money between different entities needs a category. Here that holds for *other* companies and people, not between the business and himself. A business payment on his own card would otherwise count twice: as the card's charges and as the payment to the card.

## 1. Goal and parts
Every charge of a year stands in exactly one place: filed, moved, set aside, not filed, waiting for a paper, or held with a question. The totals follow from that, and few answers sort most of the money.

| Part | What | Needs on `main` |
|---|---|---|
| **A. Pure rules** (sections 4, 5, 8) | merchant names, matching of accounts, day coverage, on plain structs without the graph; the generator `household` | nothing more: **can start before exports are filed** |
| **B. Answers** (3) | terms, shapes, builders, undo | `W1-exports` Part B |
| **C. Ledger** (6, 7, 9, 10) | the one place where a charge stands, totals, rules, suggestions, list of work, effort command | Parts A and B |
| **D. Questions and commands** (11) | queue, wording, contract files | Part C, `W1-intake` Part B, `W1-exports` Part C |

One builder takes one part; they merge in this order. Tests come first and are seen to fail on their assertion.

**Settled here, with the reason**

| Choice | Why |
|---|---|
| Matches, rule filings, suggestions and gaps are worked out from the records, never stored | The same papers in any order give the same result, a late or removed paper needs no repair, and undo is the existing undo |
| A rule never writes a filing on a charge | Switching a rule off takes back exactly what it did |
| A payment is matched only if one of the two papers *says* that money moved | Two equal amounts alone prove nothing |
| When it is not certain, both sides are held and he is asked | A held charge is in no total, so doubt never counts twice |
| Learned filing is tested on his own answers, for business and personal apart, by the same function that files | What was measured is what runs. One side can pass long before the other |
| A rule points to a charge, not to a text | A better merchant reader in a later version does not break his rules |

## 2. Files
| File | Content |
|---|---|
| `crates/core/src/file/{merchant,links,days}.rs` | Part A: pure functions |
| `crates/core/src/file/{ledger,history,work}.rs` | Part C: the ledger; suggestions and learned rules; order of work |
| `crates/core/src/model/said.rs` | Part B: builders of the answers in section 3 |
| `crates/core/src/model/{vocab,place,work,check,query,answer,build}.rs`, `ontology/{harvest,shapes}.ttl` | Part B: terms, graphs, shapes, `Row` fields |
| `crates/synth/src/household.rs` | several accounts, the money between them, and the truth |
| `crates/core/tests/{links,ledger,filing,ledger_speed,private_filing}.rs`, `crates/cli/src/main.rs` | tests; `harvest-cli effort` |

No new crate.

## 3. What he says: terms and shapes
All additive. If no records exist when Part B merges, the terms join model version 1, else 2. No term of `W0-model` changes its meaning.

| Term | Properties | Says |
|---|---|---|
| `h:Entity` | `h:label`, `h:role` (`"business"`, `"self"`, `"other"`) | whose books. One `business` and one `self` are made with the first answer; `other` as often as needed |
| `h:Ownership`, answer about an account | `h:entity`; `h:usedFor` (`"business"`, `"personal"`, `"both"`), required unless the role is `"other"`; `h:card` (0 or 1) | whose account this is and what it is used for. With `h:card`: the same for the charges of one card on it |
| `h:Always`, answer about a charge | `h:use` (`"business"` with `h:category`; `"personal"`; `"set-aside"`; `"transfer"` with `h:to` an account; `"review"`), `h:since` | "always like this" for the merchant of that charge, from that day. `"review"` is "ask me each time" |
| `h:Learned`, answer about nothing, `h:by "history"` | `h:use` (`"business"` or `"personal"`), `h:since` | HARVEST began to file this side from history. Written by HARVEST, undone by him |
| `h:Join`, answer about a charge | `h:to` a charge | their two merchants are one |
| `h:Parting`, answer about a charge | | numbers count in this merchant's name: each number is a group of its own |
| `h:SameMoney`, `h:NotSame`, answers about a charge | `h:to` a charge | these two papers show one payment; they do not |
| `h:NoStatement`, answer about an account | `h:from`, `h:to` (0 or 1) | no paper is expected in these days; without an end the account is closed |
| `h:payee` | on `h:Filing`, text, 0 or 1 | who a check was written to |

**Graphs.** `SameMoney` and `NotSame` sit with the charge they are about, like a `Filing`. The others are in `g/shared`: a rule is not a fact of the one charge it points to. So `place::anchor` gets these classes, and `Work::group` leaves out answers that belong in `g/shared`. `reach` in `answer.rs` accepts an undo of an answer that is about nothing.

**Shapes.** One for each class, in the form of `FilingForm` and `Pairing`: what it is about and to, once each, with its class; the words from the lists above; `h:since`, `h:from`, `h:to` as `xsd:date`; `h:from` not after `h:to`; a payee not blank. `SameMoney` and `NotSame` join two different charges. `h:by` gains `"history"`, only on `Learned`. **Reserved words used now:** `Entity`, `entity`, `payee`, `NoStatement`, `"history"`. `Rule`, `Cardholder` and `Counterparty` stay reserved and unused.

**Which answer is in force.** Live ones only. Of several of one class about the same thing (an account, an account with a card, a merchant), the highest number wins, as in `W0-model`. `SameMoney` and `NotSame` about one pair, in either direction, are one thing.

**Set-up in one step.** HARVEST lists the accounts it has found. For each he picks one of four; one click stores all:

| He picks | Stored |
|---|---|
| Only for the business | `business`, `"business"` |
| Only personal | `self`, `"personal"` |
| Both | `self`, `"both"` |
| Not mine, it belongs to another company | a named `other`; nothing on it is in his totals |

- **An account he has not answered for** is read and matched as his own, because its papers are in his folder. No rule files anything on it, and the question stands first in his list.
- **"Only personal" is an answer for every charge on it:** they are filed personal without a question. He can still file single ones as business.
- **A second cardholder** is a card ending printed on a charge that no statement of the account prints as its own. It is asked once: "Someone buys with card 8820 on this account. What is it used for?", with the same choices. Until then nothing of that card files itself. If an account has such a card, a charge that prints no ending is treated like the most careful of its cards.
- **An account without papers** can be made by naming it ("Card, blue"), for use in "always a payment to". When its first paper comes, `W0-model` asks which account it is.

## 4. Merchants
`merchant::key(text) -> Option<Key>` works on the first description value of the charge's first line (`Row::description[0]`). It knows no shop, bank or service.
1. Capitals; apostrophes removed; cut at everything that is not a letter, a digit, `&` or `*`.
2. From the first word without a digit on, words that hold a digit are dropped: store numbers, telephone numbers, order codes, dates.
3. `*` stays as a word. So `QX *CORNER CAFE` and `CORNER CAFE` are two merchants until he joins them: the word before a star may be a card processor or the shop itself, and no text says which. A star at the end is dropped.
4. A United States state code at the end is dropped if at least two words remain.
5. No word without a digit: no key.

| Text | Key |
|---|---|
| `RIVER HARDWARE #0412 DOVER NH` | `RIVER HARDWARE DOVER` |
| `BIGSHOP MKTPL*2K3AB19`, `BIGSHOP MKTPL*ZZ81Q` | `BIGSHOP MKTPL` |
| `QX *CORNER CAFE` | `QX * CORNER CAFE` |
| `7-TWELVE 33121 SALEM MA` | `7 TWELVE SALEM` |
| `12345` | none |

- **Too narrow is the safe side.** The town stays, because no rule can tell it from a name. When two keys begin with the same two words, or with the same first word of six letters or more, the pane says "Same shop?" and one click joins them. HARVEST never joins by itself.
- **Merchant** = the keys joined by live `Join` answers. After a `Parting` the dropped words are part of the key, for example for `CARD PAYMENT 4417` and `CARD PAYMENT 8820`. A `Join` and a `Parting` can be undone like every answer.
- **Checks.** A text whose key is `CHECK`, `CHECK PAID` or `CHECK NO` has no merchant: each check stands alone, no rule covers it, and filing it as business needs a payee.
- A charge without a source keeps its last line's text, so a rule that points to it still works.
- **Display:** the first description of the newest charge, as printed.

## 5. Money between accounts
`links::settle(&[Charge], &Said, &Cover) -> Links`. Pure; its result depends only on the *set* of charges, never on their order.

**Who speaks.** A *speaker* is a charge whose own paper says that money came from or went to another account. All others are *silent*.

| Relation | Speaker | Silent partner | Amounts |
|---|---|---|---|
| `Load` | app row of kind `Transfer` | `Paid`, `Received` or `Purchase` | opposite |
| `Card` | `Payment`, or `PaymentOrCredit` below zero | bank `Paid`, or `BalanceTransfer` on another card | opposite |
| `Behind` | app row with `through`, or any row of `pay-list` | `Paid`, `Received`, `Purchase`, `Credit`, `PaymentOrCredit` | the same, sign included |

**A candidate pair** is one speaker and one silent charge for which all of this holds:
- two accounts; both charges have a source, are not held by the model, and are not `Hold` or `Pending`; the silent one has no `through` and is not from `pay-list`;
- printed amounts, never corrected ones, to the cent. If a `Transfer` out carries an `h:fee`, the partner's amount is the total less the fee;
- at most 5 days apart, year end or not. *The day* of a charge is the earliest posting day on its current lines, else the earliest day made. Undated charges have no candidates;
- if `through` ends in digits that are the ending of exactly one account, the silent charge is on that account. If they fit none: no candidate, and an item "an account ending 9911";
- no live `NotSame` between them.

**Evidence.** A candidate has it if one of these holds:
1. `through` named the account; or the silent text has a word whose digits, without leading `X`, are exactly the four-digit ending of the speaker's account and of no other.
2. *A known route:* the silent charge's merchant is known to pay that account. Either he said so (`Always`, `"transfer"`, `h:to`), or it shows: at least 3 pairs of this merchant and account in which each side is the other's only candidate, and no charge of this merchant without any candidate on a day whose 5 days before and after are covered on that account.

**Settling**
1. A live `SameMoney` is a pair, if both charges have a source and equal or opposite printed amounts. Both leave the search.
2. A charge that has a candidate with evidence loses those without.
3. Charges connected by the remaining candidates form a *cluster*. It is **settled** if every candidate in it has evidence, it has one relation, one account on each side, and equally many charges on each side, and the pairs taken in order of day (then IRI) are all within 5 days. Those are the pairs. If any full pairing exists, the one in order of day is one, and every full pairing gives the same totals.
4. Every other cluster is **open**: all its charges are held and he is asked.

**What a pair means**
- `Load`, `Card`: both are *moved*, not spending and not income. A fee inside the transfer is a piece of its own, not filed, under the merchant "Fees of *account*".
- `Behind`: the app or `pay-list` row stands, because it says who was paid. The other is its *twin* and counts nowhere. One exception: if he has filed only the twin as business or personal, the twin stands with that filing and the app row counts nowhere.
- For rules and suggestions the row that stands uses its own merchant, and if that has none, the twin's. So a rule he made before the app's paper came still holds.
- *One of the two accounts belongs to another company:* no transfer. His own charge asks for a category, with the reason "another company".

**When new facts meet his earlier answer**

| Case | Then |
|---|---|
| Both sides of `Behind` filed by him, in the same way | the app row counts. No question |
| Both filed, in different ways | the app row is held: "This is one payment, filed twice. Which one is right?" The twin counts nowhere |
| A side of `Load` or `Card` filed by him as business, personal or split | that side is held: "You filed this 50.00 under Supplies. It went into *App*, and what *App* paid is listed there." He answers "It only moved" or "It is another payment" (`NotSame`) |

The last row differs from point 3 of `W1-exports` section 7, which leaves his filing alone. There the app's payment would count beside it: 50.00 twice. His answer is not lost: it returns when the pair goes. The accountant's export stops while a charge is held for one of the last two reasons.

**A side without a partner**

| Charge | Stands as |
|---|---|
| Speaker of `Load`, or of kind `Payment` | moved. An item for the other account, if section 8 does not already show its gap |
| `PaymentOrCredit` without candidates | not filed: it may be a refund |
| Speaker of `Behind` whose named account is covered 5 days before and after | held: "The paper of *Checking* does not show this payment." Filing it is the answer |
| Any other speaker of `Behind` | counts as usual |
| Silent charge on a known route to account A, the 5 days around it covered on A | held: "This went to *Card 4417*, but its paper does not show it" |
| The same, not covered | *waiting for a paper* of A. Never spending, always shown with its amount |

**Several accounts, partial amounts, currency.** One payment made from two sources appears in an app as two transfers, and each finds its own partner. Amounts that differ are never matched. Only US dollar rows are lines (`W1-exports`). A silent pair, such as checking to savings, is not matched: he files each side as moved, and "always" makes it a route.

**Undo and papers that go.** `SameMoney`, `NotSame` and `Always` are answers with a click. When a paper is taken out, its charges have no source, the pair is gone, and the other side stands as this section says for a side without a partner. When it returns, so does the pair.

**Why no order of files counts twice or loses anything**
1. The set of charges in force is the same in every order of papers (G1c: T8 of `W0-model`, E11 of `W1-exports`), and `settle` depends only on that set and his answers.
2. Section 6 gives each piece one place, by the first rule that applies.
3. *Twice* would need two charges for one payment, both counted. If they are a candidate pair, they are settled (one counts at most) or open (none counts). If they are not, the amounts differ, the days are more than 5 apart, or no paper speaks. A named account that is covered and shows nothing is held. What remains is in section 13.
4. *Lost* would need a real cost in a place outside the totals without his word. Moved and twin need a pair with evidence or the paper's own word; waiting and held are shown with their amounts and keep the year from being complete.

Tried 2026-12-23 with a draft: 300 invented households, 50,179 rows with many equal round amounts. Shuffled rows gave the same result every time, no second side was left to count as spending, no real purchase was hidden, and 509 rows were held.

## 6. Where a charge stands
The ledger cuts a charge into *pieces* that sum to its amount in force: one, or the parts of his split, or transfer and fee. Each piece gets the first place that applies:

| # | Condition | Place |
|---|---|---|
| 1 | held by the model | `Held` |
| 2 | the account belongs to `other` | `OtherBooks` |
| 3 | kind `Hold`; or `Pending` and not filed by him | `NotFinal` |
| 4 | in an open cluster, or a conflict of section 5 | `Held` |
| 5 | in a settled pair | `Moved`, `Twin`, or go on (the side that stands) |
| 6 | filed by him | `Business(category)`, `Personal`, `SetAside`, `Moved`; sent back: `NotFiled`, and no rule applies |
| 7 | a side without a partner, section 5 | `Moved`, `Held`, `Waiting(account)`, or go on |
| 8 | the account or card is only personal | `Personal`; if a business "always" fits as well: `NotFiled`, both named |
| 9 | an "always" fits (section 7) | as it says |
| 10 | a learned rule fits (section 7) | `Business(category)` or `Personal`, marked |
| 11 | else | `NotFiled` |

Steps 8 to 10 need: an answer for the account and the card, a kind that asks and is not `Other`, and no open "same account?" question about the account (`W1-exports` section 9).

**His ways to file.** All exist in `W0-model` except the last two.
- *One charge or a ticked group:* one `Filing` for each ticked charge, one click. It covers exactly the charges he saw. What comes later is not covered; it gets a suggestion.
- *Split:* a business share in percent (0.01 to 99.99) for one or more ticked charges, or in dollars for a single one, with a reason. The business part is rounded to the cent, half away from zero, and the personal part is the rest. If a part would be zero, the charge is named and nothing is stored.
- *Send back:* the charge is not filed, and no rule touches it until he files it.
- *Always:* with the ticked charges or alone.
- *Check:* with the payee.

**Categories** are his own: he adds one while filing (`category_change`). HARVEST ships none. **The door for past workbooks:** `categories_change` takes a list in one click, and `history` takes labelled past rows beside his filings, for suggestions only. The workbook task fills both and brings no amounts.

## 7. Rules and suggestions
**"Always" is his word.** It covers the merchant of the charge it points to, from `h:since` on: 1 January of the year he is sorting. So a rule made today never changes an earlier year. He sees before he confirms: "This files 14 charges now, 612.40, and later ones."
- It fits a charge on or after `h:since` with this merchant. A category of kind expense also takes a refund (amount below zero), if the merchant has an earlier or same-day charge at least as large. Otherwise money coming in is asked about. A category of kind income takes only money coming in.
- *Not offered:* when he has filed this merchant in two ways; for checks; for `Other`. The shop that sells everything falls out here by itself. For a company that belongs to `other`, "always" is his confirmation of behaviour 2.
- *A new "always" for the same merchant* undoes the old one in the same click. Two that differ can then only meet through a `Join` or an undo; in that case neither files, and he is asked.
- *Shown* on the charge: "Filed by a rule you made on 3 March: always Supplies." Settings lists each rule with its charges and amount this year and how many he filed otherwise himself. *One charge is wrong:* he files it or sends it back; the rule stays. *Switched off:* undo of the `Always`, at any later time. What it filed is then not filed.

**A learned rule** needs no word from him. It fits a charge when all of this holds, and `history::fits` is the only place that says so:
- he has filed at least 3 charges of this merchant himself, all in one way: personal, or business in one category. One charge filed otherwise, split, set aside or sent back, in any year, ends it for good (undo brings it back). This is "never for merchants that changed sides", and it keeps out the shop that sells everything;
- the amount lies between half the smallest and twice the largest of those; a refund follows the condition above;
- on a second cardholder's card, at least 3 of those were bought with that card;
- the merchant is not another company, a check, or on a route, and has no "ask me each time".

**When it may file (G4 with D21), for *business* and *personal* apart**
- *Checked charges* are those he filed himself, whole, as business or personal. Rule filings are never evidence. Each is tried with `fits` as if only his filings of *other years* were known. If `fits` would have filed it on this side, it is one checked row: right if side and category are what he said, else wrong. Past workbook rows give suggestions, never checked rows, because they reach a charge by its amount.
- *The side passes* with at least 150 checked rows from at least 40 merchants and an exact one-sided 95% lower bound (Clopper-Pearson) of at least 90%. The bound is worked out in whole numbers of rows from a table made by the test, so Mac and Windows agree.

| Checked rows | Wrong ones allowed | Right at least |
|---|---|---|
| under 150 | does not pass | |
| 150 | 8 (bound 90.6%; with 9: 89.8%) | 94.7% |
| 200 | 12 | 94.0% |
| 300 | 21 | 93.0% |
| 400 | 29 | 92.8% |
| 600 | 47 | 92.2% |

A rule that is right 94 times in 100 passes from about 200 rows on. The more he has filed, the closer to 90% it may be; right only 9 times in 10 never passes.

**What that means for him**

| Side | Evidence | When |
|---|---|---|
| Personal | 150 rows of 40 known shops is within an ordinary year | At the earliest when he has filed one year himself and most of a second, because each row is checked with *other* years. Whether it passes then is decided by the count of wrong ones |
| Business | the 40 *shops* are the hurdle, not the 150 rows: 40 business shops, each filed at least 3 times in one year and bought from again in another | **Not in the first years, and perhaps never.** A small rental uses few shops again and again. If ten more became known each year, it would take four years; with fewer, longer. No limit on precision changes this |

**Until a side passes, only "always" files by itself** (and "only personal" accounts, which are his answer). Everything else is suggested. So for business costs "always" is the real tool, and one tick for each regular shop does more than any learned rule.

**Starting, seeing, stopping**
- When a side passes for the first time, HARVEST writes one `Learned` for it, with `h:since` 1 January of the year he is sorting. Earlier years never change. He reads: "HARVEST now files personal charges of shops it knows. It was right in 236 of 250 past cases. See them. Switch off."
- *Marked:* each such charge says "Filed by HARVEST from your history: 7 times Personal, never otherwise." *One list* shows all of them for the year, with count and amount, newest first.
- *One click:* "Not right" on a charge sends it back, and that merchant files nothing more from history. "Switch off" undoes the `Learned`: all of them are not filed again, and it is not switched on again by itself. Undo of that click brings all back.
- *If later answers bring a side below the limit,* it stops at once: what it filed is not filed but suggested, ticked, with a note. A charge he corrects counts as checked and wrong; one he leaves alone counts as nothing. So this evidence can only be too strict.

**A suggestion** is worked out from his own filings, all years, and past workbook rows. Rule filings, moved money and checks do not count.

| Strength | When | Shown |
|---|---|---|
| `Usual` | at least 2 charges of this merchant filed, all alike | "Filed 3 times under Supplies, never otherwise." Ticked in the list "Suggested" |
| `Once` | exactly 1 | "Last time: Supplies." Not ticked |
| `Kind` | merchant never filed; the paper prints a merchant code; at least 5 charges of at least 3 merchants with this code, all alike | "Other shops of this kind were always Personal." Not ticked |
| none | filed in different ways, or nothing known | "You filed this shop as Supplies 3 times and as Personal 5 times", or "New" |

Split charges count as "in different ways", but the last percentage and reason are filled in when he opens Split. Accepting the ticked list is one click and one undo, and stores his filings.

## 8. What is missing
`days::cover(papers, said) -> Cover` gives each account its covered days, from papers in force.

| Paper | Covers |
|---|---|
| Statement | from its printed opening day to its closing day. Without an opening day: from the day after the closing day of the statement 20 to 40 days before, else 28 days back |
| Export | its first to its last row |
| Two exports of one account | also the days between, if the last balance of one is the first balance before the rows of the next |
| Yearly report | nothing: it does not show whether statements are missing (`W0-model`) |

Up to 10 uncovered days beside an export count as covered, with a note ("the list ends on 20 December"); a quiet week is not a missing paper.

**Expected** is every day from the account's first covered day to today less 10 days. If the first statement begins with a balance that is not zero, the account is older: then from 1 January of the first year for which he has any paper. Days of a live `NoStatement` are not expected. An account that he only named is expected from its first to its last payment.

| Month | When |
|---|---|
| Covered | every expected day is covered |
| Part, Gap | some, or none, are |
| Not expected | no day is expected |
| Later | the month is not over by 10 days |

**Items**, each one line, never one per payment: a run of gap days in one account ("*Card 4417*: August is missing. 2 payments went to it."); two neighbouring balanced statements whose balances do not chain ("Something is missing between 14 March and 13 April"); an account that is named by its papers but not known ("an account ending 9911"); payments to a card that no paper shows ("*Card 4417* was paid 12 times from an account you have not added"). He adds the paper, or says "There is none" or "This account is closed". If a payment on a known route falls into such days, the item comes back.

**A year is complete** in two steps, shown apart. *All papers are here:* the year is over, no gap, no break, no account without an answer, and no document waiting for him. *Everything is sorted:* also nothing `NotFiled`, `Held` or `Waiting`. A paper that was refused does not say which year it is for, so it counts against each open year until it is read or left out. An export for the accountant is possible before that and says what is open; only the two conflicts of section 5 stop it.

## 9. The numbers
`Ledger::year(y)`: for each place the number of pieces and their sum, and the check that all sums together equal the amounts of all charges of the year.

| Total | From |
|---|---|
| Income and costs by category | `Business`. They belong to the business, whichever account paid |
| Personal; Set aside | shown, not in the workbook's totals |
| Not filed yet | `NotFiled` |
| Held; Waiting for a paper; Not final | each on its own, with its reason. Never added to another |
| Between accounts; Between you and the business | `Moved`; the second when the two accounts have the roles `business` and `self` |
| Counted on another paper | `Twin`: a number of rows, no amount in any total he sees |

- **A year starts empty** by construction: a place needs a charge, and a charge needs a paper of that year. Rules, suggestions and past workbooks hold no amounts.
- **The turn of the year.** A charge is in the year of its date in force (`W0-model`). A payment behind an app row counts in the year of the row that stands. Two sides of a transfer may lie in two years; no cost changes, and the year shows "On the way at the end of the year: 500.00".
- **Trace (G5).** `Ledger::why` gives the step of section 6 and what it rests on: his answer, the partner and its page, the route with its pairs, the rule, or the history. Amounts still lead to the page through `Model::trace`.

## 10. What he is asked first
1. Whose accounts and cards are these: one screen, one click.
2. Held questions that repeat: one route is one question ("Are these 12 payments on *Checking* payments to *Card 4417*?"). Yes is an `Always`, no a `NotSame` for each pair.
3. Merchants, by money: the sum of absolute amounts not filed, divided by the number of ways in which he has filed this merchant so far (at least 1). Those with a `Usual` suggestion are one list with one button.
4. Single held charges, and checks.

A group is one merchant in one year, with charges of an unanswered card apart. **Share sorted** = absolute amounts in `Business`, `Personal`, `SetAside` over those plus `NotFiled` and `Held`. At 90% he is told that he can stop.

**G12.** `harvest-cli effort --year Y --answers FILE` starts with no filing in Y, takes the list in this order, answers from the file, and counts until 90%. One group filed one way is one decision, one filed in k ways is k; an accepted list counts once as a click and once for each merchant in it. It prints: decisions, clicks, share after 10, 25 and 50, and nothing else. In the repo it runs on `household`; on the Mac the maintainer runs it with real answers, from a file outside the repo, and sets the target after the first run.

## 11. Interfaces
```rust
// file/merchant.rs
pub struct Key(String);                                                      // no text in Debug
pub fn key(text: &str, numbers: bool) -> Option<Key>;                        // numbers: after a Parting
pub fn is_check(k: &Key) -> bool;       pub fn alike(a: &Key, b: &Key) -> bool;      // "Same shop?"

// file/links.rs
pub struct Charge { pub id: TransactionId, pub account: AccountId, pub day: Option<Date>, pub printed: Money, pub fee: Option<Money>,
    pub kind: Kind, pub speaks: Option<Relation>, pub through: Option<String>, pub merchant: Option<u32>, pub endings: Vec<String> }
pub enum Relation { Load, Card, Behind }
pub enum Link { Pair { with: TransactionId, relation: Relation, speaker: bool, by: Evidence }, Open(Vec<TransactionId>), Alone(Alone) }
pub enum Evidence { Named, Route, Said(AnswerId) }
pub enum Alone { Speaker, NotShown(AccountId), Waiting(AccountId), UnknownAccount(String) }
pub fn settle(charges: &[Charge], said: &Said, cover: &Cover) -> HashMap<TransactionId, Link>;   // absent: an ordinary charge

// file/days.rs
pub fn cover(papers: &[PaperDays], said: &[NoPaper], today: Date) -> Cover;
impl Cover { pub fn month(&self, a: &AccountId, year: i32, month: u8) -> Month; pub fn missing(&self, year: i32) -> Vec<Missing>; pub fn around(&self, a: &AccountId, d: Date) -> bool; }

// file/history.rs
pub enum Side { Business, Personal }
pub struct Record { pub rows: u32, pub wrong: u32, pub merchants: u32 }      // of checked charges
impl Record { pub fn passes(&self) -> bool; }                                // 150 rows, 40 merchants, wrong_allowed(rows)
pub fn wrong_allowed(rows: u32) -> Option<u32>;                              // the most for a bound of at least 90%

// file/ledger.rs
pub enum Place { Business(CategoryId), Personal, SetAside, Moved, Twin, OtherBooks, NotFinal, Waiting(AccountId), Held(Why), NotFiled }
pub enum Why { Model(Held), WhichPayment, FiledTwice, FiledButMoved, NotShown(AccountId) }
pub struct Books { /* Model and Ledger, private */ }
impl Books {
    pub fn open(m: Model, today: Date) -> Result<Books, QueryError>;
    pub fn commit(&mut self, b: Built) -> Result<i64, WriteError>;           // the only way in: the ledger never lags behind
    pub fn begin_learned(&self, year: i32, cx: &mut Context) -> Result<Option<Built>, BuildError>;   // asked after each commit; None unless a side passes and never had a `Learned`
    pub fn model(&self) -> &Model;    pub fn ledger(&self) -> &Ledger;
}
impl Ledger {
    pub fn year(&self, y: i32) -> Result<Year, QueryError>;                  // Year { places: BTreeMap<Place, (u32, Money)>, by_role, on_the_way, share }
    pub fn behind(&self, y: i32, p: &Place) -> Vec<(TransactionId, Money)>;
    pub fn why(&self, t: &TransactionId) -> Vec<(Place, Money, Step)>;
    pub fn learned(&self, y: i32) -> Vec<(TransactionId, Money)>;            // the one list
    pub fn record(&self, s: Side) -> Record;
    pub fn work(&self, y: i32) -> Work;                                      // questions, then groups, in the order of section 10
    pub fn would(&self, a: &Always) -> (u32, Money);                         // what a rule would file now
    pub fn complete(&self, y: i32) -> Complete;                              // { papers, sorted, open: Vec<Reason> }
}

// model/said.rs; Decision gains one variant for each, so that one click can hold several
pub enum Decision { /* as before */ Owner(AccountId, Option<String>, Owner), Always(TransactionId, Always), Join(TransactionId, TransactionId), Part(TransactionId),
    SameMoney(TransactionId, TransactionId), NotSame(TransactionId, TransactionId), NoStatement(AccountId, Date, Option<Date>), Payee(TransactionId, Filing, String) }
pub fn entity_change(..) -> Result<(EntityId, Built), BuildError>;   pub fn account_change(..) -> Result<(AccountId, Built), BuildError>;   // a name; an account without papers
pub fn categories_change(m: &Model, list: &[(String, CategoryKind)], cx: &mut Context) -> Result<Built, BuildError>;
// BuildError gains PayeeNeeded, NotEqual (SameMoney with other amounts), SameAccount, DatesReversed
// Row gains card, merchant_code, through, fee, layout, printed amount, printed days, and `sent_back`
```
**How the ledger keeps up.** `Books` holds one plain row for each charge with a source. After a commit it reads again only the charges whose group was touched (`place::anchor` of each changed subject), then works out merchants, links, cover, history and places *in full*. Nothing of these is updated in part, so nothing can be stale. When the date changes, the last step runs again. At start the rows are read by one pass over each predicate, not charge by charge. `Model::year_totals` stays for the tests of `W0-model`; no screen and no export uses it.

**Commands** (Part D), as in `W1-intake` section 10: `year({ year })`, `work({ year })`, `transactions({ year })`, `coverage({ year })`, `rules()`, `learned({ year })`, `would({ always })`; and with `{ click }` or `{ code }` as answer: `file({ charges, filing, always?, payee?, reason? })`, `split(..)`, `own({ accounts })`, `join`, `part`, `same_money`, `not_same`, `no_statement`, `rename`. "Decide later" is kept by the screen and not in the records. `questions()` gains:

| Code | He reads |
|---|---|
| `whose_account`; `whose_card` | What is this account used for? / Someone buys with card {ending} on this account. What is it used for? |
| `route` | Are these {n} payments on {account} payments to {other}? |
| `which_payment` | {other} shows a payment of {amount}. Which of these is it? None of them. |
| `filed_twice`; `filed_but_moved` | This is one payment, filed twice. Which one is right? / You filed this under {category}, but it only moved to {other}. |
| `not_shown`; `waiting_paper` | {account} should show this payment, but does not. What was it? / This went to {account}. Its paper is not here yet. |
| `rules_differ`; `payee` | Two of your rules fit this shop. Which one holds? / Who was this check written to? |
| `learned_on`; `learned_off` (notices) | the text of section 7 / HARVEST no longer files these by itself: it was wrong too often. They are in your suggestions. |

**Speed**, 12,000 charges in 8 accounts over 4 years, 95th percentile on the Windows runner. The draft of `settle` in Python took 11 ms on the Mac for 12,968 rows; nothing else here is timed.

| What | Budget |
|---|---|
| Links, cover, history, places in full | 40 ms |
| One answer or undo; one "always" that files a year of charges (building, checks, ledger) | 100 ms |
| A group of 300 | 1.5 s |
| A 60-line statement | 300 ms |
| Reading all rows at start | 1.5 s, inside the 5 s of S1 |

If one is missed: stop and report. A group is never cut into several clicks.

## 12. Tests
`household`: seeded; a checking account, two cards (one with a second cardholder), an app with and without `through`, a `pay-list`. It writes real papers and the truth: which rows are one payment, which are costs, what is missing. All model tests end with the shared check of `W0-model`.

| Id | Part | Test | Expect |
|---|---|---|---|
| F1 | A | `keys_by_hand` | the table of section 4; `BIGSHOP MKTPL*QWERTYU` keeps `* QWERTYU`; `CO OP` stays; `JOE'S DINER 603-555-0100 NH` is `JOES DINER`; `CHECK 1088` is a check; with numbers, `CARD PAYMENT 4417` and `8820` differ |
| F2 | A | `links_by_hand` | each row of the relation table: a pair. 5 days apart: a pair; 6: none. One cent off: none. Two loads of 50.00 in one week and two bank rows: two pairs in order of day. Two bank rows, one load: open, 3 held. A `through` ending that fits another account: no candidate there. A fee of 1.75 in a transfer of 100.00: partner 98.25 |
| F3 | A | `routes_by_hand` | 2 pairs: open; the 3rd: all settled; one more bank row of that merchant on covered days without a partner: open again; the same on uncovered days: settled, and that row `Waiting`. A plumber paid the same amount in the same week: an ordinary charge |
| F4 | A | `any_order_gives_the_same`, property | 500 households, rows shuffled: equal results; the pairing in order of day is full whenever any is (against all permutations, up to 5 a side) |
| F5 | A | `cover_by_hand` | opening printed or not; a statement of 14 March to 13 April alone: both months in part; exports that chain and do not; a list from 3 January to 20 December: covered, one note at each end; first balance not zero: gaps before; closed; December covered by the statement that closes in January |
| F6 | B | `answers_and_shapes` | T1 to T4 of `W0-model` with the new terms; each new `BuildError` once; graphs as in section 3, also after the charge a rule points to changes its year |
| F7 | B | `undo_restores_exactly`, property | T14 of `W0-model` with the new answers in the chains |
| F8 | C | `every_piece_stands_once`, property | 300 households with random answers and undos: each piece in one place; the sum over places equals the amounts of all charges, in whole cents; `behind` sums to each figure |
| F9 | C | `nothing_twice_nothing_lost` (G1c), property | 200 households, papers added in 5 orders, all answers from the truth: costs and income equal the truth in each order. Without answers: `Business` empty, and each true cost is in `NotFiled` or `Held`. Papers left out: each true cost whose paper is here is not in `Moved` or `Twin` |
| F10 | C | `a_paper_that_comes_later` | bank row filed as Supplies, then the app's paper with `through`: Supplies 50.00 once. Both filed alike: once, no question; differently: `FiledTwice`, 50.00 held once. With a transfer instead: `FiledButMoved`; "it only moved": 0.00; `NotSame`: 50.00. App paper taken out: Supplies 50.00 again; undone: as before. A rule on the bank text files the app row after it comes |
| F11 | C | `always_by_hand` | 14 charges now, a 15th with the next statement; none before `since`; undo: all 15 not filed; one sent back stays out; a refund goes with it, money from a stranger does not; two rules after a join: neither; a second card without an answer: not filed, after "both": filed |
| F12 | C | `the_limit_is_exact` | `wrong_allowed`: 149: none; 150: 8; 200: 12; 300: 21; 400: 29; 600: 47; every value to 2,000 against the binomial sum in whole-number arithmetic. 39 merchants: does not pass |
| F13 | C | `learned_by_hand` | 150 rows, 8 wrong, 40 merchants, personal: on; business in the same records, with 4 merchants: nothing filed. 9 wrong: nothing. No checked row uses its own year or a rule filing. A merchant with 2 filings, one filed otherwise once, an amount over twice the largest, an unknown card, a possible partner: not filed. "Not right": back, and that merchant stops. Switched off: all not filed, not on again; undone: the same list. Below the limit: all suggested. None before `since` |
| F14 | C | `suggestions_by_hand` | the table of section 7 |
| F15 | C | `owners` | the four choices; no answer: matched, never filed by rule; "only personal" with one charge filed business; `other`: in no total, and a payment to it asks |
| F16 | C | `groups_and_splits` | 12 charges at 50%: 24 parts, one click, one undo; 0.01 at 50%: refused, named; a check without a payee: `PayeeNeeded` |
| F17 | C | `a_new_year_is_empty` | rules, history and an app; no paper of 2026: every figure of 2026 is absent. A transfer of 30 December and 2 January: no cost in either year, 500.00 on the way |
| F18 | C | `complete` | each reason of section 8 alone keeps the year open; all solved: both steps true |
| F19 | C | `the_ledger_never_lags`, property | after each of 300 random commits the ledger equals one opened afresh |
| F20 | C | `effort_by_hand` | a household with 10 merchants and known amounts: exact decisions, clicks and shares; output holds no planted word |
| F21 | C | `ledger_speed`, `#[ignore]`, release | the budgets of section 11; prints median, 95th percentile, slowest |
| F22 | D | contract files, wording | each command and code once; no key or full account number in an answer |

**Private checks**, on the maintainer's Mac, `#[ignore]`, counts only, in chat only, targets written before the run:
- P1 merchants: no group with two merchants by the maintainer's own list; how many merchants fall into more than one group.
- P2 links: papers in 3 orders give equal figures; each automatic pair is read once by the maintainer, and none is wrong; open clusters and routes asked, per year.
- P3 totals: for each year the sum of all places equals the prototype's sum of rows.
- P4 G4: `Record` for each side by the finished code, with labels from his own decisions; also by dollars, against "file nothing", business-or-personal alone, and the share of *shops* without a mistake. The first `Learned` in his records waits for this run.
- P5 G12: the effort figures.

```
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p harvest-core -p harvest-synth -p harvest-cli
cargo test --locked --release -p harvest-core --test ledger_speed -- --ignored --nocapture
HARVEST_PRIVATE_FILING=<folder outside the repo> cargo test --locked -p harvest-core --test private_filing -- --ignored
cargo llvm-cov --locked -p harvest-core --fail-under-lines 95 --fail-under-file-lines 95
python3 tools/privacy_guard.py --all --require-denylist
```

**Done when**
- **A:** F1 to F5 pass on both systems. P1 has no group with two merchants, or section 4 is revised before Part C starts: stop and report.
- **B:** F6 and F7 pass, and every test of `W0-model` and `W1-exports` with no expected value changed.
- **C:** F8 to F21 pass, F21 on the Windows runner with its figures in `docs/measurements/store-and-shapes.md`. P2 and P3 pass. P4 and P5 are reported.
- **D:** F22 passes.
- New files have 95% line coverage each.

## 13. Out of scope, facts and risks
**Out of scope:** reading past workbooks, order histories and receipts; mileage (it reads `Business` charges by merchant); tax forms; books of a second company; loans (their interest needs the lender's paper; until then he names the loan as an account and its payments wait); retiring a category; tax-form lines; screens (W3).

**Verified 2026-12-23** with a draft in Python on invented data: the keys of section 4 and F1; the limits in the table of section 7; that the pairing in order of day is full whenever one exists (20,000 random cases); the 300 households of section 5. **Not verified:** nothing here was compiled; the shapes have not been run; the draft did not have fees, partial cover or his answers; how often the merchant rule is too narrow on real papers (P1); the 3 charges and the amount range of `fits` are chosen, not measured (P4).

**Risks**
- *A payment and its twin more than 5 days apart*, with no account named: both are asked about, and he could file both. The pane shows an equal amount within 15 days as a hint, never as a match.
- *At the limit, one learned filing in ten may be wrong.* A cost filed as personal is a deduction he loses without noticing. The mark, the one list and the amount range are the guard; the packet for the accountant names how many were filed this way.
- *Charges of one shop are right or wrong together,* so 150 rows prove less than 150 separate cases. By shops alone, 40 without a mistake give 92.8%, and with one mistake 88.7%. G4 counts rows; P4 prints the shops beside them.
- *Accepting a ticked list without looking* makes evidence that agrees with HARVEST. P4 uses decisions he made before it suggested anything.
- *A route that is not one.* Three chance pairs of one shop with one account, and no contrary row, would hide real costs. `why` and the list of routes in Settings show each; `NotSame` or "ask me each time" ends it. P2 reads them all.
- *A route can open again* when a contrary row arrives. His own "yes" does not.
- *Chains of three:* a card paid through an app that is itself paid by a bank. The app row stands as not filed, and he files it as moved.
- *A silent charge that both a card and a `pay-list` claim* is held.
- *Two merchants under one text*, for example a marketplace with many sellers: "always" is his choice there. `Parting` helps only if numbers tell them apart.
- *A wrong "only personal"* hides costs of the business. The year shows personal money by account, and the answer can be changed at any time.
