# W2-filing: accounts, money between accounts, filing, and what is missing

Plan: `docs/plan/PLAN.md` D5, D10, D16, D21, section 4 (1 to 13), gates G1c to G5, G12. Builds on `W0-model`, `W1-exports` and `W1-intake`. Written 2026-12-23, reworked once the same day after an independent review. This file is public. Every example in it is invented, and shops and papers are named by shape.

**One question for the owner; nothing waits for it.** "Is the rental run in your own name, or does it have its own company and its own tax return?" Until he answers, money between the business's accounts and his own is neither cost nor income. It is listed apart as "Between you and the business". If he answers "its own", each such payment is held with the question "Was this pay or rent to you, or did it only move?" (section 5).

**Proposal, open until the maintainer confirms it.** Behaviour 2 of the plan says that money between different entities needs a category. Here that means *other* companies and people, not himself and the business, as long as he has not said "its own tax return". Otherwise a business payment on his own card counts twice: as the card's charges and as the payment to the card.

## 1. Goal and parts
Every charge of a year stands in exactly one place: filed, moved, not counted again, not filed, waiting for a paper, or held with a question. The totals follow from that, and few answers sort most of the money.

| Part | What | Needs on `main` |
|---|---|---|
| **A. Pure rules** (sections 4, 5, 8) | merchant names, matching of accounts, day coverage, on plain structs without the graph; the generator `household` | nothing more: **can start before exports are filed** |
| **B. Answers** (3) | all terms, shapes, builders, undo | `W1-exports` Part B |
| **C. Ledger** (6, 7, 9, 10) | the one place where a charge stands, totals, "always", suggestions, what changed, list of work, the learned rule as a *report*, effort command | Parts A and B |
| **D. Questions and commands** (11) | queue, wording, contract files | Part C, `W1-intake` Part B, `W1-exports` Part C |
| **E. Learned filing on** (7) | start, stop, notices, the list | Part D, and P3 signed by the maintainer |

One builder takes one part; they merge in this order. Tests come first and are seen to fail on their assertion.

**Settled here, with the reason**

| Choice | Why |
|---|---|
| Matches, rule filings, suggestions and gaps are worked out from the records, never stored | The same papers in any order give the same result, a late or removed paper needs no repair, and undo is the existing undo |
| What an answer changes in any year is worked out before it is stored, and shown | Old figures would otherwise move in silence |
| A match needs a paper that *says* money moved, and an account named by the paper or by him | Two equal amounts alone prove nothing |

## 2. Files
No new crate.

| File | Content |
|---|---|
| `crates/core/src/file/{merchant,links,days}.rs` | Part A: pure functions |
| `crates/core/src/file/{ledger,history,todo}.rs` | Part C: the ledger; suggestions and the learned rule; order of work |
| `crates/core/src/model/said.rs` | Part B: builders of the answers in section 3 |
| `crates/core/src/model/{vocab,place,work,check,query,answer,build,mod}.rs`, `ontology/{harvest,shapes}.ttl` | Part B: terms, graphs, shapes, `Row` fields |
| `crates/synth/src/household.rs` | several accounts, the money between them, and the truth |
| `crates/core/tests/{links,ledger,filing,ledger_speed,private_filing}.rs`, `crates/cli/src/main.rs` | tests; `harvest-cli effort` |

## 3. What he says: terms and shapes
All additive. If no records exist when Part B merges, the terms join model version 1, else 2; so all of them come in Part B, those of Part E too. No term of `W0-model` changes its meaning.

| Term | Properties | Says |
|---|---|---|
| `h:Party`, under `prov:Agent` | `h:label`, `h:role` (`"business"`, `"self"`, `"other"`) | whose books, a person or a company. One `business` and one `self` are made with the first answer; `other` as often as needed |
| `h:OwnTaxReturn`, answer about the `business` party | `h:says` (`"yes"`, `"no"`) | the owner's question above |
| `h:Ownership`, answer about an account | `h:entity`; `h:usedFor` (`"business"`, `"personal"`, `"both"`), required unless the role is `"other"`; `h:card` (0 or 1); `h:since` (0 or 1) | whose account this is and what it is used for; with `h:card`, one card on it. Without `h:since` it holds for all days |
| `h:PaidFrom`, answer about an account or one charge | `h:through` (0 or 1, as printed), `h:paidBy` accounts and `h:notFrom` accounts (0 or more, together at least 1) | the payments that this app lists, with this word for the account that paid, come from these accounts and not from those. About a charge: the same for that payment alone |
| `h:Always`, answer about a charge | `h:use` (`"business"` with `h:category`; `"personal"`; `"set-aside"`; `"transfer"` with `h:to`, 1 or more accounts; `"review"`), `h:since`, `h:upTo` (money without a sign; not for `"transfer"` and `"review"`) | "always like this" for the merchant of that charge, from that day, up to that amount. `"review"` is "ask me each time" |
| `h:Join`, `h:NotJoined`, answers about a charge | `h:with` a charge | their two merchants are one; they are not, and "Same shop?" is not asked again |
| `h:SameMoney`, `h:NotSame`, answers about a charge | `h:with` a charge | these two papers show one payment; they do not |
| `h:NoStatement`, answer about an account | `h:from`, `h:to` (0 or 1) | there is nothing more for these days; without an end the account is closed |
| `h:FilesFromHistory`, answer about nothing, `h:by "history"` | `h:side` (`"business"`, `"personal"`), `h:since` | HARVEST files this side from history. Written by HARVEST |
| `h:Certainty`, answer about nothing | `h:atLeast` (90, 95, 99, 100) | how sure HARVEST must be before it files from history; 100 is never. None: 90 |
| on `h:Filing` | `h:payee` (text, 0 or 1), `h:offered` (`"usual"`, `"once"`, 0 or 1) | who a check was written to; the sort of suggestion he accepted. Only a whole filing can be accepted |
| on `h:Filing` and `h:Part` with use `"transfer"` | `h:to` an account (0 or 1) | where the money went |

- `h:offered` and not another `h:by`: in `W0-model` any other `h:by` ranks below his older answers, so an accepted suggestion could lose to an earlier "send back".
- **Graphs.** `SameMoney`, `NotSame` and a `PaidFrom` about a charge sit with that charge, like a `Filing`. The others are in `g/shared`: a rule is not a fact of the one charge it points to. So `place::anchor` gets these classes, `Work::group` leaves out answers that belong in `g/shared`, and `reach` in `answer.rs` accepts an undo of an answer about nothing.
- **Shapes.** One for each class, in the form of `FilingForm` and `Pairing`: the properties, counts, words and target classes of the table; days as `xsd:date`, `h:from` not after `h:to`; texts not blank; an account not in both `h:paidBy` and `h:notFrom`; two different charges in `Join`, `NotJoined`, `SameMoney` and `NotSame`; an upper amount above nothing. `h:to` stays for where money went and for a last day. `h:by` gains `"history"`, only on `FilesFromHistory` and its undo.
- **Which answer is in force.** Live ones only. Of several about the same thing (an account with a card from a day, an account with a word, an account and first day for `NoStatement`, a setting) the highest number wins; of `PaidFrom`, a later one replaces the earlier only for the accounts it names (`h:paidBy` and `h:notFrom`). `Join` and `NotJoined` about one pair, in either direction, are one thing, and so are `SameMoney` and `NotSame`. "Always" is a timeline (section 7).

- **As built (Part B).** A rule, a `Join` and a `NotJoined` are about merchants: they stay when the paper of their charge is taken out; every other answer about a charge that is gone is none until the paper is back. A second rule for one charge from one day is refused unless the same click takes the first back (`always_change`). `h:Certainty` and `h:FilesFromHistory` are written by `Decision::Certainty`, `history_change` and `history_stop`.
- **Past workbook rows never enter the records as answers.** The workbook is a stored document, and its rows are read from it.
- **For Part C.** An answer about a charge whose lines he put on another charge stays about the old one and counts for nothing: list such answers once, or ask again.

**Set-up in one step.** HARVEST lists the accounts it has found. For each he picks one of four; one click stores all, for all days:

| He picks | Stored |
|---|---|
| Only for the business | `business`, `"business"` |
| Only personal | `self`, `"personal"` |
| Both | `self`, `"both"` |
| Not mine: another company's or person's | a named `other`; nothing on it is in his totals |

- **A later change** holds from 1 January of the year he is sorting (`h:since`), and the screen says so. **An account he has not answered for** is read and matched as his own, because its papers are in his folder. No rule files anything on it, and the question stands first in his list.
- **A second cardholder** is a card ending printed on a charge that no statement of the account prints as its own. It is asked once: "Someone buys with card 8820 on this account. What is it used for?", with the same choices. Until then nothing of that card files itself. If an account has such a card, a charge that prints no ending is treated like the most careful of its cards.
- **An account without papers** can be made by naming it ("Card, blue", "Loan"), for "always a payment to". When its first paper comes, `W0-model` asks which account it is.

