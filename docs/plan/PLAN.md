# HARVEST v0.1 plan (revision 2, locked 2026-12-22)

This file will be public. It holds no names, addresses, account numbers, amounts or counts, and no statement about what the owner's records contain or lack. Those live in the private acceptance file outside the repo.

## 1. Outcome
A Windows app for one non-technical owner of a small rental business. He drops documents in all year. HARVEST reads them, files them, totals them, shows the source of every number, asks when unsure, and exports the annual workbook and document packet his accountant already receives.

## 2. Decisions (2026-12-22)
| # | Decision |
|---|---|
| D1 | Windows PC is the target. Real-data testing on the maintainer's Mac first, then the owner's PC. |
| D2 | All reading happens on the device. A local model is opt-in. There is no cloud AI path. |
| D3 | v0.1 covers the whole checklist, personal tax forms included. *Changed 2026-12-25:* the first version does not read tax forms; they come in a later update. |
| D4 | Acceptance uses 2023, 2024 and 2025 together. |
| D5 | Near-certain items are filed at once, marked, and undoable in one click. The rest goes to triage, grouped by merchant. |
| D6 | Export: workbook in his layout, document packet with source index, and a copy of both in his Google Drive that he starts himself (see D15). *Changed 2026-12-25:* the first version has stage A alone (HARVEST's own layout, the complete packet); his layout, the packet made for sending and the Drive copy come with the first update. |
| D7 | Intake: watched inbox folder, plus drag and drop of files and folders. |
| D8 | Public repo under TTTSNB, synthetic fixtures only. |
| D9 | Records encrypted, opened by the Windows sign-in, encrypted backups, printed recovery code. |
| D10 | His categories, plus a suggested tax-form line as an export column for the accountant to confirm. No tax advice. |
| D11 | Clickable mockups first. Screen work waits for the maintainer's approval; engine work does not. |
| D12 | Oxigraph is the RDF library. |
| D13 | Fable reviews the plan, the findings and the mockups before the maintainer sees settled designs. |
| D14 | All years load at start. Records are labelled by tax year from day one, so one-year loading can come later. S1 target: 500,000 triples. |
| D15 | Google Drive works through Google's own Drive app for Windows. HARVEST watches a folder of his choice in it and takes in new files by itself. It only reads there: files are never moved, renamed or deleted. Exports are saved to a second folder. HARVEST has no Google sign-in. |
| D16 | He starts with a new Drive folder for new files. The years 2023 to 2026 are his first records. |
| D17 | Updates: HARVEST shows when one is ready and what changed. He clicks, it makes a backup, installs and reopens. The maintainer approves and signs every release. |
| D18 | "Report a problem" opens an email to the maintainer. He sees exactly what it holds first. No amount, name or file goes in unless he adds it. |
| D19 | "Start over" in Settings makes a backup, asks him to type a word, then clears his answers. Stored documents stay and are read again. Files in Drive are not touched. |
| D20 | The installer comes from one simple public download page. The getting-started email goes out when the app works from end to end; the maintainer is there for the first install. |
| D21 | A learned rule may file by itself when it is right at least 90% of the time (2026-12-23; it was 95%). The other conditions of G4 stay. |
| D22 | The limit of D21 is a setting (2026-12-23): 90% at first; he can choose 95%, 99%, or that HARVEST files nothing from history. |
| D23 | The percentages of `W2-suggest` (business or personal, with the reason) lead; the learned rule of `W2-filing` section 7 is the fallback (2026-12-23). His own answer and his "always" stay above both. Suggestions only at first; D22 and G4 still decide what may file by itself. |
| D24 | An answer that changes another year stops and asks first only if he has begun that year (he has filed a payment of it himself) or it was exported (2026-12-24; it was always). For any other year he is told afterwards what changed, with Undo beside it. |
| D25 | He sorts his first real year only when his past workbooks can be read (2026-12-24). Until then the screens are tried with invented records. |

Notes. D3: every form type is recognised, dated to a tax year and put on the checklist; its boxes are read and proposed beside the page, and a box value counts only after he confirms it. D5: a merchant files itself only after it passes G4 or he has said "always". D6: the layout is the 2024 workbook's; totals are formulas. D10: the form is chosen once in set-up, with "ask your accountant" as the default.

## 3. Architecture
- **Shell:** Tauri 2, React and TypeScript, Rust core as a library with a headless command line.
- **Graph:** Oxigraph, in memory, for all RDF parsing, queries and RDF export.
- **Records:** an append-only journal of RDF change sets, one sealed row per change set in a single SQLite file. SQLite supplies atomic commit, crash recovery and online backup. Each payload is compressed N-Quads under an authenticated cipher; the row number and previous row's hash are bound in, so a missing or altered row is detected. The whole journal is checked and loaded at start. Every statement sits in its tax year's named graph or a shared one, so sealed snapshots per year can be added later without changing the journal. Changes are written in the form the graph store gives back (`12.5`, not `12.50`), because removals are matched by line. The file carries format and ontology versions; a migration is an appended change set made after an automatic backup; a build that meets a newer version stops with a plain message. The store lives in the local app folder, never a synced one. One running copy at a time.
- **Keys:** one random data key. Slot 1 is in Windows Credential Manager. Slot 2 is wrapped by the recovery code and stored in the journal and in every backup. Set-up ends only after he has saved the recovery sheet and typed part of it back.
- **Documents:** stored unchanged and sealed. A file in the local inbox goes to the Recycle Bin only after it is sealed, committed and backed up. Dragged files and files in a Drive folder are copied and never touched. A Drive file seen again, renamed or moved is known by its hash; a changed one is a new document, and he is asked when it collides with one already counted; a removed one changes nothing.
- **Backups:** automatic after any session that changed something. The app shows the last good backup and warns after 7 days.
- **Model:** PROV-O plus a small HARVEST ontology. Entities, accounts, cardholders, documents and counterparties are first-class. Every extracted value is an assertion with page, region, method, time and confidence. An override supersedes, with a reason; nothing is erased. An amount can be split across categories and between business and personal; the parts must sum. Links from entries to transactions are many-to-one. Categories are versioned. Money is decimal. Time comes from an injected clock.
- **Shapes:** checked on the nodes a change set touches before commit, and on the whole graph in CI and before backup. A rejected change set sends its document to triage with the rule that failed.
- **PDF text:** PDFium read as characters with boxes; rows rebuilt from positions, so every value keeps its region.
- **OCR:** one bundled engine. An OCR number never enters a total on its own: it pairs exactly with a statement row, or he confirms it beside the page.
- **Local model:** separate download with a pinned hash, off by default. It proposes, never files. Every gate runs with it off.
- **Rules:** learned at run time from his own past workbooks and answers. No merchant, person or property is written in code.
- **Intake:** type is decided by content. A file is read only when it has stopped changing and opens for reading. A cloud-only file in a watched Drive folder is downloaded by opening it, a few at a time; while that fails it shows as "waiting for Google Drive". If the folder is gone or Google's app is not running, the app says so in the status bar and tries again. iPhone photos (HEIC) are accepted. Google shortcut files are answered with the steps to download the real file. Archives are unpacked in memory with limits. One scan can be split into several documents.
- **Network:** the update check and download, and the opt-in model download. Google's own app does all Drive traffic. No crash or usage reports.

## 4. Behaviours that must hold
1. A statement that does not add up to its own printed totals, or an export whose layout is not recognised exactly, is never filed silently.
2. Every account belongs to one entity. Money between accounts of the same entity is a transfer, never spending or income. Money between different entities needs a category and is never auto-filed until he has confirmed that pair. A refund is negative spending in the category it reverses. Pending rows and holds never count.
3. A transaction has its own identity (account, date, amount, bank reference). The same file twice changes nothing. Overlapping documents count each transaction once, and real repeated charges inside one document are kept.
4. A new year starts with no amounts. Recurring items show as "expected" and count only when a source confirms them.
5. Each account has a coverage calendar. A gap, a balance that does not chain, or a payment to an unknown account creates a "missing document" item.
6. An override survives re-reading, restart, backup and restore.
7. Unknown or personal-looking spending is never auto-filed as business. A cardholder without confirmed history is never auto-filed. "Personal" is an answer, not an absence.
8. Unsupported files are kept and shown, never dropped.
9. A receipt adds to a total on its own only when he confirms cash or an account with no statement.
10. A check with no payee waits until he names the payee.
11. An entry may rest on a document with no transaction, such as a rent receipt; it is marked so.
12. A business share of a mixed bill is entered by him with a reason; the export shows full amount, share and result.
13. A record is counted once however many views show it. Income lines are sums of rows. Mileage is computed from filed purchases.
14. W-9s, 1099s and other people's identity documents are marked sensitive and left out of the Drive copy unless he includes them.

## 5. Gates
Protocol: gates cite a frozen corpus snapshot; rules for a year are learned only from other years; the local model is off; one command runs everything and gives the same export twice; private targets are written before the run.

| Gate | Passes when |
|---|---|
| G1 statements | Every distinct statement foots on the full balance equation and each printed section total; rows equal the prototype's; dates fall inside the period; balances chain. Exceptions are named with a reason, and that list only shrinks |
| G1b exports | Only exactly recognised layouts are read; a running balance must continue on every row |
| G1c overlap | Totals per account and month are the same from statements, from exports, or from both |
| G2a sources | Each workbook line is paired by year, account or vendor, and amount, or classed as missing document, carried over, or typed by hand. the maintainer signs the unpaired and weak lists |
| G2b result | For 2023 and 2024 each exported category and summary total equals the workbook's, or the difference is itemized to the cent and signed. 2025 is reported against the lines entered that year |
| G3 audit | Lines with no source in their own year are all reported as unsupported, and no line with a source is |
| G4 filing | Labels come from the owner's own decisions, never from amount matching. Business-or-personal and category are scored apart, by count and dollars, against "file nothing". A merchant auto-files only when the lower bound on precision is at least 90% (D21; his setting, D22) over a set of at least 150 checked rows and 40 merchants, or he said "always". Never for merchants that changed sides |
| G5 trace | Every exported number resolves to a region whose text reads back as that value, to an entry he made with a reason, or to a sum of those |
| G6 records | 1,000 killed writes lose nothing committed; the recovery code alone reopens the store; a restore gives the same graph hash and document hashes; Mac and Windows backups open on each other |
| G7 privacy | Fixtures come only from the seeded generator; every push and release is scanned on the maintainer's machine, including text inside PDFs, workbooks, images and installers; logs hold no names, text or amounts; the network test sees only the allowed uses |
| G8 windows | Install without administrator rights, first run, drop, triage, export and update pass on a clean GitHub Windows machine with synthetic files, and on a Windows 11 x64 PC that is not his (the test PC, not a virtual machine; decided 2026-12-25). Whether real papers also go there is open (`W4-release` 7, question 2) |
| G9 design | the maintainer approves the mockups |
| G10 coverage | 95% on the core, on Windows and Mac |
| G11 export | Same tabs, columns and total cells as the 2024 workbook; formula results equal computed totals; one real copy through his Drive folder. First version (stage A of `W3-export`): his totals are formulas and are read back. The rest is stage B, with the first update (decided 2026-12-25) |
| G12 effort | Decisions needed to sort 90% of a held-out year's money is reported and under a target the maintainer sets after the first run |

## 6. Spikes, each with a pass line
| Spike | Passes when |
|---|---|
| S1 store | 500,000 triples, about 12,000 transactions, open to a usable year in under 5 seconds and 1 GB. **Passed 2026-12-22:** 1.9 seconds and 216 MB on Windows (`docs/measurements/store-and-shapes.md`). The first target of 2 million was lowered by D14. Fallback: one snapshot per tax year, older years on demand |
| S2 PDF | Rows rebuilt from PDFium equal the prototype's on every statement, each amount with a region. Fallback: OCR path and triage for that layout |
| S3 OCR | Builds on both systems; best at finding the actual total, at all four rotations; Mac and Windows agree on a synthetic set. **Decided 2026-12-22:** PP-OCRv6 small, all 480 test totals right on both systems (`docs/measurements/receipt-reading.md`) |
| S4 shapes | Under 50 ms for one answer or undo, and under 150 ms for a whole statement, which is read in the background, on the S1 graph. **Passed 2026-12-22** with `shacl-rust`, at 2 million triples |
| S5 skeleton | Installs on Windows, makes a key, reads one synthetic statement, shows a total, exports, updates itself |

## 7. Waves
| Wave | Work |
|---|---|
| W0 | Repo and privacy guard first. Then in parallel: generator, S1 to S5, ontology and shapes, the reader contract, mockups (G9) |
| W1 | In parallel: journal, keys, backup and recovery; intake, inbox and watched Drive folder; the updater; statement and export readers (G1, G6) |
| W2 | In parallel: OCR and form readers; import of past workbooks in each year's layout; order-history reader; filing rules; entities and matching; coverage calendar; mileage. Acceptance by command line (G2 to G4) |
| W3 | Screens from the approved mockups; workbook and packet export; Report a problem; Start over (G5, G11) |
| W4 | Installer, download page, update from one release to the next, Drive folder with Google's app, Windows virtual machine (G7, G8) |
| W5 | Three-year acceptance, owner guide, release candidate; then the local model |

## 8. Needs the maintainer
Approve the mockups. Read the whole tree once before the first push. Say go for the first push and the release. Make the updater signing key and keep it in two places. Sign the G2 lists. Be present for the first install.

## 9. Needs the owner
The items in the private acceptance file; Windows version, memory, processor type, antivirus, Smart App Control state, whether Documents is synced, which phone takes the photos, whether he has a printer, and whether Google's Drive app is installed.

## 10. Out of scope for v0.1
Tax filing or advice, email import, bank connections, several users, a Mac release. Paid code signing is out only if Smart App Control is off on his PC; otherwise the release is signed first.

## 11. Design rules from the mockup review
The design is `docs/design/redesign/` (ten linked screens, the layout before the art direction). It replaces the first mockup, kept as `superseded-mockup-v2.html`. Screens: Overview, Documents, Needs review, Transactions, Transaction detail, Tax forms, Reports, Export for accountant, Settings, First-time setup. Use these names everywhere.
- HARVEST may suggest, but only his answer, his "always" rule or a merchant past G4 files a charge.
- Every answer can be undone on its own, not only the last one, and undo restores the exact totals.
- Stores with a good suggestion are shown as one list and filed together. At 90% of the money, he is told he can stop.
- The packet saved on his PC is always complete. Papers with other people's tax numbers are left out of the Drive copy unless he includes them.
- The font ships inside the app. Smallest window: 1024 by 700. Changing the recovery code is not in v0.1.
- Art direction (2026-12-22): Alphonse Mucha's The Seasons (1896), public-domain scans from Wikimedia Commons in `docs/design/redesign/art/`. The art frames the menu, setup and the quarters of the statement grid. Tables and forms stay plain. Colours, headings and layout follow `docs/design/redesign/review/index.html`, which is the current look; `project/` is the source of the screens before the art was applied.
- The owner is reviewing that page. Work that does not depend on the screens can go ahead meanwhile.
- The app itself carries a "How it works" page with the same facts as the review page: read on this PC, checked against printed totals, filed from his own rules and history, one optional local model that only suggests, and the three uses of the network. If any of these changes, that page changes with it. It is built (`W3-help` 7): its words are `app/src/screens/help/how.json`, and the app's own tests tie each to the code.
- Settings ends with two blocks that are not in the review page: "Help" (Report a problem, How it works: D18) and "Start over" (D19, with "Go back to these" for the records he left). The report sends nothing by itself; "Start over" keeps a copy of his records on the PC and in the backup. Both are tried in the installed app by `app/smoke` (E16 to E18); what only a person can try is in `docs/measurements/help.md`.
- Receipts and invoices follow the four steps shown on that page: words with positions (text layer if there is one, else OCR); store, date and total found by labels and position, with items plus tax checked against the total when they are readable; an exact-amount match near the date; then attach once, or ask when there is no match or more than one.
