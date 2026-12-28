// The pictures of the installed program, taken on Windows with an invented household (W4-release T9):
//   node app/smoke/pictures.mjs <harvest.exe> <folder of synth --family> <folder for the pictures>
// It installs nothing: `pictures.ps1` does, and sets the clock (see there). It goes through set-up without a picture (the camera
// refuses until Overview shows, and the recovery words are only typed back, never printed), feeds the inbox, answers until
// about 70 percent of the money is sorted, makes a backup and an export, and takes the pictures of `pictures-lib.mjs`.
//   node app/smoke/pictures.mjs --standin <folder of the built page> <folder for the pictures>
// takes the same pictures from the built page with canned answers on a Mac (`pictures-standin.mjs`), as far as that goes.
// All data is invented.
import assert from 'node:assert/strict';
import { execFileSync, spawn, spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readdirSync, readFileSync, statSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:net';
import { join } from 'node:path';
import { setTimeout as sleep } from 'node:timers/promises';
import { chromium } from 'playwright-core';
import { choosePlace, openSettings, press } from './backup.mjs';
import { closeDialog, openExport, runExport, until } from './export.mjs';
import { ALSO, answerFor, Camera, FIXED, nextShop, RULE, SORTED, SPLIT, WINDOW, realDays } from './pictures-lib.mjs';
import { inboxFolder } from './places.mjs';

const OWN = ['https://tauri.localhost', 'https://ipc.localhost'];
const POLICY = ['HKLM\\Software\\Policies\\Microsoft\\Edge\\WebView2\\AdditionalBrowserArguments', '/v', 'harvest.exe'];
const YEAR = '2025';
const SECTION = 'Other shops, the most money first';
const BACKUP = 'C:\\Family stick\\HARVEST Backup';
const settle = () => sleep(800); // a button that stores does nothing in the first 600 ms of its pane

const secrets = [];
const step = (text) => console.log(`ok  ${text}`);

// ---- The page, by the names and roles a person finds things by ----
const rail = (page, name) => page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: new RegExp(`^${name}`) });
const heading = (page, name) => page.getByRole('heading', { level: 1, name }).waitFor();
const button = (page, name) => page.getByRole('button', { name, exact: true });
const queue = (page) => page.getByRole('grid', { name: 'Questions' });
const pane = (page) => page.getByRole('complementary', { name: 'Question' });
const note = (page, text) => page.getByRole('status').filter({ hasText: text }).first();
const shops = (page) => queue(page).locator('tbody', { hasText: SECTION });
const footer = (page) => page.locator('footer.status-bar');

async function go(page, screen) {
  await rail(page, screen).click();
  await heading(page, screen === 'Overview' ? /^Overview/ : screen);
}

const shareOf = async (page) => {
  const bar = page.getByRole('progressbar');
  return (await bar.count()) ? bar.first().evaluate((el) => el.value) : 0;
};

/** The window, as many CSS pixels as asked and twice as many in the file. */
async function size(page, width = WINDOW.width, height = WINDOW.height) {
  const cdp = (page.cdp ??= await page.context().newCDPSession(page));
  await cdp.send('Emulation.setDeviceMetricsOverride', { width, height, deviceScaleFactor: WINDOW.scale, mobile: false });
  await sleep(300);
}

/** What stands in a rectangle of the window: the text nodes and the values of the fields. */
const textIn = (page, rect) =>
  page.evaluate(({ x, y, width, height }) => {
    const inside = (b) => b.width > 0 && b.right > x && b.left < x + width && b.bottom > y && b.top < y + height;
    const seen = [];
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let node = walker.nextNode(); node; node = walker.nextNode()) {
      const parent = node.parentElement;
      if (!node.textContent.trim() || !parent || ['SCRIPT', 'STYLE'].includes(parent.tagName)) continue;
      const style = getComputedStyle(parent);
      if (style.visibility === 'hidden' || style.display === 'none') continue;
      const range = document.createRange();
      range.selectNodeContents(node);
      if ([...range.getClientRects()].some(inside)) seen.push(node.textContent);
    }
    for (const field of document.querySelectorAll('input, textarea, select')) {
      if (inside(field.getBoundingClientRect())) seen.push(field.type === 'password' ? '' : String(field.value ?? ''));
    }
    return seen.join('\n');
  }, rect);

