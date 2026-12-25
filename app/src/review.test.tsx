// The design review: the decisions only he can take, the problems he must see, and where focus goes.
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import documents from './contract/documents.json';
import intake from './contract/intake.json';
import questions from './contract/questions.json';
import restore from './contract/restore.json';
import settings from './contract/settings.json';
import type { DocumentRow, Question, Settings, Status } from './ipc';
import { CODES } from './messages';
import { WORDS, backend, opened, quiet, start, state, type Call } from './testing';

const ROWS = documents as unknown as DocumentRow[];
const [ACCOUNT, REPEAT, , REPLACES, OVERLAPS] = questions.questions as unknown as Question[];
const [FIRST] = settings.settings as unknown as Settings[];
const BACKUP = (intake as unknown as Status[])[0].backup;
const page = () => document.body.textContent ?? '';
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);
const go = async (name: RegExp | string) => userEvent.click(await screen.findByRole('button', { name }));
const needs = () => screen.findByRole('region', { name: /^Needs you/ });
const bar = () => screen.getByRole('group', { name: 'Status' });

describe('01R1: two versions of his records', () => {
  async function choose(answer: object, more = {}) {
    const calls = backend({
      app_state: () => state('problem', { code: 'damaged' }),
      restore_look: () => restore.look,
      restore: () => answer,
      restore_side: () => state('open'),
      restore_step: () => restore.step,
      ...more,
    });
    start();
    await go('I have a backup');
    await go('Choose the backup folder');
    expect(page()).toContain('HARVEST then brings your records and documents back onto this PC.');
    await userEvent.type(screen.getByLabelText('Type the eight words from your sheet'), WORDS.join(' '));
    await go('Restore');
    await screen.findByRole('heading', { name: 'Two versions of your records' });
    return calls;
  }

  it('says where each is, when it last changed, how much it holds and what happens to the other', async () => {
    await choose(restore.choose[0]);
    const here = screen.getByRole('region', { name: 'On this PC' });
    expect(here).toHaveTextContent(/Last changed: Mar \d+, 2030 at \d+:\d\d [AP]M/);
    expect(here).toHaveTextContent('120 saved changes');
    expect(here).toHaveTextContent('If you use these, the backup stays as it is.');
    const away = screen.getByRole('region', { name: /^In the backup of Mar \d+, 2030$/ });
    expect(away).toHaveTextContent('150 saved changes');
    expect(away).toHaveTextContent('the records on this PC are put aside, not deleted');
    expect(page()).toContain('HARVEST itself cannot switch back later.');
  });

  it('shows the number of documents', async () => {
    const [parted] = restore.choose;
    await choose({ ...parted, here: { ...parted.here, documents: 41 } });
    const here = screen.getByRole('region', { name: 'On this PC' });
    expect(here).toHaveTextContent('41 documents');
  });

  it.each([
    ['Use the records on this PC', 'here', 'stays in its folder, not deleted'],
    ['Use the records in the backup', 'backup', 'are set aside on this PC, not deleted'],
  ])('asks once more after "%s"', async (name, side, consequence) => {
    const calls = await choose(restore.choose[0]);
    await go(name);
    expect(sent(calls, 'restore_side')).toEqual([]);
    expect(page()).toContain(consequence);
    await go('Go back to the choice');
    await go(name);
    await go('Yes, use these');
    expect(sent(calls, 'restore_side')).toEqual([{ side }]);
  });

  it('offers to try the unreadable records again', async () => {
    const calls = await choose(restore.choose[1]);
    await go('Try the records on this PC again');
    await go('Yes, try again');
    expect(sent(calls, 'restore_side')).toEqual([{ side: 'here' }]);
  });
});

