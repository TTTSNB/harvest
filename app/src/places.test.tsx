// T8: the smoke walk looks for the inbox where the app makes it (`exporting::files::default_inbox`).
import { describe, expect, it } from 'vitest';
// @ts-expect-error the smoke scripts are plain modules with no types
import { inOneDrive, inboxFolder } from '../smoke/places.mjs';

const env = { OneDrive: 'C:\\Users\\Anna Example\\OneDrive', OneDriveCommercial: 'C:\\Users\\Anna Example\\OneDrive - Acme', USERPROFILE: 'C:\\Users\\Anna Example' };
const documents = (path: string) => () => path;

describe('where the walk looks for the inbox', () => {
  it.each([
    ['C:\\Users\\Anna Example\\OneDrive\\Documents', true],
    ['C:\\Users\\Anna Example\\OneDrive - Acme\\Documents', true],
    ['D:\\Cloud\\OneDrive\\Documents', true],
    ['C:\\Users\\Anna Example\\Documents', false],
    ['C:\\Users\\Anna Example\\OneDriveStuff\\Documents', false],
    ['C:\\Users\\Anna Example\\Documents\\OneDrive2', false],
  ])('knows %s: %s', (folder, cloud) => {
    expect(inOneDrive(folder, env)).toBe(cloud);
  });

  it('is Documents, unless OneDrive copies it, and then his user folder', () => {
    expect(inboxFolder(documents('C:\\Users\\Anna Example\\Documents'), env)).toMatch(/Anna Example[\\/]Documents[\\/]HARVEST Inbox$/);
    expect(inboxFolder(documents('C:\\Users\\Anna Example\\OneDrive\\Documents'), env)).toMatch(/Anna Example[\\/]HARVEST Inbox$/);
    expect(inboxFolder(documents('C:\\Users\\Anna Example\\OneDrive\\Documents'), env)).not.toMatch(/OneDrive/);
  });
});
