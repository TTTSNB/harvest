# What the guide says, and where it is from

For the review, and for each later release: read `guide.html` against these places. A line number is that of the day it was
written (2026-12-25, branch w4/pictures at 6127414, the program the pictures show); the name of the button or the first words find the place when it has moved. **Pages 3, 4, 5 (the inbox sentence) and 9 were read again on 2026-12-27, branch w5/words, against `app/src/screens/first/words.ts` and `app/src/messages.ts` as they stand there.** The other pages keep their numbers of 2026-12-25. The words under
"By hand" (page 10) are those of `docs/specs/W1-updater.md` section 10 and `site/index.html`: change all three together.

**To make it again:** `npm ci --prefix docs/guide`; `node docs/guide/pictures.mjs <folder>` makes every picture of the guide, the page and the email from those of the job `pictures` (W4-release, T9); `node docs/guide/print.mjs` prints it to `site/guide.pdf`, which git ignores: `pages.yml` prints it anew when the page goes out.

| Page | The guide says | Source |
|---|---|---|
| 2 | Lists of payments. You download a list from the website of your bank, card or payment app. | `app/src/screens/help/how.json:11` |
| 2 | A workbook with the income and costs of one year. | `app/src/screens/export/words.ts:13`, `app/src/screens/export/words.ts:56` |
| 2 | A packet: one zip file with your papers inside. | `app/src-tauri/src/exporting/files.rs:288` |
| 2 | What each account is used for, and where each shop belongs. | `app/src/messages.ts:125` |
| 2 | A suggestion counts only when you accept it. | `app/src/screens/help/how.json:36` |
| 2 | It does not read bank statements as PDF. Use the bank’s list (CSV) instead. | `app/src/screens/help/how.json:21`, `app/src/screens/help/how.json:11` |
| 2 | It does not read photos, receipts, invoices or tax forms. It keeps them safely. | `app/src/screens/help/how.json:21` |
| 2 | It reads only the layouts it knows: some card statements and some lists. | `app/src/screens/help/how.json:11`, `app/src-tauri/src/how_tests.rs:86` |
| 2 | It never pays or moves money, and it sends nothing to your accountant. | `app/src/screens/help/how.json:41` |
| 2 | It gives no tax advice. | `app/src/screens/help/how.json:41` |
| 2 | It asks you what it cannot tell by itself. | `app/src/messages.ts:125`, `app/src/screens/review/words.ts:3` |
| 3 | Install, Print two sheets, Google Drive, Check backup, Add papers (the drawing). | `app/src/screens/first/words.ts:22`, `app/src/screens/first/words.ts:54`, `app/src/screens/first/words.ts:90` |
| 3 | Every screen of HARVEST has a number, such as 2.1: say it on the phone. | `app/src/screens/first/words.ts:10` (`On the phone? Say: step {number}.`), `app/src/screens/first/words.ts:12`, `app/src/screens/first/words.ts:19` |
| 3 | Call that person. That person can check that the file is the right one. | `site/index.html`, "Installing it", step 1; `docs/specs/W4-release.md` 4, steps 2 and 3 |
| 3 | Open the page tttsnb.github.io/harvest and press Download HARVEST. | `docs/specs/W4-release.md` 3 D, step 23, `site/index.html`, the first screen |
| 3 | If the browser holds the file back, stop and say so. | `docs/specs/W4-release.md` 1.2, "Download page" (that a warning comes; its words are not known), `site/index.html`, warning 1 |
| 3 | If Windows says Windows protected your PC, read it to that person. Press More info and Run anyway only when that person says so. | `site/index.html`, "Installing it", warning 2, second paragraph |
| 3 | It does not mean that Windows found something wrong, or that it has checked the file. | `site/index.html`, "Installing it", warning 2, first paragraph |
| 3 | Then HARVEST cannot be installed on this PC for now. Leave that setting as it is, and say so on the call. | `site/index.html`, "Installing it", warning 3 |
| 3 | You need no administrator password. | `site/index.html`, "Installing it", step 3, `app/src-tauri/tauri.conf.json:27` |
| 3 | Windows shows it for programs that few people have downloaded. HARVEST is new and has no paid certificate yet. | `site/index.html`, "Installing it", warning 2 |
| 3 | HARVEST opens on Welcome. Press Start. | `app/src/screens/first/words.ts:13`, `app/src/screens/first/words.ts:15` |
| 3 | Press Print two sheets, then Print in the window of Windows. | `app/src/screens/first/words.ts:22`; the window is that of Windows (`docs/specs/W5-first-start.md` 2, step 2) |
| 3 | Are all eight words on both sheets? Type the two words HARVEST asks for. Press Go on. | `app/src/screens/first/words.ts:30`, `app/src/screens/first/words.ts:31`, `app/src/screens/first/words.ts:33` |
| 3 | Keep both sheets away from the PC, one of them in another building. | `app/src/screens/first/words.ts:21`, `docs/specs/W4-release.md` 4, step 4 |
| 3 | Nobody can replace this sheet, and HARVEST cannot print it again. | `app/src/screens/first/words.ts:21` |
| 3 | Without a sheet, your records end with this PC. If it breaks or is stolen, if Windows is reset or your Windows account is removed, they are gone. | `app/src/messages.ts:37`, `docs/specs/W1-intake.md:182` |
| 3 | Press I have no printer. Write all eight words and the sheet number on paper, twice. Press I have written them. | `app/src/screens/first/words.ts:23`, `app/src/screens/first/words.ts:40`, `app/src/screens/first/words.ts:41` |
| 3 | HARVEST then asks for all eight. | `app/src/screens/first/words.ts:46`, `app/src/screens/first/words.ts:47` |
| 3 | If you close HARVEST before you finish, it shows new words next time. Then destroy the sheets you printed before. | `app/src/screens/first/words.ts:25`, `app/src-tauri/src/worker.rs:96` |
| 4 | if Windows has lost your key | `app/src/messages.ts:7` |
| 4 | all of it back, on a new PC | `app/src/messages.ts:897` |
| 4 | its copies are locked | `app/src/messages.ts:894` |
| 4 | alone, opens your | `app/src/messages.ts:980` |
| 4 | Press Use my Google Drive. HARVEST makes HARVEST papers and HARVEST backup in your Google Drive, and the first backup. | `app/src/screens/first/words.ts:54`, `app/src/screens/first/words.ts:55`, `app/src/screens/first/words.ts:58`, `app/src/screens/first/words.ts:86` |
| 4 | Google Drive missing? Press Open Google’s page, install it and sign in. HARVEST goes on. | `app/src/screens/first/words.ts:63`, `app/src/screens/first/words.ts:64`, `app/src/screens/first/words.ts:65` |
| 4 | At Your Google Drive is set up, look in HARVEST backup on your phone for a folder. | `app/src/screens/first/words.ts:85`, `app/src/screens/first/words.ts:86` |
| 4 | Press Check backup. The line says No fault found. Press Go on. | `app/src/screens/first/words.ts:89`, `app/src/screens/first/words.ts:90`, `app/src/messages.ts:910` |
| 4 | If it says Google Drive is not set up yet (3.8), read the sentence under the title to the person on the phone. Press the button it names. | `app/src/screens/first/words.ts:96`, `app/src/screens/first/words.ts:97`; the buttons `app/src/screens/first/words.ts:101`, `app/src/screens/first/words.ts:102` |
| 4 | Leave Google’s Drive app running. HARVEST backs up a few minutes after a change; Google uploads the copy when the PC is online. Each copy uses Drive storage and opens only with your sheet. | `app/src-tauri/src/intake/backups.rs:12`, `:14`; `app/src/messages.ts:914`; `docs/specs/W1-intake.md` 6 (Where), `docs/specs/W1-intake.md` 4 |
| 4 | HARVEST makes a folder called HARVEST Inbox. As a rule it is in Documents. | `app/src-tauri/src/exporting/files.rs:255` |
| 4 | HARVEST papers, for your phone: put a statement in it from your phone, and HARVEST adds it. These files are not locked: whoever can open your Google account can read them. | `app/src/screens/first/words.ts:56` |
| 4 | HARVEST never changes the folder. | `app/src/screens/help/how.json:41` |
| 4 | Photos are kept, not read. | `app/src/screens/help/how.json:21` |
| 4 | Lose any one of the three, and you still have your records. Lose the PC together with the backup, or the PC together with every sheet, and they are gone. | `app/src/messages.ts:897`, `app/src/messages.ts:37` |
| 4 | Save a statement there, and HARVEST adds it. The file stays in the inbox. | `app/src/messages.ts:703`, `docs/specs/W1-intake.md:400` |
| 4 | A statement then goes there once it is read, counted and backed up. | `app/src/messages.ts:914` |
| 5 | Needs you is about files. | `app/src/screens/Documents.tsx:71` |
| 5 | Needs review is about payments. | `app/src/screens/review/words.ts:3` |
| 5 | Save them in the inbox or HARVEST papers. | `app/src/screens/first/words.ts:56`, `app/src/messages.ts:710` (the inbox) |
| 5 | Drop files or a whole folder on Documents. | `app/src/messages.ts:703` |
| 5 | Add it as you got it. If you open a list in Excel and save it, HARVEST does not count it. | `app/src/messages.ts:82`, `app/src/messages.ts:858` |
| 5 | Nothing in it counts | `app/src/screens/help/how.json:26` |
| 5 | You download a fresh copy | `app/src/messages.ts:882` |
| 5 | HARVEST asks you to compare the first and the last payment with the website. Press Yes, it is complete only if none is missing. | `app/src/messages.ts:819`, `app/src/messages.ts:820` |
| 5 | Until then the list does not count. | `app/src/screens/help/how.json:26`, `crates/core/src/read/bank_list.rs:9` |
| 5 | Reports and Tax forms are not ready yet. | `app/src/messages.ts:631`, `app/src/messages.ts:641`, `app/src/screens/NotReady.tsx:8` |
| 5 | Kept, locked | `docs/specs/W1-intake.md:36` |
| 5 | “Stored” means kept, but not counted: a photo, a tax form, or a paper HARVEST cannot read. | `app/src/messages.ts:854`, `app/src/messages.ts:80` |
| 5 | Needs you does not mention these. | `app/src/screens/Documents.tsx:17` |
| 5 | The foot of the window shows your folders and the last backup. | `app/src/shell/StatusBar.tsx` |
| 6 | Say what each account is used for: business, personal, both, or someone else’s. | `app/src/messages.ts:440` |
| 6 | You can file all its waiting payments at once. | `app/src/messages.ts:378` |
| 6 | Take one away if a payment does not belong with the others. | `app/src/screens/review/Shop.tsx:88` |
| 6 | Use the names your accountant knows. Add a category makes a new one. | `app/src/messages.ts:392`, `app/src/messages.ts:386` |
| 6 | For a shop you filed before, HARVEST may suggest the same again. | `app/src/screens/help/how.json:36` |
| 6 | One button above the list accepts all of these shops. | `app/src/messages.ts:451` |
| 6 | It is in no business total. | `app/src/screens/overviewWords.ts:96` |
| 6 | The money was not spent. | `app/src/screens/overviewWords.ts:98` |
| 6 | It is already counted somewhere else. | `app/src/messages.ts:385` |
| 6 | Until you answer, it is in no total. | `app/src/screens/review/words.ts:3` |
| 6 | Tick Always file this shop this way and press Make this rule. | `app/src/messages.ts:396`, `app/src/messages.ts:405` |
| 6 | HARVEST then files this shop by itself, also later payments. It still asks about one that is more than twice the largest. | `app/src/messages.ts:401` |
| 6 | HARVEST asks if payments with one name went to another account or card of yours. If so, press Yes, always. | `app/src/messages.ts:130`, `app/src/messages.ts:582`, `app/src/screens/review/words.ts:29` |
| 6 | HARVEST then sets them apart, also later ones. | `app/src/screens/review/belongWords.ts:34` |
| 6 | Press Undo right after a click. | `app/src/messages.ts:253` |
| 6 | Open Needs review and go down the list. Every answer is saved at once. | `app/src/messages.ts:307` |
| 6 | Newest first. | `crates/core/src/file/todo.rs:314` |
| 6 | A click on a date opens the statement. | `app/src/screens/review/words.ts:87` |
| 6 | Part business, part personal: say $48.00 of $120.00, and why. | `app/src/messages.ts:425` |
| 6 | open the payment under Transactions and press Send to Needs review. | `app/src/messages.ts:503`, `app/src/messages.ts:536` |
| 6 | Other answers are in Settings, under What you told HARVEST. | `app/src/screens/settings/words.ts:109`, `app/src/screens/settings/words.ts:110` |
| 7 | At 90 percent HARVEST tells you that you can stop. What is left stays in the list. Your accountant sees it as not sorted. | `app/src/messages.ts:311` |
| 7 | HARVEST asks which year each workbook is. | `app/src/screens/workbooks/words.ts:37` |
| 7 | It learns where you filed each shop. It counts no amount in them. | `app/src/screens/help/how.json:16` |
| 7 | Open an old .xls file in Excel and save it as .xlsx first. | `app/src/screens/help/how.json:16` |
| 7 | Read the list Still open. Your accountant will see it too. | `app/src/screens/export/words.ts:67` |
| 7 | Press Export 2025 for accountant. | `app/src/screens/export/words.ts:15` |
| 7 | Press Open folder. Send the workbook to your accountant yourself. | `app/src/screens/export/words.ts:44`, `app/src/screens/help/how.json:56` |
| 7 | It holds everything, also your personal statements. If your accountant asks for a paper, take that one out of the packet. | `app/src/screens/export/words.ts:34`, `app/src/screens/export/words.ts:36` |
| 7 | When papers of another year come in, the year at the top stays, and HARVEST tells you. | `app/src/messages.ts:281` |
| 7 | If an answer would also change another year you have worked on, HARVEST asks you first. | `app/src/messages.ts:263` |
| 7 | Send: HARVEST 2025 workbook for the accountant. | `app/src-tauri/src/exporting/files.rs:288`, `app/src-tauri/src/exporting/files.rs:289` |
| 8 | Click the date of a payment in Needs review. | `app/src/screens/review/words.ts:87`, `app/src/messages.ts:517` |
| 8 | The sheet Papers in the workbook says which file P12 is. | `docs/specs/W3-export.md:140`, `docs/specs/W3-export.md:118` |
| 8 | Then it compares the result with the totals or balances printed on the statement, to the cent. | `app/src/screens/help/how.json:26`, `crates/core/src/read/prove.rs:3` |
| 8 | The same file is stored once. | `docs/specs/W1-intake.md:118` |
| 8 | counts once. HARVEST asks you when it is not sure. | `app/src/messages.ts:478`, `app/src/screens/overviewWords.ts:102` |
| 8 | Money moved between your own accounts is set apart. | `app/src/screens/help/how.json:77` |
| 8 | There is no AI model in HARVEST, and it uses no online AI. | `app/src/screens/help/how.json:71`, `app/src/screens/help/how.json:6` |
| 8 | It is set to 90 percent. HARVEST does not file that way yet. It only suggests. | `app/src/screens/settings/words.ts:178`, `app/src/screens/settings/words.ts:174`, `crates/core/src/file/ledger.rs:54` |
| 8 | Windows keeps the key for you. | `app/src/screens/help/how.json:61` |
| 8 | When it starts, and once a day, HARVEST asks the website GitHub for a new version. GitHub sees your internet address. Nothing about you or your records is sent. | `app/src/screens/help/how.json:66` |
| 8 | The Microsoft part that draws the window contacts Microsoft by itself, about how it runs and for updates, never with your records. | `app/src/screens/help/how.json:66` |
| 8 | Google’s own app handles a Drive folder. A problem report is an email you send. | `app/src/screens/help/how.json:66` |
| 8 | nobody can read them without the key. Windows keeps the key for you. Your eight words can bring it back. | `app/src/screens/help/how.json:61`, `docs/specs/W1-intake.md:206` |
| 8 | The files in your inbox and the two files of an export are ordinary files. | `docs/specs/W1-intake.md:400`, `app/src/screens/help/how.json:56` |
| 8 | Its ten purchases add up to the printed 607.68. | the picture `site/pictures/detail.webp`, added up by hand |
| 9 | You can wait as long as you like. | `app/src/updateMessages.ts:38` |
| 9 | HARVEST connects the backup and your papers folder again, and says so. If it asks for a place, choose it in Settings. | `docs/specs/W5-first-start.md` 10 A; `messages.ts` `backupOn`, `papersOn`, `backupOff` |
| 9 | Set Tax year to the old year. | `app/src/messages.ts:281` |
| 9 | The old files stay as they are. | `app/src-tauri/src/exporting/files.rs:28` |
| 9 | The line at the bottom says Update ready. Have Google’s Drive running. | `app/src/updateMessages.ts:65`, `app/src/updateMessages.ts:25` |
| 9 | HARVEST saves your records, closes, installs and opens again. This takes a few minutes. | `app/src/updateMessages.ts:38` |
| 9 | Start over, at the end of Settings, clears all your answers. Your files stay and are read again. | `app/src/screens/settings/againWords.ts:26` |
| 9 | HARVEST makes a backup, closes and opens again. Go back to these brings your earlier records back. | `app/src/screens/settings/againWords.ts:46`, `app/src/screens/settings/againWords.ts:66`, `app/src/screens/settings/againWords.ts:33` |
| 9 | Until you have sorted again, a new workbook shows other figures than the one your accountant has. | `app/src/screens/settings/againWords.ts:48` |
| 9 | Install HARVEST on the new PC, on a call with the person who looks after HARVEST. Do not press Start on the first screen. If you did, say so on the call. | `app/src/screens/first/words.ts:15`, `app/src/screens/first/words.ts:16` (I have a backup is for a new PC); `docs/specs/W5-first-start.md` 6, "Why Back does not lead to I have a backup" |
| 9 | Install Google’s Drive app and sign in with the same account. | `docs/specs/W5-first-start.md` 5.2 (after a restore step 3 does not open); the restore screen asks for the folder: `app/src/messages.ts:939` |
| 9 | In HARVEST, press I have a backup, then Choose the backup folder, and pick HARVEST backup in your Drive. | `app/src/messages.ts:936`, `app/src/messages.ts:939`; the folder name: `app/src/screens/first/words.ts:57`, `app/src-tauri/src/first/make.rs:16` |
| 9 | Type the eight words from your old sheet and press Restore. That sheet stays good. | `app/src/messages.ts:936`, `docs/specs/W3-help.md:89`, `docs/specs/W1-intake.md:206` |
| 9 | If you read HARVEST is opening your records, wait. | branch w4/open, `app/src/messages.ts:651` (not in w4/pictures) |
| 10 | Download a fresh copy and add it. If that fails, report it. | `app/src/messages.ts:881` |
| 10 | Start Google’s Drive app. HARVEST keeps trying. | `app/src/messages.ts:62`, `app/src/messages.ts:674` |
| 10 | Type them from the sheet with the same number. | `app/src/messages.ts:929` |
| 10 | Your records are safe. They are kept in another place. | `site/index.html`, "If HARVEST does not open", `docs/specs/W1-updater.md:347` |
| 10 | Open the file whose name begins with “HARVEST”. | `docs/specs/W1-updater.md:349` |
| 10 | do the same with the file that begins with “Go back”. | `docs/specs/W1-updater.md:350` |
| 10 | If that does not help, call the person who looks after HARVEST. Do not download it again without them. | `docs/specs/W1-updater.md:351` |
| 10 | You see the whole email first. | `app/src/screens/help/words.ts:7` |
| 10 | never the eight words or a whole account number. | `app/src/screens/help/words.ts:21` |
| 10 | HARVEST adds its version, the Windows build, the screen, the message, the state of the backup and how many files wait. It adds none of your amounts, names or file names. | `app/src-tauri/src/report.rs:105`, `app/src-tauri/src/report.rs:106` |
| 10 | For a bank statement, add the bank’s list (CSV). For a card statement or a list, report it. | `app/src/screens/help/how.json:21`, `app/src/messages.ts:81` |
| 10 | Add the statement, or say There is none on Overview. | `app/src/screens/overviewWords.ts:117`, `app/src/screens/overviewWords.ts:75` |
| 10 | Start Google’s Drive app and go online. Press Back up now. | `app/src/messages.ts:687`, `app/src/messages.ts:903` |
| 10 | HARVEST still opens on this PC. If both are lost, nobody can open your backup. | `app/src/messages.ts:37`, `docs/specs/W1-intake.md:206` |
| 10 | It goes out only when you press Send. | `app/src/screens/help/words.ts:16` |
| 10 | If no email opens, press Copy the text and paste it into an email to that person. | `app/src/screens/help/words.ts:22` |

