# W0 Part A results: store (S1) and shapes (S4)

Code and raw numbers: branch `spike/w0-store`. The spec is `docs/specs/W0-spikes.md`.

All data is invented. Windows: GitHub `windows-latest`, image `win25-vs2026 20261213.340.1`, 4 processors, run 51219137383. Mac: Apple M4 Pro, 48 GB, `release`, 4 threads, warm file cache, load average 1.2 to 2.4. Measured: the Part A tree on top of `7e6c6dc` (base `main` `27f44f1`). MB is 1,000,000 bytes.

Data (seed 1): 1,999,984 live triples, 47,075 charges at 42.4 triples each, 2,049 splits, 798 imports, 29,999 answers (76,581 statements removed, 10,933 of those added lines had been removed before), 30,798 journal rows, 36-character identifiers, 177.4 bytes per N-Quads line, newest year 30%. Journal file: 390 MB plain, 50 MB compressed. Rows after the snapshot add 23,178 triples. Snapshot S: 20.3 MB, written in 0.9 s; year snapshots for Y: 20.2 MB, 1.2 s.

## S1, `results/s1-mac.json` (second full run)
| Layout | Median ms | Slowest ms | Under 5 s | Worst peak MB | MB read | Worst adjusted ms | Under 4 s | Mac | Windows |
|---|---|---|---|---|---|---|---|---|---|
| graph | 2528 | 2549 | 9/9 | 973 | 354.8 | 4914 | 0/9 | under the memory line | under the memory line |
| J0 | 5014 | 5264 | 0/3 | 955 | 383.8 | 7822 | 0/3 | FAIL (time) | FAIL (time) |
| J1 | 3807 | 3851 | 9/9 | **1046** | 28.7 | 4042 | 6/9 | FAIL (memory) | FAIL (time) |
| S | 3585 | 3884 | 9/9 | **1011** | 49.0 | 4211 | 7/9 | FAIL (memory) | FAIL (time) |
| S, tail first | 3487 | 3617 | 9/9 | **1013** | 20.6 | 3755 | 9/9 | FAIL (memory) | FAIL (time) |
| Y | 1140 | 1188 | 9/9 | 341 | 34.6 | 1418 | 9/9 | **PASS** | **PASS** |

Windows, `results/s1-windows.json`:

| Layout | Median ms | Slowest ms | Under 5 s | Worst peak MB | Worst adjusted ms | Under 4 s |
|---|---|---|---|---|---|---|
| graph | 7001 | 7689 | 0/9 | 733 | 10054 | 0/9 |
| J0 | 9412 | 9499 | 0/3 | 769 | 12057 | 0/3 |
| J1 | 9560 | 10414 | 0/9 | 805 | 10605 | 0/9 |
| S | 8144 | 8897 | 0/9 | 722 | 9224 | 0/9 |
| S, tail first | 7995 | 8863 | 0/9 | 721 | 9001 | 0/9 |
| Y | 2530 | 2637 | 9/9 | 242 | 2867 | 9/9 |

Y with all five years open peaks at 734 MB on Windows. On the Mac, Y with all five years open peaks at **1025 MB**, over the line.

First full run, `results/s1-mac-first.json` (50,000 lines per snapshot block, no Y): median / worst peak: graph 2494 ms / **1001 MB**; J0 5060 / 955; J1 3753 / **1044**; S 3644 / **1298**; S tail first 3512 / **1299**. So J1 and S both missed in both runs, which is the condition for building Y. S peaks are spread widely (939 to 1011 MB in the second run): they sit on the line.

**S1 decision: J1**, by the owner on 2026-12-22. At 2 million triples (47,000 transactions) only Y passes on both machines. The records this app is for are far smaller, so the target became 500,000 live triples, about 12,000 transactions. Every statement still sits in its tax year's graph, so Y can be added later without changing the journal.

Windows at 500,000 triples, `results/s1-500k-windows.json`:

