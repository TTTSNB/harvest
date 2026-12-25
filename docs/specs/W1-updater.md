# W1-updater: how a new version reaches his PC

Plan: `docs/plan/PLAN.md` D7, D9, D15 to D20, section 3 (Network), gates G7 and G8, spike S5 ("updates itself"). Builds on `W0-shell` (worker, commands, smoke test), `W0-model` section 9 (record versions) and `W1-intake` sections 6 and 7 (backup, `rest`). It replaces `W0-shell` section 24. Written and reworked 2026-12-22, after an independent review. This file is public. Every example in it is invented.

**Questions for the maintainer: none.** What he has to do himself, and when, is in section 7.

## 1. Goal and parts
HARVEST says that an update is ready and what changed. He clicks once; it makes a backup, installs and opens again. Nothing the maintainer did not sign can be installed, and at every step there is a working app or a stated way back to one.

| Part | What | Needs on `main` |
|---|---|---|
| **0. Trials** (section 3) | what Windows really does, on a spike branch; results written into this file | nothing new |
| **A. Engine and release** (4 to 8) | crate `harvest-update`; `tools/release.py`; `release.yml`; one rehearsal | Part 0 |
| **B. App** (9 to 13) | commands, screens, start check, hand-over, update smoke test | Part A; all of `W1-intake`, which edits the same files |
| **C. Download page** (14) | one page | nothing; can be built alone |

One builder takes one part. Tests come first and are seen to fail on their assertion. In a builder's work each git change is one command with `git -C <absolute path>`.

## 2. Settled here, with the reason
| Choice | Why |
|---|---|
| **A small own updater, not `tauri-plugin-updater` 2.14.1** | Its signature check is sound, but (read in its source) its list, notes and address are unsigned, the download has no size limit and goes to memory, any host is accepted, nothing is kept and nothing checks the next start. It brings `reqwest`, `hyper` and `rustls`. Around it we would still write all but some forty lines |
| One signed list holds version, lowest version, notes, size and SHA-256 of the installer | One signature covers everything he is shown and everything that runs |
| Signed with the `tauri signer` pinned in `app/package-lock.json` | Minisign format, version in the signed comment, asks for the password itself |
| Two keys from the first release: main and spare | A lost or stolen main key can be replaced by an update instead of a visit |
| The way back is on disk and checked **before** the new version runs | It then needs no network and no maintainer |
| **Until an update is proved, nothing writes to the records** | Otherwise the new version could raise the record version, and the old one could not open them |
| The page asks for the state once a second; no events | As in `W1-intake`. The page gets no new permission |
| A bad 0.1.2 is answered by 0.1.3, never by offering 0.1.1 again | "Only newer" then has no exception |

# Part 0: trials

## 3. What Windows really does
Branch `spike/updater-windows`, never merged. Its own copy of `app.yml` runs on a push to it, on GitHub's Windows machine. It builds two installers, `0.0.1` and `0.0.2`, with `tauri build --config '{"version":"0.0.2"}'`.

| # | Trial | Passes when | If not |
|---|---|---|---|
| 0a | compile `ureq` with the settings of section 4 | it builds | `ureq` with `rustls` and `platform-verifier`; the allowed list of section 4 changes with it |
| 0b | fetch an `update.json`-sized file and an installer from a real public release with our redirect loop | right bytes; a limit one byte too small stops it; `http` is refused | the same change |
| 1 | start `0.0.2` with `std::process::Command` and `/P /UPDATE /R` from a program that exits at once | the installer goes on, installs, starts the app | the installer dies with its parent: `ShellExecuteW`, in `webview.rs`. Only the restart fails: E1 and E3 start the app themselves, and `/R` is proved on the virtual machine before the first release |
| 2 | the same on a file held open with `share_mode(FILE_SHARE_READ)`; meanwhile try to write, rename and delete it | it starts; the three attempts fail | the handle is closed just before the start; section 5 then names the gap |
| 4 | `0.0.1` over `0.0.2` with `/P /UPDATE`; then opened by hand, every page of the wizard written down | the older version runs; records, credential and shortcuts are as before | going back first runs the uninstaller with `/S /UPDATE`. If that fails too: no message box and no button; a bad update then means a call to the maintainer, and he decides whether that is acceptable |

The numbers 3, 5 and 6 are later trials (section 13). **Done 2026-12-22:** 0a, 0b, 1, 2 and 4 passed, and no fallback is used; see `docs/measurements/updater-on-windows.md`. This file is corrected by what was seen.

# Part A: engine and release

## 4. Files, crates, network
| File | Content |
|---|---|
| `crates/update/` `Cargo.toml`, `src/{lib,signed,decide,fetch,shelf,state,start}.rs`, `tests/`, `fixtures/state-1.json` | crate `harvest-update`; a workspace member and in `default-members` |
| `crates/update/examples/check.rs` | checks a list and an installer with the app's own code; used by `release.py` |
| `crates/update/keys/main.pub`, `spare.pub` | public keys, as `tauri signer` writes them. Empty until the maintainer hands them over: updates are then `off` |
| `tools/release.py`, `tools/test_release.py`; `docs/releases/<version>.json` | section 7; the notes, a list of 1 to 8 plain sentences |
| `tools/network_crates.sh` | the check below |
| `.github/workflows/release.yml`; `ci.yml`, `app.yml` | section 7; `ci.yml`: `-p harvest-update` in its clippy, test and coverage lines (both systems), and `test_release.py`; `app.yml`: the crate check, and `test_release.py --signer` in the `macos` job |
| `THIRD-PARTY.md`; `docs/specs/W0-shell.md` | the new crates; its section 24 becomes one line pointing here, and its crate check in section 17 becomes `tools/network_crates.sh` |

| Crate | Settings | Licence |
|---|---|---|
| `ureq` `=3.6.0` | no default features; `native-tls-no-default`. Proxy: none | MIT or Apache-2.0 |
| `minisign-verify` `=0.3.2` | none; it has no dependencies | MIT |
| `sha2` `=0.10.9`; `semver`, `serde`, `serde_json`, `base64` | the versions already in the tree, where there is one | MIT or Apache-2.0 |

