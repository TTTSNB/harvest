// U2: restore, from set-up and from the problem screens, with the answers of the contract file.
import { screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import contract from './contract/restore.json';
import setup from './contract/setup.json';
import type { Code } from './ipc';
import { CODES } from './messages';
import { WORDS, backend, opened, start, state, type Call } from './testing';

const [PARTED, UNREAD, FILE] = contract.choose;
const page = () => document.body.textContent ?? '';
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);
const button = (name: string) => screen.getByRole('button', { name });
const heading = (name: string | RegExp) => screen.findByRole('heading', { level: 1, name });
const FIELD = 'Type the eight words from your sheet';

async function begin(more: Parameters<typeof backend>[0] = {}) {
  const calls = backend({
    app_state: () => state('problem', { code: 'damaged' }),
    restore_look: () => contract.look,
    restore_step: () => contract.step,
    ...more,
  });
  start();
  await userEvent.click(await screen.findByRole('button', { name: 'I have a backup' }));
  await heading('Restore from a backup');
  return calls;
}
async function toWords(more: Parameters<typeof backend>[0] = {}) {
  const calls = await begin(more);
  await userEvent.click(button('Choose the backup folder'));
  await userEvent.type(await screen.findByLabelText(FIELD), WORDS.join(' '));
  return calls;
}
const submit = () => userEvent.click(button('Restore'));

describe('where restore is offered', () => {
  it.each(['damaged', 'no_key_possible', 'records_gone'] as const)('on %s', async (code) => {
    await begin({ app_state: () => state('problem', { code }) });
  });

  it.each(['busy', 'newer', 'io'] as const)('not on %s', async (code) => {
    backend({ app_state: () => state('problem', { code }) });
    start();
    await heading('HARVEST could not open');
    expect(screen.queryByRole('button', { name: 'I have a backup' })).not.toBeInTheDocument();
  });

  it('on set-up, which keeps its words for when he comes back', async () => {
    const calls = backend({ app_state: () => state('first_run'), setup_begin: () => setup });
    start();
    await screen.findByRole('button', { name: 'Start' });
    const before = sent(calls, 'setup_begin').length;
    await userEvent.click(button('I have a backup'));
    await heading('Restore from a backup');
    expect(page().toLowerCase()).not.toContain('abandon');
    await userEvent.click(button('Back'));
    await heading('Welcome to HARVEST');
    expect(sent(calls, 'setup_begin')).toHaveLength(before);
  });

  it('goes back to the problem, and only then looks again, which lifts the capture protection', async () => {
    const onPage: number[] = [];
    await toWords({
      app_state: () => {
        onPage.push(document.querySelectorAll('#words').length);
        return state('problem', { code: 'damaged' });
      },
    });
    const before = onPage.length;
    await userEvent.click(button('Back'));
    await heading('HARVEST could not open');
    await waitFor(() => expect(onPage.length).toBe(before + 1));
    expect(onPage[before]).toBe(0);
  });
});

