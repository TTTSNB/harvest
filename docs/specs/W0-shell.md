# W0-shell: installable app, approved shell, keys and recovery

Plan: `docs/plan/PLAN.md` D9, D11, section 3 (Shell, Records, Keys, Network), section 11, spike S5, gate G6. Written and independently reviewed 2026-12-22. This file is public. Every example in it is invented.

## 1. Goal and parts
A person installs HARVEST on Windows without administrator rights, starts it, makes a recovery sheet, types it back, and lands on the approved Overview frame with a sealed, empty journal behind it. Later starts open with the operating system sign-in. If the stored key is gone, the recovery code alone opens the records.

| Part | What | Needs | Works on |
|---|---|---|---|
| **A. Keys** (sections 6 to 12) | recovery code, key slots, vault; core only | the PDFium part of `W0-reader` on `main` | any one system; CI covers both |
| **B. App** (13 to 17) | front end, commands, worker, credential store | Part A on `main`: the interfaces of section 9 and the vector of section 8 | the maintainer's Mac |
| **C. Windows** (18 to 23) | web view and crash settings, `app.yml`, smoke test | Part B on `main`: the app, its commands and its screens | hosted Windows runners |

One builder takes one part. Part A lands first and alone, because it fixes the bytes on disk. Sections 1 to 5 apply to all parts.

**What this closes.** Of S5: install, key, shell. Of G6: "the recovery code alone reopens the store". **Still open in S5:** read a statement, show a total, export, self-update, and one more check: before release, the S1 opening-time check on a large invented store (under 5 seconds and 1 GB) is repeated on the owner's PC.

**Shared files.** Every cargo command names its packages. When `Cargo.lock` conflicts, take the one from `main` and run `cargo metadata --format-version 1 > /dev/null` without `--locked`, so only missing packages are added; never merge it by hand. Then rerun the part's done-list. No part changes `ci.yml`, except that Part A made it use the pinned Rust version: its `core` job already runs clippy, tests and coverage for `harvest-core` on both systems, and coverage is measured only there.

**Tests come first.** Land stubs that compile and return an error, so each test fails on its assertion. Record that red run in the pull request.

**Privacy guard.** `tools/privacy_guard.py` exempts the unchanged published word list; any changed byte is checked again. If it reports a private word in `bip39-english.txt`, `Cargo.lock`, `package-lock.json` or any generated file: stop and report the file and the list line. Never edit the word list, change the guard or skip the hook.

## 2. Versions
Checked 2026-12-22 against crates.io, npm and GitHub tags. The whole Rust set, PDFium binding included, resolves together. Commit both lockfiles; `package.json` uses exact versions. `keyring` 4.2.0 is not used: its README sends applications to `keyring-core` plus the stores they need.

| Part | What | Version |
|---|---|---|
| A | Rust | 1.98.1, pinned in `rust-toolchain.toml` for every machine and CI; `rust-version = "1.92"` in the workspace, inherited by each crate (`tauri` needs 1.92; `File::try_lock` 1.89) |
| A | `argon2` | 0.6.0, `default-features = false`, features `alloc`, `zeroize` |
| A | in core already, unchanged | `chacha20poly1305` 0.10.1, `sha2` 0.10.9, `getrandom` 0.3.4, `rusqlite` 0.37.0, `oxigraph` 0.5.14 |
| B | `tauri`, `tauri-build`, `tauri-plugin-single-instance` | 2.13.1, 2.8.1, 2.5.5 (3.0 is alpha; do not use) |
| B | `keyring-core`; `windows-native-keyring-store`; `apple-native-keyring-store` | 1.1.0; 1.1.0 with `default-features = false`; 1.0.3 with feature `keychain` |
| B | Node | 24 in CI; 22.22.2 or newer locally (`jsdom` needs it) |
| B | `@tauri-apps/api`, `@tauri-apps/cli`; `react` and `react-dom` | 2.13.0, 2.13.1; 19.3.1 |
| B | `typescript`, `vite`, `@vitejs/plugin-react` | 7.1.2, 8.4.5, 6.4.0 |
| B | `vitest` and `@vitest/coverage-v8`; `jsdom` | 5.1.2; 31.3.0 |
| B | `@testing-library/` `react`, `dom`, `jest-dom`, `user-event`; `@types/` `react`, `react-dom`, `node` | 16.3.3, 10.4.2, 8.0.0, 14.6.15; 19.3.4, 19.3.0, 24.19.5 |
| B | `@fontsource/` `federo`, `inter`, `ibm-plex-mono` | 5.3.1, 5.3.2, 5.3.2 (all OFL-1.1) |
| C | `webview2-com`, `windows` (Windows only) | 0.39.1, 0.62.2: the ones `wry` 0.58.2 uses, so the types match |
| C | `playwright-core` (smoke test only, no browser download) | 1.66.1 |
| C | `actions/checkout` v7; `setup-node` v7 | `3d3c42e5aac5ba805825da76410c181273ba90b1`; `8fccf151e3ba8038c300f83b40c8fd1e94f9c5ce` |
| C | `actions/upload-artifact` v7; `cache` v6 | `cf430e030ddbb5b0abf93d22962f4752f3646cd9`; `55cc8345863c7cc4c66a329aec7e433d2d1c52a9` |

## 3. Settled answers
1. Eight words (80 bits), as in the approved screen.
2. "How it works" gains: "The Microsoft component that draws HARVEST's window may send Microsoft basic diagnostic data. HARVEST turns off what it can." The page is a later task; G7 measures what is sent before that wording is final.
3. If slot 2 is damaged while the records still open, W1 offers a new sheet for the same data key. That is a repair, not the "change my code" feature PLAN section 11 leaves out. Until W1, the standing notice is all there is.
4. If print was not used in this run, he types all eight words. After a print he types one random pair.