## 4. Merchants
`merchant::key(text) -> Option<Key>` knows no shop or bank. It knows a few words that only say how money moved.
1. Capitals without accents, so that composed and decomposed letters are one. A date is removed: `12/23` or `12/23/26` anywhere, `12-23` with two digits on each side. Apostrophes are removed. The rest is cut at everything that is not a letter, a digit, `&` or `*`.
Leading `ACH DEBIT`, `ACH CREDIT`, `ACH PAYMENT`, `ACH`, `CHECKCARD`, `DEBIT CARD PURCHASE`, `PAYPAL`, `POS DEBIT`, `POS PURCHASE`, `PURCHASE AUTHORIZED ON`, `VENMO` and `ZELLE` (also `TO`, `FROM`, `PAYMENT TO`, `PAYMENT FROM`) name nobody: the key is what follows them, past any codes, and there is none if nothing does.
2. After the first word without a digit, words that hold a digit are dropped: store numbers, telephone numbers, order codes. One exception: a number of one or two digits directly after the first word stays (`MOTEL 6`).
3. `*` stays as a word. So `QX *CORNER CAFE` and `CORNER CAFE` are two merchants until he joins them: the word before a star may be a card processor or the shop itself. A star at the end is dropped.
4. A United States state code at the end is dropped if at least two words remain, `&` and `*` not counted (`SMITH & CO` keeps both).
5. No word without a digit: no key. Without a key no rule and no group applies to the charge.

| Text | Key |
|---|---|
| `RIVER HARDWARE #0412 DOVER NH`; `12/23 RIVER HARDWARE DOVER NH` | `RIVER HARDWARE DOVER` |
| `BIGSHOP MKTPL*2K3AB19`, `BIGSHOP MKTPL*ZZ81Q` | `BIGSHOP MKTPL` |
| `QX *CORNER CAFE` | `QX * CORNER CAFE` |
| `7-TWELVE 33121 SALEM MA`; `MOTEL 6 DOVER NH`; `PRAIRIE 01/14` | `7 TWELVE SALEM`; `MOTEL 6 DOVER`; `PRAIRIE` |
| `12345` | none |

