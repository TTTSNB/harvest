// E17 (docs/specs/W3-help.md sections 4 and 10, task H6): "Start over" and "Go back" in the installed app, with the
// invented family the earlier steps filed. Four rounds, each by the app's own buttons:
//   a. start over: the dialog's numbers are looked at against what was noted; CLEAR; the app closes and comes back BY
//      ITSELF, one process; his answers are gone; the files, the folders, the certainty and the key stay; what was
//      counted by reading is read again.
//   b. "Go back to these": by itself again, and what is noted equals the first note.
//   c. start over, killed in step 2 (the other set is being built); the next start, opened by hand, says which records it has.
//   d. "Go back", killed between steps 3 and 4 (the old records set aside, the other set not yet named); the same.
// The kills do not change the released program: `catch.ps1` watches the NAMES of the files of the records folder, and
// for "between" holds the other set open so that its renaming waits. If a moment is missed the round says MISSED and
// is tried again (three times at most); the run does not pretend it was proved.
// Every step stands on its own: one that fails says FAULT with what it saw and a picture (`walk.mjs` `soft`), and the next
// goes on, each beginning by what it needs. The records come out as they went in, for E3 and E5.
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readdirSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { win32 } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { CERTAIN, choosePlace, difference, openSettings, placeText, snapshot } from './backup.mjs';
import { until } from './export.mjs';

const { basename, join } = win32;
const invoke = (page, command, args = {}) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [command, args]);
const region = (page) => page.getByRole('region', { name: 'Start over', exact: true });
const dialogOf = (page) => page.getByRole('dialog');
const START = 'Make a backup and start over';
const BACK = 'Make a backup and go back';
const TRIES = 3;

/** The names in the records folder that tell of an exchange. Names only. */
const traces = (folder) => {
  const names = existsSync(folder) ? readdirSync(folder) : [];
  return {
    note: names.includes('start-over.txt'),
    next: names.includes('records.harvest.next'),
    records: names.includes('records.harvest'),
    building: names.filter((n) => /^again\..*\.new$/.test(n)).length,
  };
};
const said = (t) => `${t.note ? 'note' : 'no note'}, ${t.records ? 'records.harvest' : 'no records.harvest'}, ${t.next ? 'records.harvest.next' : 'no .next'}, ${t.building} unfinished`;

