# W2-suggest: business or personal, and tax category Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Status:** revised 2026-12-23: the model leads, the rule of `W2-filing` is the fallback, and tax categories are included. Tasks 1, 2, 3, 4 and 10 are built, each reviewed and in a pull request of its own; what was settled on the way is under "Settled while building". Tasks 5 to 9 wait for what they name. Nothing in the app calls this code yet, so nothing is filed. This file is public: every shop and amount in it is invented, and it says nothing about the records of the person who uses the app.

**Amended 2026-12-25:** read "Amendment 1" at the end first. Where it differs from the text before it, the amendment holds.

**Goal:** Show, for each charge on an account that mixes household and business spending, a percentage such as "56% likely Business" and the reason for it, and for business charges the likely tax category, such as "83% likely Repairs". File the charge automatically when his own record at that merchant is strong enough.

**Architecture:** A new module in `harvest-core` learns from past answers on one account. Each merchant's chance is a Beta-binomial posterior mean: his business answers there, his total answers there, and two prior numbers fitted across all merchants (empirical Bayes). Nothing is trained on text. It is pure code with no screen, file, clock or network access. Later tasks feed it from the records and show its result. The tax category uses the same count with more than two answers (Dirichlet-multinomial). The model decides first. Where it does not have enough data, the learned rule of `docs/specs/W2-filing.md` section 7 is the fallback, under that spec's own conditions; Task 9 measures both.

**Tech Stack:** Rust 1.98.1 throughout, no new dependency.

**Spec:** `docs/plan/PLAN.md`: D2, D5, section 3 (Rules, Local model), section 4 items 2, 6, 7 and 12, G4, G7, G10, section 11; `docs/specs/W2-filing.md` sections 1, 4, 6 and 7.

## Global Constraints

- This module only decides; it never writes. Automatic filing follows the filing settings below. Every automatic filing is marked, can be undone in one click, and is never counted as one of his answers.
- "Unknown or personal-looking spending is never auto-filed as business." A merchant without an answer of his own in the app is never filed, whatever the settings.
- His own answer on a charge comes first, then his "always" for a merchant, then this model, then the learned rule. If none of them decides, he is asked.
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
| Enough data to file a side | all four: its chance is at least 95%; the chance that its true rate is under 90% is less than 20%; at least 3 answers for that merchant, workbooks included; at least 2 of them his own in the app |
| Chance that the true rate is under `x` | `I_x(alpha, beta)`, the regularized incomplete beta function, with `alpha` = answers for that side + its prior number and `beta` = answers for the other side + the other prior number |
| Filing settings | each side on or off with its cutoff, and the other four numbers of the row above; all adjustable |
| Tax category | `(answers in this category + K g) / (business answers + K)` for that merchant; `g` is the category's share over merchants, `K` the fitted weight (Task 10) |
| Least history for the percentage | 20 business and 20 personal answers on the account; below that, no percentage |
| Least history for the category | 20 business charges with a category, over all accounts of the business; personal answers are not needed |
| Shown range | the likelier side, 50% to 99% |
| No readable name | nothing with a letter or digit is left after cleaning: each such charge is its own merchant, always "New merchant", never filed |

The least-history value is a cautious default, not a measured one. Answers read from past workbooks count towards the chance and the 3 answers in all, but not towards the 2 of his own.

## Review Focus

1. An account with no history, or only one kind of answer: no percentage, no crash (Task 3).
2. A description that is all digits, empty, or not in the Latin alphabet: a finite percentage, and two charges without a readable name never share a record (Tasks 1, 3).
3. He changes or undoes an answer: the merchant returns to exactly its earlier percentage (Task 3).
4. He answers a charge that a past workbook already labelled: only his answer counts, straight away, and undo brings the workbook's label back (Task 3).
5. A merchant he has only ever answered one way starts to go the other way: the first opposite answer stops automatic filing for it (Task 3).
6. A merchant with few answers looks one-sided by luck: three answers and a low chance of a low true rate are needed too (Tasks 2, 3).
7. A business charge whose category is new, or differs between answers: no category files by itself (Task 10).

## Files

| File | Job |
|---|---|
| `crates/core/src/suggest/mod.rs` | `Suggester`, `Past`, `Suggestion`, `Reason`, `FilingRule`: the only public door |
| `crates/core/src/suggest/text.rs` | clean a description, merchant key |
| `crates/core/src/suggest/prior.rs` | fit the two prior numbers |
| `crates/core/src/suggest/tail.rs` | the chance that a true rate is under a limit |
| `crates/core/src/suggest/category.rs` | the tax category |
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

