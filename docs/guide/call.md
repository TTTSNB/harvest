# When he calls: a sheet for the person who looks after HARVEST

He sets HARVEST up himself, in another city, with the page `site/setup.html`, and calls if something is not as written there. You see nothing of his screen. Every screen of HARVEST shows a number, "On the phone? Say: step 3.1." He says it; you ask. The full plan is `docs/specs/W4-release.md` section 4; the screens are `docs/specs/W5-first-start.md` section 3.

## Have ready
- The setup page open in front of you, and this sheet. The SHA-256 of the installer, and the counts of his papers from your Mac (files, statements that count, files not read).
- He has: a printer with paper, his phone, and the sign-in of his Google account with its second factor. You cannot do these for him.

Some things happen for the first time on his PC. `docs/measurements/not-yet-seen.md` lists them, with the question to ask at each: have it open too, and write down what he saw.

## Before HARVEST opens
- **Edge or Windows warns about the file:** the setup page, part 1, steps 2 to 5. Those warnings are expected; anything else is not.
- **A virus or a threat was found, or Smart App Control blocked it:** he stops. He switches nothing off and makes no exception. Ask for the name Windows gives it, and do what `docs/specs/W4-release.md` section 5 says at its end.
- **In doubt about the file:** in PowerShell he types `Get-FileHash "$HOME\Downloads\HARVEST-setup.exe"` and reads it to you. Compare it with your paper, not with the page.

## What he says, and what you ask
| He says | Ask |
|---|---|
| 1.1 | "Was HARVEST ever on a PC of yours?" Yes: he presses **I have a backup**, not Start. |
| 2.1 to 2.4 | "Two sheets in your hand, all eight words on both? Where will each be tonight?" He never reads the words aloud. |
| 3.1 | He presses **Use my Google Drive**. |
| 3.2 | "Do you see Google Drive in the Start menu?" No: he presses **Open Google's page**, installs and signs in. HARVEST goes on by itself. |
| 3.3 | "Does Google Drive ask you to sign in?" He opens it from the Start menu and signs in. |
| 3.6 | "Wait for 3.7." If he pressed **Go on**: Settings, Backup, **Check backup**. |
| 3.7 | "Open HARVEST backup on your phone. Is there a folder?" Then: "Press **Check backup**. What does the line say?" |
| 3.8 | "Read me the sentence under the title." |
| R.1 to R.5 | New PC: "Which number is on your sheet?" |

On every call, whatever went well, ask about the two sheets (2.1 to 2.4).

## When he says 3.2, 3.3 or 3.8
- **3.2** (Google Drive is not on this PC): the install and sign-in are Google's, and his. If his browser does not open, give him the address HARVEST shows: `support.google.com/drive/answer/10838124`.
- **3.3** (not ready): nothing to do but sign in. After two minutes the screen offers **Open Settings**; do not use it unless the wait does not end. Then: Settings, Backup, Choose a place, and a folder `HARVEST backup` in his Drive; Google Drive folder, Choose folder, `HARVEST papers`.
- **3.8** (not set up): read the sentence back and match it.
  - *Could not tell which folder is your main Google Drive folder*: he presses **Open Settings** and chooses both folders as under 3.3.
  - *There is already a backup here, of sheet {n}*: stop, and he presses **Back**. If the sheet is his own and he has added no papers here yet: he closes HARVEST, presses the Windows key and R, types `%LOCALAPPDATA%`, and renames the folder `HARVEST Records` there to `HARVEST Records old`. He opens HARVEST again and presses **I have a backup** on 1.1. The two sheets he just printed open nothing: he destroys them. If he has added papers, change nothing and look at it later. **Use it anyway** only for a backup that is not his.
  - *A file called {name} where the folder should be*, *did not let HARVEST make a folder*, *did not answer*: he fixes the one thing it says and presses **Try again**.
  - *The folders are there. The backup is not.*: **Try again** makes the backup.
  - Any 3.8: the link **Report a problem** stands beside the number.

## The day after, if he has not called: call him, and ask for these four
1. 3.7 is reached.
2. **Check backup** says `No fault found.`
3. He has seen HARVEST backup with a folder in it on his phone.
4. Both sheets are put away, away from the PC, one in another building.
