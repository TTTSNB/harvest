// E1 to E4 of docs/specs/W1-updater.md section 13, against installed test builds. A is 0.0.1,
// B is 0.0.2, C is 0.0.3 (ends before it draws). The recovery words are never printed.
import assert from 'node:assert/strict';
import { execFileSync, spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { chromium } from 'playwright-core';
import { serve } from './serve.mjs';

const [installers, key, work] = process.argv.slice(2).map((p) => resolve(p));
// A key the test build does not carry.
const otherKey = join(work, 'other.key');
const exe = join(process.env.LOCALAPPDATA, 'HARVEST', 'harvest.exe');
const updates = join(process.env.LOCALAPPDATA, 'HARVEST Updates (test)');
const records = join(process.env.LOCALAPPDATA, 'HARVEST Records (test)');
const PORT = 9333;
const POLICY = ['HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments', '/v', 'harvest.exe'];
const signer = join(import.meta.dirname, '..', 'node_modules', '@tauri-apps', 'cli', 'tauri.js');
const root = join(work, 'server');
const releases = join(root, 'releases');

const step = (text) => console.log(`ok  ${text}`);
const installer = (version) => join(installers, `${version}.exe`);
const powershell = (command) => execFileSync('powershell.exe', ['-NoProfile', '-Command', command], { encoding: 'utf8' }).trim();
const running = (name) => powershell(`@(Get-Process -Name '${name}' -ErrorAction SilentlyContinue).Count`) !== '0';
const programs = () => readdirSync(updates).filter((name) => name.endsWith('.exe')).sort();
const state = () => JSON.parse(readFileSync(join(updates, 'internal', 'state.json'), 'utf8'));

async function until(what, check, seconds = 180) {
  const end = Date.now() + seconds * 1000;
  for (;;) {
    const got = await check();
    if (got) return got;
    if (Date.now() > end) throw new Error(`waited ${seconds} s for ${what}`);
    await sleep(250);
  }
}

// The signed list of `version` over `program`, and the installer as the server gives it.
function publish(version, program = readFileSync(installer(version)), served = program, signedWith = key) {
  const folder = join(releases, 'download', `v${version}`);
  mkdirSync(folder, { recursive: true });
  const release = join(folder, 'release.json');
  writeFileSync(release, JSON.stringify({
    format: 1, app: 'io.github.tttsnb.harvest', version, from: '0.0.0', made: '2031-03-09', commit: '0'.repeat(40),
    size: program.length, sha256: createHash('sha256').update(program).digest('hex'), notes: ['An invented change.'],
  }));
  rmSync(`${release}.sig`, { force: true });
  execFileSync(process.execPath, [signer, 'signer', 'sign', '-f', signedWith, '--app-version', version, '--password', '', release], { stdio: 'ignore' });
  const list = JSON.stringify({ release: readFileSync(release).toString('base64'), signature: readFileSync(`${release}.sig`, 'utf8').trim() });
  writeFileSync(join(folder, 'update.json'), list);
  writeFileSync(join(folder, 'HARVEST-setup.exe'), served);
  mkdirSync(join(releases, 'latest', 'download'), { recursive: true });
  writeFileSync(join(releases, 'latest', 'download', 'update.json'), list);
}

// The window of a harvest.exe already running (the installer starts it), or of one started here.
async function attach() {
  const browser = await until('the debugging port', () => chromium.connectOverCDP(`http://127.0.0.1:${PORT}`).catch(() => null));
  const page = await until('the page', () => browser.contexts()[0].pages().find((p) => p.url().startsWith('http://tauri.localhost')));
  page.setDefaultTimeout(90_000);
  return { browser, page };
}
let env;
async function launch() {
  spawn(exe, [], { env, stdio: 'ignore', detached: true }).unref();
  return attach();
}
async function close({ browser }) {
  await browser.close().catch(() => {});
  spawn('taskkill', ['/IM', 'harvest.exe'], { stdio: 'ignore' });
  await until('the app to close', () => !running('harvest'));
  await until('the web view to end', () => powershell("@(Get-CimInstance Win32_Process -Filter \"Name='msedgewebview2.exe'\" | Where-Object CommandLine -like '*io.github.tttsnb.harvest*').Count") === '0');
}

const button = (page, name) => page.getByRole('button', { name, exact: true });
const overview = (page) => page.getByRole('heading', { level: 1, name: /^Overview/ }).waitFor();
const block = (page) => page.getByRole('region', { name: 'Updates' });
const settings = (page) => page.getByRole('navigation').getByRole('button', { name: 'Settings' }).click();

async function setUp(page) {
  await page.locator('.sheet .words li').first().waitFor();
  const words = await page.$$eval('.sheet .words li', (lines) => lines.map((line) => line.lastChild.textContent));
  await button(page, 'Continue').click();
  try {
    await page.locator('#words').fill(words.join(' '));
  } catch {
    throw new Error('could not type into the field');
  }
  await button(page, 'Finish and open Overview').click();
  await overview(page);
}

// "Check now", and the answer of that very check: the time of the last good one has moved.
async function checked(page) {
  await settings(page);
  const [before, failed] = [state().checked ?? 0, state().check_failed ?? 0];
  // The time is kept in whole seconds.
  await sleep(1100);
  await button(block(page), 'Check now').click();
  await until('the check to have answered', () => {
    if ((state().check_failed ?? 0) > failed) throw new Error('the check found no list it could use');
    return (state().checked ?? 0) > before;
  });
  await until('the page to say so', () => button(block(page), 'Check now').isEnabled());
}
async function check(page) {
  await checked(page);
  await button(block(page), 'Update now').waitFor();
}

// No backup place can be chosen without the system's window, so the copy on this PC is used.
async function update(page) {
  await button(block(page), 'Update now').click();
  await button(block(page), 'Use a copy on this PC instead').click();
}

const refused = (page, text) => block(page).getByRole('alert').filter({ hasText: text }).waitFor();

async function negative() {
  const app = await launch();
  await setUp(app.page);
  publish('0.0.1');
  const b = readFileSync(installer('0.0.2'));
  const unchanged = async (what) => {
    assert.ok(running('harvest'), `E2: the app has gone after ${what}`);
    await block(app.page).getByText('You have HARVEST 0.0.1.').waitFor();
  };

  execFileSync(process.execPath, [signer, 'signer', 'generate', '--ci', '-w', otherKey], { stdio: 'ignore' });
  publish('0.0.2', b, b, otherKey);
  await settings(app.page);
  await button(block(app.page), 'Check now').click();
  await refused(app.page, 'does not carry the right signature');
  assert.equal(await button(block(app.page), 'Update now').count(), 0, 'E2: a list signed with another key is offered');
  await unchanged('a list signed with another key');
  step('E2 a list signed with another key is refused and nothing is offered');

  const tampered = Buffer.from(b);
  tampered[tampered.length >> 1] ^= 1;
  for (const [what, served] of [['tampered', tampered], ['cut', b.subarray(0, b.length - 1000)], ['older', readFileSync(installer('0.0.1'))]]) {
    publish('0.0.2', b, served);
    await check(app.page);
    await button(block(app.page), 'Update now').click();
    await refused(app.page, 'does not carry the right signature');
    await unchanged(`a ${what} file`);
    step(`E2 a ${what} file is refused and 0.0.1 stays`);
  }
  await close(app);
}

async function stopped() {
  publish('0.0.2');
  for (const time of [1, 2]) {
    let app = await launch();
    await overview(app.page);
    await check(app.page);
    const watcher = spawn('powershell.exe', ['-NoProfile', '-Command',
      "while ($true) { $p = Get-Process -Name 'HARVEST 0.0.2' -ErrorAction SilentlyContinue; if ($p) { $p | Stop-Process -Force; break }; Start-Sleep -Milliseconds 10 }"], { stdio: 'ignore' });
    const done = new Promise((r) => watcher.once('exit', r));
    await update(app.page);
    await done;
    const from = Date.now();
    try { await until('the app to have ended', () => !running('harvest'), 60); console.log(`ended after ${Date.now() - from} ms`); }
    catch (e) {
      console.log('DIAG still running', (Date.now() - from), 'ms');
      try { console.log('DIAG state', JSON.stringify(state())); } catch (x) { console.log('DIAG no state', String(x)); }
      try { console.log('DIAG page', (await Promise.race([app.page.locator('body').innerText(), sleep(8000).then(() => 'no answer in 8 s')])).slice(0, 1500)); } catch (x) { console.log('DIAG page gone', String(x).slice(0, 300)); }
      try { console.log('DIAG processes', powershell("Get-CimInstance Win32_Process | Where-Object { $_.Name -like '*harvest*' -or $_.CommandLine -like '*tttsnb.harvest*' } | ForEach-Object { \"$($_.ProcessId) $($_.ParentProcessId) $($_.Name) $($_.CreationDate)\" }")); } catch (x) { console.log(String(x)); }
      try { console.log('DIAG threads', powershell("(Get-Process harvest).Threads | ForEach-Object { \"$($_.Id) $($_.ThreadState) $($_.WaitReason) $($_.TotalProcessorTime.TotalMilliseconds)\" }")); } catch (x) { console.log(String(x)); }
      try { console.log('DIAG windows', powershell("Get-Process harvest | ForEach-Object { \"$($_.MainWindowTitle) responding=$($_.Responding)\" }")); } catch (x) { console.log(String(x)); }
      throw e;
    }
    await app.browser.close().catch(() => {});
    app = await launch();
    await overview(app.page);
    await app.page.getByText('The update was not installed. You still have HARVEST 0.0.1').waitFor();
    if (time === 2) {
      await settings(app.page);
      await button(block(app.page), 'Check now').click();
      await refused(app.page, 'could not be installed, twice');
    }
    await close(app);
  }
  step('E4 an installer stopped at once leaves 0.0.1, and after the second time it is given up');
  rmSync(updates, { recursive: true, force: true });
}

const inbox = () => join(powershell("[Environment]::GetFolderPath('MyDocuments')"), 'HARVEST Inbox');
function drop(name) {
  mkdirSync(inbox(), { recursive: true });
  writeFileSync(join(inbox(), name), `an invented note: ${name}`);
}
// The version that runs has taken the file in: it is a row of Documents.
async function read(page, name) {
  await page.getByRole('navigation').getByRole('button', { name: /^Documents/ }).click();
  await until(`${name} to be taken in`, async () => (await page.getByRole('table', { name: 'Your documents' }).getByText(name).count()) > 0);
  await page.getByRole('navigation').getByRole('button', { name: /^Overview/ }).click();
}

async function updated() {
  let app = await launch();
  await overview(app.page);
  publish('0.0.1');
  publish('0.0.2');
  await check(app.page);
  await block(app.page).getByText('An invented change.').waitFor();
  await update(app.page);
  await until('0.0.1 to have gone', () => !app.browser.isConnected());
  // 0.0.1 has ended: only 0.0.2 can take this in.
  drop('invented after update.txt');
  await until('the installer to end', () => !running('HARVEST 0.0.2'));
  app = await attach();
  await overview(app.page);
  await app.page.getByText('HARVEST was updated to 0.0.2.').waitFor();
  await until('the update to be proved', () => state().proved === '0.0.2');
  assert.deepEqual(programs(), ['HARVEST 0.0.2.exe'], 'E1: one program is left');
  assert.ok(existsSync(join(updates, 'internal', 'before 0.0.1', 'records.harvest')), 'E1: the copy is not there');
  await button(app.page, 'OK').click();
  await read(app.page, 'invented after update.txt');
  step('E1 0.0.2 runs, shows its note, opens the same records without a question, reads the inbox, and the copy is there');
  await close(app);
}

// The message box of the start check: "Yes" is pressed once its words are on the screen.
const pressYes = () => powershell(`
Add-Type -Namespace W -Name U -MemberDefinition @'
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern System.IntPtr FindWindow(string c, string t);
[DllImport("user32.dll")] public static extern bool PostMessage(System.IntPtr w, uint m, System.IntPtr wp, System.IntPtr lp);
'@
$end = (Get-Date).AddSeconds(60)
do { $box = [W.U]::FindWindow('#32770', 'HARVEST'); Start-Sleep -Milliseconds 200 } while ($box -eq [System.IntPtr]::Zero -and (Get-Date) -lt $end)
if ($box -eq [System.IntPtr]::Zero) { throw 'no message box' }
[void][W.U]::PostMessage($box, 0x111, [System.IntPtr]6, [System.IntPtr]::Zero)`);

async function broken() {
  let app = await launch();
  await overview(app.page);
  publish('0.0.3');
  await check(app.page);
  await update(app.page);
  await app.browser.close().catch(() => {});
  await until('0.0.3 to have started once', () => !running('harvest') && !running('HARVEST 0.0.3') && state().pending?.starts === 1);
  drop('invented waiting.txt');
  spawn(exe, [], { env, stdio: 'ignore', detached: true }).unref();
  pressYes();
  app = await attach();
  await overview(app.page);
  await app.page.getByText('You are back on HARVEST 0.0.2').waitFor();
  assert.equal(state().taken_back, '0.0.3');
  await read(app.page, 'invented waiting.txt');
  // The installer opened this one through Windows, without the address of the test server.
  await close(app);
  app = await launch();
  await overview(app.page);
  // 0.0.3 is still the newest on the server: a check that has answered must not offer it.
  await checked(app.page);
  assert.equal(await button(block(app.page), 'Update now').count(), 0, 'E3: 0.0.3 is offered again');
  step('E3 the second start of 0.0.3 offers the way back, 0.0.2 opens the records and reads the inbox, and 0.0.3 is not offered again');
  await close(app);
}

const server = await serve(root);
env = { ...process.env, HARVEST_TEST_UPDATES: String(server.port) };
try {
  mkdirSync(releases, { recursive: true });
  // A fixed port, so that the program the installer starts can be reached too.
  execFileSync('reg', ['add', ...POLICY, '/d', `--remote-debugging-port=${PORT}`, '/f']);
  await negative();
  for (let n = 1; n <= 10; n += 1) { console.log('ROUND', n); await stopped(); }
  assert.ok(existsSync(join(records, 'records.harvest')));
} catch (error) {
  console.error(String(error?.stack ?? error).replace(/fill\(.*\)/g, 'fill(***)'));
  process.exitCode = 1;
} finally {
  execFileSync('reg', ['delete', ...POLICY, '/f']);
  server.close();
  spawn('taskkill', ['/F', '/IM', 'harvest.exe'], { stdio: 'ignore' });
}