/** What no picture may have on it: a note of the program ("... stored. Undo Dismiss") and the words last typed in the search field. */
async function tidy(page) {
  const dismiss = page.getByRole('status').getByRole('button', { name: 'Dismiss', exact: true });
  for (let turn = 0; turn < 8 && (await dismiss.count()); turn += 1) {
    await dismiss.first().click();
    await sleep(300);
  }
  // The field at the top keeps the words of the last search (the program keeps them in the filters of Transactions and draws the field
  // again from them): `clearWords` empties it as a person does, and every picture is made with it empty, but the payment's own page.
  if (!page.keepWords && (await words(page).isVisible())) assert.equal(await words(page).inputValue(), '', 'the search field is not empty');
  assert.equal(await dismiss.count(), 0, 'a note of the program is on the screen');
}

const words = (page) => page.getByRole('searchbox', { name: /^Search this year/ });

/** Empties the field at the top: select all, delete, Enter (the program then shows Transactions with no words in its filter). */
async function clearWords(page) {
  const field = words(page);
  if ((await field.inputValue()) === '') return;
  await field.click();
  await page.keyboard.press('ControlOrMeta+A');
  await page.keyboard.press('Delete');
  await page.keyboard.press('Enter');
  await until('the search field to be empty', async () => (await words(page).inputValue()) === '', 20);
  await heading(page, 'Transactions');
}

/** Every scrolling part of the window at its top, so that a screen starts with its heading. */
async function toTop(page) {
  await page.evaluate(() => {
    window.scrollTo(0, 0);
    for (const el of document.querySelectorAll('*')) {
      const { overflowY } = getComputedStyle(el);
      if ((overflowY === 'auto' || overflowY === 'scroll') && el.scrollTop) el.scrollTop = 0;
    }
  });
  await sleep(250);
}

/** Text in a rectangle that the program has shortened with "...": a cell, a heading, a button that is too narrow for its words. */
const shortIn = async (page, rect) => {
  await ruler(page);
  return page.evaluate((r) => {
    const out = [];
    for (const el of document.querySelectorAll('*')) {
      const b = el.getBoundingClientRect();
      // A label for a screen reader is a pixel wide and hidden on purpose.
      if (!(b.width > 8 && b.height > 8) || !(b.right > r.x && b.left < r.x + r.width && b.bottom > r.y && b.top < r.y + r.height)) continue;
      const style = getComputedStyle(el);
      const clipped = style.textOverflow === 'ellipsis' || ['hidden', 'clip'].includes(style.overflowX);
      if (clipped && el.children.length === 0 && el.textContent.trim() && window.isCut(el)) out.push(`"${el.textContent.trim().slice(0, 30)}" is shortened`);
    }
    return out;
  }, rect);
};

const CUTTABLE = 'tr, li, button, input, select, textarea, h1, h2, h3, h4, label, th, [role=group]';

/** What stands partly in a rectangle of the window and partly outside it, at the edges asked for (no more than a pixel and a half). */
const cutsIn = (page, rect, edges, within = 'body') =>
  page.evaluate(({ rect: r, edges: wanted, tags, within: root }) => {
    const out = [];
    for (const el of document.querySelector(root)?.querySelectorAll(tags) ?? []) {
      const b = el.getBoundingClientRect();
      if (!(b.width > 0 && b.height > 0) || getComputedStyle(el).visibility === 'hidden') continue;
      if (!(b.right > r.x && b.left < r.x + r.width && b.bottom > r.y && b.top < r.y + r.height)) continue;
      const over = { top: b.top < r.y - 1.5, bottom: b.bottom > r.y + r.height + 1.5, left: b.left < r.x - 1.5, right: b.right > r.x + r.width + 1.5 };
      for (const edge of wanted) {
        if (over[edge]) out.push(`${el.tagName.toLowerCase()} "${(el.innerText || el.value || '').trim().replace(/\s+/g, ' ').slice(0, 30)}" is cut at the ${edge}`);
      }
    }
    return out;
  }, { rect, edges, tags: CUTTABLE, within });

