// Takes the pictures of the program for the user guide, from the built page with invented answers:
//   npm --prefix app run build && node docs/guide/shoot.mjs
// The file names are fixed (guide.html names them); pictures of the installed program can take their place.
// Another build folder may be given: node docs/guide/shoot.mjs <folder with index.html>. All data is invented.
import { createReadStream, readFileSync, statSync } from 'node:fs';
import { createServer } from 'node:http';
import { extname, join, normalize, resolve, sep } from 'node:path';
import { chromium } from '../../app/node_modules/playwright-core/index.mjs';

const HERE = import.meta.dirname;
const APP = join(HERE, '..', '..', 'app');
const DIST = resolve(process.argv[2] ?? join(APP, 'dist'));
const OUT = join(HERE, 'pictures');
const NOW = new Date(2026, 0, 20, 10, 15);
const contract = (name) => JSON.parse(readFileSync(join(APP, 'src', 'contract', name), 'utf8'));
const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.woff2': 'font/woff2', '.jpg': 'image/jpeg', '.svg': 'image/svg+xml' };

function serve(root) {
  const server = createServer((request, response) => {
    const file = normalize(join(root, decodeURIComponent(new URL(request.url, 'http://127.0.0.1').pathname)));
    try {
      if (!file.startsWith(root + sep)) throw new Error('outside');
      statSync(file);
    } catch {
      return response.writeHead(404).end();
    }
    response.writeHead(200, { 'content-type': TYPES[extname(file)] ?? 'application/octet-stream' });
    createReadStream(file).pipe(response);
  });
  return new Promise((done) => server.listen(0, '127.0.0.1', () => done({ port: server.address().port, close: () => server.close() })));
}

// ---- The invented household ----
const CHECKING = 'urn:harvest:account/1';
const CARD = 'urn:harvest:account/2';
const category = (n) => `urn:harvest:category/${n}`;
const seconds = (day) => Date.parse(`${day}T15:00:00Z`) / 1000;
let count = 0;
const pay = (date, amount, text, account = CARD) => ({ id: `urn:harvest:txn/${++count}`, date, amount, account, text });
const shop = (text, rows, suggestion = { kind: 'new' }) => ({ charges: rows.map(([day, amount]) => pay(day, amount, text)), suggestion });
const paper = (n, name, code, more = {}) => ({
  id: `urn:harvest:document/${n}`, name, added: seconds('2026-01-18') - n * 60, kind: 'application/pdf', code, period: null, lines: 0, account: null, put_back: false, copy: false, ...more,
});
const documents = [
  paper(1, 'card december.pdf', 'filed', { period: ['2025-12-01', '2025-12-31'], lines: 12, account: CARD, checked: 'balanced' }),
  paper(2, 'card november.pdf', 'filed', { period: ['2025-11-01', '2025-11-30'], lines: 17, account: CARD, checked: 'balanced' }),
  paper(3, 'checking 2025.csv', 'filed', { kind: 'text/csv', period: ['2025-01-01', '2025-12-31'], lines: 214, account: CHECKING, checked: 'running' }),
  paper(4, 'card october.pdf', 'locked'),
  paper(5, 'costs 2024.xlsx', 'past_workbook', { kind: 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet' }),
  paper(6, 'receipt lamp.jpg', 'later', { kind: 'image/jpeg' }),
];
const todo = {
  year: 2025, app_names: [], first: [], also_changed: [],
  suggested: [
    shop('COTTAGE LINENS', [['2025-11-18', '86.20'], ['2025-07-02', '112.75'], ['2025-03-11', '64.10']], { kind: 'usual', used: 'business', category: category(1), times: 5 }),
  ],
  groups: [
    shop('FIELDWAY MARKET', [['2025-12-05', '91.37'], ['2025-10-14', '58.02'], ['2025-08-09', '120.46']]),
    shop('RIVER HARDWARE', [['2025-09-03', '188.40'], ['2025-04-27', '61.90']]),
    shop('SIGNPOST ADS', [['2025-12-12', '44.17'], ['2025-06-12', '44.17']]),
    shop('CITY PARKING', [['2025-12-05', '8.96']]),
  ],
  then: [],
};
const year = {
  year: 2025, places: [{ place: { kind: 'business', id: category(1), name: 'Supplies' }, count: 11, amount: '1193.23' }], you_and_business: '0.00', on_the_way: '0.00',
  open_sum: { count: 11, out: '880.50', into: '0.00' }, income: '18400.00', expenses: '1193.23', exported: null, own_only: { count: 0, out: '0.00', into: '0.00' },
  share: 72, papers: true, sorted: false, open: [],
  categories: [
    { id: category(1), name: 'Supplies', kind: 'expense' }, { id: category(2), name: 'Repairs', kind: 'expense' }, { id: category(3), name: 'Advertising', kind: 'expense' },
    { id: category(4), name: 'Rent received', kind: 'income' },
  ],
  accounts: [{ id: CHECKING, name: 'Checking', ending: '4417', layout: null }, { id: CARD, name: 'Card', ending: '8820', layout: null }],
};
const status = {
  ...contract('intake.json')[0],
  inbox: { label: 'Documents › HARVEST Inbox', state: 'watching', waiting: 0 },
  watched: { label: 'My Drive › HARVEST', state: 'watching', waiting: 0 },
  backup: { label: 'USB stick (E:)', code: 'backup_good', at: seconds('2026-01-20') - 3600, late: false, missing: 0 },
};
const done = {
  done: 38, of: 38, step: 'done',
  result: {
    year: 2025, number: 1, papers: 38, sheets: 7, open: 2, missing: [], not_read: 4,
    workbook: 'HARVEST 2025 workbook for the accountant, Jan 20 2026.xlsx', packet: 'HARVEST 2025 ALL papers, keep for yourself, Jan 20 2026.zip',
  },
};
const base = {
  app_state: { screen: 'open', notices: [], version: '0.1.1', system: 'windows' },
  update_state: { ...contract('updates.json')[0], running: '0.1.1', last_check: seconds('2026-01-20') - 7200 },
  intake_status: status, documents, questions: [], only_here: null, years: [2025], year, todo, remembered: null, remember: null, answers: [], rules: [],
  settings: { inbox: 'Documents › HARVEST Inbox', inbox_cloud: null, watched: 'My Drive › HARVEST', paused: false, backup: 'USB stick (E:)', empty_inbox: false, code: null },
  coverage: { year: 2025, accounts: [{ account: CHECKING, months: Array(12).fill('covered') }, { account: CARD, months: Array.from({ length: 12 }, (_, m) => (m === 9 ? 'gap' : 'covered')) }], missing: [], list_ends: [], said: [] },
  past: { reading: 0, books: [], headings: [], again: [] }, certainty: contract('filing.json').certainty, again_look: { ...contract('again.json').look[0], earlier: [] }, again_waiting: false, app_drawn: null,
  would: { offered: false, same_shop: [], years: [] },
  export_status: { done: 0, of: 0, step: 'idle' },
  export_look: { ...contract('export.json').look, year: 2025, reading: 0, changed: [], earlier: [], open: [] },
};
const script = (answers) => `(() => {
  const answers = ${JSON.stringify(answers)};
  window.__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main', windowLabel: 'main' } },
    transformCallback: () => 1,
    unregisterCallback: () => {},
    invoke: async (command) => {
      if (command in answers) return structuredClone(answers[command]);
      if (!command.startsWith('plugin:')) console.warn('no answer for ' + command);
      return command.startsWith('plugin:') ? 1 : { code: 'fault' };
    },
  };
})()`;

// ---- The pictures ----
const server = await serve(DIST);
const browser = await chromium.launch({ executablePath: '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' });
async function open(more = {}, height = 720) {
  const page = await browser.newPage({ viewport: { width: 1280, height }, deviceScaleFactor: 2 });
  await page.clock.setFixedTime(NOW);
  page.on('console', (m) => m.type() === 'warning' && console.log(`page: ${m.text()}`));
  page.on('pageerror', (e) => console.log(`page: ${String(e).slice(0, 200)}`));
  await page.addInitScript(script({ ...base, ...more }));
  await page.goto(`http://127.0.0.1:${server.port}/index.html`);
  await page.getByRole('navigation', { name: 'Main' }).waitFor();
  return page;
}
const go = async (page, screen) => {
  await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: new RegExp(`^${screen}`) }).click();
  await page.getByRole('heading', { level: 1, name: screen }).waitFor();
};
async function shot(page, name, clip) {
  await page.evaluate(() => document.activeElement?.blur());
  await page.waitForTimeout(500);
  const target = join(OUT, `${name}.png`);
  if (typeof clip === 'string') await page.locator(clip).first().screenshot({ path: target });
  else await page.screenshot({ path: target, clip });
  console.log(`${name}.png`, `${Math.round(statSync(target).size / 1024)} KB`);
  await page.close();
}