describe('the words', () => {
  it('says which sheet, offers the earlier backups, and sends the one chosen', async () => {
    const calls = await toWords({ restore: () => contract.restored });
    expect(page()).toContain('Look for sheet number 1111-1111.');
    const choices = screen.getByLabelText('Which backup');
    expect(within(choices).getAllByRole('option')).toHaveLength(2);
    await userEvent.selectOptions(choices, String(contract.look.made[1]));
    const field = screen.getByLabelText(FIELD);
    expect(field).toHaveAttribute('spellcheck', 'false');
    expect(field).toHaveAttribute('autocomplete', 'off');
    await submit();
    await heading(/^Overview/);
    expect(sent(calls, 'restore')).toEqual([{ made: contract.look.made[1], typed: WORDS.join(' ') }]);
    for (const word of ['abandon', 'liar', 'coach']) expect(document.body.innerHTML.toLowerCase()).not.toContain(word);
  });

  it('says beside a backup that it was kept when he started over or went back', async () => {
    await toWords({ restore: () => contract.restored });
    const options = within(screen.getByLabelText('Which backup')).getAllByRole('option');
    expect(options[1]).toHaveTextContent('made before you started over or went back');
    expect(options[0]).not.toHaveTextContent('made before');
  });

  it('shows what was restored: missing documents and the backups passed over', async () => {
    await toWords({ restore: () => contract.restored, intake_status: () => new Promise(() => {}) });
    await submit();
    await heading(/^Overview/);
    expect(page()).toContain('Your records are back. 2 documents were not in the backup.');
    expect(page()).toMatch(/Restored from the backup of Mar \d+, 2030/);
    expect(page()).toContain('was damaged');
    expect(page()).toContain('was made by a newer HARVEST');
    expect(page()).toContain('did not pass a check');
    expect(page()).toContain('New papers are numbered from P1013 on, so that no number is used twice.');
  });

  it('says which places are on again, in plain words and with no path', async () => {
    await toWords({ restore: () => contract.restored, intake_status: () => new Promise(() => {}) });
    await submit();
    await heading(/^Overview/);
    expect(page()).toContain('Backups go to My Drive \u203a HARVEST backup again.');
    expect(page()).toContain('HARVEST reads new papers from My Drive \u203a HARVEST papers again.');
    expect(page()).not.toContain('Choose a place for the backup in Settings.');
  });

  it('says only the backup place when the papers folder was not there', async () => {
    await toWords({ restore: () => contract.restored_backup_only, intake_status: () => new Promise(() => {}) });
    await submit();
    await heading(/^Overview/);
    expect(page()).toContain('Backups go to My Drive \u203a HARVEST backup again.');
    expect(page()).not.toContain('HARVEST reads new papers');
  });

  it('sends him to Settings when no backup place could be set', async () => {
    await toWords({ restore: () => contract.restored_no_place, intake_status: () => new Promise(() => {}) });
    await submit();
    await heading(/^Overview/);
    expect(page()).toContain('Choose a place for the backup in Settings.');
    expect(page()).not.toContain('Backups go to');
    expect(page()).not.toContain('HARVEST reads new papers');
  });

  it('goes by whether a place is named, not by what the name looks like', async () => {
    const answer = { ...contract.restored, restored: { ...contract.restored.restored, places: { backup: '', papers: '' } } };
    await toWords({ restore: () => answer, intake_status: () => new Promise(() => {}) });
    await submit();
    await heading(/^Overview/);
    expect(page()).not.toContain('Choose a place for the backup in Settings.');
    expect(page()).toContain('HARVEST reads new papers from');
  });

  it('says nothing of places when the answer holds none', async () => {
    const { places: _, ...report } = contract.restored.restored;
    await toWords({ restore: () => ({ ...contract.restored, restored: report }), intake_status: () => new Promise(() => {}) });
    await submit();
    await heading(/^Overview/);
    expect(page()).not.toContain('Settings.');
    expect(page()).not.toContain('again.');
  });

  it.each(contract.refused.filter((r) => r.code !== 'nothing_chosen').map((r) => [r.code as Code, r] as const))('keeps the form after %s', async (code, refusal) => {
    await toWords({ restore: () => refusal });
    await submit();
    expect(await screen.findByRole('alert')).toHaveTextContent(code === 'code_word' ? /Word 3 is not one/ : CODES[code].replace('{sheet}', '1111-1111').replace('{at}', ''));
    expect(screen.getByLabelText(FIELD)).toHaveValue(WORDS.join(' '));
  });

  it.each(['backup_not_found', 'nothing_chosen'] as const)('stays at the folder after %s', async (code) => {
    await begin({ restore_look: () => ({ code }) });
    await userEvent.click(button('Choose the backup folder'));
    if (code === 'backup_not_found') expect(await screen.findByRole('alert')).toHaveTextContent(CODES[code]);
    expect(button('Choose the backup folder')).toBeEnabled();
    expect(page()).not.toContain(CODES.nothing_chosen);
  });

  it('shows how far it is, asking one at a time', async () => {
    let finish!: (value: unknown) => void;
    await toWords({ restore: () => new Promise((resolve) => (finish = resolve)) });
    await submit();
    expect(await screen.findByText('12 of 400 documents', undefined, { timeout: 3000 })).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: 'Restore' })).not.toBeInTheDocument();
    finish(state('open'));
    await heading(/^Overview/);
  });
});