## 4. Risks
| Risk | Response |
|---|---|
| Bytes of section 8 change after a real store exists | No real records enter a store until test V16 is on `main`. After that, any change to a byte of section 8 needs version 2 |
| "Reset this PC", even with "keep my files", and deleting the Windows profile remove `%LOCALAPPDATA%` and the records with it | Nothing protects against that until backups exist (W1) |
| The sheet is lost and the stored key is gone | The records are unrecoverable. Set-up says so before the words are shown |
| Page memory cannot be wiped. A program running as the same user can read slot 1, or open the web view's debugging port | The page drops the words after set-up. The rest is accepted, because D9 ties opening to the sign-in |
| WebView2 collects "required" diagnostic data whatever the Windows setting; PLAN section 3 lists only three network uses | Section 3, item 2 |

**Notes for W1.** A backup is a whole-file SQLite online backup, so both rows of section 8 travel in it unchanged; W1 must refuse to call a backup good unless both equal the live ones. Slot 1 is never in a backup. A plain file copy is complete only after a clean close, and an older or empty copy opens without a warning. W1's journal task must empty the log into the main file after each commit, so that `records.harvest` alone is always complete, and must not write to a file it then calls damaged.

## 5. Out of scope
Reading documents, totals, export, the inbox, backups and restore, the other four set-up steps, changing the recovery code or repairing slot 2, the "How it works" page, settings, the updater (section 24 is its design), code signing, a published release, a Mac release, bundling PDFium, Windows on ARM.

# Part A: keys

## 6. Files
| File | Content |
|---|---|
| `Cargo.toml` | `rust-version`; `opt-level = 3` for `argon2` and `blake2` in the dev profile (one derivation takes 1.3 s without it, 0.07 s with it) |
| `crates/core/Cargo.toml`, `Cargo.lock` | `argon2`; `rusqlite` feature `backup` as a dev-dependency only |
| `crates/core/src/recovery.rs`, `bip39-english.txt` | recovery code; the BIP-39 English list, SHA-256 `2f5eed53a4727b4bf8880d8f3f199efc90e58503646d9ff8eff3a2ed3b24dbda` |
| `crates/core/src/slot.rs`, `vault.rs` | slot 2 bytes and `StoreId`; lock, start, first run, recovery, `SecretStore` |
| `crates/core/src/lib.rs`, `journal.rs` | three `pub mod` lines; one addition, `DataKey::expose(&self) -> &[u8; 32]`. Nothing else in `journal.rs` changes |
| `crates/core/tests/recovery.rs`, `tests/vault.rs` | section 11 |
| `.gitattributes` | create or extend: `crates/core/src/bip39-english.txt -text`, so a Windows checkout keeps the exact bytes |
| `THIRD-PARTY.md` | word list (MIT) |

## 7. Recovery code
- **Entropy:** 80 random bits `E` (10 bytes) from `getrandom`.
- **Checksum:** the first byte of `SHA-256("harvest-recovery-1" || E)`. A random typing error passes it once in 256.
- **Words:** `E || checksum` is 88 bits, read big-endian as eight 11-bit numbers, each one word of the 2,048-word list. The first four letters identify every word. Eight words is not a valid BIP-39 length, so this is not a wallet phrase.
- **Shown as** four numbered pairs in capitals. **Typed as** ASCII letters in any case; every other character separates words, so line numbers are ignored and a digit inside a word splits it. A token matches a word when equal, or when it is exactly that word's first four letters.
- **Why 80 bits is enough:** each guess costs one 64 MiB Argon2id run. A longer code is more likely to be copied wrongly.

## 8. Keys and their bytes
**Data key.** One random 256-bit key per store (`DataKey::random`). It never changes in v0.1.

**Slot 1.** The raw 32 bytes in the operating system credential store, one entry per store id (Part B, section 15).

**Slot 2.** The data key wrapped by the recovery code:
```
KEK    = Argon2id(version 0x13, password = E (10 raw bytes), salt = 16 random bytes, m = 65536 KiB, t = 3, p = 4, output = 32 bytes)
head   = 0x01 || store id (16) || m, t, p as u32 big-endian (12) || salt (16)   (45 bytes)
sealed = XChaCha20-Poly1305(KEK, nonce = 24 random bytes, plaintext = data key, associated data = "harvest-slot2-1" || head)   (48 bytes)
slot 2 = head || nonce || sealed   (117 bytes)
```
The parameters are RFC 9106's second recommended option. Version 1 means exactly these values; a version-1 slot with others is damaged, and this is checked before Argon2 runs, so a changed file cannot make the app allocate huge memory.

**In the journal file.** Two single-row tables beside `journal` and `head`, written once at set-up:
```sql
CREATE TABLE store  (one INTEGER PRIMARY KEY CHECK(one=1), id   BLOB NOT NULL, nonce BLOB NOT NULL, proof BLOB NOT NULL) STRICT;
CREATE TABLE keyslot(one INTEGER PRIMARY KEY CHECK(one=1), body BLOB NOT NULL, nonce BLOB NOT NULL, proof BLOB NOT NULL) STRICT;
```
Each `proof` is an empty message sealed with XChaCha20-Poly1305 under the data key and that row's 24-byte random nonce; the associated data is `"harvest-store-1" || id` and `"harvest-keyslot-1" || body`. The store proof tells a wrong key from a damaged record; it is needed because `Journal::open` accepts any key while the journal is empty. The slot proof lets every normal start notice a slot 2 that was altered or lost. `user_version` stays 1: no build has been released with the earlier layout.

