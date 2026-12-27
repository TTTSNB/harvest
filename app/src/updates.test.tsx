// U1 and U2: what he sees of an update, driven by the contract file.
import { act, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import updates from './contract/updates.json';
import { unsaved } from './ipc';
import { backend, opened, quiet, start, state, type Call } from './testing';
import { UPDATE_CODES, UPDATE_TEXT } from './updateMessages';
import type { Updates } from './updateIpc';

const ALL = updates as Updates[];
const IDLE = ALL[0];
const READY = ALL[1];
const NOTE = ALL[ALL.length - 1];
const GOING = ALL[ALL.length - 2];
const with_ = (more: Partial<Updates>): Updates => ({ ...IDLE, ...more });
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);

function app(shown: () => Updates, more: Parameters<typeof opened>[0] = {}) {
  const calls = backend(opened({ update_state: shown, app_drawn: shown, settings: () => new Promise(() => {}), ...more }));
  start();
  return calls;
}
const toSettings = async () => userEvent.click(await screen.findByRole('button', { name: 'Settings' }));
const block = () => screen.findByRole('region', { name: 'Updates' });

describe('the wording', () => {
  it('has a text for every code of the app and no other', () => {
    const source = readFileSync(join(process.cwd(), 'src-tauri', 'src', 'updates.rs'), 'utf8');
    const body = source.match(/pub enum Code \{([\s\S]*?)\n\}/)![1];
    const real = [...body.matchAll(/\b[A-Z][A-Za-z]*\b/g)].map(([n]) => n.replace(/(?<=[a-z])[A-Z]/g, '_$&').toLowerCase());
    expect(Object.keys(UPDATE_CODES).sort()).toEqual(real.sort());
  });

  it('never says sync, hash or format', () => {
    const all = JSON.stringify([UPDATE_CODES, Object.values(UPDATE_TEXT).map((v) => (typeof v === 'function' ? (v as (a: string, b: string) => string)('1', '2') : v))]);
    expect(all).not.toMatch(/\b(sync|synchroni[sz]\w*|hash\w*|format\w*)\b/i);
  });

  it.each(ALL.filter((u) => u.code))('words $code in Settings', async (shown) => {
    app(() => shown);
    await toSettings();
    const calm = shown.code === 'not_installed' || shown.code === 'went_back';
    const panel = await block();
    const text = calm ? panel.querySelector('[role=status]')!.textContent! : within(panel).getByRole('alert').textContent!;
    expect(text).not.toBe('');
    expect(text).not.toMatch(/[{}]/);
  });

  it('puts the version and the reason of the backup in', async () => {
    let shown = with_({ ...READY, code: 'gave_up', state: 'idle' });
    app(() => shown);
    await toSettings();
    expect(within(await block()).getByRole('alert')).toHaveTextContent('HARVEST 0.0.2 could not be installed, twice.');
    shown = with_({ ...READY, code: 'backup_needed', reason: 'backup_full' });
    const panel = await block();
    await waitFor(() => expect(within(panel).getByRole('alert')).toHaveTextContent('HARVEST could not make a backup just now.'), { timeout: 3000 });
  });
});

describe('when nothing is waiting', () => {
  it('says so, shows the version and the last check, and checks when asked', async () => {
    let shown = with_({ last_check: 1_900_000_000 });
    const calls = app(() => shown, { update_check: () => (shown = with_({ state: 'checking' })) });
    expect(await screen.findByText('Updates: none waiting')).toBeInTheDocument();
    await toSettings();
    expect(await block()).toHaveTextContent('You have HARVEST 0.0.1.');
    expect(await block()).toHaveTextContent(/Last checked Mar \d+, 2030/);
    await userEvent.click(within(await block()).getByRole('button', { name: 'Check now' }));
    expect(sent(calls, 'update_check')).toHaveLength(1);
    expect(await block()).toHaveTextContent('Looking for a new version.');
    expect(sent(calls, 'update_install')).toEqual([]);
  });

  it('says when the last check is long ago, and off when updates are off', async () => {
    let shown = with_({ late: true, last_check: 1_900_000_000 });
    app(() => shown);
    expect(await screen.findByText(/^Updates: last checked Mar \d+, 2030/)).toBeInTheDocument();
    shown = with_({ state: 'off' });
    expect(await screen.findByText('Updates: off', undefined, { timeout: 3000 })).toBeInTheDocument();
    await toSettings();
    expect(screen.queryByRole('region', { name: 'Updates' })).not.toBeInTheDocument();
  });

  it('tells the app each time a new screen has been drawn', async () => {
    const calls = app(() => IDLE);
    await waitFor(() => expect(sent(calls, 'app_drawn')).not.toHaveLength(0));
  });
});

