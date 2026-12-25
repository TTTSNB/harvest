// The number that needs him, the status bar on one line, entries to dismiss, and what comes later.
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import documents from './contract/documents.json';
import settings from './contract/settings.json';
import type { DocumentRow, Settings } from './ipc';
import { STATUS, backend, opened, quiet, start, type Call } from './testing';

const ROWS = documents as unknown as DocumentRow[];
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);
const go = async (name: RegExp | string) => userEvent.click(await screen.findByRole('button', { name }));
const bar = () => screen.getByRole('group', { name: 'Status' });

afterEach(() => {
  Reflect.deleteProperty(HTMLElement.prototype, 'scrollWidth');
  Reflect.deleteProperty(HTMLElement.prototype, 'clientWidth');
});

describe('one number for what needs him', () => {
  it('is the same on the rail and in Needs you, before Documents is opened too', async () => {
    backend(opened({ documents: () => ROWS, intake_status: () => quiet({ not_taken: [{ name: 'a.zip', code: 'archive' }] }) }));
    start();
    // Twelve files that wait for a step from him, and one not taken.
    await go('Documents, 14 need you');
    expect(screen.getByRole('region', { name: /^Needs you/ })).toHaveTextContent('Needs you14');
  });
});

describe('the status bar on one line', () => {
  // As wide as its words: each part takes 300.
  const room = (width: number) => {
    Object.defineProperty(HTMLElement.prototype, 'clientWidth', { configurable: true, get: () => width });
    Object.defineProperty(HTMLElement.prototype, 'scrollWidth', {
      configurable: true,
      get(this: HTMLElement) {
        return [...this.children].filter((c) => !c.classList.contains('away')).reduce((n, c) => n + (c.querySelector('.away') ? 100 : 300), 0);
      },
    });
  };
  const away = () => [...bar().querySelectorAll('.away')].map((e) => e.textContent);

  it.each([
    [2400, []],
    [2000, ['Updates: off']],
    [1700, ['Version 0.0.0', 'Updates: off']],
    [1400, [expect.stringContaining('HARVEST Inbox'), 'Version 0.0.0', 'Updates: off']],
  ])('at %i gives up words in their order', async (width, gone) => {
    room(width);
    backend(opened({ intake_status: () => STATUS[1] }));
    start();
    await screen.findByText(/Adding 390 of 400/);
    expect(away()).toEqual(gone);
    expect(bar()).toHaveAttribute('title', expect.stringContaining('Documents › HARVEST Inbox, watching'));
    expect(bar()).toHaveAttribute('title', expect.stringContaining('Updates: off'));
    expect(bar()).toHaveAttribute('tabindex', '0');
  });
});

describe('an entry without a stored file', () => {
  it('can be dismissed, and is gone', async () => {
    let left = [{ name: 'a.zip', code: 'archive' as const, dismiss: 'a1' }, { name: 'b.gdoc', code: 'google_link' as const, dismiss: 'b2' }];
    const calls = backend(opened({
      intake_status: () => quiet({ not_taken: left }),
      dismiss_dropped: () => {
        left = left.slice(1);
        return quiet({ not_taken: left });
      },
    }));
    start();
    await go(/^Documents/);
    await go('Dismiss a.zip');
    expect(sent(calls, 'dismiss_dropped')).toEqual([{ dismiss: 'a1' }]);
    await vi.waitFor(() => expect(screen.queryByText('a.zip')).not.toBeInTheDocument(), { timeout: 3000 });
    expect(screen.getByText('b.gdoc')).toBeInTheDocument();
  });
});

describe('what comes later for a stored file', () => {
  it.each([
    ['image/jpeg', 'later', 'Nothing to do, if it is a receipt or a photo of a paper: HARVEST keeps it. If it shows a statement, download the statement from your bank and add that.'],
    ['text/csv', 'export', 'Nothing from this file is counted. HARVEST keeps it. If it lists payments you need, report it, so that its kind can be added.'],
    ['text/plain', 'later', 'Nothing to do, if you only want to keep it: HARVEST keeps it. If it holds a statement, download the statement from your bank and add that.'],
    ['application/octet-stream', 'not_readable', 'does not know this kind of file'],
    ['application/octet-stream', 'not_readable', 'Nothing to do, if it is a receipt, a bill or a tax form: HARVEST keeps it. If it is a statement, download it again from your bank and add that.'],
  ] as const)('%s', async (kind, code, text) => {
    backend(opened({ documents: () => [{ ...ROWS[0], kind, code, period: null, lines: 0 }] }));
    start();
    await go(/^Documents/);
    await go(ROWS[0].name);
    expect(screen.getByRole('complementary')).toHaveTextContent(text);
  });
});

describe('Settings', () => {
  const CHOSEN = settings.settings[1] as unknown as Settings;
  const show = async (state: 'watching' | 'paused' | 'drive_waiting' | 'folder_missing', waiting = 0) => {
    backend(opened({
      settings: () => ({ ...CHOSEN, code: null }),
      intake_status: () => quiet({ watched: { label: 'a › b', state, waiting }, backup: { label: 'x', code: 'backup_good', at: 1_900_000_000, late: false, missing: 0 } }),
    }));
    start();
    await go('Settings');
    return screen.findByRole('region', { name: 'Google Drive folder' });
  };

  it.each([
    ['watching', 0, 'Watching for new files.'],
    ['paused', 0, 'Paused. New files are not being added.'],
    ['drive_waiting', 2, 'Waiting for Google Drive to download 2 files.'],
    ['folder_missing', 0, 'HARVEST cannot find this folder.'],
  ] as const)('says %s on the Drive card', async (state, waiting, text) => {
    const card = await show(state, waiting);
    expect(await within(card).findByText(new RegExp(text.replaceAll('.', '\\.')))).toBeInTheDocument();
  });

  it('says when the last backup was once', async () => {
    await show('watching');
    const panel = screen.getByRole('region', { name: 'Backup' });
    await within(panel).findByText(/^Last backup /);
    expect(panel.textContent!.match(/2030/g)).toHaveLength(1);
  });
});
