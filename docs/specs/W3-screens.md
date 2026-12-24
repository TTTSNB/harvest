# W3-screens, part 1: where the owner files his payments

Plan: `docs/plan/PLAN.md` D5, D10, D11, D21 to D23, section 4, gates G5, G9, G12, section 11. Builds on `W2-filing` (sections 6 to 11, Part D), `W1-intake`, `W1-updater` and `W0-shell`. Written 2026-12-24 against branch `w2/asked-once` at 6f3bd62, by reading: nothing was run. No task starts before that branch is on `main`. This file is public. Every name and amount in it is invented.

**In part 1:** Needs review, Transactions, Transaction detail, the figures of Overview, the questions about accounts, his rules, "What you told HARVEST", and the certainty setting (D22). Section 13 says what the other screens will need.

**Words.** He reads "payment", "shop", "statement", "file" and "sorted". He does not read "ledger", "reconcile", "twin", "route", "held", "merchant" or "transaction", except in the names of the approved screens. No text blames him, promises a number HARVEST does not know, or gives tax advice.

## 1. Settled here, with the reason

| Choice | Why |
|---|---|
| Needs review stays the approved table with the pane beside it. Its rows are *questions*, in the core's order, not shops only | The core asks about accounts and about payments that belong together before it asks about shops. Those few answers free many payments |
| One click is one command, one undo, and one line under "Your last answers" | `W2-filing` section 6 |
| Nothing is chosen for him, except the ticks of a `usual` suggestion | Section 11 of the plan |
| The page never works out where a payment stands | It would sooner or later say something else than the core |
| What he typed and where he was is kept in a sealed file of its own, not in the records | It is no answer. The web view keeps nothing (`incognito`), and plain text on the disk is not allowed |
| The app opens on Overview, with one button back to where he stopped | The approved start, and the smoke test waits for it |
| New words go into a file beside each screen, as `updateMessages.ts` does. The words for codes stay in `messages.ts` | Builders can work side by side |

## 2. Where the design and the core part ways
The look stays; the core's truth wins.

| Design | Core | Built |
|---|---|---|
| The queue is a list of shops, sorted by amount | an order of questions; shops come after accounts and payments that belong together | sections in the core's order, shops by money inside theirs. Sorting by a column removes the sections; "HARVEST's order" brings them back |
| "Expense amount filed 32%" | `share` counts all money that has to be sorted, income too | "Money sorted: 32%" |
| "Accept 20 suggested categories", one click | `file` takes one use for a click, so ten categories would be ten clicks and ten undos | addition A1 |
| Decide later is a state | the records do not know it | kept by the page (section 9) |
| Split in dollars for a group | dollars for one payment only | percent for several; percent or dollars for one |
| Split at 0% or 100% | 0.01 to 99.99 | outside that: "To file all of it one way, close this and choose there." |
| "Personal" and "Transfer between own accounts" are entries in the list of categories | they are uses, not categories | list order: his categories, "Add a category", then a line, then "Moved between my accounts" and "Not counted again". "Personal" is a button |
| Ten categories are there | HARVEST ships none | "Add a category" in the list (section 4.3) |
| "Always" is a tick beside the ticked payments | a rule covers every payment of the shop from 1 January, ticked or not | with "Always" on, all are ticked and the ticks are locked, with the reason |
| "Removing a rule changes nothing already filed" | what a rule filed is not filed once it goes | that sentence goes. He sees first what changes |
| "May duplicate mileage", receipts, order history | not built | absent, with no empty place for them |
| "Looks personal" | the core never says so | absent |
| Type: Expenses, Income, Transfers | places | "Money out", "Money in", "Moved or counted elsewhere", "All". It starts at "All", so that a search never hides a payment |
| The grid of statements has "Error" | the core knows no account or month of a file that does not add up | no "Error" in the grid. The file stands under "Needs your attention" |
| "Not yet filed $24,818.47" | a place has one sum in which money in and out cancel | addition A2: out and in apart |
| Undo only for the latest change in the history | every answer can be undone on its own | Undo on each |
| "Open original file" | the file is sealed; opening it elsewhere leaves a readable copy on the disk | left out (section 14). All pages can be turned in the app |
| Tax-form line on the detail page | comes with the export | absent |
| "Search all records" at the top | one year is read at a time | "Search this year's payments". Enter opens Transactions with the words |
| Status "Filed by: Rule" | seven reasons (`step`) | the table in section 6 |

## 3. His first hour

### 3.1 The year
The list in the top bar holds `years()`, newest first, and this year if it is missing. At first the newest year that is over and has anything in it is chosen; else the newest with anything; else this year. His choice is kept. Changing the year keeps the screen. All screens of part 1 show that year.

### 3.2 What he sees, in order
1. **Overview.** Step 2 says "28 questions" and has the button **Start sorting**, later **Go on where you stopped**. While files are still being read, the line of section 5.4 stands above it.
2. **Needs review.** The first row is open in the pane. Before his first answer of any year a line stands above the table: "Start with the first line and go down. A first year usually takes about 30 answers, and the biggest come first. You can stop at any time: every answer is saved at once and can be undone."
3. The queue has these sections, each a heading row; an empty one is not shown:

| Section | Rows | From `todo` |
|---|---|---|
| 1. Your accounts | one row for all accounts and cards; then the question about the company | `first`: `whose_account`, `whose_card`; `own_return` |
| 2. Payments that belong together | one row for each question | `first`: `which_source`; `app_names`; `first`: `route` |
| 3. Shops you have filed before | one row for each shop, ticked; one button above | `suggested` |
| 4. Other shops, the most money first | one row for each shop | `groups` |
| 5. Single payments | one row for each question | `then` |

"About 30" is what invented households need (27 answers after the accounts, `W2-filing` section 5). It is never counted down. If P4 measures something else on real records, this one text changes.

### 3.3 How far he is
At the top right, as approved: **"Money sorted: 72%"** with the bar, and a mark on it at 90 with the word "enough". Below: "14 questions left". The number counts rows of "All", with the accounts and all of section 3 as one each, and without "Decide later". The share is `year.share`, never worked out by the page.

The share can fall, when a file is read or an answer is undone. Then the line reads for that session: "New files came in, so there is more to sort than before."

### 3.4 When he may stop
From `share` 90 on, a line stands above the table, `role="status"`, said once:

> **90% of this year's money is sorted. You can stop here.** What is left stays in this list, and your accountant will see it as not sorted.

If `year.papers` is false it goes on: "Some statements are still missing. Overview lists them." With a queue that is empty: "Everything of {year} is sorted." The line goes away without a word if the share falls below 90.

