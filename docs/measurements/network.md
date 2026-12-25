# What the running program connects to (W4-release task T5, gate G7)

"How it works" tells him that his records stay on his PC. This file is how that is watched: the installed program, run by the Windows smoke test, is observed from outside. All data of the test is invented. Plan: `docs/specs/W4-release.md`.

## What is watched, and how

`app/smoke/network.ps1` runs beside the whole of `app/smoke/windows.ps1`. `windows.ps1` starts it before step 1, stops it after step 4 (a file `stop` in its folder), and stops it also when a step fails (a `trap`), so that the log holds what was seen up to the failure. The report is printed in the job's log.

Once a second it:

1. Lists the processes of the machine and keeps those of HARVEST: `harvest.exe`, every process below it (the whole tree), and every `msedgewebview2.exe` whose command line holds `io.github.tttsnb.harvest`, the folder of HARVEST's web view. The WebView2 programs of other applications are not counted.
2. Names the role of a process: `app` for `harvest.exe`; for the web view the `--type=` of its command line (`browser` when there is none, `renderer`, `gpu-process`, `utility/network.mojom.NetworkService`, ...).
3. Reads `Get-NetTCPConnection` and `Get-NetUDPEndpoint` for those process ids, and notes each remote address and port with the program, the role, the first and the last time it was seen.
4. Reads `Get-DnsClientCache`, keeps every address with its names across all seconds (the cache forgets), and follows CNAME records back to the name that was asked for. An address is shown with all its names.

Loopback (`127.*`, `::1`) is listed apart: the test drives the page through a debugging port.

## The rule

| Who | Allowed | Everything else |
|---|---|---|
| `harvest.exe`, ordinary build (updates off: its key file is empty) | nothing, not even a UDP endpoint | FAULT |
| `harvest.exe`, build with updates on (`-Updates`) | TCP port 443 to `github.com` and `*.githubusercontent.com`, and only after its first window is shown | FAULT |
| the web view | TCP port 80 or 443 to Microsoft's names: `*.microsoft.com`, `*.skype.com`, `*.msedge.net` | FAULT |

A name that points to one of these through a CNAME may be a content network (the `$Carriers` list of the script, each with its reason); an address that carries a name outside both lists is a FAULT. An address without a name in the DNS cache is a FAULT, unless it is in `$KnownAddresses` of the script, which is empty and takes an entry only with its reason. Each FAULT line gives the program, the role, the address, the name and the time.

