# W2-suggest: business or personal percentages Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** plan final, 2026-12-23. Building has not started; it waits for the classifier's owner to say so. This file is public: every shop and amount in it is invented, and it says nothing about the records of the person who uses the app.

**Goal:** Show, for each charge on an account that mixes household and business spending, a percentage such as "56% likely Business" and the reason for it, and file the charge automatically when his own record at that merchant is strong enough.

**Architecture:** A new module in `harvest-core` learns from past answers on one account. Each merchant's chance is a Beta-binomial posterior mean: his business answers there, his total answers there, and two prior numbers fitted across all merchants (empirical Bayes). Nothing is trained on text. It is pure code with no screen, file, clock or network access. Later tasks feed it from the records and show its result. It runs beside the learned rule of `docs/specs/W2-filing.md` section 7 and does not replace it; Task 9 compares the two before this model files anything.

**Tech Stack:** Rust 1.98.1 throughout, no new dependency.

**Spec:** `docs/plan/PLAN.md`: D2, D5, section 3 (Rules, Local model), section 4 items 2, 6, 7 and 12, G4, G7, G10, section 11; `docs/specs/W2-filing.md` sections 1, 6 and 7.

## Global Constraints

- This module only decides; it never writes. Automatic filing follows the filing settings below. Every automatic filing is marked, can be undone in one click, and is never counted as one of his answers.
- "Unknown or personal-looking spending is never auto-filed as business." A merchant he has not answered for is never filed, whatever the settings.
- A merchant answered both ways is never filed ("Never for merchants that changed sides").
- "No merchant, person or property is written in code."
- "No screen, network or clock access lives here." (`crates/core/src/lib.rs`)
- Amounts are not used, so there is no dollar limit on automatic filing. Floating point is used only for chances, never for money.
- Tests use invented merchants only. The privacy guard runs on every commit and push.
- CI must stay green on Windows and Mac: clippy with `-D warnings`, tests, and 95% line coverage for the crate and for each file, the yearly check included.
- Each task is one branch and one pull request with an independent review. Nobody pushes to `main`.
- Wording on screen is the percentage and the reason. The words "sure", "certain" and "your call" are not used.

## Settled values

| What | Value |
|---|---|
| Chance of business | `(business answers + a) / (answers + a + b)` for that merchant |
| Prior `a`, `b` | fitted across merchants, each counted once, by the largest sum of `ln B(y + a, n - y + b) - ln B(a, b)` |
| Search for the prior | 25 by 25 grid, evenly spaced in `ln a` and `ln b` from 0.001 to 2; then, starting with a step of one grid spacing and never leaving 0.001 to 2, step to the best of 8 neighbours, halving the step when none is better, until it is below 1e-6 |
| When the prior is fitted | when the records load and after an import; not after each answer |
| Filing settings | business side on, personal side on, cutoff 95% for each, at least 2 of his own answers in the app for that merchant |
| Least history | 20 business and 20 personal answers on the account; below that, no percentage |
| Shown range | the likelier side, 50% to 99% |
| No readable name | nothing with a letter or digit is left after cleaning: each such charge is its own merchant, always "New merchant", never filed |

The least-history value is a cautious default, not a measured one. Answers read from past workbooks count towards the chance but not towards the 2 answers needed for filing.

## Review Focus

1. An account with no history, or only one kind of answer: no percentage, no crash (Task 3).
2. A description that is all digits, empty, or not in the Latin alphabet: a finite percentage, and two charges without a readable name never share a record (Tasks 1, 3).
3. He changes or undoes an answer: the merchant returns to exactly its earlier percentage (Task 3).
4. He answers a charge that a past workbook already labelled: only his answer counts, straight away, and undo brings the workbook's label back (Task 3).
5. A merchant he has only ever answered one way starts to go the other way: the first opposite answer stops automatic filing for it (Task 3).

## Files