/** The camera's page: what takes a picture of a rectangle, and what reads its words. */
const eyes = (page) => ({
  prepare: () => tidy(page),
  textIn: (clip) => textIn(page, clip),
  cutsIn: (clip, edges, within) => cutsIn(page, clip, edges, within),
  shortIn: (clip) => shortIn(page, clip),
  // Asked of the window itself: the page's own screenshot would not know that its pixels are twice as many.
  shoot: async (file, clip) => {
    await page.evaluate(() => document.activeElement?.blur());
    await sleep(300);
    const cdp = (page.cdp ??= await page.context().newCDPSession(page));
    const { data } = await cdp.send('Page.captureScreenshot', { format: 'png', clip: { ...clip, scale: 1 }, fromSurface: true });
    writeFileSync(file, Buffer.from(data, 'base64'));
  },
});

/** Puts `isCut` into the page: whether a text is wider than the room between the paddings of its box. (`scrollWidth` does not tell: a
 * text that reaches only into the padding is shortened with "…" too.) */
const ruler = (page) =>
  page.evaluate(() => {
    window.isCut = (el) => {
      const s = getComputedStyle(el);
      const was = el.style.textOverflow;
      el.style.textOverflow = 'clip';
      const range = document.createRange();
      range.selectNodeContents(el);
      const text = range.getBoundingClientRect().width;
      el.style.textOverflow = was;
      return el.scrollWidth > el.clientWidth + 1 || text > el.clientWidth - parseFloat(s.paddingLeft) - parseFloat(s.paddingRight) + 0.5;
    };
  });

/** The narrowest window, from this width up, in which no cell of the table of Documents is shortened. */
async function widthForTable(page, from) {
  await ruler(page);
  let last = [];
  for (let width = from; width <= 1240; width += 20) {
    // As low as the picture will be: a window that shows the whole table has no scroll bar, and so 17 px more room.
    await size(page, width, 560);
    await toTop(page);
    last = await page.evaluate(() => [...document.querySelectorAll('table.files thead th, table.files tbody tr:nth-child(-n+5) th, table.files tbody tr:nth-child(-n+5) td, table.files tbody tr:nth-child(-n+5) button')].filter((el) => window.isCut(el) && (getComputedStyle(el).textOverflow === 'ellipsis' || getComputedStyle(el).overflowX !== 'visible')).map((el) => `${el.tagName} ${el.textContent.trim().slice(0, 20)} ${el.scrollWidth}>${el.clientWidth}`));
    if (!last.length) return width;
  }
  throw new Error(`a cell of the table of Documents is shortened in every window up to 1240 wide: ${last.slice(0, 4).join('; ')}`);
}

/** The height of a window of this width that ends under the nth row of the table of Documents, whole, with the bar at its foot. */
async function heightUnderRow(page, width, n) {
  await size(page, width, 1000);
  await toTop(page);
  const row = await page.locator('table.files tbody tr').nth(n - 1).boundingBox();
  const bar = await footer(page).boundingBox();
  return Math.ceil(row.y + row.height + bar.height);
}

/** The window above its status bar: what the bar says of the last backup is the program's own day and is cut off. */
async function aboveBar(page) {
  const bar = await footer(page).boundingBox();
  return { x: 0, y: 0, width: WINDOW.width, height: Math.floor(bar?.y ?? WINDOW.height) };
}

// ---- The program ----
const freePort = () => new Promise((resolve) => {
  const server = createServer();
  server.listen(0, '127.0.0.1', () => {
    const { port } = server.address();
    server.close(() => resolve(port));
  });
});

const powershell = (command) => execFileSync('powershell.exe', ['-NoProfile', '-Command', command], { encoding: 'utf8' }).trim();
const script = (name, ...args) => execFileSync('powershell.exe', ['-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', join(import.meta.dirname, name), ...args], { encoding: 'utf8', timeout: 90_000 });