describe('01R2: backup and folder problems are in Needs you', () => {
  const late = { ...BACKUP, label: 'a', at: 1_900_000_000 };
  const problems: [string, Partial<Status>, string, string, [string, object] | null][] = [
    ['no place', { backup: { ...BACKUP, code: 'backup_none' } }, CODES.backup_none, 'Choose a place', ['choose_place', { which: 'backup' }]],
    ['late', { backup: { ...late, code: 'backup_late', late: true } }, 'Check that the backup place can be reached', 'Back up now', ['backup_now', {}]],
    ['drive gone for long', { backup: { ...late, code: 'backup_place_missing', late: true } }, CODES.backup_place_missing, 'Back up now', ['backup_now', {}]],
    ['never made', { backup: { ...late, at: null, code: 'backup_failed' } }, CODES.backup_failed, 'Back up now', ['backup_now', {}]],
    ['full for long', { backup: { ...late, code: 'backup_full', late: true } }, CODES.backup_full, 'Choose another place', ['choose_place', { which: 'backup' }]],
    ['no sheet', { backup: { ...late, code: 'backup_no_sheet' } }, CODES.backup_no_sheet, 'Back up now', ['backup_now', {}]],
    ['a fault', { backup: { ...late, code: 'records_fault' } }, 'The check of the backup found a fault', 'Check backup', ['check_backup', {}]],
    ['inbox gone', { inbox: { label: 'a', state: 'folder_missing', waiting: 0 } }, 'cannot find your inbox folder', 'Choose the inbox folder', ['choose_place', { which: 'inbox' }]],
    ['Drive gone', { watched: { label: 'a', state: 'folder_missing', waiting: 0 } }, CODES.folder_missing, 'Choose the Drive folder', ['choose_place', { which: 'watched' }]],
    ['too many', { watched: { label: 'a', state: 'too_many_files', waiting: 0 } }, CODES.too_many_files, 'Choose the Drive folder', ['choose_place', { which: 'watched' }]],
  ];

  it.each(problems)('%s: counted, told, and one button that works on it', async (_, more, text, button, call) => {
    const good = { ...late, code: 'backup_good' as const };
    const calls = backend(opened({
      intake_status: () => quiet({ backup: good, ...more }),
      choose_place: () => ({ code: 'nothing_chosen' }),
      backup_now: () => quiet(),
      check_backup: () => quiet(),
    }));
    start();
    await go('Documents, 1 needs you');
    const list = await needs();
    expect(list).toHaveTextContent(text);
    await userEvent.click(within(list).getByRole('button', { name: button }));
    if (call) expect(sent(calls, call[0])).toEqual([call[1]]);
  });

  it.each(['backup_place_missing', 'backup_failed', 'backup_full'] as const)('does not count %s before the backup is late', async (code) => {
    backend(opened({ intake_status: () => quiet({ backup: { ...late, code } }) }));
    start();
    await go('Documents');
    expect(screen.queryByRole('region', { name: /^Needs you/ })).not.toBeInTheDocument();
  });

  it('marks trouble in the status bar and in Settings', async () => {
    backend(opened({ settings: () => ({ ...FIRST, backup: 'a', code: null }), intake_status: () => quiet({ backup: { ...late, code: 'backup_no_sheet' }, watched: { label: 'a', state: 'folder_missing', waiting: 0 } }) }));
    start();
    await screen.findByText(/No backup can be made/);
    expect([...bar().querySelectorAll('.warn')].map((e) => e.textContent)).toEqual(['Google Drive: not found', 'No backup can be made']);
    await go('Settings');
    expect((await screen.findByText(CODES.backup_no_sheet, { selector: '.state' }))).toHaveClass('warn');
  });
});