| File | Job |
|---|---|
| `crates/core/src/suggest/mod.rs` | `Suggester`, `Past`, `Suggestion`, `Reason`, `FilingRule`: the only public door |
| `crates/core/src/suggest/text.rs` | clean a description, merchant key |
| `crates/core/src/suggest/prior.rs` | fit the two prior numbers |
| `crates/core/tests/suggest.rs` | behaviour through the public door |
| `crates/cli/src/suggest_check.rs` | `harvest-cli suggest-check`: yearly check on private records, prints totals only |
| `crates/cli/tests/suggest_check.rs` | its tests |

---

### Task 1: Text

**Files:** Create `crates/core/src/suggest/mod.rs`, `crates/core/src/suggest/text.rs`. Modify `crates/core/src/lib.rs` (`pub mod suggest;`). Unit tests inside `text.rs`.

**Interfaces, produces:**
```rust
pub(super) fn clean(raw: &str) -> String;                       // upper case, one space between words
pub fn merchant_key(raw: &str) -> Option<String>;               // re-exported from suggest; None: no readable name
```
`clean` removes the whole words ACH, WEB, TEL, DEBIT, CARD, PURCHASE, POS, RECURRING, RECUR, SINGLE, CORPORATE, DEBITS, PAYMENT, any word of exactly four digits, and masked numbers (three or more X, then anything up to the next space).
`merchant_key` works on the cleaned text. *Name words* are what is left when punctuation except `&` and `'` becomes a space and words that contain a digit or have one letter are dropped. If the text starts with 2 to 7 letters, an optional space and `*`, and there is a name word between that star and the next one, drop everything up to the star: it was a payment processor. Otherwise keep it: `MARLOW*7KQ2` is MARLOW. Then cut at the next `*` and keep the first three name words. If there are none, use the whole cleaned text, or `None` if it holds no letter or digit.

Known limit: a processor's prefix followed only by a code, such as `QX *88231`, reads as a merchant called QX. Telling the two apart needs a list of names, which the code may not hold.

`W2-filing` section 4 has a merchant name of its own (`file::merchant::key`). The two differ: that one keeps the town and the word before a star. This plan keeps its own because the classifier's owner chose to use the other only if it scored better, and in research it did not. Task 9 compares them again on the same charges.

- [ ] **Step 1: Write the failing tests**
```rust
for (raw, key) in [
    ("MARLOW HARDWARE #204", Some("MARLOW HARDWARE")), ("QX *CORNER BEAN CAFE", Some("CORNER BEAN CAFE")),
    ("PIXEL PARCEL CO*7KQ2", Some("PIXEL PARCEL CO")), ("MARLOW*7KQ2", Some("MARLOW")),
    ("POS PURCHASE Tidewell Linen Supply Co 0042", Some("TIDEWELL LINEN SUPPLY")),
    ("88231", Some("88231")), ("面馆", Some("面馆")), ("", None), ("POS DEBIT 0042", None),
] { assert_eq!(merchant_key(raw).as_deref(), key, "{raw}"); }
```
- [ ] **Step 2:** `cargo test --locked -p harvest-core suggest::text`. Expected: the assertions fail against stubs.
- [ ] **Step 3:** Implement the two functions. Work on `char`s, not bytes.
- [ ] **Step 4:** Run the same command. Expected: PASS.
- [ ] **Step 5:** Commit: `Read merchant names out of statement text`.

### Task 2: Prior

**Files:** Create `crates/core/src/suggest/prior.rs` with unit tests inside.

**Interfaces, produces:**
```rust
pub(super) struct Prior { pub a: f64, pub b: f64 }
impl Prior {
    pub fn fit(shops: &[(u32, u32)]) -> Prior;               // (business answers, all answers), one entry per merchant
    pub fn chance(&self, business: u32, total: u32) -> f64;  // of business, 0 to 1
}
fn score(shops: &[(u32, u32)], a: f64, b: f64) -> f64;       // the sum that `fit` makes as large as it can
```