### 3.5 Leaving and coming back
Going to another screen changes nothing on this one: section, filter, search, chosen row, ticks, scroll and typed text are there when he returns. After closing the app, Overview has **Go on where you stopped**, which opens the same year and row. If that question is gone, the next one in order opens. No text says how long he was away.

## 4. Each question

### 4.1 What all panes share
Top to bottom: heading (the shop, or what it is about), amount and days; the question; what is needed to judge it (the rows); the choices; the buttons; for payments with a file, "See it on the statement" (opens the detail page). One main button, always at the same place. **Decide later** is always the last button, except for the accounts.

*After a click*, always in this order:
1. The buttons are off while the command runs. After one second "Saving" stands beside them.
2. Refused: section 5.2. Another year is touched: section 5.1.
3. Stored: `todo` and `year` are read again. The next row in order opens, and focus goes to its heading, never to Undo.
4. A note at the bottom says what was done, with **Undo** and **Dismiss**. It stays until the next answer.

*What the note says of the effect* is counted from the answer, never from `frees`: the count of held payments before, less the count after, summed over `changed` for this year. Above zero: "12 payments are settled by this." Zero, for a question of section 2: "Saved. No payment could be settled by it yet. HARVEST looks again with each new statement."

*Undo* is `undo(click, year, seen)`. The row returns at its place, and the note reads "Undone." What it changes of other years is asked first, as with any answer.

*One payment, one row.* A row whose charge stands among the `others` of an earlier row with the same code is not shown (addition A3 does this in the core).

### 4.2 The table of questions
"Sends" names the call in `ipc.ts`; `c` is the first of `charges`. Words in quotation marks replace those in `messages.ts`; "as is" keeps them.

| Code | He reads | Buttons | Sends | Undone by |
|---|---|---|---|---|
| `whose_account`, `whose_card` | Section 4.4 | **Save** | `own` with all rows he has answered, one click | Undo; later in Settings |
| `own_return` | as is. Below: "If you are not sure, choose Decide later. Until you answer, HARVEST lists money between you and the business apart and counts it nowhere." | In my own name / It has its own company / Decide later | `ownReturn(false)` / `ownReturn(true)` | Undo; Settings |
| `which_source` | as is, with up to 5 of its payments below. "This goes for {n} payments of {app}." | his accounts except {app}, to choose one / None of these / Decide later | `paidFrom({ charge: c, only_this: false, to: [it], not_from: [] })`; none: `to: []`, `not_from:` all shown | Undo; Settings |
| `app_name` | "{account} lists some payments under the name “{carrier}”. Are these payments you made with {app}? Here is one that fits:" and the two rows side by side, each under its account's name. Below: "If you say yes, HARVEST also matches {upTo(frees)} like it." | **Yes, the same payment** / No, two different payments / Decide later. With more than one pair: "See all {n} pairs"; only when they are open, **None of these** | `sameMoney` of the pair; `notSame([pair])`; `notSame(pairs)` | Undo; Settings |
| `route` | "On {account}, some payments are named “{text}”. Do they pay {other}?" Several accounts: "Which of these do they pay?" with a tick for each of `accounts`, all ticked, and "Another account" | **Yes, always** / No / Decide later | `always(c, { used: 'transfer', to })`; `notSame(pairs)` (A3) | Undo; Settings, as a rule |
| `suggested` | Section 4.5 | | | |
| `groups` | Section 4.3 | | | |
| `which_payment` | as is, with the rows of `others`. Below: "If you are not sure, a newer statement may settle it by itself." | one button-row for each: "This one" / **None of them** / Decide later. With no `others` only the last | `sameMoney(c, it)`; `notSame` of all pairs | Undo; Settings |
| `filed_twice` | as is, with both rows and how each was filed: "On Payapp: Supplies" | **Keep {first filing}** / **Keep {second filing}** / Decide later | see 4.6 | Undo |
| `filed_but_moved` | as is | Right, do not count it here / No, this is a separate payment / Decide later | `file([c], { used: 'transfer', to: [account of others[0]] })`; `notSame([[c, others[0]]])` | Undo |
| `pay_or_moved` | as is, with all its payments, ticked. "It paid me" opens the list of categories | It paid me: wages or rent / Only moved between accounts / Decide later | `file(ticked, { used: 'business', category })`; `file(ticked, { used: 'transfer', to: [account of others[0]] })` | Undo |
| `not_mine` | as is, with how it was filed | The account is not mine: take my filing back / The account is mine: keep my filing / Decide later | `file([c], { used: 'review' })`; the second opens "Your accounts" at that account (4.4) | Undo |
| `not_shown`, app row | as is. Rows of the same amount under "The same amount"; smaller ones under "A part of it", with the hint in `filingHints` | It is this row / Part was paid from the app's balance / It was paid another way / Decide later | `sameMoney(c, it)` for both; `paidFrom({ charge: c, only_this: true, to: [], not_from: [account] })` | Undo; Settings |
| `not_shown` with `by_rule` (A3) | "Your rule says this went to {account}, but the statement of {account} for those days does not show it. What was it?" | File it (the choices of 4.3) / Moved between my accounts / Decide later | `file`; `file([c], { used: 'transfer', to: [account] })` | Undo |
| `payee` | as is, with a field "Name of person or company" and the choices of 4.3 | **File this check** / Personal / Split / Decide later | `file([c], used, on, payee)`. Personal needs no name | Undo |
| `no_name` | "The statement gives no name for this payment. What was it?" | the choices of 4.3, no "Always" | `file([c], used)` | Undo |
| `rules_differ` | as is, with both rules: "Always Supplies, from Jan 1, 2025" | **Use this one** at each / Decide later | `takeBack([the other rule])` | Undo |
| `waiting_paper` | as is, with its payments | **Add the statement** / There is none / Decide later | the file window of Documents; `noStatement(account, first day, last day of its payments)` | Undo; Settings |
| `no_paper` | as is | Money moved between my accounts / Part cost, part moved / File it / Decide later | `file` with `transfer`; the split form with one cost and one moved part; `file` | Undo |
| `held`, files disagree | "Two of your files show different amounts for this payment. Which is right?" and each amount with its file | **{amount}, from {file}** at each / Another amount / Decide later | `correct` (A6) with the reason "Taken from {file}." | Undo |
| `held`, split no longer fits | "The amount of this payment changed after you split it. Please split it again." | **Split** / the choices of 4.3 / Decide later | `split`; `file` | Undo |
| `file_question` | as is | **Open it in Documents** | none: opens Documents with that file's question | |
| `waiting_answer` | as is | **Open {year}** | none: changes the year and opens that row | |
| `same_shop` | Section 4.3; never a row | Yes, treat them as one / No | `join(a, b, true or false)` | Undo; Settings |
| `also_changed` | Section 5.3; never a row | Undo / Take the statement out / Dismiss | `undo` or `removeDocument`, each with the year | Documents: Count again |
| `also_changes` | Section 5.1 | Go on / Stop | the same call with `seen` | |
| `list_ends`, `no_more_papers`, `closed`, missing days | On Overview, section 8 | | `noStatement` | Undo; Settings |
| `split_zero` | as is, with day, shop and amount for {charge}; under the split form | | | |
| `other_party_perhaps` | as is; a note above the choices | | | |

