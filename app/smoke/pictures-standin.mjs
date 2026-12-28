// `pictures.mjs --standin <built page> <folder>`: the same pictures from the built page in Chrome on a Mac, with canned answers
// for what the program would say about the invented household. It tries the cuts, the sizes, the names, the check of each picture
// for a day and the order of the camera; it cannot try the program: the answers here are made up to look like a middle of a year, and the
// page of one payment (it needs the program to draw a statement) is not taken.
import { spawn } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { mkdtempSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { chromium } from 'playwright-core';
import { realDays, FIXED } from './pictures-lib.mjs';
import { serve } from './serve.mjs';

const CHROME = '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome';
const contract = (name) => JSON.parse(readFileSync(join(import.meta.dirname, '..', 'src', 'contract', name), 'utf8'));
const seconds = (day) => Date.parse(`${day}T15:00:00Z`) / 1000;
const CHECKING = 'urn:harvest:account/1';
const CARD = 'urn:harvest:account/2';
const category = (n) => `urn:harvest:category/${n}`;
let count = 0;
const pay = (date, amount, text) => ({ id: `urn:harvest:txn/${++count}`, date, amount, account: CARD, text });
const shop = (text, rows, suggestion = { kind: 'new' }) => ({ charges: rows.map(([day, amount]) => pay(day, amount, text)), suggestion });
const paper = (n, name, code, more = {}) => ({
  id: `urn:harvest:document/${n}`, name, added: seconds('2026-01-20') - n * 60, kind: 'application/pdf', code, period: null, lines: 0, account: null, put_back: false, copy: false, ...more,
});
const MONTHS = ['january', 'february', 'march', 'april', 'may', 'june', 'july', 'august', 'september', 'october', 'november', 'december'];
const documents = [
  ...MONTHS.map((m, i) => paper(i + 1, `card ${m}.pdf`, 'filed', { period: [`2025-${String(i + 1).padStart(2, '0')}-01`, `2025-${String(i + 1).padStart(2, '0')}-28`], lines: 9, account: CARD, checked: 'balanced' })),
  paper(13, 'card august (1).pdf', 'damaged'),
  paper(14, 'checking 2025.csv', 'filed', { kind: 'text/csv', period: ['2025-01-01', '2025-12-31'], lines: 74, account: CHECKING, checked: 'running' }),
  paper(15, 'payapp 2025.csv', 'filed', { kind: 'text/csv', period: ['2025-01-03', '2025-12-31'], lines: 40, account: CHECKING, checked: 'running' }),
  paper(16, 'costs 2024.xlsx', 'past_workbook', { kind: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet' }),
  paper(17, 'receipt lamp.jpg', 'later', { kind: 'image/jpeg' }),
];
const todo = {
  year: 2025, app_names: [], first: [], also_changed: [],
  suggested: [shop('COTTAGE LINENS', [['2025-11-18', '86.20'], ['2025-07-02', '112.75'], ['2025-03-11', '64.10']], { kind: 'usual', used: 'business', category: category(1), times: 5 })],
  groups: [
    shop('FIELDWAY MARKET', [['2025-12-05', '91.37'], ['2025-10-14', '58.02'], ['2025-08-09', '120.46']]),
    shop('CITY PARKING', [['2025-12-05', '8.96']]),
  ],
  then: [],
};
const year = {
  year: 2025, places: [{ place: { kind: 'business', id: category(1), name: 'Supplies' }, count: 40, amount: '9193.23' }], you_and_business: '0.00', on_the_way: '0.00',
  open_sum: { count: 12, out: '880.50', into: '0.00' }, income: '18400.00', expenses: '9193.23', exported: null, own_only: { count: 0, out: '0.00', into: '0.00' },
  share: 72, papers: true, sorted: false, open: [],
  categories: ['Supplies', 'Repairs', 'Advertising'].map((name, i) => ({ id: category(i + 1), name, kind: 'expense' })).concat([{ id: category(9), name: 'Rent received', kind: 'income' }]),
  accounts: [{ id: CHECKING, name: 'Checking', ending: '4417', layout: null }, { id: CARD, name: 'Card', ending: '8820', layout: null }],
};
const status = {
  ...contract('intake.json')[0],
  inbox: { label: 'Documents › HARVEST Inbox', state: 'watching', waiting: 0 },
  watched: null,
  backup: { label: 'Family stick', code: 'backup_good', at: seconds('2026-01-20') + 600, late: false, missing: 0 },
};
const base = {
  app_state: { screen: 'open', notices: [], version: '0.1.1', system: 'windows' },
  first_view: { step: 0 },
  update_state: { ...contract('updates.json')[0], running: '0.1.1', last_check: seconds('2026-01-20') + 300 },
  intake_status: status, documents, questions: [], only_here: null, years: [2025], year, todo, remembered: null, remember: null, answers: [], rules: [],
  settings: { inbox: 'Documents › HARVEST Inbox', inbox_cloud: null, watched: null, paused: false, backup: 'Family stick', empty_inbox: false, code: null },
  coverage: { year: 2025, accounts: [{ account: CHECKING, months: Array(12).fill('covered') }, { account: CARD, months: Array(12).fill('covered') }], missing: [], list_ends: [], said: [] },
  past: { reading: 0, books: [], headings: [], again: [] }, certainty: contract('filing.json').certainty, again_look: { ...contract('again.json').look[0], earlier: [] }, again_waiting: false, app_drawn: null,
  would: { offered: false, same_shop: [], years: [] },
  export_status: { done: 0, of: 0, step: 'idle' },
  export_done: { done: 38, of: 38, step: 'done', result: { year: 2025, number: 1, papers: 38, sheets: 7, open: 2, missing: [], not_read: 4, workbook: 'HARVEST 2025 workbook for the accountant, Jan 20 2026.xlsx', packet: 'HARVEST 2025 ALL papers, keep for yourself, Jan 20 2026.zip' } },
  export_look: { ...contract('export.json').look, year: 2025, reading: 0, changed: [], earlier: [], open: [] },
};
// With PICTURES_DATA=<folder>: what the program's own commands answered for the family (the test family_tests.rs dumps it), in place of the canned answers.
if (process.env.PICTURES_DATA) {
  for (const name of ['year', 'todo', 'coverage', 'documents']) base[name] = JSON.parse(readFileSync(join(process.env.PICTURES_DATA, `${name}.json`), 'utf8'));
  base.years = [base.year.year];
}
const stub = `(() => {
  const answers = ${JSON.stringify(base)};
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main', windowLabel: 'main' } },
    transformCallback: () => 1,
    unregisterCallback: () => {},
    invoke: async (command) => {
      if (command === 'export_status' && window.__exportDone) return structuredClone(answers.export_done);
      if (command in answers) return structuredClone(answers[command]);
      if (!command.startsWith('plugin:')) console.warn('no answer for ' + command);
      return command.startsWith('plugin:') ? 1 : { code: 'fault' };
    },
  };
})()`;

const freePort = () => new Promise((resolve) => {
  const server = createServer();
  server.listen(0, '127.0.0.1', () => {
    const { port } = server.address();
    server.close(() => resolve(port));
  });
});

/** Opens the page in a Chrome that is attached over its debugging port, as the web view of the program is, and takes the pictures. */
export async function standin(dist, out, { takePictures, eyes, Camera }) {
  const server = await serve(dist);
  const port = await freePort();
  const profile = mkdtempSync(join(tmpdir(), 'harvest-pictures-'));
  const chrome = spawn(CHROME, [`--remote-debugging-port=${port}`, `--user-data-dir=${profile}`, '--no-first-run', '--headless=new', 'about:blank'], { stdio: 'ignore' });
  try {
    let browser = null;
    for (let i = 0; i < 80 && !browser; i += 1) browser = await chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => new Promise((r) => setTimeout(() => r(null), 250)));
    const context = browser.contexts()[0];
    const page = context.pages()[0] ?? (await context.newPage());
    page.on('console', (m) => m.type() === 'warning' && console.log(`page: ${m.text()}`));
    page.on('pageerror', (e) => console.log(`page: ${String(e).slice(0, 200)}`));
    await page.clock.setFixedTime(FIXED);
    await context.addInitScript(stub);
    await page.goto(`http://127.0.0.1:${server.port}/index.html`);
    await page.getByRole('navigation', { name: 'Main' }).waitFor();
    const camera = new Camera({ page: eyes(page), out, days: realDays() });
    camera.shown();
    await takePictures(page, camera, { run: false, detail: false, beforeExportDialog: async () => {
      // The page asks for the state of an export when it opens.
      await context.addInitScript('window.__exportDone = true;');
      await page.reload();
      await page.getByRole('navigation', { name: 'Main' }).waitFor();
    } });
    writeFileSync(join(out, 'pictures.json'), `${JSON.stringify(camera.manifest(), null, 2)}\n`);
    for (const p of camera.made) console.log(`picture ${p.file} ${Math.round(p.bytes / 1024)} KB`);
    const faults = camera.faults();
    if (faults.length) {
      console.error(`${faults.length} fault(s) of the pictures:\n${faults.map((f) => `  ${f}`).join('\n')}`);
      process.exitCode = 1;
    }
    await browser.close();
  } finally {
    chrome.kill();
    server.close();
  }
}
