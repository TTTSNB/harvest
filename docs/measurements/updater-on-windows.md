# The updater on Windows: W1-updater Part 0

Trials of `docs/specs/W1-updater.md` section 3. Code: branch `spike/updater-windows` (`spikes/updater/`, `.github/workflows/spike-updater.yml`), never merged. All data is invented.

Where: GitHub `windows-latest` (Windows Server 2025, image `windows-2025-vs2026`), an account with administrator rights, Tauri CLI 2.13.1 with `tauri-bundler` 2.11.1. Two installers, `0.0.1` and `0.0.2`, from the same source (the version was given with `--config <file>`); both put down a program file of 12,618,240 bytes.

**Result: every trial passed. No fallback of section 3 is needed.** The runs:

| Run | Address | Note |
|---|---|---|
| R1 | https://github.com/TTTSNB/harvest/actions/runs/51252167279 | 0a, 0b, 1, 4 passed; faults in the trial scripts stopped the others |
| R2 | https://github.com/TTTSNB/harvest/actions/runs/51255795861 | wizard and kill trials passed; one wrong check in trial 2 |
| R3 | https://github.com/TTTSNB/harvest/actions/runs/51257442425 | all 13 result lines PASS. The results below are R3's |

## Results

| Trial | What was done | What was seen | Meaning for the spec |
|---|---|---|---|
| 0a | Built a program with `ureq` 3.6.0, no default features, `native-tls-no-default`, for Windows | Builds. Network crates in its tree: `native-tls schannel ureq` | Section 4 stands |
| 0b | Own redirect loop against `cli/cli` release v2.108.0: a 1,971-byte file by its tag address and by `releases/latest/download/`, and a 15,667,200-byte installer (nothing was run) | Right bytes (SHA-256 as GitHub states). A limit one byte short stops all three. `http`, two look-alike hosts, port 8443 and `127.0.0.1` are refused before connecting. Tag address: 1 redirect; newest address: 2; the last host is `release-assets.githubusercontent.com`. `github.com` sent a cookie on the first redirect of the newest address | Sections 4 and 5 stand |
| 1 | `0.0.2 /P /UPDATE /R` started with `std::process::Command` by a program that then ended, over an installed `0.0.1` | The installer lived on, installed `0.0.2` and started the app | `Command` is enough; no `ShellExecuteW`. Not tried with an ordinary user |
| 2 | The same, on an installer held with `share_mode(FILE_SHARE_READ)`; then write, rename, rename the folder, delete: by the holder right after the start, and by another process after the installer had ended. Control: the same with no hold | It starts and installs while held. Every attempt is refused, both times. Control: while the unheld installer runs, write and delete are refused, but **the file and its folder can be renamed** | The handle stays open through the start. See changes 3 and 4 |
| 4 | `0.0.1 /P /UPDATE` over an installed `0.0.2` with records set up; then opened | `0.0.1` runs and opens the records with no question. Records file, credential and both shortcuts unchanged | The way back stands. No uninstall first |
| 4, by hand | The installer's real window, without `/P`, driven with window messages; every page read from the controls. Five cases | All five install the wanted version; records, credential and shortcuts stay; the records open | See "The wizard" |
| Killed | The `0.0.2` installer (`/P /UPDATE /R`) over `0.0.1`, ended by force as soon as `harvest.exe` changed, and again when it was half written. Four times | `harvest.exe` is left empty (0 bytes) or half written and **does not start** ("not a valid application for this OS platform"). The registry still says `0.0.1`; `uninstall.exe`, shortcuts, records and credential are whole. Repaired each time: by the new installer by hand, by the **old** installer by hand, by the new one with every preselected choice, and by the new one with `/P /UPDATE` | "By hand" works, but two of its sentences are wrong. See changes 6 to 8 |

## The wizard

Seen, not read from the template. The window is "HARVEST Setup". Text in bold is preselected.

| Page | Heading and words | Choices |
|---|---|---|
| Welcome, always | "Welcome to HARVEST Setup". "Setup will guide you through the installation of HARVEST. It is recommended that you close all other applications before starting Setup. This will make it possible to update relevant system files without having to reboot your computer. Click Next to continue." | **Next >**, Cancel |
| Older over newer | "Already Installed", "Choose how you want to install HARVEST." "A newer version of HARVEST is already installed! It is not recommended that you install an older version. If you really want to install this older version, it's better to uninstall the current version first. Select the operation you want to perform and click Next to continue." | **Uninstall before installing**, Do not uninstall |
| Newer over older | "Already Installed", "Choose how you want to install HARVEST." "An older version of HARVEST is installed on your system. It's recommended that you uninstall the current version before installing. Select the operation you want to perform and click Next to continue." | **Uninstall before installing**, Do not uninstall |
| Same version | "Already Installed", "Choose the maintenance option to perform." "HARVEST 0.0.1 is already installed. Select the operation you want to perform and click Next to continue." | **Add/Reinstall components**, Uninstall HARVEST |
| Only after "Uninstall before installing": a second window, "HARVEST Uninstall" | "Uninstall HARVEST", "Remove HARVEST from your computer." "Uninstalling from:" the folder. "HARVEST will be uninstalled from the following folder. Click Uninstall to start the uninstallation." A box **not** ticked: "Delete the application data" | **Uninstall** |
| then | "Uninstallation Complete", "Uninstall was completed successfully." | **Close** |
| Folder, always | "Choose Install Location", "Choose the folder in which to install HARVEST." "Setup will install HARVEST in the following folder. To install in a different folder, click Browse and select another folder. Click Next to continue." | **Next >**, Browse... |
| Done | "Installation Complete", "Setup was completed successfully." | **Next >** |
| Last | "Completing HARVEST Setup". "HARVEST has been installed on your computer. Click Finish to close Setup." Ticked: "Run HARVEST", "Create desktop shortcut" | **Finish** |

