// E1 to E15 and B0 to B9 against the installed app, through the web view's debugging port.
// The recovery words are read from the page, typed back and never printed. E1 to E5 take no picture; a
// failed step of E6 to E10 saves one (all that is on those screens is invented) to $SMOKE_PICTURES.
import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { chromium } from 'playwright-core';
import { closeDialog, dayNames, inThePacket, look as exportLook, namesOf, openExport, openFolder, runExport, stopIt, stoppedWords, until as waitFor, workbookTotals, YEAR as EXPORT_YEAR, zipEntries } from './export.mjs';
import { backupSteps } from './backup.mjs';
import { helpSteps, mailtoBack } from './report.mjs';
import { startOverSteps } from './startover.mjs';
import { overflowing, sizes } from './fit.mjs';
import { inboxFolder } from './places.mjs';
import { houseScript, HOUSE, measureRegister, within } from './register.mjs';

const exe = process.argv[2];
const data = join(process.env.LOCALAPPDATA, 'io.github.tttsnb.harvest');
const OWN = ['https://tauri.localhost', 'https://ipc.localhost'];
// The page's policy leaves no address for a request for a command (tauri.windows.conf.json: connect-src 'none'): its commands
// go by postMessage alone, and no request to this address is ever made. Tauri says so in the console, for the commands of the start only.
const IPC = 'https://ipc.localhost';
// The browser may still tell of the fetch it refused (as "blocked by the policy"); a request that is not that was sent.
const BLOCKED = 'net::ERR_BLOCKED_BY_CSP';
const watchIpc = (page) => {
  const seen = [];
  page.on('request', (request) => { if (new URL(request.url()).origin === IPC) seen.push(request); });
  return seen;
};
const sent = (seen) => seen.filter((request) => request.failure()?.errorText !== BLOCKED).map((request) => request.url());
const FALLBACK = 'IPC custom protocol failed';
// The web view's loader reads this for a program that runs as administrator, as a hosted runner's
// does, and there ignores the environment variable.
const POLICY = ['HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments', '/v', 'harvest.exe'];
const SCREENS = ['Documents', 'Needs review', 'Transactions', 'Tax forms', 'Reports', 'Export for accountant', 'Settings', 'Overview'];
// A valid code from the specification, so never this run's.
const OTHER = 'abandon amount liar amount expire adjust cage coach';

const PICTURES = process.env.SMOKE_PICTURES ?? join(tmpdir(), 'harvest-smoke');

const secrets = [];
let app = null;

const step = (text) => console.log(`ok  ${text}`);

function freePort() {
  return new Promise((resolve) => {
    const server = createServer();
    server.listen(0, '127.0.0.1', () => {
      const { port } = server.address();
      server.close(() => resolve(port));
    });
  });
}

async function until(what, check, seconds = 60) {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const got = await check();
    if (got) return got;
    if (Date.now() > end) throw new Error(`waited ${seconds} s for ${what}`);
    await sleep(250);
  }
}

const powershell = (command) => execFileSync('powershell.exe', ['-NoProfile', '-Command', command], { encoding: 'utf8' }).trim();
const appProcesses = () => execFileSync('tasklist', ['/FI', 'IMAGENAME eq harvest.exe', '/NH', '/FO', 'CSV'], { encoding: 'utf8' })
  .split('\n').filter((line) => line.startsWith('"harvest.exe"')).length;
// The web view's own processes hold its folder for a moment after the app has gone.
const webViews = () => Number(powershell(
  "@(Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | Where-Object CommandLine -like '*io.github.tttsnb.harvest*').Count"));

// What is running, for the log of a failed start. No page content is in it.
const state = (child, port) => [
  `port ${port}; app exit code ${child.exitCode}; app processes ${appProcesses()}`,
  powershell('(Get-Process harvest -ErrorAction SilentlyContinue | ForEach-Object { "window: $($_.MainWindowTitle)" }) -join "; "'),
  webViewCommand(),
].join('\n');

// The web view's main process, not its helpers.
const webViewCommand = () => powershell(
  "Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | Where-Object { $_.CommandLine -like '*io.github.tttsnb.harvest*' -and $_.CommandLine -notlike '*--type=*' } | ForEach-Object CommandLine");
const forgetPort = () => spawnSync('reg', ['delete', ...POLICY, '/f']);

const start = (env) => spawn(exe, [], { env: { ...process.env, ...env }, stdio: 'ignore' });

async function launch() {
  const port = await freePort();
  const flag = `--remote-debugging-port=${port}`;
  execFileSync('reg', ['add', ...POLICY, '/d', flag, '/f']);
  const child = start({ WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: flag });
  const exited = new Promise((resolve) => child.once('exit', resolve));
  const browser = await until('the debugging port', () => chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => null))
    .catch((error) => {
      console.error(state(child, port));
      throw error;
    });
  const page = await until('the page', () => browser.contexts()[0].pages().find((p) => p.url().startsWith(OWN[0])));
  page.setDefaultTimeout(60_000);
  forgetPort();
  app = { child, exited, browser, page, port };
  return app;
}

// "Start over" closes the program and it comes back by itself, with the web view's debugging port asked for again
// (the policy key was taken away after the first start): armed before the click, then the new window is taken up here.
const armPort = () => execFileSync('reg', ['add', ...POLICY, '/d', `--remote-debugging-port=${app.port}`, '/f']);
const harvestIds = () => execFileSync('tasklist', ['/FI', 'IMAGENAME eq harvest.exe', '/NH', '/FO', 'CSV'], { encoding: 'utf8' })
  .split('\n').filter((line) => line.startsWith('"harvest.exe"')).map((line) => Number(line.split('","')[1]));
async function adopt(seconds = 180) {
  const { port, browser: old, child } = app;
  await until('the program to end', () => !harvestIds().includes(child.pid), seconds);
  await old.close().catch(() => {});
  // Nothing here starts it: one harvest.exe that is not the old one is the program that came back.
  const pid = await until('the program to come back by itself', () => harvestIds().find((id) => id !== child.pid), seconds);
  const browser = await until('the debugging port', () => chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => null), seconds);
  const page = await until('the page', () => browser.contexts()[0].pages().find((p) => p.url().startsWith(OWN[0])), seconds);
  page.setDefaultTimeout(60_000);
  forgetPort();
  const gone = new Promise((resolve) => {
    const poll = setInterval(() => { if (!harvestIds().includes(pid)) { clearInterval(poll); resolve(0); } }, 250);
  });
  app = { child: { pid, kill: () => spawnSync('taskkill', ['/F', '/PID', String(pid)]) }, exited: gone, browser, page, port };
  return page;
}

async function close() {
  const { child, exited, browser } = app;
  // Without /F this asks the window to close, as the close button does.
  spawnSync('taskkill', ['/PID', String(child.pid)]);
  const code = await Promise.race([exited, sleep(30_000, 'still running', { ref: false })]);
  assert.notEqual(code, 'still running', 'the app did not close');
  await browser.close().catch(() => {});
  await until('the web view to end', () => webViews() === 0);
  app = null;
}

const heading = (page, name) => page.getByRole('heading', { level: 1, name }).waitFor();
const button = (page, name) => page.getByRole('button', { name, exact: true });

// A start with no backup place opens step 3.1 before anything else (docs/specs/W5-first-start.md 5.2), at every start
// until a place is set; "Not now" leads on to the screen the start would have opened.
async function overview(page, name = /^Overview, tax year \d{4}$/) {
  await heading(page, new RegExp(`${name.source}|^Use your Google Drive$`));
  if (await page.getByRole('heading', { level: 1, name: 'Use your Google Drive' }).count()) await button(page, 'Not now').click();
  await heading(page, name);
}