describe('two sets of records', () => {
  it.each([
    ['parted', PARTED, 'Use the records on this PC'],
    ['live_unread', UNREAD, 'Try the records on this PC again'],
  ])('%s: compares them plainly, with neither chosen', async (_, choose, here) => {
    await toWords({ restore: () => choose });
    await submit();
    await heading('Two versions of your records');
    expect(screen.queryByLabelText(FIELD)).not.toBeInTheDocument();
    expect(page()).toContain('150 saved changes');
    expect(page()).toContain('Nothing is deleted.');
    for (const b of [here, 'Use the records in the backup']) {
      expect(button(b)).not.toHaveClass('primary');
      expect(button(b)).not.toHaveFocus();
    }
  });

  it('asks again when the records here cannot be read just now', async () => {
    await toWords({ restore: () => PARTED, restore_side: () => ({ code: 'records_unread' }) });
    await submit();
    await userEvent.click(await screen.findByRole('button', { name: 'Use the records on this PC' }));
    await userEvent.click(button('Yes, use these'));
    expect(await screen.findByRole('alert')).toHaveTextContent(CODES.records_unread);
    expect(button('Use the records in the backup')).toBeEnabled();
  });
});

describe('a file of the backup that cannot be read', () => {
  it.each([['Try again', false], ['Go on without it', true]])('%s', async (name, without) => {
    const calls = await toWords({ restore: () => FILE, restore_again: () => state('open') });
    await submit();
    expect(await screen.findByText(CODES.file_unread)).toBeInTheDocument();
    await userEvent.click(button(name));
    expect(sent(calls, 'restore_again')).toEqual([{ without }]);
    await heading(/^Overview/);
  });
});

it('asks where things stand when restore is no longer offered', async () => {
  let open = false;
  await toWords(opened({
    app_state: () => (open ? state('open') : state('problem', { code: 'damaged' })),
    restore: () => {
      open = true;
      return { code: 'wrong_state' };
    },
    restore_look: () => contract.look,
  }));
  await submit();
  await heading(/^Overview/);
});

describe('F8: the numbers of restoring', () => {
  const said = (number: string) => `On the phone? Say: step ${number}.`;
  const numbers = () => screen.getAllByText(/^On the phone\? Say: step/).map((e) => e.textContent);

  it('says R.1 at the folder, R.2 at the words, R.3 at the two versions and R.4 at the file', async () => {
    await begin({ restore: () => PARTED });
    expect(numbers()).toEqual([said('R.1')]);
    await userEvent.click(button('Choose the backup folder'));
    await screen.findByLabelText(FIELD);
    expect(numbers()).toEqual([said('R.2')]);
    await submit();
    await heading('Two versions of your records');
    expect(numbers()).toEqual([said('R.3')]);
    expect(screen.getByRole('button', { name: 'Report a problem' })).toBeInTheDocument();
  });

  it('says R.4 at the file that could not be read', async () => {
    await toWords({ restore: () => FILE });
    await submit();
    await screen.findByText(CODES.file_unread);
    expect(numbers()).toEqual([said('R.4')]);
  });

  it('says R.5 while it works', async () => {
    await toWords({ restore: () => new Promise(() => {}) });
    await submit();
    await screen.findByText('12 of 400 documents', undefined, { timeout: 3000 });
    expect(numbers()).toEqual([said('R.5')]);
  });
});
