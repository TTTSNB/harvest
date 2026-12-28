// B0 to B9 (docs/specs/W4-release.md, T4): backup, Recycle Bin and restore in the installed app. The page's
// part (Settings: the place, "Back up now", "Check backup", the tick, the certainty) is shared with
// `standin.mjs`, which tries it on a Mac with a stand-in for the commands; the folder window, the files, the
// Recycle Bin and the restore as on a new PC are the installed app's, driven by `walk.mjs` through `env`.
// The eight words are never printed: they are typed by `env.type`, and a picture of a failed step is
// taken only after the field is emptied. All data is invented.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, renameSync, rmSync, statSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { win32 } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { until } from './export.mjs';

// The paths are Windows paths whichever system reads this file (the stand-in runs on a Mac).
const { basename, join } = win32;
const squeeze = (text) => text.replace(/\s+/g, ' ').trim();
const sha = (file) => createHash('sha256').update(readFileSync(file)).digest('hex');
/** What the backup line says when something is wrong (`messages.ts`: backup_late to backup_failed, documents_missing, records_fault). */
const TROUBLE = /did not work|is full|not connected|No backup can be made|check of the backup found|stored documents are missing|No backup for \d+ days/;
/** The certainty the test sets and looks for again: not the one HARVEST starts with (90). */
export const CERTAIN = 99;

const rail = (page, name) => page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: new RegExp(`^${name}`) });
const panel = (page) => page.getByRole('region', { name: 'Backup', exact: true });
const invoke = (page, command, args = {}) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [command, args]);

export async function openSettings(page) {
  await rail(page, 'Settings').click();
  await page.getByRole('heading', { level: 1, name: 'Settings' }).waitFor();
  await panel(page).locator('p.state:not(.check-line)').waitFor();
}

export const backupLine = async (page) => squeeze(await panel(page).locator('p.state:not(.check-line)').innerText());
export const placeText = async (page) => squeeze(await panel(page).locator('dl dd').first().innerText());

/** Clicks "Choose a place" (or "Change"); `window` then drives the system's own window. Waits for the page to name the folder. */
export async function choosePlace(page, folder, window) {
  await panel(page).getByRole('button', { name: /^(Choose a place|Change)$/ }).click();
  await window();
  await until(`the page to name ${basename(folder)} as the place`, async () => (await placeText(page)).toLowerCase().includes(basename(folder).toLowerCase()), 30)
    .catch(async (error) => { throw new Error(`${error.message}; the page names "${await placeText(page)}"`); });
}

/** The line that says what the last check found, once it says `text`. */
const checkLine = async (page, text) => {
  const line = panel(page).locator('p.check-line').filter({ hasText: text });
  await line.waitFor();
  return squeeze(await line.innerText());
};

/**
 * "Back up now" or "Check backup", and the wait until the line says "Last backup" again. The line is read
 * once a second by the page, so a run too short to be seen counts as ended after `grace` ms.
 */
export async function press(page, name, seconds = 180, grace = 6000) {
  const began = Date.now();
  let ran = false;
  await panel(page).getByRole('button', { name, exact: true }).click();
  for (;;) {
    const line = await backupLine(page);
    const said = (await panel(page).getByRole('alert').allInnerTexts()).map(squeeze).filter(Boolean);
    if (said.length) throw new Error(`${name}: the page says "${said.join(' | ')}"`);
    const seen = Date.now() - began > grace;
    if (line === 'Making a backup.') ran = true;
    else if (TROUBLE.test(line) && (ran || seen)) throw new Error(`${name}: the page says "${line}"`);
    else if (/^Last backup/.test(line) && (ran || seen)) return { line, ran, took: Date.now() - began };
    if (Date.now() - began > seconds * 1000) throw new Error(`waited ${seconds} s for "${name}" to end; the page says "${line}"`);
    await sleep(100);
  }
}

/** The tick for the Recycle Bin. A click, then the page's answer: the box follows the saved setting. */
export async function tickBin(page) {
  const box = page.getByRole('checkbox', { name: /Move the inbox copy to the Recycle Bin/ });
  if (!(await box.isChecked())) await box.click();
  await until('the tick to hold', () => box.isChecked(), 15);
}

