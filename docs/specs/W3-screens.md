# W3-screens, part 1: where the owner files his payments

Plan: `docs/plan/PLAN.md` D5, D10, D11, D21 to D25, section 4, gates G5, G9, G12, section 11. Builds on `W2-filing` (sections 6 to 11, Part D), `W1-intake`, `W1-updater` and `W0-shell`. Written 2026-12-24 by reading; nothing was run. **Pin:** branch `w2/asked-once` at 6f3bd62, plus the cure for "asked twice", which was not committed yet when this was written. Task 1 starts from `main` once that cure is on it, writes the commit here, and reads `todo_of` in `views.rs` again first. No other task starts before task 1 is merged. This file is public. Every name and amount in it is invented.

**In part 1:** Needs review, Transactions, Transaction detail, the figures of Overview, the questions about accounts, his rules, "What you told HARVEST", and the certainty setting (D22). Section 13 says what the other screens will need.

**Words.** He reads "payment", "shop", "statement", "file" and "sorted". He does not read "ledger", "reconcile", "twin", "route", "held", "merchant" or "transaction", except in the names of the approved screens. No text blames him, promises a number HARVEST does not know, or gives tax advice.

## 1. Settled here, with the reason

| Choice | Why |
|---|---|
| Needs review stays the approved table with the pane beside it. Its rows are *questions*, in the core's order, not shops only. Filters, no sorting by a column | The core asks about accounts and about payments that belong together before it asks about shops. Those few answers free many payments |
| One click is one command, one undo, and one line under "Your last answers" | `W2-filing` section 6 |
| Nothing is chosen for him, except the ticks of a `usual` suggestion | Section 11 of the plan |
| The page never works out where a payment stands, nor a figure of Overview | It would sooner or later say something else than the core, or than the export |
| Another year is asked about first only if he has begun it | Section 5.1. A warning at every click is soon clicked away unread |
| What he typed and where he was is kept in a sealed file of its own, not in the records | It is no answer. The web view keeps nothing (`incognito`), and plain text on the disk is not allowed |
| The app opens on Overview, with one button back to where he stopped | The approved start, and the smoke test waits for it |
| New words go into a file beside each screen, as `updateMessages.ts` does. The words for codes stay in `messages.ts` | Builders can work side by side |

## 2. Where the design and the core part ways
The look stays; the core's truth wins. Three things are *added* to the approved layout: the section headings in the queue (3.2), the wide "Your accounts" pane (4.4), and the block "Not in these totals" on Overview (8.1).

| Design | Core | Built |
|---|---|---|
| The queue is a list of shops, sorted by amount | an order of questions; shops come after accounts and payments that belong together | sections in the core's order, shops by money inside theirs. The headings of the columns do not sort |
| "Expense amount filed 32%" | `share` counts all money that has to be sorted, income too | "Money sorted: 32%" |
| "Accept 20 suggested categories", one click | `file` takes one use for a click, so ten categories would be ten clicks and ten undos | addition A1 |
| "Mark personal" and "Decide later" above the table | they would act on shops that HARVEST ticked, not he | left out. Both are in the pane, for the row he has open |
| Decide later is a state | the records do not know it | kept by the page (section 9) |
| Split in dollars for a group | dollars for one payment only | percent for several; percent or dollars for one |
| Split at 0% or 100% | 0.01 to 99.99 | outside that: "To file all of it one way, close this and choose there." |
| "Personal" and "Transfer between own accounts" are entries in the list of categories | they are uses, not categories | list order: his categories, "Add a category", then a line, then "Moved between my accounts" and "Not counted again". "Personal" is a button in the pane |
| Ten categories are there | HARVEST ships none | "Add a category" in the list (section 4.3) |
| "Always" is a tick beside the ticked payments | a rule covers every payment of the shop from 1 January, ticked or not | with "Always" on, all are ticked and the ticks are locked, with the reason |
| "Removing a rule changes nothing already filed" | what a rule filed is not filed once it goes | that sentence goes. He sees first what changes |
| "May duplicate mileage", receipts, order history | not built | absent, with no empty place for them |
| "Looks personal" | the core never says so | absent |
| Type: Expenses, Income, Transfers | places | "Money out", "Money in", "Moved or counted elsewhere", "All". It starts at "All", so that a search never hides a payment |
| The grid of statements has "Error" | the core knows no account or month of a file that does not add up | no "Error" in the grid. The file stands under "Needs your attention" |
| "Not yet filed $24,818.47" | a place has one sum in which money in and out cancel | addition A2: out and in apart |
| "Made on" in the table of rules | a rule has the day it holds from | "From Jan 1, 2025" |
| Undo only for the latest change in the history | every answer can be undone on its own | Undo on each |
| "Open original file" | the file is sealed; opening it elsewhere leaves a readable copy on the disk | left out (section 14). All pages can be turned in the app |
| Tax-form line on the detail page | comes with the export | absent |
| "Search all records" at the top | one year is read at a time | "Search this year's payments". Enter opens Transactions with the words |
| Status "Filed by: Rule" | seven reasons (`step`) | the table in section 6 |

## 3. His first hour

### 3.1 The year
The list in the top bar holds `years()`, newest first, and this year if it is missing. At first the newest year that is over and has anything in it is chosen; else the newest with anything; else this year. Once he has stored an answer or chosen a year himself, the year he last sorted is kept, so that New Year does not put "0%" over his finished work. Changing the year keeps the screen. All screens of part 1 show that year. When papers of another year arrive, the year at the top stays, and one calm line says it: "New: papers of 2023. Choose the year at the top to see them." A click on **Dismiss** or choosing that year takes it away.

### 3.2 What he sees, in order
1. **Overview.** Step 2 says "28 questions" and has the button **Start sorting**, later **Go on where you stopped**. While files are still being read, the line of section 5.4 stands above it.
2. **Needs review.** The first row is open in the pane. Before his first answer of any year a line stands above the table: "Start with the first line and go down. The biggest come first. You can stop at any time: every answer is saved at once and can be undone." No number of answers is promised before P4 has measured it on real records.
3. The queue has these sections, each a heading row; an empty one is not shown:

| Section | Rows | From `todo` |
|---|---|---|
| 1. Your accounts | one row for all accounts and cards; then the question about the company | `first`: `whose_account`, `whose_card`; `own_return` |
| 2. Payments that belong together | one row for each question | `first`: `which_source`; `app_names`; `first`: `route` |
| 3. Shops you have filed before | one row for each shop, ticked; one button above | `suggested` |
| 4. Other shops, the most money first | one row for each shop | `groups` |
| 5. Single payments | one row for each question | `then` |

### 3.3 How far he is
At the top right, as approved: **"Money sorted: 72%"** with the bar, and a mark on it at 90 with the word "enough". Below: **"14 questions left, 6 of them put off"**; without put-off ones "14 questions left". The number counts all rows, with the accounts and all of section 3 as one each. One function makes this sentence for every place where it stands: here, step 2 of Overview, and "Needs your attention". The share is `year.share`, never worked out by the page; putting a question off does not change it.

The share can fall, when a file is read or an answer is undone. After new files the line reads for that session: "New files came in, so there is more to sort than before." The page keeps the last share it showed for each year. If it is lower at the next start, it says once: "There is more to sort than when you last looked: new files were read, or an answer was undone."

### 3.4 When he may stop
From `share` 90 on, a line stands above the table, `role="status"`, said once for each time the share reaches 90:

> **90% of this year's money is sorted. You can stop here.** Still open: 139 payments, $8,210.00 paid out and $310.00 received. They stay in this list, and your accountant will see them as not sorted.

The open figures are `open_sum` (A2). If `year.papers` is false it goes on: "Some statements are still missing. Overview lists them." The line goes away without a word if the share falls below 90.

| Nothing is in the queue, and | He reads |
|---|---|
| `year.sorted` is true | "Everything of {year} is sorted." Only then |
| he has put questions off | "Nothing is left but the 6 questions you put off." **Show them** |
| neither | "No question is left. Overview shows what {year} still waits for." **Open Overview** |

