# W0-reader: read card statements from PDF, with proof

Wave W0. Spike S2 and the start of gate G1 (`docs/plan/PLAN.md` sections 3 to 7). Base commit: `27f44f1`.
Written and independently reviewed 2026-12-22. This file is public. Every example in it is invented.

## 1. Goal and terms
Given a card statement PDF with a text layer, `harvest-core` returns every line with the page and box it came from, or a named refusal. A statement is returned only when its lines reproduce each printed section total and the full balance equation. `harvest-cli read <path>` runs this over a file or folder and prints counts and pass or fail, nothing else.

The work lands as two changes, A first. **Part A** gets PDFium onto both systems and proves it loads. **Part B** adds the generator, rows, readers, proof and command.

- **Prototype:** the maintainer's private feasibility script. It gives the method and the label wording. The wording may appear in this repo. No bank name, person, account, amount, count or file name from that folder may appear in the repo, a commit message, a test name or a CI log.
- **Layouts**, named by shape and never by bank:
  - `two-date-card`: each line has two `MM/DD` dates (made, posted), an optional 17-character reference, a description and an amount. Credits end in `-`. A merchant code may be printed below the line. The closing date is printed.
  - `one-date-card`: each line has one `MM/DD` date (made), a description and an amount. Credits start with `-`. Opening and closing dates are printed.
  - `card-year-report`: a yearly report. Each line has two full dates, a description and an amount. It prints one total for everything and no balances.
- **Reader's list:** constant tables at the top of each reader file: column header words, labels and where each value sits, section headings with their `Kind`, end labels, sub-headings, fixed rows, statement terms, band offsets. Everything a reader knows about its layout is there.

Tests come first in both parts. Write the tests with stubs that return an error, run them, and record that each fails on an assertion, not on a compile error.

## 2. Part A: PDFium on both systems
### 2.1 Files
| File | Content |
|---|---|
| `crates/core/Cargo.toml`, `Cargo.lock` | add `pdfium-render = { version = "=0.9.8", default-features = false, features = ["pdfium_8179", "thread_safe"] }`. On a merge conflict in `Cargo.lock`, let Cargo regenerate it |
| `crates/core/pdfium.lock` | the pins, and the only place they are written |
| `crates/core/src/lib.rs`, `src/pdf.rs`, `tests/pdf.rs` | `pub mod pdf;`, the engine, its tests |
| `tools/fetch_pdfium.py`, `tools/test_fetch_pdfium.py` | get and check PDFium; standard library only |
| `.gitignore`, `.github/workflows/ci.yml` | add `/vendor/`; section 2.5 |

### 2.2 Source and pins
Load the prebuilt shared library from `bblanchon/pdfium-binaries`, release `chromium/8179`, through `pdfium-render` 0.9.8. Build 8179 is the newest PDFium interface that crate version binds to. `pdfium.lock` has one line per system, five fields separated by one space: target, URL, archive SHA-256, member, library SHA-256. Readers of the file accept both line endings.

| | Windows x64 | macOS arm64 |
|---|---|---|
| target | `x86_64-pc-windows-msvc` | `aarch64-apple-darwin` |
| archive | `pdfium-win-x64.tgz` | `pdfium-mac-arm64.tgz` |
| archive SHA-256 | `836a77c9053f624839c66010cddea7b675628a36b8831d2330178bb169d241b6` | `44b7c6f55dd33454d0909728bd0adf6c86a8e141b36f07a6b6f50e228e1dfb46` |
| member | `bin/pdfium.dll` | `lib/libpdfium.dylib` |
| library SHA-256 | `b9324fe77556753e24443b8ff1d03b39a3aa01ccd6e56e7debb82922438e8965` | `fa68216ccec6dbdd3b9f46d7a8c921ebfdf942dd542c8f816738b87fcd0018b8` |

URL: `https://github.com/bblanchon/pdfium-binaries/releases/download/chromium%2F8179/<archive>`. Checked 2026-12-22: both archives were downloaded and hashed twice, and `gh attestation verify <archive> --repo bblanchon/pdfium-binaries` succeeded for both. The macOS library needs macOS 13 or later. Changing a pin needs that attestation command, both hash pairs, and a green run on both systems.

### 2.3 Behaviours
**Fetch.** `fetch_pdfium.py [--target T]`; the default target is this machine's. It makes a temporary folder inside `vendor/`, downloads there, checks the archive hash before opening the archive, reads only the named member, `LICENSE` and `licenses/*`, regular files only (never `extractall`), checks the library hash, then moves the result to `vendor/pdfium/<target>/`. The library keeps its file name: `vendor/pdfium/x86_64-pc-windows-msvc/pdfium.dll` or `vendor/pdfium/aarch64-apple-darwin/libpdfium.dylib`. A correct file already there means no network use. Any failure removes the temporary folder and exits 1. The work is in `fetch(lock_text, target, vendor_dir)`, so tests can pass their own lock.

**Load.** `Engine::load` makes the path absolute, hashes that file, compares it with the lock compiled in by `include_str!`, and gives the loader the same absolute path. It never searches system folders. PDFium binds once per process: keep the handle in a `OnceLock` and guard the first load with a `Mutex`. Every call checks its file's hash, even when the handle exists. `build.rs` never uses the network.

