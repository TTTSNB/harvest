// W3-help H4: "Start over" and "Go back" in Settings, every sentence of section 6, driven by the contract file.
import { act, cleanup, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import contract from './contract/again.json';
import settings from './contract/settings.json';
import type { AgainLook } from './ipc';
import { CODES } from './messages';
import { backend, opened, start, state, type Call } from './testing';

const [FULL, BARE, ONLY_OTHER] = contract.look as unknown as AgainLook[];
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);
const block = () => screen.getByRole('region', { name: 'Start over' });
const dialog = () => screen.getByRole('dialog');

afterEach(() => {
  cleanup();
  vi.useRealTimers();
});

async function show(look: AgainLook | { code: string }, more: Parameters<typeof opened>[0] = {}) {
  const calls = backend(opened({ settings: () => settings.settings[1], again_look: () => look, ...more }));
  start();
  await userEvent.click(await screen.findByRole('button', { name: 'Settings' }));
  const region = await screen.findByRole('region', { name: 'Start over' });
  await waitFor(() => expect(within(region).queryByText('HARVEST is reading this.')).not.toBeInTheDocument());
  return calls;
}

describe('the block', () => {
  it('says what it does and offers Start over, after the block Help', async () => {
    await show({ ...FULL, earlier: [] });
    expect(block()).toHaveTextContent('Clear all your answers and begin again. Your files stay, and HARVEST reads them again.');
    expect(within(block()).getByRole('button', { name: 'Start over' })).toBeEnabled();
    const regions = screen.getAllByRole('region').map((r) => r.getAttribute('aria-labelledby'));
    const names = screen.getAllByRole('heading', { level: 2 }).map((h) => h.textContent);
    expect(names.indexOf('Help')).toBeGreaterThan(-1);
    expect(names.indexOf('Start over')).toBe(names.indexOf('Help') + 1);
    expect(regions.length).toBeGreaterThan(3);
  });

  it('lists the records he left, each with its own Go back', async () => {
    const two = { ...FULL, earlier: [FULL.earlier[0], { at: 1_900_086_400, head: 'cd'.repeat(32) }] };
    await show(two);
    expect(block()).toHaveTextContent('Your records from before are kept on this PC:');
    const lines = within(block()).getAllByRole('listitem');
    expect(lines).toHaveLength(2);
    expect(lines[0]).toHaveTextContent(/^As they were on Mar \d+, 2030/);
    expect(within(lines[0]).getByRole('button', { name: /^Go back to the records of / })).toHaveTextContent('Go back to these');
  });

  it('says there is nothing to clear when nothing was answered, and still lists the sets', async () => {
    await show({ ...BARE, backup: undefined, earlier: FULL.earlier });
    expect(block()).toHaveTextContent('You have not answered anything yet, so there is nothing to clear.');
    expect(within(block()).queryByRole('button', { name: 'Start over' })).not.toBeInTheDocument();
    expect(within(block()).getAllByRole('button', { name: /^Go back to the records of / })).toHaveLength(1);
  });

  it('asks for a place for backups first, and reads again once one is chosen', async () => {
    const calls = await show({ ...FULL, backup: 'backup_none' }, { choose_place: () => ({ code: 'nothing_chosen' }) });
    expect(block()).toHaveTextContent('HARVEST makes a backup first. Choose a place for backups, then come back here.');
    expect(within(block()).queryByRole('button', { name: 'Start over' })).not.toBeInTheDocument();
    expect(within(block()).getByRole('button', { name: /^Go back to the records of / })).toBeDisabled();
    const reads = sent(calls, 'again_look').length;
    await userEvent.click(within(block()).getByRole('button', { name: 'Choose a place' }));
    expect(sent(calls, 'choose_place')).toEqual([{ which: 'backup' }]);
    await waitFor(() => expect(sent(calls, 'again_look').length).toBeGreaterThan(reads));
  });

  it('says so when the records could not be read, and tries again', async () => {
    const calls = await show({ code: 'io' });
    expect(block()).toHaveTextContent('HARVEST could not read your records just now.');
    const reads = sent(calls, 'again_look').length;
    await userEvent.click(within(block()).getByRole('button', { name: 'Try again' }));
    await waitFor(() => expect(sent(calls, 'again_look').length).toBeGreaterThan(reads));
  });
});

