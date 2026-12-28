// F15 to F17 (docs/specs/W5-first-start.md section 9, package 5): step 3 on the page. Every word is a literal string, and the
// app is a stand-in that answers what the five commands of `first.json` answer. Google's own installer, sign-in and phone
// app are first seen when he sets HARVEST up (G4, G5, G6 in docs/measurements/not-yet-seen.md).
import { act, fireEvent, screen, within } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import first from '../../contract/first.json';
import type { Status } from '../../ipc';
import { STATUS, backend, opened, quiet, start, type Call } from '../../testing';

afterEach(() => vi.useRealTimers());

const later = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const page = () => document.body.textContent ?? '';
const title = () => screen.getByRole('heading', { level: 1 }).textContent;
const buttons = () => screen.getAllByRole('button').map((b) => b.textContent);
const REPORT = 'Report a problem';

type Looked = 'missing' | 'not_ready' | 'several' | 'not_recognised' | 'ready' | 'working';
type Used = { result: 'done' } | { result: 'state'; state: Looked } | { result: 'refused'; code: string; about?: string };

/** No backup place set. */
const NONE: Status = STATUS[0];
/** Both places set, the backup in the state `code` says. */
const made = (code: Status['backup']['code'], more: Partial<Status['backup']> = {}): Status =>
  quiet({ backup: { ...quiet().backup, code, at: code === 'backup_good' ? 1_800_000_000 : null, ...more } });

type Rig = { calls: Call[]; world: { status: Status; looks: Looked[]; use: Used[]; step: number } };
/** The app on the way to step 3: what the look says one after the other, what each press comes to, what the status is. */
function rig(world: Partial<Rig['world']> = {}, more: Record<string, (args: Record<string, unknown>) => unknown> = {}): Rig {
  const state: Rig['world'] = { status: NONE, looks: ['ready'], use: [{ result: 'done' }], step: 3, ...world };
  const calls = backend(
    opened({
      first_view: () => ({ step: state.step }),
      first_at: ({ step }) => ({ step }),
      intake_status: () => state.status,
      drive_look: () => (state.looks.length > 1 ? state.looks.shift() : state.looks[0]),
      drive_use: () => (state.use.length > 1 ? state.use.shift() : state.use[0]),
      google_page: () => ({ opened: true }),
      backup_now: () => state.status,
      settings: () => ({ inbox: 'a', watched: null, paused: false, backup: null, empty_inbox: true, code: null }),
      ...more,
    }),
  );
  return { calls, world: state };
}
const count = (calls: Call[], command: string) => calls.filter(([c]) => c === command).length;
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);

async function open(world: Partial<Rig['world']> = {}, more = {}) {
  vi.useFakeTimers({ shouldAdvanceTime: false });
  const r = rig(world, more);
  start();
  await later(50);
  return r;
}
const press = async (name: string) => {
  fireEvent.click(screen.getByRole('button', { name }));
  await later(50);
};