**Known answer**, computed with the crates of section 2 and separately with Python `argon2-cffi` and `PyNaCl`. Input: `E = 00 01 .. 09`, store id `11`x16, salt `22`x16, slot nonce `33`x24, data key `44`x32, both proof nonces `55`x24. If your code gives anything else, the code is wrong: stop and report, never change the vector.
```
words         = ABANDON AMOUNT / LIAR AMOUNT / EXPIRE ADJUST / CAGE COACH      (checksum 0x65)
sheet number  = 1111-1111
KEK           = 46720180f0ab7b55783d763493234e29708028f9564730ba944bbd1e79dd5733
sealed        = c9061735163c449fa1aefc0009e7965f4918c624535cc552c5b3a917864cca8111d3a404e8b38843d0e2e575752315da
store proof   = 45e5c41833db60eedbff829adb16a0b0
keyslot proof = 36ea968d528716462bb0e3582c47fa6c
```

## 9. Interfaces
No type that holds a secret implements `Debug`, `Display`, `Clone` or `Serialize`; all wipe on drop.
```rust
// recovery.rs
pub struct RecoveryCode(/* Zeroizing<[u8; 10]> */);
pub enum CodeError { Count(usize), Word(usize /* 1-based */), Checksum }    // checked in this order
impl RecoveryCode {
    pub fn random() -> Result<Self, journal::Error>;     pub fn from_entropy(e: [u8; 10]) -> Self;
    pub fn words(&self) -> [&'static str; 8];            // lower case, as in the list
    pub fn parse(typed: &str) -> Result<Self, CodeError>;
    pub fn pair_matches(&self, pair: u8 /* 1..=4 */, typed: &str) -> bool;
}
// slot.rs
pub struct StoreId([u8; 16]);                            // not secret: Clone, Copy, PartialEq, Debug
impl StoreId {
    pub fn random() -> Result<Self, journal::Error>;     pub fn from_bytes(b: [u8; 16]) -> Self;
    pub fn hex(&self) -> String;                         // 32 lower-case digits
    pub fn sheet(&self) -> String;                       // sheet number: the first four bytes, as 3F9A-C1B2
}
pub enum SlotError { Damaged, Newer(u8), WrongCode, Random }
pub fn seal(id: &StoreId, key: &DataKey, code: &RecoveryCode) -> Result<Vec<u8>, SlotError>;
pub fn inspect(body: &[u8]) -> Result<StoreId, SlotError>;                  // what is visible without a code: Damaged or Newer
pub fn open(body: &[u8], code: &RecoveryCode) -> Result<(StoreId, DataKey), SlotError>;   // inspects first
// vault.rs
pub trait SecretStore {
    fn load(&self, id: &StoreId) -> Result<Option<DataKey>, StoreError>;    // Ok(None) only for "no such entry"
    fn save(&self, id: &StoreId, key: &DataKey) -> Result<(), StoreError>;
}
pub enum StoreError { Unavailable, Malformed /* wrong length */ }
pub enum Why { Missing, Mismatch, Unavailable }
pub enum Start { FirstRun, NeedsCode { why: Why, sheet: String }, Open(Opened) }
pub struct Opened { pub records: Records, pub sheet_ok: bool, pub key_saved: bool }
pub struct Pending { /* data key, code, store id, ask */ }                  // in memory only
impl Pending {
    pub fn words(&self) -> [&'static str; 8];    pub fn sheet(&self) -> String;    pub fn ask(&self) -> u8;   // 1..=4
}
pub enum VaultError { Busy, Newer(i64), Damaged, NoKeyPossible, SheetWrong, Code(CodeError), WrongCode, Store(StoreError), WrongState, Io }
pub struct Vault { /* folder, held lock, file steps */ }
impl Vault {
    pub fn acquire(dir: &Path) -> Result<Vault, VaultError>;                // makes the folder, takes the lock
    pub fn start(&self, s: &dyn SecretStore) -> Result<Start, VaultError>;
    pub fn begin(&self) -> Result<Pending, VaultError>;
    pub fn finish(&self, p: &Pending, typed: &str, printed: bool, s: &dyn SecretStore) -> Result<Opened, VaultError>;
    pub fn recover(&self, typed: &str, s: &dyn SecretStore) -> Result<Opened, VaultError>;
}
```
The file steps of `start` and `finish` (list, build the new file, flush, link, rename, remove, flush the folder, wait) go through one private table of functions. Unit tests in `vault.rs` replace entries to make a step fail.

## 10. Behaviours
**Names.** Windows and macOS usually ignore letter case, so every check for a file name in the folder ignores ASCII case. `Records.harvest` is the records file, never an empty folder.

**Lock.** `acquire` holds an exclusive `File::try_lock` on `harvest.lock` for the life of the `Vault`; if it is taken, `Busy`. The operating system frees it after a crash.

**Start.**
1. Remove exactly `records.harvest.new`, `records.harvest.new-wal`, `records.harvest.new-shm` and `records.harvest.new-journal`. These names belong to an unfinished set-up, as do those of an earlier run of the form `records.harvest.new.<writer>` with the same endings (`W1-intake` section 5). Never match by a looser prefix: `records.harvest-wal` holds committed changes. If a removal fails, go on; `finish` tries again.
2. No `records.harvest`: `FirstRun`. If `records.harvest-wal` exists without it: `Damaged`.
3. A `records.harvest` of 0 bytes is `Damaged`, and SQLite never opens it: opening an empty database deletes its `-wal`, which may hold the only records. Open without the create flag, with `SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE` on this connection, and read `user_version` before anything else; above 1 is `Newer`. Read `store`; load slot 1; check the store proof; close this connection; open the journal; load the graph.
4. Check the slot proof. If the proof fails, or the `keyslot` row or table is missing, still open, with `sheet_ok: false`.

