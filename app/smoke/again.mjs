// The first step of task H3 of docs/specs/W3-help.md (section 4.2): `request_restart` in the installed app,
// ten times. "Start over" and "Go back" close HARVEST and open it again by itself, so the one thing that
// must be known before anyone trusts it is that the installed program comes back every time, with one
// process only, and that the single-instance name and the records' lock are let go each time.
//
// Only Windows can say: run it on the installed TEST build (`--features test-updates`, the one `update.mjs`
// installs), which is the only one that carries the probe (`worker::again::probe`). The probe reads
// `restart-probe.txt` in the records folder (how many restarts are still to be made), notes each start in
// `restart-probe.log`, and asks to be restarted until none is left.
//
// `walk.mjs` calls it, once the app is installed and closed:
//
//     import { restartTen } from './again.mjs';
//     await restartTen({ records, launch, attach, until, count, step });
//
// - `records`: the test build's records folder, `%LOCALAPPDATA%\HARVEST Records (test)`.
// - `launch()`: starts harvest.exe with the debugging port and returns what `attach()` returns (as in update.mjs).
// - `attach()`: `{ browser, page }` of the window that is open now.
// - `until(what, check, seconds)`: waits for `check()` to answer something true (as in update.mjs).
// - `count()`: how many harvest.exe processes run (a number).
// - `step(text)`: says that a step went well.
import assert from 'node:assert/strict';
import { existsSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const lines = (file) => (existsSync(file) ? readFileSync(file, 'utf8').split('\n').filter(Boolean).length : 0);

export async function restartTen({ records, launch, attach, until, count, step, times = 10 }) {
  const asked = join(records, 'restart-probe.txt');
  const log = join(records, 'restart-probe.log');
  rmSync(log, { force: true });
  writeFileSync(asked, String(times));
  await launch();
  for (let start = 1; start <= times + 1; start += 1) {
    // Each start comes within a minute and a half of the one before, and is the only one there is.
    await until(`start ${start} of ${times + 1}`, () => lines(log) >= start, 90);
    await until(`one harvest.exe after start ${start}`, () => count() === 1, 30);
  }
  await until('the probe to finish', () => !existsSync(asked), 30);
  assert.equal(lines(log), times + 1, 'one start for each restart, and the first');
  // The last start is a whole program: its window is there and the records open.
  const { browser, page } = await attach();
  await page.getByRole('heading', { level: 1 }).first().waitFor();
  await browser.close().catch(() => {});
  step(`request_restart ${times} times: the program came back each time`);
}