describe('F15: each screen of step 3, with its title, sentence and buttons', () => {
  it('3.1 says who can read which, and has Not now once', async () => {
    await open();
    expect(title()).toBe('Use your Google Drive');
    for (const text of [
      'HARVEST makes two folders in your Google Drive.',
      'HARVEST papers: put statements there, also from your phone, and HARVEST adds them. These files are not locked: whoever can open your Google account can read them.',
      'HARVEST backup: locked copies of your records. They open only with your recovery sheet. They use your Drive storage.',
      'On the phone? Say: step 3.1.',
    ]) expect(page()).toContain(text);
    expect(buttons()).toEqual(['Use my Google Drive', 'Not now', REPORT]);
    expect(screen.getByRole('button', { name: 'Use my Google Drive' })).toHaveClass('primary');
    // The three steps at the side: the third is the current one, the others are done.
    const side = within(screen.getByRole('navigation', { name: 'First steps' }));
    expect(side.getByText('FIRST STEPS')).toBeInTheDocument();
    expect(side.getByText('Welcome').closest('.step-entry')).toHaveTextContent('Done');
    expect(side.getByText('Google Drive').closest('.step-entry')).toHaveAttribute('aria-current', 'step');
  });

  it('3.2 when the app is missing, with the page of Google and Not now', async () => {
    const r = await open({ use: [{ result: 'state', state: 'missing' }], looks: ['missing'] });
    await press('Use my Google Drive');
    expect(title()).toBe('Google Drive is not on this PC yet');
    expect(page()).toContain(
      "Press the button. Google's page opens in your browser. Download Google Drive there, install it and sign in. If Google asks whether to copy other folders of this PC, HARVEST needs none of them. Then come back here: HARVEST goes on by itself.",
    );
    expect(page()).toContain('On the phone? Say: step 3.2.');
    expect(buttons()).toEqual(["Open Google's page", 'Not now', REPORT]);
    await press("Open Google's page");
    expect(count(r.calls, 'google_page')).toBe(1);
    expect(page()).not.toContain('Your browser did not open.');
  });

  it('3.2 says the address when the browser did not open', async () => {
    await open({ use: [{ result: 'state', state: 'missing' }] }, { google_page: () => ({ opened: false }) });
    await press('Use my Google Drive');
    await press("Open Google's page");
    expect(screen.getByRole('alert')).toHaveTextContent('Your browser did not open. Type this address there: support.google.com/drive/answer/10838124');
    expect(buttons()).toEqual(["Open Google's page", 'Not now', REPORT]);
  });

  it('3.3 when the app is there and not ready: after two minutes it offers Settings', async () => {
    await open({ use: [{ result: 'state', state: 'not_ready' }], looks: ['not_ready'] });
    await press('Use my Google Drive');
    expect(title()).toBe('Google Drive is not ready yet');
    expect(page()).toContain('Open Google Drive from the Start menu and sign in, if it asks you to. HARVEST goes on by itself when it is ready.');
    expect(page()).toContain('On the phone? Say: step 3.3.');
    expect(page()).not.toContain('Still waiting?');
    expect(buttons()).toEqual(['Not now', REPORT]);
    await later(119_000);
    expect(page()).not.toContain('Still waiting?');
    await later(2_000);
    expect(page()).toContain('Still waiting? You can choose the folders yourself, or press Not now and do this another day.');
    expect(buttons()).toEqual(['Open Settings', 'Not now', REPORT]);
  });

  it('3.6 makes the folders, then the backup, and after a minute goes on by itself', async () => {
    let finish!: (used: Used) => void;
    const r = await open({}, { drive_use: () => new Promise((resolve) => (finish = resolve)) });
    await press('Use my Google Drive');
    expect(title()).toBe('Setting up your Google Drive');
    expect(page()).toContain('Making the folders.');
    expect(page()).not.toContain('Making the first backup.');
    expect(page()).toContain('On the phone? Say: step 3.6.');
    r.world.status = made('backup_running');
    finish({ result: 'done' });
    await later(1_100);
    expect(title()).toBe('Setting up your Google Drive');
    expect(page()).toContain('Making the first backup.');
    expect(page()).not.toContain('The backup goes on by itself.');
    expect(buttons()).toEqual([REPORT]);
    await later(60_000);
    expect(page()).toContain('The backup goes on by itself.');
    expect(buttons()).toEqual(['Go on', REPORT]);
    await press('Go on');
    expect(sent(r.calls, 'first_at')).toEqual([{ step: 0 }]);
    expect(title()).toBe('Overview, tax year 2031');
  });

  it('3.7 says what is made and what only the phone shows', async () => {
    const r = await open({ status: made('backup_good') });
    expect(title()).toBe('Your Google Drive is set up');
    expect(page()).toContain(
      "Two folders are there: HARVEST papers and HARVEST backup. The first backup is made. Google's app uploads it when you are online. HARVEST cannot see whether it has. Open HARVEST backup on your phone: it should hold a folder.",
    );
    expect(page()).toContain('On the phone? Say: step 3.7.');
    expect(buttons()).toEqual(['Go on', 'Check backup', REPORT]);
    expect(screen.getByRole('button', { name: 'Go on' })).toHaveClass('primary');
    await press('Go on');
    expect(sent(r.calls, 'first_at')).toEqual([{ step: 0 }]);
    expect(title()).toBe('Overview, tax year 2031');
  });

  it('3.7 names the papers folder that was already chosen, and makes only the backup', async () => {
    const watched = { label: 'Documents › Statements', state: 'watching' as const, waiting: 0 };
    const r = await open({ status: { ...NONE, watched }, use: [{ result: 'done' }] });
    await press('Use my Google Drive');
    r.world.status = { ...made('backup_good'), watched };
    await later(1_100);
    expect(title()).toBe('Your Google Drive is set up');
    expect(page()).toContain('HARVEST backup is there, and the first backup is made. HARVEST still reads your papers from Documents › Statements.');
    expect(page()).not.toContain('Two folders are there');
  });

  it.each([
    ['several', 'HARVEST could not tell which folder is your main Google Drive folder, so it made nothing. Press Open Settings. Under Backup, press Choose a place, make a folder called HARVEST backup in your Google Drive and choose it. Under Google Drive folder, press Choose folder and do the same with HARVEST papers.'],
    ['not_recognised', 'HARVEST could not tell which folder is your main Google Drive folder, so it made nothing. Press Open Settings. Under Backup, press Choose a place, make a folder called HARVEST backup in your Google Drive and choose it. Under Google Drive folder, press Choose folder and do the same with HARVEST papers.'],
  ] as const)('3.8 when the look says %s', async (state, sentence) => {
    await open({ use: [{ result: 'state', state }] });
    await press('Use my Google Drive');
    expect(title()).toBe('Google Drive is not set up yet');
    expect(screen.getByRole('alert')).toHaveTextContent(sentence);
    expect(page()).toContain('On the phone? Say: step 3.8.');
    expect(buttons()).toEqual(['Report this', 'Open Settings', 'Try again', 'Not now', REPORT]);
    expect(screen.getByRole('button', { name: 'Open Settings' })).toHaveClass('primary');
  });

  it.each([
    ['drive_name_taken', 'HARVEST papers', 'There is a file called HARVEST papers where the folder should be. Give the file another name, then press Try again.', ['Try again']],
    ['drive_no_folder', undefined, 'Google Drive did not let HARVEST make a folder. Open your Google Drive in Explorer and look whether it opens. Then press Try again.', ['Try again']],
    ['drive_no_answer', undefined, 'Google Drive did not answer. Nothing was set. Press Try again.', ['Try again']],
    ['place_overlap', undefined, 'This folder is already used by HARVEST for something else. Choose another.', ['Try again', 'Open Settings']],
    ['place_unusable', undefined, 'HARVEST cannot use this folder. Choose another.', ['Try again', 'Open Settings']],
    ['disk_full', undefined, 'The disk is full. Free some space; HARVEST then goes on by itself.', ['Try again', 'Open Settings']],
    ['io', undefined, 'HARVEST could not read or write its records. Check that the disk is not full, then try again. Nothing has been deleted.', ['Try again', 'Open Settings']],
  ] as const)('3.8 when the press ends with %s', async (code, about, sentence, extra) => {
    await open({ use: [{ result: 'refused', code, about }] });
    await press('Use my Google Drive');
    expect(title()).toBe('Google Drive is not set up yet');
    expect(screen.getByRole('alert')).toHaveTextContent(sentence);
    expect(buttons()).toEqual(['Report this', ...extra, 'Not now', REPORT]);
  });

  it('3.8 when there is a backup of another sheet: two equal buttons, and the call comes again with anyway', async () => {
    const r = await open({ use: [{ result: 'refused', code: 'drive_other_backup', about: '1111-1111' }] });
    await press('Use my Google Drive');
    expect(title()).toBe('Google Drive is not set up yet');
    expect(screen.getByRole('alert')).toHaveTextContent(
      'There is already a backup here, of sheet 1111-1111. If that is yours, do not go on. Press Back and call the person who looks after HARVEST.',
    );
    expect(buttons()).toEqual(['Report this', 'Back', 'Use it anyway', 'Not now', REPORT]);
    expect(document.querySelector('.primary')).toBeNull();
    r.world.use = [{ result: 'done' }];
    await press('Use it anyway');
    expect(sent(r.calls, 'drive_use')).toEqual([{ anyway: false }, { anyway: true }]);
    expect(title()).toBe('Setting up your Google Drive');
  });

  it('3.8 Back leads to 3.1', async () => {
    await open({ use: [{ result: 'refused', code: 'drive_other_backup', about: '1111-1111' }] });
    await press('Use my Google Drive');
    await press('Back');
    expect(title()).toBe('Use your Google Drive');
  });

  it('3.8 with the folders set: the backup is not, and Try again makes it', async () => {
    const r = await open({ status: made('backup_failed') });
    expect(title()).toBe('The folders are there. The backup is not.');
    expect(screen.getByRole('alert')).toHaveTextContent('The last backup did not work. HARVEST will try again. Earlier backups are still there.');
    expect(buttons()).toEqual(['Report this', 'Try again', 'Not now', REPORT]);
    await press('Try again');
    expect(count(r.calls, 'backup_now')).toBe(1);
    expect(count(r.calls, 'drive_use')).toBe(0);
  });

  it.each([
    ['backup_place_missing', 'The backup folder cannot be reached.'],
    ['backup_full', 'The backup place is full.'],
    ['records_fault', 'The check of the backup found a fault. Please tell the person who looks after HARVEST.'],
    ['documents_missing', 'Everything else is backed up.'],
    ['backup_no_sheet', 'No backup can be made, because your recovery sheet no longer opens these records.'],
  ] as const)('3.8 with the folders set shows the words of %s', async (code, sentence) => {
    await open({ status: made(code) });
    expect(title()).toBe('The folders are there. The backup is not.');
    expect(screen.getByRole('alert')).toHaveTextContent(sentence);
  });

  it('Not now is the one way out: it writes 3 and opens Overview', async () => {
    const r = await open();
    await press('Not now');
    expect(sent(r.calls, 'first_at')).toEqual([{ step: 3 }]);
    expect(title()).toBe('Overview, tax year 2031');
  });

  it('Open Settings writes 3 and opens Settings', async () => {
    const r = await open({ use: [{ result: 'state', state: 'several' }] });
    await press('Use my Google Drive');
    await press('Open Settings');
    expect(sent(r.calls, 'first_at')).toEqual([{ step: 3 }]);
    expect(title()).toBe('Settings');
  });

  it('a first start that is finished goes to Overview and asks nothing of Google', async () => {
    const r = await open({ step: 0 });
    expect(title()).toBe('Overview, tax year 2031');
    expect(count(r.calls, 'drive_look') + count(r.calls, 'drive_use')).toBe(0);
  });

  it('every state of the contract has its screen', async () => {
    const states = (first as unknown[]).filter((a): a is Looked => typeof a === 'string');
    expect(states).toEqual(['missing', 'not_ready', 'several', 'not_recognised', 'ready', 'working']);
    const titles: Record<Looked, string> = {
      missing: 'Google Drive is not on this PC yet',
      not_ready: 'Google Drive is not ready yet',
      several: 'Google Drive is not set up yet',
      not_recognised: 'Google Drive is not set up yet',
      ready: 'Setting up your Google Drive',
      working: 'Setting up your Google Drive',
    };
    for (const state of states) {
      vi.useFakeTimers();
      rig({ use: [{ result: 'state', state }] });
      const view = start();
      await later(50);
      await press('Use my Google Drive');
      expect(title()).toBe(titles[state]);
      view.unmount();
      vi.useRealTimers();
    }
  });
});

