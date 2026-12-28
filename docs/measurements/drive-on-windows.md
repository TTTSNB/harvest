# Google Drive for desktop and HARVEST on Windows 11

Trials of `docs/specs/W5-first-start.md` section 10. Windows 11 Home 26H2 (Arm, in a virtual machine; HARVEST x64 runs translated), Google Drive for desktop 135.0.1.0, streaming, one account, defaults. HARVEST 0.1.0 as built for pull request 106. Invented papers only. 2026-12-27.

| Trial | Result |
|---|---|
| **E1**, one account, signed in | Drive `G:`, name `Google Drive`, file system `FAT32`, type fixed. At its root `My Drive`, `Shared drives` and hidden folders. `HKCU\Software\Google\DriveFS`, value `PerAccountPreferences`, holds the account **without** `mount_point_path`: it does not say where the drive is. Uninstall entry in `HKLM` with `DisplayName` `Google Drive`. Process `GoogleDriveFS`. Not tried yet: a second account, signed out |
| **E2**, the folder check | Both folders on `G:` are taken, one for the backup and one for the papers |
| Papers from Drive | 17 files read from the watched folder; the damaged one is named. Four more of 90 MB each taken in |
| **E3**, a backup on `G:` | The first backup is made when the place is chosen. Google's app was stopped while the first 90 MB file was being written: HARVEST showed "Backup folder not reachable" and "Google Drive: not found". After the app was started again the backup finished by itself within 13 seconds. One unfinished `.new` file stayed; HARVEST removes these after a day |
| "Check backup" | Ran, and then showed only the time of the last backup. **It does not say that the check found nothing wrong** |
| Restore | Records moved away and the key deleted from Windows, then "I have a backup", the folder on `G:` and the eight words: the same payments, totals and questions as before. Limits: the same Windows account, so Google's app may have given the files from its own copy on the PC. A second account with a new sign-in is still to be tried |

Not tried yet: E4 to E8, the network off, and all of it as a Store package (E9).
