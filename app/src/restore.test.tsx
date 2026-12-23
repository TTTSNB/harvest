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
    await screen.findByRole('button', { name: 'Continue' });
    const before = sent(calls, 'setup_begin').length;
    await userEvent.click(button('I have a backup'));
    await heading('Restore from a backup');
    expect(page().toLowerCase()).not.toContain('abandon');
    await userEvent.click(button('Back'));
    await heading('Print your recovery sheet');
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

  it('shows what was restored: missing documents and the backups passed over', async () => {
    await toWords({ restore: () => contract.restored, intake_status: () => new Promise(() => {}) });
    await submit();
    await heading(/^Overview/);
    expect(page()).toContain('Your records are back. 2 documents were not in the backup.');
    expect(page()).toMatch(/Restored from the backup of Mar \d+, 2030/);
    expect(page()).toContain('was damaged');
    expect(page()).toContain('was made by a newer HARVEST');
    expect(page()).toContain('did not pass a check');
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
    ['parted', PARTED, 'Keep what is on this PC', 'here'],
    ['live_unread', UNREAD, 'Use the backup', 'backup'],
  ])('%s: compares them plainly, with neither chosen', async (_, choose, name, side) => {
    const calls = await toWords({ restore: () => choose, restore_side: () => state('open') });
    await submit();
    await heading('Which records should HARVEST keep?');
    expect(screen.queryByLabelText(FIELD)).not.toBeInTheDocument();
    expect(page()).toContain('150 entries');
    expect(page()).toMatch(/Last day: Mar \d+, 2030/);
    expect(page()).toContain(side === 'here' ? '120 entries' : 'cannot be read just now');
    expect(page()).toContain('Nothing is deleted.');
    for (const b of ['Keep what is on this PC', 'Use the backup']) {
      expect(button(b)).not.toHaveClass('primary');
      expect(button(b)).not.toHaveFocus();
    }
    await userEvent.click(button(name));
    expect(sent(calls, 'restore_side')).toEqual([{ side }]);
    await heading(/^Overview/);
  });

  it('asks again when the records here cannot be read just now', async () => {
    await toWords({ restore: () => PARTED, restore_side: () => ({ code: 'records_unread' }) });
    await submit();
    await userEvent.click(await screen.findByRole('button', { name: 'Keep what is on this PC' }));
    expect(await screen.findByRole('alert')).toHaveTextContent(CODES.records_unread);
    expect(button('Use the backup')).toBeEnabled();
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
