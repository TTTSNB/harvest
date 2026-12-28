// U1: Settings, driven by the contract files.
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import contract from './contract/settings.json';
import type { BackupState, Settings } from './ipc';
import { CODES } from './messages';
import { backend, opened, quiet, start, type Call } from './testing';

const [FIRST, CHOSEN, CLOUD] = contract.settings as unknown as Settings[];
const [ONEDRIVE, GOOGLE] = contract.asked;
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);

async function show(settings: Settings, more: Parameters<typeof opened>[0] = {}) {
  const calls = backend(opened({ settings: () => settings, ...more }));
  start();
  await userEvent.click(await screen.findByRole('button', { name: 'Settings' }));
  await screen.findByRole('heading', { level: 2, name: 'Backup' });
  return calls;
}
const panel = (name: string) => screen.getByRole('region', { name });
const button = (where: string, name: string) => within(panel(where)).getByRole('button', { name });
const backup = (more: Partial<BackupState>) => () => quiet({ backup: { label: 'Backups › Stick', code: 'backup_good', at: 1_900_000_000, late: false, missing: 0, ...more } });

describe('before anything is chosen', () => {
  it('shows the inbox and offers the two places', async () => {
    const calls = await show(FIRST, { choose_place: () => ({ code: 'nothing_chosen' }), intake_status: () => quiet({ backup: { label: null, code: 'backup_none', at: null, late: false, missing: 0 } }) });
    expect(panel('Inbox folder')).toHaveTextContent('Documents › HARVEST Inbox');
    expect(within(panel('Inbox folder')).getByRole('checkbox')).toBeChecked();
    expect(await within(panel('Backup')).findByText('No backup yet. Choose a place for it below.')).toBeInTheDocument();
    expect(button('Backup', 'Back up now')).toBeDisabled();
    expect(button('Backup', 'Check backup')).toBeDisabled();
    await userEvent.click(button('Backup', 'Choose a place'));
    await userEvent.click(button('Google Drive folder', 'Choose folder'));
    await userEvent.click(button('Inbox folder', 'Change'));
    expect(sent(calls, 'choose_place')).toEqual([{ which: 'backup' }, { which: 'watched' }, { which: 'inbox' }]);
    expect(screen.queryByText('Nothing was chosen.')).not.toBeInTheDocument();
  });

  it.each(['place_overlap', 'place_unusable'] as const)('says %s where the folder was chosen', async (code) => {
    await show(FIRST, { choose_place: () => ({ code }) });
    await userEvent.click(button('Backup', 'Choose a place'));
    expect(await within(panel('Backup')).findByRole('alert')).toHaveTextContent(CODES[code]);
    expect(within(panel('Inbox folder')).getByRole('alert')).toBeEmptyDOMElement();
  });

  it('turns the Recycle Bin off', async () => {
    const calls = await show(FIRST, { set_empty_inbox: () => ({ ...FIRST, empty_inbox: false }) });
    await userEvent.click(within(panel('Inbox folder')).getByRole('checkbox'));
    expect(sent(calls, 'set_empty_inbox')).toEqual([{ on: false }]);
    expect(within(panel('Inbox folder')).getByRole('checkbox')).not.toBeChecked();
  });
});

describe('with the places chosen', () => {
  it('shows them, says when the folders were lost, and works the buttons', async () => {
    const calls = await show(CHOSEN, {
      intake_status: backup({}),
      backup_now: () => quiet(),
      check_backup: () => quiet(),
      set_paused: () => quiet(),
      forget_place: () => ({ ...CHOSEN, watched: null }),
    });
    expect(screen.getByText(CODES.settings_lost)).toBeInTheDocument();
    expect(panel('Backup')).toHaveTextContent('Backups › Stick');
    expect(await within(panel('Backup')).findByText(/^Last backup Mar \d+, 2030 at .*\.$/)).toBeInTheDocument();
    expect(panel('Google Drive folder')).toHaveTextContent('My Drive › HARVEST');
    await userEvent.click(button('Backup', 'Back up now'));
    await userEvent.click(button('Backup', 'Check backup'));
    await userEvent.click(button('Google Drive folder', 'Start watching again'));
    await userEvent.click(button('Google Drive folder', 'Stop using this folder'));
    expect(calls.map(([c]) => c).filter((c) => ['backup_now', 'check_backup', 'set_paused', 'forget_place'].includes(c))).toEqual(['backup_now', 'check_backup', 'set_paused', 'forget_place']);
    expect(sent(calls, 'set_paused')).toEqual([{ paused: false }]);
    expect(sent(calls, 'forget_place')).toEqual([{ which: 'watched' }]);
    expect(button('Google Drive folder', 'Choose folder')).toBeInTheDocument();
  });

  it.each([
    ['backup_running', {}, 'Making a backup.'],
    ['backup_none', { at: null }, 'No backup yet.'],
    ['backup_place_missing', {}, CODES.backup_place_missing],
    ['backup_full', {}, CODES.backup_full],
    ['backup_no_sheet', {}, CODES.backup_no_sheet],
    ['backup_failed', {}, CODES.backup_failed],
    ['records_fault', {}, 'The check of the backup found a fault. Please tell the person who looks after HARVEST.'],
    ['documents_missing', { missing: 3 }, '3 stored documents are missing. They are marked in Documents. Everything else is backed up.'],
  ] as const)('says %s', async (code, more, text) => {
    await show(CHOSEN, { intake_status: backup({ code, ...more }) });
    expect(await within(panel('Backup')).findByText(text)).toBeInTheDocument();
  });

  it.each([
    [{ at: 1_900_000_100, mended: 0, damaged: false }, /^Checked Mar \d+, 2030 at .*\. No fault found\.$/],
    [{ at: 1_900_000_100, mended: 3, damaged: false }, /^Checked Mar \d+, 2030 at .*\. 3 documents were missing or damaged and were copied again\. The backup is whole\.$/],
    [{ at: 1_900_000_100, mended: 1, damaged: false }, /^Checked Mar \d+, 2030 at .*\. 1 document was missing or damaged and was copied again\. The backup is whole\.$/],
    [{ at: 1_900_000_100, mended: 0, damaged: true }, /^Checked Mar \d+, 2030 at .*\. The newest copy of your records did not open, an earlier one did\. Press Back up now, then Check backup again\.$/],
    [{ at: 1_900_000_100, mended: 2, damaged: true }, /^Checked Mar \d+, 2030 at .*\. The newest copy of your records did not open, an earlier one did\. Press Back up now, then Check backup again\.$/],
  ])('says what the check found: %j', async (checked, text) => {
    await show(CHOSEN, { intake_status: backup({ checked }) });
    expect(await within(panel('Backup')).findByText(text)).toBeInTheDocument();
  });

  it('says nothing of a check that has not been made, or ended in a fault', async () => {
    await show(CHOSEN, { intake_status: backup({ code: 'records_fault' }) });
    expect(await within(panel('Backup')).findByText('The check of the backup found a fault. Please tell the person who looks after HARVEST.')).toBeInTheDocument();
    expect(panel('Backup')).not.toHaveTextContent('Checked');
  });

  it('counts the days without a backup, and says who uploads a backup in Drive', async () => {
    await show({ ...CHOSEN, backup: 'My Drive › HARVEST backups' }, {
      intake_status: backup({ code: 'backup_late', late: true, at: Math.floor(Date.now() / 1000) - 9 * 86_400 - 5 }),
    });
    expect(await within(panel('Backup')).findByText('No backup for 9 days. Check that the backup place can be reached, then press Back up now.')).toBeInTheDocument();
    expect(panel('Backup')).toHaveTextContent('Google Drive uploads it when you are online.');
  });
});

