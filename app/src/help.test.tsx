// W3-help H5: "Report a problem", the link that opens it, and "How it works". Every name here is invented.
import { fireEvent, screen, waitFor, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { readFileSync, readdirSync, statSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it, vi } from 'vitest';
import contract from './contract/report.json';
import restoreContract from './contract/restore.json';
import settingsContract from './contract/settings.json';
import setup from './contract/setup.json';
import type { Settings } from './ipc';
import { CODES } from './messages';
import how from './screens/help/how.json';
import { UPDATE_TEXT } from './updateMessages';
import { WORDS, backend, opened, start, state, type Call } from './testing';

const CHOSEN = settingsContract.settings[1] as unknown as Settings;
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);
const dialog = () => screen.getByRole('dialog', { name: 'Report a problem' });
const field = () => within(dialog()).getByRole('textbox', { name: 'The email' }) as HTMLTextAreaElement;
const heading = (name: string | RegExp) => screen.findByRole('heading', { level: 1, name });
const REPORT = { report_text: () => contract.text, report_open: () => ({}) };

async function inSettings(more: Parameters<typeof opened>[0] = {}) {
  const calls = backend(opened({ settings: () => CHOSEN, ...REPORT, ...more }));
  start();
  await userEvent.click(await screen.findByRole('button', { name: 'Settings' }));
  await screen.findByRole('heading', { level: 2, name: 'Help' });
  return calls;
}
const openReport = async () => {
  await userEvent.click(within(screen.getByRole('region', { name: 'Help' })).getByRole('button', { name: 'Report a problem' }));
  await screen.findByRole('dialog', { name: 'Report a problem' });
  await waitFor(() => expect(field().value).not.toBe(''));
};