export async function startOverSteps(env) {
  const { launch, soft, script, credentials, startSorting, figures, target } = env;
  const records = join(process.env.LOCALAPPDATA, 'HARVEST Records');
  const place = join(tmpdir(), 'harvest-smoke-backup');
  mkdirSync(place, { recursive: true });
  const here = () => env.app().page;
  const missed = [];
  let first = null; // the note of everything, before any round

  // The app open on Overview with its place of backups, as a round needs it.
  // A step that failed may have left its dialog open, or the app on a screen that is not Overview: the next step must not
  // inherit that. A dialog is cancelled; a page that does not come back to Overview in 20 s is ended and started again.
  const tidy = async () => {
    if (!env.app()) return;
    try {
      const page = here();
      const dialog = dialogOf(page);
      if (await dialog.count()) {
        const leave = dialog.getByRole('button', { name: /^(Cancel|Close)$/ });
        if (await leave.count()) await leave.first().click({ timeout: 5000 });
        else await page.keyboard.press('Escape');
        await dialog.waitFor({ state: 'detached', timeout: 5000 });
      }
      // Step 3.1 has no rail: "Not now" leads to Overview.
      const notNow = page.getByRole('button', { name: 'Not now', exact: true });
      if (await notNow.count()) await notNow.click({ timeout: 10_000 });
      else await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: /^Overview/ }).click({ timeout: 10_000 });
      await page.getByRole('heading', { level: 1, name: /^Overview/ }).waitFor({ timeout: 10_000 });
    } catch {
      await env.killApp().catch(() => {});
    }
  };
  const ready = async () => {
    await tidy();
    if (!env.app()) await launch();
    await startSorting(here());
    await openSettings(here());
    if (!(await placeText(here())).toLowerCase().includes(basename(place).toLowerCase())) {
      await choosePlace(here(), place, async () => { console.log(script('choose.ps1', place).trim()); });
    }
    await region(here()).getByRole('heading', { name: 'Start over', level: 2 }).waitFor();
    return here();
  };
  const note = async () => {
    const page = await ready();
    return snapshot(page, figures);
  };
  const look = () => invoke(here(), 'again_look');
  const payments = async (page) => {
    const years = await invoke(page, 'years');
    let count = 0;
    for (const year of Array.isArray(years) ? years : []) {
      const rows = await invoke(page, 'transactions', { year });
      if (Array.isArray(rows)) count += rows.length;
    }
    return count;
  };

  const opened = async (kind) => {
    const page = await ready();
    if (kind === 'start') await region(page).getByRole('button', { name: 'Start over', exact: true }).click();
    else await region(page).locator('ul.again-earlier li button').first().click();
    await dialogOf(page).waitFor();
    return dialogOf(page);
  };
  const confirm = async (kind, dialog) => {
    if (kind === 'start') {
      const button = dialog.getByRole('button', { name: START, exact: true });
      await dialog.getByRole('textbox', { name: 'The word CLEAR', exact: true }).fill('clea');
      assert.ok(await button.isDisabled(), 'the button is on before the word is whole');
      await dialog.getByRole('textbox', { name: 'The word CLEAR', exact: true }).fill(' Clear ');
      assert.ok(await button.isEnabled(), 'the button is off with the word typed in other capitals and with spaces');
    }
    await sleep(800); // the dialog's buttons take no click for a moment after what they mean has changed
    // The web view of the program that comes back is asked for the same debugging port.
    env.armPort();
    await dialog.getByRole('button', { name: kind === 'start' ? START : BACK, exact: true }).click();
  };
  /** Closes and comes back by itself: nothing here starts the program again. One process, and the page of the new one. */
  const byItself = async () => {
    const page = await env.adopt(180);
    assert.equal(env.count(), 1, `${env.count()} harvest.exe processes after the restart`);
    await startSorting(page);
    return page;
  };
  const noticed = (page, words) => page.getByRole('status').filter({ hasText: words }).first().waitFor({ timeout: 60_000 });

  // ---- the note of everything ----
  await soft('E17-0', 'everything noted: payments and their filing, files, figures, the certainty, the key, the folders', async () => {
    first = await note();
    assert.ok(first.payments > 0 && first.files.length > 20, `${first.payments} payments and ${first.files.length} files: too little to look at`);
    assert.equal(first.certainty, CERTAIN, `the certainty is ${first.certainty}, B0 set ${CERTAIN}`);
    const l = await look();
    assert.ok(l.sorted > 0, 'nothing is sorted, so there is nothing to clear');
    assert.deepEqual(credentials(), [target], 'the key in Windows is not the one of the sheet');
    return `${first.payments} payments, ${first.files.length} files, ${l.sorted} sorted, ${l.rules} rules, certainty ${first.certainty}`;
  });

  // ---- a ----
  await soft('E17a', 'start over: the dialog\'s numbers are those noted, CLEAR, back by itself with one process; answers gone, the rest stays, reading again', async () => {
    assert.ok(first, 'nothing was noted (E17-0)');
    const before = await look();
    const dialog = await opened('start');
    const text = (await dialog.innerText()).replace(/\s+/g, ' ');
    const number = (re) => Number((re.exec(text)?.[1] ?? '0').replace(/,/g, ''));
    const rows = [];
    for (const year of await invoke(here(), 'years')) rows.push(...(await invoke(here(), 'transactions', { year })));
    const rules = await invoke(here(), 'rules');
    const shown = {
      sorted: number(/([\d,]+) payments? you sorted yourself/), rules: number(/([\d,]+) rules?/), categories: number(/([\d,]+) categor(?:y|ies)/),
      accounts: number(/said about ([\d,]+) accounts?/), files: number(/your ([\d,]+) stored files?/),
    };
    const wrong = [];
    if (shown.files !== first.files.length) wrong.push(`files: the dialog says ${shown.files}, the note ${first.files.length}`);
    if (shown.sorted !== rows.filter((r) => r.filed).length) wrong.push(`payments you sorted yourself: the dialog says ${shown.sorted}, the note ${rows.filter((r) => r.filed).length}`);
    if (shown.rules !== (Array.isArray(rules) ? rules.length : -1)) wrong.push(`rules: the dialog says ${shown.rules}, the page lists ${Array.isArray(rules) ? rules.length : 'none'}`);
    // What no number counts is said in a word, never in a number.
    if (/your other answers/.test(text) !== before.other > 0) wrong.push(`other answers: the dialog ${/your other answers/.test(text) ? 'names' : 'does not name'} them, the app counted ${before.other}`);
    for (const key of ['sorted', 'rules', 'categories', 'accounts']) if (shown[key] !== before[key]) wrong.push(`${key}: the dialog says ${shown[key]}, the app counted ${before[key]}`);
    assert.deepEqual(wrong, [], 'the dialog and the note differ');
    await confirm('start', dialog);
    const page = await byItself();
    await noticed(page, 'You have started over.');
    const now = await look();
    assert.deepEqual([now.sorted, now.rules, now.categories, now.accounts], [0, 0, 0, 0], 'answers are left after a start over');
    assert.ok(now.earlier.length >= 1, 'the records he left are not on the list');
    assert.deepEqual(credentials(), [target], 'the key in Windows is not the one of the sheet');
    await openSettings(page);
    assert.ok((await placeText(page)).toLowerCase().includes(basename(place).toLowerCase()), 'the backup place is not there');
    // What was counted by reading comes again; the files stay, but what is said of a file (taken out, left out) is gone.
    await until('every payment read again', async () => (await payments(here())) === first.payments, 180).catch(async (error) => {
      throw new Error(`${error.message}; ${await payments(here())} of ${first.payments} payments are read`);
    });
    const kept = await note();
    const names = (list) => list.map((f) => f.split('|')[0]);
    assert.deepEqual(names(kept.files), names(first.files), 'the stored files are not the same after starting over');
    assert.equal(kept.certainty, first.certainty, 'the certainty changed');
    assert.notEqual(kept.filing, first.filing, 'the filing of the payments is the same: nothing was cleared');
    return `the dialog and the note agree (${shown.sorted} sorted, ${shown.rules} rules, ${shown.files} files); back by itself with ${env.count()} process; answers 0; ${kept.files.length} files, certainty ${kept.certainty}, key and place stay; all ${first.payments} payments read again`;
  });

  // ---- b ----
  await soft('E17b', '"Go back to these": back by itself, and what is noted equals the first note', async () => {
    assert.ok(first, 'nothing was noted (E17-0)');
    const dialog = await opened('back');
    assert.match(await dialog.innerText(), /Files you added since then stay/);
    await confirm('back', dialog);
    const page = await byItself();
    await noticed(page, 'Your records from before are open again.');
    const again = await snapshot(page, figures);
    const differs = difference(first, again);
    assert.equal(differs, null, differs ?? '');
    return `back by itself with ${env.count()} process; ${again.payments} payments with the same filing, ${again.files.length} files, the same totals, certainty ${again.certainty}: equal to the first note`;
  });

  // A kill at a moment of the exchange, then a start by hand. `kind`: 'start' or 'back'; `moment`: for catch.ps1.
  const killed = async (id, kind, moment) => {
    const must = `E17${id}`;
    const [notice, cleared] = kind === 'start' ? [/You have started over\./, true] : [/Your records from before are open again\./, false];
    for (let time = 1; time <= TRIES; time += 1) {
      const dialog = await opened(kind);
      const catcher = spawn('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(import.meta.dirname, 'catch.ps1'), '-Folder', records, '-Moment', moment], { stdio: ['ignore', 'pipe', 'pipe'] });
      let out = '';
      catcher.stdout.on('data', (d) => { out += d; });
      const done = new Promise((resolve) => catcher.once('exit', resolve));
      await confirm(kind, dialog);
      const code = await done;
      const result = out.trim().split('\n').pop() ?? '';
      if (code !== 0) {
        // The moment went by (or never came): the exchange went on by itself, so this round is the same as a or b, and proves nothing.
        console.log(`MISSED ${must} (try ${time} of ${TRIES}): ${result}`);
        await env.adopt(180);
        await startSorting(here());
        if (time === TRIES) {
          missed.push(must);
          throw new Error(`the moment was missed ${TRIES} times (${result}); nothing is proved here`);
        }
        // The other direction brings the records back to where this round began.
        const other = kind === 'start' ? 'back' : 'start';
        await confirm(other, await opened(other));
        await byItself();
        continue;
      }
      const seen = traces(records);
      await env.killApp();
      const wrong = [];
      if (!seen.note) wrong.push('the note is not there');
      if (moment === 'building' && (seen.next || !seen.records)) wrong.push('not in step 2');
      if (moment === 'between' && (!seen.next || seen.records)) wrong.push('not between 3 and 4');
      assert.deepEqual(wrong, [], `${result} (${said(seen)})`);
      // The start by hand: the exchange goes on from what is on the disk.
      await launch();
      const page = here();
      // With no backup place set, step 3.1 opens before Overview (docs/specs/W5-first-start.md 5.2).
      const opened = page.getByRole('heading', { level: 1, name: /^(Overview|Use your Google Drive$)/ });
      await opened.waitFor({ timeout: 240_000 });
      if ((await opened.textContent()) === 'Use your Google Drive') await page.getByRole('button', { name: 'Not now', exact: true }).click();
      await page.getByRole('heading', { level: 1, name: /^Overview/ }).waitFor({ timeout: 240_000 });
      const l = await invoke(page, 'again_look');
      const files = (await invoke(page, 'documents')).length;
      const told = await page.getByRole('status').filter({ hasText: notice }).count();
      assert.equal(files, first.files.length, `${files} files after the start, ${first.files.length} before`);
      assert.equal(told, 1, `the start does not say that it ${kind === 'start' ? 'started over' : 'went back'}`);
      assert.equal(l.sorted === 0, cleared, `the start says ${kind === 'start' ? 'it started over' : 'it went back'}, and the records are ${l.sorted === 0 ? 'without answers' : 'with answers'}`);
      const left = traces(records);
      assert.ok(!left.note && !left.next && left.building === 0, `the start left traces of the exchange (${said(left)})`);
      await startSorting(page);
      return `${result}; disk then: ${said(seen)}; the start by hand opened whole records (${files} files), ${cleared ? 'without' : 'with'} his answers, and said so; nothing of the exchange is left${time > 1 ? `; hit on try ${time}` : ''}`;
    }
    return '';
  };

  await soft('E17c', 'start over killed in step 2: the next start opens whole records, the new set, and says so', async () => {
    assert.ok(first, 'nothing was noted (E17-0)');
    const l = await look();
    assert.ok(l.sorted > 0, 'the records are not the first ones: nothing to clear');
    return killed('c', 'start', 'building');
  });

  await soft('E17d', 'go back killed between steps 3 and 4: the next start opens whole records, the earlier set, and says so', async () => {
    assert.ok(first, 'nothing was noted (E17-0)');
    return killed('d', 'back', 'between');
  });

  // ---- the end: the records as they went in ----
  await soft('E17-end', 'the records are the first ones again, with the key, for E3 and E5', async () => {
    assert.ok(first, 'nothing was noted (E17-0)');
    let page = await ready();
    let last = await snapshot(page, figures);
    if (difference(first, last)) {
      // A step above did not end: the set he left last is the first one.
      const back = await opened('back');
      await confirm('back', back);
      page = await byItself();
      last = await snapshot(page, figures);
    }
    const differs = difference(first, last);
    assert.equal(differs, null, differs ?? '');
    assert.deepEqual(credentials(), [target], 'the key in Windows is not the one of the sheet');
    const l = await look();
    return `equal to the first note: ${last.payments} payments, ${last.files.length} files, ${l.earlier.length} earlier sets on the list`;
  });
  if (env.app()) await env.close();
  return missed;
}
