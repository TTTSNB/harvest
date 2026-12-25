// U1: the Documents screen, driven by the contract files the real types wrote.
import { readFileSync } from 'node:fs';
import { act, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it, vi } from 'vitest';
import documents from './contract/documents.json';
import type { DocumentRow } from './ipc';
import { CODES, TEXT, codeText, refusalText } from './messages';
import { LEAVE } from './screens/Documents';
import { STATUS, backend, opened, quiet, start, type Call } from './testing';

const ROWS = documents as unknown as DocumentRow[];
const page = () => document.body.textContent ?? '';
const count = (calls: Call[], command: string) => calls.filter(([c]) => c === command).length;
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);

async function show(more: Parameters<typeof opened>[0] = {}) {
  const calls = backend(opened({ documents: () => ROWS, ...more }));
  start();
  await userEvent.click(await screen.findByRole('button', { name: /^Documents/ }));
  await screen.findByRole('heading', { level: 1, name: 'Documents' });
  return calls;
}
const table = () => screen.findByRole('table', { name: 'Your documents' });
const rowOf = async (name: string) => within(await table()).getByRole('button', { name }).closest('tr')!;
const panel = () => screen.getByRole('complementary', { name: 'Document details' });
const needs = () => screen.getByRole('region', { name: /^Needs you/ });