| Layout | Median ms | Slowest ms | Under 5 s | Worst peak MB | Worst adjusted ms |
|---|---|---|---|---|---|
| J1 | 1919 | 1946 | 9/9 | 216 | 1994 |
| S | 1729 | 1840 | 9/9 | 201 | 1922 |
| Y | 538 | 570 | 9/9 | 82 | 627 |

J1 comes before S in the spec's order, and S gains 0.2 seconds, so v0.1 has no snapshot.

## S4, option C (`shacl-rust`), `results/s4-mac.json`
| Kind | Sets | Changed triples, median | p95 ms | Median ms | Slowest ms | First 50 | Last 50 | Wrong | Mac | Windows |
|---|---|---|---|---|---|---|---|---|---|---|
| answer | 200 | 18 | 0.19 | 0.06 | 0.21 | 0.06 | 0.06 | 0 | **PASS** | **PASS** |
| statement | 200 | 2545 | 5.54 | 5.24 | 7.51 | 5.36 | 5.25 | 0 | **PASS** | **PASS** |
| bulk, 500 charges | 20 | 2738 | 13.58 | 13.25 | 13.83 | 13.25 | 13.25 | 0 | no pass line | no pass line |

Windows, `results/s4-windows.json`: 95th percentile 0.66 ms for an answer, 19.89 ms for a statement, 46.34 ms for a bulk filing; no wrong verdict.

`agree` (pySHACL 0.40.2, 4,996 triples): the unchanged graph conforms; 100 of 100 change sets (25 invalid) give the same pairs. Validator built in 1.4 ms. The process peaked at 1399 MB, because rolled-back statements stay in memory.

**S4 decision: C.** It adds `shacl-rust` 0.2.12, `rayon`, `rayon-core`, `crossbeam-deque`, `crossbeam-epoch`, `either`, `log`, and `serde`/`serde_json` (with `serde_core`, `serde_derive`, `itoa`, `zmij`) to what `harvest-core` uses; it turns on no Oxigraph feature in a native build. No crate on the rule 7 list. Option D was not built.

## Deviations
- Snapshot blocks cut from 50,000 to 10,000 lines after the first run: the larger blocks alone added about 300 MB to the peak of S.
- `SplitWholeFiled` reads `splitOf/filing/category` (was `splitOf/filing`), so that filing a split charge reaches its split. Changed before the first full run, after a test failed.
- Layout Y and its two tests were added after the first full run. Thresholds and case labels were hashed and copied aside, not committed.
- Test shapes: 14 that can be reported and one nested, against "about 12". `h:reads` names the paths a `sh:sparql` rule reads.
- "MB read" counts sealed bytes, not file pages. Change sets draw on a sample of about 3,000 charges. S4 loads the graph from the live lines.
- Also used: `zstd`, `serde`, `serde_json`, `regex`, `getrandom`, `libc`, `windows-sys`, `tempfile`. Hidden subcommands `child` and `probe`. Tests include the source files by path.

## Needed changes
`crates/core`:
- **Removals matched by N-Quads line need canonical lines.** Oxigraph rewrites typed literals (`"12.50"` to `"12.5"`, `+00:00` to `Z`). Write every change in the form the store gives back, or J1, S and Y will miss removals.
- Make the sealing helpers and `Change` encoding reachable, compress payloads, and give `Records` a way to check a transaction before the row is appended. Commit that transaction rather than apply twice.

Plan:
- If Y is added later: one snapshot per tax year plus a shared one, in blocks of about 10,000 lines.
- Screens that need more than one year: Overview and Tax forms (forms expected from last year), Needs review ("filed 7 times in 2024", "no history in 2023 or 2024"), Documents (learning from a prior workbook), and the year selector on any screen. Duplicate, transfer and balance-chain checks also cross the year end. Keep history counts and expected forms in the shared graph, so that no screen needs all years open at once.
- Y still reads and checks the whole journal before showing a year, so its start grows with history.