async function launch(exe) {
  const port = await freePort();
  const flag = `--remote-debugging-port=${port}`;
  // The web view's loader reads this for a program that runs as administrator, and there ignores the variable.
  execFileSync('reg', ['add', ...POLICY, '/d', flag, '/f']);
  const child = spawn(exe, [], { env: { ...process.env, WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: flag }, stdio: 'ignore' });
  const browser = await until('the debugging port', () => chromium.connectOverCDP(`http://127.0.0.1:${port}`).catch(() => null), 90);
  const page = await until('the page', () => browser.contexts()[0].pages().find((p) => p.url().startsWith(OWN[0])), 90);
  page.setDefaultTimeout(60_000);
  spawnSync('reg', ['delete', ...POLICY, '/f']);
  return { child, browser, page };
}

/** Set-up: the sheet is printed (the print window of the system is stood in for) and one pair of its words is typed back. No picture. */
async function setUp(page) {
  await heading(page, 'Welcome to HARVEST');
  await button(page, 'Start').click();
  await heading(page, 'Print your recovery sheet');
  await page.locator('.sheet .words li').first().waitFor();
  const pairs = await page.$$eval('.sheet:not(.sheet-copy) .words li', (lines) => lines.map((line) => line.lastChild.textContent));
  secrets.push(...pairs.flatMap((pair) => pair.split(' ')));
  await page.evaluate(() => { window.print = () => {}; });
  await button(page, 'Print two sheets').click();
  await button(page, 'Go on').click();
  const label = await page.locator('label[for=words]').textContent();
  const ask = ['first', 'second', 'third', 'fourth'].findIndex((n) => label.includes(`The ${n} pair`));
  assert.ok(ask >= 0, 'after a print one pair is asked for');
  try {
    await page.locator('#words').fill(pairs[ask]);
  } catch {
    throw new Error('could not type into the field');
  }
  await button(page, 'Go on').click();
  // Step 3.1 comes first (docs/specs/W5-first-start.md 5.2); no picture is taken of it either.
  await heading(page, 'Use your Google Drive');
  await button(page, 'Not now').click();
  await heading(page, /^Overview, tax year \d{4}$/);
}

async function feed(page, family) {
  const inbox = inboxFolder(powershell);
  await until('the inbox folder', () => existsSync(inbox), 60);
  const files = readdirSync(family).filter((name) => statSync(join(family, name)).isFile());
  for (const name of files) copyFileSync(join(family, name), join(inbox, name));
  await rail(page, 'Documents').click();
  const table = page.getByRole('table', { name: 'Your documents' });
  await until(`${files.length} stored files`, async () => (await table.locator('tbody tr').count()) === files.length, 240);
  await until('the reading to end', async () => (await table.getByText('Waiting', { exact: true }).count()) === 0, 240);
  return files.length;
}

// ---- Answers ----
/** Documents: the list the bank wrote prints no total, so HARVEST asks whether it is whole, and he says it is. */
async function acceptTheList(page) {
  await go(page, 'Documents');
  const more = page.getByRole('button', { name: /^Show all/ });
  if (await more.count()) await more.click();
  const ask = page.locator('li.need', { hasText: 'checking 2025.csv' });
  await ask.getByRole('button', { name: 'Answer', exact: true }).click();
  await ask.getByRole('radio', { name: 'Yes, it is complete: count it' }).check();
  await ask.getByRole('button', { name: 'Save answer', exact: true }).click();
  await until('the question about the list to go', async () => (await page.locator('li.need', { hasText: 'checking 2025.csv' }).count()) === 0, 60);
}

/** Needs review, the section "Your accounts": his accounts, the rental's return, and the payments between his accounts, as he
    answers them. The question about past workbooks stays: it is another screen's. */