### 3.5 Leaving and coming back
Going to another screen changes nothing on this one: section, filter, search, chosen row, ticks, scroll and typed text are there when he returns. After closing the app, Overview has **Go on where you stopped**, which opens the same year and row. If that question is gone, the next one in order opens. No text says how long he was away.

## 4. Each question

### 4.1 What all panes share
Top to bottom: heading (the shop, or what it is about), amount and days; the question; what is needed to judge it (the rows); the choices; the buttons; for payments with a file, "See it on the statement" (opens the detail page). One main button, always at the same place. **Decide later** is always the last button, except for the accounts.

*After a click*, always in this order:
1. The buttons are off while the command runs. After one second "Saving" stands beside them.
2. Refused: section 5.2. Another year is touched: section 5.1.
3. Stored: `todo` and `year` are read again. The next row in order opens, and focus goes to its heading, never to Undo.
4. A note at the bottom of the screen says what was done, with **Undo** and **Dismiss**. It stays until the next answer. It is the next stop for Tab after the pane, and Ctrl+Z (Cmd+Z on a Mac) outside a text field does what its Undo does.

*Your last answers* (section 9) stands below the table, closed, as "Filed this session" does in the design. Where the pane covers the table (section 10), the note has the link "Your last answers", which goes there.

*What the note says of the effect* is counted from the answer, never from `frees`: the count of held payments before, less the count after, summed over `changed` for this year. Above zero: "12 payments are settled by this." Zero, for a question of section 2: "Saved. No payment could be settled by it yet. HARVEST looks again with each new statement."

*Undo* is `undo(click, year, seen)`. The row returns at its place, and the note reads "Undone." Other years: section 5.1, as with any answer. Adding a category, changing its kind and renaming have no click in the core, so their notes have **Change** and no Undo.

*One payment, one row.* The core sees to it: each payment that the totals leave out stands in exactly one question (`every_charge_the_totals_leave_out_is_asked_about_exactly_once`). The page removes nothing itself.

### 4.2 The table of questions
"Sends" names the call in `ipc.ts`; `c` is the first of `charges`. Words in quotation marks replace those in `messages.ts`; "as is" keeps them, but with "payment" wherever a text still says "charge". Task 6a changes every text and every button of `messages.ts` that differs from this table; "Later" becomes "Decide later" throughout. `upTo` is `TEXT.upTo`.

| Code | He reads | Buttons | Sends | Undone by |
|---|---|---|---|---|
| `whose_account`, `whose_card` | Section 4.4 | **Save** | `own` with all rows he has answered, one click | Undo; later in Settings |
| `own_return` | as is. Each button says what it stores, and the line under it what that does: "It goes on my own tax return: money between you and the business stays money moved, as it is now. Nothing new is asked." / "The rental files its own tax return: HARVEST then asks you about each payment between you and the business: was it pay or rent, or only moved?" / "Not sure yet: nothing is stored. Until you answer, HARVEST lists money between you and the business apart and counts it nowhere." | It goes on my own tax return / The rental files its own tax return / Not sure yet (puts the question off, stores nothing) | `ownReturn(false)` / `ownReturn(true)` | Undo; Settings |
| `which_source` | as is, with up to 5 of its payments below. "This goes for {n} payments of {app}." | his accounts except {app} and "None of these", as one choice with one Save; above Save "You are saying: ..." and that it decides for every payment of {app} in every year / Decide later | `paidFrom({ charge: c, only_this: false, to: [it], not_from: [] })`; none: `to: []`, `not_from:` all shown | Undo; Settings |
| `app_name` | "{account} lists some payments under the name “{carrier}”. Are these payments you made with {app}? Here is one that fits:" and the two rows side by side, each under its account's name. Below: "If you say yes, HARVEST also matches {upTo(frees)} like it." | **Yes, the same payment** / No, two different payments / Decide later. With more than one pair: "See all {n} pairs"; only when they are open, **None of these** | `sameMoney` of the pair; `notSame([pair])`; `notSame(pairs)` | Undo; Settings |
| `route` | "On {account}, some payments are named “{text}”. Do they pay {other}?" Several accounts: "Which of these do they pay?" with a tick for each of `accounts`, all ticked, and "Another account" | **Yes, always** / No / Decide later | `always(c, { used: 'transfer', to })`; `notSame(pairs)` (A3) | Undo; Settings, as a rule |
| `suggested` | Section 4.5 | | | |
| `groups` | Section 4.3 | | | |
| `which_payment` | as is, with the rows of `others`. Below: "If you are not sure, a newer statement may settle it by itself." | one button-row for each: "This one" / **None of them** / Decide later. With no `others` only the last | `sameMoney(c, it)`; `notSame` of all pairs | Undo; Settings |
| `filed_twice` | as is, with both rows and how each was filed: "On Payapp: Supplies" | **Keep Supplies (as on Payapp)** / **Keep Personal (as on Checking 4417)** / Decide later: each filing by its category or use, and the account it stands on | see 4.6 | Undo |
| `filed_but_moved` | as is | Right, do not count it here / No, this is a separate payment / Decide later | `file([c], { used: 'transfer', to: [account of others[0]] })`; `notSame([[c, others[0]]])` | Undo |
| `pay_or_moved` | as is, with all its payments, ticked. "It paid me" opens the list of categories | It paid me: wages or rent / Only moved between accounts / Decide later | `file(ticked, { used: 'business', category })`; `file(ticked, { used: 'transfer', to: [account of others[0]] })` | Undo |
| `not_mine` | as is, with how it was filed | The account is not mine: take my filing back / The account is mine: keep my filing / Decide later | `file([c], { used: 'review' })`; the second opens "Your accounts" at that account (4.4) | Undo |
| `not_shown`, app row | as is. Rows of the same amount under "The same amount"; smaller ones (`parts`) under "A part of it", with the hint in `filingHints` | It is this row / Part was paid from the app's balance / It was paid another way / Decide later | `sameMoney(c, it)` for both, see below; `paidFrom({ charge: c, only_this: true, to: [], not_from: [account] })` | Undo; Settings |
| `not_shown` with `by_rule` (A3) | "Your rule says this went to {account}, but the statement of {account} for those days does not show it. What was it?" | File it (the choices of 4.3) / Moved between my accounts / Decide later | `file`; `file([c], { used: 'transfer', to: [account] })` | Undo |
| `payee` | as is, with a field "Name of person or company" and the choices of 4.3 | **File this check** / Personal / Split / Decide later | `file([c], used, on, payee)`. Personal needs no name | Undo |
| `no_name` | "The statement gives no name for this payment. What was it?" | the choices of 4.3, no "Always" | `file([c], used)` | Undo |
| `rules_differ` | as is, with both rules: "Always Supplies, from Jan 1, 2025". Under each: "The other rule is removed." | **Use this one** at each / Decide later | `takeBack([the other rule])` | Undo |
| `waiting_paper` | as is, with its payments | **Add the statement** / There is none / Decide later | the file window of Documents; `noStatement(account, first day, last day of its payments)` | Undo; Settings |
| `no_paper` | as is | Money moved between my accounts / Part cost, part moved / File it / Decide later | `file` with `transfer`; the split form with one cost and one moved part; `file` | Undo |
| `held`, files disagree | "Two of your files show different amounts for this payment. Which is right?" and each amount with its file | **{amount}, from {file}** at each / Another amount / Decide later | `correct` (A6) with the reason "Taken from {file}."; for another amount with his own reason and the line of 7.2 | Undo |
| `held`, split no longer fits | "The amount of this payment changed after you split it. Please split it again." | **Split** / the choices of 4.3 / Decide later | `split`; `file` | Undo |
| `held`, anything else | the words of its `why` in `messages.ts` if there are any, else "HARVEST cannot count this payment yet." | See it on the statement / Decide later | | |
| `file_question` | as is | **Open it in Documents** | none: opens Documents with that file's question | |
| `waiting_answer` | as is | **Open {year}** | none: changes the year and opens that row | |
| `same_shop` | Section 4.3; never a row | Yes, treat them as one / No | `join(a, b, true or false)` | Undo; Settings |
| `also_changed` | Section 5.3; never a row | Undo or "Do not count this statement" / Dismiss | `undo` or `removeDocument`, each with the year | Documents: Count again |
| `also_changes` | Section 5.1 | Yes, change 2024 too / No, change nothing | the same call with `seen` | |
| `list_ends`, `no_more_papers`, `closed`, missing days | On Overview, section 8 | | `noStatement` | Undo; Settings |
| `split_zero` | as is, with day, shop and amount for {charge}; under the split form | | | |
| `other_party_perhaps` | as is; the `code` on an `other_party` note, shown above the choices | | | |