describe('01R3 and 01R4: questions in his words', () => {
  async function ask(question: object, rows: DocumentRow[] = []) {
    const calls = backend(opened({ questions: () => [question], documents: () => rows, answer: () => ({ click: null }) }));
    start();
    await go(/^Documents/);
    await go('Answer');
    return calls;
  }

  it('asks whether it is an account he has, and shows what is known of it', async () => {
    const account = { ...ACCOUNT, ask: 'a1', accounts: [{ id: 'urn:harvest:account/1', ending: '1111', kind: 'two-date-card', from: '2025-02-21', to: '2025-03-20' }] };
    const calls = await ask(account);
    const list = await needs();
    expect(list).toHaveTextContent('This statement shows a number ending 4417 that HARVEST has not seen before. Is it one of your accounts?');
    expect(list).toHaveTextContent('Card · Files from Feb 21 to Mar 20, 2025');
    expect(list).not.toHaveTextContent('two-date-card');
    expect(list).toHaveTextContent('You can undo this straight afterwards.');
    expect(screen.getByRole('button', { name: 'Save answer' })).toHaveAccessibleDescription('Choose one first.');
    await userEvent.click(screen.getByRole('radio', { name: /^Yes\. It is the account ending 1111, under a new number\./ }));
    expect(screen.getByRole('radio', { name: /No\. It is a different account\. HARVEST starts a new one for it\./ })).not.toBeChecked();
    await go('Save answer');
    expect(sent(calls, 'answer')).toEqual([{ id: ACCOUNT.id, answer: { account: 'urn:harvest:account/1' }, ask: 'a1' }]);
  });

  it.each([
    [REPLACES, 'May statement.pdf looks like a newer copy of earlier.pdf. Only one of them can count.', 'Count May statement.pdf', true],
    [OVERLAPS, 'May statement.pdf covers some of the same days as earlier.pdf. Only one of them can count.', 'Count earlier.pdf', false],
  ])('names both files, and sends only after Save', async (question, text, pick, replace) => {
    const calls = await ask({ ...question, name: 'May statement.pdf' });
    expect(await needs()).toHaveTextContent(text);
    expect(screen.queryByRole('radio', { name: /both/i })).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('radio', { name: pick }));
    expect(sent(calls, 'answer')).toEqual([]);
    await go('Save answer');
    expect(sent(calls, 'answer')).toEqual([{ id: question.id, ask: question.ask, answer: { replace } }]);
  });

  it('tells two files of one name apart', async () => {
    await ask({ ...REPLACES, name: 'May.pdf', other: 'May.pdf' });
    expect(screen.getByRole('radio', { name: 'Count May.pdf (the new one)' })).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: 'Count May.pdf (the earlier one)' })).toBeInTheDocument();
  });

  it('shows the words on the paper beside date and amount', async () => {
    const lines = [{ ...REPEAT.lines![0], text: 'AN INVENTED SHOP' }, { ...REPEAT.lines![1], text: 'ANOTHER SHOP' }];
    await ask({ ...REPEAT, lines });
    const list = await needs();
    expect(list).toHaveTextContent('A charge in this file looks like one already in your records. Is it the same charge, or did you pay twice?');
    expect(within(list).getByRole('group', { name: 'Mar 4, 2025, $12.50, AN INVENTED SHOP' })).toBeInTheDocument();
    expect(within(list).getByRole('radio', { name: 'Two separate charges. Count both.' })).toBeInTheDocument();
    expect(list).toHaveTextContent('Mar 4, 2025, $12.50, ANOTHER SHOP is also on a statement that already counts. HARVEST counts it separately.');
  });

  it('says when the question has changed, with the new one and nothing chosen', async () => {
    let question = { ...ACCOUNT, ask: 'a1' };
    backend(opened({
      questions: () => [question],
      answer: () => {
        question = { ...ACCOUNT, ask: 'a2', ending: '9999' };
        return { code: 'question_changed' };
      },
    }));
    start();
    await go(/^Documents/);
    await go('Answer');
    await userEvent.click(screen.getByRole('radio', { name: /^No\./ }));
    await go('Save answer');
    expect(await screen.findByText('This question has changed. Please look again.')).toBeInTheDocument();
    expect(await screen.findByText(/a number ending 9999/)).toBeInTheDocument();
    expect(screen.getByRole('radio', { name: /^No\./ })).not.toBeChecked();
  });
});

describe('01R5: stop counting, count again, and the Drive folder', () => {
  it('says what it does, and offers the way back', async () => {
    const calls = backend(opened({
      documents: () => [ROWS[0], { ...ROWS[1], code: 'out' }],
      remove_document: () => ({ click: 'urn:harvest:click/1' }),
      count_again: () => ({ click: 'urn:harvest:click/2' }),
    }));
    start();
    await go(/^Documents/);
    await go(ROWS[0].name);
    const panel = () => screen.getByRole('complementary');
    expect(within(panel()).queryByRole('button', { name: 'Remove' })).not.toBeInTheDocument();
    await userEvent.click(within(panel()).getByRole('button', { name: 'Stop counting' }));
    expect(await screen.findByText(`${ROWS[0].name} is no longer counted. HARVEST keeps the stored copy.`)).toBeInTheDocument();
    await go(ROWS[1].name);
    await userEvent.click(within(panel()).getByRole('button', { name: 'Take it back in' }));
    expect(sent(calls, 'count_again')).toEqual([{ id: ROWS[1].id, ask: undefined, year: 2031 }]);
  });

  it('says what Pause and stopping do', async () => {
    backend(opened({ settings: () => ({ ...FIRST, watched: 'a › b', paused: true }) }));
    start();
    await go('Settings');
    const card = await screen.findByRole('region', { name: 'Google Drive folder' });
    expect(card).toHaveTextContent('Stop using this folder: HARVEST forgets the folder. Files already added stay in your records, and nothing in Google Drive is changed.');
    expect(within(card).getByRole('button', { name: 'Start watching again' })).toBeInTheDocument();
    expect(within(card).getByRole('button', { name: 'Stop using this folder' })).toBeInTheDocument();
  });
});

