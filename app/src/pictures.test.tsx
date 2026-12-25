// W3 task 12: the parts of the page of one payment that need no screen (section 7.1 and 11): where a
// mark lies, how wide a picture is asked for, what is kept of the pictures, and the painting.
// Every name and amount is invented.
import { describe, expect, it, vi } from 'vitest';
import type { OnFile } from './detailIpc';
import type { Picture } from './pageIpc';
import { filingName } from './screens/detail/filing';
import { paint } from './screens/detail/paint';
import { askedWidth, markOf, pageOf, PictureCache, startPage } from './screens/detail/spots';

const picture = (bytes: number, width = 4): Picture => ({ width, height: 3, pageWidth: 400, pageHeight: 300, pixels: { byteLength: bytes } as Uint8ClampedArray<ArrayBuffer> });
const MB = 1024 * 1024;

describe('where a mark lies', () => {
  const page = { pageWidth: 61200, pageHeight: 79200 };

  it('is the box as a share of the page, so that it lies there at any size', () => {
    // 1 inch from the left, 2 inches from the top, 3 by 0.5 inch: of a letter page.
    expect(markOf([7200, 14400, 28800, 18000], page)).toEqual({ left: '11.765%', top: '18.182%', width: '35.294%', height: '4.545%' });
  });

  it('stays on the page when the box reaches past its edge', () => {
    expect(markOf([-500, -10, 62000, 80000], page)).toEqual({ left: '0%', top: '0%', width: '100%', height: '100%' });
  });

  it('is on no page where the page has no size', () => {
    expect(markOf([0, 0, 10, 10], { pageWidth: 0, pageHeight: 0 })).toBeNull();
  });
});

describe('what picture is asked for', () => {
  it('is the shown width times the pixel ratio, in steps, and at most 2,000', () => {
    expect(askedWidth(600, 'fit', 1)).toBe(600);
    expect(askedWidth(600, 'fit', 1.5)).toBe(900);
    expect(askedWidth(601, 'large', 1.5)).toBe(1400);
    expect(askedWidth(601, 'fit', 1)).toBe(700);
    expect(askedWidth(700, 'fit', 1)).toBe(700);
    expect(askedWidth(600, 'larger', 2)).toBe(2000);
    expect(askedWidth(5000, 'fit', 1)).toBe(2000);
  });

  it('is in steps of 100 pixels, rounded up, and at least one step', () => {
    expect(askedWidth(0, 'fit', 1)).toBe(100);
  });
});

describe('which page opens', () => {
  const file = (more: Partial<OnFile>): OnFile => ({ document: 'urn:d', name: 'a.pdf', there: true, amount: '1.00', ...more });
  it('is the page of the printed line, else of the amount, else the first', () => {
    expect(startPage(file({ whole: { page: 3, box: [0, 0, 1, 1] }, amount_at: { page: 2, box: [0, 0, 1, 1] } }))).toBe(3);
    expect(startPage(file({ amount_at: { page: 2, box: [0, 0, 1, 1] } }))).toBe(2);
    expect(startPage(file({ pages: 4 }))).toBe(1);
  });

  it('is no page for the cell of a table', () => {
    expect(pageOf({ row: 4, column: 2 })).toBeNull();
    expect(pageOf(undefined)).toBeNull();
    expect(pageOf({ page: 2, box: [0, 0, 1, 1] })).toBe(2);
  });
});

describe('what is kept of the pictures', () => {
  it('is three at most: the fourth puts the first out', () => {
    const kept = new PictureCache();
    ['a', 'b', 'c', 'd'].forEach((key) => kept.put(key, picture(100)));
    expect(kept.keys()).toEqual(['b', 'c', 'd']);
    expect(kept.get('a')).toBeUndefined();
  });

  it('puts out the one least used, not the first', () => {
    const kept = new PictureCache();
    ['a', 'b', 'c'].forEach((key) => kept.put(key, picture(100)));
    expect(kept.get('a')).toBeDefined();
    kept.put('d', picture(100));
    expect(kept.keys()).toEqual(['c', 'a', 'd']);
  });

  it('is 48 MB at most, whatever the count', () => {
    const kept = new PictureCache();
    kept.put('a', picture(30 * MB));
    kept.put('b', picture(20 * MB));
    expect(kept.keys()).toEqual(['b']);
  });

  it('keeps a picture that alone is over the limit, as the one in view', () => {
    const kept = new PictureCache();
    kept.put('a', picture(60 * MB));
    expect(kept.keys()).toEqual(['a']);
  });

  it('holds one key once', () => {
    const kept = new PictureCache();
    kept.put('a', picture(10));
    kept.put('a', picture(20));
    expect(kept.keys()).toEqual(['a']);
    expect(kept.get('a')?.pixels.byteLength).toBe(20);
  });
});

describe('painting', () => {
  it('puts the pixels on the canvas at the size of the picture', () => {
    const put = vi.fn();
    const canvas = { width: 0, height: 0, getContext: () => ({ putImageData: put }) } as unknown as HTMLCanvasElement;
    class Data {
      constructor(
        public data: Uint8ClampedArray,
        public width: number,
        public height: number,
      ) {}
    }
    vi.stubGlobal('ImageData', Data);
    const pixels = new Uint8ClampedArray(48);
    paint(canvas, { width: 4, height: 3, pageWidth: 400, pageHeight: 300, pixels: pixels as Uint8ClampedArray<ArrayBuffer> });
    expect([canvas.width, canvas.height]).toEqual([4, 3]);
    expect(put).toHaveBeenCalledWith(expect.objectContaining({ data: pixels, width: 4, height: 3 }), 0, 0);
    vi.unstubAllGlobals();
  });

  it('does nothing where the canvas gives no way to draw', () => {
    const canvas = { width: 0, height: 0, getContext: () => null } as unknown as HTMLCanvasElement;
    expect(() => paint(canvas, picture(48))).not.toThrow();
  });
});

describe('what a filing is called', () => {
  const names = { year: 2025, accounts: new Map(), categories: new Map([['c/1', { name: 'Supplies', kind: 'expense' as const }]]) };
  it('is the category, or the word for what else it was', () => {
    expect(filingName({ used: 'business', category: 'c/1' }, names)).toBe('Supplies');
    expect(filingName({ used: 'business', category: 'c/9' }, names)).toBe('that category');
    expect(filingName({ used: 'business' }, names)).toBe('that category');
    expect(filingName({ used: 'personal' }, names)).toBe('Personal');
    expect(filingName({ used: 'set_aside' }, names)).toBe('Not counted again');
    expect(filingName({ used: 'transfer' }, names)).toBe('Moved between my accounts');
    expect(filingName({ used: 'review' }, names)).toBe('Needs review');
    expect(filingName({ used: 'split' }, names)).toBe('Split');
  });
});
