import { mockIPC } from '@tauri-apps/api/mocks';
import { expect, test } from 'vitest';
import picture from './contract/picture.json';
import { pageImage, readPicture, tableRows, type Picture } from './pageIpc';

const raw = (text: string) => Uint8Array.from(atob(text), (c) => c.charCodeAt(0));
const text = (bytes: Uint8Array) => {
  let out = '';
  for (let at = 0; at < bytes.length; at += 8192) out += String.fromCharCode(...bytes.subarray(at, at + 8192));
  return btoa(out);
};
const FAULT = { code: 'fault' };
const head = (width: number, height: number, pageWidth = width * 100, pageHeight = height * 100) =>
  [...new Uint8Array(new Uint32Array([width, height, pageWidth, pageHeight]).buffer)];
const varint = (n: number) => {
  const out: number[] = [];
  for (; n >= 0x80; n = Math.floor(n / 128)) out.push((n % 128) | 0x80);
  return [...out, n];
};
const run = (n: number, pixel: number[]) => [1, ...varint(n), ...pixel];
const literal = (pixels: number[][]) => [0, ...varint(pixels.length), ...pixels.flat()];
const packed = (width: number, height: number, ...tokens: number[][]) => text(Uint8Array.from([...head(width, height), ...tokens.flat()]));

test('the picture of the contract is taken apart, packed as the app packs it', () => {
  const read = readPicture(picture.packed) as Picture;
  expect([read.width, read.height, read.pageWidth, read.pageHeight]).toEqual([4, 3, 400, 300]);
  expect(read.pixels.length).toBe(4 * 3 * 4);
  expect([...read.pixels.slice(0, 8)]).toEqual([255, 0, 0, 255, 255, 255, 255, 255]);
  expect([...read.pixels]).toEqual([...raw(picture.base64).slice(16)]);
});

test('every case of the contract is read as the bytes it was packed from', () => {
  expect(picture.cases.map((c) => c.name)).toContain('noise');
  for (const one of picture.cases) {
    const whole = raw(one.raw);
    const [width, height, pageWidth, pageHeight] = new Uint32Array(whole.slice(0, 16).buffer);
    const read = readPicture(one.packed) as Picture;
    expect([one.name, read.width, read.height, read.pageWidth, read.pageHeight]).toEqual([one.name, width, height, pageWidth, pageHeight]);
    expect([one.name, [...read.pixels]]).toEqual([one.name, [...whole.slice(16)]]);
  }
});

test('a code stays a code', () => {
  expect(readPicture({ code: 'not_there' })).toEqual({ code: 'not_there' });
});

test('an answer that does not fit is a fault, and nothing is read or written outside the picture', () => {
  const good = raw(picture.packed);
  const white = [255, 255, 255, 255];
  const again = (...change: ((b: number[]) => void)[]) => change.map((f) => { const b = [...good]; f(b); return text(Uint8Array.from(b)); });
  const bad: [string, string][] = [
    ['not base64', '%%%'],
    ['empty', ''],
    ['only a head', text(good.slice(0, 16))],
    ['cut in a run', text(good.slice(0, good.length - 3))],
    ['one byte more', text(Uint8Array.from([...good, 0]))],
    ['a kind that is none', packed(2, 1, [2, 2, 1, 1, 1, 255, 2, 2, 2, 255])],
    ['a length of zero', packed(1, 1, [1, 0, ...white])],
    ['more pixels than the picture has', packed(2, 1, run(3, white))],
    ['more than the limit', packed(2000, 4000, [1, ...varint(2 ** 20 + 1), ...white])],
    ['a length that never ends', packed(1, 1, [1, 0x80, 0x80, 0x80, 0x80, 0x80, 0x80, ...white])],
    ['a literal longer than what is left', packed(2, 1, [0, 2, ...white])],
    ['a run without its pixel', packed(2, 1, [1, 2, 255, 255])],
    ['a width of zero', packed(0, 5)],
    ['a page of no width', text(Uint8Array.from([...head(1, 1, 0, 100), ...run(1, white)]))],
    ['wider than the core draws', packed(2001, 1, run(2001, white))],
    ['higher than the core draws', packed(1, 4001, run(4001, white))],
    ...again((b) => { b[0] = 255; b[1] = 255; b[2] = 255; b[3] = 255; }).map((t): [string, string] => ['a width of four billion', t]),
  ];
  for (const [name, answer] of bad) expect([name, readPicture(answer)]).toEqual([name, FAULT]);
});

test('runs and literals at the limit of a token, and a whole picture of the widest size', () => {
  const white = [255, 255, 255, 255];
  const one = readPicture(packed(1024, 1024, run(2 ** 20, white))) as Picture;
  expect([one.pixels.length, one.pixels[0], one.pixels[one.pixels.length - 1]]).toEqual([2 ** 22, 255, 255]);
  // The widest the core draws (2,000 by 4,000), white, in the eight tokens that hold it.
  const tokens: number[][] = [];
  for (let left = 8_000_000; left > 0; left -= 2 ** 20) tokens.push(run(Math.min(left, 2 ** 20), white));
  const widest = readPicture(packed(2000, 4000, ...tokens)) as Picture;
  expect([widest.pixels.length, widest.pixels[0], widest.pixels[widest.pixels.length - 1]]).toEqual([32_000_000, 255, 255]);
  // A literal of exactly the limit.
  const pixels = Array.from({ length: 2 ** 20 }, (_, n) => [n & 255, (n >> 8) & 255, (n >> 16) & 255, 255]);
  const lit = readPicture(packed(1024, 1024, literal(pixels))) as Picture;
  expect([...lit.pixels.slice(-4)]).toEqual(pixels[pixels.length - 1]);
});

test('the widest page, mostly white with text, is taken apart in well under a second', () => {
  const white = [255, 255, 255, 255];
  const tokens: number[][] = [];
  let left = 2000 * 2600;
  // Fifty pixels of "text" in every thousand.
  while (left > 0) {
    const text = Math.min(left, 50);
    tokens.push(literal(Array.from({ length: text }, (_, n) => [n * 5, 0, 30, 255])));
    left -= text;
    const gap = Math.min(left, 950);
    if (gap > 0) tokens.push(run(gap, white));
    left -= gap;
  }
  const answer = packed(2000, 2600, ...tokens);
  const began = performance.now();
  const read = readPicture(answer) as Picture;
  const took = performance.now() - began;
  console.log(`unpacked a page of 2,000 by 2,600 (${answer.length} characters) in ${took.toFixed(0)} ms`);
  expect(read.pixels.length).toBe(2000 * 2600 * 4);
  expect(took).toBeLessThan(1000);
});

test('both commands send what the app takes', async () => {
  const calls: unknown[] = [];
  mockIPC((command, args) => {
    calls.push([command, args]);
    return command === 'page_image' ? picture.packed : { head: ['Day'], first: 2, rows: [['x']] };
  });
  expect(((await pageImage('d', 1, 4.4)) as Picture).width).toBe(4);
  expect(await tableRows('d', 2)).toEqual({ head: ['Day'], first: 2, rows: [['x']] });
  expect(calls).toEqual([['page_image', { document: 'd', page: 1, width: 4 }], ['table_rows', { document: 'd', row: 2 }]]);
});