The two kinds of `held` differ by `pieces[].place.why` of the payment (`sources_disagree`, `split_differs`), which the pane reads with `detail` (A4). A code this page does not know shows its words and "Decide later".

### 4.3 A shop
Heading: the shop's text as printed on the newest payment. Then "14 payments, Jan 3 to Dec 12, 2025, $612.40", and why it is here:

| Suggestion | Text |
|---|---|
| `usual` | "You filed this shop under Supplies {times} times, never otherwise." |
| `once` | "Last time you filed this shop under Supplies." Chosen in the list, not ticked in the table |
| `mixed` with ways | "You filed this shop as Supplies 3 times and as Personal 5 times. Please look at what was bought." |
| `mixed` without ways | "HARVEST suggests different things for these payments. Please look at them one by one." |
| `new` | "This shop is new." |

*Where the percentage goes.* `W2-suggest` will give each group and payment a label ("56% likely Business") and a reason. One component, `Suggested`, draws both this table and, later, that label above it. Until the module is in the app no percentage, no empty place and no "coming soon" is shown. A percentage never ticks a row.

**Choices.** "File under" with the list of section 2, **File {n} payments**, **Personal**, **Split**, **Decide later**. For money received the income categories come first in the list, else those for costs. A payment that goes the other way than the others has "received" beside its amount. "Moved between my accounts" shows a second list, "Which account?", with "I do not know". "Not counted again" has the note: "For a payment that is already counted somewhere else."

**Payments.** All are ticked. He can untick any; the button counts along. What he unticked stays in the list as a row of its own.

**Add a category.** In the list, last. It opens a field "Name" and "What is it?": A cost / Income / Neither, only for my own overview (`not_counted`). **Add** sends `category` and chooses the new one. The very first time, with no category at all, the pane says: "You have no categories yet. Use the names your accountant knows, for example those in last year's workbook." HARVEST offers no names.

**Always.** The tick "Always file this shop this way" shows only if `offers_always` is true for the payment (`would.offered`). When he ticks it:
- `would` is asked, and below stands: "This files 14 payments in 2025 ($612.40) and 9 in 2026 ($233.10), and later ones by itself. A payment more than twice the largest of these is still asked about." If the sum for this year is nothing and the account has no answer yet: "Rules start to work once you have said what this account is used for."
- the ticks of the payments are all set and locked: "A rule is for every payment of this shop."
- for each entry of `would.same_shop`: "Are these the same shop?" with both texts. It can be left unanswered, and its answer is a click of its own.
- the button reads **Make this rule**, and sends `always` alone. The note: "New rule: always Supplies. It filed 14 payments, $612.40."

**Split.** A dialog, as approved, headed "Split between business and personal".
- *Percent*, for one or more: share (50 at first), category, reason. Below: "Business $306.20 + personal $306.20 = $612.40"; for several, "Each payment is split this way". The core rounds; the note prints its figures. Sent as hundredths of a percent.
- *In dollars*, for one: two parts, "Add a part" up to eight, each with a use, a category or account, and an amount. Below: "Left to give out: $12.00", and **Save split** is on only at $0.00. The amounts take the sign of the payment.
- *Reason*, always needed: "Why this share? Your accountant will see it."
- If his last split of this shop is known (`filed.parts` of its newest split payment), the form opens with it: the percentage, or the uses with empty amounts, and "As last time. Please check it."

**Decide later** moves the row to that filter. It keeps the ids of its payments: if the shop has a new payment, the row comes back to its place with "1 new payment since".

### 4.4 Your accounts
One pane, wider where there is room: a table with a row for each `whose_account` and, indented below its account, each `whose_card`. Columns: the account (name or kind, ending, days of its files), and "What is it used for?" with four choices: Only for the business / Only personal / Both / Not mine. "Not mine" opens a field "Whose is it?". The name of an account can be changed here (`rename`, a click of its own).

Above: "Say once what each account is used for. The answer holds for all years." Below: "If you use an account for both, choose Both. HARVEST then asks you about each shop."

**Save** sends every row that has a choice. It is off while a "Whose is it?" is empty, with the words beside it. Accounts left open stay as one row, "3 accounts left". When `W2-filing` would let a later change begin on 1 January (an account answered before), the pane says so: "This holds from Jan 1, 2025. Earlier years stay as they are." There is no "Decide later": he can go to any other row without it.

### 4.5 Filing the suggested shops together
Section 3 of the queue has a row for each shop: tick, shop, payments, amount, "Suggested", the category, and "Filed 3 times under Supplies". Every row is ticked at first. Above them: "12 shops, 41 payments, $1,204.10" and **File all 12 as suggested**.

- He can untick a shop in the table, or single payments in the pane. A box whose payments are partly ticked shows the mixed state and "4 of 5".
- To file one shop another way he uses the pane, as in 4.3. The rest stays.
- **Stored:** one filing for each ticked payment, marked as accepted (`offered`), all in one click (A1). No rule is made, and HARVEST does not count these as his own proof (G4).
- If a suggestion has changed since he saw it, nothing is stored: "The suggestions have changed. Nothing was filed. Please look again." The list is read again; his ticks are kept.
- **He reads:** "Filed 41 payments of 12 shops as suggested, $1,204.10. 2 payments you left out are still in the list." with one Undo for all.
- What he left out stays in section 3, unticked, also after a restart.

"Mark personal" and "Decide later" above the table work on the ticked shops of sections 3 and 4. "Mark personal" is one `file` with `personal`.

### 4.6 One payment, filed twice
`charges[0]` is the app's row, `others[0]` the bank's. He keeps one filing; the other row gets the same.