describe('answers that do not come', () => {
  it('a press that is lost shows the screen of a failed read', async () => {
    await open({}, { drive_use: () => { throw new Error('lost'); } });
    await press('Use my Google Drive');
    expect(title()).toBe('HARVEST could not open');
  });

  it('a look that is lost is tried again three seconds later', async () => {
    let n = 0;
    const r = await open({ use: [{ result: 'state', state: 'missing' }] }, { drive_look: () => { if (++n === 1) throw new Error('lost'); return 'not_ready'; } });
    await press('Use my Google Drive');
    await later(3_000);
    expect(title()).toBe('Google Drive is not on this PC yet');
    await later(3_000);
    expect(title()).toBe('Google Drive is not ready yet');
    expect(count(r.calls, 'drive_look')).toBe(2);
  });

  it('a page of Google that is lost says the address', async () => {
    await open({ use: [{ result: 'state', state: 'missing' }] }, { google_page: () => { throw new Error('lost'); } });
    await press('Use my Google Drive');
    await press("Open Google's page");
    expect(screen.getByRole('alert')).toHaveTextContent('Type this address there: support.google.com/drive/answer/10838124');
  });

  it('a first_at that is lost shows the screen of a failed read', async () => {
    await open({}, { first_at: () => { throw new Error('lost'); } });
    await press('Not now');
    expect(title()).toBe('HARVEST could not open');
  });

  it('a first_view that is lost leaves the first steps as finished', async () => {
    await open({}, { first_view: () => { throw new Error('lost'); } });
    expect(title()).toBe('Overview, tax year 2031');
  });

  it('Open Settings of 3.3 writes 3 and opens Settings', async () => {
    await open({ use: [{ result: 'state', state: 'not_ready' }], looks: ['not_ready'] });
    await press('Use my Google Drive');
    await later(121_000);
    await press('Open Settings');
    expect(title()).toBe('Settings');
  });
});

