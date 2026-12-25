// What the page sends and reads about an export (W3-export A8), against the contract the real types write.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import contract from './contract/export.json';
import { exportFolder, exportLook, exportStart, exportStatus, exportStop, type ExportCode, type ExportStatus, type ExportView } from './exportIpc';
import { EXPORT_WORDS } from './messages';

const calls: { cmd: string; args: unknown }[] = [];
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => {
    calls.push({ cmd, args });
    return Promise.resolve(null);
  },
}));

beforeEach(() => {
  calls.length = 0;
});

describe('the export commands', () => {
  it('send what the app asks for, with the names the app has', async () => {
    await exportLook(2025);
    await exportStart(2025, 'abc', true, false);
    await exportStatus();
    await exportStop();
    await exportFolder(2025, 2);
    expect(calls).toEqual([
      { cmd: 'export_look', args: { year: 2025 } },
      { cmd: 'export_start', args: { year: 2025, seen: 'abc', only_sums: true, open_ok: false } },
      { cmd: 'export_status', args: {} },
      { cmd: 'export_stop', args: {} },
      { cmd: 'export_folder', args: { year: 2025, number: 2 } },
    ]);
  });
});

describe('the contract', () => {
  it('is of the shapes the page reads', () => {
    const look = contract.look as ExportView;
    expect(Object.keys(look).sort()).toEqual(
      ['bytes', 'changed', 'earlier', 'folder', 'only_sums', 'open', 'papers', 'reading', 'seen', 'sheets', 'unnamed', 'unsorted', 'year'].sort(),
    );
    const status = contract.status as ExportStatus[];
    expect(status.map((s) => s.step)).toEqual(['idle', 'papers', 'done', 'failed', 'failed', 'stopped']);
    // The bar never goes back, and a stop has no result.
    expect(status.every((s) => s.done <= s.of)).toBe(true);
    expect(status.find((s) => s.step === 'stopped')?.result).toBeUndefined();
  });

  it('has a sentence for every code it holds', () => {
    const codes = [
      ...contract.started.map((s) => s.code),
      ...(contract.status as ExportStatus[]).map((s) => (s.result as { code?: ExportCode } | undefined)?.code),
    ].filter((c): c is ExportCode => c !== undefined);
    expect(codes.length).toBeGreaterThan(3);
    for (const code of codes) expect(EXPORT_WORDS[code]).toBeTruthy();
  });

  it('gives no sentence that names a path or a program of the system', () => {
    for (const words of Object.values(EXPORT_WORDS)) expect(words).not.toMatch(/[A-Z]:\\|\/Users|\.harvest-part/);
  });
});
