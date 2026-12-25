// The page "Export for accountant" (W3-export A9), drawn from the contract of the export commands.
// Every value is invented.
import { act, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import contract from './contract/export.json';
import type { ExportStatus, ExportView } from './exportIpc';
import { EXPORT_WORDS } from './messages';
import { backend, opened, start, type Call } from './testing';

// The year the app is on in tests (testing.tsx).
const YEAR = 2031;
const READING: ExportView = { ...(contract.look as ExportView), year: YEAR };
const LOOK: ExportView = { ...READING, reading: 0 };
const [IDLE, PAPERS, DONE, FULL, PLACE, STOPPED] = contract.status as ExportStatus[];
const [STARTED, MOVED, SYNCED, OVERLAP] = contract.started;
const WORKBOOK: ExportStatus = { done: 0, of: 0, step: 'workbook' };
const CHECKING: ExportStatus = { done: 57, of: 57, step: 'checking' };
const NOTHING: ExportView = { ...LOOK, open: [], unsorted: { count: 0, into: 0, out: 0 }, changed: [], reading: 0 };

afterEach(() => vi.useRealTimers());

type Handlers = Parameters<typeof opened>[0];
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const region = (name: string | RegExp) => screen.getByRole('region', { name });

/** The page of this year's export, with these answers; the clock runs by itself, a second at a time. */
async function show(look: unknown, more: Handlers = {}) {
  vi.useFakeTimers({ shouldAdvanceTime: true });
  const calls = backend(opened({ export_look: () => look, ...more }));
  start();
  await userEvent.click(await screen.findByRole('button', { name: 'Export for accountant' }));
  await screen.findByRole('heading', { level: 1, name: 'Export for accountant' });
  return calls;
}
const seconds = (n = 1) => act(() => vi.advanceTimersByTimeAsync(n * 1000));
/** Answers `before` until `step()` is called, then `later` one after another, the last for ever. A page
    asks twice at a start, so what it is asked for by itself is changed by what he does, not by counting. */
function staged<T>(before: T, later: T[]) {
  let on = false;
  let i = 0;
  return { step: () => void (on = true), answer: () => (on ? later[Math.min(i++, later.length - 1)] : before) };
}
/** Answers one after another, the last one for ever. */
const one = <T,>(answers: T[]) => () => (answers.length > 1 ? answers.shift()! : answers[0]);

describe('what he reads before the click', () => {
  it('has the title, the last export, what changed and one button', async () => {
    await show(LOOK);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Export for accountant');
    expect(await screen.findByText('Last export: Feb 20, 2026.')).toBeInTheDocument();
    expect(screen.getByText('Since the export of Feb 20, 2026:')).toBeInTheDocument();
    expect(screen.getByText('Supplies was $1,210.00 (14 payments), is $1,250.00 (15).')).toBeInTheDocument();
    expect(button('Export 2031 for accountant')).toBeEnabled();
  });

  it('draws the workbook from the sheets and the packet from the counts', async () => {
    await show(LOOK);
    const workbook = await screen.findByRole('region', { name: '1. Workbook' });
    const row = within(workbook).getByRole('row', { name: /Supplies/ });
    expect(within(row).getAllByRole('cell').map((c) => c.textContent)).toEqual(['Costs', '15', '$1,250.00']);
    expect(within(workbook).getAllByRole('columnheader').map((c) => c.textContent)).toEqual(['Sheet', 'What it holds', 'Rows', 'Total']);
    const papers = region('2. Papers');
    for (const [name, count] of [['Statements', 12], ['Not counted', 2], ['Not read by HARVEST', 23], ['Your personal statements', 3], ['Left out', 1]] as const) {
      expect(within(papers).getByText(name).parentElement).toHaveTextContent(`${name}${count}`);
    }
    expect(papers).toHaveTextContent('up to 50 MB');
  });

  it('says what is still open, each line with its way to the screen', async () => {
    await show(LOOK);
    const open = await screen.findByRole('region', { name: 'Still open' });
    expect(open).toHaveTextContent('You can export now. Your accountant will see this list on the first sheet.');
    expect(within(open).getByText('Card 8820: no statement for Aug 1 to Aug 31, 2025.')).toBeInTheDocument();
    // The unsorted payments are said once, in the strip, with their sums and the way to them.
    expect(within(open).queryByText(/payments are not sorted/)).not.toBeInTheDocument();
    expect(within(open).queryByRole('button', { name: 'Open Needs review' })).not.toBeInTheDocument();
    const strip = screen.getByRole('group', { name: 'Export for accountant' });
    expect(within(strip).getByText('$8,210.00 paid out, $310.00 received. They are in no total.')).toBeInTheDocument();
    await userEvent.click(within(strip).getByRole('button', { name: 'Open Needs review' }));
    expect(await screen.findByRole('heading', { level: 1, name: 'Needs review' })).toBeInTheDocument();
  });

  it('leads a line about an account to Documents', async () => {
    await show(LOOK);
    await userEvent.click(await screen.findByRole('button', { name: 'Open Documents' }));
    expect(await screen.findByRole('heading', { level: 1, name: 'Documents' })).toBeInTheDocument();
  });

  it('leads the other lines to their screens, and a line of nothing nowhere', async () => {
    const lines = ['year', 'pending', 'documents', 'nothing'].map((about) => ({ about, ids: [], says: `Line about ${about}.` })) as ExportView['open'];
    await show({ ...LOOK, open: lines });
    const open = await screen.findByRole('region', { name: 'Still open' });
    expect(within(open).getAllByRole('button').map((b) => b.textContent)).toEqual(['Open Overview', 'Open Transactions', 'Open Documents']);
    expect(screen.getByRole('group', { name: 'Export for accountant' })).not.toHaveTextContent('in no total');
    await userEvent.click(within(open).getByRole('button', { name: 'Open Transactions' }));
    expect(await screen.findByRole('heading', { level: 1, name: 'Transactions' })).toBeInTheDocument();
  });

  it('says plainly that nothing is open', async () => {
    await show(NOTHING);
    const open = await screen.findByRole('region', { name: 'Still open' });
    expect(open).toHaveTextContent('Nothing is open for the accounts HARVEST knows of.');
    expect(open).not.toHaveTextContent('You can export now.');
    expect(screen.queryByRole('checkbox')).not.toBeInTheDocument();
    expect(screen.queryByText(/payments are not sorted\. Your accountant/)).not.toBeInTheDocument();
  });

  it('puts the unsorted payments and the tick before the button, and the button before the options', async () => {
    await show(LOOK);
    const sentence = await screen.findByText('142 payments are not sorted. Your accountant will get a list of them, with day, shop and amount.');
    const tick = screen.getByRole('checkbox', { name: 'Send only their number and sum' });
    expect(tick).not.toBeChecked();
    const go = button('Export 2031 for accountant');
    const options = region('Options');
    const before = (a: Element, b: Element) => expect(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    before(sentence, tick);
    before(tick, go);
    before(go, options);
    before(go, region('Still open'));
  });

  it('says one payment in the singular', async () => {
    await show({ ...LOOK, unsorted: { count: 1, into: 0, out: 1200 } });
    expect(await screen.findByText('1 payment is not sorted. Your accountant will get a list of it, with day, shop and amount.')).toBeInTheDocument();
  });

  it('says what is saved where, and what the layout is', async () => {
    const calls = await show(LOOK, { choose_place: () => ({ code: 'nothing_chosen' }) });
    const options = await screen.findByRole('region', { name: 'Options' });
    expect(options).toHaveTextContent('Saved on this PC');
    expect(options).toHaveTextContent('Documents › HARVEST Exports');
    expect(options).toHaveTextContent("In HARVEST's own layout. The layout of your earlier workbook comes with a later update.");
    expect(options).toHaveTextContent('A packet made for sending comes with a later update.');
    await userEvent.click(within(options).getByRole('button', { name: 'Change' }));
    expect(sent(calls, 'choose_place')).toEqual([{ which: 'exports' }]);
  });

  it('shows what a crash left, as one quiet sentence', async () => {
    await show({ ...LOOK, unnamed: 2 });
    const line = await screen.findByText(/2 files from an export that was interrupted/);
    expect(line.closest('[role="alert"]')).toBeNull();
    expect(line.className).toContain('note');
  });
});

describe('before there is anything to export', () => {
  it('waits, then says the list is being put together', async () => {
    await show(new Promise(() => {}));
    expect(screen.queryByText('HARVEST is putting the list together.')).not.toBeInTheDocument();
    await seconds(1.2);
    expect(screen.getByText('HARVEST is putting the list together.')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^Export 2031/ })).not.toBeInTheDocument();
  });

  it('asks him to add statements when there are no papers', async () => {
    const calls = await show({ ...NOTHING, papers: { left_out: 0, not_counted: 0, not_read: 0, personal_only: 0, statements: 0 }, sheets: [] });
    expect(await screen.findByText('There is nothing of 2031 yet. Add your statements first.')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^Export (\d|anyway)/ })).not.toBeInTheDocument();
    await userEvent.click(within(screen.getByRole('main')).getByRole('button', { name: 'Add documents' }));
    expect(sent(calls, 'add_files')).toHaveLength(1);
  });

  it('offers to start sorting when no payment is sorted, and still lets him export', async () => {
    const calls = await show({ ...LOOK, sheets: [] }, { export_start: () => STARTED });
    expect(await screen.findByText('No payment of 2031 is sorted yet. The workbook would have no figures.')).toBeInTheDocument();
    await userEvent.click(button('Export anyway'));
    expect(sent(calls, 'export_start')).toEqual([{ year: YEAR, seen: '0123456789abcdef', only_sums: false, open_ok: false }]);
    await userEvent.click(button('Start sorting'));
    expect(await screen.findByRole('heading', { level: 1, name: 'Needs review' })).toBeInTheDocument();
  });

  it('says that files are still being read, and offers Export anyway', async () => {
    await show(READING);
    expect(await screen.findByText('HARVEST is still reading 12 files. Export when it is done, or their payments will be missing.')).toBeInTheDocument();
    expect(button('Export anyway')).toBeEnabled();
    expect(screen.queryByRole('button', { name: 'Export 2031 for accountant' })).not.toBeInTheDocument();
  });

  it('says one file in the singular', async () => {
    await show({ ...READING, reading: 1 });
    expect(await screen.findByText('HARVEST is still reading 1 file. Export when it is done, or their payments will be missing.')).toBeInTheDocument();
  });

  it('says why a look could not be made, with Try again', async () => {
    const look = staged<unknown>({ code: 'fault' }, [NOTHING]);
    const calls = await show(null, { export_look: look.answer });
    expect(await screen.findByRole('alert')).toHaveTextContent(EXPORT_WORDS.fault);
    look.step();
    await userEvent.click(button('Try again'));
    expect(await screen.findByRole('region', { name: 'Still open' })).toBeInTheDocument();
    expect(sent(calls, 'export_look').length).toBeGreaterThan(1);
  });

  it('does not show another year as this one', async () => {
    await show({ ...NOTHING, year: 2024 });
    await seconds(1.2);
    expect(screen.getByText('HARVEST is putting the list together.')).toBeInTheDocument();
  });
});