/** "Filing by itself" set to `at` percent and saved; what the app then says it is. */
export async function setCertainty(page, at) {
  const block = page.getByRole('region', { name: 'Filing by itself', exact: true });
  await block.getByRole('radio', { name: `${at}%`, exact: true }).check();
  // The button takes no click for a moment after what it stores has changed (`StoreWait`, 600 ms).
  await sleep(900);
  await block.getByRole('button', { name: 'Save', exact: true }).click();
  // "Saved" is said in the note of the page, the block says what is saved now.
  await block.getByText('This is what is saved now.', { exact: true }).waitFor();
  return (await invoke(page, 'certainty')).at_least;
}
export const certaintyNow = async (page) => (await invoke(page, 'certainty')).at_least;

/** What must be the same after a restore, read through the page's own commands. Never a name or an amount in what it returns for printing. */
export async function snapshot(page, figures) {
  const years = await invoke(page, 'years');
  const payments = [];
  for (const year of years) {
    const rows = await invoke(page, 'transactions', { year });
    assert.ok(Array.isArray(rows), `the payments of ${year} could not be read: ${JSON.stringify(rows)}`);
    for (const { id, date, amount, account, text, pieces, notes } of rows) payments.push({ id, date, amount, account, text, pieces, notes });
  }
  const files = (await invoke(page, 'documents')).map(({ name, kind, code, lines }) => `${name}|${kind}|${code}|${lines}`).sort();
  return {
    payments: payments.length,
    filing: createHash('sha256').update(JSON.stringify(payments)).digest('hex'),
    files,
    figures: await figures(page),
    certainty: await certaintyNow(page),
  };
}

/** The first thing that differs, said without any content. */
export function difference(a, b) {
  for (const key of ['payments', 'filing', 'certainty', 'figures']) {
    if (JSON.stringify(a[key]) !== JSON.stringify(b[key])) return `${key} differ (${key === 'filing' || key === 'figures' ? 'not the same' : `${a[key]} before, ${b[key]} after`})`;
  }
  const [before, after] = [new Set(a.files), new Set(b.files)];
  const lost = [...before].filter((f) => !after.has(f)).length;
  const added = [...after].filter((f) => !before.has(f)).length;
  return lost || added ? `the documents differ: ${lost} are gone, ${added} are new (${a.files.length} before, ${b.files.length} after)` : null;
}

// ---- the folders, as the installed app writes them ----

const sealedIn = (folder) => (existsSync(folder) ? readdirSync(folder, { recursive: true, withFileTypes: true }).filter((f) => f.isFile() && f.name.endsWith('.sealed')).map((f) => join(f.parentPath, f.name)) : []);
const backupFolder = (place) => join(place, readdirSync(place).find((name) => name.startsWith('HARVEST backup')) ?? '(no folder "HARVEST backup" here)');
const recordsIn = (folder) => readdirSync(folder).filter((name) => /^records .*\.harvest$/.test(name));
const smallest = (files) => files.map((file) => [file, statSync(file).size]).filter(([, size]) => size > 16).sort((a, b) => a[1] - b[1])[0]?.[0];

/**
 * The steps, on the installed app. `env` is what `walk.mjs` has: launch, close, soft, the helpers of its
 * pages, `words` and `target` of the first run. Every step stands on its own: one that fails is told as a
 * FAULT and the next goes on, each beginning by putting right what it needs (the place, a backup that is current).
 */