async function firstQuestions(page) {
  await go(page, 'Needs review');
  const first = queue(page).locator('tbody').first();
  await first.waitFor();
  for (let turn = 0; turn < 12; turn += 1) {
    const rows = first.getByRole('row');
    const count = await rows.count();
    let found = null;
    for (let i = 1; i < count && !found; i += 1) {
      const name = (await rows.nth(i).getByRole('rowheader').innerText()).trim();
      if (['Your accounts and cards', 'Your rental and its tax return'].includes(name)) found = { i, name };
    }
    if (!found) return;
    await rows.nth(found.i).click();
    await pane(page).getByRole('heading', { level: 2, name: found.name }).waitFor();
    await settle();
    if (found.name === 'Your accounts and cards') {
      const groups = pane(page).getByRole('radiogroup');
      for (let g = 0; g < (await groups.count()); g += 1) await groups.nth(g).getByRole('radio', { name: 'Both' }).check();
      await settle();
      await pane(page).getByRole('button', { name: 'Save', exact: true }).click();
    } else if (found.name === 'Your rental and its tax return') {
      await button(pane(page), 'It goes on my own tax return').click();
    }
    await until(`the question "${found.name}" to go`, async () => (await first.getByRole('row').count()) < count, 60);
  }
  throw new Error('the section "Your accounts" still has questions of the same kind after 12 answers');
}

/** Needs review, the section "Payments that belong together": the top-ups of the app and the payments of the card stand there under
    the words of the payment, and the pane of each asks "Do they pay ...?": he says yes, always (as `Route` of `Belong.tsx` has it). */
const belong = (page) => queue(page).locator('tbody', { hasText: 'Payments that belong together' });
async function routes(page) {
  await go(page, 'Needs review');
  for (let turn = 0; turn < 8; turn += 1) {
    const group = belong(page);
    if (!(await group.count())) return;
    const rows = group.getByRole('row');
    const count = await rows.count();
    if (count < 2) return;
    await rows.nth(1).click();
    await pane(page).getByRole('heading', { level: 2 }).waitFor();
    await settle();
    await button(pane(page), 'Yes, always').click();
    await until('the question about the payments to go', async () => !(await group.count()) || (await group.getByRole('row').count()) < count, 60);
  }
  throw new Error('the section "Payments that belong together" still has questions after 8 answers');
}

/** His past workbook: the year it proposes, then what each of its headings means today (the form of `Headings.tsx`: a heading that
    HARVEST could only pair with another is answered with the category of its own name, or a new one of that name). */
async function pastWorkbooks(page) {
  await go(page, 'Needs review');
  const first = queue(page).locator('tbody').first();
  await first.getByRole('rowheader', { name: 'Your past workbooks' }).click();
  await pane(page).getByRole('heading', { level: 2, name: 'Your past workbooks' }).waitFor();
  await settle();
  await button(pane(page), 'Look at your workbooks').click();
  await heading(page, 'Your past workbooks');
  await settle();
  await page.getByRole('button', { name: /^Save \d+ years?$/ }).click();
  const means = page.locator('select[aria-label$=", today this is"]');
  await means.first().waitFor();
  await settle();
  for (let i = 0; i < (await means.count()); i += 1) {
    const one = means.nth(i);
    if ((await one.inputValue()) !== '') continue;
    const name = (await one.getAttribute('aria-label')).replace(', today this is', '');
    const own = one.locator('option', { hasText: new RegExp(`^${name}$`, 'i') });
    await one.selectOption({ label: (await own.count()) ? (await own.first().innerText()).trim() : `A new category: ${name}` });
  }
  await settle();
  await page.getByRole('button', { name: /^Save \d+ (of \d+ )?categor(y|ies)$/ }).click();
  await page.getByText(/^Saved: what \d+ headings? (means|mean)\./).first().waitFor();
  await page.getByRole('button', { name: /^Back to / }).click();
  await heading(page, 'Needs review');
  await until('the row of the past workbooks to go', async () => !(await first.getByRole('rowheader', { name: 'Your past workbooks' }).count()), 60);
}

const names = async (page) => (await shops(page).getByRole('rowheader').allInnerTexts()).map((t) => t.trim()).filter((t) => t && t !== SECTION);

async function open(page, shop) {
  await queue(page).getByRole('rowheader', { name: shop, exact: true }).click();
  await pane(page).getByRole('heading', { level: 2 }).waitFor();
  await settle();
}