describe('the dialog', () => {
  it('holds the text the app made, and what stands there is what is sent', async () => {
    const calls = await inSettings();
    await openReport();
    expect(sent(calls, 'report_text')).toEqual([{ about: { screen: 'settings' } }]);
    expect(field().value).toBe(contract.text.text);
    expect(within(dialog()).getByText('help@example.org')).toBeInTheDocument();
    expect(within(dialog()).getByText('HARVEST problem report')).toBeInTheDocument();
    await userEvent.type(field(), 'It stopped.');
    expect(field().value).toContain('It stopped.');
    expect(field().value).toContain('HARVEST 0.1.4 on Windows');
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Open my email program' }));
    expect(sent(calls, 'report_open')).toEqual([{ text: field().value }]);
    expect(await within(dialog()).findByText('Your email program should be open now. Look at the email there and press Send. If nothing opened, press Copy the text and paste it into an email.')).toBeInTheDocument();
  });

  it.each([
    ['report_no_program', 'Windows found no email program. Press Copy the text, and paste it into an email to help@example.org.'],
    ['report_long', 'This is too long to open that way. Press Copy the text, and paste it into an email to help@example.org.'],
  ] as const)('says %s, and points to Copy the text', async (code, said) => {
    await inSettings({ report_open: () => ({ code }) });
    await openReport();
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Open my email program' }));
    expect(await within(dialog()).findByText(said)).toBeInTheDocument();
    expect(within(dialog()).getByRole('button', { name: 'Copy the text' })).toBeEnabled();
  });

  it('copies the text, or selects it and says what to press', async () => {
    const written: string[] = [];
    Object.assign(navigator, { clipboard: { writeText: (t: string) => (written.push(t), Promise.resolve()) } });
    await inSettings();
    await openReport();
    await userEvent.type(field(), ' Ten words.');
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Copy the text' }));
    expect(await within(dialog()).findByText('Copied.')).toBeInTheDocument();
    expect(written).toEqual([field().value]);
    Object.assign(navigator, { clipboard: { writeText: () => Promise.reject(new Error('no')) } });
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Copy the text' }));
    expect(await within(dialog()).findByText('Press Ctrl+C to copy it.')).toBeInTheDocument();
    expect(field().selectionStart).toBe(0);
    expect(field().selectionEnd).toBe(field().value.length);
  });

  it('says that no program opened when the call itself fails, and names the keys of a Mac', async () => {
    Object.assign(navigator, { clipboard: { writeText: () => Promise.reject(new Error('no')) } });
    await inSettings({ report_open: () => { throw new Error('gone'); }, app_state: () => state('open', { system: 'macos' }) });
    await openReport();
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Open my email program' }));
    expect(await within(dialog()).findByText(/^macOS found no email program/)).toBeInTheDocument();
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Copy the text' }));
    expect(await within(dialog()).findByText('Press Command+C to copy it.')).toBeInTheDocument();
  });

  it('has no Open button and says so, when this copy has no address', async () => {
    await inSettings({ report_text: () => contract.no_address });
    await openReport();
    expect(within(dialog()).getByText('This is the whole report. This copy of HARVEST has no address to send it to. Copy it and give it to the person who looks after HARVEST.')).toBeInTheDocument();
    expect(within(dialog()).queryByRole('button', { name: 'Open my email program' })).not.toBeInTheDocument();
    expect(within(dialog()).getByRole('button', { name: 'Copy the text' })).toBeInTheDocument();
    expect(within(dialog()).queryByText(/^To$/)).not.toBeInTheDocument();
  });

  it('keeps focus inside, closes with Escape or Close, returns to the link, and forgets what he typed', async () => {
    await inSettings();
    const link = within(screen.getByRole('region', { name: 'Help' })).getByRole('button', { name: 'Report a problem' });
    await openReport();
    expect(field()).toHaveFocus();
    expect(field().selectionStart).toBe('What happened:\n'.length);
    await userEvent.type(field(), 'secret');
    const buttons = within(dialog()).getAllByRole('button');
    buttons[buttons.length - 1].focus();
    await userEvent.tab();
    expect(dialog().contains(document.activeElement)).toBe(true);
    await userEvent.tab({ shift: true });
    expect(dialog().contains(document.activeElement)).toBe(true);
    fireEvent.keyDown(dialog(), { key: 'Escape' });
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(link).toHaveFocus();
    await openReport();
    expect(field().value).not.toContain('secret');
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Close' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(link).toHaveFocus();
  });

  it('says so when the text could not be made, and still closes', async () => {
    await inSettings({ report_text: () => { throw new Error('gone'); } });
    await userEvent.click(within(screen.getByRole('region', { name: 'Help' })).getByRole('button', { name: 'Report a problem' }));
    expect(await within(await screen.findByRole('dialog')).findByText('HARVEST could not make the text of this report. Close this and try again. If it comes again, tell the person who looks after HARVEST.')).toBeInTheDocument();
    await userEvent.click(within(dialog()).getByRole('button', { name: 'Close' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });
});

describe('the link', () => {
  it('stands after a refusal in Settings, small, with the screen and the code, and is not the first button', async () => {
    const calls = await inSettings({ choose_place: () => ({ code: 'place_unusable' }) });
    const panel = screen.getByRole('region', { name: 'Backup' });
    await userEvent.click(within(panel).getByRole('button', { name: 'Change' }));
    const alert = await within(panel).findByRole('alert');
    expect(alert).toHaveTextContent(CODES.place_unusable);
    const link = within(panel).getByRole('button', { name: 'Report this' });
    expect(link).toHaveClass('link');
    expect(alert.compareDocumentPosition(link) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    expect(within(panel).getAllByRole('button')[0]).not.toBe(link);
    // No refusal, no link.
    expect(within(screen.getByRole('region', { name: 'Inbox folder' })).queryByRole('button', { name: 'Report this' })).not.toBeInTheDocument();
    await userEvent.click(link);
    await waitFor(() => expect(field().value).not.toBe(''));
    expect(sent(calls, 'report_text')).toEqual([{ about: { screen: 'settings', code: 'place_unusable' } }]);
  });

  it('on Set-up the call holds nothing he typed', async () => {
    const calls = backend({ app_state: () => state('first_run'), setup_begin: () => setup, setup_finish: () => ({ code: 'sheet_wrong' }), ...REPORT });
    start();
    for (const name of ['Start', 'I have no printer', 'I have written them']) await userEvent.click(await screen.findByRole('button', { name }));
    await userEvent.type(screen.getByLabelText('All eight words from your paper'), 'abandon amount liar{Enter}');
    await screen.findByRole('alert');
    await userEvent.click(screen.getByRole('button', { name: 'Report this' }));
    await waitFor(() => expect(field().value).toBe(contract.text.text));
    expect(sent(calls, 'report_text')).toEqual([{ about: { screen: 'setup', code: 'sheet_wrong' } }]);
    expect(JSON.stringify(sent(calls, 'report_text'))).not.toMatch(/abandon|liar/);
    expect(field().value).not.toMatch(/abandon|liar/);
  });

  it('beside the number of a first step, opens the report for Set-up', async () => {
    const calls = backend({ app_state: () => state('first_run'), setup_begin: () => setup, ...REPORT });
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'Report a problem' }));
    await waitFor(() => expect(field().value).toBe(contract.text.text));
    expect(sent(calls, 'report_text')).toEqual([{ about: { screen: 'setup' } }]);
  });

  it('on Recover the call holds nothing he typed', async () => {
    const calls = backend({ app_state: () => state('needs_code', { code: 'missing', sheet: '1111-1111' }), recover: () => ({ code: 'wrong_code' }), ...REPORT });
    start();
    await userEvent.type(await screen.findByLabelText(/words/i), 'abandon amount liar{Enter}');
    await screen.findByText(/This sheet does not open these records/);
    await userEvent.click(screen.getByRole('button', { name: 'Report this' }));
    await waitFor(() => expect(field().value).toBe(contract.text.text));
    expect(sent(calls, 'report_text')).toEqual([{ about: { screen: 'recover', code: 'wrong_code' } }]);
    expect(JSON.stringify(sent(calls, 'report_text'))).not.toMatch(/abandon|liar/);
  });

  it('on Restore the call holds nothing he typed', async () => {
    const calls = backend({
      app_state: () => state('problem', { code: 'damaged' }),
      restore_look: () => restoreContract.look,
      restore_step: () => restoreContract.step,
      restore: () => ({ code: 'sheet_wrong' }),
      ...REPORT,
    });
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'I have a backup' }));
    await userEvent.click(await screen.findByRole('button', { name: 'Choose the backup folder' }));
    await userEvent.type(await screen.findByLabelText('Type the eight words from your sheet'), WORDS.join(' '));
    await userEvent.click(screen.getByRole('button', { name: 'Restore' }));
    await screen.findByText(CODES.sheet_wrong);
    await userEvent.click(screen.getByRole('button', { name: 'Report this' }));
    await waitFor(() => expect(field().value).toBe(contract.text.text));
    expect(sent(calls, 'report_text')).toEqual([{ about: { screen: 'restore', code: 'sheet_wrong' } }]);
    expect(JSON.stringify(sent(calls, 'report_text'))).not.toMatch(/abandon|liar|coach/);
  });

  it('stands on the problem screen after the buttons, so that Try again stays the first', async () => {
    backend({ app_state: () => state('problem', { code: 'io' }), ...REPORT });
    start();
    await heading('HARVEST could not open');
    const buttons = screen.getAllByRole('button');
    expect(buttons[0]).toHaveTextContent(/I have a backup|Try again/);
    const link = screen.getByRole('button', { name: 'Report this' });
    expect(buttons.indexOf(link)).toBe(buttons.length - 1);
  });

  // The places that draw a refusal: each `role="alert"` of the page has the link beside it, or a reason here why not.
  it('stands beside every refusal the page draws', () => {
    const NONE: Record<string, string> = {
      'screens/detail/Mend.tsx': 'what he typed is wrong; no refusal of HARVEST',
    };
    const files = (dir: string): string[] =>
      readdirSync(dir).flatMap((name) => {
        const path = join(dir, name);
        return statSync(path).isDirectory() ? files(path) : /\.tsx$/.test(name) && !/\.test\./.test(name) ? [path] : [];
      });
    const root = __dirname;
    const without: string[] = [];
    for (const path of files(root)) {
      const short = path.slice(root.length + 1);
      const lines = readFileSync(path, 'utf8').split('\n');
      lines.forEach((line, i) => {
        if (!/role="alert"|look-failed/.test(line)) return;
        if (NONE[short] || short === 'screens/help/Report.tsx') return;
        // The link stands within the next 24 lines, or the line says why not.
        const near = lines.slice(i, i + 25).join('\n');
        if (!/<ReportLink/.test(near) && !/report-exempt/.test(near)) without.push(`${short}:${i + 1}`);
      });
    }
    expect(without).toEqual([]);
  });
});