describe('the dialog "Start over?"', () => {
  async function ask(look: AgainLook = FULL, more: Parameters<typeof opened>[0] = {}) {
    const calls = await show(look, more);
    await userEvent.click(within(block()).getByRole('button', { name: 'Start over' }));
    return calls;
  }

  it('says what goes and what stays in his numbers, and Cancel has the focus', async () => {
    await ask();
    const text = dialog().textContent ?? '';
    expect(text).toContain('This clears all your answers: 412 payments you sorted yourself, 14 rules, 9 categories, what you said about 5 accounts, and your other answers. HARVEST will ask you again.');
    expect(text).toContain('This stays: your 57 stored files, your folders and backups, your recovery sheet, and how sure HARVEST must be before it files by itself. Files in Google Drive are not touched.');
    expect(text).toContain('HARVEST makes a backup first. You can go back later in Settings. A copy of your records stays on this PC, so this does not delete them.');
    expect(text).toContain('3 files you had taken out will be read and counted again.');
    expect(text).toContain('Your accountant may have your workbook of 2025. A new one will show other figures until everything is sorted again.');
    expect(text).toContain('2 stored files are missing. Their payments will be gone until you add those files again.');
    expect(text).toContain('To go on, type CLEAR.');
    expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
  });

  it('leaves out what does not apply, and speaks of one in the singular', async () => {
    await ask({ ...FULL, sorted: 1, rules: 0, categories: 1, accounts: 1, other: 0, files: 1, taken_out: 1, missing: 1, exported: [2024, 2025] });
    const text = dialog().textContent ?? '';
    expect(text).toContain('all your answers: 1 payment you sorted yourself, 1 category, and what you said about 1 account.');
    expect(text).toContain('your 1 stored file,');
    expect(text).toContain('1 file you had taken out will be read and counted again.');
    expect(text).toContain('1 stored file is missing. Its payments will be gone until you add that file again.');
    expect(text).toContain('workbooks of 2024 and 2025.');
    cleanup();
    await ask({ ...FULL, taken_out: 0, missing: 0, exported: [] });
    for (const absent of ['taken out', 'accountant', 'missing']) expect(dialog().textContent).not.toContain(absent);
  });

  it('ends the list with his other answers, and reads well when the four numbers are 0', async () => {
    await ask(ONLY_OTHER);
    const text = dialog().textContent ?? '';
    expect(text).toContain('This clears all your answers: the ones that are not counted here, such as how you answered about your company, a changed amount, shops you joined, or a file you took out. HARVEST will ask you again.');
    expect(text).not.toContain('payments you sorted yourself');
    expect(text).not.toContain('rules');
    expect(text).not.toContain('all your answers: your other answers');
    expect(screen.getByRole('button', { name: 'Make a backup and start over' })).toBeDisabled();
  });

  it('offers Start over when only other answers stand, and says nothing is to clear only when there are none', async () => {
    cleanup();
    await show({ ...ONLY_OTHER, earlier: [] });
    expect(block()).toHaveTextContent('Clear all your answers and begin again.');
    expect(block()).not.toHaveTextContent('You have not answered anything yet');
    expect(within(block()).getByRole('button', { name: 'Start over' })).toBeEnabled();
  });

  it('turns the button on for " Clear " and not for "clea"', async () => {
    await ask();
    const go = screen.getByRole('button', { name: 'Make a backup and start over' });
    const field = screen.getByLabelText('The word CLEAR');
    expect(go).toBeDisabled();
    await userEvent.type(field, 'clea');
    expect(go).toBeDisabled();
    await userEvent.clear(field);
    await userEvent.type(field, ' Clear ');
    expect(go).toBeEnabled();
  });

  it('sends the word, says that a backup is made, and then that HARVEST closes', async () => {
    let answer: (value: unknown) => void = () => {};
    const calls = await ask(FULL, { again_start: () => new Promise((resolve) => (answer = resolve)) });
    await userEvent.type(screen.getByLabelText('The word CLEAR'), 'CLEAR');
    await userEvent.click(screen.getByRole('button', { name: 'Make a backup and start over' }));
    expect(await screen.findByText('Making a backup.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Cancel' })).toBeDisabled();
    answer({ code: 'started' });
    expect(await screen.findByText('HARVEST now closes and opens again by itself. If it is not back after two minutes, open it yourself.')).toBeInTheDocument();
    expect(sent(calls, 'again_start')).toEqual([{ word: 'CLEAR' }]);
  });

  it.each([
    ['backup_place_missing', `${CODES.backup_place_missing} Nothing has changed.`],
    ['backup_full', `${CODES.backup_full} Nothing has changed.`],
    ['backup_failed', `${CODES.backup_failed} Nothing has changed.`],
    ['backup_no_sheet', `${CODES.backup_no_sheet} Nothing has changed.`],
    ['still_busy', 'HARVEST is still reading a file. Try again in a few minutes. Nothing has changed.'],
    ['disk_full', 'There is not enough room on this disk. Nothing has changed.'],
    ['again_not_now', CODES.again_not_now],
    ['again_failed', 'HARVEST could not do this. Your records are as they were.'],
  ])('says %s and changes nothing', async (code, words) => {
    await ask(FULL, { again_start: () => ({ code }) });
    await userEvent.type(screen.getByLabelText('The word CLEAR'), 'clear');
    await userEvent.click(screen.getByRole('button', { name: 'Make a backup and start over' }));
    expect(await within(dialog()).findByRole('alert')).toHaveTextContent(words);
    expect(screen.queryByText(/closes and opens again/)).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Cancel' })).toBeEnabled();
    expect(within(dialog()).getByRole('button', { name: 'Report this' })).toBeInTheDocument();
  });

  it('closes with Cancel and with Escape, and gives the focus back', async () => {
    await ask();
    await userEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    await waitFor(() => expect(within(block()).getByRole('button', { name: 'Start over' })).toHaveFocus());
    await userEvent.click(within(block()).getByRole('button', { name: 'Start over' }));
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });
});

