# W0-spikes: three measurements that decide the design

Base: `main` at `27f44f1`; the spike branches stay on it until the numbers are taken. Plan: `docs/plan/PLAN.md` section 6, rows S1, S3, S4. This file is public. Every size, threshold and example in it is about invented data.

## 1. Goal and split
Answer three questions with numbers from this Mac and a GitHub `windows-latest` runner, and state one decision for each. The code is throwaway; the results, decisions and shapes cases are kept.

| Part | Question | Branch |
|---|---|---|
| A | **S1** Can the sealed journal open 2 million triples to a usable year in under 5 seconds and 1 GB, and in which layout? **S4** Can the shapes be checked on the nodes a change set touches in under 50 ms on that graph, and with what? | `spike/w0-store` |
| B | **S3** Which one OCR engine do we bundle? | `spike/w0-ocr` |

Two builders can work at once. Part A's **first commit** is the shared files of section 2; Part B's branch starts from that commit. Neither branch is merged: the orchestrator carries the kept files to `main` and deletes the branches.

## 2. Shared files (Part A creates all of them)
| File | Content |
|---|---|
| `spikes/Cargo.toml`, `Cargo.lock` | Separate workspace, `members = ["store", "ocr"]`, `resolver = "2"`, `[profile.release] strip = true`. Nothing here reaches the app's lock file |
| `spikes/ocr/{Cargo.toml,src/main.rs}` | Empty crate `ocr` with empty features `tesseract` and `paddle`, none on by default. Part B owns it from then on |
| `spikes/rust-toolchain.toml` | `1.98.1` (`oar-ocr` needs 1.95 or later) |
| `spikes/.cargo/config.toml` | `[env]`: `RAYON_NUM_THREADS = "4"`, `TESSERACT_RS_SKIP_TESSDATA = "1"`, `TESSERACT_RS_CACHE_DIR = { value = "cache/tesseract", relative = true }` (cargo makes it absolute) |
| `spikes/.gitignore` | `target/`, `cache/`, `out/` |
| `.github/workflows/spikes.yml` | All three jobs below. Part B may correct the two OCR jobs on its branch |

**`spikes.yml`** runs only on push to `spike/w0-*`, with `contents: read`, no secrets, `shell: bash`, `working-directory: spikes` and `timeout-minutes: 120`. Uploads use `if: always()`.
1. `store` (`windows-latest`, only on `spike/w0-store`): the tests, then `make`, `open` and `check` from section 8.
2. `receipts` (`macos-latest`, only on `spike/w0-ocr`): `fetch` and `make` from section 13, prints the set's SHA-256, uploads the pictures. Everyone uses this set.
3. `ocr` (`windows-latest`, needs `receipts`): `fetch`; downloads the pictures to `out/receipts`; the tests; `build.sh` for `none`, `tesseract` and `paddle`, each its own step with `continue-on-error`. Then, for each line of `ocr/finalists.txt` whose engine built, TEST and speed. Before them it blocks each program's network with PowerShell `New-NetFirewallRule -Direction Outbound -Action Block -Program <exe>`.

Jobs 1 and 3 upload `results/*-windows.json`; the builder fetches it with `gh run download` and commits it.

## 3. Rules for both parts
1. Create only the files listed for your part. Do not edit `crates/`, the root `Cargo.toml` or `Cargo.lock`, `ci.yml` or `PLAN.md`; list needed changes in your results file.
2. Run commands from `spikes/`, so the pins apply. Pin every direct dependency with `=`. Everything runs in the foreground.
3. Thresholds, orders, case labels and generator settings are committed before the first full run. Later changes are listed in the results file with the reason.
4. Same data, machine, `release` profile and thread limit for all options. Order is shuffled by seed. No other heavy work runs during timing; on the Mac, record the load average.
5. Every run is reported, including failures, slowest runs and options that did not build. The private check in section 11 is the one exception: no public file reports it.
6. A measured miss is a result: exit 0 and print `FAIL`. Exit 1 means the measurement is not valid.
7. **No network code.** For any option that could go into the app, `cargo tree -e normal --target all` may not list `reqwest`, `hyper`, `rustls`, `oxhttp`, `ureq`, `native-tls`, `openssl-sys` or `curl-sys`.
8. Results JSON holds no host name, user name or absolute path. Each program prints its results table; paste it into the results file.
9. Tests are written first and seen to fail.
10. If an engine or option does not build after two hours of attempts, record what was tried and drop it. MB means 1,000,000 bytes.

