// U1 to U4: the screens, driven by the contract files the real types wrote.
import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import errors from './contract/errors.json';
import setup from './contract/setup.json';
import { CODES } from './messages';
import type { AppState, Code, Refusal } from './ipc';
import { STATES, WORDS, backend, opened, start, state, type Call } from './testing';

const RAIL = [
  ['RECORDS', ['Overview', 'Documents', 'Needs review', 'Transactions']],
  ['YEAR END', ['Tax forms', 'Reports', 'Export for accountant']],
  ['APPLICATION', ['Settings', 'How it works']],
] as const;
const SEASONS: Record<string, string> = {
  Overview: 'Autumn', Documents: 'Spring', 'Needs review': 'Summer', Transactions: 'Summer',
  'Tax forms': 'Winter', Reports: 'Winter', 'Export for accountant': 'Autumn', Settings: 'Winter', 'How it works': 'Winter',
};
const CODE_TEXT: Partial<Record<Code, RegExp>> = {
  missing: /Windows no longer has the key to these records\. Your recovery sheet will open them\./,
  mismatch: /The key stored in Windows does not fit these records\./,
  unavailable: /Windows did not give HARVEST its key\. Try again first\./,
  busy: /HARVEST is already open, perhaps under another sign-in\./,
  newer: /These records were saved by a newer HARVEST\./,
  damaged: /The records file is damaged, so HARVEST has left it as it is\./,
  no_key_possible: /These records cannot be opened on this PC\./,
  io: /HARVEST could not read or write its records\./,
  sheet_wrong: /That does not match\. Compare your paper with the words on the screen\./,
  code_count: /The code is eight words, letters only\./,
  code_word: /Word 3 is not one HARVEST uses\. Check its spelling\./,
  code_checksum: /One of the words is not right\./,
  wrong_code: /This sheet does not open these records\. Check that its number is 1111-1111\./,
  store_unavailable: /Windows could not save the key\. Try again\. Your sheet is still good\./,
  wrong_state: /This step is already done\./,
  sheet_damaged: /Your recovery sheet can no longer open these records\./,
  key_not_saved: /HARVEST will ask for the sheet next time\./,
  records_held: /HARVEST cannot open your records right now, because another program is using a file\. Wait a moment, then press Try again\. If this is still so after you restart the PC, tell the person who looks after HARVEST\./,
  records_gone: /HARVEST cannot find its records file, but your stored documents are here\./,
  restored_live: /Your records were still here and are open again/,
  restored_missing: /Your records are back\. Some documents were not in the backup\./,
  records_fault: /Your records are back, but one check failed\./,
  restored_unread: /Some documents could not be read just now\./,
};

const page = () => document.body.textContent ?? '';
const heading = (name: string | RegExp) => screen.findByRole('heading', { level: 1, name });
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);
const shows = (words: string[]) => words.every((w) => page().toLowerCase().includes(w));

const FIRST_RUN = { app_state: () => state('first_run'), setup_begin: () => setup };