- [ ] **Step 1: Write the failing tests.** Every expected value can be worked out by hand.
```rust
chance_by_hand        // Prior { a: 0.5, b: 0.5 }: 0 of 0 = 0.5; 1 of 1 = 1.5/2 = 0.75; 4 of 7 = 4.5/8 = 0.5625; 0 of 9 = 0.5/10 = 0.05; each within 1e-12
score_by_hand         // a = b = 0.5: one shop 1 of 1 = ln 0.5; one shop 1 of 2 = ln 0.125; each within 1e-12
fit_is_the_best_found // SHOPS = (6,6) (0,9) (2,5) (1,1) (0,1) (0,1) (0,3) (4,4): score at the fit is at least the score at each of the 625 grid points
fit_treats_sides_alike // the same shops with business and personal swapped: a and b swap, within 1e-4
one_sided_shops_trust_answers_sooner // a + b for SHOPS is less than for eight shops of 5 in 10
one_kind_only         // (0,5) (0,9): both numbers stay inside 0.001 to 2 and every chance is finite
```
- [ ] **Step 2:** `cargo test --locked -p harvest-core suggest::prior`. Expected: FAIL.
- [ ] **Step 3:** Implement with the settled values. All counts are whole numbers, so `ln B(y + a, n - y + b) - ln B(a, b)` is `sum ln(a + i) for i < y` plus `sum ln(b + i) for i < n - y` minus `sum ln(a + b + i) for i < n`; no gamma function is needed.
  Until Task 3 uses them, `Prior` and `score` carry `#[cfg_attr(not(test), allow(dead_code))]`, or clippy refuses this pull request; Task 3 removes the marks.
- [ ] **Step 4:** Run again, then the clippy command of CI. Expected: PASS, no warning.
- [ ] **Step 5:** Commit: `Fit the starting chance across merchants`.

### Task 3: Percentage, reason and filing

**Files:** Modify `crates/core/src/suggest/mod.rs`. Create `crates/core/tests/suggest.rs`.

**Interfaces, consumes:** Tasks 1 and 2. **Produces:**
```rust
pub struct Past { pub id: String, pub text: String, pub business: bool, pub own: bool }   // id: of the charge; own: answered in the app, not read from a workbook; a split charge is left out
pub enum Reason { New, Before { business: u32, total: u32 } }
pub struct Suggestion { pub business: f64, pub reason: Reason, pub own_answers: u32 }
pub struct FilingRule { pub business: Option<f64>, pub personal: Option<f64>, pub min_answers: u32 }   // None switches that side off
impl Default for FilingRule                      // Some(0.95), Some(0.95), 2: the only place these are written
pub enum Side { Business, Personal }
impl Suggestion {
    pub fn label(&self) -> String;           // "56% likely Business" or "97% likely Personal"
    pub fn reason_text(&self) -> String;     // "New merchant", "Personal 9 of 9 times", "Business 4 of 7 times"
    pub fn answered_both_ways(&self) -> bool;
    pub fn file_as(&self, rule: &FilingRule) -> Option<Side>;
}
impl Suggester {
    pub fn learn(past: impl IntoIterator<Item = Past>) -> Option<Suggester>;      // for one id the latest own answer counts, else the latest workbook label
    pub fn suggest(&self, text: &str) -> Suggestion;
    pub fn answer(&mut self, id: &str, text: &str, business: bool);               // his own answer; replaces what this charge counted as, at once; prior unchanged
    pub fn undo(&mut self, id: &str);                                             // his latest answer on this charge; what it replaced counts again
}
```
`label` names the likelier side, Business at exactly 50%, and rounds that side to a whole number between 50 and 99. `reason_text` names the side with more answers, Business on a tie. `file_as` compares the unrounded chance: Business when it is at or above the business cutoff, Personal when one minus it is at or above the personal cutoff, and nothing when the merchant has fewer than `min_answers` of his own answers or was answered both ways. A suggestion whose reason is `New` never files, even with `min_answers` 0. A charge whose `merchant_key` is `None` is a merchant of its own: its label enters the prior as one shop with one answer, and `suggest` for such a text always gives `New` with no own answers.