The kinds of `held` differ by `Item.why` (A3): `sources_disagree`, `split_differs`, or another. A code this page does not know shows its words and "Decide later".

*"A part of it".* The core has a refusal `not_equal` ("These amounts differ"). By reading, a smaller row passes only for a payment whose list says that the app paid part of it (`may_be_one`). Task 10a proves with a core test, before drawing the pane, that every row in `parts` is taken. If one is refused, that button is left out and the report names it.

### 4.3 A shop
Heading: the shop's text as printed on the newest payment. Then "14 payments, Jan 3 to Dec 12, 2025, $612.40", with "net" after the sum if a refund is among them, and why it is here:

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

**Add a category.** In the list, last. It opens a field "Name" and "What is it?": A cost / Income / Neither, only for my own overview (`not_counted`). **Add** sends `category` and chooses the new one. The very first time, with no category at all, the pane says: "You have no categories yet. Use the names your accountant knows, for example those in last year's workbook. You can add them one at a time, as you need them." HARVEST offers no names. The note after **Add**: "New category: Supplies, a cost." with **Change**, which opens it under Settings (8.2).

**Always.** The tick "Always file this shop this way" shows only if `offers_always` is true for the payment (`would.offered`). When he ticks it:
- `would` is asked, and below stands: "This files 14 payments in 2025 ($612.40) and 9 in 2026 ($233.10), and later ones by itself. A payment more than twice the largest of these is still asked about." If the sum for this year is nothing and the account has no answer yet: "Rules start to work once you have said what this account is used for."
- an older rule of this shop goes with it: "This replaces your rule: always Personal."
- the ticks of the payments are all set and locked: "A rule is for every payment of this shop." They keep their place in the Tab order, with `aria-disabled` and that reason.
- the button reads **Make this rule**, and sends `always` alone. The note: "New rule: always Supplies. It filed 14 payments, $612.40."
- only after that, and only if `would.same_shop` had an entry, the note goes on: "Is LOWBRIDGE HARDWARE #114 the same shop?" **Yes, treat them as one** / **No**. It can be left unanswered. Its answer is a click of its own.

**Split.** A dialog, as approved, headed "Split between business and personal".
- *Percent*, for one or more: share (50 at first), category, reason. Below: "Business $306.20 + personal $306.20 = $612.40"; for several, "Each payment is split this way". The preview rounds as the core's `share` does (half away from zero, on the amount without its sign): `format.ts` has that one function, tested against sums that a Rust test wrote into the contract. The note prints the core's figures. Sent as hundredths of a percent.
- *In dollars*, for one: two parts, "Add a part" up to eight (a limit of the page), each with a use, a category or account, and an amount. Below: "Left to give out: $12.00", and **Save split** is on only at $0.00. The amounts take the sign of the payment.
- *Reason*, always needed: "Why this share? Your accountant will see it."

**Decide later** moves the row to that filter. It keeps the ids of its payments: if the shop has a new payment, the row comes back to its place with "1 new payment since".

### 4.4 Your accounts
One pane, wider where there is room: a table with a row for each `whose_account` and, indented below its account, each `whose_card`. Columns: the account (name or kind, ending, days of its files), and "What is it used for?" with four choices: Only for the business / Only personal / Both / Belongs to someone else or another company. The last opens a field "Whose is it?". The name of an account can be changed here (`rename`, saved by itself). Each row is a group of radio buttons named after its account: arrows change the choice, Tab goes to the next row.

Above: "Say once what each account is used for. The answer holds for all years." Below: "If you use an account for both, choose Both. HARVEST then asks you about each shop."

**Save** sends every row that has a choice. It is off while a "Whose is it?" is empty, with the words beside it. Accounts left open stay as one row, "3 accounts left". There is no "Decide later": he can go to any other row without it. **The note reads every answer back**, because a wrong one here files a whole account wrongly for all years: "Saved: Checking 4417 only for the business; Card 8820 only personal."

*An account he answered before* (from `not_mine`, or **Change** in Settings) first asks, with nothing chosen: **"What was wrong?"**

| He chooses | Sent | He reads |
|---|---|---|
| It was wrong from the start | `takeBack` of every `owner` answer of that account or card (ids from `answers()`), then `own` | "This holds for all years." |
| It changed in {year} | `own` alone; the core lets it begin on 1 January of the year at the top | "This holds from Jan 1, 2025. Earlier years stay as they are. For another year, choose that year at the top first." |

The first is two steps, "saved as two steps", each with its own Undo and each held to 5.1. If the second step is stopped or refused, the pane stays open and says: "Your old answer is taken back. This account has no answer now." The account is then asked about like a new one.

### 4.5 Filing the suggested shops together
Section 3 of the queue has a row for each shop: tick, shop, payments, amount, "Suggested", the category, and "Filed 3 times under Supplies". Every row is ticked at first. Above them: "12 shops, 41 payments, $1,204.10" ("net" if a refund is among them) and **File all 12 as suggested**.

- He can untick a shop in the table, or single payments in the pane. A box whose payments are partly ticked shows the mixed state and "4 of 5".
- To file one shop another way he uses the pane, as in 4.3. The rest stays.
- **Stored:** one filing for each ticked payment, marked as accepted (`offered`), all in one click (A1). No rule is made, and HARVEST does not count these as his own proof (G4).
- If a suggestion has changed since he saw it, nothing is stored: "The suggestions have changed. Nothing was filed. Please look again." The list is read again; his ticks are kept.
- **He reads:** "Filed 41 payments of 12 shops as suggested, $1,204.10. 2 payments you left out are still in the list." with one Undo for all.
- What he left out stays in section 3, unticked, also after a restart.

These ticks belong to **File all as suggested** and to nothing else. No other button acts on several shops.

### 4.6 One payment, filed twice
`charges[0]` is the app's row, `others[0]` the bank's. He keeps one filing; the other row gets the same.

