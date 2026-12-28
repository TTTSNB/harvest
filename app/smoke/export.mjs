// What the smoke test does with the screen "Export for accountant" (W3-export E11, E13, E15, task A11):
// the page's part of each step, shared by `walk.mjs` (the installed app on Windows) and `standin.mjs`
// (the built page in a browser on a Mac, with the stand-in of the commands below).
// Every step that fails says what the page showed. All data is invented.
// The file in his own Excel is first seen when he exports a finished year (G10 in docs/measurements/not-yet-seen.md).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { inflateRawSync } from 'node:zlib';
import { setTimeout as sleep } from 'node:timers/promises';

export const YEAR = 2025;
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];

/** "Feb 20 2026", the way a name of the packet says the day (section 6.1). */
export const dayName = (day = new Date()) => `${MONTHS[day.getMonth()]} ${day.getDate()} ${day.getFullYear()}`;

/** The names of the two files, when the records have no name of a business. `nth` is 1 for the first of a day. */
export function namesOf(day, nth) {
  const again = nth > 1 ? ` (${nth})` : '';
  return {
    workbook: `HARVEST ${YEAR} workbook for the accountant, ${day}${again}.xlsx`,
    packet: `HARVEST ${YEAR} ALL papers, keep for yourself, ${day}${again}.zip`,
  };
}

/** Today's name, and yesterday's: an export that began just before midnight is named by the day it began. */
export const dayNames = () => {
  const now = new Date();
  return [dayName(now), dayName(new Date(now.getTime() - 86_400_000))];
};

const rail = (page, name) => page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: new RegExp(`^${name}`) });
const startButton = (page) => page.getByRole('button', { name: new RegExp(`^Export (${YEAR} for accountant|anyway)$`) });
const readyDialog = (page) => page.getByRole('dialog', { name: 'Your export is ready' });
const squeeze = (text) => text.replace(/\s+/g, ' ').trim();

/** What the page asks of the app for an export, as `exportIpc.ts` does. */
export const status = (page) => page.evaluate(() => window.__TAURI_INTERNALS__.invoke('export_status', {}));

/** The screen, with the year chosen and its button there. */
export async function openExport(page) {
  const year = page.getByRole('combobox', { name: 'Tax year' });
  if ((await year.inputValue()) !== String(YEAR)) await year.selectOption(String(YEAR));
  await rail(page, 'Export for accountant').click();
  await page.getByRole('heading', { level: 1, name: 'Export for accountant' }).waitFor();
  await startButton(page).waitFor();
}

/** What the screen shows before a click: the lines of "Still open", what changed since the last export, where the files go. */
export async function look(page) {
  const since = page.getByRole('region', { name: 'Since your last export' });
  return {
    // While the strip beside the button says how many are not sorted, "Still open" leaves that line to it.
    open: [...(await page.locator('.export-ask > p').allInnerTexts()), ...(await page.locator('.export-open li > div > p:not(.note)').allInnerTexts())],
    changed: (await since.count()) ? await since.locator('.panel-body > p').allInnerTexts() : [],
    folder: (await page.locator('.folder-name').innerText()).trim(),
    button: (await startButton(page).innerText()).trim(),
    // "2. Papers": how many go to each folder of the packet, and how large it may come to.
    papers: await page.evaluate(() => ({
      counts: Object.fromEntries([...document.querySelectorAll('.export-papers > div')].map((d) => [d.querySelector('dt').innerText.trim(), Number(d.querySelector('dd').innerText)])),
      note: [...document.querySelectorAll('.panel-head span')].map((e) => e.innerText).find((t) => t.includes('The packet comes to')) ?? '',
    })),
  };
}

/** Clicks the button and reads the dialog "Your export is ready", or says what failed instead. */
export async function runExport(page, seconds = 120) {
  if (await readyDialog(page).count()) await closeDialog(page);
  await startButton(page).click();
  const dialog = readyDialog(page);
  const failed = page.locator('.export-failed .error, .look-failed, .export-question');
  await dialog.or(failed).first().waitFor({ timeout: seconds * 1000 });
  if (await failed.count()) throw new Error(`the export did not end in "Your export is ready". The page says: ${squeeze(await failed.first().innerText())}`);
  const group = (name) => dialog.getByRole('group', { name });
  const text = squeeze(await dialog.innerText());
  const open = text.match(/(\d+|1) things? (?:is|are) still open/);
  return {
    workbook: (await group('For your accountant:').locator('.file-name').innerText()).trim(),
    packet: (await group('For you to keep:').locator('.file-name').innerText()).trim(),
    open: open ? Number(open[1]) : 0,
    text,
  };
}