**Which network crates are allowed.** This is the one place; other specs point here. `tools/network_crates.sh` lists, from `cargo tree --locked -p <crate> -e normal --prefix none --target x86_64-pc-windows-msvc`, every crate named in
```
attohttpc curl curl-sys h2 h3 hyper isahc minreq native-tls openssl openssl-sys oxhttp quinn reqwest
rustls schannel surf tauri-plugin-http tauri-plugin-updater tungstenite ureq
```
and fails unless the result is **exactly** `native-tls schannel ureq` for `harvest-app`, and nothing for `harvest-core`. Until Part B is merged, `harvest-app` must also give nothing: the expected line is in the script, and Part B changes it.

- **TLS** is Windows' own, with `RootCerts::PlatformVerifier`, set on the agent explicitly: with `native-tls-no-default` the default is a root list that is not compiled in, and `ureq` panics. A virus scanner that inspects traffic puts its certificate in the Windows store; a built-in list would refuse it and he would never get an update. The signature protects him either way.
- **One request** is a GET with `User-Agent: HARVEST`, no cookies, no version, no identifier. Redirects are followed by our own loop, at most 5, and each address is checked before anything connects. 10 seconds to connect, 30 seconds without a byte, 30 minutes in all.
- **Rules of an address** are one value, `Rules { scheme, hosts, port }`. `Web::new()` always has `GITHUB`: `https`, `github.com` or a name ending in `.githubusercontent.com`, port 443. The cargo feature `loopback`, which only the test build of section 12 turns on, adds `Web::loopback(port)`.

**What GitHub learns:** his internet address and the time, at each start and once a day; that the program calls itself HARVEST; and, when he updates, which versions he fetches. The "How it works" page says: "HARVEST asks GitHub when it starts, and once a day, whether there is a new version. GitHub sees your internet address, as with any website. Nothing about you or your records is sent." On a PC without WebView2 the installer also fetches that from Microsoft (`W0-shell` section 13).

## 5. The signed list
Every GitHub release has exactly three files: `HARVEST-setup.exe`, `update.json`, `SHA256SUMS.txt`.

`release.json`, the bytes that are signed:
```json
{"format":1,"app":"io.github.tttsnb.harvest","version":"0.1.2","from":"0.1.0","made":"2031-03-09",
 "commit":"<40 hex digits>","size":5845080,"sha256":"<64 hex digits>","notes":["Statements from a second bank layout are read."]}
```
`update.json`, the file that is fetched: `{"release":"<base64 of the bytes of release.json>","signature":"<content of release.json.sig>"}`. One file, because two requests around a release could bring a new list with an old signature.

**Addresses** are built by the app and never read from the list: `https://github.com/TTTSNB/harvest/releases/latest/download/update.json` for the newest, and `https://github.com/TTTSNB/harvest/releases/download/v<version>/` with `update.json` or `HARVEST-setup.exe` for one version.

**Checks, in this order.** Nothing from the list is used before 3 has passed.
1. `update.json` is at most 64 KiB.
2. It parses; both base64 texts decode.
3. The signature stands under one of the built-in keys. Old-style (not pre-hashed) signatures are refused.
4. The signed comment has `file:release.json` and `version:` equal to `version` inside. A signature the same key made for anything else is refused.
5. `app` is ours. `format` above 1: `by_hand`.
6. `version` and `from` are plain `x.y.z`; `made` is a date; `commit` and `sha256` are hex of their length; `size` is 1 byte to 300 MB; 1 to 8 notes of at most 200 characters, without control characters. The page shows them as text, never as HTML.

**Decision**, first match wins. The same function writes the version of every signed list it is given into `newest`, whatever it answers, so that no caller can forget it:

| Case | Answer |
|---|---|
| `version` not above the running one | up to date |
| `version` below the newest signed one ever seen here | ignore it; keep the offer there is |
| `version` was taken back on this PC | up to date, unless the records say `newer` |
| `version` failed to install twice here | `gave_up` |
| running version below `from` | `by_hand` |
| otherwise | ready |

**The installer** goes to a `.part` file; reading stops at `size` bytes plus one. Length and SHA-256 must both fit; then it is flushed and renamed. Anything else is deleted and fetched from the start next time. Before it is started it is hashed again and held until the app exits, so it cannot be changed in between. After that the running installer itself refuses writing and deleting; renaming is still possible.

| Attack | What stops it |
|---|---|
| GitHub account or repo taken over, files replaced | the app: no signature, no list. The worst **inside the app** is no update |
| the same, and he goes to the download page | **nothing technical.** The page, its button and `SHA256SUMS.txt` then belong to the thief too. The first install is protected by the maintainer, who is there and compares the checksum with his Mac. Later the kept installer comes first, and the page is used only with the maintainer on the phone, who does the same |
| an old signed version offered again | "only newer", and the newest version seen is remembered |
| a signed file under another version's name | the hash is in the signed list; the version is inside it and in the signed comment |
| the list is frozen | **not prevented.** Nobody can sign "nothing new" daily without a key on a server. Settings shows version and last check, and the maintainer knows which version he should have |
| a signed list the maintainer then did not publish | he signs only after trying the installer (section 7) |
| main key stolen **and** the repo taken over, or a position in his network that can answer for `github.com`; a program already running as this user | not prevented; the first ends when the spare key is used |

## 6. On his disk, and the start check
Folder `HARVEST Updates`, beside `HARVEST Records` in `%LOCALAPPDATA%`, so that no uninstall removes it. **He sees at most two programs in it:**

| Name | When |
|---|---|
| `HARVEST 0.1.2.exe` | the version he has; from the hand-over on, the new one |
| `Go back to HARVEST 0.1.1.exe` | the one before; only from the hand-over until the new version is proved |

