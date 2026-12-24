import { mockIPC } from '@tauri-apps/api/mocks';
import { expect, test } from 'vitest';
import picture from './contract/picture.json';
import { pageImage, readPicture, tableRows, type Picture } from './pageIpc';

const bytes = () => Uint8Array.from(atob(picture.base64), (c) => c.charCodeAt(0));

test('the picture of the contract is taken apart', () => {
  const read = readPicture(bytes().buffer) as Picture;
  expect([read.width, read.height, read.pageWidth, read.pageHeight]).toEqual([4, 3, 400, 300]);
  expect(read.pixels.length).toBe(4 * 3 * 4);
  expect([...read.pixels.slice(0, 8)]).toEqual([255, 0, 0, 255, 255, 255, 255, 255]);
  expect(readPicture([...bytes()])).toEqual(read);
});

test('a code stays a code, and bytes that do not fit are a fault', () => {
  expect(readPicture({ code: 'not_there' })).toEqual({ code: 'not_there' });
  const flat = bytes();
  flat.fill(0, 8, 12);
  for (const short of [flat, bytes().slice(0, 8), bytes().slice(0, 20), new Uint8Array(16)])
    expect(readPicture(short.buffer)).toEqual({ code: 'fault' });
});

test('both commands send what the app takes', async () => {
  const calls: unknown[] = [];
  mockIPC((command, args) => {
    calls.push([command, args]);
    return command === 'page_image' ? bytes().buffer : { head: ['Day'], first: 2, rows: [['x']] };
  });
  expect(((await pageImage('d', 1, 4.4)) as Picture).width).toBe(4);
  expect(await tableRows('d', 2)).toEqual({ head: ['Day'], first: 2, rows: [['x']] });
  expect(calls).toEqual([['page_image', { document: 'd', page: 1, width: 4 }], ['table_rows', { document: 'd', row: 2 }]]);
});