describe('F16: one press, and looking only while it is wanted', () => {
  it('without a press nothing is looked at and nothing is made, even when Google is ready', async () => {
    const r = await open({ looks: ['ready'] });
    await later(30_000);
    expect(count(r.calls, 'drive_look') + count(r.calls, 'drive_use')).toBe(0);
    expect(title()).toBe('Use your Google Drive');
  });

  it('one press holds from missing through not ready to ready, and makes once', async () => {
    const r = await open({
      looks: ['missing', 'not_ready', 'not_ready', 'ready'],
      use: [{ result: 'state', state: 'missing' }, { result: 'done' }],
    });
    await press('Use my Google Drive');
    expect(title()).toBe('Google Drive is not on this PC yet');
    await later(3_000);
    expect(title()).toBe('Google Drive is not on this PC yet');
    await later(3_000);
    expect(title()).toBe('Google Drive is not ready yet');
    await later(3_000);
    expect(title()).toBe('Google Drive is not ready yet');
    expect(count(r.calls, 'drive_use')).toBe(1);
    r.world.status = made('backup_running');
    await later(3_000);
    expect(title()).toBe('Setting up your Google Drive');
    expect(sent(r.calls, 'drive_use')).toEqual([{ anyway: false }, { anyway: false }]);
    // It was one press: the button is not on any later screen.
    expect(screen.queryByRole('button', { name: 'Use my Google Drive' })).toBeNull();
    await later(30_000);
    expect(count(r.calls, 'drive_use')).toBe(2);
  });

  it('looks once every three seconds, never a second look while one is out', async () => {
    let answer!: (state: Looked) => void;
    const r = await open({ use: [{ result: 'state', state: 'not_ready' }] }, { drive_look: () => new Promise((resolve) => (answer = resolve)) });
    await press('Use my Google Drive');
    await later(3_000);
    expect(count(r.calls, 'drive_look')).toBe(1);
    await later(20_000);
    expect(count(r.calls, 'drive_look')).toBe(1);
    answer('not_ready');
    await later(3_000);
    expect(count(r.calls, 'drive_look')).toBe(2);
  });

  it('a look that finds Google signed out again after ready goes on waiting', async () => {
    const r = await open({
      looks: ['ready', 'not_ready'],
      use: [{ result: 'state', state: 'missing' }, { result: 'state', state: 'not_ready' }, { result: 'done' }],
    });
    await press('Use my Google Drive');
    await later(3_000);
    expect(title()).toBe('Google Drive is not ready yet');
    expect(count(r.calls, 'drive_use')).toBe(2);
    await later(3_000);
    expect(count(r.calls, 'drive_use')).toBe(2);
    r.world.looks = ['ready'];
    r.world.status = made('backup_running');
    await later(3_000);
    expect(count(r.calls, 'drive_use')).toBe(3);
    expect(title()).toBe('Setting up your Google Drive');
  });

  it('leaving the step ends the looking, and a late answer changes nothing', async () => {
    let answer!: (state: Looked) => void;
    const r = await open({ use: [{ result: 'state', state: 'missing' }] }, { drive_look: () => new Promise((resolve) => (answer = resolve)) });
    await press('Use my Google Drive');
    await later(3_000);
    expect(count(r.calls, 'drive_look')).toBe(1);
    await press('Not now');
    expect(title()).toBe('Overview, tax year 2031');
    answer('ready');
    await later(60_000);
    expect(count(r.calls, 'drive_look')).toBe(1);
    expect(count(r.calls, 'drive_use')).toBe(1);
    expect(title()).toBe('Overview, tax year 2031');
  });

  it('a second press while the first is out is not sent', async () => {
    let finish!: (used: Used) => void;
    const r = await open({}, { drive_use: () => new Promise((resolve) => (finish = resolve)) });
    const button = screen.getByRole('button', { name: 'Use my Google Drive' });
    fireEvent.click(button);
    fireEvent.click(button);
    await later(50);
    expect(count(r.calls, 'drive_use')).toBe(1);
    finish({ result: 'done' });
  });

  it('a wrong_state answer reads where things stand again', async () => {
    const r = await open({ use: [{ result: 'refused', code: 'wrong_state' }] });
    await press('Use my Google Drive');
    r.world.status = made('backup_good');
    await later(1_100);
    expect(title()).toBe('Your Google Drive is set up');
  });
});