- [ ] **Step 1: Write the failing tests**
```rust
fn history() -> Vec<Past>   // 25 "MARLOW HARDWARE" business, 25 "CORNER BEAN CAFE" personal, "PIXEL PARCEL CO" 4 business and 3 personal; ids "1".."57"; own: false

new_merchant_says_so                     // reason New, chance above CORNER BEAN CAFE's and below MARLOW HARDWARE's
his_record_is_the_reason                 // "Personal 25 of 25 times"; "Business 4 of 7 times", chance above 0.5; answered_both_ways only for the second
answer_then_undo_restores_the_percentage // business equal bit for bit before and after
an_answer_moves_the_merchant_at_once     // chance rises after answer(.., true); reason becomes "Business 5 of 8 times"
his_answer_replaces_the_workbook_label   // id "1" answered personal: "Business 24 of 25 times"; undo: "Business 25 of 25 times"; the same through learn, whichever row comes first
an_answer_changed_twice_undoes_in_steps  // new charge: business, then personal, then two undos: each step equal bit for bit to the state before it
too_little_history_gives_nothing         // 19 business and 25 personal: None; empty: None
odd_text_still_gets_a_percentage         // "", "88231", "面馆": finite, label parses as 50 to 99
no_name_no_shared_record                 // "" answered business three times under three ids: still New, own_answers 0, file_as None
label_never_says_0_or_100                // chance 1.0 -> "99% likely Business"; 0.0 -> "99% likely Personal"; 0.5 -> "50% likely Business"; 0.567 -> "57% likely Business"; 0.03 -> "97% likely Personal"
order_of_history_does_not_matter         // history() reversed gives the same chances
workbook_answers_alone_never_file        // MARLOW HARDWARE: None; after two own business answers: Business
both_sides_file                          // CORNER BEAN CAFE after two own personal answers: Personal
answered_both_ways_never_files           // PIXEL PARCEL CO, cutoff 0.5, after two own answers: None; MARLOW filing Business, then one personal answer: None
a_new_merchant_files_once_it_reaches_the_cutoff // NOODLE LANTERN, 1 to 10 own business answers: Business exactly when there are at least 2 and the chance is at least 0.95; so at 10, not at 1
a_new_merchant_never_files               // min_answers 0, both cutoffs 0.5: None
settings_switch_each_side_off            // business: None stops only Business; personal: None stops only Personal; min_answers 3 stops both after two
```
- [ ] **Step 2:** `cargo test --locked -p harvest-core --test suggest`. Expected: FAIL.
- [ ] **Step 3:** Implement, and remove Task 2's `allow(dead_code)` marks. Keep for each id its text and the labels it has had, so `undo` can go back one step. `undo` on a charge with no own answer changes nothing.
- [ ] **Step 4:** Run again, then the full CI commands from `.github/workflows/ci.yml`. Expected: PASS, every new file at 95% or more.
- [ ] **Step 5:** Commit: `Suggest a percentage, the reason for it, and when to file`.

### Task 4: Yearly check on private records

**Files:** Create `crates/cli/src/suggest_check.rs`, `crates/cli/tests/suggest_check.rs`. Modify `crates/cli/src/main.rs` (one more command). It lives in `harvest-cli` because CI already measures coverage there, and because `harvest-core` may not read files or a clock.

**Interfaces, consumes:** `Suggester`, `FilingRule`. **Produces:** `harvest-cli suggest-check <file.tsv> --log <file.jsonl>`; without `--log` it prints the usage and exits with code 2. Tab-separated columns, no header: id, date (`2025-03-04`), amount, `business` or `personal`, description. The amount is dollars and cents, such as `62.10` or `-62.10`; it is read with `harvest_core::money` and only Task 9 uses it. The year is taken from the date. The file stays outside the repo.