| Kept | Sends |
|---|---|
| the app's | the bank row is filed the same way with `file`. If the kept filing is a split: `file([bank], { used: 'review' })`; the app's row then stands as he filed it |
| the bank's, not a split | `file([app], the bank's use)` |
| the bank's, a split of the same amount | `split([app], { parts })` with the reason "As filed on {other}." |
| the bank's, a split of another amount | nothing yet: the split form opens for the app's row with those uses and empty amounts |

Each is one click. A builder proves the four in a core test before drawing the pane.

## 5. When a click cannot simply be done

### 5.1 It touches another year (`also_changes`)
Nothing is stored yet. The buttons give way to a block in the same pane, and focus goes to its heading, **"This also changes other years"**. One line for each year. A year with one or two changed figures shows them: "2024: Supplies was $1,210.00, will be $1,250.00." With more: "2024: 5 figures change", which opens to the list. Then **Go on** and **Stop**.
- *Go on* sends the same call with `seen`. If the figures have moved since, the answer is `also_changes` again: "The figures have changed since you looked. Please look again."
- *Stop* returns to the pane as it was, with everything he chose and typed.
- The first answers of a first year (accounts, sources, app names) nearly always touch the other years, because four years are loaded at once. For those four codes the block begins: "This is normal for a question like this one." HARVEST never says yes for him.

### 5.2 Refused
The words come from `refusalText`, under the buttons, `role="alert"`. What he chose and typed stays.

| Code | Also |
|---|---|
| `not_there`, `wrong_state`, `suggestion_changed`, `rule_there` | `todo` is read again. If the question is gone, its pane says "This question is already settled." with **Next question** |
| `disk_full` | nothing else; the button works again once there is room |
| `updating` | as is. The pane keeps its text, and it is there after the update (section 9) |
| `fault`, `not_stored`, `io` | `todo` is read again. `io` brings the problem screen, as today |
| any code from a *look* | "HARVEST cannot show this right now." with **Try again**. `fault` never appears for a look. `updating` shows nothing: the "Updating" screen is there |

For a click on several payments the core may name the one in the way (`charge`): its row in the pane is marked and named.

### 5.3 Something changed without a click of his (`also_changed`)
`todo.also_changed` stands above the queue and on Overview, one line for each file: "**{file}** also changed 2024: Supplies was $1,210.00, became $1,197.00." with Undo (or "Take the statement out", which asks once more) and Dismiss. Dismissed lines stay away until the app is closed. With addition A8 the same line covers a new day and an account that is being asked about: "HARVEST looked at your statements again today, and that changed 2024: ..." without Undo.

### 5.4 Special years

| State | He sees |
|---|---|
| No year at all | Needs review and Transactions: "Nothing to sort yet. Add your statements first." **Add documents** |
| `empty_year` | "Nothing is recorded for {year} yet." with **Add documents** and "Open {newest year with something}" |
| Statements, but no payments in the year | Queue: "The statements of {year} show no payments." |
| Payments, but gaps | the queue as usual, and the sentence of 3.4 |
| Files still being read (`adding`, or `to_read` above 0) | above the queue: "HARVEST is still reading {n} files. You can start already. New questions are added below." |

*While he works, the list does not move under his hand.* After his own click it is read again at once. When a file was read, it is read again only if no form is open and nothing is ticked by him; else a line says "There are new questions." with **Show them**. The chosen row is found again by the ids of its payments.

## 6. Transactions
Header: "Every payment on your statements for {year}, and where it stands." and "3,120 payments". `transactions(year)` is read when the screen opens, after a change of his, and after "Show them".

**Columns** as approved: Date; Shop or person; Account; Category; Filed by; Amount; Counted. In a narrow window Account goes first, then "Filed by". "Shop or person" is the payee, else the first text. Tags beside it: Split, Refund, "Card 8820", Not final.

| `place.kind` | Category | Counted | Why (in the panel) |
|---|---|---|---|
| `business` | its name | the amount | "Filed under Supplies." |
| `personal` | Personal | $0.00 | "Personal, so it is in no business total." |
| `set_aside` | Not counted again | $0.00 | "You said it is counted elsewhere." |
| `moved` | Moved between accounts | $0.00 | "Money moved to {account of partner}. It was not spent." Without a partner: "The statement says this was moved, not spent." |
| `twin` | Counted on another list | $0.00 | "This is the same payment as {day, shop, amount} on {account}. It is counted there, once." with a link to that payment |
| `other_books` | Another company's | $0.00 | "You said this account belongs to {name}." |
| `not_final` | Not final yet | Not yet | "The bank had not finished this payment. It counts when a statement shows it." |
| `waiting` | Waiting for a statement | Not yet | words of `waiting_paper` |
| `held` | Needs review | Not yet | words of its question |
| `not_filed` | Needs review; with step `filed`: "You sent it back" | Not yet | the suggestion (4.3) |

A payment with several pieces shows "Split" as its category and the sum of its `business` pieces as counted; the panel lists all pieces.

| `step` | Filed by |
|---|---|
| `filed` | You |
| `always`, `route` | Your rule |
| `account` | Your answer about the account |
| `pair` | Matched with {account} |
| `paper` | The statement |
| `learned` | HARVEST, from history |
| `nothing` | Not filed |

**Money** is shown as he thinks of it: paid out "$12.50", received "+$12.50", read aloud as "received". The core's sign is the other way round. One function, `shownAmount`, does this for all new screens. Income is shown without the plus where the heading says income.

**Search** looks in shop, payee, account, category, day ("Dec 5") and amount. `$`, `+` and commas are ignored, and every word must be found. **Filters:** Type, Category (with "Needs review"), Account, Filed by; and Clear filters. **Sorting:** Date (newest first at the start), Shop, Amount by size. **Foot:** "214 payments shown", "$8,410.20 out, $9,000.00 in", and the counted sum. No list matches: "No payment matches. Shorten the search or clear the filters."

**Panel**, as approved: amount, day, account; "Where it stands" with the sentence above for each piece; notes; **Open transaction detail**; for `held`, `not_filed` and `waiting`, **Open in Needs review** at its question. Notes: `above_limit` "Your rule does not cover this one: it is larger than usual for this shop."; `rule_on_twin` "Your rule for the bank's text filed this until the list of {app} came. File it once here."; `card_is_personal` "You usually file this shop under {category}, but this card is only personal."; `other_party` "This was paid to an account of {name}."; `rules_differ` and `other_party_perhaps` as in `messages.ts`.

**12,000 rows.** Only the rows in view and 20 above and below are in the page, between two spacers. The height of a row is measured, not assumed, so large text works. The words to search are made once for each load. The table says `aria-rowcount` and each row `aria-rowindex`. The row with focus stays in the page even when it is scrolled away. There is no "Export" and no "Print" here.

## 7. Transaction detail
It opens from Transactions, Needs review and the history of a shop, in place of that screen. "Back to Transactions" (or "Needs review") returns to the same row and scroll.

### 7.1 The page
Left, as approved: the file's name, "Read, adds up", the page with the line marked, Previous and Next page, "Page 2 of 3". Above the page "Larger" and "Smaller" (fit the width, 150%, 200%).
- The mark is a box round the whole printed line, with a stronger outline round the amount, and a pointer "This line" in the margin. So colour is not the only sign. Its text for a screen reader: "Page 2: Dec 5, FIELDWAY MARKET, 91.37".
- Several files may show the payment: "Also on: {file}" switches between them.
- A table (CSV) has no pages. The row and six above and below it are shown as a table with the file's own headings: "Row 88 of {file}".
- A date that is not printed (a fee) says: "The statement prints no day for this. HARVEST uses the last day of the statement."
- The stored copy is missing: the words of `document_missing`, and the values stay readable.

### 7.2 The values
Right: Date, Shop or person, Account, Amount on the statement, Amount recorded (only when changed), Category, Counted, Filed by. Under Date and Amount stands where each came from: "Page 2, line marked" or "Changed by you on Dec 3, 2026: {reason}". "Filed by" gives what decided it in one sentence, with a link: to the rule in Settings, to the partner payment, or to the account.

Buttons: **Change**, **Split**, **Send to Needs review**. *Change* is the approved dialog: amount, day, category, reason. "The value on the statement is kept beside it." The amount is typed without a sign. Category alone needs no reason and is a `file`; amount and day are one `correct`. If he changes both kinds, the dialog says "This is saved as two steps", and each has its own Undo. *Send to Needs review* is `file` with `review`, and the note says: "It is back in Needs review. Your rules leave it alone until you file it."

### 7.3 History
Newest first: every answer about this payment (filed, split, sent back, changed, "the same payment as", "not the same as", "paid another way"), each with day, time and reason; then the rule or the account answer that holds; last "Read from {file}, page 2, on Feb 3, 2026".
- **Undo** beside each answer in force is `takeBack([answer])`, also if it was part of a click on many payments. Then: "Undone for this payment only." If an earlier answer then holds: "Your earlier answer counts again: Personal."
- An answer taken back stays, marked "Taken back on {day}", with no button.
- A rule and an account answer have "Open in Settings", because undoing them changes more than this payment.

### 7.4 What the core has and lacks
- *Has:* for each value read, the page and a box in hundredths of a point, from the top left of the page as shown (`rows::Region`, stored as `h:region`; `Model::trace` gives it for amount, date and filing). For a table, row and column.
- *Lacks:* a command that hands any of this to the page; a picture of a page; the box of a whole line; the answers about one payment with their times. These are A4 and A5, tasks 3 and 4.

## 8. Overview and Settings

### 8.1 Overview
The approved blocks, filled from `year`, `coverage`, `todo` and Documents' own list. Nothing invented stands where there is nothing.

| Block | Filled with |
|---|---|
| Step 1, Add documents | "57 of 60 months here", from `coverage`: `covered` over `covered`, `part` and `gap`. Done when `papers` is true |
| Step 2, Review transactions | "14 questions left", "72% of the money is sorted". Done when `sorted`; "Enough" from 90 |
| Steps 3, 4 | "Comes with a later update", no button |
| Income received; Business expenses filed | sums of `business` places by the kind of their category |
| Not sorted yet | `open_sum` (A2): "$8,210.00 out, $310.00 in", 139 payments. "In no total." |
| Reviewed so far | `share`, or "Nothing to sort yet" |
| Expenses by category | as approved, the share worked out from the amounts in cents. Below it "Income by category" if there is any. A category opens Transactions with that filter |
| **Not in these totals** (new, under the categories) | a line for each: Personal; Not counted again; Moved between accounts; Between you and the business; On the way at the end of the year; Not final yet; Waiting for a statement; Needs an answer; Counted on another list (a number only); Another company's. Each with one sentence why, and it opens Transactions with that filter |
| Tax forms and schedules | "Comes with a later update" |

*Statement coverage:* a check mark for `covered`, "Part", "Missing" for `gap`, "Later", "None" where he said there is none, and an empty cell for `not_expected`, read aloud as "not needed". The legend changes with it.

*Needs your attention*, in this order, each a line with its buttons: questions left (Needs review); the lines of 5.3; what Documents says needs him (Documents); then what is missing:

| From `coverage` or `year.open` | Text | Buttons |
|---|---|---|
| `days` | "{account}: no statement for {from} to {to}." | Add the statement / There is none (`noStatement(account, from, to)`) |
| `break` | "{account}: the balance does not carry over between {from} and {to}. A statement may be missing." | Add the statement |
| `list_ends` | "The list of {account} ends on {day}. Was the account used after that day?" | No, nothing more (`noStatement(account, next day, Dec 31)`) / Yes: add a newer list / The account is closed (`noStatement(account, next day, null)`) |
| `whose` | "HARVEST does not know what {account} is used for." | Answer |
| `not_over` | "{year} is not over yet." | none |
| `said` | listed in Settings, not here | |

Missing days of an account that `year.open` does not name stand below, under "Not needed for the business", closed at first. The update line stays first, as built.

### 8.2 Settings, new blocks
**Your accounts.** Each account with its name (Change), what it is used for, and since when. *Change* opens the form of 4.4 for one account, with the sentence about 1 January.

**Automatic filing rules**, as approved: Shop, Always filed under, Made on (A7), Filed in {year}, Amount, **Remove**. Below each, if above zero: "You filed 1 payment of this shop another way." A rule for moved money reads "Payment to Card 4417"; `review` reads "Ask me each time". *Remove* is `takeBack`; what changes in this year is told in the note, that of other years is asked first.

**What you told HARVEST.** Everything of `answers()` except accounts and rules, which stand above, in groups: Your business; Which account an app paid from; Payments that are the same; Payments that are not the same; Shops; Statements that do not exist. Each in one sentence with its day where there is one, and **Take back**. More than ten in a group: the first ten and "Show all 34". An answer whose payments are gone: "About a payment whose file is no longer counted."

| Kind | Sentence |
|---|---|
| `own_return` | "The rental is run in your own name." / "The rental has its own company and tax return." |
| `paid_from` | "{app} payments were paid from {to}." / "... from none of these: {not_from}." |
| `same_money`, `not_same` | "{payment} and {payment} are the same payment." / "... are two different payments." |
| `join`, `not_joined` | "{shop} and {shop} are one shop." / "... are two shops." |
| `no_statement` | "{account} has no statement for {from} to {until}." / "{account} was closed on {from}." |

**Filing by itself (D22).** The question of `W2-filing` section 7 with four choices: 90% (as set up), 95%, 99%, Never: only suggest. Below: "Personal: right in 236 of 250 past cases. Business: too few cases yet." While `may_start` is false a line stands first: "HARVEST does not file from your history yet. It only suggests. Your choice is kept for the day it may." A choice is saved with **Save**, after the changes of each year were shown (A7).

## 9. Never lose his work
- **One keeper.** `kept.ts` holds for each question (code and first payment) what he typed, chose and unticked; and the year, screen, chosen row, filter, "Decide later" and the last 100 clicks with their notes. The screens read it when they open, so going away and back loses nothing.
- **On the disk.** Half a second after a change, and when the window loses focus or is hidden, the page sends all of it to `remember` (A9), which seals it beside the settings. At start `remembered` gives it back. It is not in the backup. If it is damaged or of a newer version, the page starts empty and says nothing: no answer is lost by that.
- **Gone when done.** A stored answer removes its draft. Undo does not bring the draft back. A draft whose question is gone is dropped after 30 days.
- **Update now.** A form with typed text registers with `unsaved(screen)`: payee, split, reason, a new category or name, "Whose is it?", the Change dialog, and account choices not saved. "Update now" then says, for these screens: "You have not finished Needs review. Finish it first, or update now: what you typed will still be there." Ticks and a chosen category alone do not hold an update back.
- **Your last answers** (the approved "Filed this session"): the last 100 clicks, newest first, each with Undo, also after a restart. An Undo that finds nothing left to undo says "This was already undone." and its button goes.
- **Double clicks.** While a command runs, no second one is sent from any pane.

## 10. Keyboard, reading aloud, sizes
- **Table and queue:** one stop for Tab. Up, Down, Page Up, Page Down, Home and End move; Enter opens the row and goes to the pane's heading; Space ticks. Escape in the pane goes back to the row. There are no single-letter keys.
- **Dialogs** keep focus inside; Escape is Cancel and keeps the draft; focus returns to the button that opened them.
- **After an answer** focus is on the next question's heading, so its name is read. The note is `role="status"`; refusals are `role="alert"`; the share is not read out at each step.
- **Names:** each tick says what it ticks ("RIVER HARDWARE, 14 payments, $612.40"). Section rows are headings of row groups. Bar: `role="progressbar"` with "72% sorted, 90% is enough".
- **1024 by 700** and up to 1150 wide: the pane takes the place of the table, as in Documents, with "Back to the list" and "Next question". Above that both stand side by side, the pane 432 wide.
- **Text at 200%** (a window 512 wide for the page): one column, the rail as built; tables keep shop, amount and status; buttons wrap; nothing scrolls sideways except the page picture in its own frame.
- **Never colour alone:** every status is a word; the marked line has an outline and a pointer; the bar has its number.
- Motion: none, apart from the bar, and none with `prefers-reduced-motion`.

## 11. Additions to the core
All additive. Shapes as in `ipc.ts`. Each changing command goes into `filing::Call`, `CHANGING` in `updates_app.rs`, `filing_sent.json` and `sent.test.ts`; a new test reads the names from `Call` and fails if one is missing in `CHANGING`.

| # | Addition | Why |
|---|---|---|
| A1 | `accept({ groups: { charges: string[]; used: Used }[], on }): Filed`. Each payment is stored as `Offered`, all in one click; one changed suggestion refuses all | one click and one undo for the suggested list |
| A2 | `YearView.open_sum: { count: number; out: string; into: string }`: pieces that are not filed, held or waiting; no signs | money in and out cancel in today's sums |
| A3 | `Item.pairs?: Shown[][]` for `route` (as in `AppName`); `Item.by_rule?: true` for a `not_shown` that rests on a route; one item, not two, for the two sides of a `which_payment` or `pay_or_moved`, the latter on the business side | "No" must name exactly the open pairs; the words for an app are wrong for a rule; by reading, both sides of a pair are held and each gets an item. A test has to prove that first; if it is not so, only the first two are built |
| A4 | `detail({ charge }): Read<DetailView>`, below | page, box, history |
| A5 | `page_image({ document, page, width })`: raw bytes; `table_rows({ document, row })` | the picture and the rows of a table |
| A6 | `correct({ charge, amount?, date?, reason, on }): Filed` over `Decision::Amount` and `Decision::Date` in one click | the core can do it, no command does; without it "two files disagree" has no answer anywhere |
| A7 | `RuleView.made: number` (seconds); `certainty(): Read<{ at_least: 90 \| 95 \| 99 \| 100; may_start: boolean; personal: Tried; business: Tried }>` with `Tried = { rows: number; wrong: number; enough: boolean }`; `set_certainty({ at_least, on }): Filed` | approved column; D22 |
| A8 | `Told.why: 'file' \| 'day' \| 'account'`, `document` absent for the last two. The worker notes what `set_today` and `set_asked` return | the open obligation from the reviews of Part D: figures must not change in silence |
| A9 | `remember({ text })` and `remembered(): string \| null`, at most 256 KB, a new `docs::Small::Page`, sealed. It does not go through the worker, is allowed while an update waits, and is refused silently once the app is closing | section 9 |

```ts
type Spot = { page: number; box: [number, number, number, number] } | { row: number; column: number };   // box: left, top, right, bottom in hundredths of a point
type OnFile = { document: string; name: string; there: boolean; pages?: number; whole?: Spot; amount: string; amount_at?: Spot; date?: string; date_at?: Spot; read: number };
type Told1 = { answer: string; kind: 'filed' | 'amount' | 'date' | 'same_file_payment' | 'same_money' | 'not_same' | 'paid_from'; at: number; reason?: string;
  filed?: FiledAs; amount?: string; date?: string; other?: Shown; gone?: number };   // gone: when it was taken back