describe('01R6: focus after an answer', () => {
  it.each([[2, 'Answer'], [1, 'Documents']])('with %i questions goes to the next thing, never to Undo', async (n, target) => {
    let left = [ACCOUNT, { ...REPLACES, id: 'urn:harvest:document/02' }].slice(0, n);
    const calls = backend(opened({
      questions: () => left,
      answer: () => {
        left = left.slice(1);
        return { click: 'urn:harvest:click/1' };
      },
      undo: () => ({ click: null }),
    }));
    start();
    await go(/^Documents/);
    await userEvent.click((await screen.findAllByRole('button', { name: 'Answer' }))[0]);
    await userEvent.click(screen.getByRole('radio', { name: /^No\./ }));
    screen.getByRole('button', { name: 'Save answer' }).focus();
    await userEvent.keyboard('{Enter}');
    await screen.findByRole('button', { name: 'Undo' });
    const next = n > 1 ? screen.getByRole('button', { name: target }) : screen.getByRole('heading', { level: 1, name: target });
    await expect.poll(() => document.activeElement).toBe(next);
    await userEvent.keyboard('{Enter}');
    expect(sent(calls, 'undo')).toEqual([]);
  });
});

describe('01R7 to 01R9', () => {
  it('never tells him to go to Settings while he is there', async () => {
    backend(opened({ settings: () => ({ ...FIRST, code: null }), intake_status: () => (intake as unknown as Status[])[0] }));
    start();
    await go('Settings');
    expect(await screen.findByText('No backup yet. Choose a place for it below.')).toBeInTheDocument();
  });

  it('claims nothing was added when there is nothing, and words a file that could not be copied', async () => {
    backend(opened({ intake_status: () => quiet({ not_taken: [{ name: 'a.pdf', code: 'io' }] }), settings: () => FIRST }));
    start();
    await go(/^Documents/);
    expect(await screen.findByText('HARVEST could not copy this file. Add it again.')).toBeInTheDocument();
    expect(page()).not.toContain(CODES.io);
    expect(page()).not.toContain('has been added.');
    expect(await screen.findByText(/is added by itself\.$/)).toBeInTheDocument();
  });

  it('shows eight things and offers the rest', async () => {
    backend(opened({ intake_status: () => quiet({ backup: { ...BACKUP, label: 'a' }, not_taken: Array.from({ length: 12 }, (_, i) => ({ name: `a${i}.zip`, code: 'archive' as const })) }) }));
    start();
    await go(/^Documents/);
    const list = await needs();
    expect(within(list).getAllByRole('listitem')).toHaveLength(8);
    await go('Show all 12');
    expect(within(list).getAllByRole('listitem')).toHaveLength(12);
  });
});