describe('when one is ready', () => {
  it('says so on Overview and in the status bar, and takes no focus', async () => {
    let shown = IDLE;
    app(() => shown);
    const settings = await screen.findByRole('button', { name: 'Settings' });
    settings.focus();
    shown = READY;
    const line = await screen.findByRole('button', { name: 'HARVEST 0.0.2 is ready. See what changed.' }, { timeout: 3000 });
    expect(settings).toHaveFocus();
    expect(screen.getByRole('button', { name: 'Update ready' })).toBeInTheDocument();
    await userEvent.click(line);
    expect(await block()).toHaveTextContent('HARVEST 0.0.2, Mar 9, 2031');
  });

  it('shows the notes as text and sends the version shown, once for two clicks', async () => {
    const calls = app(() => READY, { update_install: () => new Promise(() => {}) });
    await userEvent.click(await screen.findByRole('button', { name: 'Update ready' }));
    expect(within(await block()).getByRole('listitem')).toHaveTextContent('Invented note with <b> in it.');
    expect((await block()).querySelector('b')).toBeNull();
    await userEvent.dblClick(within(await block()).getByRole('button', { name: 'Update now' }));
    expect(sent(calls, 'update_install')).toEqual([{ version: '0.0.2', copy_only: false }]);
  });

  it('first says what is not finished', async () => {
    const calls = app(() => READY, { update_install: () => ({ code: 'wrong_state' }) });
    await toSettings();
    let done = () => {};
    act(() => {
      done = unsaved('Settings');
    });
    await userEvent.click(within(await block()).getByRole('button', { name: 'Update now' }));
    expect(await block()).toHaveTextContent('You have not finished Settings. Finish it first, or update now: what you typed will still be there.');
    expect(sent(calls, 'update_install')).toEqual([]);
    await userEvent.click(within(await block()).getByRole('button', { name: 'Update now' }));
    expect(sent(calls, 'update_install')).toHaveLength(1);
    done();
  });

  it('offers the copy when the backup did not work', async () => {
    const calls = app(() => ({ ...READY, code: 'backup_needed', reason: 'backup_full' }), { update_install: () => READY });
    await toSettings();
    await userEvent.click(within(await block()).getByRole('button', { name: 'Use a copy on this PC instead' }));
    expect(sent(calls, 'update_install')).toEqual([{ version: '0.0.2', copy_only: true }]);
  });

  it('shows how far the download is', async () => {
    app(() => ({ ...READY, state: 'downloading', percent: 40 }));
    await toSettings();
    expect(await block()).toHaveTextContent('Downloading: 40%');
    expect(within(await block()).queryByRole('button', { name: 'Update now' })).not.toBeInTheDocument();
  });

  it.each([
    ['backing_up', 'Saving your records first.'],
    ['installing', 'Installing. HARVEST will close and open again by itself. Please wait; do not open it yourself.'],
  ] as const)('shows only that it is installing while %s', async (at, words) => {
    app(() => with_({ state: at }));
    expect(await screen.findByText(words)).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Settings' })).not.toBeInTheDocument();
  });
});