**Stop and ask:** before every push; on any guard or hook report (a public push cannot be taken back); on a licence doubt; and where a decision below says so.

**Time limits.** A script takes about a minute. Allowed longer, in minutes: S1 `open`, 5; S4 `agree`, 4; one TUNE run (one engine, one setting), 4; S3 TEST per finalist, 10 on this Mac and 30 on the runner. Stop and report a script at twice its limit. Compiling is not a script.

# Part A: store and shapes (S1, S4)

## 4. Files and facts
| File | Purpose |
|---|---|
| `spikes/store/{Cargo.toml,shapes.ttl}`, `src/{main,make,open,check,measure}.rs`, `tests/*.rs` | Programs, test shapes, tests |
| `spikes/store/cases/<name>/{before,remove,add}.nq`, `expected.txt` | One labelled change set per folder. `before.nq` conforms. `expected.txt`: line 1 `pass` or `fail`, then one `<focus node> <shape>` per failure |
| `spikes/results/s1-*.json`, `s4-*.json`, `spikes/RESULTS-store.md` | Numbers and the two decisions |

- `store` depends on `harvest-core` by path and `oxigraph` 0.5.14 without default features. Use the core's versions of `rusqlite`, `sha2` and `chacha20poly1305`.
- `shacl-rust` 0.2.12 (MIT): `Shape::validate_with_target_cache` is public and accepts focus nodes per target. By its manifest it passes rule 7; confirm.
- Ruled out, not measured: rudof's `shacl` 0.3.50 (network crates even with default features off), `dolfin-shacl` (whole graph only), `oxirs-shacl` and `purrdf-shapes` (own stores).

## 5. S1: store
**Data.** `make` writes invented records from a seed, with a fixed test key: 5 tax years, the newest holding 30%; 2,000,000 live triples, within 1%. About 800 statement imports of 30 to 90 rows, and 30,000 answers that each remove one to three statements and add a few. About 42 triples per transaction: its fields, three or more extracted values with page, region, method, time and confidence, a filing decision, and for some a split. Identifiers have 36 characters; an average N-Quads line has 150 to 200 bytes. Report the actual figures. Strings vary as real ones would. The data uses the terms of `shapes.ttl` and conforms. In every layout, each statement is in its year's named graph or the shared graph. `make` also writes the expected total per category and year, added in whole cents without using the graph; a split charge counts by its parts.

**Writing.** `Journal::append` syncs on every row, too slow here. Write the same format in one SQLite transaction. The sealing helpers and `Change::encode` are private, so copy the format; the proof is that the unmodified `Journal::open` accepts it.

| Layout | What it is |
|---|---|
| J0 | The core as it stands: `Journal::open`, then `Records::load`. The reference; it cannot be chosen, because the plan stores compressed payloads |
| J1 | Each payload is zstd-compressed, then sealed. One pass reads each row once: check it, note each removal as a 16-byte hash of its N-Quads line with the row number, and keep the payload compressed. Then load, skipping a statement that a later row removes |
| S | A snapshot in the same SQLite file: N-Quads blocks, compressed, then sealed with the block number, block count, journal row number and that row's hash bound in. Then the later rows, 1% of the triples. Removals in those rows are noted first and skipped as in J1. Measured twice: `s`, whole chain checked before use; `s-tail`, only the snapshot and later rows checked before use, the rest after the total is printed |
| Y | **Build only if J1 and S both miss.** As S, with one snapshot per year and one for the shared graph (accounts, entities, rules). Open the shared graph and the newest year, then each older year on demand. The whole chain is checked before use; passing only tail-first is the same stop and ask as for S. Also record the peak after all five years are open |

**Loading** is the same for J1, S and Y: `bulk_loader().with_num_threads(4).with_max_memory_size_in_megabytes(100)`, with a new loader and commit about every 200,000 statements. Never keep parsed statements to find removals. J1 and S end with the same graph, so first record the peak of loading the live statements alone (`--layout graph`). If that is over the memory line on either machine, both have missed: go to Y.