type DetailView = TxView & { printed: { amount: string; date: string | null }; files: OnFile[]; history: Told1[] };   // history: newest first
```
No change of a command: the page's types only lack `Item.document` and `Item.year`, and `undo` and `removeDocument` do not pass `year` and `seen` yet, although the app takes both and answers as a `Filed`. Task 6 mends that.

**The picture.** `Engine::picture(pdf, page, width)` in `pdf.rs` opens the document afresh and draws one page with PDFium, without form highlights. It never uses the document that the reader has walked, because reading recolours text in memory. The answer is 16 bytes (width and height in pixels, width and height of the page in hundredths of a point, each a little-endian `u32`), then RGBA. The page draws it on a canvas with `putImageData`, and lays the mark over it by share of the page. So no image crate and no change of the content policy is needed. Width at most 2,000 pixels, height at most 4,000. The document must be named by the records. Nothing is written to the disk or a log, and the page keeps at most three pictures.

**The rows.** `table_rows` gives `{ head: string[]; first: number; rows: string[][] }`. Runs of seven or more digits are cut to "…" and the last four: no answer carries a whole account number.

## 12. Tasks

Tests come first and are seen to fail on their assertion. Page tests use `backend()` of `testing.tsx` and the contract files. Each task ends with the commands at the end of this section.

| # | Task | Files | Needs |
|---|---|---|---|
| 1 | Core: A1, A2, A3, `RuleView.made` | `filing/{views,change,call,contract}.rs` and tests, `filing_commands.rs`, `main.rs`, `updates_app.rs`, `core/file/ledger.rs`, `contract/filing*.json`, `ipc.ts`, `sent.test.ts` | |
| 2 | Core: A9 and A8 | `core/docs.rs`, `intake/{mod,questions}.rs`, `worker.rs`, `intake_commands.rs`, `keptIpc.ts` | 1 (`main.rs`) |
| 3 | Core: A4, A6 | `core/model/query.rs`, new `filing/detail.rs`, `change.rs`, `call.rs`, `contract/detail.json`, `detailIpc.ts` | 1 |
| 4 | Core: A5 | `core/pdf.rs`, new `intake/pictures.rs`, `intake_commands.rs`, `pageIpc.ts` | 2 (`intake_commands.rs`) |
| 5 | Core: the certainty of A7 | `filing/{views,change,call}.rs`, `settingsIpc.ts` | 3 (`change.rs`, `call.rs`) |
| 6 | Page: the base | `App.tsx`, `shell/{AppBar,Rail}.tsx`, new `books.ts`, `kept.ts`, `Click.tsx`, `format.ts`, `messages.ts`, `ipc.ts`, `updateMessages.ts` | 1, 2 |
| 7 | Page: the queue | new `screens/review/{Review,Queue}.tsx`, `order.ts`, `words.ts`, `review.css` | 6 |
| 8 | Page: shops | `screens/review/{Shop,Split,Use,Suggested}.tsx` | 7 |
| 9 | Page: accounts, belonging together | `screens/review/{Accounts,Together}.tsx` | 7 |
| 10 | Page: single payments | `screens/review/Single.tsx` | 8, 3 |
| 11 | Page: Transactions | new `screens/transactions/*` | 6 |
| 12 | Page: Transaction detail | new `screens/detail/*` | 3, 4, 8 (`Split`, `Use`) |
| 13 | Page: Overview | `screens/Overview.tsx`, `overviewWords.ts` | 6 |
| 14 | Page: Settings | `screens/Settings.tsx`, new `screens/settings/*` | 5, 9 (`Accounts`) |
| 15 | Speed, sizes, smoke test | `core/tests/ledger_speed.rs`, `smoke/walk.mjs`, `docs/measurements/` | all |

**Side by side:** 3 with 2; 4 with 5; 7, 11 and 13 after 6; 8 with 9; 12 with 14. **Same files, never side by side:** 1, 3 and 5 (`change.rs`, `call.rs`, `contract`); 2 and 4 (`intake_commands.rs`); 1 and 6 (`ipc.ts`). `main.rs` gets one line for each command: whoever merges second adds theirs again. After 6 no page task edits `App.tsx`, `messages.ts` or `ipc.ts`: task 6 puts an empty component in place for each screen, and its owner fills it.

### What each has to prove

**1.** `accept_is_one_click`: two groups, two categories, one undo empties both; one stale suggestion stores nothing. `open_sum_keeps_in_and_out_apart`: 100.00 out and 100.00 in are not 0.00. `a_route_names_its_open_pairs`: `notSame` of them ends the question. `one_payment_one_item`, over the 20 households of `todo_tests.rs`. `a_rule_that_is_not_shown_says_so`. `every_call_is_held_back_in_an_update`. *Done when* they pass and no expected value of an earlier test changed, except where two items became one.

**2.** `what_was_remembered_comes_back` after a reopen, and is not readable in the file; 256 KB and one byte is refused; a damaged file gives none; a full disk is no trouble state. `a_new_day_is_told`: a gap that opens with the day and moves a figure appears in `also_changed` with `day`; nothing moved, nothing told.

**3.** `detail_shows_where_each_value_is`: for each fixture the box of the amount holds the amount's characters; a fee without a day; a table; two files for one payment. `the_history_is_complete`: file, split, correct, take the middle one back: four entries, one `gone`. `two_files_that_disagree_are_settled` by `correct`, and undone. A date moved to another year asks with `also_changes`. No reason: `reason_needed`.

**4.** `a_picture_is_the_page_as_shown`: for each PDF fixture and all four rotations, the box of the marked amount holds dark pixels and the page's margin none; the size is as asked. A document the records do not name, page 0 and a page too many give `not_there`. `long_numbers_are_cut` in `table_rows`.

**5.** Setting 95 stores one click; 100 reads as never; 91 is refused; with learned filing on in the test, `also_changes` names the other year.

**6.** The base. `books.ts` reads `year`, `todo` and the rest, once at a time, and never shows an older answer over a newer one. `Click.tsx` is the only place that sends a changing command: busy, `also_changes`, refusal, note, Undo. `kept.ts` is section 9. `format.ts` gets `shownAmount` and `cents`; sums are made in whole cents, never in floating point. *Texts changed in `messages.ts`:* `app_name`, `no_name`, `held` and `route` as in 4.2; `wrong_state` stays. *Tests:* the year chosen at first for five cases; Go on sends `seen`; Stop keeps the form; changed figures ask again; each refusal of `filing.json` keeps what was typed; two quick clicks send one; `updating` keeps the draft; a restart brings back year, row and draft; the update question names the screen. *Done when* the screens of W0 to W2 behave as before.

**7.** The order of 3.2 with every code of the contract at its place, and a test that fails for a code of `TodoView` that has no row. Number of questions; share; the line at 90 and not at 89; missing statements named; sorting and back; filters; the list does not move while a form is open; "1 new payment since"; the states of 5.4.

**8.** Each suggestion's text; unticked payments are not sent; "Always" locks the ticks and sends only `always`; the same shop is asked beside it; the first category; `accept` with a partly ticked shop and the note's figures; split in percent and dollars, 12.34 in three parts, nothing left over; money received; the last split filled in; every form registers with `unsaved`.

**9.** One Save for all accounts and cards; a missing name; a change that begins on 1 January; None of these only after the pairs are open; the effect told from `changed`, 4 offered and 2 settled; `frees` never without "up to".

**10.** One test for each row of 4.2 that task 8 and 9 do not cover: what he reads, what each button sends, compared with `Call`. The four cases of 4.6. No `others`: only "Decide later".

**11.** Every place and step has its words; a twin links to its partner; the search of section 6; filters together; the foot; 12,000 rows: under 80 row elements in the page, focus kept while scrolling, End reaches the last row.

**12.** The mark lies where the box says at all three sizes; another page and back; two files; a table; missing copy; Change with and without a reason; Undo of one of many; back to the same row. The canvas is replaced by a stand-in in page tests; the smoke test looks at the real one.

**13.** Each block from `filing.json`; an empty year; nothing at all; sums in cents; every `kind` of `PlaceRef` is in a total or under "Not in these totals"; each missing line sends the right days.

**14.** Each `kind` of `Said` has its sentence and is taken back by its id; removing a rule shows what changes; the four choices of D22, and the line while `may_start` is false.

**15.** Below.

### Speed
On the hosted Windows runner, release build, 95th percentile, 12,000 payments in 8 accounts. If a budget is missed: stop and report, do not hide it with a spinner.

| What | Budget |
|---|---|
| A click until the note stands: change, `todo`, `year` | 600 ms; `accept` of 300 payments 2 s |
| `todo` (it looks at three years); `year`; `would` | 300 ms; 60 ms; 150 ms |
| `transactions` with all 12,000 in one year, until the rows show | 1 s |
| A key in the search; a scroll step | 50 ms; 16 ms |
| `detail`; the picture of a page while nothing is being read | 100 ms; 700 ms |
| Changing the year, until Needs review shows | 700 ms |

While a file is read, PDFium is busy and a picture has to wait. After one second the page says "The page comes in a moment. HARVEST is reading another file."

### Smoke test, on the installed Windows app (`walk.mjs`, after E5)
- **E6** Needs review opens with "Your accounts" first. Answer all accounts as Both; file one shop under a new category; the share is above what it was.
- **E7** Kill the app straight after. At the next start the filing is there, and "Go on where you stopped" opens the next question.
- **E8** Type half a split, wait a second, kill, start: the text is there. Then finish it, and undo it: the figures of Overview are as before.
- **E9** Transactions finds that shop by name and by amount. Its detail draws a canvas that is not of one colour, and the mark lies inside it.
- **E10** Every new screen, the split form and the block of 5.1: nothing scrolls sideways at 1024 by 700 and at 512 by 700; Tab reaches every button; the only addresses asked are the app's own.
- **By hand**, on the Windows 11 virtual machine: Narrator through one shop and one split; Windows text size at 200%; "Update now" with half a split; a full disk during a filing.

```
npm --prefix app run check && npm --prefix app run build && npm --prefix app run test
cargo clippy --locked --workspace --all-targets -- -D warnings
cargo test --locked -p harvest-core -p harvest-app
cargo test --locked --release -p harvest-core --test ledger_speed -- --ignored --nocapture
cargo llvm-cov, as in .github/workflows/app.yml and ci.yml (95% for each file)
python3 tools/privacy_guard.py --all --require-denylist
```

## 13. Not in part 1, and what each will need
- **Tax forms.** The readers of forms (W2), a value that counts only once confirmed, and commands to list forms, their boxes with places on the page, and to confirm or correct one. It reuses the page picture (A5), `Click` and the history of section 7.
- **Reports.** Sums the ledger does not give yet: income by payer, contractors with their papers, donations, mileage from filed purchases. Each line opens Transactions with a filter, so the filters of section 6 are built to be set from outside.
- **Export for accountant.** The workbook and the packet (G11), the suggested tax line for each category (D10), and `year.open` as the list of what is unfinished. A year that was exported can be closed (`W2-filing` section 6); `Click` then needs one more refusal, "This year is closed", with a way to open it.
- **Report a problem (D18).** An email he sees in full first. It may name the screen and the code of a refusal, never a shop, an amount or a file. Every refusal text of section 5.2 gets a link to it.
- **Start over (D19).** A backup, a word to type, then all answers go. It has to clear the sealed file of A9 too, or old drafts would come back.
- **"How it works".** The text of the review page, inside the app. It has to say that suggestions come from his own past answers, and change when the percentages arrive or HARVEST starts to file from history.

## 14. Decisions
For the maintainer. Work can start without any of them.

| # | Question | Recommendation |
|---|---|---|
| 1 | May he sort his first real year before past workbooks can be read? Until then his categories are typed by hand, every shop is new, and "Shops you have filed before" is empty | No. Build and try part 1 now with invented records, but keep his first hour for after the import. It is the one hour that decides whether he trusts it |
| 2 | "Open original file" of the design would put a readable copy of a statement on the disk, where HARVEST cannot remove it safely | Leave it out. All pages are in the app. If he asks for it, add "Save a copy", which says so |
| 3 | Show the certainty setting (D22) before HARVEST may file from history? | Yes, with the sentence of 8.2. Hiding it would be simpler, but D22 is his choice, and it is kept from the first day |

For the owner: nothing new. HARVEST itself asks him about the company and its tax return; the open question of `W2-filing` is that same one. Whether 90% here and the 95% of `W2-suggest` become one setting is asked there, before filing from history is switched on; this screen assumes one.

## 15. Risks
- *Nothing here was run.* A3 (two items for one payment) and 4.6 rest on reading `todo`, `held_item` and `paired`. Tasks 1 and 10 prove them first.
- *The questions of 5.1 may tire him.* Four years are loaded, and the first ten answers touch most of them. The block is short on purpose. If the first hour shows that he clicks without reading, the maintainer decides anew; a page that says yes for him would break `W2-filing` section 6.
- *Amounts net of refunds.* A shop's sum is what was paid less what came back. The pane lists each payment, so he can see it.
- *The figure of about 30 answers* comes from invented households with one app and two cards. More apps mean more questions in section 2.
- *Pictures of pages* are large (up to 32 MB at the limit; about 9 MB as shown). If the runner misses 700 ms, the width goes down before a new crate comes in.
