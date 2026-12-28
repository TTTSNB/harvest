// The built page in a browser on a Mac, with a stand-in for the app's commands, so that what
// `register.mjs` measures can be tried without Windows:
//   npm --prefix app run build && node app/smoke/standin.mjs
// The figures are this Mac's and say nothing of the runner's. All data is invented.
import assert from 'node:assert/strict';
import { chromium } from 'playwright-core';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';
import { sizes } from './fit.mjs';
import { closeDialog, dayName, look, namesOf, openExport, openFolder, runExport, standIn, status, stopInThePacket, stoppedWords, until, YEAR as EXPORT_YEAR } from './export.mjs';
import { backupStandIn, standInSteps } from './backup.mjs';
import { houseScript, measureRegister, within } from './register.mjs';
import { closeReport, dialogLook, openReport } from './report.mjs';
import { howItWorks } from './help.mjs';
import { serve } from './serve.mjs';

const contract = (name) => JSON.parse(readFileSync(join(import.meta.dirname, '..', 'src', 'contract', name), 'utf8'));
const YEAR = 2025;

// What the page asks when it opens on records with nothing sorted. Anything else is told to the console.
const answers = {
  app_state: { screen: 'open', notices: [], version: '0.0.0', system: 'windows' },
  first_view: { step: 0 },
  update_state: { ...contract('updates.json')[0], state: 'off' },
  app_drawn: { ...contract('updates.json')[0], state: 'off' },
  intake_status: { ...contract('intake.json')[0], backup: { ...contract('intake.json')[0].backup, label: 'Backups › Stick' } },
  report_text: contract('report.json').text,
  again_look: contract('again.json').look[0],
  documents: [],
  questions: [],
  only_here: null,
  remembered: null,
  remember: null,
  years: [YEAR],
  rules: [],
  answers: [],
  // Long names and long amounts, one of them a refund: the tables must hold them in the narrowest window.
  year: {
    year: YEAR,
    places: [['Supplies', '48193.23'], ['Repairs and maintenance', '-12114.23'], ['Advertising', '880.50']]
      .map(([name, amount], n) => ({ place: { kind: 'business', id: `urn:invented:category/${n}`, name }, count: 1240 + n, amount })), you_and_business: '0.00', on_the_way: '0.00', open_sum: { count: 0, out: '0.00', into: '0.00' },
    income: '0.00', expenses: '0.00', own_only: { count: 0, out: '0.00', into: '0.00' }, share: null, papers: true, sorted: false, open: [],
    categories: ['Supplies', 'Repairs and maintenance', 'Advertising'].map((name, n) => ({ id: `urn:invented:category/${n}`, name, kind: 'expense' })),
    accounts: Array.from({ length: 8 }, (_, n) => ({ id: `urn:invented:account/${n}`, name: null, ending: String(1000 + n), layout: null })),
  },
  todo: { year: YEAR, app_names: [], first: [], suggested: [], groups: [], then: [], also_changed: [] },
  coverage: {
    year: YEAR, missing: [], list_ends: [], said: [],
    accounts: Array.from({ length: 8 }, (_, n) => ({ account: `urn:invented:account/${n}`, months: n === 0 ? ['covered', 'part', ...Array(8).fill('gap'), 'not_expected', 'later'] : Array(12).fill('covered') })),
  },
};