It sorts the charges by date; charges of one day keep the file's order. For each year after the first it learns from the earlier years and scores that year, for all charges and again without merchants answered both ways. It prints:
- rows, mean squared error, the same error for always giving the account's average **over the earlier years**, accuracy, average chance of business shown, the share that was business, and seconds to learn;
- the same average and share for each band of the chance of business, with its number of charges: 0-10, 10-30, 30-50, 50-70, 70-90 and 90-100%. This is a report, with no pass mark;
- a replay in date order. Each scored year starts by learning from all labels of the earlier years, prior included, and the prior is not fitted again within the year. It runs with the default filing settings, his answers given only for charges that were not filed; the number of his own answers for each merchant is carried from one scored year to the next. It prints how many were filed on each side and how many of those were wrong, first with mistakes left in place and then with each one corrected at once.

A year whose earlier years hold too little history is skipped, and it says so. A line it cannot read (columns missing, a bad date or amount, another label) is skipped, and the number of skipped lines is printed. If no line can be read it exits with code 2.

The log is written as the run goes, one flushed JSON line per event, each with the UTC time, a run id and the event's name:
- `run_start`: version, bytes and number of lines of the input;
- `stage_start` and `stage_end` for reading, and for learning, scoring and replaying each year: seconds from a monotonic clock, charges in and out, and the stage's printed figures;
- `branch`: a year skipped for too little history, with both counts; lines skipped, with their number for each reason;
- `error` and `run_end`: a reason code, the outcome and the total seconds. A failed run still ends with `run_end`.

Processor time is left out, because reading it would need a new dependency. Neither the output nor the log holds a description, a path or a single amount.

- [ ] **Step 1: Write the failing tests** in `crates/cli/tests/suggest_check.rs`, on an invented three-year file in a temporary folder
```rust
prints_totals_and_no_names     // exit 0, two scored years, six bands each; neither output nor log contains MARLOW, CORNER, 62.10 or the file's name
sorts_by_date                  // the same lines reversed, all on different days: the same output apart from seconds
skips_and_counts_bad_lines     // one line each with a bad date, a bad amount, the label "both" and four columns: "skipped lines 4", other figures unchanged, exit 0
nothing_readable_is_an_error   // empty file, or only bad lines: exit 2
skips_a_year_with_little_history // first year with 5 business answers: that second year is named as skipped, the third is scored
replay_by_hand                 // year 1: 25 MARLOW HARDWARE business, 25 CORNER BEAN CAFE personal. Year 2, one a day: MARLOW business 4 times; CORNER personal 3 times, business once, personal once. Accuracy 8 of 9. Mistakes left in place: business 2 filed, 0 wrong; personal 3 filed, 1 wrong. Corrected at once: business 2, 0 wrong; personal 2, 1 wrong
the_log_tells_the_run          // run_start first, run_end last, a stage_end for each stage_start; also when nothing is readable
the_average_is_of_earlier_years // years of 50% and then 100% business: the error for the average is 0.25 in the second year, not 0
```
- [ ] **Step 2:** `cargo test --locked -p harvest-cli --test suggest_check`. Expected: FAIL.
- [ ] **Step 3:** Implement.
- [ ] **Step 4:** Run again, then the CI commands. Expected: PASS, the new file at 95% or more.
- [ ] **Step 5:** Commit: `Check the percentages year by year on private records`.

---

## Open decision: ask again before Task 5 turns filing on

`docs/plan/PLAN.md`, G4, says a merchant auto-files only when the lower bound on precision is at least 90% (D21) over at least 150 checked rows and 40 merchants, or he said "always". The filing settings here do not meet that test. The classifier's owner deferred the choice on 2026-12-22 until there are better performance figures: change that sentence, or keep it and leave filing switched off until his own answers meet it. PLAN.md is unchanged. Tasks 1 to 4 file nothing, so they do not depend on the answer.

