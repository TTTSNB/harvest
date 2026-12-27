// U1: the status bar, the number on the rail, and how often the app is asked.
import { act, screen, waitFor } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { STATUS, backend, opened, quiet, start, state, type Call } from './testing';

const page = () => document.body.textContent ?? '';
const bar = () => screen.getByRole('group', { name: 'Status' }).textContent ?? '';
const count = (calls: Call[], command: string) => calls.filter(([c]) => c === command).length;
const see = (visibility: 'visible' | 'hidden') => {
  vi.spyOn(document, 'visibilityState', 'get').mockReturnValue(visibility);
  document.dispatchEvent(new Event('visibilitychange'));
};
const later = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));

afterEach(() => vi.useRealTimers());

describe('the status bar', () => {
  it('says where the folders and the backup stand, and how far it is', async () => {
    backend(opened({ intake_status: () => STATUS[1] }));
    start();
    await screen.findByText(/Adding 390 of 400/);
    expect(bar()).toContain('Inbox folder: Documents › HARVEST Inbox, watching');
    expect(bar()).toContain('Google Drive: waiting for 2 files');
    expect(bar()).toMatch(/Last backup: Mar \d+, 2030 at \d+:\d\d [AP]M/);
  });

  it('says so when there is nothing yet', async () => {
    backend(opened({ intake_status: () => STATUS[0] }));
    start();
    await screen.findByText(/Last backup: none yet/);
    expect(bar()).not.toContain('Google Drive');
    expect(bar()).not.toMatch(/Adding|Reading/);
  });

  it.each([
    ['all stored, some still to read', quiet({ found: 400, stored: 400, read: 37, to_read: 363 }), 'Reading 37 of 400'],
    ['workbooks being read', quiet({ found: 400, stored: 400, read: 37, to_read: 363, workbooks: 2 }), 'Reading your workbooks'],
    ['a paused Drive folder', quiet({ watched: { label: 'My Drive › HARVEST', state: 'paused', waiting: 0 } }), 'Google Drive: paused'],
    ['a lost inbox', quiet({ inbox: { label: 'a › b', state: 'folder_missing', waiting: 0 } }), 'Inbox folder: a › b, not found'],
    ['a folder that cannot be reached', quiet({ backup: { ...STATUS[0].backup, label: 'x', code: 'backup_place_missing' } }), 'Backup folder not reachable'],
    ['a backup running', quiet({ backup: { ...STATUS[0].backup, label: 'x', code: 'backup_running' } }), 'Making a backup'],
    ['a full disk', quiet({ pause: 'disk_full' }), 'Stopped: the disk is full'],
  ])('shows %s', async (_, status, text) => {
    backend(opened({ intake_status: () => status }));
    start();
    await screen.findByText(new RegExp(text));
  });
});

describe('the number on the rail', () => {
  it('counts the questions beside Documents', async () => {
    const ask = (n: number) => ({ id: `urn:harvest:document/${n}`, code: 'replaces', name: `invented ${n}.pdf`, other: null, ending: null, files: 1, accounts: null, lines: null });
    backend(opened({ intake_status: () => quiet({ questions: 3 }), questions: () => [1, 2, 3].map(ask) }));
    start();
    expect(await screen.findByRole('button', { name: 'Documents, 3 need you' })).toHaveTextContent('Documents3');
  });
});

describe('asking how things stand', () => {
  it('asks once a second, only while the window is visible', async () => {
    vi.useFakeTimers();
    const calls = backend(opened());
    start();
    await later(50);
    const first = count(calls, 'intake_status');
    expect(first).toBe(1);
    await later(3000);
    expect(count(calls, 'intake_status')).toBe(4);
    see('hidden');
    await later(5000);
    expect(count(calls, 'intake_status')).toBe(4);
    see('visible');
    await later(50);
    expect(count(calls, 'intake_status')).toBe(5);
  });

  it('never has two requests under way', async () => {
    vi.useFakeTimers();
    let answer!: (value: unknown) => void;
    const calls = backend(opened({ intake_status: () => new Promise((resolve) => (answer = resolve)) }));
    start();
    await later(5000);
    expect(count(calls, 'intake_status')).toBe(1);
    answer(quiet());
    await later(1000);
    expect(count(calls, 'intake_status')).toBe(2);
  });

  it('keeps focus and the screen when the numbers change', async () => {
    let n = 0;
    backend(opened({ intake_status: () => quiet({ found: 400, stored: (n += 1), adding: true }) }));
    start();
    // Opening a screen moves focus to its heading, once. Only then does he move it.
    await waitFor(() => expect(screen.getByRole('heading', { level: 1 })).toHaveFocus());
    const documents = screen.getByRole('button', { name: 'Documents' });
    documents.focus();
    await screen.findByText(/Adding 2 of 400/, undefined, { timeout: 3000 });
    expect(documents).toHaveFocus();
  });

  it('shows the problem screen when the records can no longer be written', async () => {
    let broken = false;
    backend(opened({
      app_state: () => (broken ? state('problem', { code: 'io' }) : state('open')),
      intake_status: () => {
        broken = true;
        return quiet({ pause: 'io' });
      },
    }));
    start();
    await screen.findByRole('heading', { name: 'HARVEST could not open' });
  });

  it('adds files from the top bar and shows Documents', async () => {
    const calls = backend(opened({ add_files: () => ({ code: 'started' }) }));
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'Add documents' }));
    await screen.findByRole('heading', { level: 1, name: 'Documents' });
    expect(count(calls, 'add_files')).toBe(1);
    expect(page()).not.toContain('This screen is not ready yet.Documents');
  });
});
