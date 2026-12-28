# What no test has seen yet, and when it will be seen

Written 2026-12-28, for the first version. The tag v0.1.0 gave no release: its build stopped at a fault of the workflow, and a number is not used twice. So 0.1.1 goes to the test machine, and 0.1.2 to him. "He" is the owner, "you" are the maintainer. He sets HARVEST up alone with `site/setup.html`, so some things happen for the first time on his PC. Each has a number. The same number stands as a comment at the step of `site/setup.html`, and at the test that comes nearest.

When one is seen, write the day, the version and what was seen in the last column, and take the comments away once it held.

**Behind everything here:** the automatic tests install and drive HARVEST on hosted Windows machines (x64 servers, an administrator, no printer, no Google, no Edge download). The tries by hand were on one Windows 11 Home machine (Arm, virtual, HARVEST translated), with invented papers.

## A. Seen first when he does it

| # | Not seen yet | What stands behind it today | Seen when he | Ask him, or look | Seen |
|---|---|---|---|---|---|
| G1 | HARVEST on an ordinary Windows 11 Home PC with an Intel or AMD processor | x64 on hosted servers (`app/smoke/windows.ps1`); Windows 11 Home only on Arm | finishes part 1: "Welcome to HARVEST" | "Did it open, and quickly?" Sooner, if you try it on such a PC first | |
| G2 | The warnings of Edge and Windows on his PC, with that day's virus signatures; any other browser | Edge on the test machine, step by step (`setup-by-himself.md`). `app/smoke/scan.ps1` asks Microsoft's scanner about every build, on the day of the build only | does steps 1 to 5 of part 1 | "Did a window look different from its picture?" A virus warning: `docs/specs/W4-release.md`, end of section 5 | |
| G3 | Two sheets out of a real printer | The two pages were seen in the print window and cancelled; the page's tests use a stand-in for printing (`App.test.tsx`, F7) | presses Print in part 2, step 2 | "Two pages, all eight words on both, nothing cut off?" Never the words themselves | |
| G4 | The question of Windows before Google's installer, for a user like him | Google's installer ran on the test machine; the question was not noted | does step 3 of part 3 | "Did it name Google LLC?" | |
| G5 | A first sign-in to Google's app: browser, second factor, "did you download this app" | The app on the test machine still knew the account. The page speaks of it in general words for that reason | does step 4 of part 3 | "What did Google ask, in which order?" Then write Google's words into the page | |
| G6 | The backup folder in the Drive app of a phone | Seen on Drive's website, not on a phone | does step 7 of part 3 | "Is there a folder in HARVEST backup?" | |
| G7 | His own workbooks and papers, read by the installed program on Windows | The same reading, on your Mac, by the acceptance run; invented papers on Windows | does part 4, steps 1 to 4 | the counts under Documents, against those from your Mac | |
| G8 | His own mail program opening for "Report a problem" | A stand-in for a mail program (`app/smoke/report.mjs`, E16) | sends the first report. Ask him to send one as a try | does it arrive, and whole? | |
| G9 | A statement put into HARVEST papers from a phone | Files put there on the PC and on the web | adds his first paper by phone, after the setup | "Did it appear under Documents?" | |
| G10 | The workbook in his own Excel, beside his own of that year | Tests read the file back and compare the totals (`app/smoke/walk.mjs`, E12); not opened in Excel | exports a finished year, before anything goes to the accountant | look at it together, on the phone: three totals, and any warning of Excel | |
| G11 | Weeks of use: sleep, no internet, Google's app closed, a nearly full Drive | Single cases: Google's app stopped and started during a backup (`drive-on-windows.md`, E3) | simply uses it. Ask after a week | the day of the last backup, at the foot of the window | |

## B. Seen only later, by him

| # | Not seen yet | What stands behind it today | Seen when he | Seen |
|---|---|---|---|---|
| G12 | An update on his PC | Hosted machines (`app/smoke/update.ps1`), and C1 below | presses Update now for the first time. Be reachable that day | |
| G13 | Everything back on another PC, with another Windows account | A restore from Drive and from a copy, both on the machine that made the backup | gets a new PC. Do not wait for that: C2 | |
| G14 | A second tax year begun while the first is closed | Tests with invented years | starts the next year | |

## C. Not left to him: you, before the email goes out

| # | What | How | Done |
|---|---|---|---|
| C1 | The update from 0.1.1 to 0.1.2, from the real release files | test machine, `docs/specs/W4-release.md` 3 D, step 22 | 0.1.1 is public since 2026-12-28; installed from it, "Check now" reached the real list and found nothing newer. The update itself: not yet |
| C2 | A restore in a second Windows account with a new sign-in to Google, from the sheet alone. It shows most of G5 and G13 too | `docs/specs/W4-release.md` 5, trial 1 | 2026-12-28, 0.1.1: a second Windows user without administrator rights, a new sign-in to Google, the eight words. The three papers and their 18 payments came back, and the backup went on in the same folder. Not tried here: Google's app ended in the middle of a backup |
| C3 | The download from the real page, every step of `site/setup.html` part 1 | test machine, step 24 | |
| C4 | The network off during a backup and during a check for updates | test machine | 2026-12-28, 0.1.1: the backup was made and reached Drive once the network was back; "Check now" said that GitHub could not be reached. Windows itself crashed once, when the virtual network card was switched off: the records were whole afterwards |

Of these, C1 and C2 are the two whose failure would cost him his trust or his records.