// A failure in `fill` would quote what it was typing.
async function type(page, words) {
  try {
    await page.locator('#words').fill(words);
  } catch {
    throw new Error('could not type into the field');
  }
}

async function refused(page, words, send, message) {
  await type(page, words);
  await button(page, send).click();
  await page.locator('.error', { hasText: message }).waitFor();
}

async function narrow(page, screen) {
  await page.setViewportSize({ width: 1024, height: 700 });
  assert.deepEqual(await overflowing(page), [], `E4: ${screen} is too wide at 1024 by 700`);
}

function credentials() {
  const list = execFileSync('cmdkey', ['/list'], { encoding: 'utf8' });
  return [...new Set(list.match(/HARVEST\/data-key\/[0-9a-f]{32}/g) ?? [])];
}

async function firstRun() {
  const { page } = await launch();
  await heading(page, 'Welcome to HARVEST');
  const command = webViewCommand();
  assert.ok(command.includes(`--user-data-dir="${join(data, 'EBWebView')}"`), 'the web view does not keep its data in the app folder');
  assert.ok(command.includes('--edge-webview-disable-crash-reporting=1'), 'the web view still sends its own crash reports');
  step('the web view uses the app folder and its crash reporting is off');

  // Loaded once more, so that every request the page makes is seen.
  const requests = [];
  page.on('request', (request) => requests.push(request.url()));
  const ipcSeen = watchIpc(page);
  const warned = [];
  page.on('console', (message) => { if (message.text().includes(FALLBACK)) warned.push(message.text()); });
  await page.reload();
  await heading(page, 'Welcome to HARVEST');
  // Step 1 has no word of the code on it.
  assert.equal(await page.locator('.sheet').count(), 0, 'E1: the words are on the page before step 2');
  await narrow(page, 'the welcome');
  await button(page, 'Start').click();
  await heading(page, 'Print your recovery sheet');
  await page.locator('.sheet .words li').first().waitFor();
  // The sheet is on the page twice; the second copy is for the printer.
  assert.equal(await page.locator('.sheet').count(), 2, 'E1: the sheet is not drawn twice');
  const pairs = await page.$$eval('.sheet:not(.sheet-copy) .words li', (lines) => lines.map((line) => line.lastChild.textContent));
  const words = pairs.flatMap((pair) => pair.split(' '));
  secrets.push(...words);
  assert.equal(words.length, 8);
  const sheet = (await page.locator('.sheet-number').first().textContent()).replace('Sheet number ', '');
  await narrow(page, 'the words');

  await page.emulateMedia({ media: 'print' });
  const printed = await page.evaluate(() =>
    [...document.querySelectorAll('body *')]
      .filter((el) => !el.closest('.sheet') && !el.querySelector('.sheet') && el.getClientRects().length > 0 && getComputedStyle(el).visibility !== 'hidden')
      .map((el) => `${el.tagName}.${el.getAttribute('class')}`));
  assert.deepEqual(printed, [], 'E1: more than the sheets would be printed');
  assert.equal(await page.locator('.sheet:visible').count(), 2, 'E1: both copies would not be printed');
  const copies = await page.$$eval('.sheet', (sheets) => sheets.map((sheet) => [sheet.querySelector('.print-only').textContent, getComputedStyle(sheet).breakBefore]));
  assert.deepEqual(copies, [['Copy 1 of 2', 'auto'], ['Copy 2 of 2', 'page']], 'E1: the copies are not numbered, each on its page');
  await page.emulateMedia({ media: null });
  step('E1 only the two copies of the sheet show in print, each on its own page');

  // The real preview would wait for a person.
  await page.evaluate(() => {
    window.prints = 0;
    window.print = () => { window.prints += 1; };
  });
  await button(page, 'Print two sheets').click();
  assert.equal(await page.evaluate(() => window.prints), 1);
  // What the system's window does when it ends; whether the installed app reports it is trial E8.
  await page.evaluate(() => window.dispatchEvent(new Event('afterprint')));
  await heading(page, 'Look at your two sheets');
  assert.equal(await page.locator('.sheet').count(), 0, 'E1: the words are still on the page after printing');
  const fonts = await page.evaluate(async () => {
    await document.fonts.ready;
    return [...document.fonts].filter((font) => font.status === 'loaded').map((font) => font.family.replaceAll('"', ''));
  });
  const label = await page.locator('label[for=words]').textContent();
  const ask = ['first', 'second', 'third', 'fourth'].findIndex((n) => label.includes(`The ${n} pair`));
  assert.ok(ask >= 0, 'E1: after a print one pair is asked for');
  await narrow(page, 'the typing form');
  await refused(page, pairs[(ask + 1) % 4], 'Go on', 'That does not match.');
  step('E1 printed, a wrong pair refused');
  await type(page, pairs[ask]);
  await button(page, 'Go on').click();
  await heading(page, 'Use your Google Drive');
  assert.equal(await page.locator('.sheet').count(), 0, 'E1: the words are on the page in step 3');
  await narrow(page, 'step 3.1');
  await button(page, 'Not now').click();
  await heading(page, /^Overview, tax year \d{4}$/);
  step('E1 the asked pair opens step 3.1, and Not now opens Overview');

  for (const family of ['Federo', 'Inter', 'IBM Plex Mono']) assert.ok(fonts.includes(family), `E1: ${family} did not load`);
  step('E1 all three fonts loaded');
  requests.push(...(await page.evaluate(() => performance.getEntriesByType('resource').map((entry) => entry.name))));
  assert.ok(requests.length > 0, 'E1: no request was seen');
  const origins = [...new Set(requests.map((url) => new URL(url).origin))];
  assert.deepEqual(origins.filter((origin) => !OWN.includes(origin)), [], 'E1: a request left the app');
  await sleep(500);
  assert.deepEqual(sent(ipcSeen), [], 'E1: a request for a command was sent, and the page may not send one');
  // Tauri tries its address first and says each time that it was refused. The commands of the page's start go out together,
  // so it may say so for each of them; after that it does not try again (held below, once every screen was opened).
  const atStart = warned.length;
  assert.ok(atStart <= 5, `E1: Tauri said ${atStart} times that its address of commands failed; the commands of the start are fewer`);
  step(`E1 ${requests.length} requests, all to ${origins.join(' and ')}, none sent for a command (${ipcSeen.length} refused by the policy); the console said so ${atStart} time(s)`);

  for (const screen of SCREENS) {
    // The rail adds what waits for him: "Documents, 1 needs you".
    await page.getByRole('navigation').getByRole('button', { name: new RegExp(`^${screen}`) }).click();
    await heading(page, screen === 'Overview' ? /^Overview/ : screen);
    await narrow(page, screen);
  }
  assert.equal(warned.length, atStart, 'E1: after its start the page tried the address of commands again');
  step('E4 no screen of the open app scrolls sideways at 1024 by 700, nor the set-up screens');

  const wer = execFileSync('reg', ['query', 'HKCU\\Software\\Microsoft\\Windows\\Windows Error Reporting\\ExcludedApplications', '/v', 'harvest.exe'], { encoding: 'utf8' });
  assert.match(wer, /harvest\.exe\s+REG_DWORD\s+0x1\b/, 'E1: harvest.exe is not excluded from error reports');
  step('E1 harvest.exe is excluded from Windows Error Reporting');

  const own = credentials();
  assert.equal(own.length, 1, 'E1: one credential');
  assert.ok(own[0].includes(sheet.replace('-', '').toLowerCase()), 'E1: the credential is not for this sheet');
  await close();
  return { words, target: own[0] };
}

