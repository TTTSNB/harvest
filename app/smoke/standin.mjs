// The built page in a browser on a Mac, with a stand-in for the app's commands, so that what
// `register.mjs` measures can be tried without Windows:
//   npm --prefix app run build && node app/smoke/standin.mjs
// The figures are this Mac's and say nothing of the runner's. All data is invented.
import { chromium } from 'playwright-core';
import { join } from 'node:path';
import { readFileSync } from 'node:fs';
import { sizes } from './fit.mjs';
import { houseScript, measureRegister, within } from './register.mjs';
import { serve } from './serve.mjs';

const contract = (name) => JSON.parse(readFileSync(join(import.meta.dirname, '..', 'src', 'contract', name), 'utf8'));
const YEAR = 2025;

// What the page asks when it opens on records with nothing sorted. Anything else is told to the console.
const answers = {
  app_state: { screen: 'open', notices: [], version: '0.0.0', system: 'windows' },
  update_state: { ...contract('updates.json')[0], state: 'off' },
  app_drawn: { ...contract('updates.json')[0], state: 'off' },
  intake_status: { ...contract('intake.json')[0], backup: { ...contract('intake.json')[0].backup, label: 'Backups › Stick' } },
  documents: [],
  questions: [],
  only_here: null,
  remembered: null,
  remember: null,
  years: [YEAR],
  rules: [],
  answers: [],
  year: {
    year: YEAR, places: [], you_and_business: '0.00', on_the_way: '0.00', open_sum: { count: 0, out: '0.00', into: '0.00' },
    income: '0.00', expenses: '0.00', own_only: { count: 0, out: '0.00', into: '0.00' }, share: null, papers: true, sorted: false, open: [],
    categories: [],
    accounts: Array.from({ length: 8 }, (_, n) => ({ id: `urn:invented:account/${n}`, name: null, ending: String(1000 + n), layout: null })),
  },
  todo: { year: YEAR, app_names: [], first: [], suggested: [], groups: [], then: [], also_changed: [] },
  coverage: {
    year: YEAR, missing: [], list_ends: [], said: [],
    accounts: Array.from({ length: 8 }, (_, n) => ({ account: `urn:invented:account/${n}`, months: Array(12).fill('covered') })),
  },
};

const script = `(() => {
  const answers = ${JSON.stringify(answers)};
  const internals = {
    invoke: (command, args) => {
      // As the app sends it on Windows, for the one answer the invented house takes the place of.
      if (command === 'transactions') return fetch('http://ipc.localhost/transactions', { method: 'POST', body: JSON.stringify(args) }).then((r) => r.json());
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

const server = await serve(join(import.meta.dirname, '..', 'dist'));
const browser = await chromium.launch({ channel: 'chrome' });
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 720 } });
  page.on('console', (message) => message.type() === 'warning' && console.log(`page: ${message.text()}`));
  await page.addInitScript(script);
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
} finally {
  await browser.close();
  server.close();
}