| Kept | Sends |
|---|---|
| the app's | the bank row is filed the same way with `file`. If the kept filing is a split: `file([bank], { used: 'review' })`; the app's row then stands as he filed it |
| the bank's, not a split | `file([app], the bank's use)` |
| the bank's, a split of the same amount | `split([app], { parts })` with the reason "As filed on {other}." |
| the bank's, a split of another amount | nothing yet: the split form opens for the app's row with those uses and empty amounts |

Each is one click. Task 10a proves the four in a core test before drawing the pane: afterwards the pair is counted once and asked about no more. The first row's split case is the doubtful one. **If a case is not proved: stop that case and report it.** It then shows both filings and only "Decide later", until the core has a command for it. The others go on.

## 5. When a click cannot simply be done

### 5.1 It touches another year
*D24. This section is the only place that holds the rule; other sections point here.*

**The rule.** A change of a year other than the one at the top is asked about first only if he has **begun** that year, or it was exported. *Begun* means: before the change, at least one payment of that year has a filing of his in force (filed, split, or accepted as suggested; not "sent back", and not filed by a rule or an account answer alone). Every other year is changed at once, and the note tells it. It is the same for answers, undo, taking back and removing a file. The core decides (A10), the page only draws.

*Not begun: told.* The note goes on: "This also set 2024 and 2026." with **See what changed**, which opens the figures of each year from `changed`, and the same Undo for all of it. In his first year this is what he meets; a pane that shows `would` ("... and 9 in 2026") has told him before the click too.

*Begun: asked (`also_changes`).* Nothing is stored yet. The buttons give way to a block in the same pane, and focus goes to its heading, **"This also changes {year}, which you have worked on"**. A year with one or two changed figures shows them: "2024: Supplies was $1,210.00, will be $1,250.00." With more: "2024: 5 figures change", which opens to the list. The block's first line says what would be done, with the year: "Stop counting invented.pdf, tax year 2025". Then **Yes, change 2024 too** (with several years **Yes, change those years too**) and **No, change nothing**. Only begun years stand there; the others follow in the note.
- *Yes* sends the same call with `seen`. If the figures have moved since, the answer is `also_changes` again: "The figures have changed since you looked. Please look again."
- *No* returns to the pane as it was, with everything he chose and typed, and one short line says "Nothing was changed." Turning the year at the top while the question is open does the same: it is never answered from another year.
- The page never says yes for him.

**This amends `W2-filing`.** Task 1 changes these sentences there, together with the code and its tests:

| Where | Now | Then |
|---|---|---|
| Section 6, "What an answer changes in other years", first point | "An answer or undo that changes a year other than the one he is sorting is not stored at first." | "... that changes a year he has begun or exported, other than the one he is sorting, is not stored at first. Other years are changed at once and named in the note." |
| Section 11, "Commands" | "without it, a change of another year gives `{ code: "also_changes", changes }` and stores nothing" | "... a change of another year he has begun gives ..." |
| Test F12 (`other_years_are_named`) | "Without `seen`, a change of another year stores nothing; undo of a click that changed 2024 names 2024 and restores it" | "Without `seen`, a change of another year he has begun stores nothing; of one he has not begun it is stored and stands in `changed`; undo ..." (the rest stays) |

In the code it is one more condition in `carry_out` (`change.rs`), where the other years are kept back. The app's test `a_change_of_another_year_is_stored_only_once_he_has_read_it` (`filing/tests.rs`) files its first payment in a year not begun, so it gets a filing in 2025 first; its undo half stays.

### 5.2 Refused
The words come from `refusalText`, under the buttons, `role="alert"`. What he chose and typed stays.

| Code | Also |
|---|---|
| `not_there`, `wrong_state`, `suggestion_changed`, `rule_there` | `todo` is read again. If the question is gone, its pane says "This question is already settled." with **Next question** |
| `disk_full` | nothing else; the button works again once there is room |
| `updating` | as is. The pane keeps its text, and it is there after the update (section 9) |
| `not_stored` | "It was not saved. Please try again." |
| `fault` | `todo` is read again (in Settings `answers`), and the page says what it found instead of sending him to look: "It was saved." if his question is gone, else "It was not saved. Please try again." Only if that look fails too do the words of `messages.ts` stand |
| `io` | the problem screen, as today |
| any code from a *look* | "HARVEST cannot show this right now." with **Try again**. `fault` never appears for a look. `updating` shows nothing: the "Updating" screen is there |

For a click on several payments the core may name the one in the way (`charge`): its row in the pane is marked and named.

### 5.3 Something changed without a click of his (`also_changed`)
`todo.also_changed` stands above the queue and on Overview, one line for each file: "**{file}** also changed 2024: Supplies was $1,210.00, became $1,197.00." Buttons: **Undo** where there is a click, then **Dismiss**. Where there is no click: **Dismiss**, then **Do not count this statement**, which asks once more: "This takes the whole statement out, not only this change." It is never offered beside an Undo.

*Dismiss* means "I have seen it" and is kept, by file and figures: the line does not come back unless the figures change again. The core holds these lines only until the app closes, so the page also keeps those he has not dismissed (section 9) and shows them again at the next start; a line whose file no longer counts goes.

With A8 the same line covers an account that is being asked about. It always names its cause and leads somewhere: "HARVEST asks whether {account} and {account} are the same. Until you answer, 12 payments wait." with **Open it in Documents** and **Dismiss**.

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

**Money** is shown as he thinks of it: paid out "$12.50", received "+$12.50", read aloud as "received". A changed figure of money received reads "$5.00 received", without a minus. The core's sign is the other way round. One function, `shownAmount`, does this for all new screens. Income is shown without the plus where the heading says income.

**Search** looks in shop, payee, account, category, day ("Dec 5") and amount. `$`, `+` and commas are ignored, and every word must be found. **Filters:** Type, Category (with "Needs review"), Account, Filed by; and Clear filters. **Sorting:** Date (newest first at the start), Shop, Amount by size. **Foot:** "214 payments shown" (`role="status"`), then "Of the payments shown: $8,410.20 out, $9,000.00 in. Counted: $7,900.00 out, $9,000.00 in." Out and in are never netted, and these are not the year's totals. No list matches: "No payment matches. Shorten the search or clear the filters."

**Panel**, as approved: amount, day, account; "Where it stands" with the sentence above for each piece; notes; **Open transaction detail**; for `held`, `not_filed` and `waiting`, **Open in Needs review** at its question. Notes: `above_limit` "Your rule does not cover this one: it is larger than usual for this shop."; `rule_on_twin` "Your rule for the bank's text filed this until the list of {app} came. File it once here."; `card_is_personal` "You usually file this shop under {category}, but this card is only personal."; `other_party` "This was paid to an account of {name}."; `rules_differ` and `other_party_perhaps` as in `messages.ts`.

**12,000 rows.** Only the rows in view and 20 above and below are in the page, between two spacers. The height of a row is measured, not assumed, so large text works. The words to search are made once for each load. The table says `aria-rowcount` and each row `aria-rowindex`. The row with focus stays in the page even when it is scrolled away. There is no "Export" and no "Print" here.

## 7. Transaction detail
It opens from Transactions, Needs review and the history of a shop, in place of that screen. "Back to Transactions" (or "Needs review") returns to the same row and scroll.

### 7.1 The page
Left, as approved: the file's name, "Read, adds up", the page with the line marked, Previous and Next page, "Page 2 of 3". Above the page "Larger" and "Smaller" (fit the width, 150%, 200%).
- The mark is an element laid over the canvas, never drawn into it, so it follows high contrast and carries its own text. It is a box round the whole printed line, with a stronger outline round the amount, and a pointer "This line" in the margin. So colour is not the only sign. Its text for a screen reader: "Page 2: Dec 5, FIELDWAY MARKET, 91.37". Without a box for the line, the amount's box stands alone with the pointer.
- The canvas has `role="img"` and the name "Page 2 of {file}"; the values on the right are its text. The page frame has no context menu and allows no drag, or "Save image" would undo decision 2.
- Several files may show the payment: "Also on: {file}" switches between them.
- A table (CSV) has no pages. The row and six above and below it are shown as a table with the file's own headings: "Row 88 of {file}".
- A date that is not printed (a fee) says: "The statement prints no day for this. HARVEST uses the last day of the statement."
- The stored copy is missing: the words of `document_missing`, and the values stay readable.

### 7.2 The values
Right: Date, Shop or person, Account, Amount on the statement, Amount recorded (only when changed), Category, Counted, Filed by. Under Date and Amount stands where each came from: "Page 2, line marked" or "Changed by you on Dec 3, 2026: {reason}". "Filed by" gives what decided it in one sentence, with a link: to the rule in Settings, to the partner payment, or to the account.

Buttons: **Change**, **Split**, **Send to Needs review**. *Change* is the approved dialog: amount, day, category, reason. "The value on the statement is kept beside it." The amount is typed without a sign. If it differs from the printed one, this stands above **Save**: "The statement says $91.37. You are recording $913.70." Category alone needs no reason and is a `file`; amount and day are one `correct`. If he changes both kinds, the dialog says "This is saved as two steps", and each has its own Undo. *Send to Needs review* is `file` with `review`, and the note says: "It is back in Needs review. Your rules leave it alone until you file it."

### 7.3 History
Newest first: every answer about this payment (filed, split, sent back, changed, "the same payment as", "not the same as", "paid another way"), each with day, time and reason; then the rule or the account answer that holds; last "Read from {file}, page 2, on Feb 3, 2026".
- **Undo** beside each answer in force is `takeBack([answer])`, also if it was part of a click on many payments. Then: "Undone for this payment only." If an earlier answer then holds: "Your earlier answer counts again: Personal."
- An answer taken back stays, marked "Taken back on {day}", with no button.
- A rule and an account answer have "Open in Settings", because undoing them changes more than this payment.

### 7.4 What the core has and lacks
- *Has:* for each value read, the page and a box in hundredths of a point, from the top left of the page as shown (`rows::Region`, stored as `h:region`; `Model::trace` gives it for amount, date and filing). For a table, row and column.
- *Lacks:* a command that hands any of this to the page; a picture of a page; a reader for the box of the whole line, which is stored for every line (`h:region` of the line, also in old records); the answers about one payment with their times. These are A4 and A5, tasks 3 and 4.

## 8. Overview and Settings

### 8.1 Overview
The approved blocks, filled from `year`, `coverage`, `todo` and Documents' own list. Nothing invented stands where there is nothing.

| Block | Filled with |
|---|---|
| Step 1, Add documents | "57 of 60 months here", from `coverage`: `covered` over `covered`, `part` and `gap`. Done when `papers` is true |
| Step 2, Review transactions | the sentence of 3.3, "72% of the money is sorted". Done only when `year.sorted`; "Enough" from 90 |
| Steps 3, 4 | "Comes with a later update", no button |
| Income received; Business expenses filed | `year.income` and `year.expenses` (A2), printed as they come |
| Not sorted yet | `open_sum` (A2): "$8,210.00 out, $310.00 in", 139 payments. "In no total." |
| Reviewed so far | `share`, or "Nothing to sort yet" |
| Expenses by category | as approved, the share worked out from the amounts in cents. Below it "Income by category" if there is any. A category opens Transactions with that filter |
| **Not in these totals** (new, under the categories) | a line for each, with one sentence why: In your own categories, not counted (`own_only`, A2); Personal; Not counted again; Moved between accounts; Not final yet; Waiting for a statement; Needs an answer; Counted on another list (a number only); Another company's. Each opens Transactions with that filter. Two more are figures without a link, because no single payment stands there: Between you and the business; On the way at the end of the year |
| Tax forms and schedules | "Comes with a later update" |

*Statement coverage:* a check mark for `covered`, "Part", "Missing" for `gap`, "Later", "None" where he said there is none, and an empty cell for `not_expected`, read aloud as "not needed". The legend changes with it.

*Needs your attention*, in this order, each a line with its buttons: the sentence of 3.3 (Needs review); the lines of 5.3; what Documents says needs him (Documents); then what is missing:

| From `coverage` or `year.open` | Text | Buttons |
|---|---|---|
| `days` | "{account}: no statement for {from} to {to}." | Add the statement / There is none (`noStatement(account, from, to)`) |
| `break` | "{account}: the balance does not carry over between {from} and {to}. A statement may be missing." | Add the statement |
| `list_ends` | "The list of {account} ends on {day}. Was the account used after that day?" | No, nothing more (`noStatement(account, next day, Dec 31)`) / Yes: add a newer list / The account is closed (`noStatement(account, next day, null)`) |
| `whose` | "HARVEST does not know what {account} is used for." | Answer |
| `document` | "A file has not been read yet, or could not be." One line for all of them; none if Documents' own line names them already | Open Documents |
| `place` | "Waiting for a statement: 3 payments, $120.00" and "Not final yet: ...", with the sum of that place. For `held` and `not_filed` no line: the questions left are these | Show them (Transactions) |
| a closed account with later days | "You said {account} was closed on {day}, but a statement shows later days." From `coverage`: a `said` without an end, and a month after it that is `covered` or `part` | Take back that answer |
| `not_over` | "{year} is not over yet." | none |
| `said` | listed in Settings, not here | |

The note after "The account is closed": "Checking 4417 counts as closed from Jul 2, 2025. HARVEST will not ask for its statements after that day."

Missing days of an account that `year.open` does not name stand below, under "Not needed for the business", closed at first. The update line stays first, as built.

### 8.2 Settings, new blocks
**Your accounts.** Each account with its name (Change), what it is used for, and since when. *Change* opens the form of 4.4 for one account, which first asks whether the answer was wrong from the start.

**Your categories.** Each with its name (Change), its kind ("A cost", "Income", "Only for my own overview") and its payments in {year}. *Change the kind* sends `category_kind` (A11): it moves the whole category to another total in every year, so 5.1 applies, and the note says "Supplies is now a cost, no longer income." with **Change** again. A category cannot be removed: one without payments counts nothing, and can be renamed and used for something else.

**Automatic filing rules**, as approved: Shop, Always filed under, From (its first day), Filed in {year}, Amount, **Remove**. Below each, if above zero: "You filed 6 payments of this shop yourself. They stay as you filed them when the rule goes." (the core counts every payment of the shop that he filed or sent back himself from the rule's first day, also one filed the same way). Before the click each line says what the rule files in every year and what happens to it without the rule: the rule of an earlier day that then files them again ("Your rule from Jan 1, 2024 files them again as Supplies"), with its upper amount if it has one, or Needs review. A rule for moved money reads "Payment to Card 4417"; `review` reads "Ask me each time". *Remove* is `takeBack`; what changes in this year is told in the note from the `changed` the core gives (how many were filed by it, and where each part went: another rule's category, Needs review, a statement to wait for), that of other years by 5.1.

**What you told HARVEST.** Everything of `answers()` except accounts and rules, which stand above, in groups: Your business; Which account an app paid from; Payments that are the same; Payments that are not the same; Shops; Statements that do not exist. Each in one sentence with its day where there is one, and **Take back**. More than ten in a group: the first ten and "Show all 34". What one click stored stands together (`Said.click`, A12): "Checking 4417: 12 pairs are different payments", opens to the single ones, and **Take back all 12** sends one `takeBack` with all their ids. An answer whose payments are gone: "About a payment whose file is no longer counted."

| Kind | Sentence |
|---|---|
| `own_return` | "The rental goes on your own tax return." / "The rental files its own tax return." |
| `paid_from` | "{app} payments were paid from {to}." / "... from none of these: {not_from}." |
| `same_money`, `not_same` | "{payment} and {payment} are the same payment." / "... are two different payments." |
| `join`, `not_joined` | "{shop} and {shop} are one shop." / "... are two shops." |
| `no_statement` | "{account} has no statement for {from} to {until}." / "{account} was closed on {from}." |

**Filing by itself (D22).** The question of `W2-filing` section 7 with four choices: 90% (as set up), 95%, 99%, Never: only suggest. While `may_start` is false this line stands first: "HARVEST does not file from your history yet. It only suggests. Your choice is kept for the day it may." No figures of past cases are shown until then. A choice is saved with **Save** and held to 5.1.

## 9. Never lose his work
- **One keeper.** `kept.ts` holds for each question (code and first payment) what he typed, chose and unticked; and the year, screen, chosen row, filter, "Decide later", the last share shown for each year, the lines of 5.3 he has not dismissed and those he has, and the last 100 clicks: each its id, its time and one line. The screens read it when they open, so going away and back loses nothing.
- **On the disk.** Half a second after a change, and when the window loses focus or is hidden, the page sends all of it to `remember` (A9), which seals it beside the settings. At start `remembered` gives it back. It is not in the backup. If it is damaged, the page starts empty and says nothing. If it could not be read (`io`) or is of a newer version, the page also starts empty, but never writes over it: it asks again at each save, and joins what he did meanwhile to the old text once that can be read. No answer is lost by either, and questions he had put off simply stand in the queue again.
- **Gone when done.** A stored answer removes its draft. Undo does not bring the draft back. A draft whose question is gone is dropped after 30 days.
- **Update now.** A form with typed text registers with `unsaved(screen)`: payee, split, reason, a new category or name, "Whose is it?", the Change dialog, and account choices not saved. "Update now" then says, for these screens: "You have not finished Needs review. Finish it first, or update now: what you typed will still be there." Ticks and a chosen category alone do not hold an update back.
- **Your last answers** (the approved "Filed this session", placed as in 4.1): the last 100 clicks, newest first, each with Undo, also after a restart. An Undo that finds nothing left to undo says "This was already undone." and its button goes.
- **Double clicks.** While a command runs, no second one is sent from any pane.

## 10. Keyboard, reading aloud, sizes
- **Table and queue:** one stop for Tab. Up, Down, Page Up, Page Down, Home and End move; Enter opens the row and goes to the pane's heading; Space ticks. Escape in the pane goes back to the row. There are no single-letter keys.
- **Dialogs** keep focus inside; Escape is Cancel and keeps the draft; focus returns to the button that opened them.
- **After an answer** focus is on the next question's heading, so its name is read. The note is `role="status"`; refusals are `role="alert"`; the share is not read out at each step. "214 payments shown" is.
- **Names:** each tick says what it ticks ("RIVER HARDWARE, 14 payments, $612.40"). Section rows are headings of row groups. Bar: `role="progressbar"` with "72% sorted, 90% is enough".
- **1024 by 700** and up to 1150 wide: the pane takes the place of the table, as in Documents, with "Back to the list" and "Next question". Above that both stand side by side, the pane 432 wide.
- **Text at 200%** (a window 512 wide for the page): one column, the rail as built; tables keep the tick, shop, amount and status; buttons wrap; nothing scrolls sideways except the page picture in its own frame.
- **Never colour alone:** every status is a word; the marked line has an outline and a pointer; the bar has its number.
- Motion: none, apart from the bar, and none with `prefers-reduced-motion`.

## 11. Additions to the core
All additive, except A10, which changes when the core asks. Shapes as in `ipc.ts`. Each changing command (`accept`, `correct`, `set_certainty`, `category_kind`) goes into `filing::Call`, `CHANGING` in `updates_app.rs`, `filing_sent.json` and `sent.test.ts`; a new test reads the names from `Call` and fails if one is missing in `CHANGING`. `detail`, `page_image`, `table_rows`, `certainty`, `remember` and `remembered` are no changing commands: they go on the list `HARMLESS` of the test in `updates_app.rs`.

| # | Addition | Why |
|---|---|---|
| A1 | `accept({ groups: { charges: string[]; used: Used }[], on }): Filed`. `filing()` in `change.rs` already stores `Offered` and refuses `suggestion_changed`; new is only several uses in one click. One changed suggestion refuses all | one click and one undo for the suggested list |
| A2 | `YearView.open_sum: { count: number; out: string; into: string }`: pieces that are not filed, held or waiting; no signs. `income: string`, `expenses: string`: the `business` places by the kind of their category, refunds taken off, no sign unless refunds are more. `own_only`, shaped like `open_sum`: the `business` places in categories of kind `not_counted` | money in and out cancel in today's sums; the two headline figures and the export must be one sum, made once; money in a category of his own must not vanish |
| A3 | `Item.pairs?: Shown[][]` for `route` (as in `AppName`); `Item.by_rule?: true` for a `not_shown` that rests on a route; `Item.why?: string` for `held`, the word of `place.why` | "No" must name exactly the open pairs; the words for an app are wrong for a rule; the kinds of `held` need different panes |
| A4 | `detail({ charge }): Read<DetailView>`, below | page, box, history |
| A5 | `page_image({ document, page, width })`: raw bytes; `table_rows({ document, row })` | the picture and the rows of a table |
| A6 | `correct({ charge, amount?, date?, reason, on }): Filed` over `Decision::Amount` and `Decision::Date` in one click | the core can do it, no command does; without it "two files disagree" has no answer anywhere |
| A7 | `certainty(): Read<{ at_least: 90 \| 95 \| 99 \| 100; may_start: boolean }>`; `set_certainty({ at_least, on }): Filed`. `may_start` is `LEARNED_MAY_START` of `ledger.rs`. 100 means "never": `wrong_allowed` (`history.rs`) lets no side pass at 100 | D22 |
| A8 | `Told.why: 'file' \| 'account'`, `document` absent for the second. Intake notes what `set_asked` moved. `Told.because?: { account: string; other: string; count: number }`: the two accounts, and how many payments wait. A new day has no line: it moves no figure, only which statements count as missing, and the Overview shows those (`a_new_day_alone_moves_no_figure`) | the open obligation from the reviews of Part D: figures must not change in silence |
| A9 | `remember({ text })` and `remembered(): string \| null`, at most 256 KB, a new `docs::Small::Page`, sealed. It does not go through the worker. Calls are taken one after the other, and the last one wins, also at closing. Allowed during an update: it writes a file of its own beside the settings, never the records or a backup; task 2 proves that with a write in each step of an update | section 9 |
| A10 | `Ledger::begun(year): bool` in `ledger.rs`, and `carry_out` keeps back only years for which it is true. The export of part 2 adds "or exported" in that one function | D24, the rule of 5.1 |
| A11 | `category_kind({ category, kind, on }): Filed`, one `set` of the kind as `rename_change` does for the name. No figure of the ledger moves, so what 5.1 asks and `changed` tells are the headline figures of each year that do, before and after, as place kinds `income`, `expenses` and `own_only` (its count and net amount); no line for a figure that stays | a cost entered as income moves a whole category, and today nothing can mend it |
| A12 | `Said.click?: string`: the click that stored the answer | taking back together what one click stored |

```ts
type Spot = { page: number; box: [number, number, number, number] } | { row: number; column: number };   // box: left, top, right, bottom in hundredths of a point
type OnFile = { document: string; name: string; there: boolean; pages?: number; whole?: Spot; amount: string; amount_at?: Spot; date?: string; date_at?: Spot; read: number };
type Told1 = { answer: string; kind: 'filed' | 'amount' | 'date' | 'same_file_payment' | 'same_money' | 'not_same' | 'paid_from'; at: number; reason?: string;
  filed?: FiledAs; amount?: string; date?: string; other?: Shown; gone?: number };   // at, gone: times of the stored clicks; gone: when it was taken back