/** "Open folder" in the dialog; the answer of the app, if it says a word. */
export async function openFolder(page) {
  const dialog = readyDialog(page);
  await dialog.getByRole('button', { name: 'Open folder', exact: true }).click();
  // A refusal stands in the dialog as an alert, at once.
  await sleep(500);
  const said = dialog.getByRole('alert');
  return (await said.count()) ? squeeze(await said.first().innerText()) : '';
}

/** Done, and the focus is back on the button (section 9). */
export async function closeDialog(page) {
  await readyDialog(page).getByRole('button', { name: 'Done', exact: true }).click();
  await readyDialog(page).waitFor({ state: 'detached' });
  assert.ok(await startButton(page).evaluate((el) => el === document.activeElement), 'after Done the focus is not on the button of the export');
}

/**
 * Starts an export and waits until it is writing papers (the first one is in). `finished` is set instead
 * when the packet was whole, or had failed, before that could be seen: what comes after was not tried.
 */
export async function inThePacket(page, seconds = 60) {
  // The window of a finished run, which he has not closed, would hide the button.
  if (await readyDialog(page).count()) await closeDialog(page);
  // What the app says now belongs to the run before: a run counts from its own step, or its own number.
  const old = JSON.stringify(await status(page));
  const began = Date.now();
  await startButton(page).click();
  const seen = [];
  const note = (s) => {
    const line = `${s.step}${s.step === 'papers' ? ` ${s.done}/${s.of}` : ''}`;
    if (seen.at(-1) !== line) seen.push(line);
  };
  for (;;) {
    const s = await status(page);
    // Between the click and the first step the app says the step of the run before with no result at all
    // (it clears the result when it starts, and the step when it has made the plan): that is no run of ours.
    if (['done', 'failed', 'stopped', 'idle'].includes(s.step) && (JSON.stringify(s) === old || !s.result)) {
      if (Date.now() - began > seconds * 1000) throw new Error(`the app said nothing new within ${seconds} s; it still says ${old}`);
      await sleep(10);
      continue;
    }
    note(s);
    if (['checking', 'done', 'failed', 'stopped'].includes(s.step)) return { finished: s.step, seen, took: Date.now() - began, note };
    if (s.step === 'papers' && s.done >= 1) return { finished: null, at: s, seen, took: Date.now() - began, note };
    if (Date.now() - began > seconds * 1000) throw new Error(`no paper was written within ${seconds} s; the steps seen: ${seen.join(', ') || 'none'}`);
    await sleep(10);
  }
}

/**
 * Stops an export that is writing papers. The button is used when the page has drawn it by then (it
 * asks once a second); else the command that the button sends, and `how` says which.
 */
export async function stopIt(page, started) {
  const { seen, note } = started;
  const button = page.getByRole('button', { name: 'Stop', exact: true });
  let how = 'the command';
  // The page asks once a second: give it a moment to draw the button while the packet is still going on.
  for (let i = 0; i < 40 && (await status(page)).step === 'papers'; i += 1) {
    if (await button.isVisible()) {
      await button.click();
      how = 'the Stop button';
      break;
    }
    await sleep(25);
  }
  const before = Date.now();
  if (how === 'the command') await page.evaluate(() => window.__TAURI_INTERNALS__.invoke('export_stop', {}));
  for (;;) {
    const s = await status(page);
    note(s);
    if (s.step === 'stopped') break;
    if (['done', 'failed'].includes(s.step)) return { finished: s.step, seen, how };
    if (Date.now() - before > 30_000) throw new Error(`30 s after Stop the app still says "${s.step}"; the steps seen: ${seen.join(', ')}`);
    await sleep(10);
  }
  return { finished: null, how, at: started.at, seen, until: Date.now() - before };
}

export async function stopInThePacket(page, seconds = 60) {
  const started = await inThePacket(page, seconds);
  return started.finished ? started : stopIt(page, started);
}

/** Waits until `check` gives something, and says what it was waiting for if it never does. */
export async function until(what, check, seconds = 20) {
  const end = Date.now() + seconds * 1000;
  let last;
  for (;;) {
    last = await check();
    if (last) return last;
    if (Date.now() > end) throw new Error(`waited ${seconds} s for ${what}`);
    await sleep(200);
  }
}

/** The sentence under the bar after a stop, as the page draws it. */
export async function stoppedWords(page) {
  const said = page.getByText('Stopped. No file was made.', { exact: true });
  await said.first().waitFor();
  return squeeze(await said.first().innerText());
}

// ---- the stand-in: the commands of an export, for a browser on a Mac ----

/**
 * Runs before the page: `window.__export(command, args)` answers the commands of an export, as the app
 * does in the order the plan gives (section 9), with the times short but real. `window.__standin`
 * has what a step does to the records ("sort" moves a figure) and what the page asked ("opened").
 */