try {
  // Each picture is taken in a window so narrow that its words print at 7 points or more. The window has its usual
  // width until the screen stands, because the list and the question change places below 1150.
  const narrow = async (page, width, height = 900) => {
    await page.setViewportSize({ width, height });
    await page.waitForTimeout(300);
  };
  // One whole window, so that he knows the places again.
  let page = await open();
  await go(page, 'Documents');
  await narrow(page, 840, 440);
  await shot(page, 'documents', { x: 0, y: 0, width: 840, height: 440 });

  // The rest are the one part that is spoken of.
  page = await open();
  await go(page, 'Settings');
  await narrow(page, 580);
  await shot(page, 'backup', '.panel:has(h2:text-is("Backup"))');

  page = await open();
  await go(page, 'Needs review');
  await page.getByRole('row', { name: /FIELDWAY MARKET/ }).click();
  await page.getByLabel('File under').selectOption({ label: 'Supplies' });
  await narrow(page, 622);
  // Without the moves above the question and the note below its buttons.
  const pane = await page.locator('.pane').first().boundingBox();
  const head = await page.locator('.pane').getByRole('heading', { name: 'FIELDWAY MARKET' }).boundingBox();
  const last = await page.locator('.pane').getByRole('button', { name: 'Decide later' }).boundingBox();
  await shot(page, 'review', { x: pane.x, y: head.y - 10, width: pane.width, height: last.y + last.height + 12 - head.y + 10 });

  // To the end of "Do not send it as it is.": what follows speaks of a later version.
  page = await open({ export_status: done });
  await go(page, 'Export for accountant');
  await page.getByRole('dialog').waitFor();
  await narrow(page, 420);
  const box = await page.locator('.export-done').boundingBox();
  const note = await page.locator('.export-done .note').first().boundingBox();
  await shot(page, 'export', { x: box.x + 2, y: box.y + 2, width: box.width - 4, height: note.y + note.height - 1 - box.y });
} finally {
  await browser.close();
  server.close();
}