describe('after an update and while it is unproved', () => {
  it('shows what changed above Overview until OK', async () => {
    let shown: Updates = { ...NOTE, back: null };
    const calls = app(() => shown, { update_note_read: () => (shown = IDLE) });
    expect(await screen.findByText('HARVEST was updated to 0.0.1.')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'OK' }));
    expect(sent(calls, 'update_note_read')).toHaveLength(1);
    await waitFor(() => expect(screen.queryByText('HARVEST was updated to 0.0.1.')).not.toBeInTheDocument());
  });

  it.each(['not_installed', 'went_back'] as const)('says %s above Overview', async (code) => {
    app(() => with_({ code }));
    expect(await screen.findByText(UPDATE_CODES[code].replace('{version}', '0.0.1'))).toBeInTheDocument();
  });

  it.each([
    ['problem', state('problem', { code: 'damaged' })],
    ['needs_code', state('needs_code', { code: 'missing', sheet: '1111-1111' })],
  ])('has the block and the way back on the %s screen', async (_, at) => {
    const calls = backend(opened({ app_state: () => at, update_state: () => NOTE, app_drawn: () => NOTE, intake_status: () => quiet(), update_go_back: () => NOTE }));
    start();
    await userEvent.click(within(await block()).getByRole('button', { name: 'Go back to HARVEST 0.0.0' }));
    expect(await block()).toHaveTextContent('Go back to HARVEST 0.0.0? Your records stay as they are.');
    expect(sent(calls, 'update_go_back')).toEqual([]);
    await userEvent.click(within(await block()).getByRole('button', { name: 'No, stay on HARVEST 0.0.1' }));
    await userEvent.click(within(await block()).getByRole('button', { name: 'Go back to HARVEST 0.0.0' }));
    await userEvent.click(within(await block()).getByRole('button', { name: 'Yes, go back to HARVEST 0.0.0' }));
    expect(sent(calls, 'update_go_back')).toHaveLength(1);
    expect((await block()).textContent!.includes('Try this first.')).toBe(at.screen === 'problem');
  });

  it('names the recovery form as unfinished once something is typed', async () => {
    backend(opened({ app_state: () => state('needs_code', { code: 'missing', sheet: '1111-1111' }), update_state: () => READY, app_drawn: () => READY }));
    start();
    await userEvent.type(await screen.findByRole('textbox'), 'abandon');
    await userEvent.click(within(await block()).getByRole('button', { name: 'Update now' }));
    expect(await block()).toHaveTextContent('You have not finished Open your records. Finish it first, or update now: you can type it again after the update.');
  });
});

describe('the words of the review', () => {
  it.each([
    ['backup_none', 'You have not chosen a place for backups yet.', 'status'],
    ['backup_place_missing', 'Your backup folder cannot be reached.', 'alert'],
  ] as const)('words a backup that %s', async (reason, words, role) => {
    app(() => with_({ ...READY, code: 'backup_needed', reason }));
    await toSettings();
    const panel = await block();
    expect([...panel.querySelectorAll(`[role=${role}]`)].map((e) => e.textContent).join()).toContain(words);
    expect(within(panel).getByRole('button', { name: 'Use a copy on this PC instead' })).toBeInTheDocument();
  });

  it('offers no copy after the copy has failed', async () => {
    app(() => with_({ ...READY, code: 'copy_failed' }));
    await toSettings();
    expect(within(await block()).queryByRole('button', { name: 'Use a copy on this PC instead' })).not.toBeInTheDocument();
  });

  it('says where the check is made and who sees what', async () => {
    app(() => IDLE);
    await toSettings();
    expect(await block()).toHaveTextContent('HARVEST asks GitHub when it starts, and once a day');
  });

  it('says that it is going back, not updating', async () => {
    app(() => GOING);
    expect(await screen.findByText('Going back to HARVEST 0.0.0. HARVEST will close and open again by itself. Your records stay as they are.')).toBeInTheDocument();
    expect(screen.queryByText('Updating HARVEST')).not.toBeInTheDocument();
  });

  it.each(['by_hand', 'gave_up'] as const)('says %s on Overview and in the status bar', async (code) => {
    app(() => with_({ ...READY, state: 'idle', code }));
    expect(await screen.findByRole('button', { name: 'Update: ask your helper' })).toBeInTheDocument();
    await userEvent.click(await screen.findByRole('button', { name: 'An update needs the person who looks after HARVEST. See what it says.' }));
    expect(await block()).toBeInTheDocument();
  });

  it('says on Overview that the update he asked for did not happen', async () => {
    let shown = READY;
    app(() => shown, { update_install: () => (shown = { ...READY, code: 'could_not_prepare' }) });
    await toSettings();
    await userEvent.click(within(await block()).getByRole('button', { name: 'Update now' }));
    await userEvent.click(screen.getByRole('button', { name: 'Overview' }));
    expect(await screen.findByRole('button', { name: 'HARVEST was not updated. See why.' })).toBeInTheDocument();
  });
});