**Begin.** Makes the data key, code, store id and random pair number, in memory only. `WrongState` if `records.harvest` or `records.harvest-wal` exists.

**Finish**, in this order:
1. `WrongState` if `records.harvest` or `records.harvest-wal` exists. Compare what he typed: `printed` true, the pair `ask`; `printed` false, the whole code through `parse` (its errors are `Code`). A mismatch is `SheetWrong`. Nothing on disk has changed yet.
2. Build `records.harvest.new.<writer>`, a name of this set-up alone, with `Journal::open` and both rows. Reopen it and prove that the code opens slot 2, that both proofs hold and that the key opens the journal. Close every connection to it.
3. Save slot 1 and read it back. A different or missing value is a failed save: `Store(Unavailable)`.
4. Flush the file. Give it its name with `std::fs::hard_link` to `records.harvest`, which fails if that name exists, then remove the `.new` name. If the file system has no hard links, check again that the target is absent and use `rename`. On macOS flush the folder.
5. Open `records.harvest` with a new connection. A connection made before step 4 would write to the log of the old name.

Any failure before the link removes the `.new` files, and the same `Pending` can be used again. From the link on, nothing is undone: a `.new` name that cannot be removed is left for the next start, and any other failure is `Io`, after which `start` opens the finished store. A crash after step 3 leaves one unused credential and no records file, so set-up starts again with a new sheet.

**Busy files on Windows.** A virus scanner may hold a file just closed. On a sharing violation or access denied, retry the flush, the link, the rename and any removal of a `.new` file every 200 ms for up to 3 seconds.

**Recovery.** No limit on attempts; the derivation cost is the limit. It never leads to first run, never makes a new key for an existing file and never deletes anything. Slot 1 is saved and read back only after the code opened slot 2, the store proof held and the journal opened.

| Situation | Result |
|---|---|
| `start`: no entry (new PC, copied file, cleared credentials) | `NeedsCode`, `Missing` |
| `start`: entry has the wrong length or fails the store proof | `NeedsCode`, `Mismatch`. The entry is replaced only after recovery succeeds |
| `start`: store locked or refused | `NeedsCode`, `Unavailable`. Never treated as missing |
| `start`: no entry, and slot 2 is visibly damaged: absent, wrong length, changed parameters or another store id | `NoKeyPossible` |
| `recover`: slot 2 is visibly damaged | `NoKeyPossible` |
| `start`: slot 2 has a version above 1 and slot 1 does not open the store; `recover`: slot 2 has a version above 1 | `Newer` |
| `recover`: the code does not open slot 2 (some damage looks the same) | `WrongCode` |
| `recover`: the code opens slot 2 but the store proof fails with that key | `Damaged` |
| `recover`: as above but only the slot proof fails | opens, `sheet_ok: false` |
| `recover`: saving slot 1 fails, or reads back differently | opens, `key_saved: false` |
| `recover`: no `records.harvest` | `WrongState` |
| no `store`, `journal` or `head` table, no `store` row, or an id that is not 16 bytes | `Damaged`. Opening the journal would create missing tables, and lost records would look like none |
| right key, but `journal::Error::Sealed` or `Order`, or `graph::Error::Change` | `Damaged` |
| SQLite says "not a database" or "corrupt" | `Damaged` |
| any other storage, file, graph or random-source error, a locked file included | `Io`. Never `Damaged` |

In every other successful open, `sheet_ok` and `key_saved` are true.

## 11. Tests
The `SecretStore` is in memory and can be told to lose, corrupt, refuse, or fail to save. "Crash image" means `records.harvest` and `records.harvest-wal` copied to an empty folder while `Records` is open; SQLite rebuilds `-shm`. V17 and V20 are unit tests in `vault.rs`.

| ID | Kind | Test |
|---|---|---|
| R1 | happy | the vector gives the eight words, which give back `E`; lower case, extra spaces, line numbers, hyphens and four-letter forms also parse |
| R2 | negative | seven and nine words give `Count`; a digit inside a word gives `Count(9)`; an unknown word gives its position; one changed word whose checksum differs gives `Checksum` |
| R3 | edge | `pair_matches` is false for the wrong pair, swapped words, one word and empty text; two random codes differ; the list has 2,048 unique four-letter starts and the pinned SHA-256 |
| S1 | happy | the vector opens slot 2 to the known data key; its sheet number is right |
| S2 | negative | another valid code gives `WrongCode`; one flipped bit in each field never opens; wrong length and `m = 0xFFFFFFFF` give `Damaged` without running Argon2; version 2 gives `Newer(2)` |
| V1 | happy | begin, finish, drop, start again: `Open`, without a code |
| V2 | happy | commit a change, lose slot 1, recover by code: the graph export is unchanged and slot 1 is back |
| V3 | happy | an online backup copied to an empty folder with an empty secret store opens by code alone, and both rows equal the original |
| V4 | negative | a wrong pair leaves no records file and no credential |
| V5 | negative | wrong code, no entry with a missing slot 2, and refused store give `WrongCode`, `NoKeyPossible` and `NeedsCode(Unavailable)`; both key rows and the journal rows are unchanged each time |
| V6 | negative | a foreign key in slot 1 gives `Mismatch`, also when the journal is empty |
| V7 | negative | an edited record with the right key gives `Damaged`, not a request for the code |
| V8 | edge | saving slot 1 fails, or reads back differently, during `finish`: no records file, and a retry with the same `Pending` works; during `recover`: opens with `key_saved: false`; slot 2 altered while slot 1 is good: opens with `sheet_ok: false` |
| V9 | edge | a zero-byte, non-SQLite or `store`-less file and a lone `-wal` give `Damaged` and are kept |
| V9b | edge | a 0-byte or non-SQLite `records.harvest` beside a `-wal`: `Damaged`, and both files keep their bytes. `journal`, `head` or both dropped: `Damaged` |
| V10 | edge | a second `acquire` gives `Busy`, and works after the first is dropped; `begin` and `finish` with an existing file, and `recover` without one, give `WrongState`; `user_version` 99 gives `Newer(99)` |
| V11 | edge | no file in the folder contains the data key bytes, any recovery word pair, or `E` |
| V12 | edge | a crash image after one commit, plus all four leftover `.new` names: `start` removes exactly those four, and the reopened journal holds the change |
| V13 | edge | after `finish`, with one change committed through the returned `Opened`: no name in the folder starts with `records.harvest.new`, and a crash image opens with that change |
| V14 | edge | an entry for a store id with no file, plus a leftover `.new`: `start` gives `FirstRun`, the entry is untouched, and the next `begin` has another sheet number |
| V15 | edge | slot 1 good and the `keyslot` row deleted, then the table dropped: opens with `sheet_ok: false`; with no entry: `NoKeyPossible` |
| V16 | happy | a file made with plain SQL from the bytes of section 8 (both tables, then `Journal::open`) opens with the vector key in slot 1 and `sheet_ok: true`, and by the vector words with an empty secret store. This test freezes version 1 |
| V17 | edge | a failure at each step of `finish` before the link leaves no `records.harvest`, and a retry with the same `Pending` succeeds; no `.new` file is left unless removal is what failed. A failure after the link: the next `start` is `Open` |
| V18 | negative | `printed` false: the right pair alone gives `Code(Count(2))`; another valid code gives `SheetWrong`; one unknown word gives its position; all eight words work. `printed` true: only the pair `ask` works |
| V19 | edge | each `recover` row of section 10 not covered above gives its result; a file locked by another connection gives `Io` |
| V20 | edge | two sharing violations, then success: `finish` succeeds; a `records.harvest` that appears just before the link is not replaced; no hard links: `rename` is used, and only when the target is absent |