const script = `(() => {
  const answers = ${JSON.stringify(answers)};
  const internals = {
    invoke: (command, args) => {
      // As the app sends it on Windows, for the one answer the invented house takes the place of.
      if (command === 'transactions') return fetch('https://ipc.localhost/transactions', { method: 'POST', body: JSON.stringify(args) }).then((r) => r.json());
      // Settings: the place, the backup, the tick and the certainty (backup.mjs).
      if (['settings', 'intake_status', 'backup_now', 'check_backup', 'set_empty_inbox', 'certainty', 'set_certainty'].includes(command) || (command === 'choose_place' && args?.which === 'backup')) return Promise.resolve(window.__backup(command, args));
      // The report: the texts are those of the contract, the address is what window.__address says, and what the page
      // asks to be opened is kept, so that it can be compared with what the dialog showed.
      if (command === 'report_text') return Promise.resolve({ ...structuredClone(answers.report_text), address: window.__address ?? null });
      if (command === 'report_open') { window.__opened = args.text; return Promise.resolve({}); }
      if (command.startsWith('export_') || command === 'choose_place') return Promise.resolve(window.__export(command, args));
      if (command in answers) return Promise.resolve(structuredClone(answers[command]));
      if (command.startsWith('plugin:')) return Promise.resolve(0);
      console.warn('the stand-in has no answer for ' + command);
      return Promise.resolve(null);
    },
    transformCallback: () => 1,
    unregisterCallback: () => {},
    convertFileSrc: (path) => path,
  };
  // Not to be changed by a script that comes later, as in the app.
  Object.defineProperty(window, '__TAURI_INTERNALS__', { value: Object.freeze(internals) });
})()`;

// The page's part of E11, E13 and E15: what the dialog says, that "Open folder" asks for the folder of
// the export, what changed since the last one, and that a Stop leaves nothing behind. The files, the
// folder and Explorer are the installed app's: `walk.mjs`.
async function exportSteps(page) {
  const fail = (id, error) => {
    console.log(`FAULT ${id}: ${error.message.split('\n')[0]}`);
    process.exitCode = 1;
  };
  const today = dayName();
  try {
    await openExport(page);
    const before = await look(page);
    assert.ok(before.open.some((line) => /payments? (is|are) not sorted/.test(line)), `"Still open" lacks the unsorted payments: ${before.open.join(' | ')}`);
    assert.equal(before.changed.length, 0, 'a first export has no line of what changed');
    await page.getByRole('button', { name: 'Change', exact: true }).click();
    await until('the folder he chose', async () => (await look(page)).folder.includes('Smoke, Accountant'));
    const one = await runExport(page);
    assert.deepEqual([one.workbook, one.packet], [namesOf(today, 1).workbook, namesOf(today, 1).packet], 'the names of the first export');
    assert.equal(one.open, 2, `the dialog names ${one.open} open things: ${one.text}`);
    assert.equal(await openFolder(page), '', 'Open folder was refused');
    assert.deepEqual(await page.evaluate(() => window.__standin.state.opened), [[EXPORT_YEAR, 1]], 'Open folder asked for another folder');
    await closeDialog(page);
    console.log(`ok  E11 the dialog names ${one.workbook} and ${one.packet} and ${one.open} open things; Open folder asked for the folder of export 1`);
  } catch (error) {
    fail('E11', error);
  }
  try {
    const again = await until('"No figure has changed"', async () => (await look(page)).changed.find((line) => line.startsWith('No figure has changed')));
    const two = await runExport(page);
    assert.deepEqual([two.workbook, two.packet], [namesOf(today, 2).workbook, namesOf(today, 2).packet], 'the names of the second export, with "(2)"');
    await closeDialog(page);
    await page.evaluate(() => window.__standin.sort());
    // The records changed: the page reads again when he comes back to it.
    await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: /^Overview/ }).click();
    await openExport(page);
    const sorted = await until('both figures of the category', async () => (await look(page)).changed.find((line) => /^Supplies was \$1,210\.00 \(.+\), is \$1,250\.00 \(15\)\.$/.test(line)));
    await runExport(page);
    await closeDialog(page);
    console.log(`ok  E13 "${again}", the second export is named "(2)"; after one payment is sorted: "${sorted}"`);
  } catch (error) {
    fail('E13', error);
  }
  try {
    const made = (await page.evaluate(() => window.__standin.state.exports.length));
    await openExport(page);
    const stop = await stopInThePacket(page);
    assert.equal(stop.finished, null, `the export ended before the stop (${stop.seen.join(', ')})`);
    assert.equal(await stoppedWords(page), 'Stopped. No file was made.');
    assert.equal((await status(page)).step, 'stopped');
    assert.equal(await page.evaluate(() => window.__standin.state.exports.length), made, 'a stopped export is stored');
    console.log(`ok  E15 stopped by ${stop.how} at ${stop.at.done} of ${stop.at.of} papers, "stopped" after ${stop.until} ms, nothing stored (steps: ${stop.seen.join(', ')})`);
  } catch (error) {
    fail('E15', error);
  }
}

