// What the page sends to have a report made and opened (W3-help H1), and that the contract's answers fit its types.
import { describe, expect, it, vi } from 'vitest';
import contract from './contract/report.json';
import { reportOpen, reportText, type ReportOpened, type ReportText } from './ipc';

const calls: { cmd: string; args: unknown }[] = [];
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => {
    calls.push({ cmd, args });
    return Promise.resolve(null);
  },
}));

describe('the report', () => {
  it('asks for its text with where he is, and opens exactly the text he read', async () => {
    const about = { screen: 'settings', code: 'backup_failed' };
    await reportText(about);
    await reportOpen('What happened: it broke');
    expect(calls).toEqual([
      { cmd: 'report_text', args: { about } },
      { cmd: 'report_open', args: { text: 'What happened: it broke' } },
    ]);
  });

  it('has answers of the shapes the page reads', () => {
    const text: ReportText = contract.text;
    const none: ReportText = contract.no_address;
    const opened: ReportOpened[] = contract.opened as ReportOpened[];
    expect(text.address).toBe('help@example.org');
    expect(none.address).toBeNull();
    expect(text.text).toBe(none.text);
    expect(text.text.split('\n')[0]).toBe('What happened:');
    expect(opened.map((o) => o.code)).toEqual([undefined, 'report_long', 'report_no_program']);
  });
});