- **The texts of a charge** are the first description value of *every* line it has, or had when a paper last showed it. A list and a statement may print one shop in two ways. The keys on one charge are one merchant if they begin with the same word; else the first line's key counts, because two equal charges of one day can be paired crosswise and must not join two shops. A charge without a source has no `Row`; `Books` reads its last lines, which stay in the records, so a rule that points to it still holds.
- **Merchant** = keys that are one by the line above or by a live `Join`. Too narrow is the safe side, so the town stays.
- **"Same shop?"** compares two keys by their *names*. A name is what is left of a key when these are taken away: leading words that begin 10 or more different keys of one account (a bank's own opening words); then, if a star stands before the last word, everything up to the first star (who took the card, not who was paid); then stars and the words `THE OF AT AND & A ON IN FOR`. It is offered when both names begin with the same two words, or when one name is a single word of six letters or more and the other begins with it. `QX * CORNER CAFE` and `CORNER CAFE`: yes; `QX * CORNER CAFE` and `QX * NOODLE LANTERN`: no; `FOOD AT NOODLE LANTERN` and `FOOD AT CORNER CAFE`: no; `RIVER HARDWARE DOVER` and `RIVER HARDWARE SALEM`: yes.
- **When it is asked:** only beside something he is doing with one of the two: an "always", or filing a group. It is never an item of his list, and HARVEST never joins by itself. After P1 (2026-12-23): no group held two merchants, so the keys stay as they are; the older form of this question paired too many different shops, so it was tightened to this one.
- **Checks.** A text whose key is `CHECK`, `CHECK PAID` or `CHECK NO`, with or without a number or a state after it, has no merchant: each check stands alone, no rule covers it, and filing it as business needs a payee.

## 5. Money between accounts
`links::settle` is pure; its result depends only on the *set* of charges and answers, never on their order.

**Who speaks.** A *speaker* is a charge whose own paper says that money came from or went to another account. All others are *silent*.

| Relation | Speaker | Silent partner | Amounts |
|---|---|---|---|
| `Load` | app row of kind `Transfer` | `Paid`, `Received` or `Purchase` | opposite |
| `Card` | `Payment`, or `PaymentOrCredit` below zero | bank `Paid`, or `BalanceTransfer` on another card | opposite |
| `Behind` | app row with `through`, or any row of `pay-list` | `Paid`, `Received`, `Purchase`, `Credit`, `PaymentOrCredit` | the same, sign included |

**The source of a `Behind` row** is the account, or accounts, it was paid from. The first that applies:
1. a live `PaidFrom` about the charge; 2. one about its account with the same `through` (for `pay-list`: without one);
3. digits at the end of `through` that are the ending of exactly one account, or of a card printed on charges of exactly one account. An ending is 4 to 6 digits, here and in a bank's text; a shorter one that a paper prints names nothing. An app often prints the number of a debit card, which no statement shows; then nothing fits.
4. Otherwise the source is *not known*: every row with this word is held, and he is asked **once**: "*App* paid with an account ending 5678. Which of yours is it?", with "None of these". That is a `PaidFrom` about the account with this word, all accounts shown in `h:notFrom`; the rows then count, and an item says "an account ending 5678 is not here". The question comes again only when an account that is in neither list has a candidate for one of these rows; every row with the word is then held again for this question.

**A route** says which accounts a silent merchant pays: `Always`, `"transfer"`. It exists only by his word.

**A candidate pair** is one speaker and one silent charge for which all of this holds:
- two accounts; both have a source and a day, are not held by the model, and are not `Hold`, nor `Pending` unless he filed them; the silent one has no `through` and is not from `pay-list`;
- printed amounts, never corrected ones, equal to the cent. For a `Transfer` out with an `h:fee` the partner's amount is the total less the fee. For `Behind`, a payment and the fee row with its id are one speaker with their sum;
- at most 15 days apart, year end or not. *The day* of a charge is the earliest posting day on its current lines, else the earliest day made;
- for `Behind`, the silent charge is on an account of the known source, or on any account not in `h:notFrom`;
- no live `NotSame` between them.

**Who carries an app's payments.** No paper ties a bank row to an app, so only his word does. What it teaches is a *carrier*, not a shop: the app or processor word a bank text begins with (`PAYPAL`, `VENMO`, or the words before a star), else its merchant key. `ZELLE` is no carrier: it pays people from the bank itself and has no list of its own, so the payee is what counts. Every `SameMoney` of a `Behind` row teaches that this carrier, on this account, is how this app's payments read there, whoever was paid. With that, a payment paid partly from the app's balance, or one of two equal payments, cannot count twice or hide another cost, except by a word of his that is not true or in the cases that stay open (the end of this section):
- A `Behind` pair has no evidence without the taught carrier. An equal amount on a near day under another is asked: "Which of these is it?" Where a carrier is taught, a row under another still is asked beside it if it fits the day as well or better; if the taught one alone fits better, they are a pair.
- A `Behind` row without a partner is held while a smaller row of the same sign, on its source, within 15 days, stands in no pair: one under the taught carrier, or any row where none is taught yet for that account. He is shown up to 12, the nearest first. A row paired by its amount alone is asked too if such a smaller row is as near to it as its partner, or nearer, or, up to 15 days, if its bank row may itself be the part of another payment of that app account, on that source, that has no partner (held in an open cluster or not): of two payments of X and 2X, each half from the balance, the part of the larger is the whole of the smaller. A pair so contested is such a payment too, for its own part may be the whole of the next smaller one (X, 2X and 4X): the payments that stand for the part of another grow from those without a partner, round by round, from what the papers say before any question, so that no order of papers matters. The larger is offered only the rows that no pair has. His `SameMoney` settles it.

It has **evidence** if it is at most 5 days apart and an account is named: for `Behind`, the source is known and the text is taught (where a carrier is taught on that account, a row under another does not count as named in step 2 unless it is as near in days as the proven ones); for `Load` and `Card`, the silent merchant has a route to the speaker's account, or its text has a word whose digits, without leading `X`, are the ending of that account and of no other.

**Settling**
1. A live `SameMoney` is a pair, and both leave the search. Both charges must have a source and be able to be candidates (not held by the model, no `Hold`, no `Pending` he has not filed, two accounts), and the amounts must fit; he may join what days and routes would not. For `Behind`, a bank or card row that is *smaller*, of the same sign and on a possible source, also fits: "Part of it was paid from the app's own balance" (a fee taken from the balance, too). The app row counts in full and the smaller row is its twin. An answer that names a charge that is gone is no answer; a charge named in two answers gets neither.
2. A candidate without evidence is dropped if both its charges have one with evidence, or if one has and no route or ending names the account for it. A candidate dropped for the first reason comes back if, after step 3, one of its two charges is in a settled pair and the other is not: the other may be what the paired one truly goes with. So a bank row 6 to 15 days late, beside an equal purchase within 5 days, keeps all of them in one open cluster; dropping it would count that payment twice. The cost: in 500 invented households, after all answers, 7,509 of 47,459 rows are held instead of 5,497.
3. Charges connected by the remaining candidates form a *cluster*. It is **settled** if every candidate has evidence, it has one relation, one account on each side and equally many charges on each side, and the pairs taken in order of day (then IRI) are all candidates (a `NotSame` can break one) and within 5 days. For `Behind`, the silent account must also be covered from 5 days before to 15 days after each payment's day, the span in which its own row may still come, or an equal purchase would stand in for a row on a paper not added yet; some pairs at the ends of the papers are asked about until the next paper comes. A `PaymentOrCredit` speaker may be a refund: it is settled only if its card shows no `Payment` row of that amount within 15 days of the bank row, and the card is covered from 15 days before to 15 days after it. If any full pairing exists, this one is one, and all give the same totals.
4. Every other cluster is **open**: all its charges are held, also those he has filed, and he is asked. Each is shown the other side of its cluster.

**What a pair means**
- `Load`, `Card`: both *moved*. A fee inside the transfer is a piece of its own, not filed, under the merchant "Fees of *account*".
- `Behind`: the app or `pay-list` row stands, because it says who was paid. The other is its *twin* and counts nowhere. If he has filed only the twin as business or personal, the twin stands with that filing and the app row counts nowhere.
- An "always" on the twin's merchant does not file the row that stands. The row says: "Your rule for *bank text* filed this until the paper of *App* came. File it once here."
- *One account belongs to another company or person:* no transfer. His own charge asks for a category, with that reason. A transfer of his with nothing printed or said, met only by an equal amount on that account, is moved, unless the two are at most 5 days apart: then it is not filed, with the note that the other account is perhaps another's.
- *The business has its own tax return, and the accounts are `business` and `self`:* `Load` and `Card` pairs are held as `PayOrMoved`, one question for each merchant, until he files the business side: as moved, or as a cost, which then counts.

**When a pair meets his earlier filing**

| Case | Then |
|---|---|
| Both sides of `Behind` filed in the same way | the app row counts. No question |
| Both filed, in different ways | the app row is held: "This is one payment, filed twice. Which one is right?" |
| A side of `Load` or `Card` filed as business, personal, or a split with such a part | that side is held: "You filed this 50.00 under Supplies. It went into *App*, and what *App* paid is listed there." Answers: "It only moved", "It is another payment" (`NotSame`) |

This replaces the table and points 1 to 4 of `W1-exports` section 7: nothing is written on either side, and in the last case his filing does not stand, because the app's payment would count beside it. It returns when the pair goes. The accountant's export does not stop for it: such a payment stands on "Not sorted" and in no total, so nothing counts twice (`W3-export` section 1).

**A side without a partner.** *Covered* means: that account's papers cover the 5 days before and after. Two silent sides, such as checking to savings, are not matched: he files each as moved.

| Charge | Stands as |
|---|---|
| Speaker of `Load`, or of kind `Payment` | moved, with an item for the other account if section 8 shows no gap |
| `PaymentOrCredit` | not filed: it may be a refund |
| Speaker of `Behind`, source known, all its accounts covered | held, also if he has filed it: "The paper of *Checking* does not show this payment." Answers: "It is this row" (equal amounts of any day: `SameMoney`), "Part of it was paid from the app's own balance" (the same, with a smaller row), "It was paid another way" (`PaidFrom` about the charge, `h:notFrom`; no other term), "Later" |
| Speaker of `Behind`, source known, not covered | counts. When the paper comes, it pairs or is held |
| Silent, with a route, all its accounts covered | held: "This went to *Card 4417* or *Card 8820*, but neither paper shows it" |
| Silent, with a route to an account without any paper, or on a day of a live `NoStatement` | not filed: "No paper will show this. What was it?" Answers: "It only moved", "Split it", "Later" |
| Silent, with a route, else | *waiting for a paper*. In no total of costs, always shown, and in his list of work |

**Why no order of files counts twice or loses anything**
1. The charges in force are the same in every order of papers (T8 of `W0-model`, E11 of `W1-exports`), and `settle` depends only on them and his answers.
2. *Twice* needs both rows of one payment counted. Within 15 days and with equal amounts they are candidates: settled, and one counts at most, or open, and none does. Else a `Behind` row is held, because its source is unknown or its account is covered and shows nothing, or, for a payment paid in part from the balance, because its part stands unexplained: also where the pair by amount is the part of another payment (section 5, "A `Behind` row without a partner"). A word of his that a payment "was paid another way" is taken as said: with it no bank row is left for the payment to rival, and a bank row of the app's text that he files as a cost then counts beside the other payment (175.00 for 150.00 in the X and 2X case; the larger being so said, 200.00 if he then pairs the smaller truly). A `Load` or `Card` speaker never counts at all.
3. *Lost* needs a real cost in `Moved` or `Twin`: that takes the paper's own word, his word, or an equal amount within 5 days on an account that a paper or he named. Held and waiting are shown with their amounts.
4. A payment paid partly from the app's balance needs his word: its rows differ in amount, so the app row is held while the bank's part stands unexplained, also when another payment's whole has the amount of that part (X and 2X within days: the 2X is asked about the row that is free first, the contested one after the 1X is answered). What stays open: a second carrier for the same app on one account, not yet taught, on a part row; a payment whose source he has not named is no rival until he does (the pair of a smaller payment stands and its part may count beside it, 75.00 for 50.00, until he answers which account paid; then the smaller is asked); payments of two accounts of one app do not rival each other, only those of one app account; and a fee taken from the balance makes the bank row smaller, so each such payment is asked singly (the fee is not learned, because amounts are not guessed).

`settle` does not know whose an account is: Part C takes another company's accounts out before it, holds the pairs of `PayOrMoved`, and holds a `Behind` row that has no day.

Tried 2026-12-23 with a draft: 320 invented households, a debit card number no statement shows, bank rows up to 8 days late, many equal round amounts, and each paper left out in turn. When every row that was not held was filed as a cost, no payment counted twice and no real cost was hidden. After one source and two route answers, 72 of 6,711 rows were held; before them, 3,843 of 6,670. The draft gave routes and sources by hand, as his answers would.

Measured on 200 households of three months (the ledger's F9, 19,624 rows), some of whose banks print "PAYPAL *SHOP", some only the app's words, some two texts for one app: with nothing answered 9,738 rows are held, after the source and route answers 8,864, and once he has also said of one payment for each app, bank account and carrier which row it is, 2,597. Answering one row at a time clears all of them in 3,519, 1,786 and 1,023 questions. The test fails above 51, 47 and 14 rows held in 100. Offering the larger payment the contested row too, so that he could answer in one go, held 69,027 of the 490,331 rows of the 5,000 households once taught (14.08 in 100, over the ceiling, 27,426 questions) and broke the assertion that a payment whose source is not shown is held as such (`an_unknown_source_holds_every_row_with_its_word_until_answered`); it is not built. An owner with one bank account, two cards and one app, walking the list of work from the top, gives on average 1 source, 4.0 answers about which row an app's payment is, 3.9 routes, 16.0 merchants and 2.4 single charges: 27 answers. The same tests pass on 5,000 households (490,331 rows). With nothing answered 243,363 rows are held and 88,537 questions clear them; after the source and route answers 223,825 and 45,746; once taught 66,871 (13.64 in 100) and 26,896. Before the part of one payment was kept from being taken for the whole of another, the same households gave 87,971, 45,185 and 26,338 questions and 64,078 rows (13.07 in 100) held once taught, and two of them (seeds 2100 and 3904) counted a part twice.

## 6. Where a charge stands
The ledger cuts a charge into *pieces* that sum to its amount in force: one, or the parts of his split, or transfer and fee. Each piece gets the first place that applies:

| # | Condition | Place |
|---|---|---|
| 1 | held by the model | `Held` |
| 2 | the account belongs to `other` | `OtherBooks`; if he has filed the charge: `Held`, "You filed this, and now the account is another company's. Which holds?" |
| 3 | kind `Hold`; or `Pending` and not filed by him | `NotFinal` |
| 4 | held by section 5: an open cluster, an unknown source, a conflict, a covered account that does not show it | `Held` |
| 5 | in a settled pair | `Moved`, `Twin`, or go on (the side that stands) |
| 6 | filed by him | `Business(category)`, `Personal`, `SetAside`, `Moved`; sent back: `NotFiled`, and no rule applies |
| 7 | a side without a partner, section 5 | `Moved`, `Waiting(account)`, `NotFiled`, or go on |
| 8 | the account or card is only personal | `Personal`. But if a business "always", the learned rule (on or off) or a `Usual` or `Once` business suggestion fits: `NotFiled`, both named: "You usually file this shop under Supplies, but this card is only personal". The same where his answer `h:AskAgain` names a category for this charge (W2-workbooks section 7): it is read after his own filings, and a past workbook is never read here |
| 9 | an "always" fits | as it says |
| 10 | the learned rule fits and is on | `Business(category)` or `Personal`, marked |
| 11 | else | `NotFiled` |

A silent charge with a route that is held in step 4 leaves that place when he files it. Steps 8 to 10 need an answer for the account and the card, a kind that asks and is not `Other`, and no open "same account?" question about the account (`W1-exports` section 9).

**His ways to file**
- *One charge or a ticked group:* one `Filing` each, one click. It covers exactly the charges he saw; later ones get a suggestion.
- *Split:* in percent (0.01 to 99.99) for one or more charges, or in dollars for one, with a reason. The business part is rounded to the cent, half away from zero; the rest is personal. A part that would be zero is refused, and the charge named. In dollars a part may also be *moved*, with the account it went to: **a loan payment** is a cost (the interest) and money moved (the rest). HARVEST does not know the interest; he reads it from the lender's paper. A split never becomes an "always", because interest changes each month: the next charge of this merchant opens with the last split filled in: percent, or categories and accounts with the amounts left empty.
- *Send back:* not filed, and no rule touches it until he files it. *Always* (section 7), with the ticked charges or alone. *Check:* with the payee.

**What an answer changes in other years.** Every answer, undo and filed paper can move figures of any year, because places are worked out. So `Books::preview` works out all years with the change and gives the differences.
- An answer or undo that changes a year he has begun or exported, other than the one he is sorting, is not stored at first. *Begun* (D24): before the change, a payment of that year has a filing of his in force (filed, split, or accepted as suggested; not "sent back", not a rule or an account answer alone). Other years are changed at once and named in the note: "This also set 2024 and 2026.", with "See what changed" and Undo. He reads "This also changes 2024: Supplies was 1,210.00, will be 1,250.00", and confirms or stops.
- Papers are filed in the background, so there he is told after: `also_changed`, with undo of the click where one exists, else "Take the paper out". *Door for W3:* a year he has exported can be closed. A change that names a closed year is then refused until he opens it.

**Categories** are his own: he adds one while filing (`category_change`). HARVEST ships none. **The door for past workbooks:** `categories_change` takes a list in one click, and `history` takes `Past { year, text, side, category }` rows, for suggestions only. The workbook task makes them and brings no amounts.

## 7. Rules and suggestions
**"Always" is his word.** It covers the merchant of the charge it points to, from 1 January of the year he is sorting (`h:since`), until a rule of that merchant with a later first day begins: for a charge, the rule holds whose first day is the latest one not after the charge's day. A route, too, is used only from its day. Years before that never change; later ones do, and he sees it before he confirms: "This files 14 charges in 2025 (612.40) and 9 in 2026 (233.10), and later ones."
- *Up to an amount:* `h:upTo` is twice the largest charge it covers when he confirms. A larger one is asked about, with the rule named.
- *Direction:* only money going out, or only money coming in, like the charge it was made on. One exception: a rule for a cost also takes a refund, if the merchant has an earlier or same-day charge at least as large.
- *A second cardholder's card:* only if the rule was made on a charge of that card, or he has filed 3 charges of that card for this merchant himself.
- *Not offered:* when he has filed this merchant in two ways; for checks; for `Other`. The shop that sells everything falls out here by itself. For another company, "always" is his confirmation of behaviour 2.
- *A new "always" for the same merchant* takes back, in its click, only the old ones with the same or a later first day; earlier ones stay and hold until it begins. Of use transfer, it names their accounts too. Rules differ only when they have the same first day, which can then happen only through a `Join` or an undo: neither counts, and he is asked.
- *Shown:* "Filed by a rule you made on 3 March: always Supplies." Settings lists each rule with its charges and amounts by year, and how many he filed otherwise. *One charge is wrong:* he files it or sends it back; the rule stays. *Switched off:* undo of the `Always`; an older rule of the merchant then holds again for those days, and `preview` shows what that changes; without one, what it filed is not filed.

**Order (D23).** The percentage of `W2-suggest` and its reason come first; what follows here is the fallback where that gives none. His own answer and his "always" stay above both.

**A suggestion** is worked out from his own filings and past workbook rows, all years. Rule filings, moved money and checks do not count. Accepting the ticked list is one click and one undo, and stores his filings, marked `h:offered`.

| Strength | When | Shown |
|---|---|---|
| `Usual` | at least 2 charges of this merchant filed, all alike | "Filed 3 times under Supplies, never otherwise." Ticked in the list "Suggested" |
| `Once` | exactly 1 | "Last time: Supplies." Not ticked |
| none | filed in different ways (a split counts as one), nothing known, or money going the other way than his filings (but a refund no larger than an earlier or same-day charge; past rows alone: only money going out) | "You filed this shop as Supplies 3 times and as Personal 5 times", or "New" |

- **As built.** `history::suggested` is that fallback. Money that only moved and a charge sent back are no way of filing a shop; a shop only ever set aside or split gets no suggestion.

**The learned rule.** `history::fits` is the only place that says whether it fits a charge:
- he has filed at least 3 charges of this merchant himself (accepted suggestions count here), all in one way: personal, or business in one category. One charge filed otherwise, split, not counted again or sent back, in any year, ends it. This is "never for merchants that changed sides";
- the amount lies between half the smallest and twice the largest of those; direction, refund and second cardholder as for "always";
- the merchant is not another company, a check, or on a route, and has no "ask me each time".

**When it may file (G4 with D21), for business and personal apart**
- *Checked rows* are charges he filed himself, whole, as business or personal, one at a time or in a group he ticked himself. Filings with `h:offered`, rule filings and workbook rows are never checked rows: they agree with HARVEST by construction, or reach a charge by its amount. Each checked row is tried with `fits` as if only his filings of *other years* were known. If it fits, the row is right when side and category are what he said.
- *A side passes* with at least 150 checked rows from at least 40 merchants and an exact one-sided 95% lower bound (Clopper-Pearson) over rows of at least his limit, 90% unless he changed it. For 90%:

| Checked rows | under 150 | 150 | 200 | 300 | 400 | 600 |
|---|---|---|---|---|---|---|
| Wrong ones allowed | does not pass | 8 | 12 | 21 | 29 | 47 |

A rule that is right 94 times in 100 passes more often than not from 200 rows, and 4 times in 5 from 300. Charges of one shop are right or wrong together, so the same bound over *shops* (wrong if one of its rows is) is always printed beside it: in P3 and above the list of learned filings. It decides nothing.
- *Personal:* rows and shops are within reach, at the earliest when he has filed one year himself and most of a second, without the suggested list.
- *Business:* **not in the first years, and perhaps never.** The hurdle is 40 *shops*, each filed at least 3 times in one year and bought from again in another. With ten more such shops each year it takes four years; a small rental has fewer.

**As built.** `Record::passes` and `wrong_allowed` take the limit. A checked row counts only if `fits` says something of it, on the side that `fits` says. A refund must lie within the amounts too. Past 2,000 rows the share allowed at 2,000 is kept, which allows fewer than the exact sums.

**Until then only "always" and "only personal" file by themselves.** One tick for each regular shop does more than any learned rule. Part C builds `fits` and `Record` as a report; nothing is filed by it.

**Part E switches it on.** The build setting `LEARNED_MAY_START` is false until P3 is signed.
- *His setting (D22),* in Settings under "Filing by itself": "How sure must HARVEST be before it files a charge from history?" with "90% (as set up)", "95%", "99%", and "Never: only suggest". Below it stands what was measured: "Personal: right in 236 of 250 past cases, sure to be above 90%. Business: too few cases yet." The 150 rows and 40 merchants stay whatever he picks. The choice is an answer, `h:Certainty`, about nothing, with `h:atLeast` (90, 95, 99, or 100 for never); the last one counts and can be undone. It is read by the function that decides *passes*, so a side that no longer passes stops at once and its filings fall back to not filed. Before he saves he sees what changes, for each year (`preview`): "This takes back 212 filings in 2026." A lower limit starts nothing by itself: a side that stopped starts again only when he switches it on. "Always" is his own word and is not touched by this setting.
- *Start:* when a side passes for the first time, HARVEST writes a `FilesFromHistory`, from 1 January of the year he is sorting, with a click of its own. He reads: "HARVEST now files personal charges of shops it knows. It was right in 236 of 250 past cases. See them. Switch off."
- *Marked:* "Filed by HARVEST from your history: 7 times Personal, never otherwise." *One list* shows all of them for a year. "Not right" sends one back, and its merchant files nothing more from history.
- *Off:* he undoes the `FilesFromHistory`, or, when a side falls below the limit, HARVEST writes that undo and tells him. All of it is then not filed, but suggested. **Once off, it stays off until he switches it on himself**, which is possible only while the side passes. A charge he corrects counts as checked and wrong, one he leaves alone as nothing.

## 8. What is missing
`days::cover` gives each account its covered days, from papers in force.

| Paper | Covers |
|---|---|
| Statement | from its printed opening day to its closing day. Without an opening day: from the day after the closing day of the statement 20 to 40 days before, else 28 days back |
| Export | its first to its last row; between two of one account also the days between, if the last balance of one is the first balance before the rows of the next |
| Yearly report | nothing: it does not show whether statements are missing (`W0-model`) |

Up to 10 uncovered days beside an export, before its first row or after its last, count as covered in the calendar, with the note "The list ends on 20 December". These days are only assumed, as are the 28 days of a statement with no opening day and none before it: they never count as covered for matching. The question "Was the account used after that day?" is about those assumed days, which begin the day after the last row, so `Cover::list_ends(year)` gives a list in each year that one of them lies in: a list that ends on 31 December is asked about in the next year, never in its own (no day of that year is left); one that ends on 25 December in both years when the days run over. His answer "No, nothing more" covers all of them, so no year asks again. For more he can say "Nothing more happened in these days" (`NoStatement`). Such days are not expected, and not covered either: they never hold a charge for "does not show it".

**Expected days** begin with the first covered day. If the first statement begins with a balance that is not zero, the account is older: then with 1 January of the first year for which he has any paper. They end
- for an account whose newest paper is a statement: on the last closing day that can be out: the newest closing day plus whole months, at least 10 days ago. So nothing is missing before it can have been printed;
- for any other: 10 days ago. An account that he only named is expected from its first to its last payment.

A month is *covered*, *in part* or a *gap* by its expected days, *not expected* without any, and *later* while they can still come: it has none yet, lies after the last one and ended less than 10 days ago or not at all. An account that he only named is *not expected* after its last payment.

**Items**, one line each, never one per payment: a run of gap days ("*Card 4417*: August is missing. 2 payments went to it."); two neighbouring balanced statements whose balances do not chain (the later opens on the closing day of the earlier or the day after; one period twice, or a year beside its months, is no break); an account that papers name but nobody knows; "*Card 4417* was paid 12 times from an account you have not added". He adds the paper, or says "There is no paper for these days" or "This account is closed". A payment on a route that falls into such days brings the item back.

**A year is complete** in two steps, shown apart.
- *All papers are here* ("of the accounts HARVEST knows"): the year is over; no gap and no break in an account used for the business or both; no account without an answer; no document waiting for him. Gaps of other accounts are listed under "Not needed for the business". A refused paper does not say its year, so it counts against each open year until it is read or left out.
- *Everything is sorted:* also nothing `NotFiled`, `Held` or `Waiting`. An export for the accountant is possible before that and says what is open.

## 9. The numbers
`Ledger::year(y)`: for each place the number of pieces and their sum, and the check that all sums together equal the amounts of all charges of the year.

| Total | From |
|---|---|
| Income and costs by category | `Business`. They belong to the business, whichever account paid |
| Personal; Not counted again (`SetAside`) | shown, not in the workbook's totals |
| Not filed yet | `NotFiled` |
| Held; Waiting for a paper; Not final | each on its own, with its reason. Never added to another |
| Between accounts; Between you and the business | `Moved`; the second when the two accounts have the roles `business` and `self`. The other account is that of the pair, or the `h:to` of his filing, or of the route if it names one; without any, "Between accounts" |
| Counted on another paper | `Twin`: a number of rows, no amount in any total he sees |

- **A year starts empty** by construction: a place needs a charge, and a charge needs a paper of that year. Rules, suggestions and past workbooks hold no amounts.
- **The turn of the year.** A charge is in the year of its date in force (`W0-model`). A payment behind an app row counts in the year of the row that stands. Two sides of a transfer may lie in two years; no cost changes, and the year shows "On the way at the end of the year: 500.00".
- **Trace (G5).** `Ledger::why` gives the step of section 6 and what it rests on: his answer, the partner and its page, the route, the rule, or the history. Amounts still lead to the page through `Model::trace`.

## 10. What he is asked first
1. Whose accounts and cards are these: one screen, one click. Then the owner's question.
2. Questions that free many held charges, in this order: the source of an app's payments; then, for each app, bank account and carrier not yet known, one question about its likeliest pair ("Is this bank row that app payment?"), the one that frees most first, and the charges it covers are not listed one by one. The answer is `SameMoney` or `NotSame` of the two; after "not the same" the next pair is shown, and a pair ruled out is not shown again. Then routes. "Are payments on *Checking* under 'CARDCO PAYMENT' payments to *Card 4417* or *Card 8820*?" names the accounts that the open candidates lead to; he can untick or add one. Yes is one `Always`; "None of these" is a `NotSame` for each pair.
3. Merchants, by money: the sum of absolute amounts not filed or waiting, divided by the number of ways in which he has filed this merchant so far (at least 1). Those with a `Usual` suggestion are one list with one button.
4. Single held charges, and checks.

Every charge that the totals do not count is put before him in exactly one question; one the bank gives no name for is asked alone, with no "always". A pair across 31 December is asked in the year of the app's row, and the other year names it as waiting. An app's question has an example of one amount; where only unequal pairs are left, each payment is asked singly.

A group is one merchant in one year, with charges of an unanswered card apart. **Share sorted** = absolute amounts in `Business`, `Personal`, `SetAside` over those plus `NotFiled`, `Held` and `Waiting`. At 90% he is told that he can stop.

**G12.** `harvest-cli effort --year Y --answers FILE` starts with no filing in Y, takes the list in this order, answers from the file, and counts until 90%. One group filed one way is one decision, filed in k ways k; an accepted list is one click and one decision for each merchant in it. It prints decisions, clicks, share after 10, 25 and 50, held charges and the answers that clear them, rows of the file without a charge, and nothing else. *The file:* UTF-8, one row a line, tabs between: day (`2025-03-04`), cents with sign, account label, first description, `business`, `personal`, `moved` or `not-again`, category or empty. `household` writes it in the repo; on the Mac it lies outside the repo, and the maintainer sets the target after the first run.

## 11. Interfaces
```rust
// file/merchant.rs
pub struct Key(String);                                                      // no text in Debug
pub fn key(text: &str) -> Option<Key>;      pub fn is_check(k: &Key) -> bool;
pub fn common(keys: &[Key]) -> Vec<Vec<String>>;   // of one account
impl Key { pub fn as_str(&self) -> &str; }
pub fn alike(a: &Key, b: &Key, common: &[Vec<String>]) -> bool;              // "Same shop?"; common: leading words of 10 or more keys

// file/links.rs
pub struct Charge { pub id: TransactionId, pub account: AccountId, pub day: Option<Date>, pub printed: Money, pub fee: Option<Money>, pub kind: Kind,
    pub speaks: Option<Relation>, pub through: Option<String>, pub merchant: Option<u32>, pub digits: Vec<String>, pub filed: Option<Filing>,
    pub held: bool, pub reference: Option<String> }   // held: by the model; reference: joins a payment and its fee row; digits: words of its texts that may be an ending
pub enum Relation { Load, Card, Behind }
pub struct Said { pub endings: Vec<(String, AccountId)>, pub paid_from: Vec<PaidFrom>, pub routes: HashMap<u32, Vec<(Date, Vec<AccountId>)>>, pub same: Vec<[TransactionId; 2]>, pub not_same: Vec<[TransactionId; 2]> }  // live only; endings: of accounts and of cards on charges (`Model::endings`, kept by the caller); routes: by first day, an entry without accounts ends the one before
pub struct PaidFrom { pub number: u32, pub about: Result<AccountId, TransactionId>, pub through: Option<String>, pub to: Vec<AccountId>, pub not_from: Vec<AccountId> }
pub enum Link { Pair { with: TransactionId, relation: Relation, speaker: bool }, Open(Arc<[TransactionId]>), NoSource, Alone(Alone) }   // Open: the other side of the cluster, one list shared
pub enum Alone { Moved, NotShown(Vec<AccountId>), Waiting(Vec<AccountId>), NoPaper(Vec<AccountId>) }
pub fn settle(charges: &[Charge], said: &Said, cover: &Cover) -> HashMap<TransactionId, Link>;   // absent: an ordinary charge

// file/days.rs
pub struct PaperDays { pub account: AccountId, pub export: bool, pub opening: Option<Date>, pub first: Date, pub last: Date, pub balances: Option<[Money; 2]> }
pub struct NoPaper { pub account: AccountId, pub from: Date, pub to: Option<Date> }
pub fn cover(papers: &[PaperDays], said: &[NoPaper], named: &[(AccountId, [Date; 2])], today: Date) -> Cover;          // covered, expected and excused day runs for each account
pub enum Month { Covered, Part, Gap, NotExpected, Later }     pub enum Missing { Days(AccountId, Date, Date), Break(AccountId, Date, Date) }
impl Cover { pub fn month(&self, a: &AccountId, year: i32, month: u8) -> Month; pub fn missing(&self, year: i32) -> Vec<Missing>; pub fn around(&self, a: &AccountId, d: Date) -> bool;
    pub fn no_paper(&self, a: &AccountId, d: Date) -> bool; pub fn list_ends(&self, year: i32) -> Vec<(AccountId, Date)>; }

// file/history.rs
pub enum Side { Business(CategoryId), Personal }      pub struct Past { pub year: i32, pub text: String, pub side: Side }
pub fn fits(c: &Seen, of_merchant: &[Filed]) -> Option<Side>;                // Seen, Filed: day, amount, card; Filed also his filing and `offered`
pub struct Record { pub rows: u32, pub wrong: u32, pub shops: u32, pub shops_wrong: u32 }     impl Record { pub fn passes(&self) -> bool; }
pub fn wrong_allowed(rows: u32) -> Option<u32>;                              // whole numbers, from a table that a test makes again

// file/ledger.rs
pub enum Place { Business(CategoryId), Personal, SetAside, Moved, Twin, OtherBooks, NotFinal, Waiting(AccountId), Held(Why), NotFiled }     // Ord; so query::Held derives it too
pub enum Why { Model(Held), WhichPayment, WhichSource, FiledTwice, FiledButMoved, PayOrMoved, NotMine, NotShown(AccountId) }                    // the first of several accounts
pub enum Step { Paper, Pair(TransactionId), Route(AnswerId), Filed(AnswerId), Account(AnswerId), Always(AnswerId), Learned(AnswerId, u32), Nothing }
pub struct Year { pub places: BTreeMap<Place, (u32, Money)>, pub you_and_business: Money, pub on_the_way: Money, pub share: Option<u8> }
pub struct Changed { pub year: i32, pub place: Place, pub before: (u32, Money), pub after: (u32, Money) }
pub struct Complete { pub papers: bool, pub sorted: bool, pub open: Vec<Open> }     pub enum Open { NotOver, Missing(Missing), Whose(AccountId), Document(DocumentId), Place(Place) }
impl Books {                                                                 // holds the Model and the Ledger
    pub fn open(m: Model, today: Date) -> Result<Books, QueryError>;
    pub fn preview(&self, b: &Built) -> Result<Vec<Changed>, WriteError>;    // Model::try_read: applies, reads the touched charges, rolls back
    pub fn commit(&mut self, b: Built) -> Result<(i64, Vec<Changed>), WriteError>;   // the only way in
    pub fn learned_due(&self, year: i32, cx: &mut Context) -> Result<Option<Built>, BuildError>;     // Part E: a start or a stop. The worker asks after each commit and commits it with its own click
}
impl Ledger {
    pub fn year(&self, y: i32) -> Result<Year, QueryError>;                  pub fn behind(&self, y: i32, p: &Place) -> Vec<(TransactionId, Money)>;
    pub fn why(&self, t: &TransactionId) -> Vec<(Place, Money, Step)>;       pub fn would(&self, a: &Always) -> BTreeMap<i32, (u32, Money)>;
    pub fn record(&self, business: bool) -> Record;                          pub fn learned(&self, y: i32) -> Vec<(TransactionId, Money)>;
    pub fn complete(&self, y: i32) -> Complete;                              pub fn todo(&self, y: i32) -> Todo;   // in the order of section 10
}

// model/said.rs; ids.rs gains PartyId, `id:e/`. Owner, Always, PaidFrom carry the properties of section 3
// Model::answers() -> Answers: the caller asks after each commit, so it is one full read (limit 20 ms for 3,000 answers on this Mac; 43 ms measured on the hosted Windows runner, 2026-12-23; he will have hundreds, not thousands) that
// reads no line of any paper. Rules, joins and pairs name charges by id; what a charge shows is in the rows of its year, and for
// one that is in no row, Model::on_charge(id) -> Option<OnCharge> { id, texts, card, printed }. Model::endings() is kept until
// the papers change.
pub enum Decision { /* as before */ Owner(AccountId, Owner), OwnTaxReturn(bool), PaidFrom(PaidFrom), Always(TransactionId, Always), Join(TransactionId, TransactionId), NotJoined(TransactionId, TransactionId), SameMoney(TransactionId, TransactionId),
    NotSame(TransactionId, TransactionId), NoStatement(NoPaper), Certainty(u8), Check(TransactionId, Filing, String), Offered(TransactionId, Filing, Offer), Moved(TransactionId, AccountId), SplitTo(TransactionId, Vec<(Use, Money, Option<AccountId>)>) }
pub fn party_change(..) -> Result<(PartyId, Built), BuildError>;   pub fn account_change(..) -> Result<(AccountId, Built), BuildError>;   // a name; an account without papers
pub fn categories_change(m: &Model, list: &[(String, CategoryKind)], cx: &mut Context) -> Result<Built, BuildError>;
// BuildError gains PayeeNeeded, NotEqual (SameMoney with other amounts), SameAccount, DatesReversed, RuleThere, RuleStays, NotPositive, NotAChoice, NotOffered
// Row gains texts (of all lines), card, through, fee, reference, layout, printed amount, printed days, offered: Option<Offer>, and sent_back: today a "review" leaves `filing` empty, like no answer
```
**How the ledger keeps up.** `Books` holds one plain row for each charge. After a commit it reads again only the charges whose group was touched (`place::anchor` of each changed subject), then works out everything else *in full*, so nothing can be stale. `Record` is kept as sums for each merchant and year, not tried charge against charge. When the date changes, the last step runs again. At start the rows are read by one pass over each predicate. `Model::year_totals` stays for the tests of `W0-model`; no screen and no export uses it.

**Commands** (Part D), as in `W1-intake` section 10: `year`, `todo`, `transactions`, `coverage` with `{ year }`; `rules()`; `would({ always })`; and with `{ click, changed }` or `{ code }` as answer: `file`, `split`, `own`, `own_return`, `paid_from`, `always`, `join`, `same_money`, `not_same`, `no_statement`, `rename`, and the existing `undo` and `remove_document`. Each of these takes `seen`: without it, a change of another year he has begun gives `{ code: "also_changes", changes }` and stores nothing. "Later" is kept by the screen, not in the records; "Part was paid from the app's balance" is `same_money` with a smaller row. No text gives tax advice.

| Code | He reads; his answers |
|---|---|
| `whose_account`; `whose_card` | What is this account used for? / Another card, ending {ending}, is also used on this account. What is that card used for? *The four of section 3* |
| `own_return`; `pay_or_moved` | the owner's question. *In my own name; it has its own company* / Did the business pay you this as wages or rent, or was the money only moved from one account to another? *It paid me: wages or rent; only moved between accounts* |
| `which_source` | {app} took this money from an account or card ending {ending}. Which of yours is that? *The accounts; none of these* |
| `route`; `which_payment` | On {account}, payments named “{text}”: do they pay {other}? *Yes, always; no* / {other} shows a payment of {amount}. Which of these is it? *The rows; none of them* |
| `filed_twice`; `filed_but_moved`; `not_mine` | {app} and {other} both show this payment, and you filed it differently on each. Which is right? *Keep the first filing; the second* / You filed this {amount} under {place}. But it was not spent: it was put into {app}. What {app} paid for is on {app}'s own list and is counted there, so counting this too would count it twice. *Right, do not count it here; no, a separate payment* / You filed this charge, and later said this account belongs to another company or person. Which is right? *Take my filing back; keep my filing* |
| `not_shown` | {app} says this was paid from {account}, but the statement of {account} for those days does not show it. *It is this row; part was paid from the app's balance; it was paid another way; later* |
| `waiting_paper`; `no_paper` | This went to {account}. HARVEST has no statement of {account} for that day yet. *Add the statement; there is none* / This went to an account HARVEST will get no statement for. What was it? *Money moved between my accounts; part cost, part moved; later* |
| `rules_differ`; `same_shop`; `payee`; `split_zero` | Two of your rules fit this shop. Which one should be used? / Are these the same shop? *Yes, treat them as one; no* / Who was this check written to? / {charge} is too small to split like this. |
| `list_ends`; `no_more_papers`; `closed` | This list ends on {day}. Was the account used after that day? *No, nothing more; yes: add a newer list* / There is no statement for these days. / This account is closed. |
| `app_name` | Is this how payments from {app} are called at {account}? *Yes, the same payment; no; none of these* (`same_money` or `not_same` of the two rows shown, or `not_same` of every pair) |
| `file_question` | A question about this file is open under Documents. HARVEST counts the charge once you have answered it. |
| `waiting_answer` | This waits for a question of {year}. HARVEST asks it there. |
| `updating` | HARVEST is being updated. Nothing was changed. It opens again by itself in a moment. (a click or a look while the records are closed) |
| `no_name` | The bank gives no name for this payment. What was it? *The filing choices of one charge; no "always"* |
| `other_party_perhaps` | This was perhaps paid to {other}. HARVEST is not sure. (a note on a charge, where only an equal amount says so) |
| `also_changes`; `also_changed` | This also changes {year}: {place} was {before}, will be {after}. *Go on; stop* / This also changed {year}: {place} was {before}, became {after}. *Undo* |

**As built (Part C, the ledger).**
- `would(on, always)` also takes the charge: an `Always` alone names no shop.
- `Ledger::notes` carries what section 11 has no name for: rules that differ (`rules_differ`; the place is `NotFiled`), a limit passed, a card that is only personal, the rule on a twin's text, another party. `Ledger::stale` lists once the answers about a charge that is now part of another.
- An account with an open "same account?" question is told to the books (`Books::set_asked`); the worker of Part D does that after each scan.
- Step 8 asks, in this order: his rule, `history::fits` (switched on or not), then `history::suggested` (`Usual` or `Once`) on his own filings, and then a stored `AskAgain` with a category (W2-workbooks section 7); an `AskAgain` without one, or undone, leaves the charge `Personal`. The list of work (`Ledger::suggestion`) adds the labels of past workbooks, leaving out charges he filed himself; step 8 never does, so no place depends on whether a workbook can be read today.
- Step 10 files only for a side he has switched on and whose record passes at his limit; a shop with a route or of another company is left to him.
- Another's account: his rows are settled among themselves first, so another's row takes no partner from them and makes none unclear. A row of his that speaks and found none is settled again against the others' rows only; met there, alone or as one of several, or naming only such an account (an ending in its words or its `through`, the route of its shop, his answer on the source), it is `NotFiled` with that note until he files it or a rule of his does.
- Step 10 files nothing while `LEARNED_MAY_START` is false.
- A checked row of the record is also one he split, set aside, called moved or sent back: it counts as wrong.
- `preview` names, for each year: each place, "between you and the business", "on the way", what completeness says, and the charges whose notes change.
- A split whose parts that did not move add up to the transfer fee is not `FiledButMoved`.
- `Year.you_and_business` is a part of `Moved`: what went from the business to him, net.
- `Books::afresh` and `Ledger::same` are hidden hooks for tests.
- A "Suggested" group has one suggestion for all its charges. Held charges that no question frees are listed one by one.
- `learned_due` starts a side only if it never was started, undone or not.
- `harvest-cli effort` takes `--papers`: it files them into records of its own, sets every account to both uses and removes the records. So it starts with no filing in any year and answers no route or source.
- Start-up reads each charge with the same lookups a change uses, not one pass for each predicate: that would be a second reader of a row. `tests/model_speed.rs` times it.
- Where only a part of a payment came from the bank and he had filed that row, the app row stays not filed: the bank row cannot stand for the whole.

**As built (Part D).**
- The worker holds `Books`, which reads as a `Model`; only `Books::commit` writes. The day is the one on his computer's clock (`clock.rs`); a development build not on Windows counts in UTC.
- Each changing command takes `on: { year, seen }`. `seen` is the token that came with `also_changes`, so a yes to other figures is none. Figures are places, "between you and the business" and "on the way"; a year that only becomes complete is not one.
- `undo`, `remove_document`, `count_again` and `that_payment` take the year and `seen` too. Without a year every year he has begun counts: one that would move is asked about first, and the rest is stored at once, told with Undo. Documents sends no year yet, so it can only tell him (`also_changes`); W3 adds the yes.
- `also_changed` comes with `todo`, for the papers filed since the app was opened. It is not kept over a restart, and a "Yes" to "same account?" is not told. What he loses when the app closes first: the notice that a paper changed a year it is not of, and its Undo or "Take the paper out" button. The figures are right and are not marked; he can still take the paper out under Documents.
- A `category` command is added, since `file` needs one; `rename` takes an account or a category and is no answer, so it has no click.
- "Another company" is stored by its name in a change of its own, before the rest is shown or stored; it changes no figure.
- Codes added to the table: `held` (amounts that do not agree) and one for each reason a command does nothing.
- "This is that payment" pairs the row's lines with the charge he picks, which keeps its amount. It stands in the details of the file. For two payments that two statements show on different days nothing is done (`two_payments`).
- `learned_due` is not asked yet (Part E).

**Speed**, 12,000 charges in 8 accounts over 4 years, 95th percentile on the Windows runner. Not timed yet; a Python draft of an earlier `settle` took 11 ms on the Mac. If a budget is missed: stop and report. A group is never cut into several clicks.

| What | Budget |
|---|---|
| `settle` and `cover` (Part A, before Part C is built on it); everything of the ledger in full | 15 ms (25 on a hosted machine: the same code took 8.0 to 15.01 ms there); 40 ms |
| One answer, undo or "always", with preview, checks and ledger | 150 ms |
| One look at the list of work, 12,000 payments with nothing answered (`todo_of_within_budget`, release, started by hand) | 300 ms at the 95th percentile on the hosted Windows machine, as `W3-screens` allows (the same code took 62 to 144 ms there) |
| A group of 300; a 60-line statement | 1.5 s; 300 ms |
| Reading all rows at start | 1.5 s, inside the 5 s of S1 |
- Every filing command goes through intake (`intake/filing_calls.rs`): one job, after a change the same follow-up as an answer to intake, and a panic is one refused step (`fault`).
- Names are at most 80 characters, a payee 120, a reason 500.
- `take_back` undoes answers by their own ids; `answers` lists what holds; `years` the years with anything in them. An item shows how a held charge was filed, and `not_shown` carries the rows of the same amount (`others`) and the smaller ones within 15 days (`parts`, at most 12).
- "This is that payment" offers rows at most 15 days apart, the nearest amount first, eight at most; the one he picks keeps its amount, named on the button and in the note.
- `todo.app_names` holds the ledger's question of who carries an app's payments at a bank, one for each app, bank account and carrier. The charges it stands for are in no other list. *Yes* is `same_money` of the two rows shown, not `that_payment`, which joins two papers' rows of one account.

## 12. Tests
`household`: seeded; a checking account, two cards paid under one text, one with a second cardholder, an app with and without `through`, a debit card whose number is not its account's, an account with exports only, a `pay-list`, a loan. Bank rows come up to 8 days late. It writes real papers, the truth (which rows are one payment, which are costs, what is missing) and the answers file. All model tests end with the shared check of `W0-model`.

| Id | Part | Test | Expect |
|---|---|---|---|
| F1 | A | `keys_by_hand` | the table of section 4; `BIGSHOP MKTPL*QWERTYU` keeps `* QWERTYU`; `CO OP` stays; `7-11 DOVER NH` is `7 11 DOVER`; `JOE'S DINER 603-555-0100 NH` is `JOES DINER`; `CHECK 1088` and `CHECK 12` are checks. `alike`: two shops of one town: no; `PURCHASE AUTHORIZED ON` before 10 shops: no; `RIVER HARDWARE DOVER` and `RIVER HARDWARE SALEM`: yes |
| F2 | A | `links_by_hand` | each row of both tables of section 5. Evidence at 5 days, none at 6, no candidate at 16. One cent off: none. Two loads of 50.00 and two bank rows in one week, with a route: two pairs in order of day. Two bank rows, one load: 3 held. A fee of 1.75 in a transfer of 100.00: partner 98.25, and 1.75 not filed |
| F3 | A | `sources_and_routes` | a debit card ending on no statement: all its rows held, one question; after the answer the bank row is `Twin`. "None of these": the rows count; a new account with an equal amount: asked again; one without: not. Digits that fit two accounts: asked. Two cards, one text, 6 payments each: after one answer all 12 pairs settle; an equal amount to both in one week: 4 held, one question. A plumber paid the same amount in that week: an ordinary charge |
| F4 | A | `any_order_gives_the_same`, property | 500 households, rows shuffled: equal results; the pairing in order of day is full whenever any is (all permutations, up to 5 a side) |
| F5 | A | `cover_by_hand` | opening printed or not; exports that chain and do not; a list from 3 January to 20 December, looked at on 8 January: covered, a note at the end (nine days; on a later day the run is longer than 10 and a gap); one that ends on 28 November: a gap, gone after "nothing more"; first balance not zero: gaps before; closed. Last statement closed 13 November: on 10 December nothing is missing, on 24 December it is. December covered by the statement that closes in January |
| F6 | A, C | `ledger_speed`, `#[ignore]`, release | the budgets of section 11, Part A's first; started by hand on the Windows runner before each merge; figures go into `docs/measurements/store-and-shapes.md` |
| F7 | B | `answers_and_shapes` | T1 to T4 of `W0-model` with the new terms; each new `BuildError` once; graphs as in section 3, also after the charge a rule points to changes its year; an accepted suggestion wins over an older "send back" |
| F8 | B | `undo_restores_exactly`, property | T14 of `W0-model` with the new answers in the chains |
| F9 | C | `nothing_twice_nothing_lost` (G1c), property | 200 households, 5 orders of papers. (a) All answers from the truth: costs and income equal the truth. (b) **Careless:** he answers nothing; sources and routes; or also one "same money" for each app, bank account and carrier; then and files every row that is not held, moved or twin as business: no true payment counts twice, and no row whose other side is on a paper as a transfer counts. (c) Each paper left out in turn, with routes: no true cost is in `Moved`, `Twin` or `Waiting`. (d) Each piece in one place; `behind` sums to each figure; all places sum to all charges (a) and (c) run in that third state too. What is held stays under a ceiling in each state, and a walk of the list of work from the top comes to an end |
| F10 | C | `a_paper_that_comes_later` | bank row filed as Supplies, then the app's paper: Supplies 50.00 once. Both filed alike: once; differently: `FiledTwice`, 50.00 held once. With a transfer: `FiledButMoved`; "it only moved": 0.00; `NotSame`: 50.00. App paper taken out: 50.00 again; undone: as before. An "always" on the bank text does not file the app row; the row names the rule. A bank row 8 days late: both held; 20 days: the app row is `NotShown`; "paid another way": it counts. A filed pending payment and its bank row: once |
| F11 | C | `always_by_hand` | 14 charges now, a 15th with the next statement; none before `since`; undo: 15 not filed. The paper of the charge it points to taken out: the other 14 stay. A statement that prints the shop otherwise, for 3 months the list covered: the same 14; two equal charges of two shops paired crosswise: the shops stay two. Above `upTo`: asked. A refund goes with it; a deposit does not. Two rules after a join: neither. A second card: only as in section 7 |
| F12 | C | `other_years_are_named`, property | an "always" made while sorting 2023 names 2025 in `would`. For 300 random answers, undos and papers `preview` equals what `commit` returns and the difference of `year` for all years. Without `seen`, a change of another year he has begun stores nothing; of one he has not begun it is stored and stands in `changed`; undo of a click that changed 2024 names 2024 and restores it |
| F13 | C | `owners` | the four choices; no answer: matched, never filed by rule. "Both" changed to "only personal" while sorting 2026: nothing of 2025 moves. Only personal: a shop never filed is `Personal`; one with a business filing elsewhere is `NotFiled`, both named. `other` with a filed charge: held. Own tax return: `PayOrMoved`; as rent: a cost once; "no" or undo: `Moved` |
| F14 | C | `loans_and_splits` | a named loan, 12 payments, no paper: 12 in the list and in the share. Split with a moved part: interest in `Business`, the rest `Moved`; the next one opens with accounts and empty amounts. With a paper expected: `Waiting`; "there is no paper": `NotFiled`. 12 charges at 50%: 24 parts, one undo; 0.01 at 50%: refused, named. A check without a payee: `PayeeNeeded` |
| F15 | C | `a_new_year_is_empty` | rules and history, no paper of 2026: every figure of 2026 is absent. A transfer of 30 December and 2 January: no cost, 500.00 on the way. A `Behind` pair across the year: one cost, in the year of the app row |
| F16 | C | `suggestions_and_record` | the suggestion table. `wrong_allowed`: 149: none; 150: 8; 200: 12; 300: 21; 400: 29; 600: 47; to 2,000 against whole-number sums. 39 shops: does not pass. 150 rows of which 100 were accepted from the list: 50 rows. No row uses its own year. One case for each condition of `fits`. Nothing is filed by it |
| F17 | C | `complete` | each reason of section 8 alone keeps the year open; a gap in an only-personal account does not |
| F18 | C | `the_ledger_never_lags`, property | after each of 300 random commits the ledger equals one opened afresh |
| F19 | C | `effort_by_hand` | reads the file `household` wrote: exact decisions, clicks, shares and held charges; the output holds no planted word |
| F20 | D | contract files, wording | each command, code and answer of the table once; no key or full account number in an answer |
| F21 | E | `learned_starts_and_stops` | setting false: never. A side that passes: on, with its own click; undo of the answer that let it pass leaves it on. The other side: nothing filed. Below the limit: off; above again: still off; switched on by him: the same list |

**Private checks**, on the maintainer's Mac, `#[ignore]`, counts only, in chat only, targets written before the run:
- P1 merchants: groups with two merchants, target 0; merchants in more than one group; "Same shop?" offered for two shops: counted, and rare. It is a question beside his own click and joins nothing, so it has no target of 0.
- P2 links: papers in 3 orders give equal figures; each automatic pair is read once by the maintainer, and none is wrong. For each year all places together equal the prototype's sum of rows, and `Business` is never above the prototype's.
- P3 G4: `Record` for each side with labels from decisions he made before HARVEST suggested anything: both bounds, by dollars too, business-or-personal alone, against "file nothing".
- P4 G12: the effort figures, and held charges per year with the answers that clear them.

```
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p harvest-core -p harvest-synth -p harvest-cli
cargo test --locked --release -p harvest-core --test ledger_speed -- --ignored --nocapture
HARVEST_PRIVATE_FILING=<folder outside the repo> cargo test --locked -p harvest-core --test private_filing -- --ignored
cargo llvm-cov --locked -p harvest-core -p harvest-synth -p harvest-cli --fail-under-lines 95
python3 tools/privacy_guard.py --all --require-denylist
```

**Done when**
- **A:** F1 to F6 pass on both systems. P1 meets its targets, or section 4 is revised before Part C starts: stop and report.
- **B:** F7 and F8 pass, and every test of `W0-model` and `W1-exports` with no expected value changed.
- **C:** F6 and F9 to F19 pass. P2 passes; P3 and P4 are reported. No release to the owner carries exports without this part. **D:** F20 passes. **E:** P3 is signed, F21 passes. Each new file has 95% line coverage, those in `harvest-synth` and `harvest-cli` too.

## 13. Out of scope, facts and risks
**Out of scope:** reading past workbooks, order histories and receipts; mileage; tax forms; books of a second company; the lender's paper; closing a year and the export (W3); suggestions from merchant codes; parting a merchant by its numbers (only if P1 shows a need); retiring a category; screens (W3).

**Verified 2026-12-23** with drafts in Python on invented data: the keys of section 4 and F1; the limits of section 7; that the pairing in order of day is full whenever one exists (20,000 random cases); the trial of section 5. **Not verified:** nothing was compiled; the shapes have not been run; the drafts had no fees, partial cover, "None of these" or filings before the papers; the 3 charges and the amount range of `fits`, and the 15 days, are chosen, not measured.

**Risks**
- *A transfer whose bank row is more than 15 days late or differs in amount,* and has no route: he is asked what it was and could file it as a cost. F9 (b) does not cover this.
- *A real purchase of the same amount,* within 5 days, on the account that a paper names, while the true row is missing: it becomes the twin. `why` shows the pair, and P2 reads them all.
- *Many questions before the first answers.* All rows of an app wait for its source. Section 10 puts these first; P4 counts them.
- *At the limit one learned filing in ten may be wrong,* and a cost filed as personal is lost without a sign. The mark, the list with both bounds, and the amount range are the guard.
- *Wide bank texts,* such as `MOBILE DEPOSIT` or two loans under `LOAN PAYMENT`, are one merchant. "Always" there is his choice; the amount limit and the two-ways rule catch some. A card paid through an app that a bank pays leaves the app row not filed: he files it as moved.
- *A wrong "only personal"* hides costs of a shop he has never filed as business. The year shows personal money by account.