async function chooseCategory(page, answer) {
  const under = pane(page).getByRole('combobox', { name: 'File under' });
  if (!(await under.locator('option', { hasText: answer.category }).count())) {
    await under.selectOption({ label: 'Add a category' });
    await pane(page).getByRole('textbox', { name: 'Name', exact: true }).fill(answer.category);
    await pane(page).getByRole('radio', { name: answer.income ? 'Income' : 'A cost' }).check();
    await settle();
    await pane(page).getByRole('button', { name: 'Add', exact: true }).click();
    await note(page, `New category: ${answer.category}`).waitFor();
  }
  await under.selectOption({ label: answer.category });
  await settle();
}

async function answer(page, shop, how) {
  await open(page, shop);
  if (how.how === 'personal') {
    await pane(page).getByRole('button', { name: 'Personal', exact: true }).click();
  } else if (how.how === 'split') {
    await chooseCategory(page, { category: how.category, income: false });
    await pane(page).getByRole('button', { name: 'Split', exact: true }).click();
    const dialog = page.getByRole('dialog', { name: 'Split between business and personal' });
    await dialog.getByRole('textbox', { name: 'Business share, in percent' }).fill(how.share);
    await dialog.getByRole('textbox', { name: 'Why this share? Your accountant will see it.' }).fill(how.why);
    await dialog.getByRole('combobox', { name: 'Category' }).selectOption({ label: how.category });
    await settle();
    await dialog.getByRole('button', { name: 'Save split' }).click();
  } else {
    await chooseCategory(page, how);
    // With the tick the button says what it does then: it makes a rule.
    if (how.rule) {
      await pane(page).getByRole('checkbox', { name: /Always file this shop this way/ }).check();
      await settle();
    }
    await pane(page).getByRole('button', { name: how.rule ? 'Make this rule' : /^File \d+ payments?$/, exact: how.rule }).click();
  }
  await until(`${shop} to leave the list`, async () => (await queue(page).getByRole('rowheader', { name: shop, exact: true }).count()) === 0, 60);
}

/** The rule and the split first, then the shops with the most money, until about 70 percent of the money is sorted. */
async function sort(page) {
  const done = new Set();
  const must = [RULE, SPLIT.shop, ...ALSO];
  for (;;) {
    const here = await names(page);
    const shop = must.find((m) => here.includes(m) && !done.has(m)) ?? ((await shareOf(page)) >= SORTED.least ? null : nextShop(here, done));
    if (!shop) break;
    await answer(page, shop, answerFor(shop));
    done.add(shop);
  }
  const share = await shareOf(page);
  assert.ok(share >= SORTED.least, `only ${share} percent of the money is sorted, ${done.size} shops answered`);
  assert.ok(share <= 100 && must.every((m) => done.has(m)), 'the rule, the split and the first filing are made');
  return { share, answered: [...done] };
}

// ---- The pictures ----
/** The biggest open shop of the first rows whose payments are all on the card (its account ends 8820), whatever the order of its payments. */
async function cardShop(page) {
  const list = (await names(page)).slice(0, 8);
  for (const shop of list) {
    await open(page, shop);
    const accounts = await pane(page).locator('table tbody tr').allInnerTexts();
    if (accounts.length && accounts.every((a) => /8820/.test(a))) return shop;
  }
  return list[0];
}

/** A payment of the shop, open on its statement: the page is drawn and the mark of the line stands inside it. */
async function detailOfOnePayment(page, camera, bar) {
  await go(page, 'Transactions');
  await page.getByRole('textbox', { name: 'Search', exact: true }).fill('FIELDWAY MARKET');
  const row = page.getByRole('grid').getByRole('row').filter({ has: page.getByRole('rowheader', { name: 'FIELDWAY MARKET' }) }).first();
  await row.click();
  await page.getByRole('complementary', { name: 'Payment details' }).waitFor();
  await page.getByRole('button', { name: 'Open transaction detail' }).click();
  const canvas = page.getByRole('img', { name: /^Page \d+ of / });
  await canvas.waitFor();
  await until('a drawn page', async () => canvas.evaluate((el) => {
    const { data } = el.getContext('2d').getImageData(0, 0, el.width, el.height);
    const seen = new Set();
    for (let i = 0; i < data.length && seen.size < 3; i += 4 * 13) seen.add(`${data[i]},${data[i + 1]},${data[i + 2]}`);
    return seen.size > 1;
  }), 30);
  await page.getByText('This line').first().waitFor();
  await sleep(500);
  // Here the words he searched for may stand in the field at the top; in no other picture.
  page.keepWords = true;
  await camera.shoot('site', 'detail', await bar());
  page.keepWords = false;
  await clearWords(page);
}