```rust
// pdf.rs, Part A
pub struct Engine { /* private */ }
pub enum EngineError { Missing, WrongHash, UnsupportedSystem, Load }
pub enum PdfError { Damaged, Locked, TooLarge }                       // Part B adds NoText, HiddenText
impl Engine {
    pub fn load(library: &Path) -> Result<Engine, EngineError>;       // load_pinned with the real lock and this target
    pub fn page_count(&self, pdf: &[u8]) -> Result<usize, PdfError>;  // over 500 pages is TooLarge
}
fn pinned_hash<'a>(lock: &'a str, target: &str) -> Result<&'a str, EngineError>;   // library SHA-256; no such line: UnsupportedSystem
fn load_pinned(library: &Path, lock: &str, target: &str) -> Result<Engine, EngineError>;
```
PDFium's password error is `Locked`; any other failure to open is `Damaged`. `EngineError` and `PdfError` display fixed text only; `Missing` names the fetch command.

### 2.4 Tests
Tests that need the library take `HARVEST_PDFIUM`, else `vendor/pdfium/<target>/`. If it is missing they fail with the fetch command; they never skip.

| Test | Expect |
|---|---|
| `opens_a_tiny_pdf` | a one-page PDF built as bytes inside the test opens and has 1 page. This is the proof that the library loads |
| `altered_library_is_never_loaded`, `missing_library_says_so` | a copy with one byte changed gives `WrongHash`; no file gives `Missing` |
| `relative_path_loads_the_file_that_was_hashed` | a path relative to the current folder loads |
| `two_threads_read_at_once` | same results as one thread |
| `damaged_locked_and_oversized_files_are_refused` | first 100 bytes: `Damaged`; locked file: `Locked`; 501 empty pages: `TooLarge` |
| `unknown_system_is_refused`, `file_that_cannot_load_is_refused` | unit tests in `pdf.rs` through `pinned_hash` and `load_pinned` with an invented lock: `UnsupportedSystem`; a text file whose hash matches gives `Load`. No unit test in `src/` loads the real library, because the handle is shared by the whole process |
| `tools/test_fetch_pdfium.py` (local server, target passed in) | wrong archive hash, wrong library hash, missing member, cut download: failure, nothing left in `vendor/`. Correct file present: no request |

The locked file: put `/Encrypt <</Filter/Standard/V 1/R 2/Length 40/P -4/O(<32 letters A>)/U(<32 letters A>)>>` after `/Root 1 0 R` in the tiny PDF's trailer. PDFium 8179 answers that with its password error (tried 2026-12-22).

### 2.5 Continuous integration
The `core` job becomes this. In the `privacy` job add `- run: python3 tools/test_fetch_pdfium.py`. CI never sees real documents and needs no secret.
```yaml
  core:
    strategy:
      fail-fast: false
      matrix: { include: [{ os: windows-latest, python: python }, { os: macos-latest, python: python3 }] }
    runs-on: ${{ matrix.os }}
    steps:
      - uses: actions/checkout@v4
      - run: rustup toolchain install stable --profile minimal --component clippy --component llvm-tools-preview && rustup default stable
      - uses: actions/cache@v4
        with:
          path: |
            ~/.cargo/registry
            ~/.cargo/bin/cargo-llvm-cov*
            ~/.cargo/.crates.toml
            ~/.cargo/.crates2.json
            target
            vendor/pdfium
          key: ${{ matrix.os }}-llvm-cov-0.9.4-${{ hashFiles('Cargo.lock', 'crates/core/pdfium.lock') }}
      - run: ${{ matrix.python }} tools/fetch_pdfium.py
      - run: cargo install cargo-llvm-cov --version 0.9.4 --locked
      - run: cargo clippy --locked -p harvest-core --all-targets -- -D warnings
      - run: cargo test --locked -p harvest-core
      - run: cargo llvm-cov --locked -p harvest-core --ignore-filename-regex 'core.src.(graph|journal|money)\.rs' --fail-under-lines 95 --fail-under-file-lines 95
```

### 2.6 Part A is done when
The CI run passes on both systems, and on the maintainer's Mac these pass: `python3 tools/fetch_pdfium.py`, `python3 tools/test_fetch_pdfium.py`, the clippy, test and coverage commands above, and `python3 tools/privacy_guard.py --all --require-denylist`. Stop and ask if a pinned hash no longer matches or the Windows library does not load.