Everything else is in its subfolder `internal`: `state.json`, the download until the hand-over, `before <version>` (section 10). At the hand-over the running version's installer gets its "Go back" name and the new one moves up beside it. `tidy`, at each start and after `judge`, puts the names right for what `Pending` says, also after a crash between the two. Proved deletes the "Go back" file: from then on the new version may write what the old one cannot open. **Proved is written, never inferred:** `proved` names the version that was seen to work. With neither `Pending` nor `proved` equal to the running version (a damaged field, a lost `state.json`), `tidy` touches nothing, and nothing is deleted or taken out of sight.

**`state.json`** is always written by one version and read by another. It holds versions, hashes, times and release notes only, and is not sealed, because it is read before the records are. It is replaced by write, flush, rename.
- `format` is 1. A higher number is never an error.
- Each field is read on its own: a damaged one becomes its default, the others stay. Fields a version does not know are kept and written back.
- `newest`, `taken_back`, `failed`, `proved` (a version) and `pending`, with all fields inside `pending`, never change name, form or meaning. New needs get new fields.
- `fixtures/state-1.json` is written by the first release and never edited; every later version must read it. `tests/frozen_1.rs` is a copy of the first release's reader, never edited either; it must read what today's code writes.

```rust
// signed.rs
pub struct Release { pub version: Version, pub from: Version, pub made: String, pub commit: String, pub size: u64, pub sha256: [u8; 32], pub notes: Vec<String> }
pub enum ListError { TooBig, Unreadable, NotSigned, WrongName, WrongApp, ByHand, Limits }
pub fn read(update_json: &[u8], keys: &[&str]) -> Result<Release, ListError>;
// state.rs. All times are given by the caller, here and in the app's loop
pub struct State { pub format: u32, pub newest: Option<Version>, pub taken_back: Option<Version>, pub failed: Option<(Version, u32)>,
    pub proved: Option<Version>,
    pub checked: Option<i64>, pub check_failed: Option<i64>, pub own: Option<Kept>, pub pending: Option<Pending>, pub note: Option<Note>,
    pub other: serde_json::Map<String, Value> /* unknown fields */ }
pub struct Kept { pub version: Version, pub size: u64, pub sha256: [u8; 32] }     pub struct Note { pub version: Version, pub notes: Vec<String> }
pub struct Pending { pub from: Version, pub to: Version, pub back: Kept, pub screen: String, pub starts: u32, pub going_back: bool }
// decide.rs
pub enum Verdict { UpToDate, Older, ByHand(Release), GaveUp(Release), Ready(Release) }
pub fn decide(running: &Version, state: &mut State, records_newer: bool, found: Release) -> Verdict;      // records `newest`
pub fn check_due(state: &State, now: i64) -> bool;      // 24 hours; 1 hour after a failure; a last check in the future counts as due
// fetch.rs
pub trait Source { fn get(&self, url: &str, limit: u64, to: &mut dyn Write, go_on: &dyn Fn(u64) -> bool) -> Result<(), FetchError>; }
pub enum FetchError { Offline, Refused(u16), WrongAddress, TooBig, Differs, Stopped, Disk(io::ErrorKind) }
pub fn allowed(url: &str, rules: &Rules) -> bool;       pub struct Web { /* Rules */ }
// shelf.rs
pub struct Shelf { /* folder */ }                        pub struct Held { /* open file, path */ }
impl Shelf {
    pub fn load(&self) -> State;    pub fn save(&self, s: &State) -> io::Result<()>;
    pub fn fetch(&self, r: &Release, from: &dyn Source, go_on: &dyn Fn(u64) -> bool) -> Result<Kept, FetchError>;
    pub fn hold(&self, k: &Kept) -> Option<Held>;        // hashed now, and kept open so that nobody can change it
    pub fn way_back(&self, running: &Version, s: &State) -> Option<Kept>;      // for `hand_over`; an older "Go back" file counts while `running` is not proved
    pub fn move_up(&self, new: &Kept, back: &Kept) -> io::Result<()>;    pub fn tidy(&self, running: &Version, s: &State) -> io::Result<()>;
}
// start.rs
pub enum Started { Normal, First, Again { back: Kept }, NotInstalled { wanted: Version }, WentBack }
pub fn on_start(running: &Version, state: &mut State) -> Started;      // unproved exactly while state.pending is there afterwards
pub fn hand_over(state: &mut State, running: &Version, new: Kept, back: Kept, screen: &str, notes: &[String]) -> Kept;
pub fn try_again(state: &mut State);      // "No, try again": drops a chosen going back
pub fn judge(running: &Version, screen: &str, state: &mut State) -> bool;      // proved, and written
```

**How the app knows it is healthy.** `Pending` is written before the hand-over. At each start, first thing in `setup` (order: `W1-intake` section 2), `on_start` compares:

| Found | Meaning | What happens |
|---|---|---|
| running = `to`, first start | just updated | starts, unproved |
| running = `to`, a later start, still unproved | it did not get as far as a screen, or going back did not work | Windows message box, before the web view is made: "HARVEST 0.1.2 did not open properly last time. Nothing has been deleted. Go back to HARVEST 0.1.1?" **Yes** / **No**, which tries again, drops a going back that was chosen and had failed, and is the default. The running version can then be proved as usual |
| running = `back`, and going back was chosen | it is back | `to` is marked as taken back; `Pending` is cleared; `went_back` |
| running = `from` | not installed, or put back by hand | `failed` counts `to`; `Pending` is cleared; `not_installed`. If `from` was itself unproved, it stays so, with the same `back` |
| anything else | another version, installed by hand | `Pending` is cleared |

**Proved** when the page has drawn itself, called `app_drawn()`, and the worker's screen is `open` or the same as before the update. It is judged again when the screen changes. Proved is written into `proved`. With no `Pending` (its record lost) only `open` writes it. Until then the page also shows a button, "Go back to HARVEST 0.1.1".