/** Everything the pictures need is there. `export` runs the export once; the dialog of it is the last picture. */
export async function takePictures(page, camera, { run = true, detail = true, beforeExportDialog = async () => {} } = {}) {
  await size(page);
  const bar = () => aboveBar(page);
  // A picture of the page starts at the top of its screen, whole at the top; what lies below the window is the screen's own.
  const top = ['top'];
  const all = ['top', 'bottom', 'left', 'right'];

  await go(page, 'Overview');
  await page.getByRole('region', { name: 'Totals to date' }).waitFor();
  await toTop(page);
  await camera.shoot('site', 'overview', await bar(), { edges: top });

  await go(page, 'Documents');
  await page.getByRole('table', { name: 'Your documents' }).waitFor();
  await toTop(page);
  await camera.shoot('site', 'documents', await bar(), { edges: top });

  // The question of the review picture is the biggest shop that is still open: the page stands at its top, with the bar of the share,
  // the first rows and the pane beside them.
  await go(page, 'Needs review');
  const shop = await cardShop(page);
  await open(page, shop);
  await pane(page).getByRole('combobox', { name: 'File under' }).selectOption({ label: 'Supplies' });
  await settle();
  await toTop(page);
  await camera.shoot('site', 'review', await bar(), { edges: top });

  if (detail) await detailOfOnePayment(page, camera, bar);

  // The screen before an export: what an export leaves behind carries the day.
  await openExport(page);
  await toTop(page);
  await camera.shoot('site', 'export', await bar(), { edges: top });

  await openSettings(page);
  await toTop(page);
  await camera.shoot('site', 'settings-backup', await bar(), { edges: top });

  await go(page, 'How it works');
  await toTop(page);
  await camera.shoot('site', 'how-it-works', await bar(), { edges: top });

  // The four of the guide, in its names and cuts (docs/guide/pictures.mjs): each window is so narrow that its words print at 7 points or more.
  // Documents: heading, "Choose files", "Needs you" and five whole rows above the bar at the foot (a sixth would peep out of it).
  await size(page);
  await go(page, 'Documents');
  const wide = await widthForTable(page, 840);
  const tall = await heightUnderRow(page, wide, 5);
  await size(page, wide, tall);
  await toTop(page);
  const above = (await footer(page).boundingBox()).y;
  await camera.shoot('guide', 'documents', { x: 0, y: 0, width: wide, height: tall }, { edges: ['bottom'], limit: { x: 0, y: 0, width: wide, height: above } });

  await size(page);
  await openSettings(page);
  await size(page, 580, 900);
  const backup = page.locator('.panel:has(h2:text-is("Backup"))');
  await backup.first().evaluate((el) => el.scrollIntoView({ block: 'start' }));
  await camera.shoot('guide', 'backup', await backup.first().boundingBox(), { edges: all });

  await size(page);
  await go(page, 'Needs review');
  await open(page, 'FIELDWAY MARKET');
  await pane(page).getByRole('combobox', { name: 'File under' }).selectOption({ label: 'Supplies' });
  await size(page, 622, 900);
  await toTop(page);
  const sheet = await page.locator('.pane').first().boundingBox();
  const last = await page.locator('.pane').getByRole('button', { name: 'Decide later' }).boundingBox();
  // From the top edge of the pane to below its buttons.
  await camera.shoot('guide', 'review', { x: sheet.x, y: sheet.y, width: sheet.width, height: last.y + last.height + 12 - sheet.y }, { edges: all });

  {
    await size(page);
    await beforeExportDialog();
    await go(page, 'Settings');
    await openExport(page);
    if (run) await runExport(page);
    await page.locator('.export-done').waitFor();
    // Both boxes and the buttons, whole: the window is tall enough for all of it.
    await size(page, 420, 1000);
    const box = await page.locator('.export-done').boundingBox();
    await camera.shoot('guide', 'export', box, { edges: all, within: '.export-done' });
    await size(page);
    if (run) await closeDialog(page);
  }
  await size(page);
}