describe('U1: each state shows its screen', () => {
  it('has a state of every kind to show', () => {
    expect(new Set(STATES.map((s) => s.screen))).toEqual(new Set(['first_run', 'needs_code', 'open', 'problem']));
    expect(STATES.length).toBeGreaterThanOrEqual(12);
  });

  it.each(STATES.map((s, i) => [`${i} ${s.screen} ${s.code ?? ''} ${s.system}`, s] as const))('%s', async (_, s: AppState) => {
    backend(opened({ app_state: () => s, setup_begin: () => setup }));
    start();
    const names = {
      first_run: 'Print your recovery sheet',
      needs_code: 'Open your records',
      open: 'Overview, tax year 2031',
      problem: 'HARVEST could not open',
    };
    await heading(names[s.screen]);
    const mac = (text: RegExp) => (s.system === 'macos' ? new RegExp(text.source.replace('Windows', 'macOS').replace('this PC', 'this Mac')) : text);
    for (const code of [...(s.code ? [s.code] : []), ...s.notices]) expect(page()).toMatch(mac(CODE_TEXT[code]!));
    if (s.screen === 'needs_code') expect(page()).toContain('1111-1111');
    if (s.screen !== 'open') expect(screen.queryByRole('navigation', { name: 'Main' })).not.toBeInTheDocument();
  });

  it('offers Try again first when the store did not answer', async () => {
    backend({ app_state: () => state('needs_code', { code: 'unavailable', sheet: '1111-1111' }) });
    start();
    await heading('Open your records');
    const names = screen.getAllByRole('button').map((b) => b.textContent);
    expect(names).toEqual(['Try again', 'Open my records']);
  });

  it('lists the rail groups and names in order, with the season of each screen', async () => {
    backend(opened({ settings: () => ({ inbox: 'a', watched: null, paused: false, backup: null, empty_inbox: true, code: null }) }));
    start();
    await heading('Overview, tax year 2031');
    const rail = screen.getByRole('navigation', { name: 'Main' });
    const groups = within(rail).getAllByRole('group');
    expect(groups.map((g) => [g.getAttribute('aria-label'), within(g).getAllByRole('button').map((b) => b.textContent)])).toEqual(RAIL);
    for (const name of RAIL.flatMap(([, names]) => [...names]).reverse()) {
      await userEvent.click(within(rail).getByRole('button', { name }));
      const title = await heading(name === 'Overview' ? 'Overview, tax year 2031' : name);
      expect(title).toHaveFocus();
      expect(within(rail).getByRole('button', { name })).toHaveAttribute('aria-current', 'page');
      expect(screen.getByRole('img', { name: `${SEASONS[name]}, from The Seasons by Alphonse Mucha, 1896` })).toBeInTheDocument();
      const ready = ['Overview', 'Documents', 'Needs review', 'Settings', 'How it works', 'Transactions', 'Export for accountant'].includes(name);
      expect(within(screen.getByRole('main')).queryByText('This screen is not ready yet.') !== null).toBe(!ready && name !== 'Tax forms' && name !== 'Reports');
    }
  });

  // Since W3 6c the year and the search work; with nothing recorded the list holds this year.
  it('offers this year and the search, and says that Overview has no figure to show', async () => {
    backend(opened({ app_state: () => state('open', { version: '9.8.7' }) }));
    start();
    await heading('Overview, tax year 2031');
    for (const control of [screen.getByRole('searchbox'), screen.getByRole('combobox', { name: 'Tax year' })]) {
      expect(control).toBeEnabled();
    }
    expect(within(screen.getByRole('combobox', { name: 'Tax year' })).getAllByRole('option').map((o) => o.textContent)).toEqual(['2031']);
    for (const text of ['Records encrypted on this PC', 'Version 9.8.7', 'Updates: off']) {
      expect(page()).toContain(text);
    }
    // With no answer from the records Overview shows no figure, and says so (W3 task 13).
    await waitFor(() => expect(page()).toContain('HARVEST cannot show this right now.'));
    expect(screen.getAllByText('Comes with a later update')).toHaveLength(1);
  });
});

