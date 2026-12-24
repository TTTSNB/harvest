// What the page sends to have its text kept (W3 A9), and that the contract's text is of the shape.
import { describe, expect, it, vi } from 'vitest';
import kept from './contract/kept.json';
import { remember, remembered, type Kept } from './keptIpc';

const calls: { cmd: string; args: unknown }[] = [];
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args?: unknown) => {
    calls.push({ cmd, args });
    return Promise.resolve(null);
  },
}));

describe('what is kept', () => {
  it('is sent as one text and asked for without anything', async () => {
    const text = JSON.stringify(kept as Kept);
    await expect(remember(text)).resolves.toBeNull();
    await expect(remembered()).resolves.toBeNull();
    expect(calls).toEqual([{ cmd: 'remember', args: { text } }, { cmd: 'remembered', args: undefined }]);
  });

  it('holds what section 9 names', () => {
    const all: (keyof Kept)[] = ['version', 'year', 'screen', 'row', 'filter', 'drafts', 'later', 'shares', 'lines', 'dismissed', 'clicks'];
    expect(Object.keys(kept)).toEqual(all);
  });
});