## Later tasks: each needs something that does not exist yet

These get exact steps once their prerequisite is on `main`; writing them now would mean guessing names.

### Task 5: Connect to the records
**Waits for:** filing answers and the ledger (`W2-filing` Parts B and C), the import of past workbooks, Task 9, and the open decision above.
**Will do:** build one `Suggester` per account when the records load and after each import, call `answer` and `undo` with the charge's id as he works, and leave out transfers, refunds matched to their charge, pending rows and split charges. Also left out of learning and filing, as `W2-filing` sections 4 to 7 and `PLAN.md` section 4 require: checks, which each stand alone; money coming in; accounts and cards he has not said the use of, or said are only personal; a second cardholder without confirmed history; and other companies' accounts. Suggestions and automatic filings are worked out from the records and never stored, as `W2-filing` section 1 requires. An automatic filing is shown as automatic, with the percentage behind it, and is never passed back as a `Past`. When he corrects one, his correction is his own answer; the merchant is then answered both ways, so its other automatic filings go back to review. The filing settings are stored with his other settings and start at the defaults; switching a side off sends its automatic filings back to review.
**To settle when its steps are written:**
- *When the prior is fitted.* A ledger that is worked out must equal one opened afresh. A prior fitted only at start does not promise that: a restart could file or unfile a charge near the cutoff. Fitting it again after each answer would; time it first.
- *Workbook rows need the id of their charge.* `W2-filing` section 6 passes them as year, text, side and category, so his new answer could not replace the old label.
- *Two merchants he joined* (`Join`) have to count as one here too.
**Must test:** undo gives the same percentages; a restart changes no filed charge; an automatic filing never raises an answer count; switching a side off leaves nothing filed on that side.

### Task 6: Show it on Needs review
**Waits for:** the approved screens (D11) and Task 5.
**Will do:** show the percentage above the proposed category and the reason under "Why it is here". A merchant answered both ways also says "Often both. Check what was bought." A group of charges shows the average of its charges. The percentage never ticks a row by itself. Charges filed automatically appear in their own list, marked, with one-click undo. After he corrects one, he sees a short list of that merchant's other automatic filings that went back to review, with one button to keep them as they were; keeping them counts as his own answers. Settings has a switch and a cutoff for each side, and the number of answers needed.
**Must test:** labels read out by a screen reader; no percentage on accounts without enough history; the "How it works" page describes it.

### Task 7: Add item names from order history
**Waits for:** the order-history reader (W2) and the owner's export.
**Will do:** test item names as an extra input for merchants answered both ways, compared with and without them using Task 4 before turning it on. The method is not chosen yet.

### Task 8: Time it on the owner's PC
**Waits for:** an installable build (W4). Run Task 4's command there and record the time to learn, and time the same step inside the installed app when the records load.

### Task 9: Benchmark against the app's own filing rule
**Waits for:** `history::fits` (`W2-filing` Part C). **Comes before** Task 5 turns filing on.
**Will do:** add to Task 4's command a replay in which the model and that rule see the same charges and the same answers. It prints, for each side, how many each would file and how many were wrong; where both file, how often they agree; what only one of them files; and the model first with the rule as a fallback when the model is not sure. The classifier's owner then chooses: the model, the rule, or both together.

## Success conditions

Approved one by one by the classifier's owner, 2026-12-23. None may be changed without a yes from the classifier's owner to that change.

1. In every held-out year, the mean squared error is lower than always showing the account's average over the earlier years.
2. In every held-out year, leaving out merchants answered both ways in the earlier years, the average chance of business is within 10 points of the share that was business.
3. Learning takes under 2 seconds on the owner's PC.
4. A charge is filed automatically only when the filing settings allow it. Every automatic filing is marked, can be undone, and never counts as one of his answers.