## Advice of the guide, not a fact of the program
| Page | The guide says | Why |
|---|---|---|
| 3 | Do not keep the words in a file or a photo | the screen says "Do not save it as a file on this PC" (`app/src/messages.ts:991`); the photo is this guide’s advice |
| 9 | "If a figure had to change, change it in HARVEST too and export again." | keeps the records equal to what was handed in; nothing in the program asks for it |
| 9 | Once a year, in the month he writes down, press **Check backup** and look for both sheets | the program has the button, not the date |
| 10 | Until a lost sheet is dealt with, export each year and keep both files | an export is two ordinary files that need no sheet |
| 2 | On the bank's website, look for Download or Export, choose CSV and the whole year | to help you look; the program does not know what a bank calls it |
| 7 | Past workbooks first, before you sort | the program takes them at any time; the first visit goes in this order (`docs/specs/W4-release.md` 4, step 6), so that suggestions are there when you sort |
| 9 | Each month, download the statements and lists | the program has no reminder |

## The example
One invented household, that of the pictures: Card 8820, a bank account and a payment app, tax year 2025, 22 questions open.
Fieldway Market, Dec 5, 91.37, is on page 1 of "card november.pdf" (Nov 7 to Dec 7), here called P12: ten purchases, 607.68, added
up by hand from the picture. Filed under Supplies it takes the total of the drawings from 1,193.23 to 1,284.60; the pictures of the
export show another total, because there it is not filed yet. The split, 48.00 of 120.00, is only an example.

## True only once something is done
- Page 3: the address of the download page shows it only after step 23 of `docs/specs/W4-release.md`.
- Page 3: the words of the browser's warning are not known yet (trial 3 of the same file), so none are given: it says only "if the browser holds the file back".
- Cover: "HARVEST 0.1".