export async function backupSteps(env) {
  const { launch, close, killApp, soft, powershell, script, credentials, words, target, type, figures, startSorting, seconds } = env;
  const began = Date.now();
  const local = process.env.LOCALAPPDATA;
  const records = join(local, 'HARVEST Records');
  const store = join(records, 'documents');
  const away = join(local, 'harvest-smoke-records-away');
  const documents = powershell("[Environment]::GetFolderPath('MyDocuments')");
  const inbox = join(documents, 'HARVEST Inbox');
  const place = join(tmpdir(), 'harvest-smoke-backup');
  const copyPlace = join(tmpdir(), 'harvest-smoke-spare');
  for (const folder of [away, place, copyPlace]) rmSync(folder, { recursive: true, force: true });
  mkdirSync(place, { recursive: true });
  mkdirSync(copyPlace, { recursive: true });
  // For windows.ps1: the backup must outlive an uninstall.
  writeFileSync(join(tmpdir(), 'harvest-smoke-backup.txt'), place);

  const { page } = await launch();
  await startSorting(page);
  const here = () => env.app().page;
  const window = (folder) => async () => { console.log(script('choose.ps1', folder).trim()); };
  const use = async (folder) => {
    await openSettings(here());
    if (!(await placeText(here())).toLowerCase().includes(basename(folder).toLowerCase())) await choosePlace(here(), folder, window(folder));
  };
  const current = async () => {
    await use(place);
    return press(here(), 'Back up now');
  };
  const binNames = () => script('bin.ps1').split('\n').map((line) => line.trim()).filter(Boolean);
  const inBin = (bin, name) => bin.some((b) => b === name || b === name.replace(/\.[^.]*$/, ''));
  const storedCount = () => sealedIn(store).length;

  await soft('B0', 'the certainty of Filing by itself set to 99% and saved (a value HARVEST does not start with)', async () => {
    await openSettings(here());
    const now = await setCertainty(here(), CERTAIN);
    assert.equal(now, CERTAIN, `the app says ${now}`);
    return `saved, and the app says ${now}`;
  });

  await soft('B1', 'the backup folder chosen in Windows\' own window, and Settings names it', async () => {
    await openSettings(here());
    await choosePlace(here(), place, window(place));
    return `Settings names "${await placeText(here())}"`;
  });

  await soft('B2', '"Back up now": the line says Last backup, every stored paper is in the folder, one of them byte for byte', async () => {
    const done = await current();
    const backup = backupFolder(place);
    const [mine, theirs] = [sealedIn(store), sealedIn(backup)];
    assert.ok(mine.length > 20, `${mine.length} papers are stored`);
    const names = (files) => files.map((f) => basename(f)).sort();
    assert.deepEqual(names(theirs), names(mine), `the backup holds ${theirs.length} papers, the store ${mine.length}`);
    const records = readdirSync(backup).filter((name) => /^records .*\.harvest$/.test(name));
    assert.ok(records.length >= 1, 'the backup folder holds no records file');
    const one = smallest(mine);
    assert.equal(sha(theirs.find((f) => basename(f) === basename(one))), sha(one), 'a paper of the backup is not the stored one');
    return `"${done.line}" after ${Math.round(done.took / 1000)} s; ${theirs.length} papers and ${records.length} records file(s); one paper is the same bytes`;
  });

  await soft('B3', '"Check backup" says all is there', async () => {
    await use(place);
    const before = sealedIn(backupFolder(place)).length;
    const done = await press(here(), 'Check backup');
    assert.equal(sealedIn(backupFolder(place)).length, before, 'the check changed the number of papers in the backup');
    const found = await checkLine(here(), 'No fault found.');
    return `"${found}", "${done.line}" after ${Math.round(done.took / 1000)} s, ${done.ran ? 'the page showed it running' : 'a run too short to be seen'}`;
  });

  await soft('B4', 'one damaged file in a copy of the backup folder is found by "Check backup"', async () => {
    const copy = join(copyPlace, basename(backupFolder(place)));
    cpSync(backupFolder(place), copy, { recursive: true });
    try {
      await use(copyPlace);
      // The copy is current before it is damaged, so that only the check can be what finds it.
      await press(here(), 'Back up now');
      const victim = smallest(sealedIn(copy));
      assert.ok(victim, 'the copy holds no paper to damage');
      const good = readFileSync(victim);
      const changed = Buffer.from(good);
      changed[changed.length >> 1] ^= 0xff;
      const was = statSync(victim);
      writeFileSync(victim, changed);
      utimesSync(victim, was.atime, was.mtime);
      assert.notEqual(sha(victim), createHash('sha256').update(good).digest('hex'), 'the file was not damaged');
      await press(here(), 'Check backup');
      await until('the damaged paper to be mended by the check', () => readFileSync(victim).equals(good), 120);
      await checkLine(here(), '1 document was missing or damaged and was copied again. The backup is whole.');
      return `one byte of a paper of ${sealedIn(copy).length} was changed (size and time kept); after "Check backup" it is the good paper again`;
    } finally {
      await use(place).catch(() => {});
    }
  });

  let bin = [];
  let left = [];
  await soft('B5', 'with the tick, the files that count leave the inbox and are in the Recycle Bin; the others stay', async () => {
    await current();
    const rows = await invoke(here(), 'documents');
    const names = readdirSync(inbox, { withFileTypes: true }).filter((f) => f.isFile() && !f.name.startsWith('.')).map((f) => f.name);
    const counted = names.filter((name) => rows.some((row) => row.name === name && row.code === 'filed'));
    const kept = names.filter((name) => !counted.includes(name));
    assert.ok(counted.length > 0, 'no file of the inbox is a statement that counts, so nothing can be tried');
    assert.ok(kept.length > 0, 'no file of the inbox is one that does not count');
    await tickBin(here());
    await until(`${counted.length} files to leave the inbox`, () => counted.every((name) => !existsSync(join(inbox, name))), 120)
      .catch((error) => { throw new Error(`${error.message}; still in the inbox: ${counted.filter((name) => existsSync(join(inbox, name))).length} of ${counted.length}`); });
    bin = binNames();
    const missing = counted.filter((name) => !inBin(bin, name));
    assert.deepEqual(missing, [], `${missing.length} of ${counted.length} files left the inbox and are not in the Recycle Bin`);
    const gone = kept.filter((name) => !existsSync(join(inbox, name)));
    assert.deepEqual(gone, [], `${gone.length} files that do not count left the inbox`);
    const wrong = kept.filter((name) => inBin(bin, name));
    assert.deepEqual(wrong, [], `${wrong.length} files that do not count are in the Recycle Bin`);
    left = counted;
    return `${counted.length} files that count left the inbox and are in the Recycle Bin; ${kept.length} that do not count are still in the inbox`;
  });

  await soft('B6', 'one file comes back from the Recycle Bin, under its name', async () => {
    assert.ok(left.length > 0, 'no file was moved to the Recycle Bin');
    const name = left[0];
    script('bin.ps1', '-Restore', bin.find((b) => b === name || b === name.replace(/\.[^.]*$/, '')) ?? name);
    await until('the file to be in the inbox again', () => existsSync(join(inbox, name)), 60);
    return 'Restore in the Recycle Bin brought one file back to the inbox';
  });

  // B7 and B8: the PC is lost. A backup that is current is made, what the app shows is noted, the records
  // folder is moved away and the key is deleted, and HARVEST is started as on a new PC.
  const outcome = { before: null, restored: false, paper: null, stored: 0, older: new Map() };
  await soft('B7', 'records moved away and the key deleted, "I have a backup", the eight words: HARVEST opens', async () => {
    try {
      await current();
      outcome.before = await snapshot(here(), figures);
      outcome.stored = storedCount();
      // The records files the restore is made from, with their bytes: none of them may change or go.
      for (const name of recordsIn(backupFolder(place))) outcome.older.set(name, sha(join(backupFolder(place), name)));
      assert.ok(outcome.older.size >= 1, 'the backup folder holds no records file');
      outcome.paper = smallest(sealedIn(store));
      assert.ok(outcome.paper, 'no stored paper to compare');
      await close();
      for (let i = 0; ; i += 1) {
        try { renameSync(records, away); break; } catch (error) { if (i >= 20) throw new Error(`the records folder could not be moved away: ${error.code}`); await sleep(500); }
      }
      env.deleteKey(target);
      assert.deepEqual(credentials(), [], 'the key is still in Windows');
      const { page: fresh } = await launch();
      await fresh.getByRole('heading', { level: 1, name: 'Welcome to HARVEST' }).waitFor();
      await fresh.getByRole('button', { name: 'I have a backup', exact: true }).click();
      await fresh.getByRole('heading', { level: 1, name: 'Restore from a backup' }).waitFor();
      await fresh.getByRole('button', { name: 'Choose the backup folder', exact: true }).click();
      console.log(script('choose.ps1', place).trim());
      await fresh.getByText(/^Look for sheet number /).waitFor();
      // Several backups are a list with the latest chosen, one alone is a sentence.
      const several = fresh.getByLabel('Which backup', { exact: true });
      await several.or(fresh.getByText(/^Latest backup: /)).waitFor();
      if (await several.count()) assert.match(await several.locator('option:checked').innerText(), / \(latest\)$/, 'the latest backup is not the one chosen');
      await type(fresh, words.join(' '));
      await fresh.getByRole('button', { name: 'Restore', exact: true }).click();
      await fresh.getByRole('heading', { level: 1, name: /^Overview, tax year \d{4}$/ }).waitFor({ timeout: 300_000 });
      outcome.restored = true;
      return `the records came back from the backup; the page opened on Overview after ${Math.round((Date.now() - began) / 1000)} s of the backup steps`;
    } catch (error) {
      // A picture of this page must not show the words.
      await env.app()?.page.locator('#words').fill('').catch(() => {});
      throw error;
    } finally {
      if (!outcome.restored) await putBack(env, { records, away, words, target });
    }
  });

  // W5-first-start 10 A: the place of the backup comes back with a restore only when it lies in Google's My Drive. The runner has
  // none, so here the page says to choose a place and none is set; he sets it by hand, and the backup that follows lies in the same
  // folder beside the older files. The real Drive case is tried by hand on a PC with Google's app.
  await soft('B7b', 'after the restore on a PC without Google Drive no place is set and the page says so; set by hand, a backup is made in the same folder and the older files are still there', async () => {
    assert.ok(outcome.restored && outcome.older.size > 0, 'the restore did not happen');
    const page = env.app().page;
    await startSorting(page);
    await page.getByText('Choose a place for the backup in Settings.', { exact: false }).first().waitFor({ timeout: 10_000 });
    await openSettings(page);
    assert.match(await placeText(page), /Not chosen/, `Settings names "${await placeText(page)}": a place was set though no Google Drive is here`);
    await choosePlace(page, place, window(place));
    const folder = backupFolder(place);
    await press(page, 'Back up now');
    const now = recordsIn(folder);
    const gone = [...outcome.older.keys()].filter((name) => !now.includes(name));
    assert.deepEqual(gone, [], `${gone.length} records files of the backup are gone`);
    const changed = [...outcome.older].filter(([name, hash]) => sha(join(folder, name)) !== hash);
    assert.equal(changed.length, 0, `${changed.length} records files of the backup changed`);
    assert.ok(now.length > outcome.older.size, `${now.length} records files, ${outcome.older.size} before: no later backup was made in the same folder`);
    assert.equal(backupFolder(place), folder, 'a second folder was made');
    return `no place was set, the page said so; set by hand, ${outcome.older.size} older records files are the same bytes and ${now.length - outcome.older.size} newer lie in the same folder`;
  });

  await soft('B8', 'what came back is the same: totals, every payment\'s filing, the files, one paper byte for byte, the certainty, the key', async () => {
    assert.ok(outcome.restored && outcome.before, 'the restore did not happen');
    const page = env.app().page;
    // B7b ends in Settings, whatever came of it; `startSorting` begins on Overview.
    await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: /^Overview/ }).click();
    await startSorting(page);
    const after = await snapshot(page, figures);
    const differs = difference(outcome.before, after);
    assert.equal(differs, null, differs ?? '');
    assert.equal(storedCount(), outcome.stored, `${storedCount()} papers are stored, ${outcome.stored} were`);
    const twin = join(away, 'documents', basename(outcome.paper));
    assert.equal(sha(join(store, basename(outcome.paper))), sha(twin), 'a stored paper is not the one that was');
    assert.deepEqual(credentials(), [target], 'the key in Windows is not the one of the sheet');
    return `${after.payments} payments with the same filing, ${after.files.length} files, ${outcome.stored} stored papers, one paper the same bytes, the certainty is ${after.certainty}, the same totals`;
  });
  if (outcome.restored) rmSync(away, { recursive: true, force: true });
  if (env.app()) await close();
  rmSync(copyPlace, { recursive: true, force: true });

  await soft('B9', `the backup steps took no more than ${seconds} s`, async () => {
    const took = Math.round((Date.now() - began) / 1000);
    assert.ok(took <= seconds, `they took ${took} s, over the ${seconds} s that the plan allows the job to grow by`);
    return `${took} s from the start of the app to its end`;
  });
}