async function secondStart() {
  // A dump left by an earlier run has to be gone after a start.
  const dump = join(data, 'EBWebView', 'Crashpad', 'reports', 'left-over.dmp');
  mkdirSync(join(dump, '..'), { recursive: true });
  writeFileSync(dump, 'not a real dump');

  const { page } = await launch();
  await overview(page);
  step('E1 closed and started again, it opens with no question');
  assert.ok(!existsSync(dump), 'a dump was left in the report folder');
  step('a dump left behind is removed at start');

  const second = start({});
  const code = await Promise.race([new Promise((resolve) => second.once('exit', resolve)), sleep(10_000, 'still running', { ref: false })]);
  if (code === 'still running') second.kill();
  assert.notEqual(code, 'still running', 'E2: the second copy did not exit');
  assert.equal(appProcesses(), 1, 'E2: one app process');
  step('E2 a second copy exits and one app process remains');
  await close();
}

// E5, as far as it runs without a person: 20 invented files into the inbox, the app killed while it
// takes them in, and all of them stored after the next start. A backup place is chosen in a window
// of the system, so the backup and the Recycle Bin are tried by hand.
const PDFS = join(import.meta.dirname, '..', '..', 'fixtures', 'synthetic');

async function intake() {
  const inbox = inboxFolder(powershell);
  await launch();
  await overview(app.page);
  await until('the inbox folder', () => existsSync(inbox));
  const pdfs = readdirSync(PDFS).filter((name) => name.endsWith('.pdf'));
  for (const name of pdfs) copyFileSync(join(PDFS, name), join(inbox, name));
  for (let i = pdfs.length; i < 20; i += 1) writeFileSync(join(inbox, `invented ${i}.txt`), `an invented note, number ${i}`);
  // Two sweeps, ten seconds apart, take a file.
  await sleep(12_000);
  app.child.kill();
  await app.exited;
  await app.browser.close().catch(() => {});
  await until('the web view to end', () => webViews() === 0);

  const { page } = await launch();
  await overview(page);
  await page.getByRole('button', { name: /^Documents/ }).click();
  const table = page.getByRole('table', { name: 'Your documents' });
  await until('20 stored files', async () => (await table.locator('tbody tr').count()) === 20, 180);
  await until('the reading to end', async () => (await table.getByText('Waiting', { exact: true }).count()) === 0, 180);
  assert.ok((await table.getByText('Read', { exact: true }).count()) > 0, 'E5: no statement was filed');
  assert.equal(readdirSync(inbox).length, 20, 'E5: without a backup no file may leave the inbox');
  await narrow(page, 'Documents with 20 files');
  step('E5 20 files are stored after a kill during intake, statements are filed, and the inbox keeps them');
  await close();
}

async function lostKey({ words, target }) {
  execFileSync('cmdkey', [`/delete:${target}`]);
  assert.deepEqual(credentials(), [], 'E3: the credential is still there');
  const { page } = await launch();
  await heading(page, 'Open your records');
  await page.getByText('Windows no longer has the key to these records.').waitFor();
  await narrow(page, 'recovery');
  step('E3 without its credential it asks for the sheet');

  await refused(page, OTHER.replace('liar', 'zzzz'), 'Open my records', 'Word 3 is not one HARVEST uses.');
  await refused(page, OTHER, 'Open my records', 'This sheet does not open these records.');
  assert.deepEqual(credentials(), [], 'E3: a refused code saved a credential');
  step('E3 a bad word and a wrong code are refused');

  await type(page, words.join(' '));
  await button(page, 'Open my records').click();
  await overview(page);
  assert.deepEqual(credentials(), [target], 'E3: the credential did not return');
  step('E3 the right words open Overview and the credential returns');
  await close();
}

// E6 to E10: the sorting screens, driven by the names and roles a person finds them by, never by a
// class name. The records here hold the invented statements that E5 took in. Each step says in one
// line what it saw; a failed one says which step, what it looked for, and keeps a picture.
const YEAR = '2025';
const SECTION = 'Other shops, the most money first';
const CATEGORY = 'Smoke supplies';
// Where the page's requests go, over all the starts of E6 to E10.
const asked = [];
const askedIpc = [];

const settle = () => sleep(800); // a button that stores does nothing in the first 600 ms of its pane

async function shoot(id) {
  try {
    mkdirSync(PICTURES, { recursive: true });
    const file = join(PICTURES, `${id}-${Date.now()}.png`);
    await app.page.screenshot({ path: file });
    console.error(`picture: ${file}`);
  } catch (error) {
    console.error(`no picture could be taken: ${error.message}`);
  }
}

async function look(id, wanted, run) {
  try {
    console.log(`ok  ${id} ${await run()}`);
  } catch (error) {
    console.error(`FAILED ${id}: looked for ${wanted}`);
    await shoot(id);
    throw error;
  }
}

// A fault of a screen's size or keyboard (E10) is kept and told at the end, so that the other steps still run.
const faults = [];
async function soft(id, wanted, run) {
  try {
    console.log(`ok  ${id} ${await run()}`);
  } catch (error) {
    console.error(`FAULT ${id}: looked for ${wanted}\n${error.message}`);
    faults.push(`${id}: ${wanted}: ${error.message.split('\n')[0]}`);
    await shoot(id);
  }
}

const rail = (page, name) => page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: new RegExp(`^${name}`) });
const queue = (page) => page.getByRole('grid', { name: 'Questions' });
const pane = (page) => page.getByRole('complementary', { name: 'Question' });
const note = (page, text) => page.getByRole('status').filter({ hasText: text }).first();
const shops = (page) => queue(page).locator('tbody', { hasText: SECTION });

async function go(page, screen) {
  await rail(page, screen).click();
  await heading(page, screen === 'Overview' ? /^Overview/ : screen);
}

async function startSorting(page) {
  page.on('request', (request) => { asked.push(request.url()); if (new URL(request.url()).origin === IPC) askedIpc.push(request); });
  // The window of a hosted runner is about 1030 wide; there a question takes the place of the list.
  // The steps go through both side by side; `sizes` looks at the narrow ones.
  await page.setViewportSize({ width: 1280, height: 720 });
  await overview(page);
  const box = page.getByRole('combobox', { name: 'Tax year' });
  if ((await box.inputValue()) !== YEAR) await box.selectOption(YEAR);
  return page;
}

const shareOf = async (page) => {
  const bar = page.getByRole('progressbar');
  return (await bar.count()) ? bar.first().evaluate((el) => el.value) : 0;
};

async function killApp() {
  app.child.kill();
  await app.exited;
  await app.browser.close().catch(() => {});
  await until('the web view to end', () => webViews() === 0);
  app = null;
}

const name = async (row) => (await row.getByRole('rowheader').innerText()).trim();

// What is on Overview that must be as before after an undo.
async function figures(page) {
  await go(page, 'Overview');
  const totals = page.getByRole('region', { name: 'Totals to date' });
  await totals.waitFor();
  const sorted = await page.getByText(/^Money sorted: \d+%$/).first().innerText().catch(() => 'no share');
  return `${(await totals.innerText()).replace(/\s+/g, ' ')} | ${sorted}`;
}