**The hold.** While an update is unproved nothing writes to the records. It is named in one place: `Worker::background(job)` refuses with `Held` until `Worker::release()`, which only `judge` causes. Intake, automatic backups and any later background work use `background` and nothing else, and start when released. Opening the records writes nothing. His own answers go the ordinary way; they cannot come before the page has drawn. So the version number of the records is still the old one whenever going back is offered.

**Going back** hands over the "Go back" installer (section 10, step 7), after closing the records if they are open. If that file is missing or changed, the box says: "The installer of HARVEST 0.1.1 is missing. Please call the person who looks after HARVEST." An update started while unproved keeps the older `back`, so the way back always leads to the last version that worked.

**If someone later runs an old installer by hand,** the old app may stop at `newer`; it deletes nothing and still offers updates from that screen.

## 7. Making a release
**Once, by the maintainer, before the first release:**
1. Make two keys, from `app/` after `npm ci`, each with its own long password. The spare goes straight to a USB stick, because Time Machine and disk snapshots keep what was once on the Mac:
   ```
   npm run tauri signer generate -- -w ~/harvest-keys/main.key
   npm run tauri signer generate -- -w /Volumes/<stick>/spare.key
   ```
2. Copy the spare to a second stick and the main key to a stick kept elsewhere. The main key is also in the Mac's backups; its password is what protects it. Passwords in the password manager and on paper, never beside a key. Never in the repository, a GitHub secret, a message or a log.
3. Hand over only the two `.pub` files; they become `crates/update/keys/`.
4. On GitHub: turn on immutable releases (a published release and its tag can then not be changed) and add a rule that protects tags `v*`. The script checks both. For his own account and every collaborator: two-factor sign-in, which the script cannot check.
5. The rehearsal, below.

**Each release:**
```
python3 tools/release.py prepare 0.1.2     # version in Cargo.toml and Cargo.lock, empty notes file; then a normal pull request
python3 tools/release.py tag 0.1.2         # after the merge: tag v0.1.2, pushed; release.yml builds
python3 tools/release.py fetch 0.1.2       # waits for the build, takes its installer and checks it; prints the checksum
#   now he installs exactly that file on a Windows machine and opens it
python3 tools/release.py draft 0.1.2       # asks whether he did; asks for the key's password; signs; makes a DRAFT release
python3 tools/release.py publish 0.1.2     # makes it public; cannot be undone
python3 tools/release.py confirm 0.1.2     # reads it back from the public address as the app does; can be repeated
```
The files stay in `~/harvest-releases/0.1.2/`. Needed on his Mac: `gh` (2.62 is enough), Rust, Node 22.22.2 or newer. The script runs `npm --prefix app ci` itself when `node_modules` is missing or older than the lock file. `--dry-run` does all reading and checking and prints each write it leaves out.

**It refuses, changing nothing, unless:**

| Command | All of these hold |
|---|---|
| all | `gh` is signed in; the working tree is clean; the version is `x.y.z`, 0.1.0 or above |
| `fetch`, `draft`, `publish`, `confirm` | the tag's commit is checked out, so that the check and the signer that run are the released ones: `git fetch origin tag v0.1.2 && git switch --detach v0.1.2`, and afterwards `git switch main` |
| `prepare` | the version is above every tag and release, drafts included; immutable releases and the tag rule are on |
| `tag` | `HEAD` equals `origin/main`; `ci` and `app` are green for that commit (the refusal names the run: `gh run view`; one that was cancelled by a later merge: `gh run rerun`); `Cargo.toml` and the notes fit; the secret `HARVEST_HELP_ADDRESS` is in the repository, because without it `release.yml` stops at once and the number is used up; the tag does not exist |
| `fetch` | the newest run of `release.yml` for that tag has this commit, came from a push of the tag and is green; the downloaded archive has the SHA-256 that GitHub states for that run's artifact; the installer fits `SHA256SUMS.txt`; the privacy scan finds nothing (a match under five letters counts only in readable text, because compressed bytes hold every short word by chance); no other installer of this version was fetched before (the same bytes: done; other bytes: it names the folder to move away) |
| `draft` | the installer still has the checksum of `fetch` and fits `SHA256SUMS.txt`; it shows the first 8 digits of the checksum and the date fetched, and he types the version he tried; the signing key is one of the two in that commit; `examples/check.rs` accepts the finished files. If there is a draft already: equal files, done; other files, it stops and names the command that removes the draft |
| `publish` | the two settings are still on; the draft has exactly the three files; downloaded again, they are byte for byte those of `draft` |

`confirm` changes nothing: it fetches through the newest address, compares, and says "public and right" or what differs. GitHub may need some minutes.

**When something goes wrong.** The build fails by chance: `gh run rerun`. It fails for a reason, or the installer is bad: the tag stays and **that version number is used up**; the repair gets the next one. Nothing was signed. The published version is bad: the next version repairs it. A published release is never deleted, because installed copies fetch their own version's installer from it.

It signs with `npm --prefix app run tauri signer sign -- -f <key> --app-version 0.1.2 <file>`, run in the terminal so that the tool asks for the password, with every `TAURI_SIGNING_*` and `TAURI_PRIVATE_*` variable removed. The script never sees the password. `draft` and `publish` are the maintainer's; no agent and no workflow runs them on the real repository.

**`release.yml`**, on tags `v*`, `windows-latest`, `contents: read`, no secrets, no cache: fails unless tag and `Cargo.toml` agree; the steps of `app.yml` up to and including its smoke test; the proof of section 12 (from Part B on); renames the installer to `HARVEST-setup.exe`; uploads it with `SHA256SUMS.txt`. It makes no release. Actions are pinned by commit. The build is not attested: he takes the file from the run through `gh`, an attestation would rest on the same trust in GitHub, and his signature is the root.