export const standIn = () => `(() => {
  const MONTHS = ${JSON.stringify(MONTHS)};
  const now = new Date();
  const day = MONTHS[now.getMonth()] + ' ' + now.getDate() + ' ' + now.getFullYear();
  const iso = now.getFullYear() + '-' + String(now.getMonth() + 1).padStart(2, '0') + '-' + String(now.getDate()).padStart(2, '0');
  const state = { exports: [], moved: 0, run: null, stopped: false, folder: 'Documents\\\\HARVEST Exports', opened: [], calls: [] };
  const names = (nth) => {
    const again = nth > 1 ? ' (' + nth + ')' : '';
    return { workbook: 'HARVEST ${YEAR} workbook for the accountant, ' + day + again + '.xlsx', packet: 'HARVEST ${YEAR} ALL papers, keep for yourself, ' + day + again + '.zip' };
  };
  // Supplies is $1,210.00 in 14 payments until one is sorted; then $1,250.00 in 15.
  const supplies = () => (state.moved ? ['$1,250.00', 15] : ['$1,210.00', 14]);
  const changed = () => {
    const last = state.exports.at(-1);
    if (!last) return [];
    const lead = 'the export of ' + MONTHS[now.getMonth()] + ' ' + now.getDate() + ', ' + now.getFullYear();
    if (last.moved === state.moved) return ['No figure has changed since ' + lead + '.'];
    return ['Since ' + lead + ':', 'Supplies was $1,210.00 (14 lines), is $1,250.00 (15).', 'Not sorted: 1 payment fewer.'];
  };
  const token = () => 'seen-' + state.moved + '-' + state.folder;
  const view = (year) => ({
    bytes: 3_200_000, changed: changed(), folder: state.folder, only_sums: false, reading: 0, seen: token(), unnamed: 0, year,
    earlier: state.exports.map((e) => ({ answer: 'urn:invented:answer/' + e.number, day: iso, files_there: true, number: e.number })),
    open: [
      { about: 'unsorted', ids: [], says: (139 - state.moved) + ' payments are not sorted: $8,210.00 paid out, $310.00 received. They are in no total.', touches: 'Costs and income may be higher or lower.' },
      { about: 'account', ids: ['urn:invented:account/1'], says: 'Card 8820: no statement for Aug 1 to Aug 31, 2025.', touches: 'Payments of Card 8820 in these days are missing from every total.' },
      { about: 'nothing', ids: [], says: 'Not in this workbook yet: figures from tax forms, receipts and mileage.' },
    ],
    papers: { left_out: 0, not_counted: 1, not_read: 2, personal_only: 0, statements: 5 },
    sheets: [
      { cents: 4_000_000, count: 6, kind: 'income', name: 'Rent' },
      { cents: supplies()[1] === 15 ? 125_000 : 121_000, count: supplies()[1], kind: 'cost', name: 'Supplies' },
    ],
    unsorted: { count: 139 - state.moved, into: 31_000, out: 821_000 },
  });
  // What an export is at this moment: the steps follow one another by the clock.
  const WORKBOOK = 300, PAPERS = 2_400, CHECKING = 400;
  const status = () => {
    const run = state.run;
    if (!run) return { done: 0, of: 0, step: 'idle' };
    if (run.result) return run.result;
    const t = Date.now() - run.at;
    if (state.stopped) {
      if (Date.now() - run.stoppedAt < 200) return { done: 0, of: 0, step: 'stopping' };
      return (run.result = { done: 0, of: 0, step: 'stopped' });
    }
    if (t < WORKBOOK) return { done: 0, of: 0, step: 'workbook' };
    if (t < WORKBOOK + PAPERS) return { done: Math.floor(((t - WORKBOOK) / PAPERS) * 6), of: 6, step: 'papers' };
    if (t < WORKBOOK + PAPERS + CHECKING) return { done: 6, of: 6, step: 'checking' };
    const number = state.exports.length + 1;
    const file = names(number);
    state.exports.push({ number, moved: state.moved });
    return (run.result = { done: 6, of: 6, step: 'done', result: { missing: [], not_read: 2, number, open: 2, packet: file.packet, papers: 7, sheets: 3, workbook: file.workbook, year: ${YEAR} } });
  };
  window.__standin = { state, sort: () => { state.moved = 1; } };
  window.__export = (command, args) => {
    state.calls.push(command);
    switch (command) {
      case 'export_look': return view(args.year);
      case 'export_start':
        if (args.seen !== token()) return { code: 'export_moved' };
        state.stopped = false;
        state.run = { at: Date.now() };
        return {};
      case 'export_status': return status();
      case 'export_stop':
        if (state.run && !state.run.result) { state.stopped = true; state.run.stoppedAt = Date.now(); }
        return status();
      case 'export_folder': state.opened.push([args.year, args.number]); return {};
      case 'choose_place': state.folder = 'Documents\\\\Smoke, Accountant'; return { code: 'nothing_chosen' };
      default: throw new Error('no stand-in for ' + command);
    }
  };
})()`;