type DetailView = TxView & { printed: { amount: string; date: string | null }; files: OnFile[]; history: Told1[] };   // history: newest first
```
No change of a command: the page's types only lack `Item.document` and `Item.year`, and `undo` and `removeDocument` do not pass `year` and `seen` yet, although the app takes both and answers as a `Filed`. Task 6a mends that.

**The picture.** `Engine::picture(pdf, page, width)` in `pdf.rs` opens the document afresh and draws one page with PDFium, without form highlights. It never uses the document that the reader has walked, because reading recolours text in memory. The answer is 16 bytes (width and height in pixels, width and height of the page in hundredths of a point, each a little-endian `u32`), then RGBA. The page draws it on a canvas with `putImageData` and lays the mark over it by share of the page. So no image crate (the bitmap's raw bytes are there without one) and no change of the content policy is needed. The document must be named by the records. Nothing is written to the disk or a log.

- *Where it is made.* On a thread of its own (`spawn_blocking`), never on the records' thread. That thread is asked one short thing, whether the records name the document; the sealed bytes come from `Shared.docs` and the drawing from the `Engine` in `Intake.pages`.
- *Never behind file reading.* Today `GATE` in `pdf.rs` is held for a whole document. It becomes a gate that is taken for one step: opening a document together with reading why it failed, one page, closing. Before each step the reader lets a waiting picture go first (a count of waiting pictures and a condition variable; a plain `Mutex` promises no order). So a picture waits at most for the one page in hand. PDFium still never runs twice at once, and every document is opened, used and closed under the gate. If the text read from any fixture changes when pictures are drawn between its pages: stop and report.
- *Sharp.* The page asks for the shown width times `devicePixelRatio`, at most 2,000, and sizes the canvas in CSS apart from its pixels. If the page would be taller than 4,000 pixels, the core lowers the width; the head gives the true size.
- *Memory.* The page keeps at most three pictures or 48 MB, whichever is less, and drops the buffer after `putImageData`.

**The rows.** `table_rows` gives `{ head: string[]; first: number; rows: string[][] }`. Runs of seven or more digits are cut to "…" and the last four: no answer carries a whole account number.

## 12. Tasks

Tests come first and are seen to fail on their assertion. Page tests use `backend()` of `testing.tsx` and the contract files. Each task is one sitting for one builder and ends with the commands at the end of this section.

*Roots.* `core/` is `crates/core/src/`; `core/tests/` is `crates/core/tests/`; `filing/`, `intake/` and the `.rs` files without a folder are in `app/src-tauri/src/`; `screens/`, `shell/`, `contract/` and the `.ts` and `.tsx` files are in `app/src/`; `smoke/` is `app/smoke/`.

*Shared files* of every core task (1 to 5): `main.rs`, `updates_app.rs`, `filing_commands.rs`, `filing/contract.rs`, `contract/*` with `filing_sent.json`, `sent.test.ts`. Task 1 turns `CHANGING`, `STATUS_ONLY` and `HARMLESS` into slices without a fixed length, one name to a line, so that each later task adds lines and merges without a count.

| # | Task | Files, besides the shared ones | Needs |
|---|---|---|---|
| 1 | Core: A1, A2, A3, A11, A12; D24 (A10: `begun`, `carry_out`, test F12, the sentences of `W2-filing` as in 5.1); the lists; the timings of `todo`, `preview` and `accept` | `filing/{views,change,call}.rs` and tests, `core/file/ledger.rs`, `core/model/said.rs`, `ipc.ts`, `docs/specs/W2-filing.md`, `core/tests/{books,ledger_speed}.rs` | the pin |
| 2 | Core: A9 and A8 | `core/docs.rs`, `intake/{mod,questions}.rs`, `worker.rs`, `intake_commands.rs`, `keptIpc.ts` | 1 |
| 3 | Core: A4, A6 | `core/model/query.rs`, new `filing/detail.rs`, `filing/{change,call}.rs`, `detailIpc.ts` | 1 |
| 4 | Core: A5 | `core/pdf.rs`, new `intake/pictures.rs`, `intake/read.rs`, `intake_commands.rs`, `pageIpc.ts` | 2 |
| 5 | Core: A7 | `filing/{views,change,call}.rs`, `settingsIpc.ts` | 3 |
| 6a | Page: reading and clicking | `ipc.ts`, `messages.ts`, new `books.ts`, `Click.tsx`, `format.ts` | 1 |
| 6b | Page: what is kept | new `kept.ts`, `updateMessages.ts` | 2 |
| 6c | Page: the frame | `App.tsx`, `shell/{AppBar,Rail}.tsx`, an empty component for each new screen | 6a, 6b |
| 7 | Page: the queue | new `screens/review/{Review,Queue}.tsx`, `order.ts`, `words.ts`, `review.css` | 6c |
| 8 | Page: shops | `screens/review/{Shop,Split,Use,Suggested}.tsx` | 7 |
| 9 | Page: accounts, belonging together | `screens/review/{Accounts,Together}.tsx` | 7 |
| 10a | Page: payments that may be one, or disagree: `which_payment`, `filed_twice`, `filed_but_moved`, `pay_or_moved`, `not_mine`, `not_shown`, `held` | `screens/review/Pairs.tsx`, a core test | 3, 8, 9 |
| 10b | Page: the other single ones: `payee`, `no_name`, `rules_differ`, `waiting_paper`, `no_paper`, `file_question`, `waiting_answer` | `screens/review/Single.tsx` | 8 |
| 11 | Page: Transactions | new `screens/transactions/*` | 6c |
| 12 | Page: Transaction detail | new `screens/detail/*` | 3, 4, 8 (`Split`, `Use`) |
| 13 | Page: Overview | `screens/Overview.tsx`, `overviewWords.ts` | 6c |
| 14 | Page: Settings | `screens/Settings.tsx`, new `screens/settings/*` | 5, 9 (`Accounts`) |
| 15 | Speed, sizes, smoke test | `core/tests/ledger_speed.rs`, `smoke/walk.mjs`, `docs/measurements/` | all |

**Side by side:** 2 with 3; 4 with 5; 6a with 6b; 7, 11 and 13 after 6c; 8 with 9; 10a with 10b; 12 with 14. Two core tasks side by side meet only in the shared files, where each adds lines. **Never side by side:** 1, 3 and 5 (`change.rs`, `call.rs`); 2 and 4 (`intake_commands.rs`); 1 and 6a (`ipc.ts`). After 6c no page task edits `App.tsx`, `messages.ts` or `ipc.ts`.

### What each has to prove

**1.** `accept_is_one_click`: two groups, two categories, one undo empties both; one stale suggestion stores nothing. `open_sum_keeps_in_and_out_apart`: 100.00 out and 100.00 in are not 0.00. `a_route_names_its_open_pairs`: `notSame` of them ends the question. `a_rule_that_is_not_shown_says_so`. `held_says_why`, with a third kind. `every_call_is_held_back_in_an_update`. `income_and_expenses_are_every_business_piece`: over the households of `todo_tests.rs`, income, expenses and `own_only` hold each `business` piece once, with a refund in each kind. `a_kind_can_be_mended`: Supplies from income to cost moves its sum in all years. `one_click_is_named` on every answer of a click.

*D24 (5.1).* `a_year_not_begun_is_told`: stored at once, and `changed` names it. `a_begun_year_is_asked_about`: after one filing, one split and one accepted suggestion each, but not after "sent back", a rule or an account answer; with one begun and one not, `changes` holds only the first; undo, taking back and removing a file the same.

*It relies on* one payment, one item. That is the base's work, proved by `every_charge_the_totals_leave_out_is_asked_about_exactly_once` (`filing/todo_tests.rs`), which must be green before task 1 begins and stay unchanged. *Timings:* `todo`, `preview` and `accept` of 300 at 12,000 payments in 8 accounts; a missed budget is reported now, before a page exists. *Done when* all pass. Every expected value of an earlier test that changed is listed in the report, with the test's name and the reason; only D24 is a reason known today.

**2.** `what_was_remembered_comes_back` after a reopen, and is not readable in the file; 256 KB and one byte is refused; a damaged file gives none; a full disk is no trouble state. Two writes at once leave one whole text, the later. A write in each step of an update harms neither records nor backup. `contract/kept.json` holds a text shaped as section 9 says; 6b proves that `kept.ts` writes exactly it. `a_new_day_alone_moves_no_figure`. Two accounts asked about are named with the count; nothing moved, nothing told.

**3.** `detail_shows_where_each_value_is`: for each fixture the box of the amount holds the amount's characters; the line's box holds the whole line, also for records stored before this version; a fee without a day; a table; two files for one payment. `the_history_is_complete`: file, split, correct, take the middle one back: four entries, one `gone`, with the times of the stored clicks, not of a list made for the test. `two_files_that_disagree_are_settled` by `correct`, and undone. A date moved to another year asks with `also_changes`. No reason: `reason_needed`.

**4.** `a_picture_is_the_page_as_shown`: for each PDF fixture and all four rotations, the box of the marked amount holds dark pixels and the page's margin none; the size is as asked, and lowered for a tall page. `a_picture_does_not_wait_for_a_file`: a reader is held between two pages of a long file by the test; the picture is answered before the reader goes on, and the text read is the same as without it. `a_picture_is_not_made_on_the_records_thread`: that thread is held after the short look, and the picture still comes. `contract/picture.json`: a picture of 4 by 3 with its head, as base64, written by the Rust test and taken apart by the page's test. A document the records do not name, page 0 and a page too many give `not_there`. `long_numbers_are_cut` in `table_rows`.

**5.** Setting 95 stores one click; 100 reads as never; 91 is refused; with learned filing on in the test, 5.1 holds for a begun year.

**6a.** `books.ts` reads `year`, `todo` and the rest, once at a time, and never shows an older answer over a newer one. `Click.tsx` is the only place that sends a changing command: busy, `also_changes`, refusal, note, Undo. `format.ts` has `shownAmount`, `cents`, `share` (against the contract) and **one function that prints every day and time from seconds**; sums are in whole cents. *Tests:* a changed year not begun stands in the note with "See what changed"; Go on sends `seen`; Stop keeps the form; changed figures ask again; each refusal of `filing.json` keeps what was typed; `fault` says "It was saved." or "It was not saved."; two quick clicks send one; "Saving" after one second; focus on the next heading; the note is the next stop and `role="status"`, a refusal `role="alert"`; Ctrl+Z undoes, but not in a text field; the lines of 5.3 with Undo, with "Do not count this statement", and those of A8 with neither; no text of a filing question says "charge".

**6b.** Section 9. *Tests:* what is written comes back, by `contract/kept.json`; written half a second after a change and at once when the window is hidden; a draft whose question is gone lives 30 days; `updating` keeps the draft; the update question names the screen; a dismissed line stays away after a restart, and returns with other figures; one not dismissed is there after a restart; 101 clicks keep 100; a damaged file starts empty.

**6c.** *Tests:* the year chosen at first for five cases, and on January 1 the year he sorted; a restart brings back year, screen, row and draft; a fallen share is explained once at the next start. *Done when* every test of W0 to W2 for `App`, `AppBar`, `Rail`, Documents and Settings is green without a change, or the change is in the report.

*Clock.* Every test of a time uses fake timers and the `Clock` provider; `clock.ts` stays the only file that asks for the day. Tests of printed times fix the zone in the test itself, or they fail on the hosted runner near midnight.

**7.** The order of 3.2 with every code of the contract at its place, and a test that fails for a code of `TodoView` that has no row. "14 questions left, 6 of them put off"; the three texts of 3.4 for an empty queue, "Everything is sorted" only with `sorted`; the line at 90 and not at 89, with the open figures, said once; missing statements named; filters; the list does not move while a form is open; "1 new payment since"; the states of 5.4.

**8.** Each suggestion's text; unticked payments are not sent; "Always" locks the ticks, which stay reachable with their reason, and sends only `always`; a replaced rule is named; the same shop is asked after it, in the note; the first category, and its kind in the note; `accept` with a partly ticked shop and the note's figures; split in percent and dollars, 12.34 in three parts, nothing left over; the preview equals the note to the cent; money received; "net" with a refund; every form registers with `unsaved`.

**9.** One Save for all accounts and cards; a missing name; the note reads every answer back; an account answered before asks what was wrong with nothing chosen, sends `takeBack` then `own`, or `own` alone; the second step stopped leaves the account open; each row is a group of radio buttons with its name; None of these only after the pairs are open; the effect told from `changed`, 4 offered and 2 settled; `frees` never without "up to".

**10a, 10b.** One test for each row of 4.2 that is theirs: what he reads, what each button sends, compared with `Call`. 10a first proves 4.6 and "A part of it" in a core test (what fails is left out and reported). No `others`: only "Decide later". `held` for each `why`, and for one the page does not know.

**11.** Every place and step has its words; a twin links to its partner; the search of section 6; filters together; the foot with out and in apart; `aria-rowcount` and `aria-rowindex`; the number shown is a status; 12,000 rows: under 80 row elements in the page, focus kept while scrolling, End reaches the last row.

**12.** The mark lies where the box says at all three sizes; another page and back; two files; a table; missing copy; at a pixel ratio of 1.5 the asked width is 1.5 times the shown one; the fourth picture drops the first, and so does 48 MB; no context menu; Change with and without a reason, and with an amount that differs from the printed one; Undo of one of many; back to the same row. The canvas is replaced by a stand-in in page tests; the smoke test looks at the real one.

**13.** Each block from `filing.json`; an empty year; nothing at all; the count with put-off questions; both headline figures are printed as they came. *Every piece once:* for each year of the contract, income, expenses and the lines of "Not in these totals" that have a link together hold every piece of `transactions(year)` exactly once, `not_counted` categories too. Every kind of `OpenRef` has its line or its reason for none; each missing line sends the right days; a closed account with later days is named (first proved to show in `coverage`, else reported).

**14.** Each `kind` of `Said` has its sentence and is taken back by its id, and all of one click together; removing a rule tells the other years as 5.1 says; a category's kind is changed and named; the four choices of D22, and the line while `may_start` is false.

**15.** Below.

### Speed
On the hosted Windows runner, release build, 95th percentile, 12,000 payments in 8 accounts. If a budget is missed: stop and report, do not hide it with a spinner.

| What | Budget |
|---|---|
| A click until the note stands: change, `todo`, `year` | 600 ms; `accept` of 300 payments 2 s |
| `todo` (it looks at three years); `year`; `would` | 300 ms; 60 ms; 150 ms |
| `transactions` with all 12,000 in one year, until the rows show | 1 s |
| A key in the search; a scroll step | 50 ms; 16 ms |
| `detail`; the picture of a page | 100 ms; 700 ms, and 1.5 s while a file is being read |
| Changing the year, until Needs review shows | 700 ms |

After one second without a picture the page frame says "The page comes in a moment."

### Smoke test, on the installed Windows app (`walk.mjs`, after E5)
- **E6** Needs review opens with "Your accounts" first. Answer all accounts as Both; file one shop under a new category; the share is above what it was, and no block of 5.1 came up.
- **E7** Kill the app straight after. At the next start the filing is there, and "Go on where you stopped" opens the next question.
- **E8** Type half a split, wait a second, kill, start: the text is there. Then finish it, and undo it: the figures of Overview are as before.
- **E9** Transactions finds that shop by name and by amount. Its detail draws a canvas that is not of one colour, and the mark lies inside it. A right-click on the page opens no menu.
- **E10** Every new screen, the split form and the block of 5.1 (after a filing in a second year): nothing scrolls sideways at 1024 by 700 and at 512 by 700; Tab reaches every button; the only addresses asked are the app's own.
- **By hand**, on the Windows 11 virtual machine: Narrator through one shop and one split; Windows text size at 200%; the display at 150%, where the digits of the page must be sharp; high contrast; "Update now" with half a split; a full disk during a filing.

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
All four are settled; nothing here is open.

| # | Question | Settled |
|---|---|---|
| 1 | May he sort his first real year before past workbooks can be read? | No (**D25**): his first real year waits until his past workbooks can be read. Until then his categories would be typed by hand and every shop would be new. Part 1 is built and tried with invented records |
| 2 | "Open original file" of the design would put a readable copy of a statement on the disk, where HARVEST cannot remove it safely | Left out. All pages are in the app. If he asks for it, "Save a copy" can be added, which says so |
| 3 | Show the certainty setting (D22) before HARVEST may file from history? | Yes, but only the four choices and the sentence of 8.2, no figures of past cases |
| 4 | When does a change of another year ask first? | Only for a year he has begun, or that was exported (**D24**). Every other change is told in the note, with "See what changed" and Undo. Asking always would have meant 20 to 25 warnings in his first hour, and he would have learned to click them away unread |

For the owner: nothing new. HARVEST itself asks him about the company and its tax return; the open question of `W2-filing` is that same one. Whether 90% here and the 95% of `W2-suggest` become one setting is asked there, before filing from history is switched on; this screen assumes one.

## 15. Risks
- *Nothing here was run.* 4.6, "A part of it" and the closed account with later days rest on reading the code. Tasks 10a and 13 prove them first; what fails is reported, not worked around.
- *A year he has not begun changes without a question.* He is told, and can undo it. A year with even one filing of his is asked about.
- *A wrong account answer* is the worst slip of the first hour. The note reads it back, and Settings can take it back for all years (4.4).
- *The gate of PDFium* (section 11) is the one change to code that already works. Its test compares the text of every fixture. One very full page can still hold a picture up; task 4 measures the fullest fixture.
- *Amounts net of refunds.* A shop's sum is what was paid less what came back. The pane lists each payment, so he can see it.
- *How many answers a first year takes* is known only from invented households (about 30, with one app and two cards). More apps mean more questions in section 2. No text promises a number.
- *Pictures of pages* are large (up to 32 MB at the limit; about 9 MB as shown). If the runner misses 700 ms, the width goes down before a new crate comes in.