**Timing.** A parent starts a fresh child for each run, after one unmeasured start. The clock runs from starting the child until it prints the newest year's total per category from a SPARQL query. A wrong total is an error, not a time. The child prints the total, then its own peak: `getrusage(RUSAGE_SELF)` on macOS, the larger of `PeakWorkingSetSize` and `PeakPagefileUsage` on Windows. Also report the time to write the snapshot, its size, and the bytes each layout reads from its file. The file cache is warm; say so.

**Passes when**, on both machines, at least 8 of 9 runs take under 5.0 seconds and every run peaks under 1,000 MB. J0 gets 3 runs.

**Decision.** Add to each measured time the bytes the layout reads divided by 150 MB per second, because the first start of the day reads from the disk. Take the first of J1, S, Y that passes and has at least 8 of 9 of these adjusted times under 4.0 seconds on the runner. If none has that margin, take the first that passes at all and mark it weak. Y counts only if it was built, and a layout that passes, even weakly, is not a miss.
- J1: no snapshot in v0.1. Y: plan section 3 changes to one graph per year; list the screens that need more than one year.
- Only `s-tail` passes: stop and ask before building Y, because an altered old row would be noticed only after the screen opens.
- Nothing passes: stop. An unencrypted store is not a fallback.

The runner is not the owner's PC: the check is repeated on the owner's PC before release.