// ---- the totals of a workbook, read without the command line ----

/** The entries of a zip with their sizes, from its central directory alone (nothing is unpacked). */
export function zipEntries(file) {
  const bytes = readFileSync(file);
  let end = bytes.length - 22;
  while (end >= 0 && bytes.readUInt32LE(end) !== 0x06054b50) end -= 1;
  assert.ok(end >= 0, `${file} is no zip file`);
  let at = bytes.readUInt32LE(end + 16);
  const out = [];
  for (let i = 0; i < bytes.readUInt16LE(end + 10); i += 1) {
    const [name, extra, comment] = [bytes.readUInt16LE(at + 28), bytes.readUInt16LE(at + 30), bytes.readUInt16LE(at + 32)];
    out.push({ name: bytes.toString('utf8', at + 46, at + 46 + name), size: bytes.readUInt32LE(at + 24) });
    at += 46 + name + extra + comment;
  }
  return out;
}

/** The files of a zip, by name, as bytes (stored or deflated; no zip64: a workbook is small). */
function unzip(bytes) {
  let end = bytes.length - 22;
  while (end >= 0 && bytes.readUInt32LE(end) !== 0x06054b50) end -= 1;
  assert.ok(end >= 0, 'the file is no zip');
  const entries = bytes.readUInt16LE(end + 10);
  let at = bytes.readUInt32LE(end + 16);
  const files = new Map();
  for (let i = 0; i < entries; i += 1) {
    assert.equal(bytes.readUInt32LE(at), 0x02014b50, 'the central directory of the zip is damaged');
    const [method, packed] = [bytes.readUInt16LE(at + 10), bytes.readUInt32LE(at + 20)];
    const [name, extra, comment, local] = [bytes.readUInt16LE(at + 28), bytes.readUInt16LE(at + 30), bytes.readUInt16LE(at + 32), bytes.readUInt32LE(at + 42)];
    const entry = bytes.toString('utf8', at + 46, at + 46 + name);
    const from = local + 30 + bytes.readUInt16LE(local + 26) + bytes.readUInt16LE(local + 28);
    const body = bytes.subarray(from, from + packed);
    files.set(entry, method === 8 ? inflateRawSync(body) : body);
    at += 46 + name + extra + comment;
  }
  return files;
}

const unescape = (text) => text.replace(/&(amp|lt|gt|quot|apos);/g, (_, n) => ({ amp: '&', lt: '<', gt: '>', quot: '"', apos: "'" })[n]);
const attribute = (tag, name) => unescape(tag.match(new RegExp(`\\b${name}="([^"]*)"`))?.[1] ?? '');

/**
 * The total cells of a workbook, as `harvest-cli book-totals` finds them: a cell whose formula begins
 * with `SUM(` and whose result is stored. `[{ sheet: 2, name: 'Supplies', cell: 'D1', cents: 10550 }]`,
 * by sheet, row and column. The sheets are plain XML in a zip, so node reads them itself.
 */
export function workbookTotals(file) {
  const parts = unzip(readFileSync(file));
  const text = (name) => {
    assert.ok(parts.has(name), `the workbook has no ${name}`);
    return parts.get(name).toString('utf8');
  };
  const targets = new Map([...text('xl/_rels/workbook.xml.rels').matchAll(/<Relationship\b[^>]*>/g)].map(([tag]) => [attribute(tag, 'Id'), attribute(tag, 'Target')]));
  const out = [];
  [...text('xl/workbook.xml').matchAll(/<sheet\b[^>]*>/g)].forEach(([tag], i) => {
    const target = targets.get(attribute(tag, 'r:id')).replace(/^\//, '');
    const xml = text(target.startsWith('xl/') ? target : `xl/${target}`);
    const found = [];
    for (const [, open, inner] of xml.matchAll(/<c\b([^>]*)>(.*?)<\/c>/gs)) {
      const formula = inner.match(/<f[^>]*>(.*?)<\/f>/s)?.[1];
      const value = inner.match(/<v>(.*?)<\/v>/s)?.[1];
      if (formula === undefined || value === undefined || !unescape(formula).startsWith('SUM(')) continue;
      const cell = attribute(open, 'r');
      const [, letters, row] = cell.match(/^([A-Z]+)(\d+)$/);
      const column = [...letters].reduce((n, c) => n * 26 + c.charCodeAt(0) - 64, 0);
      found.push({ sheet: i + 1, name: attribute(tag, 'name'), cell, cents: Math.round(Number(value) * 100), at: [Number(row), column] });
    }
    found.sort((a, b) => a.at[0] - b.at[0] || a.at[1] - b.at[1]);
    out.push(...found.map(({ at, ...rest }) => rest));
  });
  return out;
}