// ---- The run ----
async function main() {
  const [exe, family, out] = process.argv.slice(2);
  assert.ok(exe && family && out, 'usage: pictures.mjs <harvest.exe> <folder of synth --family> <folder for the pictures>');
  // The day the run began, for the check of each picture: pictures.ps1 gives it if it moved the clock.
  const began = process.env.PICTURES_REAL_DAY ? new Date(`${process.env.PICTURES_REAL_DAY}T12:00:00`) : new Date();
  mkdirSync(out, { recursive: true });
  let app = null;
  let camera = null;
  try {
    app = await launch(exe);
    const { page } = app;
    // The clock of the page: `today()` and the age of a backup read it. What the program itself prints (the day a file was
    // added, the last backup, the names of an export) is the clock of the machine, which pictures.ps1 has set.
    await page.clock.setFixedTime(FIXED);
    await setUp(page);
    camera = new Camera({ page: eyes(page), out, days: realDays(began) });
    camera.shown();
    step('set-up done, no picture was taken');
    const files = await feed(page, family);
    step(`${files} files read`);
    await size(page);
    const box = page.getByRole('combobox', { name: 'Tax year' });
    if ((await box.inputValue()) !== YEAR) await box.selectOption(YEAR);
    await acceptTheList(page);
    await firstQuestions(page);
    await routes(page);
    const sorted = await sort(page);
    await pastWorkbooks(page);
    step(`${sorted.answered.length} shops answered, ${sorted.share} percent of the money sorted`);
    await openSettings(page);
    // The system's own window takes only a folder that is there.
    mkdirSync(BACKUP, { recursive: true });
    await choosePlace(page, BACKUP, async () => { console.log(script('choose.ps1', BACKUP).trim()); });
    await press(page, 'Back up now');
    step('a backup is made');
    await takePictures(page, camera);
    const bar = (await footer(page).innerText()).replace(/\s+/g, ' ').trim();
    const manifest = { ...camera.manifest(), sorted, statusBar: bar };
    writeFileSync(join(out, 'pictures.json'), `${JSON.stringify(manifest, null, 2)}\n`);
    for (const p of camera.made) console.log(`picture ${p.file} ${Math.round(p.bytes / 1024)} KB`);
    console.log(`status bar: ${bar}`);
    const faults = camera.faults();
    if (faults.length) {
      console.error(`${faults.length} fault(s) of the pictures:\n${faults.map((f) => `  ${f}`).join('\n')}`);
      process.exitCode = 1;
    }
  } catch (error) {
    let text = String(error?.stack ?? error);
    for (const word of secrets) text = text.replace(new RegExp(`\\b${word}\\b`, 'gi'), '***');
    console.error(text);
    // What stood on the screen, in words: the family is invented, and nothing of set-up is told, where the recovery words stand.
    const open = app?.page && await app.page.getByRole('navigation', { name: 'Main' }).count().catch(() => 0);
    let screen = open ? await app.page.locator('main').innerText({ timeout: 5000 }).catch(() => '') : '';
    for (const word of secrets) screen = screen.replace(new RegExp(`\\b${word}\\b`, 'gi'), '***');
    console.error(`--- the screen then:\n${screen.slice(0, 3000)}`);
    // And as a picture, but only once Overview has shown: nothing of set-up is ever taken.
    if (open && camera?.seen) {
      await eyes(app.page).shoot(join(out, 'failure.png'), { x: 0, y: 0, width: WINDOW.width, height: WINDOW.height }).catch(() => {});
    }
    process.exitCode = 1;
  } finally {
    if (app) {
      spawnSync('taskkill', ['/F', '/PID', String(app.child.pid)]);
      await app.browser.close().catch(() => {});
    }
    spawnSync('reg', ['delete', ...POLICY, '/f']);
  }
}

if (process.argv[2] === '--standin') {
  const { standin } = await import('./pictures-standin.mjs');
  await standin(process.argv[3], process.argv[4], { takePictures, size, eyes, Camera });
} else {
  await main();
  process.exit(process.exitCode ?? 0);
}