describe('U2: codes, wording and wrong answers', () => {
  it('words every code in the contract files of the shell', () => {
    const inContract = new Set<string>([
      ...STATES.flatMap((s) => [...(s.code ? [s.code] : []), ...s.notices]),
      ...(errors as Refusal[]).map((e) => e.code),
    ]);
    expect(inContract.size).toBe(23);
    for (const code of inContract) expect(Object.keys(CODES)).toContain(code);
  });

  it('ends every problem text with what was kept', () => {
    const problems = STATES.filter((s) => s.screen === 'problem').map((s) => s.code!);
    expect(problems).toHaveLength(7);
    for (const code of problems) expect(CODES[code]).toMatch(/Nothing has been deleted\.$/);
  });

  const forSetup = (errors as Refusal[]).filter((e) => !['wrong_code', 'wrong_state'].includes(e.code));
  it.each(forSetup.map((e) => [e.code, e] as const))('keeps the set-up form after %s', async (_, refusal) => {
    backend({ ...FIRST_RUN, setup_finish: () => refusal });
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'Continue' }));
    const field = screen.getByLabelText('Type all eight words from your paper');
    await userEvent.type(field, 'zebra zoo');
    await userEvent.click(screen.getByRole('button', { name: 'Finish and open Overview' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(CODE_TEXT[refusal.code]!);
    expect(screen.getByLabelText('Type all eight words from your paper')).toHaveValue('zebra zoo');
  });

  const forRecovery = (errors as Refusal[]).filter((e) => e.code.startsWith('code_') || e.code === 'wrong_code');
  it.each(forRecovery.map((e) => [e.code, e] as const))('keeps the recovery form after %s', async (_, refusal) => {
    const calls = backend({ app_state: () => state('needs_code', { code: 'missing', sheet: '1111-1111' }), recover: () => refusal });
    start();
    await userEvent.type(await screen.findByLabelText('Type the eight words from your sheet'), 'zebra zoo');
    await userEvent.click(screen.getByRole('button', { name: 'Open my records' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(CODE_TEXT[refusal.code]!);
    expect(screen.getByLabelText('Type the eight words from your sheet')).toHaveValue('zebra zoo');
    expect(sent(calls, 'recover')).toEqual([{ typed: 'zebra zoo' }]);
  });

  it('asks where things stand when a step is already done', async () => {
    let done = false;
    backend({
      ...FIRST_RUN,
      app_state: () => state(done ? 'open' : 'first_run'),
      setup_finish: () => {
        done = true;
        return { code: 'wrong_state' };
      },
    });
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'Continue' }));
    await userEvent.click(screen.getByRole('button', { name: 'Finish and open Overview' }));
    await heading('Overview, tax year 2031');
  });

  it('shows the problem screen when a step answers with one, and Try again leaves it', async () => {
    const calls = backend({ ...FIRST_RUN, setup_finish: () => state('problem', { code: 'io' }), retry: () => state('first_run') });
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'Continue' }));
    await userEvent.click(screen.getByRole('button', { name: 'Finish and open Overview' }));
    await heading('HARVEST could not open');
    await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
    await heading('Print your recovery sheet');
    expect(sent(calls, 'retry')).toHaveLength(1);
  });

  it('leaves Try again usable when the call itself fails', async () => {
    const calls = backend({
      app_state: () => state('problem', { code: 'busy' }),
      retry: () => {
        throw new Error('gone');
      },
    });
    start();
    await heading('HARVEST could not open');
    await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
    await waitFor(() => expect(page()).toMatch(CODE_TEXT.io!));
    expect(screen.getByRole('button', { name: 'Try again' })).toBeEnabled();
    expect(sent(calls, 'retry')).toHaveLength(1);
  });

  it('says Mac on a Mac', async () => {
    backend({ app_state: () => state('open', { system: 'macos' }) });
    start();
    await heading('Overview, tax year 2031');
    expect(page()).toContain('Records encrypted on this Mac');
    expect(page()).not.toMatch(/Windows|this PC/);
  });
});