describe('How it works', () => {
  const IDS = how.questions.map((q) => q.id);

  it('is in the rail below Settings, with the winter art, and its heading takes focus', async () => {
    backend(opened({ settings: () => CHOSEN }));
    start();
    await heading('Overview, tax year 2031');
    const rail = screen.getByRole('navigation', { name: 'Main' });
    const names = within(within(rail).getByRole('group', { name: 'APPLICATION' })).getAllByRole('button').map((b) => b.textContent);
    expect(names).toEqual(['Settings', 'How it works']);
    await userEvent.click(within(rail).getByRole('button', { name: 'How it works' }));
    expect(await heading('How it works')).toHaveFocus();
    expect(screen.getByRole('img', { name: 'Winter, from The Seasons by Alphonse Mucha, 1896' })).toBeInTheDocument();
  });

  it('is reached from the block Help in Settings', async () => {
    await inSettings();
    await userEvent.click(within(screen.getByRole('region', { name: 'Help' })).getByRole('button', { name: 'How it works' }));
    await heading('How it works');
  });

  it('shows every sentence of how.json once, in its order, and the picture under the first', async () => {
    backend(opened({ settings: () => CHOSEN }));
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'How it works' }));
    await heading('How it works');
    const main = screen.getByRole('main');
    const blocks = [...main.querySelectorAll('[data-how]')];
    expect(blocks.map((b) => b.getAttribute('data-how'))).toEqual(IDS);
    for (const q of how.questions) {
      const block = main.querySelector(`[data-how="${q.id}"]`) as HTMLElement;
      expect(within(block).getByRole('heading', { level: 2, name: q.question })).toBeInTheDocument();
      if (q.answer) expect(block).toHaveTextContent(q.answer);
    }
    for (const line of how.sorting) expect(main).toHaveTextContent(line.says);
    // "Nothing is filed from what HARVEST learned": no line is said of it.
    expect(main.textContent).not.toMatch(/learned rule/i);
    expect(main).toHaveTextContent(UPDATE_TEXT.github);
    const picture = within(blocks[0] as HTMLElement).getByRole('img');
    expect(picture).toHaveAccessibleName(/12 lines = \$823\.01\. The bank printed \$823\.01\./);
    expect(picture).toHaveAccessibleName(/Fieldway Market: you said always\. Filed\./);
    expect(picture).toHaveAccessibleName(/SignPost Ads: no rule yet\. HARVEST asks you\./);
    expect(main.querySelectorAll('[role="img"]')).toHaveLength(1);
    // The content policy forbids inline style.
    expect(main.querySelectorAll('[style]')).toHaveLength(0);
    // And it makes no call and offers no address.
    expect(main.querySelectorAll('a[href]')).toHaveLength(0);
  });

  it('lists the questions at the top, and a click moves to its answer', async () => {
    const scrolled = vi.fn();
    Element.prototype.scrollIntoView = scrolled;
    backend(opened({ settings: () => CHOSEN }));
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'How it works' }));
    await heading('How it works');
    const index = screen.getByRole('navigation', { name: 'The questions' });
    expect(within(index).getAllByRole('button').map((b) => b.textContent)).toEqual(how.questions.map((q) => q.question));
    await userEvent.click(within(index).getByRole('button', { name: 'Where are my records?' }));
    expect(scrolled).toHaveBeenCalled();
    expect(screen.getByRole('heading', { level: 2, name: 'Where are my records?' })).toHaveFocus();
  });
});