// The page's part of E16: the dialog shows the first text, with an address "Open my email program" hands over exactly that
// text, and without one there is only "Copy the text". Windows' own part (the stand-in program) is `report.mjs` in `walk.mjs`.
async function reportSteps(page) {
  const fail = (error) => {
    console.log(`FAULT E16: ${error.message.split('\n')[0]}`);
    process.exitCode = 1;
  };
  try {
    await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: /^Settings/ }).click();
    await page.getByRole('heading', { level: 1, name: 'Settings' }).waitFor();
    await page.evaluate(() => { window.__address = 'help@example.org'; });
    const shown = await openReport(page);
    assert.equal(shown.to, 'help@example.org');
    assert.ok(shown.buttons.includes('Open my email program'));
    await page.getByRole('dialog').getByRole('button', { name: 'Open my email program', exact: true }).click();
    await page.getByRole('dialog').getByText('Your email program should be open now.').waitFor();
    assert.equal(await page.evaluate(() => window.__opened), shown.text, 'the page asked to open another text than the dialog shows');
    await closeReport(page);
    await page.evaluate(() => { window.__address = null; });
    const bare = await openReport(page);
    assert.equal(bare.to, null);
    assert.ok(!bare.buttons.includes('Open my email program') && bare.buttons.includes('Copy the text'));
    await closeReport(page);
    console.log('ok  E16 the dialog hands over exactly the text it shows; without an address there is only Copy the text');
  } catch (error) {
    fail(error);
  }
}

const server = await serve(join(import.meta.dirname, '..', 'dist'));
const browser = await chromium.launch({ channel: 'chrome' });
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  page.on('console', (message) => message.type() === 'warning' && console.log(`page: ${message.text()}`));
  await page.addInitScript(script);
  await page.addInitScript(standIn());
  await page.addInitScript(backupStandIn(answers.intake_status));
  await page.addInitScript(houseScript(12_000));
  await page.goto(`http://127.0.0.1:${server.port}/index.html`);
  await page.getByRole('navigation', { name: 'Main' }).waitFor();
  const found = await measureRegister(page, (line) => console.log(`ok  ${line}`));
  within(found);
  console.log('ok  inside the budgets, on this Mac');
  // The sizes and the keyboard of E10, on the screens that open with nothing in the records.
  for (const screen of ['Overview', 'Documents', 'Needs review', 'Transactions', 'Tax forms', 'Reports', 'Export for accountant', 'Settings']) {
    await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: new RegExp(`^${screen}`) }).click();
    await page.getByRole('heading', { level: 1 }).waitFor();
    await sizes(page, screen).then((line) => console.log(`ok  ${line}`), (error) => console.log(`FAULT ${screen}: ${error.message.split('\n')[0]}`));
  }
  await exportSteps(page);
  await reportSteps(page);
  await howItWorks(page).then((line) => console.log(`ok  E18 ${line}`), (error) => {
    console.log(`FAULT E18: ${error.message.split('\n')[0]}`);
    process.exitCode = 1;
  });
  // The page's part of B0 to B3 and B5; the folder window, the files, the Recycle Bin and the restore are the installed app's.
  await standInSteps(page, (line) => console.log(`ok  ${line}`)).catch((error) => {
    console.log(`FAULT B: ${error.message.split('\n')[0]}`);
    process.exitCode = 1;
  });
} finally {
  await browser.close();
  server.close();
}