## 3. Part B: files and interfaces
| File | Content |
|---|---|
| `Cargo.toml`, `Cargo.lock` | add members `crates/synth`, `crates/cli`. Name packages in every cargo command, because another task sets `default-members` |
| `crates/core/Cargo.toml`, `src/lib.rs` | dev-dependency `harvest-synth`; `pub mod rows; pub mod read;` |
| `crates/core/src/pdf.rs`, `src/rows.rs` | bytes to characters with boxes; characters to words and rows |
| `crates/core/src/read/` `mod.rs`, `prove.rs`, `dates.rs` | contract and layout choice; the checks; `Date`, period and year rule |
| `crates/core/src/read/` `two_date_card.rs`, `one_date_card.rs`, `card_year_report.rs` | one reader each |
| `crates/core/tests/` `pdf.rs`, `rows.rs`, `read.rs` | section 5, with the `prove` tests as unit tests in `prove.rs` |
| `crates/synth/` | `harvest-synth`: library and `synth` binary. No dependencies, and never on `harvest-core`, so its totals are an independent check |
| `crates/cli/` | package and binary `harvest-cli` (the app's binary is `harvest`); `tests/read.rs` |
| `fixtures/synthetic/`, `.gitattributes` | generated files; `fixtures/synthetic/** -text`, so a Windows checkout does not change bytes |
| `.github/workflows/ci.yml` | the three cargo commands become those of section 5.4 |

```rust
// pdf.rs, Part B
impl Engine { pub fn pages(&self, pdf: &[u8]) -> Result<Vec<Page>, PdfError>; }
pub struct Page { pub number: u32, pub width: i32, pub height: i32, pub glyphs: Vec<Glyph> }
pub struct Glyph { pub ch: char, pub region: Region, pub baseline: i32, pub upright: bool }

// rows.rs
/// Hundredths of a point on the page as shown: origin top left, y down, after rotation and crop.
pub struct Region { pub page: u32, pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }
pub struct Traced<T> { pub value: T, pub text: String, pub region: Region }   // text: the characters as printed
pub struct Word { pub text: String, pub region: Region }
pub struct Row { pub words: Vec<Word>, pub region: Region }
pub fn rows(page: &Page) -> Vec<Row>;

// read/mod.rs
pub trait Layout: Sync {
    fn id(&self) -> &'static str;
    fn rules(&self) -> Rules;
    fn recognises(&self, pages: &[Vec<Row>]) -> bool;
    fn read(&self, pages: &[Vec<Row>]) -> Result<Draft, Refusal>;
}
pub struct Rules { pub proof: Proof, pub required: &'static [Label], pub signed_totals: bool }
pub enum Proof { Balanced, TotalOnly }
pub enum Kind { Purchase, CashAdvance, BalanceTransfer, Fee, Interest, Payment, Credit, PaymentOrCredit }
pub enum Label { PreviousBalance, NewBalance, Opening, Closing, Account, Total(Kind), ReportTotal }
pub struct Date { pub year: i32, pub month: u8, pub day: u8 }   // in read/dates.rs
pub struct Line { pub kind: Kind, pub made: Option<Traced<Date>>, pub posted: Option<Traced<Date>>,
    pub description: Vec<Traced<String>>, pub amount: Traced<Money>, pub reference: Option<Traced<String>>,
    pub merchant_code: Option<Traced<String>>, pub card: Option<Traced<String>> }
pub struct Draft { pub lines: Vec<Line>, pub totals: Vec<(Kind, Traced<Money>)>, pub report_total: Option<Traced<Money>>,
    pub previous: Option<Traced<Money>>, pub new: Option<Traced<Money>>, pub opening: Option<Traced<Date>>,
    pub closing: Option<Traced<Date>>, pub account: Option<Traced<String>> }
pub enum Refusal { UnknownLayout, AmbiguousLayout, MissingLabel(Label), LabelConflict(Label), BadDate(Region),
    DateOutsidePeriod(Region), BadAmount(Region), UnreadRow(Region), SectionTotal(Kind), Total, Balance, Overflow }
impl Refusal { pub fn name(&self) -> &'static str; }          // lower case with hyphens: "missing-label"
pub fn read(pages: &[Page]) -> Result<Reading, Refusal>;
// read/prove.rs: the only maker of a Reading
pub fn prove(layout: &'static str, rules: &Rules, draft: Draft) -> Result<Reading, Refusal>;
```
`Reading` has private fields and read-only getters: `layout`, `proof`, `period` (two `Date`s), and the fields of `Draft`. `Refusal` displays fixed text only. `Debug` on types that hold document text prints lengths, not text.

## 4. Part B: behaviours
**Characters.** Skip characters PDFium made itself (`is_generated`). Use the loose box and the origin. PDFium reports unrotated user space. With the page's bounding box `l b r t` and a point `x y`, the shown position is `(x-l, t-y)` at `/Rotate` 0, `(y-b, x-l)` at 90, `(r-x, y-b)` at 180 and `(t-y, r-x)` at 270. A character is upright when `angle_degrees` plus the page rotation is a multiple of 360.
- A character or page box, or an origin, beyond 10,000,000 hundredths of a point in any coordinate refuses the file as `Damaged`, before the value is converted to hundredths.
- PDFium returns U+0002 for a hyphen it takes as a line break; read it as `-`.
- Where PDFium has no Unicode mapping it guesses; replace that character with U+FFFD, so a date, amount or label holding one is refused. **In `pdfium-render` 0.9.8 `has_unicode_map_error()` returns the opposite of its name:** `Ok(false)` means there is an error (tried 2026-12-22). Use it inverted, in one place, with a comment.
- A character is hidden if its render mode is 3 or 7, if its box lies outside the page as shown, or if an image painted after it covers the middle of its box. Walk page objects in order, going into form objects in place; each text object is given its step as its fill colour, in memory only, so each character says which object drew it in one pass (`chars_for_object` scans the whole page for every object). A character whose object the walk did not meet is `Damaged`. Only pages that hold an image need this walk, and a page with more than 50 million pairs of image and character is `TooLarge`. If a page has hidden text that holds a digit or an unmapped character, and no visible text, refuse with `HiddenText`: that is another program's OCR, which may never enter a total on its own. Otherwise drop the hidden characters. (Some statements lay an image over the printed notes on the back of a page; those hold no digit.) A file with no text is `NoText`. Over 2 million characters is `TooLarge`.

**Rows.** Never rely on the order PDFium returns. Group upright characters by baseline, with a tolerance of 0.3 of the median character height. Sort by left edge. Start a new word at a real space or a gap over 0.15 of the character height (measured on real statements: gaps inside words stay under 0.12 and gaps between words start near 0.16). Text that is not upright forms no row. Join a lone `$` to the number after it. Join a lone `-` to the number beside it when the gap is under one character height; with a number on both sides, join neither. When parsing money, read U+2212 as `-`; `text` keeps the original.

**Choosing a layout.** A layout is recognised by its column header and any two of the labels it lists for this, so one missing label does not hide it. Exactly one layout must match. None is `UnknownLayout`; two or more is `AmbiguousLayout`. After a match, any problem is a refusal, never "unknown"; a reader returns the first one in page and row order.

**Labels.** The list says whether a value sits to the right on the same row or on the row below. Take the nearest value there, before any other label. If the first number after a money label, dates aside, is a rate or a plain number, the row is a table or running text, not the label's value, and is passed over. No value is `MissingLabel`; one that does not parse is `BadAmount` or `BadDate`. A label printed twice with different values is `LabelConflict`. The account ending is the first group of exactly four digits after the masked groups; a number printed in full as four groups of four gives its last group. Anything else there, or another word of digits directly after it, is `BadAmount`.

**Columns.** Take the bands from each column header row. A word belongs to a column by position, not by pattern: its left edge decides for dates, reference and description. The amount band starts 40 pt left of its header word and reaches one character height past that word's right edge, so a hanging minus is inside it; a word with any part in the band is in it. A reader may set other offsets in its list; the one-date layout prints its description heading centred, so that column starts 80 pt left of its heading. In the reference column only a 17-character code is a reference; anything else there begins the description. A listed mark (`&`) before the description is dropped. On a line, the amount band must hold exactly one money value and nothing else; otherwise `BadAmount`.

**Nothing left behind.** Each column header row opens an activity area, which runs to the first end label on the reader's list, or to the last row of the page. Inside it, every row that holds a date or a money value in any column must be a line, a continuation, a printed total or a fixed row on the reader's list; otherwise it is `UnreadRow`. A row is a total or a fixed row because of its label, never because its amount equals one. Outside every area, and on a page with no column header, a row that holds both a date in the layout's line format and an amount is `UnreadRow`, unless it carries a label on the reader's list. An amount there is a money value, or a word shaped like one that does not parse: it holds a digit, no `%` or `/`, and after its last point or comma two letters or digits followed by at most two characters that are not digits. A date with plain text or a plain number is passed over. Zero amounts count like any other. A date with no readable amount is `BadAmount`.

**Section totals.** Where a layout prints a total under each block of lines (`Total`), that row must equal the signed sum of the lines since the last such row, leaving out fees and interest, or the statement is refused with `Total`. This is one more check beside those in **Proof**.

**Tables set aside.** A table that is not part of the balance (`SHOP WITH POINTS ACTIVITY`: purchases paid with points) is listed by its heading. It runs to the next end label, listed section heading or column header of the layout (its own headings, such as `RETURNS AND OTHER CREDITS`, are not listed), or else to the last row of the page; that row and those after it are read as usual. The table may print its own column header, which the list tells apart (`Rewards`) and which does not end it. Its rows are not lines. Each one that looks like a line must have a third number right of the amount (the points) and is kept in `Draft::set_aside`, so the app can show it and nothing is dropped in silence; one without it is `UnreadRow`.

**End of a page.** Some labels close the activity area only for that page (`(continued on next page)`, the payment slip, the next page's heading). The last line may go on below the next page's header, and so may its merchant-code row.

**Lines without a date.** An undated row with an amount is a line only under a fees or interest heading; its dates are `None`. Anywhere else it is `UnreadRow`.

**Descriptions.** A row with nothing in the date and amount bands, inside the description band and within two line heights of the row above, continues that line if it starts within 2 pt of the left edge of the description above it (25 pt on the one-date layout, which indents order numbers and exchange rates). Each printed row stays a separate `Traced<String>`. After a page break, such rows directly below the new column header continue the last line; compare left edges from the description header word. Page headers and footers never continue a line. The merchant-code row (`MCC:`, four digits, and optionally `MERCHANT ZIP:` and what follows) fills `merchant_code` and is not description. A row holding `Card number:` names the card in its last word, whatever name stands before it, inside an activity area or outside one; where it changes the card outside one, nothing below continues the line above. A sub-heading on the list (card ending, section continued) is never a continuation. If it names a card, that ending goes in `card` on each line below it until the next one, and it does not conflict with `Account`.

**Dates.** A printed `MM/DD` takes the closing year, or the year before when its month is later than the closing month. A date that does not exist is `BadDate`, February 29 included. Where only the closing date is printed, the period starts 45 days before it. A posting date must lie inside the period, both ends included. The date a purchase was made may fall up to 60 days before the period starts, never after it ends. The one-date layout's single date follows this rule. Otherwise `DateOutsidePeriod`. The private run settles the 60 days. The yearly report prints its calendar year in its title. A line belongs to it if either date lies in that year; the date made may fall up to 60 days before it, and the posting date up to 60 days after it. If the title has no year, the year of the first line is used; with no lines either, it is `MissingLabel(Closing)`. `prove` checks the period.

**Signs and kinds.** Amounts keep their printed sign. A positive amount increases what is owed; a payment or credit is negative; a returned payment is positive. Kind comes from the printed section heading, which carries over to the next page. Without headings it comes from the sign and the list's statement terms: a payment term gives `Payment` with either sign; on the two-date layout a negative line before the first card's heading is also `Payment`, because account payments are printed there; any other negative amount is `Credit`; a fee or interest term gives `Fee` or `Interest`; the rest is `Purchase`. If a layout prints one heading or one total for payments and credits together, every such line is `PaymentOrCredit`; telling them apart is later work. No merchant name is ever used. A wrong kind is refused only where each kind has its own printed total; two wrong kinds with equal amounts can still cancel. On the yearly report a negative amount is `PaymentOrCredit` and the rest `Purchase`; kinds there are unproven, which is part of what `TotalOnly` means.

**Proof.** `prove` runs these in order and returns the first failure, going through labels and kinds in the order they are declared. All sums use `Money::checked_add`; overflow is `Overflow`. No absolute values, no tolerance, no rounding, no retry with looser rules.
1. Every label in `Rules::required` is present; otherwise `MissingLabel`, even when no such line was found. Cards always require previous balance, new balance, closing date, account ending and each total the layout always prints (the two-date layout prints a payments total only when there was a payment); `one-date-card` also requires the opening date. The report requires only `ReportTotal`.
2. Every date passes the date rules.
3. Totals of `Payment`, `Credit` and `PaymentOrCredit` keep their printed sign if `signed_totals` is true; if the layout prints none, flip it. For each kind, the signed sum of its lines equals its total; otherwise `SectionTotal`. A kind with lines but no total is `MissingLabel(Total(kind))`. An absent total counts as zero only when that kind has no lines.
4. Previous balance + the signed sum of the totals = new balance, and previous balance + the signed sum of all lines = new balance; otherwise `Balance`.
5. The yearly report replaces 3 and 4: the signed sum of all lines equals `report_total`; otherwise `Total`. It is marked `Proof::TotalOnly` and never counts as a statement that balanced.

**Command.** `harvest-cli read <path> [--pdfium <library>]`. The library comes from `--pdfium`, then `HARVEST_PDFIUM`, then a file beside the program, then (debug builds) `vendor/pdfium/<target>/`. The first source that is set is the only one tried; if it is missing or altered, exit 2. A folder is walked without following links; links are not counted. A path or entry that is not a regular file or folder counts as unreadable without being opened. Only the first 1,024 bytes are read to test for a PDF; a PDF over 200 MB (200 × 1024 × 1024 bytes) is `unreadable` and is not read further, and any other file is hashed in pieces. A PDF is recognised by `%PDF-` in its first 1,024 bytes, not by extension. The second copy of a file with the same SHA-256 is `repeated` and not read. Output is this fixed list, one `name number` per line, zeros included, then the result:
```
files, repeated, not-pdf, unreadable, not-recognised, statements-passed, reports-passed, refused, lines
refused-<reason>        (only reasons that occurred)
result pass | result fail
```
- `<reason>` is `Refusal::name`. Every `PdfError` counts as `unreadable`, `UnknownLayout` as `not-recognised`, every other refusal as `refused`. A file or folder that cannot be opened counts in `files` and `unreadable`. `lines` counts lines of passed files. The counts from `repeated` to `refused` add up to `files`.
- `pass` needs at least one passed statement or report, and zero `refused`, `unreadable` and `not-recognised`. Exit 0 for pass, 1 for fail, 2 when it could not run (bad arguments or path, missing or altered library).
- The command silences the default panic message and reads each file inside `catch_unwind`. A file that panics counts as `refused` with the reason line `refused-internal`, and the run goes on. Reader code never slices text by byte position. In debug builds only, a file whose text holds the value of `HARVEST_TEST_PANIC` panics with its first row's text as the message.
- No file name, path, date, amount, account or text goes to stdout or stderr, errors included.

## 5. Part B: generator, tests and completion
### 5.1 Generator
Deterministic: SplitMix64 written in the crate, whole cents, positions in whole hundredths of a point, no clock, no system fonts. The same `Plan` gives the same bytes on both systems.
```rust
pub enum Shape { TwoDateCard, OneDateCard, CardYearReport }
pub enum Printed { PreviousBalance, NewBalance, Closing, Account, Total }   // Total: purchases on a card, the one total on the report
pub enum Hiding { Invisible, ClipOnly, OutsidePage, UnderImage }
pub enum Trait { YearTurn, LeapDay, Wrapped, WrapAcrossPages, FeeNoReference, UndatedFee, Interest, Credits, ReturnedPayment,
    RepeatedCharge, NoActivity, CreditBalance, MerchantCode, CardHeading, SplitRuns, Overprint, SideText, Rotated(u16), CropBox,
    OutOfOrderText, HangingMinus, MinusSign, SpacedDollar, LineEndHyphen, HiddenCopy, BackgroundImage, SeveralCards, NoPayment,
    SeveralPayments, AccountAdjustment, CodeAcrossPages, Tight, Tracked, OrderNumber, ExchangeRate, Mark, Points, NotesPage, YearEnds, PointsAbove, CardAbove }
pub enum Flaw { LineOffByCent(usize), LineDropped(usize), SectionTotalWrong, NewBalanceWrong, MinusMissing, KindSwapped,
    DateEarly, DateLate, BadDate, AmountUnreadable, AmountTwice, GuessedCharacter, StrayAmount, PageWithoutHeader,
    LabelMissing(Printed), LabelConflict(Printed), HiddenText(Hiding), NoText, Truncated, TwoLayouts, UnknownLayout,
    BlockTotalWrong, NeitherYear, HiddenNotes, NumberAfterAccount }
pub struct Plan { pub shape: Shape, pub seed: u64, pub closing: (i32, u8, u8), pub lines: usize, pub flaws: Vec<Flaw>, pub traits: Vec<Trait> }
pub struct Drawn<T> { pub value: T, pub text: String, pub page: u32, pub area: [i32; 4] }   // left, top, right, bottom, as in Region
pub struct TruthLine { pub kind: &'static str, pub made: Option<Drawn<(i32, u8, u8)>>, pub posted: Option<Drawn<(i32, u8, u8)>>,
    pub description: Vec<Drawn<String>>, pub cents: Drawn<i64>, pub reference: Option<Drawn<String>>,
    pub merchant_code: Option<Drawn<String>>, pub card: Option<Drawn<String>> }           // kind: the name of a Kind
pub struct Truth { pub lines: Vec<TruthLine>, pub totals: Vec<(&'static str, Drawn<i64>)>, pub report_total: Option<Drawn<i64>>,
    pub previous: Option<Drawn<i64>>, pub new: Option<Drawn<i64>>, pub period: [(i32, u8, u8); 2], pub account: Option<Drawn<String>>,
    pub set_aside: Vec<Drawn<String>> }   // the rows of the points table; a value printed twice points at its first place
pub struct Made { pub pdf: Vec<u8>, pub truth: Truth }   // truth: the statement before any flaw
pub fn fits(shape: Shape, flaw: &Flaw) -> bool;
pub fn make(plan: &Plan) -> Made;                        // panics on a flaw that does not fit
```
- PDFs use Helvetica with a `/Widths` table, right-aligned amounts and uncompressed streams, so the privacy guard can read them. Every page says `SYNTHETIC - INVENTED DATA`. The unusual minus signs come from a second font whose `/Differences` names code 45 `/minus` (U+2212) or `/g45x` (no mapping).
- Label wording, which totals exist and whether they carry signs match the reader's list, typed again by hand. Merchants, people, account endings, amounts and positions are invented. No bank name is used.
- Each shape is drawn as its layout is printed. `two-date-card`: account block top right; summary with credit limits beside it; account lines and their `Total`, then each card under its heading with its own `Total`, both leaving out fees and finance charges; a payment slip at the foot of page one; the finance charge rate table. `one-date-card`: two-row column header with a centred description heading; section headings; fee and interest period totals under their sections; year-to-date and rate rows; a footer with `Statement Date:` on each page. `card-year-report`: a title on every page, category amounts and the one total on page one, then each category under its own column header with its `Total`.
- Committed set, written by `cargo run -p harvest-synth -- fixtures/synthetic`: for each card shape `<shape>-ordinary.pdf` and `<shape>-year-turn.pdf` (three pages: wraps, credits, a fee with no reference, a repeated charge; on the two-date card three cards and merchant codes), and `card-year-report-ordinary.pdf`. In these, every value is drawn as one literal string, never split, kerned or in hex. Flawed files are made in memory and never committed.

### 5.2 Tests
"Same as plain" means equal to the same plan without the trait, apart from regions and `text`.

| Test | Expect |
|---|---|
| `each_shape_reads_back_exactly` (3 shapes, 50 seeds) | lines, kinds, dates, amounts, descriptions, references, merchant codes, account ending, totals and balances equal `Truth` |
| `every_value_points_at_where_it_was_drawn` | each region is within 2 pt of the drawn box; the characters inside it, spaces ignored, give `text` |
| `committed_files_are_what_the_generator_makes` | byte equal on both systems |
| `committed_values_are_single_literal_strings` | each `text` in `Truth` appears as `(text) Tj` in the file |
| `year_turn_dates_go_to_the_right_year`, `leap_day_is_read_only_in_a_leap_year` | December lines on a January statement get the earlier year; February 29 is read in 2024 and `BadDate` in 2025 |
| `period_without_an_opening_date_is_45_days` | `two-date-card`: posted 45 days before closing is read; 46 is `DateOutsidePeriod` |
| `a_date_almost_a_year_old_is_refused` | closing January 20, made `02/01`: `DateOutsidePeriod`; made 60 days before the period starts is read, 61 is not |
| `credits_and_payments_reduce_the_balance`, `returned_payment_raises_the_balance` | previous 100.00 and a returned payment of 50.00 give 150.00, and pass |
| `hanging_minus_minus_sign_and_spaced_dollar_read_the_same` | same as plain: minus 3 pt from its number, U+2212, lone `$` |
| `fee_without_reference_is_a_fee`, `undated_fee_is_a_line` | `reference` is `None`; dates are `None` |
| `wrapped_description_keeps_its_rows`, `wrap_across_pages_joins`, `hyphen_at_line_end_is_kept` | two traced rows; second on the next page; ends in `-` |
| `merchant_code_is_not_description`, `a_merchant_code_over_a_page_break_stays_with_its_line` | `two-date-card` only: the code is in its field, `MERCHANT ZIP:` in none; also from the next page |
| `card_heading_is_not_description` | two-date account lines have no `card`, every other line one; on the other shapes the purchase above the heading keeps one row and later lines carry `card` |
| `several_cards_have_their_own_totals_and_endings`, `block_totals_leave_out_fees_and_finance_charges` | three endings; the account `Total` is the payments alone |
| `no_one_and_several_payments_read`, `a_negative_account_line_is_a_payment` | no payment row, `Payment received on`, `Total payments received`; a negative account line before the first card is `Payment` |
| `a_rate_table_is_not_a_total` | rows that repeat label words with a rate are passed over |
| `text_set_apart_by_position_reads_the_same` | same as plain: no space characters and a gap 0.2 of the height between words; 0.11 between letters |
| `order_numbers_and_exchange_rates_continue_their_line`, `a_mark_before_the_description_is_dropped` | indented rows join their line, also over a page break; `&` is in no field |
| `a_points_table_is_set_aside_and_hides_nothing_after_it` | its dated money rows are in `set_aside`; lines on later pages are read; a changed amount in it changes nothing else |
| `a_points_table_ends_at_a_section_heading` | a table above the purchases: the lines below it on the same page are read |
| `a_card_heading_above_the_column_header_names_the_lines_below` | two-date: each further card starts a page, its heading above the column header |
| `notes_under_an_image_are_an_empty_page` | same as plain |
| `report_lines_may_cross_either_year_end` | made in December before, or posted in January after: read |
| `repeated_identical_charges_are_all_kept`, `overprinted_bold_is_one_charge` | equal lines with different regions; one line (copy 0.3 pt to the right, whole and in two runs) |
| `odd_pages_read_the_same` | same as plain: split runs, out of order, cropped, 90, 180 and 270 degrees, image behind the text |
| `hidden_copy_is_dropped`, `side_text_is_not_a_line` | same as plain |
| `no_activity_and_credit_balance_pass` | zero lines passes when the balances agree |
| `each_flaw_is_refused_by_name` (every flaw, every shape it fits) | the exact error in 5.3; never a `Reading` |
| `one_cent_off_anywhere_is_refused`, `any_dropped_line_is_refused` | each index in turn |
| `empty_page_then_activity_without_a_header_is_refused` | `NoActivity` with `PageWithoutHeader`, balances equal: `UnreadRow` |
| `report_is_never_balanced` | `Proof::TotalOnly` |
| `report_without_a_range_uses_the_year_of_its_first_line` | a title with no year: the period is the first line's year; with no lines, `MissingLabel(Closing)` |
| `broken_files_never_give_a_wrong_reading` | 1,000 seeded cuts and byte flips: no panic; a `Reading` is allowed only if its amounts and kinds equal `Truth` |
| `prove.rs`: `lost_minus_is_refused`, `swapped_kinds_are_refused`, `unsigned_totals_are_flipped`, `combined_total_is_one_kind`, `required_total_is_missed_without_lines`, `sums_that_overflow_are_refused` | hand-built drafts, with signed and with unsigned totals, so each rule is tested whatever the real layouts print |
| `prints_only_the_fixed_lines` | every line matches `^[a-z-]+ \d+$` or `^result (pass\|fail)$` |
| `leaks_nothing` | marker strings in file names, folder and text appear in neither stream, for pass, fail, exit 2 and a file that panics |
| `counts_and_exit_codes` | mixed folder with repeated, unknown, locked, non-PDF and link; empty folder; one good file with one locked file is `fail`; counts add up; a panic gives `refused-internal` and the next file is still read |

### 5.3 Flaws
"Same name" means the error named like the flaw. A dash means the flaw does not fit.

| Flaw | What is drawn | Cards | Report |
|---|---|---|---|
| `LineOffByCent(i)`, `LineDropped(i)` | line `i` one cent higher, or missing | `one-date-card`, and a two-date fee or finance charge: `SectionTotal` of its kind; any other two-date line: `Total` | `Total` |
| `SectionTotalWrong` | summary purchases total, or report total, one cent higher | `SectionTotal(Purchase)` | `Total` |
| `BlockTotalWrong` | the first `Total` under a block of lines one cent higher | `two-date-card`: `Total`; - on `one-date-card` | `Total` |
| `NewBalanceWrong` | one cent higher | `Balance` | - |
| `MinusMissing` | negative lines, block totals, and negative summary totals of payments and credits, without the minus; the report total stays right | `Balance`; `two-date-card`: `Total` when a card has a credit, else `SectionTotal(Payment)` | `Total` |
| `KindSwapped` | a payment under the credits heading | - unless both have a heading and a total | - |
| `DateEarly`, `DateLate` | one day outside what is allowed; use closing day 20 | `DateOutsidePeriod` | same |
| `NeitherYear` | made in December before and posted in January after | - | `DateOutsidePeriod` |
| `BadDate`; `AmountUnreadable` | `02/30`; letter O for a zero | `BadDate`; `BadAmount` | same |
| `AmountTwice`; `GuessedCharacter` | two values in the amount band; a minus with no mapping | `BadAmount` | same |
| `StrayAmount` | an undated amount among the purchases | `UnreadRow` | same |
| `PageWithoutHeader` | a last page with no column header, holding a payment and its equal return | `UnreadRow` | same |
| `LabelMissing(p)`, `LabelConflict(p)` | that label and value left out, or printed again with another value | same name, with that `Label` | `Total` only: `ReportTotal` |
| `HiddenText(h)`, `NoText`; `Truncated` | all text hidden, or none; the first 100 bytes | `PdfError` of the same name; `Damaged` | same |
| `HiddenNotes` | a last page whose text, a number among it, lies under an image | `PdfError::HiddenText` | same |
| `NumberAfterAccount` | another number printed after the account ending | `BadAmount` | - |
| `TwoLayouts`; `UnknownLayout` | header and labels of a second shape on one more page; header and label words replaced | `AmbiguousLayout`; same name | same |

### 5.4 Part B is done when
These pass on the maintainer's Mac, and CI passes on both systems with the first three commands in place of Part A's:
```
cargo clippy --locked -p harvest-core -p harvest-synth -p harvest-cli --all-targets -- -D warnings
cargo test --locked -p harvest-core -p harvest-synth -p harvest-cli
cargo llvm-cov --locked -p harvest-core -p harvest-cli --ignore-filename-regex 'core.src.(graph|journal|money)\.rs|crates.synth.' --fail-under-lines 95 --fail-under-file-lines 95
cargo run -q --locked -p harvest-synth -- fixtures/synthetic
test -z "$(git status --porcelain -- fixtures/synthetic)"     # after the fixtures are committed
cargo run -q --locked -p harvest-cli -- read fixtures/synthetic       # result pass, exit 0
python3 tools/privacy_guard.py --all --require-denylist
```

**Private acceptance** (maintainer's Mac only, not in CI). `HARVEST_CORPUS` is a variable the maintainer sets; no tracked file defines it.
1. `HARVEST_PDFIUM=vendor/pdfium/aarch64-apple-darwin/libpdfium.dylib cargo run --release -q --locked -p harvest-cli -- read "$HARVEST_CORPUS/raw"`. It may print `fail` if the folder holds other papers; step 2 decides S2.
2. A comparison program kept in the private folder, depending on `harvest-core` by path, starts from the prototype's list of statements. One that HARVEST refused, could not read or did not recognise counts as differing. It compares the multiset of (made date, cents, first description row with spaces removed). For each amount it re-reads the characters inside the region and compares them with `text`. It writes every later description row to a private file for the maintainer to read once. It prints counts only.
3. Report pass or fail and the counts to the orchestrator in chat only. Reasons for differences go in the private folder, never in the repo, a commit or a pull request.

S2 passes at zero differing statements. A refusal the prototype accepted keeps S2 open for that layout: explain it privately, then fix the reader or send the layout to OCR and triage. Never loosen a check. Each new difference becomes an invented `Trait` or `Flaw` first, then a fix. Stop and ask if a flaw test returns a `Reading` or the privacy guard fires.

**Out of scope:** CSV output and export readers (G1b), overlap (G1c), balances chaining between statements, bank-account statements, receipts, forms, OCR, writing to the journal or graph, entities, screens, installer, packaging and signing PDFium, Linux and Intel Mac.

## 6. Risks
| Risk | Handling |
|---|---|
| Boxes differ a little between systems | Compare regions with 2 pt tolerance; compare text and money exactly |
| Text in the page colour, or under a drawn shape, is read as visible | Accepted: it must still prove against the printed totals |
| PDFium handles hostile files in native code | Hash pin, size limits, V8 and XFA off in both builds. A separate process is a W1 decision, with intake |
| The pin gets old and misses security fixes | Check monthly from W4; the update follows section 2.2 |
| Signing `pdfium.dll` for release changes its hash | W4 either leaves it unsigned or pins the signed hash too |
| The file changes between hashing and loading; on a Mac a set `DYLD_LIBRARY_PATH` wins over an absolute path | Accepted: anyone who can do either can replace the program |
| The label wording may let a reader guess which banks are supported | Accepted by the owner on 2026-12-22: wording printed on supported statements may be public. No bank name, account or amount from any record may appear |
| `pdfium-render` is before 1.0, and one of its functions is inverted | Exact version; used only inside `pdf.rs`. If an update corrects the function, `each_shape_reads_back_exactly` fails |