The trials cleared "Run HARVEST" and opened the app themselves.

After a cut update the registry still names the **old** version. So the new installer shows the "older version" page, and the old installer shows the **same version** page: no "Do not uninstall", and no word about a newer version.

"Add/Reinstall components" needs nothing more: Next to the end.

## What must change in `docs/specs/W1-updater.md`

1. Section 3, "The builder writes what was seen, with the run's address, under this table, and corrects this file before Part A starts." → add under it: "Done 2026-12-22: all of 0a, 0b, 1, 2 and 4 passed, no fallback is used; `docs/measurements/updater-on-windows.md`."
2. Section 4, "**TLS** is Windows' own, with `RootCerts::PlatformVerifier`." → add: "It is set on the agent explicitly: with `native-tls-no-default` the default is a root list that is not compiled in, and `ureq` panics (read in its source)."
3. Section 5, "Before it is started it is hashed again and stays held (trial 2), so it cannot be changed in between." → "Before it is started it is hashed again and held until the app exits, so it cannot be changed in between. After that the running installer itself refuses writing and deleting; renaming it or its folder is possible."
4. Section 6 (`hold`) and section 10, step 7: add "The hold is taken after step 5 has given the installer its final name: a held file cannot be renamed, not even by HARVEST."
5. Section 10, "It writes over the program file in place, so stopping in the middle can leave no working program." → add: "Seen: an installer ended while writing leaves `harvest.exe` empty or half written; the registry still names the old version; running either kept installer again repairs it."
6. Section 10, "By hand", step 2, "If it asks how to install, choose "Do not uninstall", then "Next", and go on to the end. Open HARVEST." → "Press the button that is already marked each time (Next, and if asked Uninstall and Close), change nothing and tick nothing, and press Finish at the end. HARVEST then opens." Accepting every preselected choice installed the right version with the records kept in all cases tried. It removes the program before writing it again; to keep "Do not uninstall" instead, the sentence must say that the question is not always there.
7. Section 10, "By hand", step 3, "Windows will say that a newer version is installed and advise against it. That is expected: choose "Do not uninstall", then "Next"." → "It may say that a newer version is installed and advise against it, or that this version is already installed. Both are expected. Go on as in step 2. Never choose "Uninstall HARVEST"."
8. Section 10, "Step 2 comes first because after a power cut the new version is whole and only its installation is not." → "Step 2 comes first because the new version is the one he should have. After a cut the program file may be empty or half written; either installer writes it again."
9. Section 10, "The wizard's words are those of `tauri-bundler` 2.11.1; trial 4 corrects them, and says what "Add/Reinstall components" needs when the version is the same." → "The wizard's words were seen in trial 4 (`docs/measurements/updater-on-windows.md`). When the version is the same, "Add/Reinstall components" is preselected and needs nothing more." The same words go to the getting-started email and the download page (section 14, item 5).
10. Section 10, "A file is held by a virus scanner | the installer's own question, with "Retry" (trial 5)" → mark as not yet known. The template first asks Windows which processes hold `harvest.exe` and, with `/P`, ends them without asking; if it cannot, it stops with a message (`includes/process.nsh`, read, not seen). Trial 5 must say which of the two the owner meets.
11. Section 15, table, "**Not compiled for Windows** (trial 0)" → "Compiled and run on Windows (trials 0a, 0b)."
12. Section 15, table, "the installer's switches and the wizard's words | source" → "seen on a hosted Windows runner (trials 1, 4)". `ureq`'s `timeout_per_read`, which gives section 4 its "30 seconds without a byte", compiles; a stall was not tried.

Section 9's `allowDowngrades: true` is right and already the default: the trial builds did not set it and the passive downgrade worked.

## Not proved

- The hand-over, `/R` and the held file for an **ordinary user** on Windows 10 or 11; the runner is a server with an administrator account. Section 13 repeats trial 1 on the virtual machine.
- A **power cut**. Ending the process leaves what was already written; a cut may also lose or zero data that was not yet on the disk.
- A virus scanner, SmartScreen, Smart App Control, the downloaded-file mark, a scanner that inspects TLS.
- The installer killed while it **uninstalls** first, or before it writes; the app still running at the hand-over.
- "Run HARVEST" on the last page, and what Windows shows when the owner double-clicks a broken program.
- A stalled or very slow download, and our own repository's release files.