async function sorting() {
  // E6
  const { page } = await launch();
  await startSorting(page);
  await go(page, 'Needs review');
  let filed;
  await look('E6', 'Needs review opens with "Your accounts" first', async () => {
    const first = queue(page).locator('tbody').first();
    await first.waitFor();
    assert.match((await first.innerText()).trim(), /^Your accounts/, 'the first section is not Your accounts');
    await first.getByRole('row').nth(1).click();
    await pane(page).getByRole('heading', { level: 2, name: 'Your accounts and cards' }).waitFor();
    return `the first section is "Your accounts"; its question "Your accounts and cards" is open`;
  });
  await soft('E10', 'the question about accounts fits and Tab reaches its buttons', () => sizes(page, 'Your accounts and cards'));
  await look('E6', 'every account answered as Both, then Save', async () => {
    const groups = pane(page).getByRole('radiogroup');
    const n = await groups.count();
    assert.ok(n > 0, 'no account is asked about');
    for (let i = 0; i < n; i += 1) await groups.nth(i).getByRole('radio', { name: 'Both' }).check();
    await settle();
    await pane(page).getByRole('button', { name: 'Save', exact: true }).click();
    await until('the question about accounts to go', async () => (await queue(page).getByRole('rowheader', { name: 'Your accounts and cards' }).count()) === 0);
    return `${n} accounts and cards answered as Both; the question is gone`;
  });
  const before = await shareOf(page);
  await look('E6', 'a shop filed under a new category, the share above what it was, no block of 5.1', async () => {
    await shops(page).waitFor();
    const row = shops(page).getByRole('row').nth(1);
    filed = await name(row);
    await row.click();
    await pane(page).getByRole('heading', { level: 2 }).waitFor();
    await settle();
    const under = pane(page).getByRole('combobox', { name: 'File under' });
    await under.selectOption({ label: 'Add a category' });
    await pane(page).getByRole('textbox', { name: 'Name', exact: true }).fill(CATEGORY);
    await pane(page).getByRole('radio', { name: 'A cost' }).check();
    await settle();
    await pane(page).getByRole('button', { name: 'Add', exact: true }).click();
    await note(page, `New category: ${CATEGORY}`).waitFor();
    await under.selectOption({ label: CATEGORY });
    await settle();
    await pane(page).getByRole('button', { name: /^File \d+ payments?$/ }).click();
    const said = await note(page, /Filed \d+ payments?/).innerText();
    assert.equal(await page.getByRole('heading', { name: /^This also changes/ }).count(), 0, 'a block of 5.1 came up');
    await until('the share to rise', async () => (await shareOf(page)) > before);
    return `"${said.replace(/\s+/g, ' ')}" The share went from ${before}% to ${await shareOf(page)}%; no block of 5.1`;
  });
  const sorted = await shareOf(page);

  // E7
  await killApp();
  await look('E7', 'after a kill the filing is there and "Go on where you stopped" opens the next question', async () => {
    const { page } = await launch();
    await startSorting(page);
    const said = await page.getByText(/^Money sorted: \d+%$/).first().innerText();
    assert.equal(said, `Money sorted: ${sorted}%`, 'the share is not what it was before the kill');
    await page.getByRole('button', { name: 'Go on where you stopped' }).click();
    await heading(page, 'Needs review');
    const next = await pane(page).getByRole('heading', { level: 2 }).innerText();
    assert.ok(next && next !== 'Your accounts and cards', `the question opened is "${next}"`);
    assert.equal(await queue(page).getByRole('rowheader', { name: filed }).count(), 0, `${filed} is asked about again`);
    return `Overview says "${said}", ${filed} is out of the queue, and "Go on where you stopped" opened "${next}"`;
  });

  // E8
  let other;
  const half = { share: '30', why: 'half' };
  await look('E8', 'half a split typed, a second waited, the app killed, and the text is there', async () => {
    const { page } = app;
    await go(page, 'Needs review');
    const row = shops(page).getByRole('row').nth(1);
    other = await name(row);
    await row.click();
    await pane(page).getByRole('heading', { level: 2 }).waitFor();
    await settle();
    await pane(page).getByRole('button', { name: 'Split', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Split between business and personal' });
    await dialog.getByRole('textbox', { name: 'Business share, in percent' }).fill(half.share);
    await dialog.getByRole('textbox', { name: 'Why this share? Your accountant will see it.' }).fill(half.why);
    await soft('E10', 'the split form fits and Tab stays inside it', () => sizes(page, 'the split form'));
    await sleep(1500);
    await killApp();
    const again = await startSorting((await launch()).page);
    await go(again, 'Needs review');
    await queue(again).getByRole('rowheader', { name: other }).click();
    await pane(again).getByRole('heading', { level: 2 }).waitFor();
    await settle();
    await pane(again).getByRole('button', { name: 'Split', exact: true }).click();
    const back = again.getByRole('dialog', { name: 'Split between business and personal' });
    assert.equal(await back.getByRole('textbox', { name: 'Business share, in percent' }).inputValue(), half.share);
    assert.equal(await back.getByRole('textbox', { name: 'Why this share? Your accountant will see it.' }).inputValue(), half.why);
    return `${other}: the share ${half.share} and the reason "${half.why}" are in the form after the start`;
  });
  await look('E8', 'the split finished and undone, and the figures of Overview as before', async () => {
    const { page } = app;
    const dialog = page.getByRole('dialog', { name: 'Split between business and personal' });
    await dialog.getByRole('combobox', { name: 'Category' }).selectOption({ label: CATEGORY });
    // Escape keeps the draft: Overview is read with the form closed.
    await page.keyboard.press('Escape');
    const was = await figures(page);
    await go(page, 'Needs review');
    await queue(page).getByRole('rowheader', { name: other }).click();
    await settle();
    await pane(page).getByRole('button', { name: 'Split', exact: true }).click();
    await settle();
    await dialog.getByRole('button', { name: 'Save split' }).click();
    const said = await note(page, /Split: Business|The split is saved/).innerText();
    await page.getByRole('status').getByRole('button', { name: 'Undo' }).click();
    let now = '';
    await until('Overview to be as before', async () => (now = await figures(page)) === was, 20).catch(() => {
      throw new Error(`the figures of Overview are not as before the split.\nbefore: ${was}\nafter:  ${now}`);
    });
    return `"${said.replace(/\s+/g, ' ')}" was undone and Overview reads as before (${was.length} characters compared)`;
  });

  // E9
  const { page: view } = app;
  await go(view, 'Transactions');
  const search = view.getByRole('textbox', { name: 'Search', exact: true });
  const rows = view.getByRole('grid').getByRole('row');
  let amount = '';
  await look('E9', 'Transactions finds the shop by its name and by an amount', async () => {
    await search.fill(filed);
    await rows.filter({ has: view.getByRole('rowheader', { name: filed }) }).first().waitFor();
    const found = await view.getByRole('status').filter({ hasText: / shown( for |$)/ }).first().innerText();
    amount = (await rows.filter({ has: view.getByRole('rowheader', { name: filed }) }).first().innerText()).match(/\d[\d,]*\.\d\d/)[0].replaceAll(',', '');
    await search.fill(amount);
    await rows.filter({ has: view.getByRole('rowheader', { name: filed }) }).first().waitFor();
    return `searching "${filed}": ${found}; searching ${amount}: the shop is among the rows`;
  });
  await soft('E10', 'Transactions with a payment open fits and Tab reaches its buttons', async () => {
    await rows.filter({ has: view.getByRole('rowheader', { name: filed }) }).first().click();
    await view.getByRole('complementary', { name: 'Payment details' }).waitFor();
    return sizes(view, 'Transactions with the payment open');
  });
  await look('E9', 'the detail draws a page that is not of one colour, with the mark inside it, and a right-click opens no menu', async () => {
    // What the detail asks for is kept as the page sends it (the page sends its commands by postMessage alone, and only
    // chrome.webview.postMessage can be wrapped), to be asked again below, by the same call and the same size.
    await view.evaluate(() => {
      const host = window.chrome.webview;
      const send = host.postMessage.bind(host);
      window.imageAsk = null;
      host.postMessage = (text) => {
        try {
          const message = JSON.parse(text);
          if (message.cmd === 'page_image' && !window.imageAsk) window.imageAsk = message.payload;
        } catch { /* not a command of the page */ }
        return send(text);
      };
    });
    await view.getByRole('button', { name: 'Open transaction detail' }).click();
    const canvas = view.getByRole('img', { name: /^Page \d+ of / });
    await canvas.waitFor();
    const colours = () => canvas.evaluate((el) => {
      const { data } = el.getContext('2d').getImageData(0, 0, el.width, el.height);
      const seen = new Set();
      for (let i = 0; i < data.length && seen.size < 3; i += 4 * 13) seen.add(`${data[i]},${data[i + 1]},${data[i + 2]}`);
      return seen.size;
    });
    await until('a drawn page', async () => (await colours()) > 1, 30);
    const mark = view.getByText('This line').first().locator('xpath=..');
    await mark.waitFor();
    const [outer, inner] = [await canvas.boundingBox(), await mark.boundingBox()];
    const inside = inner.x >= outer.x - 1 && inner.y >= outer.y - 1 && inner.x + inner.width <= outer.x + outer.width + 1 && inner.y + inner.height <= outer.y + outer.height + 1;
    assert.ok(inside, `the mark ${JSON.stringify(inner)} is not inside the page ${JSON.stringify(outer)}`);
    await view.evaluate(() => {
      window.menu = [];
      window.addEventListener('contextmenu', (e) => window.menu.push(e.defaultPrevented));
    });
    await view.mouse.click(outer.x + outer.width / 2, outer.y + outer.height / 2, { button: 'right' });
    assert.deepEqual(await view.evaluate(() => window.menu), [true], 'the right-click was not refused');
    assert.equal(await view.getByRole('menu').count(), 0, 'a menu is open');
    return `the page is drawn in more than one colour, the mark lies inside it, and a right-click is refused`;
  });
  await soft('E10', 'the detail fits and Tab reaches its buttons', () => sizes(view, 'the detail of one payment'));
  // The cost of having no address for requests: the page's answer comes by the page's own callback, as one packed string
  // (pack.rs). The time of the call in the page, from the call to the pixels, 12 times at the size the detail asks for and
  // at the widest the core draws; the packed bytes are printed too.
  const PICTURE_LIMIT_MS = 1000;
  const WIDEST_ASKED = 2000;
  await soft('E9', `page_image takes no more than ${PICTURE_LIMIT_MS} ms, at the size of the detail and at the widest`, async () => {
    const ask = await view.evaluate(() => window.imageAsk);
    assert.ok(ask && ask.document && ask.width > 0, `the page's first page_image was not seen (${JSON.stringify(ask)})`);
    const found = [];
    for (const width of [ask.width, WIDEST_ASKED]) {
      const { times, packed, pixels } = await view.evaluate(async ({ ask, width }) => {
        // As readPicture of pageIpc.ts takes the answer apart, without its checks: the string, then the tokens.
        const unpack = (answer) => {
          const text = atob(answer);
          const at = (i) => text.charCodeAt(i);
          const [w, h] = [0, 1].map((n) => at(n * 4) + at(n * 4 + 1) * 256 + at(n * 4 + 2) * 65536);
          const out = new Uint8ClampedArray(w * h * 4);
          let from = 16;
          let done = 0;
          while (done < w * h) {
            const kind = at(from++);
            let n = 0;
            for (let shift = 0, next = 128; next & 128; shift += 7) { next = at(from++); n += (next & 127) * 2 ** shift; }
            if (kind === 0) { for (let k = done * 4, stop = from + n * 4; from < stop; k++, from++) out[k] = at(from); }
            else {
              for (let k = 0; k < 4; k++) out[done * 4 + k] = at(from + k);
              from += 4;
              for (let filled = 4; filled < n * 4; filled *= 2) out.copyWithin(done * 4 + filled, done * 4, done * 4 + Math.min(filled, n * 4 - filled));
            }
            done += n;
          }
          return out.length;
        };
        const times = [];
        let packed = 0;
        let pixels = 0;
        for (let i = 0; i < 12; i++) {
          const began = performance.now();
          const got = await window.__TAURI_INTERNALS__.invoke('page_image', { ...ask, width });
          if (typeof got !== 'string') throw new Error(`page_image answered ${JSON.stringify(got).slice(0, 80)}`);
          pixels = unpack(got);
          times.push(performance.now() - began);
          packed = got.length;
        }
        return { times, packed, pixels };
      }, { ask, width });
      const sorted = [...times].sort((a, b) => a - b);
      const [median, slowest] = [sorted[Math.floor(sorted.length / 2)], sorted[sorted.length - 1]];
      found.push({ width, packed, pixels, median, slowest, runs: times.length });
    }
    const said = found.map((f) => `${f.width} px: ${f.packed} packed characters of ${f.pixels} bytes, median ${Math.round(f.median)} ms, slowest ${Math.round(f.slowest)} ms of ${f.runs}`).join('; ');
    const over = found.filter((f) => f.slowest > PICTURE_LIMIT_MS);
    assert.deepEqual(over, [], `page_image over the limit of ${PICTURE_LIMIT_MS} ms: ${said}`);
    return `page_image ${said}`;
  });

  // E10 for every screen of the rail, with the year chosen.
  for (const screen of SCREENS) {
    await go(view, screen);
    await soft('E10', `${screen} fits at 1024 and 512 wide and Tab reaches its buttons`, () => sizes(view, screen));
  }
  await look('E10', 'only the app\'s own addresses were asked', async () => {
    const origins = [...new Set(asked.map((url) => new URL(url).origin))];
    assert.deepEqual(origins.filter((origin) => !OWN.includes(origin)), [], 'a request left the app');
    assert.deepEqual(sent(askedIpc), [], 'a request for a command was sent, and the page may not send one');
    return `${asked.length} requests since E6, all to ${origins.join(' and ')}, none sent for a command (${askedIpc.length} refused by the policy)`;
  });

  // Speed, as far as only a page can show it.
  await look('Speed', 'changing the year until Needs review shows (700 ms with the records\' part)', async () => {
    await go(view, 'Needs review');
    const box = view.getByRole('combobox', { name: 'Tax year' });
    const years = await box.locator('option').evaluateAll((all) => all.map((o) => o.value));
    const to = years.find((y) => y !== YEAR);
    assert.ok(to, 'there is no other year to move to');
    const took = await box.evaluate(async (el, to) => {
      const start = performance.now();
      let last = start;
      const watch = new MutationObserver(() => (last = performance.now()));
      watch.observe(document.body, { subtree: true, childList: true, characterData: true, attributes: true });
      Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(el, to);
      el.dispatchEvent(new Event('change', { bubbles: true }));
      // Settled: nothing in the page has changed for 300 ms.
      while (performance.now() - last < 300) await new Promise((resolve) => setTimeout(resolve, 50));
      watch.disconnect();
      return last - start;
    }, to);
    assert.ok(took <= 700, `the year took ${Math.round(took)} ms to show, budget 700 ms`);
    await box.selectOption(YEAR);
    return `to ${to} the page settled after ${Math.round(took)} ms, on the records of this house (no 12,000 payments)`;
  });
  // What he searched for is there again after a start: the rows to come are to be all of them.
  await go(view, 'Transactions');
  await search.fill('');
  // It opens where he left: not on the screen whose opening is timed.
  await go(view, 'Overview');
  await settle();
  await view.addInitScript(houseScript(HOUSE));
  await view.reload();
  await overview(view, /^Needs review|^Overview|^Transactions/);
  await look('Speed', `Transactions with ${HOUSE.toLocaleString('en-US')} invented payments: rows, a key in the search, a scroll step`, async () => {
    const found = await measureRegister(view, (line) => console.log(`ok  Speed ${line}`));
    within(found);
    return 'the page is inside its budgets for rows, a key and a scroll step';
  });
  await killApp();
}

// E11 to E15: the export for the accountant, in the installed app. The folder is chosen in the system's own
// window, which is driven by `choose.ps1`; what Explorer shows is read by `explorer.ps1`. A step that
// fails is told as a FAULT, and the next one goes on; the picture is of the page.

// E14 drops what an export made back into the inbox. The app does not know its own files yet: that is
// task A10 (branch w3/export-back), whose words the step looks for. Set to false to leave the step out
// while A10 is not in the branch the test runs on.
const A10_IS_IN = true;
// `harvest-cli`, built by the job (E12).
const CLI = process.env.HARVEST_CLI;
// What the whole of E11 to E15 may take; the plan allows the smoke job three minutes more than it had.
const EXPORT_SECONDS = 170;
const BIG = { count: 8, megabytes: 40 };

const script = (name, ...args) => execFileSync('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(import.meta.dirname, name), ...args], { encoding: 'utf8', timeout: 90_000 });
const sha = (file) => createHash('sha256').update(readFileSync(file)).digest('hex');
const cents = (text) => Math.round(Number(text.replace(/[^0-9.\-]/g, '')) * 100);
const same = (a, b) => a.replaceAll('/', '\\').replace(/\\+$/, '').toLowerCase() === b.replaceAll('/', '\\').replace(/\\+$/, '').toLowerCase();

// The folders that Explorer's windows show now.
const explorerWindows = () =>
  script('explorer.ps1').split('\n').map((line) => line.trim()).filter((line) => line.startsWith('{')).map((line) => JSON.parse(line));
const shownPath = (window) => window.path ?? (window.url?.startsWith('file:///') ? decodeURIComponent(window.url.slice(8)) : null);

// Waits for a window of Explorer that shows `folder` exactly, closes it, and says which it was.
async function inExplorer(folder) {
  let seen = [];
  await waitFor(`Explorer to show ${folder}`, () => {
    seen = explorerWindows().map(shownPath);
    return seen.some((path) => path && same(path, folder));
  }, 30).catch((error) => {
    throw new Error(`${error.message}. Its windows show: ${seen.length ? seen.map((p) => `"${p}"`).join(', ') : 'nothing'}`);
  });
  script('explorer.ps1', '-Close', folder);
}

// The categories of Overview, each with the figure it shows.
async function overviewCategories(page) {
  await go(page, 'Overview');
  const rows = page.locator('table.categories tbody tr[data-pieces]');
  await rows.first().waitFor();
  return rows.evaluateAll((all) => all.map((row) => ({ name: row.querySelector('th').innerText.trim(), shown: row.querySelectorAll('td')[1].innerText.trim() })));
}

async function exporting() {
  const began = Date.now();
  const documents = powershell("[Environment]::GetFolderPath('MyDocuments')");
  // A comma and a space in the name, as the plan wants for E11.
  const place = join(documents, 'Smoke, Accountant');
  // Where the files go: the default until the page says that his choice took. Every step after the choice
  // looks where the page and the settings really send them, so that a failed choice takes no other step with it.
  let folder = join(documents, 'HARVEST Exports', String(EXPORT_YEAR));
  mkdirSync(place, { recursive: true });
  const { page } = await launch();
  await startSorting(page);
  await openExport(page);
  const listing = () => (existsSync(folder) ? readdirSync(folder).sort().map((name) => `${name} (${statSync(join(folder, name)).size} bytes)`) : []);
  const parts = () => (existsSync(folder) ? readdirSync(folder).filter((name) => name.endsWith('.harvest-part')) : []);
  const days = dayNames();
  const namesFor = (made, nth) => {
    const wanted = days.map((day) => namesOf(day, nth));
    const ok = wanted.find((n) => n.workbook === made.workbook && n.packet === made.packet);
    assert.ok(ok, `the dialog names "${made.workbook}" and "${made.packet}"; wanted "${wanted[0].workbook}" and "${wanted[0].packet}"`);
  };
  let one = null;

  // E11
  await soft('E11', 'the default folder is in Documents, and he can choose another in the system\'s own window', async () => {
    const was = (await exportLook(page)).folder;
    assert.match(was, /HARVEST Exports/, `the page says the files go to "${was}"`);
    await page.getByRole('button', { name: 'Change', exact: true }).click();
    let failed = null;
    try {
      console.log(script('choose.ps1', place).trim());
    } catch (error) {
      failed = error;
    }
    // Whatever the window did, the page says where the files go now.
    const now = (await exportLook(page)).folder;
    if (now.includes('Smoke, Accountant')) folder = join(place, String(EXPORT_YEAR));
    if (failed) throw new Error(`${failed.message.split('\n').slice(0, 12).join('\n')}\nThe page says the files go to "${now}"; the steps that follow use ${folder}`);
    return `the page said "${was}" and now says "${now}"`;
  });
  await soft('E11', 'export 2025 with open items: both files stand in the folder under their names, and the dialog names the open ones', async () => {
    const asked = (await exportLook(page)).papers;
    one = await runExport(page);
    namesFor(one, 1);
    assert.ok(one.open >= 1, `the dialog names no open item: ${one.text}`);
    assert.deepEqual(listing().map((l) => l.replace(/ \(\d+ bytes\)$/, '')).sort(), [one.packet, one.workbook].sort(), `the folder holds: ${listing().join('; ')}`);
    for (const name of [one.workbook, one.packet]) assert.equal(readFileSync(join(folder, name)).subarray(0, 2).toString('latin1'), 'PK', `${name} is no zip file`);
    assert.deepEqual(parts(), [], 'a part of a file is left');
    // Every paper that belongs in the packet is in it: as many as the page counted for it, none empty, and
    // each file that this test put in the inbox and that no reader knows (all "not dated") with its own size.
    const entries = zipEntries(join(folder, one.packet)).filter((e) => !e.name.endsWith('/'));
    const papers = entries.filter((e) => !/(^|\/)(harvest-export\.txt|Index of papers\.txt)$/.test(e.name));
    const expected = Object.entries(asked.counts).filter(([kind]) => kind !== 'Left out').reduce((n, [, count]) => n + count, 0);
    assert.equal(papers.length, expected, `the page counts ${expected} papers for the packet (${JSON.stringify(asked.counts)}), the zip holds ${papers.length}: ${papers.map((e) => e.name).join('; ')}`);
    assert.deepEqual(papers.filter((e) => e.size === 0).map((e) => e.name), [], 'a paper of the packet is empty');
    const byName = new Map(papers.map((e) => [e.name.split('/').pop().replace(/^P\d+ /, ''), e.size]));
    const inbox = inboxFolder(powershell);
    const owed = readdirSync(inbox).filter((name) => /^invented .*\.txt$/.test(name));
    assert.ok(owed.length > 0, 'the inbox holds none of the notes this test made');
    const lacking = owed.filter((name) => byName.get(name) !== statSync(join(inbox, name)).size);
    assert.deepEqual(lacking, [], `papers of the inbox that are not in the packet with their size (the zip holds: ${[...byName.keys()].join('; ')})`);
    return `${listing().join('; ')}; the dialog names ${one.open} open things; the packet holds ${papers.length} papers (${papers.reduce((n, e) => n + e.size, 0)} bytes), the page said ${asked.note}`;
  });
  await soft('E11', 'Open folder opens exactly this folder in Explorer', async () => {
    assert.ok(one, 'no export was made');
    const refused = await openFolder(page);
    assert.equal(refused, '', `the app said: ${refused}`);
    await inExplorer(folder);
    return `Explorer showed ${folder}`;
  });
  if (one) await closeDialog(page).catch(() => {});

  // E12 reads the total cells of the workbook in two ways. `workbookTotals` (export.mjs) reads the sheets, plain
  // XML in a zip, with node alone: it costs nothing, so every pull request runs it. `harvest-cli book-totals`
  // is the command the plan names, but building it takes about four minutes of the runner (harvest-core is
  // built once more with the feature `check`), so only `main` and a run by hand build it (app.yml) and set
  // HARVEST_CLI; then its lines must be the same as the ones read here, which also keeps the reader honest.
  await soft('E12', 'the total cells of the workbook equal the figures of Overview, to the cent', async () => {
    assert.ok(one, 'no export was made');
    const file = join(folder, one.workbook);
    const read = workbookTotals(file);
    assert.ok(read.length > 0, 'the workbook holds no total cell');
    const totals = new Map();
    for (const t of read) totals.set(t.name, [...(totals.get(t.name) ?? []), t.cents]);
    const shown = await overviewCategories(page);
    assert.ok(shown.length > 0, 'Overview shows no category');
    const wrong = shown.filter((c) => !(totals.get(c.name) ?? []).includes(cents(c.shown)));
    assert.deepEqual(wrong.map((c) => `${c.name}: Overview ${c.shown}, workbook ${JSON.stringify(totals.get(c.name) ?? 'no sheet')}`), [], `sheets of the workbook: ${[...totals.keys()].join(', ')}`);
    let how = 'read by the test';
    if (CLI) {
      const told = execFileSync(CLI, ['book-totals', file], { encoding: 'utf8' }).trim().split('\n').map((line) => line.split(' '));
      const cli = told.map(([, sheet, cell, amount]) => `${sheet} ${cell} ${cents(amount)}`);
      assert.deepEqual(cli, read.map((t) => `${t.sheet} ${t.cell} ${t.cents}`), 'harvest-cli book-totals and the reader of the test disagree');
      how = 'read by the test and by harvest-cli, the same';
    }
    return `${shown.length} categories: ${shown.map((c) => `${c.name} ${c.shown}`).join(', ')}; the same to the cent in ${read.length} total cells (${how})`;
  });

  // E13
  let two = null;
  await soft('E13', 'export again: two more files, the first two byte for byte as they were, "No figure has changed"', async () => {
    assert.ok(one, 'no export was made');
    const first = [one.workbook, one.packet].map((name) => sha(join(folder, name)));
    await openExport(page);
    const said = await waitFor('"No figure has changed" before the click', async () => (await exportLook(page)).changed.find((line) => line.startsWith('No figure has changed')), 20)
      .catch(async (error) => { throw new Error(`${error.message}; the page says: ${JSON.stringify((await exportLook(page)).changed)}`); });
    two = await runExport(page);
    namesFor(two, 2);
    assert.deepEqual([one.workbook, one.packet].map((name) => sha(join(folder, name))), first, 'the first two files are not as they were');
    assert.equal(listing().length, 4, `the folder holds: ${listing().join('; ')}`);
    assert.deepEqual(parts(), []);
    await closeDialog(page);
    return `"${said}"; ${two.workbook} and ${two.packet} are new, the first two have the same hashes`;
  });
  await soft('E13', 'one payment sorted and exported again: the category is named with both figures', async () => {
    assert.ok(two, 'no second export was made');
    await go(page, 'Needs review');
    const row = shops(page).getByRole('row').nth(1);
    await row.waitFor({ timeout: 10_000 }).catch(() => { throw new Error('no shop is left to sort in "Other shops"'); });
    await row.click();
    await pane(page).getByRole('heading', { level: 2 }).waitFor();
    await settle();
    await pane(page).getByRole('combobox', { name: 'File under' }).selectOption({ label: CATEGORY });
    await settle();
    await pane(page).getByRole('button', { name: /^File \d+ payments?$/ }).click();
    const filed = await note(page, /Filed \d+ payments?/).innerText();
    await openExport(page);
    const both = new RegExp(`^${CATEGORY} was -?\\$[\\d,]+\\.\\d\\d \\(.+\\), is -?\\$[\\d,]+\\.\\d\\d \\(\\d+\\)\\.$`);
    const said = await waitFor('the category with both figures', async () => (await exportLook(page)).changed.find((line) => both.test(line)), 20)
      .catch(async (error) => { throw new Error(`${error.message}; the page says: ${JSON.stringify((await exportLook(page)).changed)}`); });
    const three = await runExport(page);
    namesFor(three, 3);
    await closeDialog(page);
    return `${filed.replace(/\s+/g, ' ')} Then "${said}"; the third export is ${three.workbook}`;
  });

  // E15 needs a packet that takes a moment to write: six invented files of 24 MB each, which no reader
  // knows, go into the inbox first. They stay in the records, and the later steps take them along.
  let heavy = false;
  await soft('E15', 'six large invented files are stored, so that the packet takes a few seconds', async () => {
    const inbox = inboxFolder(powershell);
    await go(page, 'Documents');
    const table = page.getByRole('table', { name: 'Your documents' });
    const stored = await table.locator('tbody tr').count();
    for (let i = 0; i < BIG.count; i += 1) writeFileSync(join(inbox, `invented big ${i}.bin`), randomBytes(BIG.megabytes * 1024 * 1024));
    await waitFor(`${BIG.count} more stored files`, async () => (await table.locator('tbody tr').count()) === stored + BIG.count, 150);
    heavy = true;
    return `${stored} files before, ${stored + BIG.count} now`;
  });
  await soft('E15', 'Stop in the middle of the packet: the folder is as before, and no part is left', async () => {
    const before = listing();
    await openExport(page);
    const asked = (await exportLook(page)).papers;
    const started = await inThePacket(page);
    if (started.finished) throw new Error(`the packet was ${started.finished} after ${started.took} ms, before a stop could reach it; the steps: ${started.seen.join(', ')}${heavy ? '' : ' (the large files were not stored)'}. The page said: ${asked.note} ${JSON.stringify(asked.counts)}. The folder now: ${listing().join('; ')}. The stop in the middle was not tried`);
    const stop = await stopIt(page, started);
    if (stop.finished) throw new Error(`the export was ${stop.finished} before Stop was answered; the steps: ${stop.seen.join(', ')}`);
    const words = await stoppedWords(page);
    assert.deepEqual(listing(), before, `the folder is not as before. Before: ${before.join('; ')}. Now: ${listing().join('; ')}`);
    assert.deepEqual(parts(), []);
    return `${asked.note} ${JSON.stringify(asked.counts)}; stopped by ${stop.how} at ${stop.at.done} of ${stop.at.of} papers, "${words}" after ${stop.until} ms; the folder holds the same ${before.length} files`;
  });
  await soft('E15', 'the app killed in the middle of the packet: after the next start no part is left and no new file has a good name', async () => {
    const before = listing();
    await openExport(page);
    const asked = (await exportLook(page)).papers;
    const started = await inThePacket(page);
    if (started.finished) throw new Error(`the packet was ${started.finished} after ${started.took} ms, before the app could be killed; the page said: ${asked.note}; the steps: ${started.seen.join(', ')}. The kill in the middle was not tried`);
    const during = parts();
    await killApp();
    const { page: again } = await launch();
    await startSorting(again);
    await waitFor('the parts to be removed by the start', () => parts().length === 0, 60).catch(() => {
      throw new Error(`after the start the folder holds: ${listing().join('; ')}`);
    });
    assert.deepEqual(listing(), before, `the folder is not as before. Before: ${before.join('; ')}. Now: ${listing().join('; ')}`);
    return `killed at ${started.at.done} of ${started.at.of} papers with ${during.length} parts in the folder; after the start the folder holds the same ${before.length} files`;
  });

  // E14, last: the files come back in.
  if (!A10_IS_IN) {
    console.log('ok  E14 not run: the app does not know its own files yet (task A10, branch w3/export-back); set A10_IS_IN in walk.mjs when it is in');
  } else {
    await soft('E14', 'the workbook, the zip and the whole unpacked packet dropped into the inbox: no figure moves, no new paper, each has its words', async () => {
      assert.ok(one, 'no export was made');
      const inbox = inboxFolder(powershell);
      const { page: view } = app;
      await go(view, 'Documents');
      const table = view.getByRole('table', { name: 'Your documents' });
      const rows = await table.locator('tbody tr').count();
      const read = await table.getByText('Read', { exact: true }).count();
      const was = await figures(view);
      await go(view, 'Documents');
      const unpacked = join(tmpdir(), `harvest-unpacked-${process.pid}`);
      // Not Expand-Archive: under the runner's newer PowerShell it takes the wrong module, and says so without failing.
      powershell(`$ErrorActionPreference = 'Stop'; Add-Type -AssemblyName System.IO.Compression.FileSystem; [IO.Compression.ZipFile]::ExtractToDirectory('${join(folder, one.packet)}', '${unpacked}')`);
      const files = readdirSync(unpacked, { recursive: true, withFileTypes: true }).filter((f) => f.isFile()).length;
      assert.ok(files > 20, `the packet was unpacked to ${files} files only`);
      copyFileSync(join(folder, one.workbook), join(inbox, one.workbook));
      copyFileSync(join(folder, one.packet), join(inbox, one.packet));
      cpSync(unpacked, join(inbox, 'unpacked packet'), { recursive: true });
      // Words of 6.3, as messages.ts has them (A10): the packet is listed among the files that were not taken in;
      // the workbook is a stored file, "Made by HARVEST", whose words stand in its details.
      const ofPacket = 'This is a packet HARVEST made. Its papers are here already. Nothing was taken in.';
      const ofWorkbook = 'This is a file HARVEST made. It is kept. Nothing in it is counted or learned.';
      // Two sweeps, ten seconds apart, take a file; the reading of the rest follows.
      await waitFor('the words of the packet', async () => (await view.getByText(ofPacket).count()) > 0, 120)
        .catch(async (error) => { throw new Error(`${error.message}; the screen says: ${(await view.locator('body').innerText()).replace(/\s+/g, ' ').slice(0, 600)}`); });
      await waitFor('the workbook among the documents', async () => (await table.getByRole('button', { name: one.workbook, exact: true }).count()) > 0, 120);
      await table.getByRole('button', { name: one.workbook, exact: true }).click();
      const details = view.getByRole('complementary', { name: 'Document details' });
      await details.getByText(ofWorkbook).waitFor({ timeout: 10_000 }).catch(async () => { throw new Error(`the details of the workbook say: ${(await details.innerText()).replace(/\s+/g, ' ')}`); });
      await waitFor('the reading to end', async () => (await table.getByText('Waiting', { exact: true }).count()) === 0, 120);
      const after = await table.locator('tbody tr').count();
      // The workbook, and at most the mark and the index that the packet holds as text; no paper of it twice.
      assert.ok(after - rows <= 3, `${after - rows} documents were added (${rows} before, ${after} now)`);
      assert.equal(await table.getByText('Read', { exact: true }).count(), read, 'a new statement was read');
      assert.equal(await figures(view), was, 'a figure moved');
      // For E5, which counts the stored files after the uninstall.
      writeFileSync(join(tmpdir(), 'harvest-smoke-stored.txt'), String(after));
      return `${files} files of the unpacked packet, the packet and the workbook came back: no figure moved and no statement was read; ${after - rows} documents were added (the workbook among them); the packet and the workbook have their words`;
    });
  }

  if (app) await close();
  const took = Math.round((Date.now() - began) / 1000);
  await soft('E11-E15', `the steps took no more than ${EXPORT_SECONDS} s`, async () => {
    assert.ok(took <= EXPORT_SECONDS, `they took ${took} s, over the ${EXPORT_SECONDS} s that the plan allows the job to grow by`);
    return `${took} s from the start of the app to its end`;
  });
}

// B0 to B9: backup, the Recycle Bin and a restore as on a new PC (backup.mjs). They run after the export, which
// leaves the app closed, and give the records and the key back as they were, for E3 and for the count of E5.
// What the plan allows the job to grow by for them, and for the export, is three minutes each.
const BACKUP_SECONDS = 180;

async function backingUp(run) {
  await backupSteps({
    launch, close, killApp, soft, powershell, script, credentials, startSorting, figures,
    type, words: run.words, target: run.target, seconds: BACKUP_SECONDS,
    app: () => app,
    deleteKey: (target) => execFileSync('cmdkey', [`/delete:${target}`]),
  });
}

// E16 to E18 (report.mjs, startover.mjs, help.mjs): the report, "Start over" and "Go back", and "How it works". They run
// after the backup steps, which leave the records as they were and the app closed, and before E3. What the plan
// allows the job to grow by for them is three minutes.
const HELP_SECONDS = 180;

async function helping(run) {
  const began = Date.now();
  const env = {
    launch, close, killApp, soft, powershell, script, credentials, startSorting, figures, target: run.target,
    app: () => app, armPort, adopt, count: appProcesses,
  };
  await helpSteps(env);
  const missed = await startOverSteps(env);
  await soft('E16-E18', `the steps took no more than ${HELP_SECONDS} s`, async () => {
    const took = Math.round((Date.now() - began) / 1000);
    assert.ok(took <= HELP_SECONDS, `they took ${took} s, over the ${HELP_SECONDS} s that the plan allows the job to grow by`);
    return `${took} s from the start of the app to its end${missed.length ? `; MISSED, so not proved: ${missed.join(', ')}` : ''}`;
  });
}

try {
  const run = await firstRun();
  await secondStart();
  await intake();
  await sorting();
  await exporting();
  await backingUp(run);
  await helping(run);
  await lostKey(run);
  if (faults.length) {
    console.error(`${faults.length} fault(s) of the screens, found by E10:\n${faults.map((f) => `  ${f}`).join('\n')}`);
    process.exit(1);
  }
} catch (error) {
  let text = String(error?.stack ?? error);
  for (const word of secrets) text = text.replace(new RegExp(word, 'gi'), '***');
  console.error(text);
  app?.child.kill();
  forgetPort();
  // The stand-in for mailto: must not stay, whatever failed.
  try { mailtoBack(script); } catch { /* nothing was registered, or it is put back by the step */ }
  process.exit(1);
}
process.exit(0);