## 6. S4: shapes
**Shapes.** The real ontology is a separate task. Write about 12 test shapes, each shape and property shape with its own IRI, all aimed by `sh:targetClass`: counts, datatype, class, node kind, allowed values, pattern, range, `sh:or`, `sh:not`, an inverse path (from a split's part to its whole), a nested shape, a closed shape, and one `sh:sparql` rule that the parts of a split sum to the whole.

**Affected set**, shared by all options. It follows changed statements, not nodes. For a changed statement (s, p, o) and each shape path with a step p, it holds the nodes that reach s through the steps before p; for an inverse step, the nodes that reach o. A nested shape's path continues the path that leads to it. The set also holds s when its shape is closed and, when p is `rdf:type`, s and the nodes whose `sh:class` value is s. Never walk back from o through an ordinary step. The `sh:sparql` rule lists the paths it reads in `shapes.ttl`.

| Option | How |
|---|---|
| C | `shacl-rust` on a small graph holding the affected nodes and what their shapes can reach, keeping only results for affected nodes |
| D | **Build only if C fails** (rule 7, a wrong verdict, or the time line). Checks built from `shapes.ttl` by a small generator, running directly on the store. The `sh:sparql` rule is one hand-written function named in the shapes file |

One shared check reads `shapes.ttl` first and stops C and D at start-up on any unknown or malformed constraint, because `shacl-rust` drops some without an error.

**Timing.** Each option runs in its own process on a freshly loaded S1 graph, with the same change sets in the same order. The clock covers: open a store transaction, follow the removals, apply the change, follow the additions, copy if needed, check, roll back. Building the validator is timed once, apart. Use 200 seeded change sets of each kind: one answer (about 20 triples) and one statement (about 60 rows). A quarter are invalid, each breaking a shape the generator names. Also 20 bulk filings of 500 charges, with no pass line. Report the median of the first 50 and last 50, because a rollback leaves statements in memory.

**Correctness first.** Verdicts in `cases/` are written by hand before any option runs: at least one breaking and one just-passing case per shape, and one where the broken node is in no changed statement. As an outside check, `agree` has pySHACL 0.40.2 validate a 5,000-triple graph written as N-Triples without graph names. The unchanged graph must conform first. After each of 100 change sets, the option and pySHACL must report the same pairs of focus node and shape (top-level results; pySHACL exits 1 when a graph does not conform). Mac only.

**Passes when**, on both machines, the 95th percentile is under 50 ms for both kinds, with no wrong verdict. Over 40 ms is marked weak.

**Decision.** C if it passes, otherwise D. State C's added crates and any Oxigraph feature it turns on. If D is taken, it checks each change, and a full validator runs in CI and before backup. If neither passes, stop; do not drop a shape to reach the line.

## 7. Tests
- Same seed gives the same change sets and totals; another seed differs.
- `Journal::open` accepts the fast-written file; at 20,000 triples every built layout gives the same sorted export, with removed and re-added statements.
- One changed byte or one missing row is refused before use in every layout except `s-tail`, and so is a snapshot with a changed row number or row hash. `s-tail` must still refuse a change in the later rows or snapshot, and must report a changed or missing older row when its full check finishes.
- A wrong expected total makes the run an error.
- A child that sleeps 300 ms and touches 200 MB, then one that touches 20 MB: the first takes 300 to 600 ms and reads 200 to 260 MB, the second reads under 60 MB. Each is started once unmeasured first.
- The affected set includes the split when only a part changes; dropping the walk back makes a labelled case fail.
- Filing one charge affects that charge and its split, and no other charge in the category.
- An unknown constraint, and a malformed `sh:pattern` and `sh:minCount`, each stop every built option at start-up.

## 8. Commands
```
cargo test --release --locked -p store
cargo run --release --locked -p store -- make  --seed 1 --triples 2000000 --out out/s1
cargo run --release --locked -p store -- open  --data out/s1 --layout all --runs 9 --json results/s1-mac.json
cargo run --release --locked -p store -- check --data out/s1 --option c --sets 200 --json results/s4-mac.json
uv run --no-project --with pyshacl==0.40.2 cargo run --release --locked -p store -- agree --option c
cd .. && git add <your files> && python3 tools/privacy_guard.py --all --require-denylist
```
`all` is `graph`, `j0`, `j1`, `s`, `s-tail`, and `y` once built. The runner uses `-windows` in the names. `agree` and the guard run only on this Mac. The guard reads only tracked files below the current folder, so stage first and run it from the repository root.

## 9. Part A is done when
- The tests pass on both systems and the guard reports no problem.
- `RESULTS-store.md` fits on one page: a Mac and Windows table for S1 and S4, pass or fail, the commit and runner image measured, every deviation, and needed changes to `crates/core` or the plan.
- S1 and S4 each have a decision or a named stop. One push is expected; a second only if Y or D is built.

# Part B: OCR (S3)

## 10. Files and engines
| File | Purpose |
|---|---|
| `spikes/ocr/Cargo.toml`, `src/{main,make,find,score,engines,private}.rs`, `tests/*.rs` | Programs and tests |
| `spikes/ocr/assets.toml` | URL, SHA-256, licence and version of every font and model. `fetch` downloads them to `cache/` with the system `curl` and checks each |
| `spikes/ocr/build.sh` | `build.sh <none, tesseract or paddle>`: deletes `target/<name>`, and for `tesseract` also `cache/tesseract`; times a clean build into `target/<name>` with only that feature; writes success, seconds and program size to `results/s3-build-<name>-<system>.json`. A failed build is recorded and exits 0 |
| `spikes/ocr/finalists.txt` | One line per finalist: key, `own` or `shared` turning, setting number. Empty until TUNE is done |
| `spikes/results/s3-*.json`, `spikes/RESULTS-ocr.md` | Numbers and the decision |

| Key | Engine and models | Size, licence |
|---|---|---|
| T1, T2 | `tesseract-rs` 0.6.1 (feature `tesseract`; Tesseract 5.5.5, Leptonica 1.87.0) with `eng` from `tessdata_fast`, and from `tessdata_best`. Turning: `osd` | 4.1, 15.4 and 10.6 MB. MIT, Apache-2.0, BSD 2-clause |
| P1, P2 | `oar-ocr` 0.12.0 (feature `paddle`; `ort` 2.0.0-rc.15, ONNX Runtime 1.31) with PP-OCRv6 tiny, and small (release `v0.7.0`) | 6.2, 31.0 MB. Apache-2.0, MIT |
| P3 | `oar-ocr` with PP-OCRv5 mobile detector and English recogniser (release `v0.3.0`). Turning for P1 to P3: its page-turn model | 12.7 MB, and 6.8 MB for turning. Apache-2.0 |

- `ocrs` is left out: its published models are under CC-BY-SA 4.0, terms the maintainer has not accepted.
- T1 and T2 share one build: `init` gets the folder in `cache/` that holds the `eng` wanted, with `osd` beside it.
- The Mac needs CMake; the orchestrator installs it before Part B starts. The Windows runner has CMake and Visual Studio.
- Leave `oar-ocr`'s `auto-download` off and call `ort`'s `with_telemetry(false)`.

## 11. S3: method
**Receipts.** `make` draws them in Rust from a seed, with openly licensed fonts from `google/fonts` pinned to a commit. Shops, items and addresses are invented. Each has items, subtotal, tax, total and date, and some of: cash tendered, change, savings, tip, card line, a second date. Layouts, labels ("TOTAL", "Amount due", "Balance") and US-order date formats vary. TUNE has 40 receipts. TEST has 120 from another seed, with two fonts and two layouts never used in TUNE. A quarter are clean scans, half phone photos on a background, and a quarter faded.

| | Clean scan | Phone photo |
|---|---|---|
| Size | 300 dpi, 80 mm paper | receipt height is 50–80% of a 3024 × 4032 picture |
| Slant | up to 1° | up to 8° |
| Blur, sigma in pixels | 0–0.5 | 0.5–2.0 |
| Shadow | none | 10–40% darker across the page |
| Noise, sigma of 255 | 0–3 | 3–12 |
| Ink contrast | 80–100% | 60–100% |
| JPEG quality | 85–95 | 70–90 |

Faded receipts are half scans and half photos, with ink contrast of 25–50%. Before any engine reads a picture, the settings are committed and the builder views five pictures of each kind and confirms that the total can be read by eye.

**Turns.** Damage comes first, and one picture per receipt is saved with its truth (every piece of text with its box, the total, the date). The program turns the decoded picture by 0, 90, 180 and 270 degrees in memory, which loses nothing. Each engine reads each of the four once. Those readings serve every turn and both turning methods: 160 per engine on TUNE, 480 per finalist on TEST. `own`: the engine's orientation model runs on each turned picture and chooses one of the four readings. `shared`: take the reading with the most label words. TUNE decides which one an engine uses; its time and files count.

**Finder.** One shared function takes text pieces with boxes and returns a total, a date, or nothing for each. It first splits every piece at spaces, sharing the box by character count. It uses labels and position, reads money with `harvest_core::money::Money`, has no engine-specific rule, and returns nothing when two candidates are equally good.

**Scores.** Per engine and turn: total right, wrong, none; the same for the date; and whether the true total appears anywhere in the text. A wrong total is worse than none. Accuracy runs may read four pictures at once with one engine thread each. For finalists only:
- **Speed:** 20 pictures one at a time after a warm-up, up to 4 threads (`with_intra_threads(4)`; Tesseract's default build uses one): median, slowest, peak memory.
- **Size:** the program built with only that engine's feature minus the one built with `none`, plus models and any library that ships beside it. On Windows, list the libraries it loads (`dumpbin /dependents`) and count any a clean PC lacks.
- **Licence:** of code, native libraries and models, with the notice we must ship.
- **Build:** clean build time, tools to install first, crates added, fixes needed, and whether ONNX Runtime can be built or stored by us.

**Order of work**
1. Build, test and commit the settings, with `finalists.txt` empty. First push. Get the pictures with `gh run download` into `out/receipts`.
2. Run TUNE on this Mac. Each engine may try at most four settings. Drop an engine more than 10 points behind the best on total right. Keep at most three, best first, with at least one Tesseract and one ONNX engine if they build.
3. Write `finalists.txt`. Second push. If its receipts have a different SHA-256, stop and report. Run TEST once per finalist on both machines. A bug fix in the measuring code reruns every finalist, and the report says so.

**Can win if**, on TEST and both machines: total right on at least 90% of pictures at every turn; total wrong on at most 2% overall; the same total and date on Mac and Windows for at least 99% of pictures; it builds; TEST finishes with the network blocked and rule 7 holds; its licence allows bundling.

**Winner.** Highest share of totals right. Compare engines with a seeded bootstrap over receipts, not pictures. The tie group is every qualifying engine whose 95% interval against the best includes zero. Within it compare wrong totals, then dates, the same way: an engine drops out only if its interval shows it is worse than the group's best on that measure. If several remain: fewest tools to install plus fixes needed, then size, then speed.

**Decision.** W2 bundles the winner. If no engine qualifies, stop: OCR in v0.1 only shows text beside the page and the owner types the total, until the maintainer decides otherwise.

**Private check.** The orchestrator runs it after TEST, not the builder. The builder is never given the folder's path, and proves the command on a synthetic folder.
- Pictures are named `001.jpg` onward. `labels.csv` has the header `file,total,date`, totals like `1234.56` and dates as `YYYY-MM-DD`.
- After `cargo build --release --locked -p ocr --features <the finalists' features>`, the system blocks any sending or writing:
  `HARVEST_PRIVATE_RECEIPTS=<folder> sandbox-exec -p '(version 1)(allow default)(deny network*)(deny file-write* (require-not (literal "/dev/null")))' target/release/ocr private`
- The parent decodes each picture and passes only pixels to a child process that holds the engine. The child's error stream goes to `/dev/null`. The parent reads the child's output but uses only lines that start with `HARVEST-RESULT `, and never prints or repeats any of it. Only the parent prints: fixed sentences, also for errors and panics, and whole percentages per engine.
- It refuses to start if the folder, after resolving links, is inside the repository, a label is missing or unreadable, or there are fewer than 20 pictures. It never runs in CI.
- There is no automatic winner if the private order contradicts the synthetic one by more than 10 points, or if the winner gets under 70% of private totals right or over 5% wrong. The orchestrator decides.
- Nothing public says how this check came out or that it changed a decision. If the winner is not the synthetic one, `RESULTS-ocr.md` says only "chosen by the maintainer".

## 12. Tests
- Same seed gives the same pictures and truth; another seed differs.
- The finder gives the right answers from the true text of all TUNE receipts, and the same ones when it is cut into words, into whole lines, and into label and amount blocks; nothing when the total is removed.
- The scorer on made-up answers gives known counts; swapping two engines swaps the scores; made-up ties among three engines settle as section 11 says.
- `private` on a synthetic folder, inside the sandbox command (Mac only): prints no file name, amount or text, also with a corrupt picture and with a child that writes to both streams; leaves the repository unchanged; refuses each case listed.

## 13. Commands
```
cargo test --release --locked -p ocr
cargo run --release --locked -p ocr -- fetch
cargo run --release --locked -p ocr -- make --out out/receipts      # prints one SHA-256 for the whole set
bash ocr/build.sh tesseract                                         # also: none, paddle
cargo run --release --locked -p ocr --target-dir target/tesseract --features tesseract -- run --set tune --engine T1 --setting 1 --json results/s3-tune-T1-1-mac.json
cargo run --release --locked -p ocr --target-dir target/tesseract --features tesseract -- run --set test --engine T1 --json results/s3-test-T1-mac.json
cargo run --release --locked -p ocr --target-dir target/tesseract --features tesseract -- speed --engine T1 --json results/s3-speed-T1-mac.json
cargo run --release --locked -p ocr -- compare results              # reads every s3-*.json, prints the tables and the winner
cd .. && git add <your files> && python3 tools/privacy_guard.py --all --require-denylist
```
P1 to P3 use `paddle` in both places. `run --set test` and `speed` take turning and setting from `finalists.txt`. For TEST on this Mac, start the built program under `sandbox-exec -p '(version 1)(allow default)(deny network*)'`. The runner uses `-windows` in the names; TUNE, `compare` and the guard run only on this Mac. After the first push, `make` is not run again on this Mac.

## 14. Part B is done when
- The tests pass on both systems and the guard reports no problem.
- `RESULTS-ocr.md` fits on one page: Mac and Windows tables, pass or fail, the decision or named stop, the commit and runner image measured, and every deviation except the private check.
- `private` passes its synthetic test and is ready for the orchestrator to run.

## 15. Out of scope
The real ontology, changes to the journal, a snapshot in the app, reading PDFs (S2), form reading, handwriting, languages other than English, graphics cards, Windows on ARM, training models, cloud OCR, HEIC photos, and the OCR built into Windows or macOS.