// T8 (W4-release): the inbox keeps out of OneDrive, and he is asked when he picks a folder that is copied.
describe('an inbox in a cloud', () => {
  it('says so in one sentence, offers another folder, and says nothing where there is no cloud', async () => {
    const calls = await show({ ...CLOUD, code: null }, { choose_place: () => ({ code: 'nothing_chosen' }) });
    expect(within(panel('Inbox folder')).getByText('OneDrive copies this folder to the internet.')).toBeInTheDocument();
    await userEvent.click(button('Inbox folder', 'Choose another folder'));
    expect(sent(calls, 'choose_place')).toEqual([{ which: 'inbox' }]);
    expect(panel('Inbox folder')).toHaveTextContent('Documents › HARVEST Inbox');
  });

  it('has no such sentence or button where the inbox is not copied', async () => {
    await show(FIRST);
    expect(panel('Inbox folder')).not.toHaveTextContent('copies this folder');
    expect(within(panel('Inbox folder')).queryByRole('button', { name: 'Choose another folder' })).not.toBeInTheDocument();
  });

  it('tells him that Windows moved Documents, and that nothing was lost', async () => {
    await show(CLOUD);
    expect(screen.getByText(CODES.inbox_moved)).toBeInTheDocument();
    expect(CODES.inbox_moved).toMatch(/Nothing was lost\./);
  });
});

describe.each([[ONEDRIVE, 'OneDrive'], [GOOGLE, 'Google Drive']])('a folder that is copied by %#', (asked, service) => {
  const question = () => screen.getByRole('alertdialog');

  it('is asked about first, in words for the inbox, and "Use it anyway" is his right', async () => {
    const calls = await show(FIRST, { choose_place: () => asked, use_place_anyway: () => ({ ...FIRST, inbox: 'Documents › Cloud', inbox_cloud: service }) });
    await userEvent.click(button('Inbox folder', 'Change'));
    expect(question()).toHaveTextContent(`This folder is copied to the internet by ${service}. Your statements would be copied there too. Use it anyway?`);
    expect(panel('Inbox folder')).toHaveTextContent('Documents › HARVEST Inbox');
    expect(sent(calls, 'use_place_anyway')).toEqual([]);
    await userEvent.click(within(question()).getByRole('button', { name: 'Use it anyway' }));
    expect(sent(calls, 'use_place_anyway')).toEqual([{}]);
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
    expect(panel('Inbox folder')).toHaveTextContent('Documents › Cloud');
    expect(await within(panel('Inbox folder')).findByText(`${service} copies this folder to the internet.`)).toBeInTheDocument();
  });

  it('can be answered by choosing another folder, and the question goes', async () => {
    const calls = await show(FIRST, { choose_place: () => asked });
    await userEvent.click(button('Inbox folder', 'Change'));
    await userEvent.click(within(question()).getByRole('button', { name: 'Choose another folder' }));
    expect(sent(calls, 'choose_place')).toEqual([{ which: 'inbox' }, { which: 'inbox' }]);
    expect(sent(calls, 'use_place_anyway')).toEqual([]);
  });

  it('is not asked of the Drive folder or the backup', async () => {
    await show(CHOSEN, { choose_place: () => ({ ...CHOSEN }), intake_status: backup({}) });
    await userEvent.click(button('Google Drive folder', 'Change'));
    await userEvent.click(button('Backup', 'Change'));
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument();
  });
});