describe('the dialog "Go back to these records?"', () => {
  async function ask(more: Parameters<typeof opened>[0] = {}) {
    const calls = await show(FULL, more);
    await userEvent.click(within(block()).getByRole('button', { name: /^Go back to the records of / }));
    return calls;
  }

  it('says what he gets, needs no word, and sends which set', async () => {
    const calls = await ask({ again_back: () => ({ code: 'started' }) });
    expect(dialog().textContent).toMatch(/^Go back to these records\?HARVEST opens your records as they were on Mar \d+, 2030 at .*\. Files you added since then stay\. The answers you gave since then will not be in them; they are kept as a set of their own\. Half-typed answers are not kept\./);
    expect(screen.queryByLabelText('The word CLEAR')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Cancel' })).toHaveFocus();
    await userEvent.click(screen.getByRole('button', { name: 'Make a backup and go back' }));
    expect(await screen.findByText(/closes and opens again by itself/)).toBeInTheDocument();
    expect(sent(calls, 'again_back')).toEqual([{ head: FULL.earlier[0].head }]);
  });

  it('says that the records are gone, and offers to report it', async () => {
    await ask({ again_back: () => ({ code: 'earlier_gone' }) });
    await userEvent.click(screen.getByRole('button', { name: 'Make a backup and go back' }));
    expect(await within(dialog()).findByRole('alert')).toHaveTextContent(CODES.earlier_gone);
    expect(within(dialog()).getByRole('button', { name: 'Report this' })).toBeInTheDocument();
  });
});

describe('the start and the notices', () => {
  it('says that the records are being put in order until the app answers', async () => {
    let answer: (value: unknown) => void = () => {};
    backend(opened({ app_state: () => new Promise((resolve) => (answer = resolve)), again_waiting: () => true }));
    start();
    expect(await screen.findByText('HARVEST is putting your records in order. This takes about a minute. Please leave it open.')).toBeInTheDocument();
    answer(state('open'));
    expect(await screen.findByRole('button', { name: 'Settings' })).toBeInTheDocument();
    expect(screen.queryByText(/putting your records in order/)).not.toBeInTheDocument();
  });

  it.each([
    ['started_over', 'You have started over. HARVEST is reading your files again. If you change your mind, you can go back in Settings.'],
    ['gone_back', 'Your records from before are open again.'],
    ['again_failed', 'HARVEST could not do this. Your records are as they were.'],
    ['earlier_gone', CODES.earlier_gone],
    ['again_full', 'There is not enough room on this disk. Your records are as they were.'],
  ] as const)('shows the notice %s', async (code, words) => {
    backend(opened({ app_state: () => state('open', { notices: [code] }) }));
    start();
    expect(await screen.findByText(words)).toBeInTheDocument();
  });

  it('says nothing at a normal start, and one calm line after a second without an answer, until the state comes', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let answer: (value: unknown) => void = () => {};
    backend({ app_state: () => new Promise((resolve) => (answer = resolve)) });
    start();
    await act(() => vi.advanceTimersByTimeAsync(900));
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
    await act(() => vi.advanceTimersByTimeAsync(200));
    expect(screen.getByRole('status')).toHaveTextContent('HARVEST is opening your records.');
    await act(async () => answer(state('open')));
    expect(await screen.findByRole('button', { name: 'Settings' })).toBeInTheDocument();
    expect(screen.queryByText('HARVEST is opening your records.')).not.toBeInTheDocument();
  });

  it('says the same beside the grey Try again, after a second, and not before', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let answer: (value: unknown) => void = () => {};
    backend({ app_state: () => state('problem', { code: 'records_held' }), retry: () => new Promise((resolve) => (answer = resolve)) });
    start();
    await act(() => vi.advanceTimersByTimeAsync(100));
    await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
    expect(screen.getByRole('button', { name: 'Try again' })).toBeDisabled();
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
    await act(() => vi.advanceTimersByTimeAsync(1100));
    expect(screen.getByRole('status')).toHaveTextContent('HARVEST is opening your records.');
    await act(async () => answer(state('problem', { code: 'records_held' })));
    expect(screen.queryByRole('status')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Try again' })).toBeEnabled();
  });

  it.each(['again_waits', 'again_room'] as const)('says %s on the problem screen, with Try again', async (code) => {
    backend({ app_state: () => state('problem', { code }), retry: () => state('problem', { code }) });
    start();
    expect(await screen.findByRole('alert')).toHaveTextContent(CODES[code]);
    expect(screen.getByRole('button', { name: 'Try again' })).toBeInTheDocument();
  });
});