## 12. Part A is done when
```
cargo clippy --locked -p harvest-core --all-targets -- -D warnings
cargo test --locked -p harvest-core
cargo llvm-cov --locked -p harvest-core --ignore-filename-regex 'core.src.(graph|journal|money)\.rs' --fail-under-lines 95 --fail-under-file-lines 95
python3 tools/privacy_guard.py --all --require-denylist
```
pass on the maintainer's Mac, and the `core` job of `ci.yml` passes on both systems. The coverage command is the one in `ci.yml` (use its version there if the reader's later part has landed), so `recovery.rs`, `slot.rs` and `vault.rs` each reach 95% of lines.

# Part B: app

## 13. Files
| File | Content |
|---|---|
| `Cargo.toml`, `Cargo.lock` | member `app/src-tauri`. `default-members` lists every member except `app/src-tauri` |
| `app/` `package.json`, `package-lock.json`, `index.html`, `vite.config.ts`, `tsconfig.json` | front end; scripts `check` (`tsc --noEmit`), `build` (`vite build`), `test` (`vitest run`), `tauri` (`tauri`). `build.assetsInlineLimit: 0`, so no asset becomes a `data:` address |
| `app/src/` `main.tsx`, `App.tsx`, `ipc.ts`, `messages.ts`, `clock.ts`, `theme.css`, `print.css` | entry, routing by state, typed calls, all wording, the date, tokens, sheet print style |
| `app/src/contract/` `states.json`, `setup.json`, `errors.json` | written by test A2; the front-end tests' fixtures |
| `app/src/shell/` `AppBar`, `Rail`, `StatusBar`, `Emblem`; `app/src/screens/` `Overview`, `NotReady`, `Setup`, `Recover`, `Problem` (all `.tsx`); `app/src/**/*.test.tsx` | the shell, its screens, their tests |
| `app/src/art/` four JPEGs | from `docs/design/redesign/art/`, cropped and saved as in `docs/design/redesign/review/build_review.py` (6 px sides, 8 px top and bottom, quality 80) |
| `app/src-tauri/` `Cargo.toml`, `build.rs`, `tauri.conf.json`, `capabilities/main.json`, `icons/` | package `harvest-app`, binary `harvest` (the command line's binary is `harvest-cli`). Icons come from the emblem through `tauri icon` |
| `app/src-tauri/src/` `main.rs`, `commands.rs`, `worker.rs`, `os_store.rs` | wiring, commands, vault thread, credential store |
| `.gitattributes`, `THIRD-PARTY.md` | add `app/src/contract/*.json -text`; add font licences (OFL) and artwork (public domain) |

`tauri.conf.json`: product `HARVEST`, identifier `io.github.tttsnb.harvest`, no `version` (taken from Cargo), `app.windows: []`, targets `nsis` and `app`, `nsis.installMode: "currentUser"`, `webviewInstallMode: embedBootstrapper` (it needs the internet only while installing on a PC without WebView2), `createUpdaterArtifacts: false`, macOS signing identity `-`.

The Windows half of `os_store.rs` cannot be compiled on a Mac. Write it here; Part C compiles, tests and corrects it.

## 14. Commands, codes and wording
All commands are async and answered by the worker. Each is a thin wrapper over a worker function that tests call without a window. No answer holds the data key, a path or a raw error text; nothing typed or shown is logged.

| Command | Answer |
|---|---|
| `app_state()` | `AppState = { screen: "first_run" \| "needs_code" \| "open" \| "problem", code?, sheet?, notices: string[], version, system: "windows" \| "macos", updates: "off" }` |
| `retry()` | unless the records are open, takes the lock if it is not held, runs `start` again and answers `AppState`. A pending set-up is kept if the answer is again `first_run` |
| `setup_begin()` | `{ words: string[8], sheet, ask }`. Repeated calls give the same code until `finish` succeeds, so a reload cannot void a printed sheet. Then the pending code is dropped and wiped |
| `setup_finish({ typed, printed })` | `AppState`, or `{ code, at? }` for `sheet_wrong`, `code_*` and `store_unavailable` |
| `recover({ typed })` | `AppState`, or `{ code, at? }` for `code_*` and `wrong_code` |

`busy`, `newer`, `damaged`, `no_key_possible` and `io` from any command become `AppState` with `screen: "problem"`. A set-up command outside `first_run`, or `recover` outside `needs_code`, answers `{ code: "wrong_state" }`, and the page asks for `app_state()` again.

Every code, with its wording. On a Mac, "Windows" reads "macOS" and "this PC" reads "this Mac".

| Code | Where | Text |
|---|---|---|
| `missing` | needs code | Windows no longer has the key to these records. Your recovery sheet will open them. |
| `mismatch` | needs code | The key stored in Windows does not fit these records. Your recovery sheet will open them. |
| `unavailable` | needs code; "Try again" comes first | Windows did not give HARVEST its key. Try again first. If that does not help, your recovery sheet will open the records. |
| `busy` | problem | HARVEST is already open, perhaps under another sign-in. Close it there, then try again. Nothing has been deleted. |
| `newer` | problem | These records were saved by a newer HARVEST. Install the newest version to open them. Nothing has been deleted. |
| `damaged` | problem | The records file is damaged, so HARVEST has left it as it is. If you have a backup, it and your recovery sheet can still open your records. Nothing has been deleted. |
| `no_key_possible` | problem | These records cannot be opened on this PC. If you have a backup, it and your recovery sheet can still open them. Nothing has been deleted. |
| `io` | problem | HARVEST could not read or write its records. Check that the disk is not full, then try again. Nothing has been deleted. |
| `sheet_wrong` | set-up form | That does not match. Compare your paper with the words on the screen. |
| `code_count` | either form | The code is eight words, letters only. Look for a missing or extra word, or a number inside a word. |
| `code_word` + `at` | either form | Word {at} is not one HARVEST uses. Check its spelling. |
| `code_checksum` | either form | One of the words is not right. Check each one against your sheet. |
| `wrong_code` | recovery form | This sheet does not open these records. Check that its number is {sheet}. If it is, the file may be damaged: try a backup if you have one. |
| `store_unavailable` | set-up form | Windows could not save the key. Try again. Your sheet is still good. |
| `wrong_state` | either form | This step is already done. |
| `sheet_damaged` | notice, when `sheet_ok` is false | Your recovery sheet can no longer open these records. They still open normally on this PC. Do not reset Windows or remove your Windows account. |
| `key_not_saved` | notice, when `key_saved` is false | HARVEST will ask for the sheet next time. |

Every problem screen has "Try again", which calls `retry()`.

## 15. Behaviours
**Folder.** Records live in `HARVEST Records` under the local app data folder (`%LOCALAPPDATA%`; `~/Library/Application Support` on macOS); debug builds use `HARVEST Records (development)`. This is neither the install folder nor the identifier folder, because Tauri's uninstaller can delete `%LOCALAPPDATA%\<identifier>`, and the records must survive that.

**One running copy.** The single-instance plugin is registered first: a second start brings the first window forward and exits. The vault lock beneath it also covers a second sign-in session.

**Threads.** One worker thread owns the vault and makes every credential call: the Windows store may report an entry written on one thread as missing on another. Argon2 and journal checks therefore never block the window.

**Slot 1.** One entry per store, so a second store never overwrites the first one's key.
- Windows: generic credential, target `HARVEST/data-key/<store id in hex>`, modifier `persistence = "Local"`. The crate's default, `Enterprise`, can roam to other computers.
- macOS: login keychain, service `io.github.tttsnb.harvest`, account `data-key-<store id in hex>`. "Deny" on its prompt, which may return after each local rebuild, is `Unavailable`.

**First run.** The approved First-time setup frame with the Spring panel (`Setup` in `docs/design/redesign/review/index.html`), with only the recovery-sheet step. The step list shows one entry, "Recovery sheet"; its title is "SETUP", and there is no step count, no "Skip to Overview" and no "Back". The other four steps arrive with their own tasks.
1. **Words view.** The approved title and text, the four pairs, the sheet number and the date, then: "Only this sheet will work. Destroy any earlier one. Do not save it as a file on this PC." Buttons: "Print recovery sheet" (`window.print()`; the print style prints only the sheet) and "Continue". The words cannot be selected (`user-select: none`), and there is no copy button. Printing is not enforced, because the app cannot know whether paper came out.
2. **Typing view.** The words are hidden. If `window.print()` was called since the page loaded, the label is "To confirm you have the printed sheet, type the third pair" (first to fourth, from `ask`) and `printed` is true. Otherwise it is "Type all eight words from your paper" and `printed` is false. Buttons: "Show the words again", which keeps what he typed, and "Finish and open Overview".

**Recovery screen.** The text for its code, the sheet number to look for, one field for eight words, "Open my records" and "Try again".

**Fields for recovery words** have `spellCheck={false}`, `autoComplete="off"`, `autoCorrect="off"` and `autoCapitalize="off"`.

**Date.** `app/src/clock.ts` exports `today()`; no other file uses `Date`. Components get the date through a provider. Every test supplies 2031-03-09 and expects that date; no test reads the machine's clock.

**Shell.** Look, sizes and colours follow `docs/design/redesign/review/index.html`: recoloured tokens from `MAP` in `build_review.py`; rail, art, cap and season-header styles from `shell.html`; Federo for headings, Inter for text, IBM Plex Mono for codes.
- **Rail**, no counts yet, with the season panel and its caption. RECORDS: Overview (autumn), Documents (spring), Needs review (summer), Transactions (summer). YEAR END: Tax forms (winter), Reports (winter), Export for accountant (autumn). APPLICATION: Settings (winter).
- **Overview:** the heading "Overview, tax year <year>"; the four steps (Add documents, Review transactions, Confirm tax forms, Export for accountant) as "Not started"; the four totals (Income received, Business expenses filed, Not yet filed, Reviewed so far) as "Nothing yet", not `$0.00`, which would be a claim; Statement coverage with its season headers and "No accounts yet"; Expenses by category, Needs your attention, and Tax forms and schedules with empty text. No invented name or number appears.
- **Other entries** open a page with the screen's name, its season and "This screen is not ready yet." Search, the year list (this calendar year only) and "Add documents" are visible and disabled with the same reason. The business name beside the year is left out.
- **Status bar:** "Records encrypted on this PC", "Inbox folder: not set up", "Last backup: none yet", then the version and "Updates: off". Notices stand above the screen and cannot be dismissed.
- **Window:** 1280 by 800, smallest 1024 by 700, no sideways scrolling at the smallest size. Everything works from the keyboard with visible focus, and moving between screens moves focus to the heading.

**No network, no copies.**
- Fonts, art and scripts are files in the app. `app.security.csp`: `default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self'; connect-src ipc: http://ipc.localhost; base-uri 'none'; form-action 'none'; object-src 'none'`. Vite's development server needs more: set `app.security.devCsp` for that and never loosen `csp`.
- The window is created in Rust with `incognito(true)`, `general_autofill_enabled(false)` and `browser_accelerator_keys(false)`. `on_navigation` refuses everything outside the app's own origin, `on_new_window` refuses every window, `on_download` every download. The page cancels `contextmenu`. The capability file grants the page one permission, `core:webview:allow-print`, on macOS only, where Tauri turns `window.print()` into a command.
- The window starts with `content_protected(true)`, which keeps it out of screenshots, screen sharing and Recall. Rust sets it true for `first_run` and `needs_code`. Only `app_state` answering `open` or `problem` sets it false; `retry`, `setup_finish` and `recover` never do, because the form that called them still shows typed words. The page calls `app_state` once more after that form has left the screen.

## 16. Tests
| ID | Kind | Test |
|---|---|---|
| A1 | happy | marked `ignored`: real credential save, load and delete; on Windows the persistence reads back as `Local` |
| A2 | happy | every `AppState` variant, the `setup_begin` answer and every `{ code, at? }`, serialised by the real types with version `0.0.0` and the vector of section 8, equal the files in `app/src/contract/`. With `HARVEST_WRITE_CONTRACT=1` the test writes them instead |
| A3 | negative | with an in-memory secret store and a temporary folder, make each error happen: no serialised answer contains `/`, `\`, the folder's name or the `Debug` text of an error |
| A4 | edge | `setup_begin` twice gives the same words; after `setup_finish` succeeds it answers `wrong_state`; `recover` while open answers `wrong_state` |
| A5 | edge | `retry` after a failed `setup_finish` keeps the same words; after a freed lock or a restored secret store it opens |
| U1 | happy | each state in `states.json` shows the right screen; rail groups, names and order are exact; the season matches the screen |
| U2 | negative | every code in the contract files has wording and `messages.ts` has no other; every problem text ends "Nothing has been deleted."; a wrong answer keeps the form and what he typed, and is announced |
| U3 | edge | React strict mode shows one code; the words leave the page on success and never reach web storage; the recovery fields have the four attributes; `contextmenu` is cancelled; Overview shows no digit except in the year, version and step numbers |
| U4 | edge | without a print the form asks for eight words and sends `printed: false`; after a print it asks for the pair in `ask` and sends `printed: true`; "Show the words again" shows the same words |
| U5 | edge | the built `dist` loads nothing from an outside address in HTML or CSS, and has the woff2 files of all three fonts (run after `build`) |

## 17. Part B is done when
These pass in the foreground, from the repository root, on the maintainer's Mac:
```
npm --prefix app ci
npm --prefix app run check
npm --prefix app run build
npm --prefix app run test
cargo clippy --locked -p harvest-app --all-targets -- -D warnings      # after the front end is built
cargo test --locked -p harvest-app -- --include-ignored
cargo tree --locked -p harvest-app -e normal --prefix none --target x86_64-pc-windows-msvc > target/tree.txt
! grep -E '^(reqwest|hyper|ureq|rustls|native-tls|openssl-sys|schannel|curl|curl-sys|oxhttp|tauri-plugin-updater) ' target/tree.txt
npm --prefix app run tauri -- build --bundles app
python3 tools/privacy_guard.py --all --require-denylist
```
Then the maintainer checks by hand: first run with and without printing, restart, and recovery after deleting the keychain entry; the print preview is one page with only the sheet; side by side with the review page at 1440 by 900, the shell is accepted. An app built on the maintainer's Mac holds personal folder paths and is never published.

# Part C: Windows

## 18. Files and limits
| File | Content |
|---|---|
| `app/src-tauri/src/webview.rs`, `main.rs`, `Cargo.toml`; `Cargo.lock` | section 19, its two calls from `main.rs`, the two Windows crates |
| `app/src-tauri/src/os_store.rs` | corrections to the Windows half only |
| `app/smoke/windows.ps1`, `walk.mjs`; `app/package.json`, `package-lock.json` | section 21; `playwright-core` |
| `.github/workflows/app.yml` | section 20 |

This part can only be tried on hosted runners. The brief says who pushes the branch and how many runs are allowed. Build section 19 first, then the standard-user install, because these two may not work.

**Stop and report**, never weaken or drop the check, if: the custom environment fails (the default sends dumps, so the app may not ship); the runner cannot install as a second user (fallback: the Windows 11 virtual machine of G8); the credential does not read back as `Local` (fallback: `CredWriteW` and `CredReadW` with `CRED_PERSIST_LOCAL_MACHINE`); `/DELETEAPPDATA` does not do what section 21 says.

## 19. Web view and crash reports
A crash dump could hold the recovery words or the data key. `webview.rs` is the only file with `unsafe` code.

- **WebView2** sends minidumps to Microsoft by default. On the main thread, before the window is made, build the environment as `create_environment` in `wry` 0.58.2 does (`src/webview2/mod.rs`): same default arguments (`--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection`), language and scroll bar style, plus `set_is_custom_crash_reporting_enabled(true)`. Pass the folder `%LOCALAPPDATA%\io.github.tttsnb.harvest` explicitly; an empty one puts browser data beside the program. Hand the result to `with_environment`. At each start delete `EBWebView\Crashpad\reports\*.dmp` in that folder.
- **HARVEST's own process.** Before anything else, `main` calls `WerAddExcludedApplication` for `harvest.exe` (current user) and `SetErrorMode(SEM_FAILCRITICALERRORS | SEM_NOGPFAULTERRORBOX)`.

## 20. `app.yml`
Runs on pull requests and pushes to `main`, with `permissions: contents: read`, no secrets and no release step.
- **web** (`ubuntu-latest`): `npm ci`, `check`, `build`, `test`.
- **windows** (`windows-latest`): front-end build; clippy and `cargo test --locked -p harvest-app -- --include-ignored`; `npm --prefix app run tauri -- build --bundles nsis`; the smoke test; then upload of the installer and `SHA256SUMS.txt` (`<hash>  <file name>`, LF line ends) as `harvest-windows-installer`, kept 14 days. A failed smoke test uploads nothing. So that no installer is built from a stranger's code and offered here, the upload runs only if `github.event_name == 'push' || github.event.pull_request.head.repo.full_name == github.repository`.
- **macos** (`macos-latest`): front-end build, clippy, tests without the ignored one, `npm --prefix app run tauri -- build --bundles app`.

## 21. Smoke test
`windows.ps1` runs these; any failure stops the job. Close the app before each uninstall and wait for the uninstaller's whole process tree.
1. The installer's manifest asks for `asInvoker`. A temporary standard user, not in Administrators, installs silently (`/S`) into its own profile and uninstalls. Its password never reaches the log. The runner's own account is an administrator, so its install proves nothing about rights.
2. The runner's account installs. Files are under `%LOCALAPPDATA%\HARVEST`; nothing is new in Program Files or the `HKLM` uninstall keys.
3. `walk.mjs` attaches to the installed app through `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=<free port>` and runs E1 to E4. It replaces `window.print` before touching the print button, because the real preview would hang the job. It never prints the words and takes no picture while they are shown.
4. Silent uninstall: the program folder is gone; the records file and the credential remain. Reinstall, start once, check that `%LOCALAPPDATA%\io.github.tttsnb.harvest` exists, close, uninstall with `/S /DELETEAPPDATA`: that folder is gone; the records file and the credential remain.

## 22. Tests
E tests need the installed app, so they cannot be red first.

| ID | Kind | Test |
|---|---|---|
| E1 | happy | first run: with print media emulated, the sheet is the only visible element; print, wrong pair refused, right pair opens Overview; closed and started again, it opens with no question; all three fonts report loaded; every page request goes to the app's own origins; `HKCU\Software\Microsoft\Windows\Windows Error Reporting\ExcludedApplications` has `harvest.exe` = 1 |
| E2 | edge | start a second copy: it exits within 10 seconds and one app process remains |
| E3 | negative | delete the credential: recovery screen; a bad word and a valid but wrong code are refused; the right words open Overview and the credential returns |
| E4 | edge | at 1024 by 700 no screen scrolls sideways |

## 23. Part C is done when
All three jobs of `app.yml` pass, `python3 tools/privacy_guard.py --all --require-denylist` reports 0 problems, and the downloaded installer matches its checksum:
```
gh run list --workflow app.yml --branch <branch> -L 1
gh run download <run id> -n harvest-windows-installer -D <empty folder>
cd <empty folder> && shasum -a 256 -c SHA256SUMS.txt
```

# Later task

## 24. Updater design (not built here)
No updater crate, key, address or setting is added by these parts. The later task adds `tauri-plugin-updater` 2.14.1 with `requireSignedVersion: true`, `installMode: "passive"`, the endpoint `https://github.com/TTTSNB/harvest/releases/latest/download/latest.json`, a check at start and once a day, and an install only when the user agrees and after a backup. `createUpdaterArtifacts` stays off, so the build server never needs the private key. The updater key is not Windows code signing: the installer is unsigned, so a downloaded copy is likely to show a SmartScreen warning, and Smart App Control may block it (PLAN section 10).

**The maintainer must:**
1. On their own computer, from `app/`, run `npm run tauri signer generate -- -w <private folder>/harvest-updater.key`, with the folder outside the repository, and set a strong password.
2. Keep the private key in two separate places, with the password stored apart from both. If the key is lost, installed copies can never update again and must be reinstalled by hand. If it leaks, someone else can sign an update. Never put the key or password in the repository, a GitHub secret, a message or a build log.
3. Hand over only the contents of `harvest-updater.key.pub`. That unlocks the updater task.
4. For each release, later: download the workflow's installer, compare its SHA-256 with the workflow's, run the privacy scan, then sign locally with `npm run tauri signer sign -- -f <key file> --app-version <version> <installer>`. Without the version option, `requireSignedVersion` rejects the update.