describe('the click', () => {
  it('sends the year, what he saw and the tick', async () => {
    const calls = await show(NOTHING, { export_start: () => STARTED });
    await userEvent.click(await screen.findByRole('button', { name: 'Export 2031 for accountant' }));
    expect(sent(calls, 'export_start')).toEqual([{ year: YEAR, seen: '0123456789abcdef', only_sums: false, open_ok: false }]);
  });

  it('sends the tick when it is ticked', async () => {
    const calls = await show(LOOK, { export_start: () => STARTED });
    await userEvent.click(await screen.findByRole('checkbox', { name: 'Send only their number and sum' }));
    await userEvent.click(button('Export 2031 for accountant'));
    expect(sent(calls, 'export_start')).toEqual([{ year: YEAR, seen: '0123456789abcdef', only_sums: true, open_ok: false }]);
  });

  it('starts with the tick he had before', async () => {
    await show({ ...LOOK, only_sums: true });
    expect(await screen.findByRole('checkbox', { name: 'Send only their number and sum' })).toBeChecked();
  });

  it('says it is getting ready until the first step shows', async () => {
    await show(NOTHING, { export_start: () => STARTED });
    await userEvent.click(await screen.findByRole('button', { name: 'Export 2031 for accountant' }));
    expect(await screen.findByText('Getting ready.')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /^Export 2031/ })).not.toBeInTheDocument();
  });

  it('looks again when the list moved under him', async () => {
    const look = staged(NOTHING, [{ ...NOTHING, seen: 'fedcba9876543210' }]);
    const calls = await show(null, {
      export_look: look.answer,
      export_start: () => {
        look.step();
        return MOVED;
      },
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Export 2031 for accountant' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(EXPORT_WORDS.export_moved);
    await seconds(0.1);
    await userEvent.click(button('Export 2031 for accountant'));
    expect(sent(calls, 'export_start').map((a) => (a as { seen: string }).seen)).toEqual(['0123456789abcdef', 'fedcba9876543210']);
  });

  it('asks once about a folder that is copied to the internet, and goes on at his word', async () => {
    const started = one([SYNCED, STARTED]);
    const calls = await show(NOTHING, { export_start: started });
    await userEvent.click(await screen.findByRole('button', { name: 'Export 2031 for accountant' }));
    const question = await screen.findByRole('alertdialog');
    expect(question).toHaveTextContent("This folder is copied to the internet by OneDrive. The packet holds everything, also papers that may show other people's tax numbers. Use it anyway?");
    expect(within(question).getAllByRole('button').map((b) => b.textContent)).toEqual(['Use it anyway', 'Choose another folder']);
    await userEvent.click(within(question).getByRole('button', { name: 'Use it anyway' }));
    expect(sent(calls, 'export_start').map((a) => (a as { open_ok: boolean }).open_ok)).toEqual([false, true]);
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  });

  it('lets him choose another folder instead of the synced one', async () => {
    const calls = await show(NOTHING, { export_start: () => SYNCED, choose_place: () => ({ code: 'nothing_chosen' }) });
    await userEvent.click(await screen.findByRole('button', { name: 'Export 2031 for accountant' }));
    await userEvent.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Choose another folder' }));
    expect(sent(calls, 'choose_place')).toEqual([{ which: 'exports' }]);
    expect(sent(calls, 'export_start')).toHaveLength(1);
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  });

  it('says why it did not begin, with the way on', async () => {
    const calls = await show(NOTHING, { export_start: () => OVERLAP, choose_place: () => ({ code: 'nothing_chosen' }) });
    await userEvent.click(await screen.findByRole('button', { name: 'Export 2031 for accountant' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(EXPORT_WORDS.export_overlap);
    await userEvent.click(button('Choose another folder'));
    expect(sent(calls, 'choose_place')).toEqual([{ which: 'exports' }]);
  });

  it('tells a refusal that has no way on, and one that cannot be reached', async () => {
    const started = one<() => unknown>([() => ({ code: 'export_full', mb: 12 }), () => { throw new Error('gone'); }]);
    await show(NOTHING, { export_start: () => started()() });
    await userEvent.click(await screen.findByRole('button', { name: 'Export 2031 for accountant' }));
    expect(await screen.findByRole('alert')).toHaveTextContent('There is not enough room on this disk. The export needs about 12 MB. No file was made.');
    expect(screen.queryByRole('button', { name: 'Choose another folder' })).not.toBeInTheDocument();
    await userEvent.click(button('Export 2031 for accountant'));
    expect(await screen.findByRole('alert')).toHaveTextContent(EXPORT_WORDS.fault);
  });

  it('asks again how it stands when an export is going on already', async () => {
    const status = staged(IDLE, [WORKBOOK]);
    await show(NOTHING, {
      export_start: () => {
        status.step();
        return { code: 'wrong_state' };
      },
      export_status: status.answer,
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Export 2031 for accountant' }));
    expect(await screen.findByRole('progressbar')).toBeInTheDocument();
  });
});

describe('while it runs', () => {
  it('shows a bar that never goes back, and says each step once', async () => {
    const status = staged<ExportStatus>(IDLE, [WORKBOOK, { done: 0, of: 57, step: 'papers' }, { done: 12, of: 57, step: 'papers' }, { done: 12, of: 57, step: 'papers' }, { done: 11, of: 57, step: 'papers' }, { done: 31, of: 57, step: 'papers' }, CHECKING, DONE]);
    await show(NOTHING, {
      export_start: () => {
        status.step();
        return STARTED;
      },
      export_status: status.answer,
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Export 2031 for accountant' }));
    const running = await screen.findByRole('region', { name: 'Exporting' });
    const said: string[] = [];
    const bar: number[] = [];
    const watch = () => {
      const now = within(running).getByRole('status').textContent ?? '';
      if (now && said.at(-1) !== now) said.push(now);
      bar.push(Number(within(running).getByRole('progressbar').getAttribute('aria-valuenow')));
    };
    for (let i = 0; i < 8; i++) {
      await seconds();
      if (screen.queryByRole('region', { name: 'Exporting' })) watch();
    }
    expect(said).toEqual(['Writing the workbook', 'Papers: 0 of 57', 'Papers: 12 of 57', 'Papers: 31 of 57', 'Checking both files']);
    expect(bar).toEqual([...bar].sort((a, b) => a - b));
    expect(Math.max(...bar)).toBeGreaterThan(0);
    expect(running).toHaveTextContent('You can go on working. What you change now is not in this export.');
  });

  it('asks once a second', async () => {
    const status = staged(IDLE, [WORKBOOK]);
    const calls = await show(NOTHING, {
      export_start: () => {
        status.step();
        return STARTED;
      },
      export_status: status.answer,
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Export 2031 for accountant' }));
    const before = sent(calls, 'export_status').length;
    await seconds(3);
    expect(sent(calls, 'export_status').length - before).toBeGreaterThanOrEqual(2);
    expect(sent(calls, 'export_status').length - before).toBeLessThanOrEqual(4);
  });

  it('is found going on when the page opens, and offers Stop', async () => {
    const status = staged<ExportStatus>(PAPERS, [{ ...PAPERS, step: 'stopping' }]);
    const calls = await show(LOOK, {
      export_status: status.answer,
      export_stop: () => {
        status.step();
        return { ...PAPERS, step: 'stopping' };
      },
    });
    const running = await screen.findByRole('region', { name: 'Exporting' });
    expect(within(running).getByRole('progressbar')).toHaveAttribute('aria-valuenow', '21');
    expect(running).toHaveTextContent('Papers: 12 of 57');
    expect(screen.queryByRole('button', { name: /^Export (\d|anyway)/ })).not.toBeInTheDocument();
    await userEvent.click(within(running).getByRole('button', { name: 'Stop' }));
    expect(sent(calls, 'export_stop')).toHaveLength(1);
    await seconds(1.2);
    expect(running).toHaveTextContent('Stopping.');
    expect(within(running).getByRole('button', { name: 'Stop' })).toBeDisabled();
  });

  it('says that a stop made no file, and has no result', async () => {
    const status = staged<ExportStatus>(PAPERS, [{ ...STOPPED, step: 'stopping' }, STOPPED]);
    await show(LOOK, { export_status: status.answer });
    await screen.findByRole('region', { name: 'Exporting' });
    status.step();
    await seconds(2.2);
    expect(screen.queryByRole('region', { name: 'Exporting' })).not.toBeInTheDocument();
    expect(screen.getByText('Stopped. No file was made.')).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('goes on asking while he is on another screen, and tells him there when it is done', async () => {
    const status = staged<ExportStatus>(PAPERS, [PAPERS, DONE]);
    const calls = await show(LOOK, { export_status: status.answer, settings: () => ({ inbox: 'a', watched: null, paused: false, backup: null, empty_inbox: false, code: null }) });
    await screen.findByRole('region', { name: 'Exporting' });
    await userEvent.click(screen.getByRole('button', { name: 'Settings' }));
    status.step();
    await seconds(3);
    expect(sent(calls, 'export_status').length).toBeGreaterThan(2);
    const note = await screen.findByText('Your 2025 export is ready.');
    expect(note.closest('[role="status"]')).not.toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Show' }));
    expect(await screen.findByRole('dialog', { name: 'Your export is ready' })).toBeInTheDocument();
  });
});

describe('when it has finished', () => {
  const finished = (more: Handlers = {}, look: unknown = NOTHING) => show(look, { export_status: () => DONE, ...more });

  it('keeps the file for the accountant apart from the one to keep', async () => {
    await finished();
    const dialog = await screen.findByRole('dialog', { name: 'Your export is ready' });
    const accountant = within(dialog).getByRole('group', { name: 'For your accountant:' });
    expect(accountant).toHaveTextContent('HARVEST 2025 workbook for the accountant, Feb 20 2026.xlsx');
    expect(accountant).not.toHaveTextContent('papers, keep for yourself');
    const keep = within(dialog).getByRole('group', { name: 'For you to keep:' });
    expect(keep).toHaveTextContent('HARVEST 2025 ALL papers, keep for yourself, Feb 20 2026.zip');
    expect(keep).toHaveTextContent('It holds everything, also 23 files HARVEST has not read and your personal statements. Do not send it as it is.');
    expect(keep).toHaveTextContent('A packet made for sending comes with a later update. If your accountant asks for a paper, take that one out of the packet.');
    // The page was opened anew during the run: it does not know where the folder is, and says neither.
    expect(dialog).not.toHaveTextContent('Nothing has left this PC.');
    expect(dialog).not.toHaveTextContent('copied to the internet');
    expect(dialog).toHaveTextContent('7 things are still open. They are listed on the sheet Start here.');
  });

  it('says the first line of papers that could not be put in', async () => {
    const done = { ...DONE, result: { ...DONE.result!, missing: ['march.pdf', 'scan0007.jpg'] } };
    const calls = await finished({ export_status: () => done });
    const dialog = await screen.findByRole('dialog');
    expect(within(dialog).getAllByRole('paragraph')[0]).toHaveTextContent("2 papers could not be put in: march.pdf, scan0007.jpg. HARVEST's copies cannot be opened.");
    await userEvent.click(within(dialog).getByRole('button', { name: 'Open Documents' }));
    expect(await screen.findByRole('heading', { level: 1, name: 'Documents' })).toBeInTheDocument();
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(sent(calls, 'export_folder')).toEqual([]);
  });

  it('names five missing papers at most', async () => {
    const names = ['a', 'b', 'c', 'd', 'e', 'f', 'g', 'h'].map((n) => `${n}.pdf`);
    await finished({ export_status: () => ({ ...DONE, result: { ...DONE.result!, missing: names } }) });
    expect(await screen.findByText("8 papers could not be put in: a.pdf, b.pdf, c.pdf, d.pdf, e.pdf and 3 more. HARVEST's copies cannot be opened.")).toBeInTheDocument();
  });

  it('says one paper and one open thing in the singular, and nothing open', async () => {
    await finished({ export_status: () => ({ ...DONE, result: { ...DONE.result!, missing: ['march.pdf'], open: 1 } }) });
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent("1 paper could not be put in: march.pdf. HARVEST's copy cannot be opened.");
    expect(dialog).toHaveTextContent('1 thing is still open. It is listed on the sheet Start here.');
  });

  it('does not mention what is not open', async () => {
    await finished({ export_status: () => ({ ...DONE, result: { ...DONE.result!, missing: [], open: 0 } }) });
    const dialog = await screen.findByRole('dialog');
    expect(dialog).not.toHaveTextContent('still open');
    expect(within(dialog).queryByText(/could not be put in/)).not.toBeInTheDocument();
  });

  it('holds the focus, and Escape is Done, with the focus back on the button', async () => {
    await finished({ export_start: () => STARTED });
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toContainElement(document.activeElement as HTMLElement);
    const buttons = within(dialog).getAllByRole('button');
    buttons.at(-1)!.focus();
    await userEvent.tab();
    expect(buttons[0]).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(buttons.at(-1)).toHaveFocus();
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(button('Export 2031 for accountant')).toHaveFocus();
  });

  it('makes Open folder the main button, on the right, first in the order after the heading, with Done beside it', async () => {
    await finished({ export_status: () => ({ ...DONE, result: { ...DONE.result!, missing: [] } }) });
    const dialog = await screen.findByRole('dialog');
    const buttons = within(dialog).getAllByRole('button');
    expect(buttons.map((b) => b.textContent)).toEqual(['Open folder', 'Done']);
    expect(buttons[0]).toHaveClass('primary');
    expect(buttons[1]).not.toHaveClass('primary');
    expect(buttons[0].parentElement).toHaveClass('reverse');
    await userEvent.tab();
    expect(buttons[0]).toHaveFocus();
  });

  it('opens the folder, and does not close', async () => {
    const calls = await finished({ export_folder: () => ({}) });
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Open folder' }));
    expect(sent(calls, 'export_folder')).toEqual([{ year: 2025, number: 2 }]);
    expect(screen.getByRole('dialog')).toBeInTheDocument();
  });

  it('says when the files are not there any more', async () => {
    await finished({ export_folder: () => ({ code: 'export_gone' }) });
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Open folder' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent('The files are not in that folder any more.');
  });

  it('says a fault of the folder too, once, and is quiet when the command cannot be reached', async () => {
    const folder = one<() => unknown>([() => ({ code: 'fault' }), () => { throw new Error('gone'); }]);
    await finished({ export_folder: () => folder()() });
    const dialog = await screen.findByRole('dialog');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Open folder' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent(EXPORT_WORDS.fault);
    await userEvent.click(within(dialog).getByRole('button', { name: 'Open folder' }));
    expect(await within(dialog).findByRole('alert')).toHaveTextContent(EXPORT_WORDS.fault);
  });

  it('is closed by Done, and asked again with the earlier exports read anew', async () => {
    const calls = await finished();
    await userEvent.click(within(await screen.findByRole('dialog')).getByRole('button', { name: 'Done' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(sent(calls, 'export_look').length).toBeGreaterThan(1);
    await seconds(2);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });
});

describe('where the files went, when this page began the export', () => {
  it('says nothing has left this PC when the folder is not copied', async () => {
    const status = staged<ExportStatus>(IDLE, [DONE]);
    await show(NOTHING, { export_start: () => (status.step(), STARTED), export_status: status.answer });
    await userEvent.click(await screen.findByRole('button', { name: 'Export 2031 for accountant' }));
    const dialog = await screen.findByRole('dialog', {}, { timeout: 3000 });
    await seconds(1.2);
    expect(await screen.findByRole('dialog')).toHaveTextContent('Nothing has left this PC.');
    expect(dialog).not.toHaveTextContent('copied to the internet');
  });

  it('names the service when he said "Use it anyway"', async () => {
    const status = staged<ExportStatus>(IDLE, [DONE]);
    const started = one<unknown>([SYNCED, STARTED]);
    await show(NOTHING, { export_start: () => { const a = started(); if (!(a as { code?: string }).code) status.step(); return a; }, export_status: status.answer });
    await userEvent.click(await screen.findByRole('button', { name: 'Export 2031 for accountant' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Use it anyway' }));
    await seconds(1.2);
    const dialog = await screen.findByRole('dialog');
    expect(dialog).toHaveTextContent('This folder is copied to the internet by OneDrive.');
    expect(dialog).not.toHaveTextContent('Nothing has left this PC.');
  });
});

describe('when it failed', () => {
  const failed = (status: ExportStatus, more: Handlers = {}) => show(NOTHING, { export_status: () => status, ...more });

  it('says there is not enough room, with the size, and no file was made', async () => {
    await failed(FULL);
    expect(await screen.findByRole('alert')).toHaveTextContent('There is not enough room on this disk. The export needs about 640 MB. No file was made.');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(button('Export 2031 for accountant')).toBeEnabled();
  });

  it('says which folder cannot be written to, and lets him choose another', async () => {
    const calls = await failed(PLACE, { choose_place: () => ({ code: 'nothing_chosen' }) });
    expect(await screen.findByRole('alert')).toHaveTextContent('HARVEST cannot write to Documents › HARVEST Exports. Is the drive connected? No file was made.');
    await userEvent.click(button('Choose another folder'));
    expect(sent(calls, 'choose_place')).toEqual([{ which: 'exports' }]);
  });

  it('gives Try again for a check that failed, and it starts once more', async () => {
    const calls = await failed({ done: 0, of: 0, step: 'failed', result: { code: 'export_check' } }, { export_start: () => STARTED });
    expect(await screen.findByRole('alert')).toHaveTextContent(EXPORT_WORDS.export_check);
    await userEvent.click(button('Try again'));
    expect(sent(calls, 'export_start')).toHaveLength(1);
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
  });

  it('fills the year of a fault in the figures, and has no button for it', async () => {
    await failed({ done: 0, of: 0, step: 'failed', result: { code: 'export_fault' } });
    expect(await screen.findByRole('alert')).toHaveTextContent('The figures of 2031 do not fit together, so HARVEST made no export.');
    expect(screen.queryByRole('button', { name: /Try again|Choose another folder/ })).not.toBeInTheDocument();
  });

  it('says a failure with no code of its own as a fault', async () => {
    await failed({ done: 0, of: 0, step: 'failed' });
    expect(await screen.findByRole('alert')).toHaveTextContent(EXPORT_WORDS.fault);
  });

  it('leaves a failure on the page he cannot be sure of: it stands until the next start', async () => {
    await failed(FULL);
    await screen.findByRole('alert');
    await seconds(2);
    expect(screen.getByRole('alert')).toBeInTheDocument();
  });
});

describe('the earlier exports', () => {
  const EARLIER = LOOK.earlier[0];
  const two = { ...NOTHING, earlier: [EARLIER, { answer: 'urn:harvest:x/00000000000000000000000000000002', day: '2026-03-01', files_there: false, number: 2 }] };

  it('lists each one with Open folder, and says when the files are gone', async () => {
    const calls = await show(two, { export_folder: () => ({}) });
    expect(await screen.findByText('Last export: Mar 1, 2026.')).toBeInTheDocument();
    await userEvent.click(button('Earlier exports'));
    const list = screen.getByRole('list', { name: 'Earlier exports' });
    const [first, second] = within(list).getAllByRole('listitem');
    expect(first).toHaveTextContent('Export 1, Feb 20, 2026');
    await userEvent.click(within(first).getByRole('button', { name: 'Open folder' }));
    expect(sent(calls, 'export_folder')).toEqual([{ year: YEAR, number: 1 }]);
    expect(second).toHaveTextContent('Export 2, Mar 1, 2026');
    expect(second).toHaveTextContent('The files are not in that folder any more.');
    expect(within(second).queryByRole('button', { name: 'Open folder' })).not.toBeInTheDocument();
  });

  it('says that an export is gone when the folder says so', async () => {
    await show(two, { export_folder: () => ({ code: 'export_gone' }) });
    await userEvent.click(await screen.findByRole('button', { name: 'Earlier exports' }));
    const first = within(screen.getByRole('list', { name: 'Earlier exports' })).getAllByRole('listitem')[0];
    await userEvent.click(within(first).getByRole('button', { name: 'Open folder' }));
    expect(await within(first).findByText('The files are not in that folder any more.')).toBeInTheDocument();
  });

  it('takes an export back by its answer, as other answers are undone', async () => {
    const look = staged(two, [{ ...two, earlier: [two.earlier[1]] }]);
    const calls = await show(null, {
      export_look: look.answer,
      undo: () => {
        look.step();
        return { click: null, changed: [] };
      },
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Earlier exports' }));
    const first = within(screen.getByRole('list', { name: 'Earlier exports' })).getAllByRole('listitem')[0];
    await userEvent.click(within(first).getByRole('button', { name: 'It was only a try' }));
    expect(sent(calls, 'undo')).toEqual([{ click: EARLIER.answer, year: YEAR }]);
    expect(await screen.findByText('Last export: Mar 1, 2026.')).toBeInTheDocument();
    expect(within(screen.getByRole('list', { name: 'Earlier exports' })).getAllByRole('listitem')).toHaveLength(1);
  });

  it('has no list before a first export, and no line of what changed', async () => {
    await show({ ...NOTHING, earlier: [] });
    await screen.findByRole('region', { name: 'Still open' });
    expect(screen.queryByText(/Last export/)).not.toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Earlier exports' })).not.toBeInTheDocument();
  });

  it('says an export without a day plainly', async () => {
    await show({ ...NOTHING, earlier: [{ answer: 'urn:harvest:x/3', files_there: true, number: 3 }] });
    expect(await screen.findByText('Last export: number 3.')).toBeInTheDocument();
    await userEvent.click(button('Earlier exports'));
    expect(screen.getByRole('listitem')).toHaveTextContent('Export 3');
  });
});

describe('where it goes', () => {
  it('shows the new folder after he chose one, and says why when it did not work', async () => {
    const look = staged(NOTHING, [{ ...NOTHING, folder: 'Documents › Tax' }]);
    const chose = one<unknown>([{ code: 'folder_missing' }, { inbox: 'a', watched: null, paused: false, backup: null, empty_inbox: false, code: null }]);
    await show(null, {
      export_look: look.answer,
      choose_place: () => {
        const answer = chose();
        if ((answer as { empty_inbox?: boolean }).empty_inbox !== undefined) look.step();
        return answer;
      },
    });
    const options = await screen.findByRole('region', { name: 'Options' });
    await userEvent.click(within(options).getByRole('button', { name: 'Change' }));
    expect(await within(options).findByRole('alert')).toBeInTheDocument();
    await userEvent.click(within(options).getByRole('button', { name: 'Change' }));
    expect(await within(options).findByText('Documents › Tax')).toBeInTheDocument();
  });

  it('says a choice that cannot be reached as a fault', async () => {
    await show(NOTHING, { choose_place: () => { throw new Error('gone'); } });
    const options = await screen.findByRole('region', { name: 'Options' });
    await userEvent.click(within(options).getByRole('button', { name: 'Change' }));
    expect(await within(options).findByRole('alert')).toHaveTextContent('could not');
  });
});