/**
 * After a restore that did not end: the records of the first run back where they were, and the key back
 * by the words, so that the steps after this one (E3, E5) find what they expect.
 */
async function putBack(env, { records, away, words, target }) {
  try {
    if (env.app()) await env.killApp();
    if (existsSync(away)) {
      rmSync(records, { recursive: true, force: true });
      renameSync(away, records);
    }
    if (!env.credentials().includes(target)) {
      const { page } = await env.launch();
      await page.getByRole('heading', { level: 1, name: 'Open your records' }).waitFor();
      await env.type(page, words.join(' '));
      await page.getByRole('button', { name: 'Open my records', exact: true }).click();
      // With no backup place set, step 3.1 opens before Overview (docs/specs/W5-first-start.md 5.2).
      const first = page.getByRole('heading', { level: 1, name: /^(Overview, tax year \d{4}|Use your Google Drive)$/ });
      await first.waitFor();
      if ((await first.textContent()) === 'Use your Google Drive') await page.getByRole('button', { name: 'Not now', exact: true }).click();
      await page.getByRole('heading', { level: 1, name: /^Overview, tax year \d{4}$/ }).waitFor();
    }
    if (env.app()) await env.close();
    console.error('B7: the records and the key of the first run were put back');
  } catch (error) {
    console.error(`B7: the records and the key could not be put back (${String(error.message).split('\n')[0]}); E3 and E5 will say so`);
  }
}