**The rehearsal** goes through everything, `publish` included, without using up a version. It is the maintainer's step, because it creates a public repository:
```
gh repo create <his account>/harvest-rehearsal --public
python3 tools/release.py rehearse <his account>/harvest-rehearsal
```
`rehearse` first checks what is here (`git`, `gh`, `npm`, `node` 22.22.2 or newer, `cargo`; `HARVEST_HELP_ADDRESS` in the environment) and that the repository is public and empty. It makes a copy of the source in a temporary folder with two throwaway keys in it and pushes it there. At its first stop it names the two settings and the secret `HARVEST_HELP_ADDRESS` with the command `printf %s "$HARVEST_HELP_ADDRESS" | gh secret set HARVEST_HELP_ADDRESS -R <repository>` (the address comes from the environment and is never printed), asks GitHub whether the secret's name and both settings are there, and does not go on until they are. It then runs the six commands against that repository, stopping where he has to act, and `confirm` is repeated for some minutes. Next it does the same for a second version and tries the way back (`W4-release` 3 E): `gh release edit v<first> --latest`, then, if GitHub refuses or the newest address does not follow, `gh release edit v<second> --prerelease`; each answer of GitHub is one sentence, and the last line names the way that worked, or says that only the next version number is left. When it stops, it names the step, its folder, the command to go on by hand and how to begin again. Throwaway keys are refused for `TTTSNB/harvest`, the real ones for anything else. Its installers are tried on the virtual machine only. Afterwards he deletes the repository. It is done once before the first release, and again after a change to `release.py` or `release.yml`.

**Time.** Measured today: `app` takes 9 to 11 minutes with its cache, `ci` about 5. Estimated from that: **a release** is 10 minutes of hands-on work plus 10 to try the installer, and 1 to 2 hours by the clock, because three builds follow one another (pull request, `main`, tag; the last without cache). Keys and settings, once: 30 minutes. The rehearsal, once: 30 minutes hands-on, 2 to 3 hours by the clock.

**If a key is lost or stolen**
- *Main key lost:* make a new pair, and release a version, signed with the spare, whose two keys are the spare and the new one.
- *Main key stolen:* the same, today, and check the GitHub account first. A PC that took the thief's update before is not saved by this.
- *Spare lost:* make a new one; the next release carries it.
- *Both lost:* installed copies stay as they are. New keys, and one install by hand with the maintainer; the records and their key in Windows remain.

## 8. Tests and done, Part A
Tests make throwaway keys at run time; the crate `minisign` 0.10 is a dev-dependency only. "Server" is a small one inside the test, on `127.0.0.1`, reached through `loopback`.

| ID | Kind | Test |
|---|---|---|
| S1 | happy | a list signed by main and one by spare are read. `test_release.py --signer`: the list builder of `release.py`, the pinned `tauri signer` with a throwaway key, then `check.rs` accept each other |
| S2 | negative | one flipped bit in each field, another key, an old-style signature, comment for another file or version, wrong `app`, no version in the comment, each limit of check 6: each its error |
| S3 | property | 20,000 random and mutated `update.json`: an error or a release that fits the limits; no panic |
| D1 | property | for random versions and states, `Ready` is always above the running one, never below the newest seen, never taken back unless the records are `newer`, never failed twice; 0.1.10 is above 0.1.9 |
| D2 | edge | `format` 2, `from` above the running version: `ByHand`; the clock set back: the check is due |
| F1 | happy | server: list, then installer, through two redirects; the bytes and the `User-Agent` are exact; no cookie comes back though the server set one |
| F2 | negative | tampered, cut short, one byte too long, endless, another version's file, a redirect to another host or scheme, a sixth redirect, 404, a stall: the right error, no `.exe`, no `.part` left |
| F3 | negative | **the release settings, without a network:** `Web::new()` refuses `http://github.com`, `https://127.0.0.1:<port>` of a listening server that then sees no connection, `github.com.example.com`, `examplegithubusercontent.com` and another port. Without the feature, `Web::loopback` does not exist (a build that must fail) |
| F4 | edge | disk full (a writer that fails); a stop half way; a `.part` left by a crash is replaced |
| H1 | edge | a file changed by one byte is not held. In `ci.yml` on Windows: a held file cannot be written, renamed or deleted |
| H2 | edge | after each step of update, failure, going back and proved, and a crash inside each, a listing of the folder: at most two `.exe`, at most one "Go back", and that one is `pending.back` |
| W1 | contract | `state-1.json` is read; the same with `format` 9 and unknown fields: all known fields are there, and the unknown ones survive a save. One field damaged: only that one is lost. `frozen_1.rs` reads today's output |
| T1 | happy | update, first start, proved; update, two unproved starts, go back; going back that fails, which stays unproved; an update on top of an unproved one, installed and not installed: the state after each step |
| T2 | property | random orders of start, crash, proved, hand install and lost state: going back is only ever offered to a kept version, never after proved; a version that failed twice is never `Ready` |
| L1 | negative | `test_release.py`, with stand-ins for `gh`, `git` and `npm` that replay answers recorded from the real ones: every refusal of section 7 leaves tag, draft and release as they were; `draft` and `confirm` twice; `--dry-run` runs no writing command |

**Done when** these pass on the Mac and in `ci.yml` on both systems: `cargo clippy --locked -p harvest-update --all-targets --all-features -- -D warnings`, `cargo test --locked -p harvest-update --all-features`, `cargo llvm-cov --locked -p harvest-update --all-features --fail-under-lines 95`, `python3 tools/test_release.py`, `tools/network_crates.sh`, and on the Mac `python3 tools/privacy_guard.py --all --require-denylist`. Then the rehearsal, before Part B is merged.

# Part B: app

