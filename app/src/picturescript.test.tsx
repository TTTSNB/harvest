// W4 T9: the rules of the script that takes the pictures of the installed program (`smoke/pictures-lib.mjs`), held without Windows.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
// @ts-expect-error the smoke scripts are plain modules with no types
import { ALSO, answerFor, Camera, dayWords, FIXED, GUIDE, nextShop, OPEN, realDays, RULE, SITE, SPLIT, userWords } from '../smoke/pictures-lib.mjs';

type Taken = { file: string; clip: unknown };
const eyes = (text = 'Overview, tax year 2025', taken: Taken[] = []) => ({
  textIn: async () => text,
  shoot: async (file: string, clip: unknown) => {
    taken.push({ file, clip });
    const { writeFileSync } = await import('node:fs');
    writeFileSync(file, 'png');
  },
});
const folder = () => `${process.env.TMPDIR ?? '/tmp'}/harvest-pictures-test-${Math.random().toString(16).slice(2)}`;
const clip = { x: 0, y: 0, width: 10, height: 10 };

describe('the camera', () => {
  it('takes no picture before Overview shows', async () => {
    const taken: Taken[] = [];
    const camera = new Camera({ page: eyes('the eight words of the sheet', taken), out: folder(), days: [], users: [] });
    await expect(camera.shoot('site', 'overview', clip)).rejects.toThrow(/before Overview shows/);
    expect(taken).toEqual([]);
    camera.shown();
    await camera.shoot('site', 'overview', clip);
    expect(taken.map((t) => t.file.split('/').slice(-2).join('/'))).toEqual(['site/overview.png']);
  });

  it('makes the screen ready, and names what is cut at an edge, before it takes a picture', async () => {
    const seen: string[] = [];
    const page = {
      prepare: async () => { seen.push('prepare'); },
      textIn: async () => 'Documents',
      shortIn: async () => ['"Apr 4 to May 4,..." is shortened'],
      cutsIn: async (_clip: unknown, edges: string[]) => { seen.push(`cuts ${edges.join()}`); return ['tr "card may.pdf" is cut at the bottom']; },
      shoot: async (file: string) => { seen.push('shoot'); (await import('node:fs')).writeFileSync(file, 'png'); },
    };
    const camera = new Camera({ page, out: folder(), days: [], users: [] });
    camera.shown();
    const made = await camera.shoot('guide', 'documents', clip, { edges: ['bottom'] });
    expect(seen).toEqual(['prepare', 'cuts bottom', 'shoot']);
    expect(made.cut).toEqual(['tr "card may.pdf" is cut at the bottom']);
    expect(camera.faults()).toEqual(['guide/documents.png: tr "card may.pdf" is cut at the bottom', 'guide/documents.png: "Apr 4 to May 4,..." is shortened']);
  });

  it('is the only thing in the script that takes a picture', () => {
    const script = readFileSync(`${__dirname}/../smoke/pictures.mjs`, 'utf8');
    // The program's own picture of a failed step is not taken here: a failure says what it saw in words.
    expect(script).not.toMatch(/\.screenshot\(/);
    expect(script.match(/Page\.captureScreenshot/g)).toHaveLength(1);
    expect(script).not.toMatch(/camera\.shown\(\)[\s\S]*setUp\(/);
    // Set-up stands before the camera is told that Overview shows, and the camera is told right after it.
    expect(script.indexOf('await setUp(page)')).toBeLessThan(script.indexOf('camera.shown()'));
    expect(script.indexOf('camera.shown()')).toBeLessThan(script.indexOf('await feed('));
  });

  it('takes a picture of a failure only once Overview has shown', () => {
    const script = readFileSync(`${__dirname}/../smoke/pictures.mjs`, 'utf8');
    expect(script).toMatch(/open && camera\?\.seen/);
    expect(ALSO).toEqual(['RIVER HARDWARE']);
  });

  it('says which pictures name the day they were taken, or the user of the machine', async () => {
    const days = realDays(new Date(2026, 11, 5, 9, 0));
    const camera = new Camera({ page: eyes('Last backup Dec 5, 2026 at 9:02 AM\nrunneradmin'), out: folder(), days, users: ['runneradmin'] });
    camera.shown();
    const made = await camera.shoot('guide', 'documents', clip);
    expect(made.named_day).toEqual(['Dec 5, 2026']);
    expect(made.named_user).toEqual(['runneradmin']);
    expect(camera.faults()).toEqual([
      'guide/documents.png names the day it was taken: "Dec 5, 2026"',
      'guide/documents.png names the user of the machine: "runneradmin"',
    ]);
    // The day of the page's clock is not the day it was taken.
    const fixed = new Camera({ page: eyes('Last backup Jan 20, 2026 at 10:20 AM'), out: folder(), days, users: [] });
    fixed.shown();
    expect((await fixed.shoot('guide', 'documents', clip)).named_day).toEqual([]);
    expect(fixed.faults()).toEqual([]);
  });
});

describe('the days that name a day', () => {
  it('are the forms the program prints, for the day and for the one before', () => {
    expect(dayWords(new Date(2026, 11, 5))).toEqual(['Dec 5, 2026', 'Dec 5 2026', 'December 5, 2026', 'Dec 05, 2026', '2026-12-05']);
    const both = realDays(new Date(2026, 0, 1));
    expect(both).toContain('Dec 31 2025');
    expect(both).toContain('Jan 1, 2026');
  });

  it('are none of the fixed day of the pages', () => {
    expect(realDays(new Date(2026, 11, 25))).not.toContain('Jan 20, 2026');
    expect(FIXED.getFullYear()).toBe(2026);
  });

  it('leave a short user name alone', () => {
    expect(userWords({ USERNAME: 'ab', USERPROFILE: 'C:\\Users\\runneradmin' })).toEqual(['runneradmin']);
  });
});

describe('what is answered', () => {
  it('leaves the shop of the review picture, and a few more, open', () => {
    for (const shop of ['FIELDWAY MARKET', 'COTTAGE LINENS', 'CITY PARKING']) expect(answerFor(shop)).toBeNull();
    expect(OPEN.has('FIELDWAY MARKET')).toBe(true);
  });

  it('files, splits, files as personal, and makes the one rule', () => {
    expect(answerFor('RIVER HARDWARE')).toEqual({ how: 'file', category: 'Supplies', income: false, rule: false });
    expect(answerFor('STAYWELL BOOKINGS')).toMatchObject({ category: 'Rent received', income: true });
    expect(answerFor('OAKMONT PHARMACY')).toEqual({ how: 'personal' });
    expect(answerFor(SPLIT.shop)).toMatchObject({ how: 'split', share: '60' });
    expect(answerFor(RULE)).toMatchObject({ rule: true, category: 'Fuel' });
    const rules = ['PRAIRIE GAS', 'RIVER HARDWARE', 'DUNMORE CLEANING'].filter((shop) => answerFor(shop)?.rule);
    expect(rules).toEqual(['PRAIRIE GAS']);
  });

  it('takes the next shop in the order of the page that is to be answered', () => {
    const shops = ['FIELDWAY MARKET', 'RIVER HARDWARE', 'COTTAGE LINENS', 'DUNMORE CLEANING'];
    expect(nextShop(shops, new Set())).toBe('RIVER HARDWARE');
    expect(nextShop(shops, new Set(['RIVER HARDWARE']))).toBe('DUNMORE CLEANING');
    expect(nextShop(shops, new Set(['RIVER HARDWARE', 'DUNMORE CLEANING']))).toBeNull();
  });

  it('names the pictures of the page and of the guide', () => {
    expect(SITE).toEqual(['overview', 'documents', 'review', 'detail', 'export', 'settings-backup', 'how-it-works']);
    expect(GUIDE).toEqual(['documents', 'backup', 'review', 'export']);
  });
});
