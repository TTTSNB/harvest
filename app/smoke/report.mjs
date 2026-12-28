// E16 (docs/specs/W3-help.md section 10, task H6): "Report a problem" in the installed app. A stand-in program is
// registered for `mailto:` for this user (and taken away afterwards, also on failure, with whatever was there before
// put back); "Open my email program" must start it with a link whose text is exactly the one the dialog shows, and
// nothing of the invented family may be in that text. The page's part is also tried on a Mac by `standin.mjs`.
// A build without a help address (the ordinary build) shows no address and no "Open my email program": the step then
// looks for that, and the job gives its build an invented address so that the other half is looked at too.
// All data is invented.
// His own mail program is first seen when he sends a report (G8 in docs/measurements/not-yet-seen.md).
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { openSettings } from './backup.mjs';
import { until } from './export.mjs';
import { howItWorks } from './help.mjs';

const dialogOf = (page) => page.getByRole('dialog', { name: 'Report a problem' });

/** What the dialog shows, once its text is there: the head lines, the field, and which buttons stand in it. */
export async function dialogLook(page) {
  const dialog = dialogOf(page);
  const field = dialog.getByRole('textbox', { name: 'The email', exact: true });
  await until('the text of the report', async () => (await field.inputValue().catch(() => '')) !== '', 30);
  const head = await dialog.locator('dl.report-head').count();
  return {
    text: await field.inputValue(),
    to: head ? (await dialog.locator('dl.report-head div').filter({ hasText: /^To/ }).locator('dd').innerText()).trim() : null,
    subject: head ? (await dialog.locator('dl.report-head div').filter({ hasText: /^Subject/ }).locator('dd').innerText()).trim() : null,
    buttons: (await dialog.getByRole('button').allInnerTexts()).map((b) => b.trim()),
    lead: (await dialog.locator('p').first().innerText()).trim(),
  };
}

/** Opens the dialog from Settings, "Help". */
export async function openReport(page) {
  await page.getByRole('region', { name: 'Help', exact: true }).getByRole('button', { name: 'Report a problem', exact: true }).click();
  await dialogOf(page).waitFor();
  return dialogLook(page);
}

export async function closeReport(page) {
  await dialogOf(page).getByRole('button', { name: 'Close', exact: true }).click();
  await dialogOf(page).waitFor({ state: 'detached' });
}

/** The link as the mail program is given it: the address, the subject and the text, new lines as the two bytes. */
export function readLink(url) {
  const match = /^mailto:([^?]*)\?subject=([^&]*)&body=(.*)$/s.exec(url.trim());
  assert.ok(match, 'the link is not a mailto: with a subject and a body');
  const [, address, subject, body] = match;
  assert.ok(!/[^A-Za-z0-9\-._~%]/.test(subject + body), 'the link holds a sign that is not percent-encoded');
  return { address, subject: decodeURIComponent(subject), text: decodeURIComponent(body).replace(/\r\n/g, '\n') };
}

/**
 * What of the invented family must not stand in the text: file names, the shops and the amounts of its payments.
 * Returns the faults, never the words themselves.
 */
export function leaks(text, { names, shops, amounts }) {
  const low = text.toLowerCase();
  const found = [];
  for (const name of names) if (name.length >= 4 && low.includes(name.toLowerCase())) found.push('a file name');
  for (const shop of shops) if (shop.length >= 4 && low.includes(shop.toLowerCase())) found.push('a shop');
  for (const amount of amounts) if (new RegExp(`(?<![\\d.,])${amount.replace(/[.]/g, '\\.')}(?!\\d)`).test(text)) found.push('an amount');
  return [...new Set(found)];
}

const invoke = (page, command, args = {}) => page.evaluate(([c, a]) => window.__TAURI_INTERNALS__.invoke(c, a), [command, args]);

/** The invented family as the app holds it now, for `leaks`. */
export async function family(page) {
  const names = new Set();
  const shops = new Set();
  const amounts = new Set();
  for (const { name } of await invoke(page, 'documents')) {
    names.add(name);
    names.add(name.replace(/\.[^.]*$/, ''));
  }
  const years = await invoke(page, 'years');
  for (const year of Array.isArray(years) ? years : []) {
    const rows = await invoke(page, 'transactions', { year });
    for (const { text, payee, amount } of Array.isArray(rows) ? rows : []) {
      if (text) shops.add(text);
      if (payee) shops.add(payee);
      if (/\d\.\d\d$/.test(amount ?? '')) amounts.add(amount.replace(/^[^\d]*/, '').replace(/,/g, ''));
    }
  }
  return { names: [...names], shops: [...shops], amounts: [...amounts] };
}

/** Takes the stand-in away and puts back what was there; also called when a run has failed. */
export const KEEP = join(tmpdir(), 'harvest-smoke-mailto.reg');
export function mailtoBack(script) {
  return script('mailto.ps1', 'restore', '-Keep', KEEP).trim();
}