// ---- the stand-in for the page's part, on a Mac (`standin.mjs`) ----

/** The commands of Settings, answered as the app does, so that B0 to B3 and B5 can be tried on the page alone. */
export const backupStandIn = (base) => `(() => {
  const state = { place: null, backup: null, running: 0, at: null, bin: false, certainty: 90, ticks: 0 };
  const now = () => Math.floor(Date.now() / 1000);
  const label = (path) => path.split(/[\\\\/]/).filter(Boolean).slice(-2).join(' \\u203a ');
  const settings = () => ({ inbox: 'Documents \\u203a HARVEST Inbox', watched: null, paused: false, backup: state.place, empty_inbox: state.bin, code: null });
  const code = () => (Date.now() < state.running ? 'backup_running' : !state.place ? 'backup_none' : state.at ? 'backup_good' : 'backup_none');
  const run = () => { state.running = Date.now() + 1500; setTimeout(() => { state.at = now(); }, 1500); };
  window.__backup = (command, args) => {
    switch (command) {
      case 'settings': return settings();
      case 'intake_status': return { ...${JSON.stringify(base)}, backup: { label: state.place && label(state.place), code: code(), at: state.at, late: false, missing: 0 } };
      case 'choose_place': state.place = state.next ?? 'C:\\\\Smoke\\\\Stick'; state.at = null; return settings();
      case 'backup_now': run(); return window.__backup('intake_status');
      case 'check_backup': state.running = Date.now() + 1500; return window.__backup('intake_status');
      case 'set_empty_inbox': state.bin = args.on; return settings();
      case 'certainty': return { at_least: state.certainty, may_start: false };
      case 'set_certainty': state.certainty = args.at_least; return { click: 'invented', changed: [] };
      default: throw new Error('no stand-in for ' + command);
    }
  };
  window.__backupState = state;
})()`;

/** The page's part of B0 to B3 and B5 against the stand-in. */
export async function standInSteps(page, say) {
  await openSettings(page);
  const certain = await setCertainty(page, CERTAIN);
  assert.equal(certain, CERTAIN);
  say(`B0 the certainty is saved as ${certain}`);
  assert.match(await placeText(page), /Not chosen/);
  await page.evaluate(() => { window.__backupState.next = 'C:\\Smoke\\Stick'; });
  await choosePlace(page, 'C:\\Smoke\\Stick', async () => {});
  say(`B1 Settings names "${await placeText(page)}"`);
  const made = await press(page, 'Back up now');
  say(`B2 "${made.line}", ran ${made.ran}`);
  const checked = await press(page, 'Check backup');
  say(`B3 "${checked.line}", ran ${checked.ran}`);
  await tickBin(page);
  assert.ok(await page.evaluate(() => window.__backupState.bin), 'the tick did not reach the app');
  say('B5 the tick holds and the app has it');
}