### Task 2: Prior and tail chance

**Files:** Create `crates/core/src/suggest/prior.rs` and `crates/core/src/suggest/tail.rs`, each with unit tests inside. Modify `crates/core/src/suggest/mod.rs`.

**Interfaces, produces:**
```rust
pub(super) struct Prior { pub a: f64, pub b: f64 }
impl Prior {
    pub fn fit(shops: &[(u32, u32)]) -> Prior;               // (business answers, all answers), one entry per merchant
    pub fn chance(&self, business: u32, total: u32) -> f64;  // of business, 0 to 1
}
fn score(shops: &[(u32, u32)], a: f64, b: f64) -> f64;       // the sum that `fit` makes as large as it can
// tail.rs
pub(super) fn below(x: f64, alpha: f64, beta: f64) -> f64;   // I_x(alpha, beta): the chance that a rate with this Beta distribution is under x
```

- [ ] **Step 1: Write the failing tests.** Every expected value can be worked out by hand.
```rust
chance_by_hand        // Prior { a: 0.5, b: 0.5 }: 0 of 0 = 0.5; 1 of 1 = 1.5/2 = 0.75; 4 of 7 = 4.5/8 = 0.5625; 0 of 9 = 0.5/10 = 0.05; each within 1e-12
score_by_hand         // a = b = 0.5: one shop 1 of 1 = ln 0.5; one shop 1 of 2 = ln 0.125; each within 1e-12
fit_is_the_best_found // SHOPS = (6,6) (0,9) (2,5) (1,1) (0,1) (0,1) (0,3) (4,4): score at the fit is at least the score at each of the 625 grid points
fit_treats_sides_alike // the same shops with business and personal swapped: a and b swap, within 1e-4
one_sided_shops_trust_answers_sooner // a + b for SHOPS is less than for eight shops of 5 in 10
one_kind_only         // (0,5) (0,9): both numbers stay inside 0.001 to 2 and every chance is finite
below_by_hand         // below(0.9, 1, 1) = 0.9; (0.9, 3, 1) = 0.9^3 = 0.729; (0.9, 1, 2) = 1 - 0.1^2 = 0.99; (0.9, 2, 2) = 3(0.81) - 2(0.729) = 0.972; each within 1e-9
below_is_symmetric    // below(x, p, q) + below(1 - x, q, p) = 1 within 1e-9 for x 0.1, 0.5, 0.9 and p, q in 0.001, 0.5, 2, 30, 500
below_goes_down       // below(0.9, n + 0.5, 0.5) gets smaller for n = 0 to 50
```
- [ ] **Step 2:** `cargo test --locked -p harvest-core suggest::`. Expected: the new tests FAIL.
- [ ] **Step 3:** Implement with the settled values. All counts are whole numbers, so `ln B(y + a, n - y + b) - ln B(a, b)` is `sum ln(a + i) for i < y` plus `sum ln(b + i) for i < n - y` minus `sum ln(a + b + i) for i < n`; no gamma function is needed.
  `below` uses the continued fraction of the incomplete beta function (Lentz's method, until a step changes it by less than 1e-14, at most 500 steps), on the swapped side when `x > (alpha + 1) / (alpha + beta + 2)`. The logarithm of the gamma function it needs: raise the argument to at least 10 with `ln G(z) = ln G(z + 1) - ln z`, then Stirling's series up to the term in `1/z^7`.
  Until Task 3 uses them, the lines `mod prior;` and `mod tail;` in `mod.rs` each carry `#[cfg_attr(not(test), allow(dead_code))]`, or clippy refuses this pull request; Task 3 removes both marks.
- [ ] **Step 4:** Run again, then the clippy command of CI. Expected: PASS, no warning.
- [ ] **Step 5:** Commit: `Fit the starting chance across merchants, and the chance of a low true rate`.

### Task 3: Percentage, reason and filing

**Files:** Modify `crates/core/src/suggest/mod.rs`. Create `crates/core/tests/suggest.rs`.

**Interfaces, consumes:** Tasks 1 and 2. **Produces:**
```rust
pub struct Past { pub id: String, pub text: String, pub business: bool, pub own: bool }   // id: of the charge; own: answered in the app, not read from a workbook; a split charge is left out
pub enum Reason { New, Before { business: u32, total: u32 } }
pub struct Suggestion { pub business: f64, pub reason: Reason, pub own_answers: u32, /* private: the two prior numbers */ }
pub struct FilingRule {
    pub business: Option<f64>, pub personal: Option<f64>,   // the cutoff of that side; None switches it off
    pub min_answers: u32, pub min_own: u32,                 // for this merchant: in all, and his own in the app
    pub floor: f64, pub max_below: f64,                     // the chance that the true rate is under `floor` must be less than `max_below`
}
impl Default for FilingRule                      // Some(0.95), Some(0.95), 3, 2, 0.90, 0.20: the only place these are written
pub enum Side { Business, Personal }
impl Suggestion {
    pub fn label(&self) -> String;           // "56% likely Business" or "97% likely Personal"
    pub fn reason_text(&self) -> String;     // "New merchant", "Personal 9 of 9 times", "Business 4 of 7 times"
    pub fn answered_both_ways(&self) -> bool;
    pub fn file_as(&self, rule: &FilingRule) -> Option<Side>;   // None: not enough data, so the fallback is asked
}
impl Suggester {
    pub fn learn(past: impl IntoIterator<Item = Past>) -> Option<Suggester>;      // for one id the latest own answer counts, else the latest workbook label
    pub fn suggest(&self, text: &str) -> Suggestion;
    pub fn answer(&mut self, id: &str, text: &str, business: bool);               // his own answer; replaces what this charge counted as, at once; prior unchanged
    pub fn undo(&mut self, id: &str);                                             // his latest answer on this charge; what it replaced counts again
}
```
`label` names the likelier side, Business at exactly 50%, and rounds that side to a whole number between 50 and 99. `reason_text` names the side with more answers, Business on a tie. `file_as` works with unrounded chances. It gives a side when that side is on, its chance is at or above its cutoff, `below(floor, ..)` for that side is less than `max_below`, and the merchant has at least `min_answers` answers in all and `min_own` of his own. It gives nothing for a merchant answered both ways, and nothing for one without an answer of his own, even with `min_own` 0. A charge whose `merchant_key` is `None` is a merchant of its own: its label enters the prior as one shop with one answer, and `suggest` for such a text always gives `New` with no own answers.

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
a_new_merchant_files_once_it_reaches_the_cutoff // NOODLE LANTERN, 1 to 10 own business answers: never at 1 or 2; from the first count of at least 3 that passes the other tests, Business at every later count; Business at 10
no_answer_of_his_own_never_files         // min_answers 0, min_own 0, both cutoffs 0.5: None for a new merchant and for MARLOW HARDWARE from workbooks alone
a_likely_low_rate_never_files            // MARLOW HARDWARE after two own business answers with max_below 0.0: None
settings_switch_each_side_off            // business: None stops only Business; personal: None stops only Personal; min_own 3 stops both after two
```
  `label_never_says_0_or_100` is a unit test inside `mod.rs`, because it builds a `Suggestion` directly.
- [ ] **Step 2:** `cargo test --locked -p harvest-core suggest::` and `cargo test --locked -p harvest-core --test suggest`. Expected: the new tests FAIL.
- [ ] **Step 3:** Implement, and remove Task 2's two `allow(dead_code)` marks. Keep for each id its text and the labels it has had, so `undo` can go back one step. `undo` on a charge with no own answer changes nothing.
- [ ] **Step 4:** Run again, then the full CI commands from `.github/workflows/ci.yml`. Expected: PASS, every new file at 95% or more.
- [ ] **Step 5:** Commit: `Suggest a percentage, the reason for it, and when to file`.

### Task 4: Yearly check on private records

**Files:** Create `crates/cli/src/suggest_check.rs`, `crates/cli/tests/suggest_check.rs`. Modify `crates/cli/src/main.rs` (one more command). It lives in `harvest-cli` because CI already measures coverage there, and because `harvest-core` may not read files or a clock.

**Interfaces, consumes:** `Suggester`, `FilingRule`. **Produces:** `harvest-cli suggest-check <file.tsv> --log <file.jsonl>`; without `--log` it prints the usage and exits with code 2. Tab-separated columns, no header: id, date (`2025-03-04`), amount, `business` or `personal`, description. The amount is dollars and cents, such as `62.10` or `-62.10`; it is read with `harvest_core::money` and only Task 9 uses it. The year is taken from the date. The file stays outside the repo.

It sorts the charges by date; charges of one day keep the file's order. For each year after the first it learns from the earlier years and scores that year, for all charges and again without merchants answered both ways. It prints:
- rows, mean squared error, the same error for always giving the account's average **over the earlier years**, accuracy, average chance of business shown, the share that was business, and seconds to learn;
- the same average and share for each band of the chance of business, with its number of charges: 0-10, 10-30, 30-50, 50-70, 70-90 and 90-100%. This is a report, with no pass mark;
- a replay in date order. Each scored year starts by learning from all labels of the earlier years, prior included, and the prior is not fitted again within the year. It runs with the default filing settings, his answers given only for charges that were not filed; the number of his own answers for each merchant is carried from one scored year to the next (they reach `learn` as `own: true`; every other label as `own: false`). It prints how many were filed on each side and how many of those were wrong, first with mistakes left in place and then with each one corrected at once.

A year whose earlier years hold too little history is skipped, and it says so. A line it cannot read (columns missing, a bad date or amount, another label) is skipped, and the number of skipped lines is printed. If no line can be read it exits with code 2.

The log is written as the run goes, one flushed JSON line per event, with the keys `t` (UTC time), `run`, `ev` and, where they apply, `stage` and `s` (seconds):
- `run_start`: version, the filing settings and least history used, bytes and number of lines of the input;
- `stage_start` and `stage_end` for reading, and for learning, scoring and replaying each year: seconds from a monotonic clock, charges in and out, and the stage's printed figures;
- `branch`: a year skipped for too little history, with both counts; lines skipped, with their number for each reason;
- `error` and `run_end`: a reason code, the outcome and the total seconds. A failed run still ends with `run_end`.

Processor time and peak memory are left out, because reading them would need a new dependency; compressing the log is left to whoever runs the command. No path is written, because the output may be shared. Neither the output nor the log holds a description, a path or a single amount.

- [ ] **Step 1: Write the failing tests** in `crates/cli/tests/suggest_check.rs`, on invented files in a temporary folder, three years long unless a line says otherwise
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

### Task 10: Tax category

It comes after Task 4 and can start then; it has the last number so that the others keep theirs.

**Files:** Create `crates/core/src/suggest/category.rs` with unit tests inside. Modify `crates/core/src/suggest/mod.rs`, `crates/core/tests/suggest.rs`, `crates/cli/src/suggest_check.rs`, `crates/cli/tests/suggest_check.rs`.

**Interfaces, consumes:** `merchant_key`, `below`, `FilingRule`. **Produces:**
```rust
pub struct PastCategory<C> { pub id: String, pub text: String, pub category: C, pub own: bool }   // business charges only; one split between two categories is left out
pub struct CategorySuggestion<C> { pub category: C, pub chance: f64, pub answers: u32, pub total: u32, pub own_answers: u32, /* private: K g of this category, and K */ }
impl<C: Ord + Clone> Categories<C> {
    pub fn learn(list: &[C], past: impl IntoIterator<Item = PastCategory<C>>) -> Option<Categories<C>>;   // list: all his categories, also unused ones; None under 20 answers
    pub fn chances(&self, text: &str) -> Vec<(C, f64)>;                  // every category, likeliest first, ties in order of C; they add up to 1
    pub fn suggest(&self, text: &str) -> Option<CategorySuggestion<C>>;  // the likeliest; None when its chance is under 50%, or when the merchant has no answer at all, workbooks included
    pub fn answer(&mut self, id: &str, text: &str, category: C);         // as in `Suggester`; g and K unchanged
    pub fn undo(&mut self, id: &str);
}
impl<C> CategorySuggestion<C> { pub fn enough(&self, rule: &FilingRule) -> bool; }
```
The 50% and the 20 answers are cautious defaults, not measured ones.

The chance is `(answers in this category + K g) / (business answers + K)`: the chance of this category if the charge is business.
- `g`: every merchant gives each category its share of that merchant's answers; add 1 for every category in the list; divide by the sum.
- `K`: the value with the largest sum over merchants of `sum ln(K g + i) for i < answers in the category`, over all categories, minus `sum ln(K + i) for i < all answers`. Search 61 values evenly spaced in `ln K` from 0.02 to 50; then, starting with a step of one spacing and staying inside, move to the better neighbour, halving the step when neither is better, until it is below 1e-6.
- `enough`: the same test as for a side, with the business cutoff: the chance, `below(floor, answers + K g, total - answers + K (1 - g))`, answers in all, his own answers. A merchant with two different categories never passes, and nothing passes while the business side is off.
- One `Categories` serves all accounts of the business, on the assumption that a merchant's category does not depend on the account that paid. Task 9 checks it.
- A merchant he has never answered for gets no category, because the shares alone say too little. The learned rule and he himself decide there.

`suggest-check` takes a sixth column, the category of a business charge; it may be empty. Names are compared exactly, so they are matched across years before the file is made. The category block has its own least history: a year gets one when the earlier years hold at least 20 business charges with a category, also when that year is skipped for the percentage of business. A file from an account used only for the business therefore still gets its category figures. For each such year it prints: business charges with a category, how often the likeliest one was right, the same for always taking the most common category of the earlier years, both again for merchants already seen, the bands 50-70, 70-90 and 90-100% with the average shown and the share right, and how many passed `enough` and were wrong. Here every business charge counts as his own answer once it is scored, and a charge without a suggested category counts as not right. This is a report, with no pass mark.

- [ ] **Step 1: Write the failing tests**
```rust
two_categories_are_the_beta_count    // g = 0.5 and 0.5, K = 1: 4 of 7 = 0.5625, as `Prior { a: 0.5, b: 0.5 }`; within 1e-12
shares_by_hand                       // one merchant 3 Repairs and 1 Supplies, one merchant 2 Supplies, list Repairs, Supplies, Travel: g = 1.75/5, 2.25/5, 1/5
chances_add_up_to_one                // also for a new merchant and for one without a readable name
k_is_the_best_found                  // the sum at the fitted K is at least the sum at each of the 61 values
a_known_merchant_gets_its_category   // MARLOW HARDWARE 12 Repairs, TIDEWELL LINEN SUPPLY 12 Supplies: each its own, chance above 0.9
a_new_merchant_gets_none             // the same history, NOODLE LANTERN: None; after one own answer Repairs: Some(Repairs)
two_categories_never_enough          // MARLOW after own answers Repairs, Repairs, Repairs, Supplies: enough is false, also with cutoff 0.5
enough_needs_his_own_answers         // MARLOW from workbooks alone: false; after two own answers Repairs: true
undo_restores_the_category           // chances equal bit for bit before answer and after undo
too_few_answers_give_nothing         // 19 answers: None
categories_by_hand                   // CLI. Year 1: MARLOW HARDWARE 12 Repairs, TIDEWELL LINEN SUPPLY 10 Supplies, 25 CORNER BEAN CAFE personal. Year 2, one a day: MARLOW Repairs 3 times; TIDEWELL Supplies twice, then Repairs; NOODLE LANTERN Supplies twice. Likeliest right 6 of 8, most common 4 of 8; merchants already seen 6 of 7 and 4 of 7; passed `enough` 2, wrong 1
categories_without_personal_history  // CLI: three years of business charges only, with categories: each year after the first is named as skipped for the percentage, and its category block is still printed; exit 0
check_prints_categories              // CLI: a file with the sixth column prints the category block; without it the output is as before; no category name appears in output or log
```
- [ ] **Step 2:** `cargo test --locked -p harvest-core suggest` and `cargo test --locked -p harvest-cli --test suggest_check`. Expected: FAIL.
- [ ] **Step 3:** Implement. Use one generic store type for labels by id in `Suggester` and `Categories`; do not copy its code.
- [ ] **Step 4:** Run again, then the CI commands. Expected: PASS, every file at 95% or more.
- [ ] **Step 5:** Commit: `Suggest the tax category`.

---

## Settled while building

Where a task above leaves something open or can be read in two ways, this holds; a few entries add to it.

**Merchant names (Task 1).** A name word that contains a digit or is one character long is dropped, so a lone `&` goes. A typographic apostrophe is punctuation. `#0042` is a readable text. A text that still starts with a star after cleaning keeps its whole text as its name. Look-alike characters are not merged.

**Prior and weight (Tasks 2 and 10).** Where the answers cannot decide, the smallest numbers are taken, so that every system gives the same:
- no merchant has a second answer, and there are answers on both sides: `a : b` is business to personal, the smaller at 0.001, the larger at most 2. This takes the place of the search. On a very lopsided account of that kind the rare side can then file from the third or fourth answer on, his own two among them;
- no merchant has a second answer with a category: `K` is 0.02.

**Answers (Tasks 3 and 10).**
- His own answer outranks a workbook label, whatever the order of the rows. Among his own, and among workbook labels, the later row is the later answer.
- `undo` steps back through his own answers only. Below them stands the latest workbook label; without one the charge counts for nothing, and a merchant without any answer left is new again.
- The least history counts charges after this choice, those without a readable name included.
- `file_as` considers only the side he has answered.
- A category first seen in `answer` has a share of 0 until the next `learn`.

**Yearly check (Tasks 4 and 10).**
- Scoring business or personal learns once from the earlier years; no answers in between. "Answered both ways" means in the earlier years. A band includes its lower end. The bands are printed for both parts. The average to compare with covers all earlier charges.
- Replay: a charge that is filed gets no answer that year. "Corrected at once" adds his answer after a wrong filing. The two versions carry their own answers. The next year learns every label, also of charges that were filed, so the figures are those of a business whose books are completed every year.
- Categories are answered as the year goes on. "Already seen" means seen with a category, the same year included. "Most common" counts charges; of two as common, the first by name. A year with too few prints one line; a file without any category prints nothing about them. A blank category is none; names are compared exactly.
- Skipped and counted by reason: a repeated id (also of a line that was itself skipped), a line that is not UTF-8, a date that does not exist or is outside 1900 to 2999, and a line that still holds a carriage return. A byte order mark at the start is removed. Columns after the sixth are ignored.
- The log must be a new file; one that exists or cannot be written ends the command with code 2 before anything is read. Further fields: seconds to load the file, `needed` where a year is skipped, and `"lvl":"error"` on errors.
- The output ends with `years scored N`, which counts the percentage of business only.
- The file must leave out what Task 5 leaves out; the command cannot tell.

## Open decisions: ask again before Task 5 turns filing on

`docs/plan/PLAN.md`, G4, says a merchant auto-files only when the lower bound on precision is at least 90% (D21) over at least 150 checked rows and 40 merchants, or he said "always". The filing settings here do not meet that test. The classifier's owner deferred the choice on 2026-12-22 until there are better performance figures: change that sentence, or keep it and leave filing switched off until his own answers meet it. PLAN.md is unchanged. Tasks 1 to 4 file nothing, so they do not depend on the answer, and neither does Task 10. The learned rule, as the fallback, meets G4 before it files anything; until then it only suggests.

Also open: `PLAN.md` D21 and D22 give the app one certainty setting that starts at 90%. The cutoffs here start at 95%, as the classifier's owner chose. Before Task 5, the two have to become one setting or stay two. The open pull request for `W2-filing` Part B adds D23, "Suggestions only at first"; once it is on `main` it belongs to this decision too.

## Later tasks: each needs something that does not exist yet

These get exact steps once their prerequisite is on `main`; writing them now would mean guessing names.

### Task 5: Connect to the records
**Waits for:** filing answers and the ledger (`W2-filing` Parts B and C), the import of past workbooks, Tasks 9 and 10, and the open decisions above.
**Will do:** build one `Suggester` per account when the records load and after each import, call `answer` and `undo` with the charge's id as he works, and leave out transfers, refunds matched to their charge, pending rows and split charges. Also left out of learning and filing, as `W2-filing` sections 4 to 7 and `PLAN.md` section 4 require: checks, which each stand alone; money coming in; accounts and cards he has not said the use of, or said are only personal; a second cardholder without confirmed history; and other companies' accounts. Suggestions and automatic filings are worked out from the records and never stored, as `W2-filing` section 1 requires. The order is: his own answer, his "always", this model, the learned rule, a question to him. When `file_as` gives nothing, the learned rule is asked: it suggests, and files only once its side has passed G4. The record shows which of them decided. A business charge files only when its category has enough data too (Task 10); otherwise the category is suggested and the charge waits. An automatic filing is shown as automatic, with the percentage behind it, and is never passed back as a `Past`. When he corrects one, his correction is his own answer; the merchant is then answered both ways, so its other automatic filings go back to review. The filing settings are stored with his other settings and start at the defaults; switching a side off sends its automatic filings back to review.
**To settle when its steps are written:**
- *When the prior is fitted.* A ledger that is worked out must equal one opened afresh. A prior fitted only at start does not promise that: a restart could file or unfile a charge near the cutoff. Fitting it again after each answer would; time it first.
- *Workbook rows need the id of their charge.* `W2-filing` section 6 passes them as year, text, side and category, so his new answer could not replace the old label. The rows are to be read from the stored workbook, so the link to the charge is made there.
- *An account used only for the business* has no percentage of business: his answer about the account settles the side. The model still suggests the category there. Whether a category with enough data then files the charge by itself is open, together with G4.
- *A side he switched off* must not be filed by the fallback either.
- *Accepted suggestions* do not count as checked rows of G4 (`W2-filing` marks them `h:offered`).
- *Category names in past workbooks* may differ from year to year and from his list. They are matched to his list before they count.
- *Two merchants he joined* (`Join`) have to count as one here too. The name is worked out inside this module today; `learn`, `suggest` and `answer` need a way to be given it. Task 9 needs the same to compare the two names.
- *A charge that stops counting*, because it is split, matched, sent back or no longer business, cannot be taken out one at a time. Learning again after each change would settle this and when the prior is fitted; time it first.
- *Openings that name nobody*, such as `ZELLE PAYMENT TO` or `CHECKCARD`: `file::merchant` skips them and this module does not, so two payees behind one can share a name. Until they are skipped here too, this model never files a charge whose name begins with one, on any account.
**Must test:** undo gives the same percentages; a restart changes no filed charge; an automatic filing never raises an answer count; switching a side off leaves nothing filed on that side.

### Task 6: Show it on Needs review
**Waits for:** the approved screens (D11) and Task 5.
**Will do:** show the percentage above the proposed category, with the category's own percentage beside it, and the reason under "Why it is here". Where the model has no percentage or not enough data, the learned rule's suggestion is shown too, named as such. A merchant answered both ways also says "Often both. Check what was bought." A group of charges shows the average of its charges. The percentage never ticks a row by itself. Charges filed automatically appear in their own list, marked, with one-click undo. After he corrects one, he sees a short list of that merchant's other automatic filings that went back to review, with one button to keep them as they were; keeping them counts as his own answers. Settings has a switch and a cutoff for each side, and the other filing numbers.
**Must test:** labels read out by a screen reader; no percentage on accounts without enough history; the "How it works" page describes it.

### Task 7: Add item names from order history
**Waits for:** the order-history reader (W2) and the owner's export.
**Will do:** test item names as an extra input for merchants answered both ways, compared with and without them using Task 4 before turning it on. The method is not chosen yet.

### Task 8: Time it on the owner's PC
**Waits for:** an installable build (W4). Run Task 4's command there and record the time to learn, and time the same step inside the installed app when the records load.

### Task 9: Benchmark against the app's own filing rule
**Waits for:** `history::fits` (`W2-filing` Part C). **Comes before** Task 5 turns filing on.
**Will do:** add to Task 4's command a replay in which the model and that rule see the same charges and the same answers. It prints, for each side, how many each would file and how many were wrong; where both file, how often they agree; what only one of them files; and the order that is planned, the model first with the rule as the fallback. The same for the tax category. It also compares the two merchant names on the same charges, and counts, in totals only, the names that begin with an opening that names nobody. `suggest-check` and `harvest-cli effort` (`W2-filing` section 10) read files of different shape; one file should serve both, with a column for the account. If the figures speak against the planned order, the classifier's owner decides again.

## Success conditions

Approved one by one by the classifier's owner, 2026-12-23. None may be changed without a yes from the classifier's owner to that change.

1. In every held-out year, the mean squared error is lower than always showing the account's average over the earlier years.
2. In every held-out year, leaving out merchants answered both ways in the earlier years, the average chance of business is within 10 points of the share that was business.
3. Learning takes under 2 seconds on the owner's PC.
4. A charge is filed automatically only when the filing settings allow it. Every automatic filing is marked, can be undone, and never counts as one of his answers.

## Amendment 1 (2026-12-25)

Made after the maintainer's review of the six pull requests of Tasks 1 to 4 and 10. The text above stays as it was approved; where the two differ, this section holds. The success conditions and `docs/plan/PLAN.md` are unchanged. All five changes are built.

### What changes

1. **Automatic filing starts switched off.** `FilingRule::default()` has both sides off, so percentages are shown and nothing is filed. The settled numbers (95% for each side, 3 answers, 2 of his own, under 20% for a true rate below 90%) are `FilingRule::proposed()`, and that is the only place where they are written. They stay adjustable. `suggest-check` runs with them, so its figures say what filing would do once it is on.
2. **The caller names the merchant.** `learn`, `suggest`, `chances` and `answer` are given it and read no name out of a text. `None` is a charge without a merchant, such as a check or a line without a readable name: a merchant of its own, always "New merchant", never filed. `merchant_key` stays for `suggest-check` and Task 9. A label keeps the name it was given with, so the caller learns again after he has said that two shops are the same, and whenever it names its merchants anew.
3. **Each label says where it came from:** a workbook, his own answer, or a suggestion he accepted. An accepted suggestion counts towards the chance and the 3 answers in all, replaces a workbook label, and can be undone, as his own answer can. It does not count towards the 2 of his own, so nothing is filed on accepted suggestions alone. Once he has given those 2 himself, an accepted suggestion can be the answer that makes a merchant file. His latest answer on a charge is the one that counts, own or accepted.
4. **The reason names the side that the percentage names.** With a chance of 0.40 and one answer each way: "60% likely Personal", "Personal 1 of 2 times". Before, a tie always named Business. It can also be the side with fewer answers, when most merchants of the account are on it: "67% likely Personal", "Personal 0 of 1 times".
5. **A category never shows 100%.** `CategorySuggestion::label()` gives "83%", rounded and held to 99% as the percentage of business or personal is, without the category's name.

### Interfaces as built

```rust
pub enum Source { Workbook, Own, Accepted }
pub enum Given { Own, Accepted }                // how he answered in the app
pub struct Past { pub id: String, pub merchant: Option<String>, pub business: bool, pub source: Source }
pub struct PastCategory<C> { pub id: String, pub merchant: Option<String>, pub category: C, pub source: Source }

impl Default for FilingRule                     // both sides None, the rest as proposed
impl FilingRule { pub fn proposed() -> FilingRule; }    // Some(0.95), Some(0.95), 3, 2, 0.90, 0.20

impl Suggester {
    pub fn suggest(&self, merchant: Option<&str>) -> Suggestion;
    pub fn answer(&mut self, id: &str, merchant: Option<&str>, business: bool, given: Given);
}
impl<C: Ord + Clone> Categories<C> {
    pub fn chances(&self, merchant: Option<&str>) -> Vec<(C, f64)>;
    pub fn suggest(&self, merchant: Option<&str>) -> Option<CategorySuggestion<C>>;
    pub fn answer(&mut self, id: &str, merchant: Option<&str>, category: C, given: Given);
}
impl<C> CategorySuggestion<C> { pub fn label(&self) -> String; }
```

`learn` and `undo` keep their signatures.

### Where the text above no longer holds

| Part | Reads now as |
|---|---|
| Settled values, "Enough data to file a side" and the note under the table | "2 of them his own in the app" means answers he gave himself. Accepted suggestions count like workbook labels there: towards the 3, not the 2 |
| Settled values, "No readable name" | No merchant given by the caller |
| Task 3, interfaces and rules | The interfaces above. `text` is `merchant`, `own: bool` is `source`, and `reason_text` names the side of `label` |
| Task 3, tests | `a_tie_names_the_side_of_the_label` tests change 4. Tests of the filing numbers use `FilingRule::proposed()` |
| Task 4 | "The default filing settings" are `FilingRule::proposed()`. The command reads the merchant out of the description with `merchant_key` and passes it on; the answers that the replay gives as his are `Source::Own`, all other labels `Source::Workbook` |
| Task 10, interfaces | As above. Its test for enough data follows the business side, so it is off by default too |
| Task 3 and Settled while building, on whose answer counts and on undo | "His own answers" are his answers in the app, own and accepted |
| Task 5, "Two merchants he joined" | Settled by change 2: the caller gives both the one name and learns again |
| Task 5, "Accepted suggestions" | Still not checked rows of G4. New: they reach this module as `Source::Accepted` in `learn` and as `Given::Accepted` in `answer` |
| Task 6, automatic filings he keeps with one button | Still his own answers, as approved: `Given::Own` |

### Still open

- Whether the rule under Task 5 about names that begin with an opening such as `ZELLE PAYMENT TO` is still needed when the caller's own names tell the payees apart. It holds for names made with `merchant_key`.
- The two questions under "Open decisions": the test of G4, and one certainty setting or two. Filing is off until they are settled. D23 is on `main` now; filing that starts off agrees with it.
- Whether a reason such as "Personal 0 of 1 times" is shown as it is or worded differently.