**Settled while building:** `Updates` also has `reason` (why the backup did not work, a code of `W1-intake`), and there is a code `back_missing` for a "Go back" file that is gone. A failed go-back does not count as a failed install. If the pending way back is missing from disk, the installer of that version is fetched again. The smoke test chooses no backup place (that takes the system's window), so E1 goes through "Use a copy on this PC instead" and checks `internal/before 0.0.1`.

## 9. Files, permissions, commands
| File | Content |
|---|---|
| `app/src-tauri/src/updates.rs` | the update thread, the steps of section 10, the shared state |
| `app/src-tauri/src/worker.rs` | `background`, `release`, `Session::close_for_update`; `AppState.updates` goes |
| `app/src-tauri/src/{main,commands,webview}.rs`, `intake/`, `Cargo.toml`, `tauri.conf.json` | start check; commands; the message box (`webview.rs` stays the only file with `unsafe`); intake starts on release; feature `test-updates`, which turns on `loopback`; `allowDowngrades: true` |
| `app/src/contract/updates.json`, `states.json`; `ipc.ts`, `messages.ts`, `screens/Updates.tsx`, `shell/StatusBar.tsx`, tests | section 11 |
| `app/smoke/update.ps1`, `update.mjs`, `serve.mjs`, `proof.ps1`; `app.yml`, `release.yml`; `tools/network_crates.sh` | sections 12 and 13; `app.yml` also runs clippy and tests with `test-updates` |

**Permissions and content policy: no change.** `csp`, `devCsp` and the capability file stay byte for byte. The page cannot reach the network; Rust alone does. No Tauri plugin is added. `createUpdaterArtifacts` stays false.

The version now comes from `tauri::Context::package_info()`, so that a test build can carry another one. `Build.version` stays `&'static str`: `main` leaks the text once at start, and the worker tests do not change.

| Command | Answer |
|---|---|
| `update_state()` | `Updates`, from a shared value; never waits for the worker |
| `update_check()` | starts a check; `Updates` |
| `update_install({ version, copy_only })` | starts section 10; `Updates`. A version other than the one offered: `{ code: "wrong_state" }` |
| `update_go_back()` | only while unproved; `Updates` or `{ code: "wrong_state" }` |
| `update_note_read()`, `app_drawn()` | `Updates` |

```rust
pub struct Updates { pub state: UpState, pub running: String, pub last_check: Option<i64>, pub late: bool, pub offer: Option<Offer>, pub percent: Option<u8>,
    pub code: Option<Code>, pub note: Option<Note>, pub back: Option<String> }
pub enum UpState { Off, Idle, Checking, Ready, Downloading, BackingUp, Installing }          // snake_case
pub struct Offer { pub version: String, pub made: String, pub megabytes: u32, pub notes: Vec<String> }
```
`Code` gains the codes of section 11. No answer holds a path or an error text.

**When it checks.** On its own thread: 30 seconds after `app_drawn()`, then when `check_due` says so, looked at once an hour. The loop gets its clock from outside. It never blocks a screen and never opens a window. A failed check is silent; `late` is true after 14 days without a good one. There is no setting.

**macOS, and every debug build:** `state: "off"`, no thread, no request. The library and its tests run on the Mac; the hand-over compiles only for Windows.

## 10. From the click to the new version
The update thread leads; whatever touches the records in steps 3 to 6 is a job on the worker.

| Step | What happens | If it fails (the app stays open, nothing is changed) |
|---|---|---|
| 1. Look | 1 GB is free | `disk_full` |
| 2. Download | the new installer. If the running version's own is not there: its `update.json` and installer, checked the same way, with `version` equal to the running one | `offline`, `not_genuine`, `disk_full`, `no_way_back` |
| 3. Rest | `Intake::rest()`: nothing new is taken, the file in hand is finished. The queue is worked out again at the next start; every answer he gave is already in the journal | not quiet after 60 seconds: `still_busy` |
| 4. Backup | `Backup::make`, or the plain copy, below | `backup_needed` |
| 5. Mark | `Pending` and the notes, written and flushed; then both installers get their names | `disk_full` |
| 6. Close | the worker drops the records, then the lock | |
| 7. Hand over | the installer is held (only now, under its final name: a held file cannot be renamed, not even by HARVEST) and started with `/P /UPDATE /R`; if that worked the app exits at once | `installer_blocked` |

After a failure in steps 3 to 7 the records are opened again if they were closed, the names and `Pending` are put back, and intake goes on. From step 3 to the exit, commands that change something answer `wrong_state`, and the page shows "Installing. HARVEST will close and open again by itself." A page with text typed and not saved registers with `unsaved()` in `ipc.ts`; "Update now" then first says "You have not finished {screen}. Finish it first, or update and type it again." Closing the window during steps 1 to 4 stops the update.

**The backup, by screen**

| Screen | Before the update |
|---|---|
| `open` | `Backup::make` of `W1-intake` must answer `Good`; missing documents it counts do not stop the update. `Backup::check` is not called. If it fails, he may click "Use a copy on this PC instead" (`copy_only`), so that a broken backup can never block the update that repairs it |
| `open` with `copy_only`; `needs_code`; `problem` | the **plain copy** |
| `problem` with `busy` | no update: another copy is using the records |
| `first_run` | nothing to back up |

**The plain copy.** The worker first closes the records and keeps the lock; only then `records.harvest` and, if present, `-wal` are copied to `internal/before <version>`, flushed, and read back by size and hash. A file copied while the records are open could be torn. The newest two are kept.

**What the installer does** (Tauri's NSIS template, `tauri-bundler` 2.11.1): `/P` shows a progress bar and no questions, `/UPDATE` keeps the shortcuts, `/R` starts the app after success, only then, as the normal user. It writes over the program file in place. Seen: an installer ended while writing leaves `harvest.exe` empty or half written, and the registry still names the old version; running either kept installer again repairs it.

| After the hand-over | What he sees, and the way back |
|---|---|
| A file is held by a virus scanner | not known yet (trial 5). In its template the installer, with `/P`, ends programs that hold `harvest.exe` without asking, and stops with a message if it cannot |
| The installer is stopped before writing | HARVEST does not open by itself. He opens it: the old version, with `not_installed` |
| Power fails while it writes; the new program is blocked or removed | HARVEST does not open: by hand |
| The new app draws nothing, or the records no longer open | section 6: the message box, or the button |

**By hand.** These words are in the getting-started email, which he is asked to print and keep with his recovery sheet, and on the download page:
> If HARVEST does not open after an update, your records are safe. They are kept in another place.
> 1. Press the Windows key and R together. Type `%LOCALAPPDATA%\HARVEST Updates` and press Enter.
> 2. Open the file whose name **begins with "HARVEST"**. Press the button that is already marked each time (Next, and if asked Uninstall and Close). Change nothing and tick nothing. Press Finish at the end. HARVEST then opens.
> 3. If HARVEST still does not open, do the same with the file that **begins with "Go back"**. It may say that a newer version is installed and advise against it, or that this version is already installed. Both are expected. Never choose "Uninstall HARVEST".
> 4. If that does not help, call the person who looks after HARVEST. Do not download it again without them.

Step 2 comes first because the new version is the one he should have. After a cut the program file may be empty or half written; either installer writes it again. The words were seen in trial 4. Every choice that is already marked installed the right version and kept records, key and shortcuts; when the version is the same, "Add/Reinstall components" is marked and needs nothing more.

## 11. What he sees
- **Status bar:** "Updates: none waiting", "Update ready" (a button to Settings), or "Updates: last checked {date}" when `late`. With `off`: "Updates: off".
- **Overview:** one line under "Needs your attention": "HARVEST {version} is ready. See what changed." No pop-up, no count-down, no reminder.
- **Settings, "Updates":** the running version, the last check, "Check now". Nothing is downloaded before his click. When one is ready: "HARVEST {version}, {date}", the notes as a list, "Update now" and "It makes a backup, installs, and opens again. This takes a few minutes. You can wait as long as you like."
- **Problem and recovery screens:** the same block below their own text.
- **After an update:** "HARVEST was updated to {version}." with the notes and "OK", above Overview until he clicks.

| Code | Text |
|---|---|
| `offline` | HARVEST could not reach GitHub, where its updates are kept. Check the internet connection and try again. |
| `not_genuine` | This update does not carry the right signature, so HARVEST did not install it. Nothing was changed. Please tell the person who looks after HARVEST. |
| `by_hand` | This update has to be installed by hand. Please ask the person who looks after HARVEST. |
| `gave_up` | HARVEST {version} could not be installed twice, so HARVEST will not try it again. You can go on working. Please tell the person who looks after HARVEST. |
| `disk_full` | There is not enough free space for the update. Free 1 GB, then try again. |
| `no_way_back` | HARVEST could not fetch the installer of the version you have now, which it keeps in case the new one does not work. Nothing was changed. Try again tomorrow. If it says this again, tell the person who looks after HARVEST. |
| `still_busy` | HARVEST is still reading a file. Try again in a few minutes. If it says this again, close HARVEST and open it again; it will then skip that file, and you can update. |
| `backup_needed` | The backup did not work: {the text of `W1-intake` for its reason} You can also go on with a copy of your records on this PC. |
| `installer_blocked` | Windows or your virus scanner did not let the installer start. HARVEST was not changed. Try again; if it happens twice, tell the person who looks after HARVEST. |
| `not_installed` | The update was not installed. You still have HARVEST {version}, and your records are as they were. |
| `went_back` | You are back on HARVEST {version}. The next update will be offered when it is ready. |

`not_genuine` from a daily check shows only in Settings. `installer_blocked` counts as a failed install of that version.

## 12. Test builds and their key
- Feature `test-updates` of `harvest-app`, off by default. With it, and only then: the one key is `env!("HARVEST_TEST_KEY")`; the address is `http://127.0.0.1:<port>` from the environment variable `HARVEST_TEST_UPDATES`; the title is "HARVEST TEST BUILD"; records and updates go to folders ending in `(test)`; the program contains the text `harvest-test-updates-build`; and it exits at once unless its version is `0.0.x`.
- The test key is made by `tauri signer generate --ci` inside the job and dies with the runner. None is in the repository.
- **Proof for each release.** `proof.ps1`, in `release.yml`, looks into the installed `harvest.exe`: that text is absent, both public keys and `https://github.com/TTTSNB/harvest/` are present; empty key files fail in `release.yml` and are skipped in `app.yml`. `app.yml` runs it on the release build, where it must pass, and on a test build, where it must fail. A release is never `0.0.x` (`release.py`), and a test build never anything else.

## 13. Tests and done, Part B
| ID | Kind | Test |
|---|---|---|
| A1 | happy | every `Updates` answer equals the contract file; none contains `/`, `\`, `http` or an error's text |
| A2 | crash | with stand-ins for source, backup and installer: a failure at each step of section 10 leaves the records open, the file names, `Pending` and intake as before, and its code; the installer is never called before `Good` or a checked copy |
| A3 | edge | each row of "by screen". The plain copy on `open` while another thread keeps sending answers: each is refused or in the copy, and the copy opens with the same graph; with a `-wal` too |
| A4 | edge | given clock, a source that hangs: `app_state` and `update_state` answer at once; the first check is 30 seconds after `app_drawn()`, the next after 24 hours, 1 hour after a failure; `late` from day 14 |
| A5 | **the hold** | a real journal, 5 files waiting in the inbox, a model that would use a newer term. An unproved start, one hour of the given clock: journal length, head and record version are unchanged, no backup is made. After `app_drawn()` on `open`: all 5 are taken in. On `problem`: still nothing |
| A6 | edge | `no_way_back`: its own release is 404 or not genuine: no backup, no hand-over; its own installer already kept: no request for it |
| U1 | happy | each state and code has its wording; the notes show `<b>` as text; "Update now" sends the version shown |
| U2 | edge | `unsaved()` holds the update back; two clicks start one update; nothing takes the focus when an update becomes ready |
| E1 | happy, Windows | A `0.0.1` and B `0.0.2` with `test-updates`. Install A, set up, "Check now", read the notes, "Update now" on the real screen. Within 3 minutes B runs, shows its note, opens the same records without a question, and the backup is there. One `.exe` is left in the folder |
| E2 | negative, Windows | the server gives a tampered, a cut and an older file: A stays, with the right text |
| E3 | crash, Windows | `0.0.3`, built to exit before it draws, with a file waiting in the inbox: the second start shows the message box; "Yes" brings back `0.0.2`, which opens the records; `0.0.3` is not offered again |
| E4 | edge, Windows | the installer is stopped at once: A opens with `not_installed`; after the second time `gave_up` |

The E tests run in `app.yml` after the existing smoke test. **Done when** the commands of `W0-shell` section 17, all jobs of `app.yml` and the privacy guard pass; then, on the Windows 11 virtual machine, one update between two real releases, `0.1.0` to `0.1.1` (S5, G8).

**Trials for Part B**, on the virtual machine: **3**, is a file HARVEST wrote marked as downloaded, and does a warning appear (expected: neither; otherwise the text at "Update now" prepares him). **5**, keep `harvest.exe` open without sharing during `/P` (a question with "Retry", the old program whole). **6**, cut the power while files are written, then follow "By hand" word for word. Start HARVEST by hand while the installer writes (does the old program start, does the installer then fail, what is on the screen). Trial 1 is repeated there with an ordinary user.

**After the review of Part B**, and where it differs from the text above:
- `windows-update` is a job of its own; it reads the cache and never saves it.
- A start by a version other than the one being installed, while that installer still runs (its process id and start time are kept; if that cannot be told, 2 minutes from the hand-over), shows "HARVEST is being updated. It opens by itself in a moment." and ends without touching anything.
- A version that runs with no `Pending`, not recorded as proved, while an older installer lies ready, takes the hold and the proof as after an update.
- The names follow what is true at every start (`Shelf::true_names`), also with no `Pending` and no proof.
- A way back that Windows will not start is said in a box and HARVEST closes; the next start asks again.
- "Update now" installs the version he saw, or shows the newer offer.
- The words of sections 6 and 11 are those of the review; new codes `could_not_prepare`, `copy_failed`. There is no switch for checking, so the sentence about GitHub stands in the "Updates" block.

# Part C: download page

## 14. The page
`site/index.html`, one plain page without scripts, cookies or counters, put on GitHub Pages at `https://tttsnb.github.io/harvest/` by `.github/workflows/pages.yml` (only when `site/` changes on `main`; the maintainer turns Pages on). Its button is `https://github.com/TTTSNB/harvest/releases/latest/download/HARVEST-setup.exe`, so it needs no change for a release. In this order:
1. "HARVEST for Windows. It keeps the papers of a small rental business in order. Your records stay on your PC." Button: "Download HARVEST".
2. "Please install HARVEST together with the person who looks after it for you. They can check that the file is the right one." Then: "Open the downloaded file. No administrator password is needed."
3. "**Windows may say 'Windows protected your PC'.** Windows shows this for programs that few people have downloaded. HARVEST is new and does not have a paid certificate yet. The message does not mean that Windows found something wrong, and it does not mean that Windows has checked it. Go on only when the person who looks after HARVEST says so: choose 'More info', then 'Run anyway'. If you are not sure, stop and ask them."
4. "**If Windows says that Smart App Control blocked it,** HARVEST cannot be installed on this PC for now. Please leave Smart App Control as it is and tell them. HARVEST will need a certificate first."
5. "By hand", the words of section 10.
6. Small print: "To check the file: its SHA-256 is in `SHA256SUMS.txt` beside each release", with a link to all versions.

It never advises switching off a protection. The maintainer compares `Get-FileHash` on the PC with `~/harvest-releases/<version>/` on his Mac, not with the page.

**Microsoft's pages** (read 2026-12-22; Learn, "SmartScreen reputation for Windows app developers", and Support, "Smart App Control Frequently Asked Questions"): an unsigned file shows "Windows protected your PC", and its reputation starts at zero with every version. Smart App Control blocks an unsigned app that its service cannot vouch for, checks every program and not only downloaded ones, and has no exception for one app. If it is on, on his PC, code signing comes before the first install (PLAN section 10).

**Done when** the page loads nothing from elsewhere, works at 360 pixels width and with a keyboard, its button's address answers after the first release, and the maintainer has read it.

# All parts

## 15. Out of scope, facts and risks
**Out of scope:** code signing, build attestations, reading Smart App Control's state, a proxy, updates without a click, small difference downloads, a beta channel, Windows on ARM, updates of the local model, a macOS release.

**Verified on the Mac, 2026-12-22**

| Claim | How |
|---|---|
| The pinned `tauri signer` and `minisign-verify` 0.3.2 fit together; the comment reads `file:release.json`, `version:0.0.2`; a changed byte and another key are refused | small program, throwaway keys |
| `ureq` 3.6.0: `https` only, no automatic redirects, body limit, system certificates | the same program, against a real GitHub release. Compiled and run on Windows (trials 0a, 0b) |
| The newest address leads through two redirects to `release-assets.githubusercontent.com`; GitHub offers cookies on the way | `curl` and the same program |
| The crate check gives `native-tls schannel ureq` for that program's Windows tree; nothing for the app and core of `e5d859a` | run |
| With `gh` 2.62: run, commit, event and result can be read, and the downloaded archive has the SHA-256 GitHub states; the immutable-releases setting can be read (off today) | run, on this repository |
| The plugin table; the installer's switches (also seen, trials 1 and 4); the version taken from the configuration | source of `tauri-plugin-updater` 2.14.1, `tauri-bundler` 2.11.1, `tauri-codegen` 2.8.1 |
| Immutable releases: draft first, then publish, then locked | GitHub's documentation, through search |

**Risks**
- *Windows or a virus scanner may block or remove an unsigned new program after the install.* Smart App Control may also turn itself on between two updates. Then only "By hand" and the maintainer help. The lasting answer is code signing.
- *A file that hangs the reader blocks an update until he restarts* (`W1-intake` section 8). `still_busy` says so.
- *A quick shutdown before the first screen* looks like a failed start: the box appears once, and its default is to go on.
- *GitHub may change its download host.* Another name than `githubusercontent.com` would end updates until an install by hand.
- *Three more Windows builds in `app.yml`* cost time. They share one target folder; if the job passes 45 minutes, the update test becomes its own job.