export async function helpSteps(env) {
  const { launch, close, soft, script, startSorting, powershell } = env;
  const folder = join(tmpdir(), 'harvest-smoke-mail');
  const keep = KEEP;
  const address = process.env.HARVEST_HELP_ADDRESS || null;
  rmSync(folder, { recursive: true, force: true });
  mkdirSync(folder, { recursive: true });
  let page = null;
  await soft('E16', 'the report: Open my email program starts the stand-in with the text the dialog shows, and nothing of the invented family is in it', async () => {
    ({ page } = await launch());
    await startSorting(page);
    await openSettings(page);
    const known = await family(page);
    assert.ok(known.names.length > 20 && known.shops.length > 0 && known.amounts.length > 0, 'the app holds too little of the family to look for it');
    const shown = await openReport(page);
    const leaked = leaks(shown.text, known);
    assert.deepEqual(leaked, [], `the text of the report holds ${leaked.join(', ')} of the invented family`);
    if (!address) {
      // The ordinary build: no address, so the text is only to be copied.
      assert.equal(shown.to, null, 'a build without an address names one');
      assert.ok(!shown.buttons.includes('Open my email program'), 'a build without an address can open a mail program');
      assert.ok(shown.buttons.includes('Copy the text'), 'there is no Copy the text');
      assert.match(shown.lead, /has no address to send it to/);
      await closeReport(page);
      return `this build has no help address: the dialog has no To, no "Open my email program", and Copy the text; ${shown.text.split('\n').length} lines, none of the family`;
    }
    assert.equal(shown.to, address, 'the dialog names another address than the job gave this build');
    assert.ok(shown.buttons.includes('Open my email program'), 'there is no Open my email program');
    const stand = `"${process.execPath}" "${join(import.meta.dirname, 'mail.mjs')}" "${folder}" "%1"`;
    let said;
    try {
      said = script('mailto.ps1', 'register', '-Program', stand, '-Keep', keep).trim();
    } catch (error) {
      throw new Error(`the stand-in could not be registered for mailto: ${String(error.stdout ?? error.message).trim().split('\n')[0]}`);
    }
    // First the stand-in by itself: Windows is asked to open a link of this test's own, so that a fault of the
    // registration is told from one of HARVEST. Then what is registered, for the failure to say.
    const taken = () => readdirSync(folder).find((name) => name.startsWith('link-'));
    script('mailto.ps1', 'probe');
    const probed = await until('the stand-in to get the probe', taken, 20).then(() => true, () => false);
    const registered = script('mailto.ps1', 'look').trim().replace(/\r?\n/g, ' | ');
    // A window of Windows that asked which program to use is not left standing in front of the app.
    powershell('Stop-Process -Name OpenWith -Force -ErrorAction SilentlyContinue');
    for (const name of readdirSync(folder)) rmSync(join(folder, name), { force: true });
    try {
      await dialogOf(page).getByRole('button', { name: 'Open my email program', exact: true }).click();
      if (!probed) {
        // This Windows starts no registered program for a mailto: link before a person has chosen one in its settings,
        // and that choice is not forged. So nothing is said of the link here: it is tried by hand (W4-release section 5),
        // and its text is held by the tests of report.rs. What is still tried: the click is answered in the dialog.
        await dialogOf(page).getByText(/Your email program should be open now\.|Windows found no email program/).waitFor({ timeout: 10_000 });
        return 'NOT TESTED HERE: what reaches a mail program (this Windows did not hand over a link that the test opened by itself). Tested: none of the family is in the text, the address is right, and the dialog answers the click';
      }
      const file = await until('the stand-in to get the link', taken, 60).catch(async (error) => {
        // Three things are told: what the page said (it says "opened" when Windows took the link, "no email program" when
        // it did not), whether the registration stood without HARVEST, and which windows of Windows are open
        // (the "how do you want to open this" window has no title of its own). No page content is in any of it.
        const page_said = (await dialogOf(page).locator('.report-said').innerText().catch(() => '')).trim() || '(nothing)';
        const windows = powershell("(Get-Process | Where-Object MainWindowTitle | ForEach-Object { $_.ProcessName + ': ' + $_.MainWindowTitle }) -join '; '");
        throw new Error(`${error.message}; the page said "${page_said}"; the stand-in did get a link that this test opened by itself (so the fault is HARVEST's or the link's); registered: ${registered}; windows open: ${windows}`);
      });
      const link = readLink(readFileSync(join(folder, file), 'utf8'));
      assert.equal(link.address, address, 'the link goes to another address than the dialog names');
      assert.equal(link.subject, shown.subject, 'the subject of the link is not the one the dialog shows');
      assert.equal(link.text, shown.text.replace(/\r\n/g, '\n'), 'the text of the link is not the text of the dialog');
      assert.deepEqual(leaks(link.text, known), [], 'the text that reached the program holds something of the family');
      await dialogOf(page).getByText('Your email program should be open now.').waitFor();
      return `the stand-in got a link to the dialog's address with its subject and exactly its ${link.text.split('\n').length} lines; none of ${known.names.length} file names, ${known.shops.length} shops or ${known.amounts.length} amounts is in it (${said})`;
    } finally {
      await closeReport(page).catch(() => {});
    }
  });
  // Whatever happened above: the stand-in goes, and what was there comes back.
  let put = 'not tried';
  try {
    if (existsSync(`${keep}.state`)) put = mailtoBack(script);
    else put = 'nothing was registered';
  } catch (error) {
    put = `COULD NOT PUT BACK: ${String(error.stdout ?? error.message).trim().split('\n')[0]}`;
    await soft('E16-back', 'what was registered for mailto: before is there again', async () => { throw new Error(put); });
  }
  console.log(`ok  E16 the stand-in for mailto: ${put}`);
  rmSync(folder, { recursive: true, force: true });
  await soft('E18', '"How it works" at 1024 by 700: nothing cut off, no sideways scroll, every question opens', async () => {
    if (!env.app()) {
      ({ page } = await launch());
      await startSorting(page);
    }
    return howItWorks(env.app().page);
  });
  if (env.app()) await close();
}