describe('what the engine says now', () => {
  const line = (name: string) => screen.getByText(name).closest('li')!;

  it('offers Dismiss only where the line carries it, and sends that back', async () => {
    const calls = backend(opened({
      intake_status: () => quiet({ not_taken: [{ name: 'held.pdf', code: 'unreadable' }, { name: 'gone.pdf', code: 'not_found', dismiss: 'aa11' }] }),
      dismiss_dropped: () => quiet(),
    }));
    start();
    await go(/^Documents/);
    await needs();
    expect(within(line('held.pdf')).queryByRole('button')).not.toBeInTheDocument();
    expect(line('held.pdf')).toHaveTextContent(CODES.unreadable);
    expect(line('gone.pdf')).toHaveTextContent(CODES.not_found);
    await userEvent.click(within(line('gone.pdf')).getByRole('button', { name: /Dismiss/ }));
    expect(sent(calls, 'dismiss_dropped')).toEqual([{ dismiss: 'aa11' }]);
  });

  it.each(['list_unread', 'list_lost', 'part_stopped'] as const)('%s: says what is safe and what to do', async (pause) => {
    backend(opened({ intake_status: () => quiet({ pause }) }));
    start();
    await go('Documents, 1 needs you');
    const list = await needs();
    expect(list).toHaveTextContent(CODES[pause]);
    expect(list).toHaveTextContent('Your stored documents and records are safe.');
    expect(list).toHaveTextContent(/Close HARVEST and open it again\. If this comes back, tell the person who looks after HARVEST\./);
    expect(page()).not.toContain('has been added.');
  });

  it('gives no Answer button while the file is still read, and asks again', async () => {
    let question: object = { ...ACCOUNT, code: 'still_reading', accounts: null };
    backend(opened({ questions: () => [question] }));
    start();
    await go(/^Documents/);
    expect(await needs()).toHaveTextContent(CODES.still_reading);
    expect(screen.queryByRole('button', { name: 'Answer' })).not.toBeInTheDocument();
    question = ACCOUNT;
    expect(await screen.findByRole('button', { name: 'Answer' }, { timeout: 4000 })).toBeInTheDocument();
  });

  async function countAgain(name: string, other: string) {
    const row = { ...ROWS[0], name, code: 'out' as const };
    const question = { ...REPLACES, id: row.id, name, other, ask: 'q1' };
    const calls = backend(opened({
      documents: () => [row],
      count_again: (args) => ((args as { ask?: string }).ask ? { click: 'urn:harvest:click/1' } : { code: 'replaces', question }),
    }));
    start();
    await go(/^Documents/);
    await go(name);
    await go('Take it back in');
    expect(await screen.findByText(`${other} counts now in place of ${name}. Only one of them can count.`)).toBeInTheDocument();
    return { calls, id: row.id };
  }

  it('asks which of the two counts before anything is taken out', async () => {
    const { calls, id } = await countAgain('May.pdf', 'May, corrected.pdf');
    await userEvent.click(screen.getByRole('radio', { name: 'Count May.pdf' }));
    expect(sent(calls, 'count_again')).toHaveLength(1);
    await go('Save answer');
    expect(sent(calls, 'count_again')[1]).toEqual({ id, ask: 'q1', year: 2031 });
    expect(await screen.findByText('May.pdf is back in.')).toBeInTheDocument();
  });

  it('changes nothing when he keeps the one that counts', async () => {
    const { calls } = await countAgain('May.pdf', 'May.pdf');
    await userEvent.click(screen.getByRole('radio', { name: 'Count May.pdf (the one counting now)' }));
    await go('Save answer');
    expect(sent(calls, 'count_again')).toHaveLength(1);
    expect(await screen.findByText('Nothing was changed.')).toBeInTheDocument();
  });
});

describe('emptying the inbox', () => {
  const BIN = 'HARVEST keeps its own copy. With this on, a statement that is read, counted and backed up is moved from the inbox to the Recycle Bin.';

  it('says what the tick does under the tick, and nothing about the bin on Documents', async () => {
    backend(opened({ settings: () => ({ ...FIRST, empty_inbox: false }) }));
    start();
    await go(/^Documents/);
    await screen.findByText(/is added by itself\.$/);
    expect(page()).not.toContain('Recycle Bin');
    await go('Settings');
    expect(await screen.findByText(BIN)).toBeInTheDocument();
    expect(screen.getByRole('checkbox')).not.toBeChecked();
  });

  it('says on a document that he put its file back, and that a copy was there', async () => {
    backend(opened({ documents: () => [{ ...ROWS[0], put_back: true, copy: true }, { ...ROWS[1], put_back: false, copy: false }] }));
    start();
    await go(/^Documents/);
    await go(ROWS[0].name);
    const panel = () => screen.getByRole('complementary');
    expect(panel()).toHaveTextContent('You put this file back in the inbox. HARVEST leaves it there.');
    expect(panel()).toHaveTextContent('A copy of this file was in the inbox too.');
    await go('Close');
    await go(ROWS[1].name);
    expect(panel()).not.toHaveTextContent(/put this file back|A copy of this file/);
  });

  it('names the folder that "Dismiss" gives up', async () => {
    const calls = backend(opened({
      intake_status: () => quiet({ not_taken: [{ name: 'a.pdf', code: 'unreadable', dismiss: 'd1', folder: 'papers' }] }),
      dismiss_dropped: () => quiet(),
    }));
    start();
    await go(/^Documents/);
    await go('Dismiss the folder papers');
    expect(sent(calls, 'dismiss_dropped')).toEqual([{ dismiss: 'd1' }]);
  });
});