describe('F17: 3.7 only for a good backup, and no word of a check before there was one', () => {
  it.each([
    ['backup_none', 'Setting up your Google Drive'],
    ['backup_running', 'Setting up your Google Drive'],
    ['backup_good', 'Your Google Drive is set up'],
    ['backup_failed', 'The folders are there. The backup is not.'],
    ['backup_full', 'The folders are there. The backup is not.'],
  ] as const)('with the places set and the backup %s the title is %s (a restart in step 3)', async (code, expected) => {
    const r = await open({ status: made(code) });
    expect(title()).toBe(expected);
    expect(count(r.calls, 'drive_use')).toBe(0);
    expect(screen.queryByRole('button', { name: 'Use my Google Drive' })).toBeNull();
  });

  it('holds no word of a check before there was one', async () => {
    await open({ status: made('backup_good') });
    expect(page()).not.toMatch(/Checked|Checking/);
  });

  const checkWith = async (checked: { at: number; mended: number; damaged: boolean }) => {
    let finish!: (status: Status) => void;
    const r = await open({ status: made('backup_good') }, { check_backup: () => new Promise((resolve) => (finish = resolve)) });
    await press('Check backup');
    expect(page()).toContain('Checking the backup.');
    expect(screen.getByRole('button', { name: 'Check backup' })).toBeDisabled();
    r.world.status = made('backup_good', { checked });
    finish(r.world.status);
    await later(1_100);
    expect(page()).not.toContain('Checking the backup.');
    return r;
  };
  const WHEN = '[A-Z][a-z]{2} \\d{1,2}, \\d{4} at \\d{1,2}:\\d{2} [AP]M';

  it('says the line of a check that found nothing', async () => {
    await checkWith({ at: 1_800_000_100, mended: 0, damaged: false });
    expect(title()).toBe('Your Google Drive is set up');
    expect(screen.getByText(new RegExp(`^Checked ${WHEN}\\. No fault found\\.$`))).toBeInTheDocument();
  });

  it('says how many documents were copied again', async () => {
    await checkWith({ at: 1_800_000_100, mended: 2, damaged: false });
    expect(screen.getByText(new RegExp(`^Checked ${WHEN}\\. 2 documents were missing or damaged and were copied again\\. The backup is whole\\.$`))).toBeInTheDocument();
  });

  it('says that a newer copy did not open, without the last sentence, and offers Back up now', async () => {
    const r = await checkWith({ at: 1_800_000_100, mended: 0, damaged: true });
    expect(screen.getByText(new RegExp(`^Checked ${WHEN}\\. The newest copy of your records did not open, an earlier one did\\.$`))).toBeInTheDocument();
    expect(page()).not.toContain('Press Back up now, then Check backup again.');
    expect(buttons()).toEqual(['Go on', 'Check backup', 'Back up now', REPORT]);
    await press('Back up now');
    expect(count(r.calls, 'backup_now')).toBe(1);
  });

  it('turns to 3.8 when the check found a fault', async () => {
    let finish!: (status: Status) => void;
    const r = await open({ status: made('backup_good') }, { check_backup: () => new Promise((resolve) => (finish = resolve)) });
    await press('Check backup');
    r.world.status = made('records_fault');
    finish(r.world.status);
    await later(1_100);
    expect(title()).toBe('The folders are there. The backup is not.');
    expect(page()).not.toContain('Checking the backup.');
  });

  it('a check that did not come back leaves 3.7 as it was', async () => {
    const r = await open({ status: made('backup_good') }, { check_backup: () => { throw new Error('lost'); } });
    await press('Check backup');
    await later(1_100);
    expect(title()).toBe('Your Google Drive is set up');
    expect(page()).not.toContain('Checking the backup.');
    expect(count(r.calls, 'check_backup')).toBe(1);
  });
});