describe('U3: the words stay where they belong', () => {
  it('shows one code in strict mode', async () => {
    let n = 0;
    const lists = [WORDS, ['zebra', 'zero', 'zone', 'zoo', 'wolf', 'wood', 'wool', 'word']];
    backend({ app_state: () => state('first_run'), setup_begin: () => ({ ...setup, words: lists[Math.min(n++, 1)] }) });
    start();
    await screen.findByRole('button', { name: 'Continue' });
    await waitFor(() => expect(n).toBe(2));
    await waitFor(() => expect(shows(lists[1])).toBe(true));
    expect(shows(['abandon'])).toBe(false);
    expect(screen.getAllByRole('listitem').filter((li) => li.closest('.words'))).toHaveLength(4);
  });

  it('shows the sheet: title, words, number, date and the warning', async () => {
    backend(FIRST_RUN);
    start();
    await screen.findByRole('button', { name: 'Continue' });
    for (const pair of ['abandon amount', 'liar amount', 'expire adjust', 'cage coach']) expect(page()).toContain(pair);
    expect(page()).toContain('1111-1111');
    expect(page()).toContain('made Mar 9, 2031');
    expect(page()).toContain('Only this sheet will work. Destroy any earlier one. Do not save it as a file on this PC.');
    expect(screen.queryByRole('button', { name: /copy/i })).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^(skip|back)/i })).not.toBeInTheDocument();
    expect(page()).not.toMatch(/Step \d|of 5/);
  });

  it('removes the words on success and never stores them', async () => {
    const stored = vi.spyOn(Storage.prototype, 'setItem');
    backend({ ...FIRST_RUN, setup_finish: () => state('open') });
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'Continue' }));
    await userEvent.type(screen.getByLabelText('Type all eight words from your paper'), WORDS.join(' '));
    await userEvent.click(screen.getByRole('button', { name: 'Finish and open Overview' }));
    await heading('Overview, tax year 2031');
    for (const word of ['abandon', 'liar', 'expire', 'cage', 'coach']) expect(document.body.innerHTML.toLowerCase()).not.toContain(word);
    expect(stored).not.toHaveBeenCalled();
    expect(localStorage.length + sessionStorage.length).toBe(0);
  });

  const quiet = (field: HTMLElement) => {
    expect(field).toHaveAttribute('spellcheck', 'false');
    expect(field).toHaveAttribute('autocomplete', 'off');
    expect(field).toHaveAttribute('autocorrect', 'off');
    expect(field).toHaveAttribute('autocapitalize', 'off');
  };
  it('looks again only once the typed words have left the page, which lifts the capture protection', async () => {
    const onPage: number[] = [];
    let done = false;
    backend({
      app_state: () => {
        onPage.push(document.querySelectorAll('#words').length);
        return state(done ? 'open' : 'needs_code', done ? {} : { code: 'missing', sheet: '1111-1111' });
      },
      recover: () => {
        done = true;
        return state('open');
      },
    });
    start();
    const field = await screen.findByLabelText('Type the eight words from your sheet');
    const before = onPage.length;
    fireEvent.change(field, { target: { value: WORDS.join(' ') } });
    fireEvent.click(screen.getByRole('button', { name: 'Open my records' }));
    await waitFor(() => expect(onPage.length).toBe(before + 1));
    expect(onPage[before]).toBe(0);
  });

  it('marks both recovery fields as not to be checked or remembered', async () => {
    backend(FIRST_RUN);
    const first = start();
    await userEvent.click(await screen.findByRole('button', { name: 'Continue' }));
    quiet(screen.getByRole('textbox'));
    first.unmount();
    backend({ app_state: () => state('needs_code', { code: 'missing', sheet: '1111-1111' }) });
    start();
    await heading('Open your records');
    quiet(screen.getByRole('textbox'));
  });

  it('cancels the context menu', async () => {
    backend(FIRST_RUN);
    start();
    await screen.findByRole('button', { name: 'Continue' });
    expect(fireEvent.contextMenu(screen.getByRole('button', { name: 'Continue' }))).toBe(false);
  });

  it('puts no invented figure on Overview', async () => {
    backend({ app_state: () => state('open', { version: '9.8.7' }) });
    start();
    await heading('Overview, tax year 2031');
    // The heading stands before the records have answered, the steps after.
    expect((await screen.findAllByText(/^[1-4]$/)).map((e) => e.textContent)).toEqual(['1', '2', '3', '4']);
    const clone = document.body.cloneNode(true) as HTMLElement;
    clone.querySelectorAll('.step-number').forEach((e) => e.remove());
    // The tax year, the year the panels were painted, and the version.
    expect((clone.textContent ?? '').replaceAll('2031', '').replaceAll('1896', '').replaceAll('9.8.7', '')).not.toMatch(/\d/);
  });
});

describe('U4: typing the sheet back', () => {
  it('asks for all eight words when nothing was printed', async () => {
    const calls = backend({ ...FIRST_RUN, setup_finish: () => ({ code: 'sheet_wrong' }) });
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'Continue' }));
    expect(shows(['liar', 'expire'])).toBe(false);
    await userEvent.type(screen.getByLabelText('Type all eight words from your paper'), 'one two{Enter}');
    await screen.findByRole('alert');
    expect(sent(calls, 'setup_finish')).toEqual([{ typed: 'one two', printed: false }]);
  });

  it.each([[1, 'first'], [2, 'second'], [3, 'third'], [4, 'fourth']])('asks for pair %i after a print', async (ask, ordinal) => {
    const print = vi.fn();
    window.print = print;
    const calls = backend({ app_state: () => state('first_run'), setup_begin: () => ({ ...setup, ask }), setup_finish: () => state('open') });
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'Print recovery sheet' }));
    expect(print).toHaveBeenCalledTimes(1);
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }));
    await userEvent.type(screen.getByLabelText(`To confirm you have the printed sheet, type the ${ordinal} pair`), 'liar amount');
    await userEvent.click(screen.getByRole('button', { name: 'Finish and open Overview' }));
    await heading('Overview, tax year 2031');
    expect(sent(calls, 'setup_finish')).toEqual([{ typed: 'liar amount', printed: true }]);
  });

  it('shows the same words again and keeps what was typed', async () => {
    backend(FIRST_RUN);
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'Continue' }));
    await userEvent.type(screen.getByRole('textbox'), 'abandon am');
    await userEvent.click(screen.getByRole('button', { name: 'Show the words again' }));
    for (const pair of ['abandon amount', 'liar amount', 'expire adjust', 'cage coach']) expect(page()).toContain(pair);
    await userEvent.click(screen.getByRole('button', { name: 'Continue' }));
    expect(screen.getByRole('textbox')).toHaveValue('abandon am');
  });
});