describe('the table', () => {
  it('has a row for each file with its type, period, date, lines and status', async () => {
    await show();
    const cells = within(await rowOf('invented 0.pdf')).getAllByRole('cell').map((c) => c.textContent);
    expect(cells[0]).toBe('PDF');
    expect(cells[1]).toBe('Feb 21 to Mar 20, 2025');
    expect(cells[2]).toMatch(/^Mar \d+, 2030$/);
    expect(cells.slice(3)).toEqual(['12', 'Read']);
    expect(within(await table()).getAllByRole('row')).toHaveLength(ROWS.length + 1);
    expect(page()).toContain(`${ROWS.length} files`);
    expect(within(await rowOf('invented 3.pdf')).getAllByRole('cell')[0]).toHaveTextContent('Table');
  });

  it('says what each spreadsheet turned out to be, and what it asks of him', async () => {
    await show();
    const sheets = ROWS.filter((r) => r.kind.includes('spreadsheetml'));
    const tones: Record<string, string> = {
      past_workbook: 'good', blank_workbook: 'plain', other_spreadsheet: 'plain', workbook_too_large: 'plain', to_read: 'plain',
      old_workbook: 'wants', own_export: 'plain',
    };
    expect(sheets.map((r) => r.code)).toEqual([
      'past_workbook', 'blank_workbook', 'other_spreadsheet', 'old_workbook', 'workbook_too_large', 'own_export', 'to_read',
    ]);
    for (const row of sheets) {
      expect(within(await rowOf(row.name)).getByText(TEXT.documents.status[row.code])).toHaveClass('badge', tones[row.code]);
      expect(codeText(row.code, 'windows')).not.toMatch(/could not be read|does not know this kind of file/);
    }
    // Only the old form asks him to do something: save it again.
    await userEvent.click(within(needs()).getByRole('button', { name: /^Show all/ }));
    expect(needs()).toHaveTextContent('invented 3.xlsx');
    expect(needs()).not.toHaveTextContent('invented 0.xlsx');
    expect(codeText('old_workbook', 'windows')).toContain('Save As, "Excel Workbook (.xlsx)", without a password');
    expect(codeText('past_workbook', 'windows')).toBe('A workbook of a past year. HARVEST learns from it which shops you filed. No amount in it is counted.');
    // A file HARVEST made itself: kept, and it asks nothing of him.
    expect(needs()).not.toHaveTextContent('invented 5.xlsx');
    expect(codeText('own_export', 'windows')).toBe('This is a file HARVEST made. It is kept. Nothing in it is counted or learned.');
    expect(TEXT.documents.status.own_export).toBe('Made by HARVEST');
  });

  it('says so when there are none', async () => {
    await show({ documents: () => [] });
    expect(page()).not.toContain('has been added.');
    expect(await screen.findByText('No documents yet')).toBeInTheDocument();
    expect(screen.queryByRole('region', { name: /^Needs you/ })).not.toBeInTheDocument();
  });

  it('shows 400 files and a very long name', async () => {
    const long = `${'a very long invented name '.repeat(9)}.pdf`;
    await show({ documents: () => Array.from({ length: 400 }, (_, i) => ({ ...ROWS[0], id: `urn:harvest:document/${i}`, name: i ? `file ${i}.pdf` : long })) });
    expect(within(await table()).getAllByRole('row')).toHaveLength(401);
    expect(within(await table()).getByRole('button', { name: long })).toHaveAttribute('title', long);
  });

  it('opens a panel with what the status means and what to do, and gives focus back', async () => {
    await show();
    for (const row of ROWS) {
      await userEvent.click(within(await table()).getByRole('button', { name: row.name }));
      expect(within(panel()).getByRole('heading', { name: row.name })).toHaveFocus();
      expect(panel()).toHaveTextContent('What this status means');
      expect(panel()).toHaveTextContent('What to do');
      const asked = ['not_proven', 'which_account', 'may_repeat', 'report_disagrees', 'replaces', 'overlaps'];
      if (!asked.includes(row.code)) expect(panel()).toHaveTextContent(codeText(row.code, 'windows', { at: row.row }));
      const inForce = row.code === 'filed';
      expect(within(panel()).queryByRole('button', { name: 'Stop counting' }) !== null).toBe(inForce);
      // Leaving a file out is offered where the file does not count and the packet does not need it, never first.
      const leaves = LEAVE.includes(row.code);
      expect(within(panel()).queryByRole('button', { name: 'Leave this file out' }) !== null, row.code).toBe(leaves);
      expect(within(panel()).queryByRole('button', { name: 'Take it back in' }) !== null, row.code).toBe(row.code === 'out');
      const buttons = within(panel()).getAllByRole('button').map((b) => b.textContent).filter((name) => name !== 'Close' && name !== 'Report this');
      if (leaves) expect(buttons.slice(0, 2), row.code).toEqual(['Add a new copy', 'Leave this file out']);
      if (leaves) expect(panel()).toHaveTextContent('HARVEST keeps it, but it is not in the packet for your accountant.');
    }
    const last = ROWS[ROWS.length - 1].name;
    await userEvent.click(within(panel()).getByRole('button', { name: 'Close' }));
    expect(screen.queryByRole('complementary')).not.toBeInTheDocument();
    expect(within(await table()).getByRole('button', { name: last })).toHaveFocus();
  });

  it('says how many rows are new, what is not final and what was checked', async () => {
    await show();
    await userEvent.click(within(await table()).getByRole('button', { name: 'invented 0.pdf' }));
    expect(panel()).toHaveTextContent('14 rows: 3 were already here, 9 are new. 2 rows are not counted.');
    expect(panel()).toHaveTextContent('Not final yet: 1. Download a newer file to count it.');
    expect(panel()).toHaveTextContent('Every row continues the balance. HARVEST cannot tell whether rows are missing before Feb 21, 2025 or after Mar 20, 2025.');
    await userEvent.click(within(await table()).getByRole('button', { name: 'invented 1.pdf' }));
    expect(panel()).not.toHaveTextContent('What was checked');
  });

  it('says which payments only this file shows, until an undo takes the line away', async () => {
    const rows = Array.from({ length: 9 }, (_, i) => ({ date: '2025-03-04', amount: i === 8 ? '-5.00' : `${i + 1}.00`, text: `INVENTED SHOP ${i + 1}`, file: 'invented 0.pdf' }));
    let found: object | null = { only: rows, others: ['invented statement.pdf'] };
    await show({
      // New objects at each call, as from the program.
      documents: () => ROWS.map((r) => ({ ...r })),
      only_here: () => found,
      remove_document: () => ({ click: 'urn:harvest:click/7' }),
      undo: () => {
        found = null;
        return { click: 'urn:harvest:click/8' };
      },
    });
    await userEvent.click(within(await table()).getByRole('button', { name: 'invented 0.pdf' }));
    const line = '9 payments are only on this list, although invented statement.pdf covers the same days.';
    expect(await within(panel()).findByText(line)).toBeInTheDocument();
    // Every row, in the order given; the rest waits behind a button.
    expect(within(panel()).getByText('Mar 4, 2025, INVENTED SHOP 1, $1.00')).toBeInTheDocument();
    expect(panel()).not.toHaveTextContent('INVENTED SHOP 9');
    await userEvent.click(within(panel()).getByRole('button', { name: 'Show all 9' }));
    expect(within(panel()).getByText('Mar 4, 2025, INVENTED SHOP 9, $5.00 received')).toBeInTheDocument();
    await userEvent.click(within(panel()).getByRole('button', { name: 'Stop counting' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Undo' }));
    await vi.waitFor(() => expect(screen.queryByText(line)).not.toBeInTheDocument());
  });

  it('counts a payment of one list and one of the other once, when he says they are one', async () => {
    const other = { id: 'urn:harvest:txn/2', date: '2025-03-04', amount: '13.00', text: 'INVENTED SHOP' };
    const only = [{ date: '2025-03-04', amount: '12.50', text: 'INVENTED SHOP', file: 'invented 0.pdf', charge: 'urn:harvest:txn/1', may_be: [other] }];
    const calls = await show({
      only_here: () => ({ only, others: ['invented statement.pdf'] }),
      that_payment: () => ({
        click: 'urn:harvest:click/9',
        changed: [
          { year: 2024, place: { kind: 'business', id: 'urn:harvest:category/1', name: 'Supplies' }, before: { count: 3, amount: '1210.00' }, after: { count: 2, amount: '1197.00' } },
          { year: 2025, place: { kind: 'not_filed' }, before: { count: 2, amount: '25.50' }, after: { count: 1, amount: '13.00' } },
        ],
      }),
    });
    await userEvent.click(within(await table()).getByRole('button', { name: 'invented 0.pdf' }));
    await userEvent.click(await within(panel()).findByRole('button', { name: 'Same payment as Mar 4, 2025, INVENTED SHOP, $13.00. Count $13.00' }));
    expect(sent(calls, 'that_payment')).toEqual([{ charge: 'urn:harvest:txn/1', with: 'urn:harvest:txn/2', year: 2031 }]);
    expect(await screen.findByText('Counted once, as $13.00.')).toBeInTheDocument();
    expect(screen.getByText('This changed 2024: Supplies was $1,210.00, now $1,197.00.')).toBeInTheDocument();
    expect(screen.getByText('This changed 2025: Not filed was $25.50, now $13.00.')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Undo' })).toBeInTheDocument();
  });

  it('removes a file that is in force, and Undo brings it back', async () => {
    const calls = await show({ remove_document: () => ({ click: 'urn:harvest:click/7' }), undo: () => ({ click: 'urn:harvest:click/8' }) });
    await userEvent.click(within(await table()).getByRole('button', { name: 'invented 0.pdf' }));
    const before = count(calls, 'documents');
    await userEvent.click(within(panel()).getByRole('button', { name: 'Stop counting' }));
    const undo = await screen.findByRole('button', { name: 'Undo' });
    expect(undo).not.toHaveFocus();
    expect(sent(calls, 'remove_document')).toEqual([{ id: ROWS[0].id, year: 2031 }]);
    expect(count(calls, 'documents')).toBeGreaterThan(before);
    await userEvent.click(undo);
    expect(sent(calls, 'undo')).toEqual([{ click: 'urn:harvest:click/7', year: 2031 }]);
    expect(await screen.findByText('Undone.')).toBeInTheDocument();
  });

  it('says what a removal and its Undo changed, for each year', async () => {
    const changed = (before: string, after: string) => [
      { year: 2024, place: { kind: 'personal' }, before: { count: 1, amount: before }, after: { count: 1, amount: after } },
    ];
    await show({
      remove_document: () => ({ click: 'urn:harvest:click/7', changed: changed('10.00', '0.00') }),
      undo: () => ({ click: 'urn:harvest:click/8', changed: changed('0.00', '10.00') }),
    });
    await userEvent.click(within(await table()).getByRole('button', { name: 'invented 0.pdf' }));
    await userEvent.click(within(panel()).getByRole('button', { name: 'Stop counting' }));
    expect(await screen.findByText('This changed 2024: Personal was $10.00, now $0.00.')).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Undo' }));
    expect(await screen.findByText('This changed 2024: Personal was $0.00, now $10.00.')).toBeInTheDocument();
  });

  it('says why something was not removed', async () => {
    await show({ remove_document: () => ({ code: 'disk_full' }) });
    await userEvent.click(within(await table()).getByRole('button', { name: 'invented 0.pdf' }));
    await userEvent.click(within(panel()).getByRole('button', { name: 'Stop counting' }));
    expect(await within(panel()).findByRole('alert')).toHaveTextContent(TEXT.refusedFull);
    expect(screen.queryByRole('button', { name: 'Undo' })).not.toBeInTheDocument();
  });
});

describe('a file that cannot be read, left out, and taken back in', () => {
  const rows = (code: DocumentRow['code']): DocumentRow[] => [{ ...ROWS[0], id: 'urn:harvest:document/70', name: 'locked.pdf', code, period: null, lines: 0 }];
  const open = async (list: () => DocumentRow[], more: Parameters<typeof opened>[0] = {}) => {
    const calls = await show({ documents: list, ...more });
    await userEvent.click(within(await table()).getByRole('button', { name: 'locked.pdf' }));
    return calls;
  };

  it('leaves it out with a note, one Undo, and the way back', async () => {
    let code: DocumentRow['code'] = 'locked';
    const calls = await open(() => rows(code), {
      remove_document: () => ((code = 'out'), { click: 'urn:harvest:click/7' }),
      undo: () => ((code = 'locked'), { click: 'urn:harvest:click/8' }),
      count_again: () => ((code = 'locked'), { click: 'urn:harvest:click/9' }),
    });
    expect(panel()).toHaveTextContent('This PDF needs a password.');
    await userEvent.click(within(panel()).getByRole('button', { name: 'Leave this file out' }));
    expect(await screen.findByText('locked.pdf is left out.')).toBeInTheDocument();
    expect(sent(calls, 'remove_document')).toEqual([{ id: 'urn:harvest:document/70', year: 2031 }]);
    await vi.waitFor(() => expect(within(panel()).getByText('Left out', { selector: '.badge' })).toBeInTheDocument());
    expect(panel()).toHaveTextContent('Left out. Nothing in it is counted.');
    expect(within(panel()).queryByRole('button', { name: 'Leave this file out' })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Undo' }));
    expect(sent(calls, 'undo')).toEqual([{ click: 'urn:harvest:click/7', year: 2031 }]);
    await vi.waitFor(() => expect(within(panel()).getByText('Needs password', { selector: '.badge' })).toBeInTheDocument());
  });

  it('takes a file back in, and says so in words that do not claim it counts', async () => {
    let code: DocumentRow['code'] = 'out';
    const calls = await open(() => rows(code), { count_again: () => ((code = 'locked'), { click: 'urn:harvest:click/9' }) });
    expect(panel()).toHaveTextContent('Nothing, unless you want it counted again: choose Take it back in.');
    await userEvent.click(within(panel()).getByRole('button', { name: 'Take it back in' }));
    expect(await screen.findByText('locked.pdf is back in.')).toBeInTheDocument();
    expect(sent(calls, 'count_again')).toEqual([{ id: 'urn:harvest:document/70', year: 2031 }]);
  });

  it('says why a file was not left out', async () => {
    await open(() => rows('locked'), { remove_document: () => ({ code: 'wrong_state' }) });
    await userEvent.click(within(panel()).getByRole('button', { name: 'Leave this file out' }));
    expect(await within(panel()).findByRole('alert')).toHaveTextContent(refusalText('wrong_state', 'windows'));
    expect(screen.queryByRole('button', { name: 'Undo' })).not.toBeInTheDocument();
  });

  it('is not offered for a photo, a file of a kind HARVEST does not know, or one that is read', async () => {
    for (const [code, kind] of [['later', 'image/jpeg'], ['not_readable', 'application/pdf'], ['filed', 'application/pdf'], ['to_read', 'application/pdf']] as const) {
      const row = { ...rows(code)[0], kind };
      const { unmount } = await (async () => {
        backend(opened({ documents: () => [row] }));
        return start();
      })();
      await userEvent.click(await screen.findByRole('button', { name: /^Documents/ }));
      await userEvent.click(within(await table()).getByRole('button', { name: 'locked.pdf' }));
      expect(within(panel()).queryByRole('button', { name: 'Leave this file out' }), code).not.toBeInTheDocument();
      unmount();
    }
  });
});

describe('every code has its sentence and its right step (F1b)', () => {
  const T = TEXT.documents;
  const says = (code: DocumentRow['code']) => [codeText(code, 'windows', { at: 3 }), T.todo[code]];

  it('never says "Nothing" where something is to do, and keeps "Nothing" for a file that is only kept', () => {
    // What is to do: a better copy, a password, a different kind of file.
    for (const code of ['statement_not_read', 'does_not_add_up', 'locked', 'damaged_file', 'reader_stopped', 'document_missing', 'bad_row', 'cut_short', 'table_sum', 'unknown_word', 'resaved', 'old_workbook', 'table_too_large', 'rule'] as const) {
      expect(T.todo[code], code).not.toMatch(/^Nothing/);
    }
    expect(T.todo.not_readable).toBe('Nothing to do, if it is a receipt, a bill or a tax form: HARVEST keeps it. If it is a statement, download it again from your bank and add that.');
    for (const code of ['export', 'other_spreadsheet', 'workbook_too_large'] as const) expect(T.todo[code], code).toMatch(/^Nothing from this file is counted\. HARVEST keeps it\. /);
  });

  it('says of a statement that failed that it looked like one, and what to do', () => {
    const [means, todo] = says('statement_not_read');
    expect(means).toBe('This looks like a statement, but HARVEST could not read all of it. Nothing in it is counted.');
    expect(todo).toBe('Download a fresh copy from your bank and add it. If that gives the same message, tell the person who looks after HARVEST.');
    expect(T.status.statement_not_read).toBe('Not counted');
    expect(means).not.toMatch(/does not know this kind/);
  });

  it('says a file of a kind HARVEST does not know is stored, not that it failed', () => {
    expect(says('not_readable')[0]).toBe('Stored safely. HARVEST does not know this kind of file.');
    expect(T.status.not_readable).toBe('Stored');
  });

  it('has a word for the status, the meaning and the step of every code a file can have', () => {
    for (const code of new Set(ROWS.map((r) => r.code))) {
      expect(T.status[code], code).toBeTruthy();
      expect(codeText(code, 'windows', { at: 3 }), code).not.toMatch(/undefined|\{/);
    }
  });

  it('promises nothing of an update in the words of a file kept without being read', () => {
    for (const code of ['later', 'not_readable', 'export', 'other_spreadsheet'] as const) {
      expect(`${codeText(code, 'windows')} ${T.todo[code] ?? ''}`, code).not.toMatch(/after an update|later update|will read/);
    }
    expect(`${T.comes.photo} ${T.comes.other}`).not.toMatch(/update|will/);
  });
});

describe('Needs you', () => {
  it('lists the files that need a step from him and the ones not taken, each with its reason', async () => {
    await show({ intake_status: () => quiet({ not_taken: STATUS[1].not_taken }) });
    await table();
    await userEvent.click(await within(needs()).findByRole('button', { name: /^Show all/ }));
    for (const item of STATUS[1].not_taken) {
      expect(within(needs()).getByText(item.name).closest('li')).toHaveTextContent(item.code === 'io' ? 'HARVEST could not copy this file. Add it again.' : CODES[item.code]);
    }
    for (const row of ROWS.filter((r) => ['does_not_add_up', 'rule', 'locked', 'damaged_file', 'reader_stopped', 'document_missing'].includes(r.code))) {
      expect(within(needs()).getByText(row.name)).toBeInTheDocument();
    }
    for (const fine of ['invented 0.pdf', 'invented 2.pdf', 'invented 4.pdf']) expect(within(needs()).queryByText(fine)).not.toBeInTheDocument();
  });

  it.each([
    ['disk_full' as const],
    ['reader_stuck' as const],
    ['settings_lost' as const],
  ])('shows %s', async (pause) => {
    await show({ documents: () => [], intake_status: () => quiet({ pause }) });
    expect(await screen.findByText(CODES[pause])).toBeInTheDocument();
  });

  it('counts the missing documents, and calls the rest backed up only when it is', async () => {
    const missing = { ...STATUS[0].backup, label: 'x', code: 'backup_good' as const, at: 1_900_000_000, missing: 2 };
    await show({ intake_status: () => quiet({ backup: missing }) });
    expect(await screen.findByText(/^2 stored documents are missing\..*Everything else is backed up\.$/)).toBeInTheDocument();
  });
});

describe('the progress line', () => {
  it.each([
    ['adding', quiet({ found: 400, stored: 37, adding: true }), 'Adding 37 of 400. You can keep working.'],
    ['reading', quiet({ found: 400, stored: 400, read: 37, to_read: 363 }), 'All files are stored. Reading 37 of 400.'],
    ['a lost Drive folder', quiet({ watched: { label: 'a › b', state: 'folder_missing', waiting: 0 } }), CODES.folder_missing],
    ['files Drive has not sent', quiet({ watched: { label: 'a › b', state: 'drive_waiting', waiting: 2 } }), 'Waiting for Google Drive to download 2 files.'],
    ['a paused folder', quiet({ watched: { label: 'a › b', state: 'paused', waiting: 0 } }), CODES.paused],
    ['a lost inbox', quiet({ inbox: { label: 'a › b', state: 'folder_missing', waiting: 0 } }), 'HARVEST cannot find your inbox folder. It keeps trying. You can choose the folder again in Settings.'],
  ])('says %s', async (_, status, text) => {
    await show({ documents: () => [], intake_status: () => status });
    expect(await screen.findByText(text)).toBeInTheDocument();
    expect(page()).not.toContain('Everything in your folders has been added.');
  });

  it('says everything is added only when it is', async () => {
    await show({ documents: () => [ROWS[0]] });
    expect(await screen.findByText('Everything in your folders has been added.')).toBeInTheDocument();
  });

  it('does not say so while a file was not taken', async () => {
    await show({ documents: () => [ROWS[0]], intake_status: () => quiet({ not_taken: [{ name: 'x.zip', code: 'archive' }] }) });
    await screen.findByText('x.zip');
    expect(page()).not.toContain('Everything in your folders has been added.');
  });

  it('says of a packet HARVEST made that its papers are here already, and that nothing was taken in', async () => {
    await show({ documents: () => [ROWS[0]], intake_status: () => quiet({ not_taken: [{ name: 'packet 2025.zip', code: 'own_packet' }] }) });
    await screen.findByText('packet 2025.zip');
    expect(page()).toContain('This is a packet HARVEST made. Its papers are here already. Nothing was taken in.');
    expect(page()).not.toContain('Everything in your folders has been added.');
  });

  it('chooses files', async () => {
    const calls = await show({ add_files: () => ({ code: 'nothing_chosen' }) });
    await userEvent.click(screen.getByRole('button', { name: 'Choose files' }));
    expect(count(calls, 'add_files')).toBe(1);
  });

  it('reads the list again when something has happened, and not otherwise', async () => {
    let stored = 0;
    const calls = await show({ intake_status: () => quiet({ stored }) });
    await table();
    await act(() => new Promise((r) => setTimeout(r, 2200)));
    const settled = count(calls, 'documents');
    await act(() => new Promise((r) => setTimeout(r, 1200)));
    expect(count(calls, 'documents')).toBe(settled);
    stored = 1;
    await act(() => new Promise((r) => setTimeout(r, 1200)));
    expect(count(calls, 'documents')).toBe(settled + 1);
  });
});

// T8 (W4-release): the inbox and OneDrive, as Documents tells it.
describe('the inbox and a cloud', () => {
  const lost = quiet({ inbox: { label: 'Documents › HARVEST Inbox', state: 'folder_missing', waiting: 0 }, pause: 'inbox_moved' });

  it('says that Windows moved Documents, once, with the one button that chooses the inbox again', async () => {
    const calls = await show({ documents: () => [], intake_status: () => lost, choose_place: () => ({ code: 'nothing_chosen' }) });
    expect(await screen.findByText(CODES.inbox_moved)).toBeInTheDocument();
    expect(page()).not.toContain('HARVEST cannot find your inbox folder.');
    await userEvent.click(within(needs()).getByRole('button', { name: 'Choose the inbox folder' }));
    expect(sent(calls, 'choose_place')).toEqual([{ which: 'inbox' }]);
  });

  it('says it also where the old folder is still there and watched', async () => {
    await show({ documents: () => [], intake_status: () => quiet({ pause: 'inbox_moved' }) });
    expect(await screen.findByText(CODES.inbox_moved)).toBeInTheDocument();
  });

  it('asks about a folder that is copied, right where he chose it, and "Use it anyway" is his right', async () => {
    const calls = await show({
      documents: () => [],
      intake_status: () => quiet({ inbox: { label: 'a › b', state: 'folder_missing', waiting: 0 } }),
      choose_place: () => ({ code: 'place_synced', service: 'OneDrive' }),
      use_place_anyway: () => ({ code: 'nothing_chosen' }),
    });
    await userEvent.click(await screen.findByRole('button', { name: 'Choose the inbox folder' }));
    const question = await screen.findByRole('alertdialog');
    expect(question).toHaveTextContent('This folder is copied to the internet by OneDrive. Your statements would be copied there too. Use it anyway?');
    expect(within(question).getByRole('button', { name: 'Choose another folder' })).toBeInTheDocument();
    await userEvent.click(within(question).getByRole('button', { name: 'Use it anyway' }));
    expect(sent(calls, 'use_place_anyway')).toEqual([{}]);
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  });
});

// "Workbook" was cut to "Work…": the column of the type had 9% of the table (11% beside the panel), and
// the word needs 83 px with its padding in the table of a 1024 window (741 px at the narrowest, with a
// scrollbar) and in the list beside the panel at 1280 (667 px). Measured in a browser; the style sheet is
// read here because a test run loads no styles.
describe('the column of the type has the room of its longest word', () => {
  const css = readFileSync(`${process.cwd()}/src/theme.css`, 'utf8');
  const share = (prefix: string, column: number) => Number(new RegExp(`${prefix}\\.files thead th:nth-child\\(${column}\\) \\{ width: (\\d+)%`).exec(css)![1]);
  // The least a share of a table must be: 83 px of its narrowest width, rounded up to a whole percent.
  const least = (table: number) => Math.ceil((83 / table) * 100);

  it('names every word it can hold, and the longest is Workbook', () => {
    const words = Object.values(TEXT.documents.kinds);
    expect([...words].sort()).toEqual(['File', 'PDF', 'Photo', 'Table', 'Text', 'Workbook']);
    expect(words.reduce((a, b) => (b.length > a.length ? b : a))).toBe('Workbook');
  });

  it('gives it the room beside no panel and beside the panel', () => {
    expect(share('(?<!picked )', 2)).toBeGreaterThanOrEqual(least(741));
    expect(share('\\.picked ', 2)).toBeGreaterThanOrEqual(least(667));
  });

  it('leaves the other columns what they had, and takes it from the name', () => {
    expect([3, 4, 5, 6].map((c) => share('(?<!picked )', c))).toEqual([22, 13, 14, 17]);
    expect([3, 6].map((c) => share('\\.picked ', c))).toEqual([33, 22]);
    for (const prefix of ['(?<!picked )', '\\.picked '] as const) {
      const columns = prefix === '\\.picked ' ? [1, 2, 3, 6] : [1, 2, 3, 4, 5, 6];
      expect(columns.reduce((n, c) => n + share(prefix, c), 0)).toBe(100);
    }
  });
});