The watch is never quiet. These are FAULTs too: `harvest.exe` or the web view never seen; fewer than 3 samples; a sample that failed; the watcher ended before it was stopped; **no connection seen on loopback at all** (the test's own debugging port must show: if it does not, the watcher cannot see sockets). A UDP endpoint of the web view is listed but is not a FAULT, because no remote can be read (see below).

`-Updates` exists and is tested by no job yet: the `windows-update` job (`update.ps1`) points the program at a loopback stand-in, not at GitHub, so a run there would show loopback only. The rule for a build with updates on becomes live when a run of the release build, with its keys, is watched; `update.ps1` or a step of the release job then passes `-Updates`.

## What it cannot see

- A connection shorter than a second, if it begins and ends between two samples.
- What is inside an encrypted connection. A name and a port are known; the content is not. That nothing about his records is in a connection to Microsoft is argued from the program (the page's Content Security Policy, `connect-src ipc: http://ipc.localhost`, lets the page open no connection of its own) and from Microsoft's description, not seen here.
- The remote of a UDP socket (`Get-NetUDPEndpoint` has the local side only). QUIC and mDNS would show as endpoints with no address.
- The DNS name behind an address when the cache lacked it; the cache is that of the whole machine, so a name may come from another program of the runner.
- Anything of another process: the WebView2 Runtime's own updater (`MicrosoftEdgeUpdate.exe`) is not a child of `harvest.exe`, and Windows services (time, certificate revocation, Defender) act on their own. The installer's download of the runtime, where it is missing, is the installer's, not the program's.
- Anything before the watch starts, and the machine's other users.

## What was seen

| Process (program, role) | Remote | Names | Port | Seen in run: (filled in by the maintainer) |
|---|---|---|---|---|
| harvest.exe, app | (none expected) | | | seen in run: (filled in by the maintainer) |
| msedgewebview2.exe, browser | | | | seen in run: (filled in by the maintainer) |
| msedgewebview2.exe, utility/network.mojom.NetworkService | | | | seen in run: (filled in by the maintainer) |
| msedgewebview2.exe, other roles | | | | seen in run: (filled in by the maintainer) |
| UDP endpoints | | | | seen in run: (filled in by the maintainer) |
| Loopback | 127.0.0.1, the debugging port | | | seen in run: (filled in by the maintainer) |

## What the web view is known to connect to, and what the app can turn off

The sources describe Microsoft Edge and WebView2 in general; which of them this app's web view really does is what the table above is for. Sources: **[E]** Microsoft Learn, "Allowlist for Microsoft Edge endpoints" (learn.microsoft.com/en-us/deployedge/microsoft-edge-security-endpoints); **[P]** Microsoft Learn, "Data and privacy in WebView2" (learn.microsoft.com/en-us/microsoft-edge/webview2/concepts/data-privacy).

Flags the app passes today (`app/src-tauri/src/webview.rs`, `environment()`): `--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection` as additional browser arguments; browser extensions off; `set_is_custom_crash_reporting_enabled(true)`; and a page Content Security Policy that allows no outside connection (`tauri.conf.json`). It does not call `IsReputationCheckingRequired`, sets no policy, and passes no switch against background networking or component updates.

| Connection | What it is for | Source | Can the app turn it off by a documented switch? |
|---|---|---|---|
| Crash dumps to Microsoft (Watson) | A crashed web view process makes a minidump and sends it | [P] "Custom crash reporting" | Yes, and **it already does**: `IsCustomCrashReportingEnabled` is true, so "Windows won't send crash data to the Microsoft endpoint" |
| Diagnostic data (Chromium and Edge telemetry, Windows data reporting) | Optional: API and SDK usage, creation failures, browser events relevant to WebView2; and required data "necessary to maintain performance and reliability" | [P] "Optional diagnostic data" | The optional part follows the Windows setting Diagnostic data, which is his, not the app's. The required part no: "you don't have control of overall diagnostic data collection" |
| Microsoft Defender SmartScreen: `*.smartscreen.microsoft.com`, `*.smartscreen-prod.microsoft.com`, `*.urs.microsoft.com` | Reputation checks of the sites and downloads the web view opens | [E] "Microsoft Defender SmartScreen services"; [P] "SmartScreen" | Yes: `IsReputationCheckingRequired = false`. **The app does not call it.** It passes the Chromium feature name `msSmartScreenProtection` instead, which these pages do not document, so that it does what the code's wording says ("turns off") is not shown by them. The run says |
| Update service `msedge.api.cdp.microsoft.com` and downloads from `*.dl.delivery.mp.microsoft.com` | Edge and its runtime checking for and loading updates; the evergreen WebView2 Runtime updates itself through Microsoft Edge Update | [E] "Update Service", "Download locations" | Not by a flag this app can pass. A machine policy would, which a standard user's install cannot write (HKLM) |
| Experimentation and configuration `config.edge.skype.com` | Feature flags and settings fetched by the browser | [E] "Experimentation and Configuration service" | No documented switch found |
| `edge.microsoft.com` | "Other browser support services": tracking protection data, certificate revocation lists, component updates, spellcheck dictionaries, autofill, extension store | [E] "Other browser support services" | Extensions are off (`set_are_browser_extensions_enabled(false)`). For the rest no documented switch found |
| Sync, sign-in, passkeys, Copilot, address-bar suggestions, Rewards, feedback, import | Features of the Edge browser | [E] | Not features of a window with a fixed page and no address bar. [P] says "all other services in edge://settings/privacy are turned off, for WebView2". Seeing one in a run would be a surprise worth a note |

**Proposed, not changed:** (1) call `put_IsReputationCheckingRequired(false)` on the web view's settings, which is documented, and keep or drop the `msSmartScreenProtection` argument after a run shows what it did; (2) only if the run shows `edge.microsoft.com` or the update service reached from the web view, try Chromium switches against background networking and component updates (`--disable-background-networking`, `--disable-component-update`) in the same argument string, and read the run again. These are Chromium switches that Microsoft's pages do not document for WebView2: they are tried, not relied on. (3) Nothing for diagnostic data: it is Windows's setting; the page already says so.

## The sentences, held against this

`app/src/screens/help/how.json` (the page "How it works"), `app/src/updateMessages.ts`, `app/src/messages.ts`. A test ties each sentence of "How it works" to its place in the code (`how_tests.rs`): a changed sentence has to change there too.

| Sentence | Stays true if the web view talks to Microsoft? | Proposed wording |
|---|---|---|
| `online`: "No. It does not send your records to ChatGPT or any other online AI. Reading, sorting and adding up all happen on your own PC, in fixed steps that can be checked." | Yes. It says nothing of Microsoft, and the page can open no connection of its own. | none |
| `never`: "It never sends anything to your accountant." | Yes. | none |
| `where`: "On this PC, locked with a key that Windows keeps for you, and in the backup place you chose. ... If that place is a Google Drive folder, Google's own app uploads the locked backup." | Yes. The records are not in the web view's connections as far as the program is built (the page holds what he sees, and Microsoft describes diagnostics, not page content). Encrypted, so not seen. | none |
| `ai`: "No. HARVEST follows fixed rules ... There is no AI model in it." | Yes. | none |
| `network`, first sentence: "HARVEST asks GitHub when it starts, and once a day, whether there is a new version." | **No, in a build with updates off** (the ordinary build, its key file empty): `harvest.exe` connects to nothing, and the page says it does. The Updates screen is hidden then (`Updates.tsx`), but "How it works" is not. True in a build with the keys. | Settle by the release: a release build always has the keys, and the gate runs it with `-Updates`. If a build without keys can reach a user, the least change is "HARVEST can ask GitHub ..." with the test of `how_tests.rs` changed to follow. Not both truths in one fixed text otherwise |
| `network`: "GitHub sees your internet address, as with any website. Nothing about you or your records is sent." | Yes. The request carries the program name `HARVEST` as user agent (`fetch.rs`) and the address. | "... sees your internet address and that the program is HARVEST, as with any website. Nothing about you or your records is sent." (only if "nothing about you" is held to include the name of the program) |
| `network`: "The Microsoft component that draws HARVEST's window may send Microsoft basic diagnostic data." | **Only partly.** The web view also reaches Microsoft's servers by itself for its own settings, updates and certificate lists ([E]), and that is not diagnostic data. It is the sentence the table above puts to the run. | "The Microsoft component that draws HARVEST's window connects to Microsoft by itself, for example to check its own settings and updates, and may send Microsoft diagnostic data about how it runs. HARVEST does not send your records there." |
| `network`: "HARVEST keeps its own crash reports on this PC and turns off what it can." | First half: yes (`IsCustomCrashReportingEnabled`). Second half: **not yet**: a documented switch exists, `IsReputationCheckingRequired`, and is not set. | Either set it (proposal 1), or "... and turns off some of what it can." |
| `network`: "Google Drive is handled by Google's own app. If you report a problem, you send that email yourself." | Yes. | none |
| Updates screen, `github` (`updateMessages.ts`): the same first and second sentences as above. | As above; shown only when updates are on, where it is true. | as above |
| Setup (`messages.ts`, `setup.where`): "Everything is read and stored on this PC. Records are encrypted and open with your Windows sign-in." | Yes. | none |
| `export_synced`: "This folder is copied to the internet by {service}." | Yes: the service's own app does it, not HARVEST. | none |

No sentence says "nothing else", "never connects" or "works offline"; each states what HARVEST itself does. A FAULT of the run on a name outside Microsoft's would be a finding for the page and for `webview.rs`, not only for the script.
