// E1 to E4 against the installed app, through the web view's debugging port.
// The recovery words are read from the page, typed back and never printed; no picture is taken.
import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { chromium } from 'playwright-core';

const exe = process.argv[2];
const data = join(process.env.LOCALAPPDATA, 'io.github.tttsnb.harvest');
const OWN = ['http://tauri.localhost', 'http://ipc.localhost'];
// The web view's loader reads this for a program that runs as administrator, as a hosted runner's
// does, and there ignores the environment variable.
const POLICY = ['HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments', '/v', 'harvest.exe'];
const SCREENS = ['Documents', 'Needs review', 'Transactions', 'Tax forms', 'Reports', 'Export for accountant', 'Settings', 'Overview'];
// A valid code from the specification, so never this run's.
const OTHER = 'abandon amount liar amount expire adjust cage coach';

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
  app = { child, exited, browser, page };
  return app;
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
  const wide = await page.evaluate(() => {
    const all = [document.documentElement, ...document.querySelectorAll('body, body *')];
    return all
      .filter((el) => {
        const { overflowX } = getComputedStyle(el);
        const scrolls = el === document.documentElement || overflowX === 'auto' || overflowX === 'scroll';
        const outside = el.getClientRects().length > 0 && el.getBoundingClientRect().right > window.innerWidth + 0.5;
        return (scrolls && el.scrollWidth > el.clientWidth) || outside;
      })
      .map((el) => `${el.tagName}.${el.getAttribute('class')}`);
  });
  assert.deepEqual(wide, [], `E4: ${screen} is too wide at 1024 by 700`);
}

function credentials() {
  const list = execFileSync('cmdkey', ['/list'], { encoding: 'utf8' });
  return [...new Set(list.match(/HARVEST\/data-key\/[0-9a-f]{32}/g) ?? [])];
}

async function firstRun() {
  const { page } = await launch();
  await heading(page, 'Print your recovery sheet');
  const command = webViewCommand();
  assert.ok(command.includes(`--user-data-dir="${join(data, 'EBWebView')}"`), 'the web view does not keep its data in the app folder');
  assert.ok(command.includes('--edge-webview-disable-crash-reporting=1'), 'the web view still sends its own crash reports');
  step('the web view uses the app folder and its crash reporting is off');

  // Loaded once more, so that every request the page makes is seen.
  const requests = [];
  page.on('request', (request) => requests.push(request.url()));
  await page.reload();
  await page.locator('.sheet .words li').first().waitFor();
  const pairs = await page.$$eval('.sheet .words li', (lines) => lines.map((line) => line.lastChild.textContent));
  const words = pairs.flatMap((pair) => pair.split(' '));
  secrets.push(...words);
  assert.equal(words.length, 8);
  const sheet = (await page.locator('.sheet-number').textContent()).replace('Sheet number ', '');
  await narrow(page, 'the words');

  await page.emulateMedia({ media: 'print' });
  const printed = await page.evaluate(() =>
    [...document.querySelectorAll('body *')]
      .filter((el) => !el.closest('.sheet') && !el.querySelector('.sheet') && el.getClientRects().length > 0 && getComputedStyle(el).visibility !== 'hidden')
      .map((el) => `${el.tagName}.${el.getAttribute('class')}`));
  assert.deepEqual(printed, [], 'E1: more than the sheet would be printed');
  assert.ok(await page.locator('.sheet').isVisible(), 'E1: the sheet would not be printed');
  await page.emulateMedia({ media: null });
  step('E1 only the sheet shows in print');

  // The real preview would wait for a person.
  await page.evaluate(() => {
    window.prints = 0;
    window.print = () => { window.prints += 1; };
  });
  await button(page, 'Print recovery sheet').click();
  assert.equal(await page.evaluate(() => window.prints), 1);
  const fonts = await page.evaluate(async () => {
    await document.fonts.ready;
    return [...document.fonts].filter((font) => font.status === 'loaded').map((font) => font.family.replaceAll('"', ''));
  });
  await button(page, 'Continue').click();
  const label = await page.locator('label[for=words]').textContent();
  const ask = ['first', 'second', 'third', 'fourth'].findIndex((n) => label.includes(`the ${n} pair`));
  assert.ok(ask >= 0, 'E1: after a print one pair is asked for');
  await narrow(page, 'the typing form');
  await refused(page, pairs[(ask + 1) % 4], 'Finish and open Overview', 'That does not match.');
  step('E1 printed, a wrong pair refused');
  await type(page, pairs[ask]);
  await button(page, 'Finish and open Overview').click();
  await heading(page, /^Overview, tax year \d{4}$/);
  step('E1 the asked pair opens Overview');

  for (const family of ['Federo', 'Inter', 'IBM Plex Mono']) assert.ok(fonts.includes(family), `E1: ${family} did not load`);
  step('E1 all three fonts loaded');
  requests.push(...(await page.evaluate(() => performance.getEntriesByType('resource').map((entry) => entry.name))));
  assert.ok(requests.length > 0, 'E1: no request was seen');
  const origins = [...new Set(requests.map((url) => new URL(url).origin))];
  assert.deepEqual(origins.filter((origin) => !OWN.includes(origin)), [], 'E1: a request left the app');
  step(`E1 ${requests.length} requests, all to ${origins.join(' and ')}`);

  for (const screen of SCREENS) {
    // The rail adds what waits for him: "Documents, 1 needs you".
    await page.getByRole('navigation').getByRole('button', { name: new RegExp(`^${screen}`) }).click();
    await heading(page, screen === 'Overview' ? /^Overview/ : screen);
    await narrow(page, screen);
  }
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
  await heading(page, /^Overview, tax year \d{4}$/);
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
  const inbox = join(powershell("[Environment]::GetFolderPath('MyDocuments')"), 'HARVEST Inbox');
  await launch();
  await heading(app.page, /^Overview, tax year \d{4}$/);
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
  await heading(page, /^Overview, tax year \d{4}$/);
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
  await heading(page, /^Overview, tax year \d{4}$/);
  assert.deepEqual(credentials(), [target], 'E3: the credential did not return');
  step('E3 the right words open Overview and the credential returns');
  await close();
}

try {
  const run = await firstRun();
  await secondStart();
  await intake();
  await lostKey(run);
} catch (error) {
  let text = String(error?.stack ?? error);
  for (const word of secrets) text = text.replace(new RegExp(word, 'gi'), '***');
  console.error(text);
  app?.child.kill();
  forgetPort();
  process.exit(1);
}
process.exit(0);
