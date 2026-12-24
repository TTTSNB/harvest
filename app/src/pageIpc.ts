// The page beside a payment (W3 section 11): a picture of it, or the rows of a table around it.
import { invoke } from '@tauri-apps/api/core';
import type { Refusal } from './ipc';

export type Picture = {
  /** In pixels. */
  width: number;
  height: number;
  /** In hundredths of a point, as the boxes of the values are. */
  pageWidth: number;
  pageHeight: number;
  /** RGBA, row by row, for `putImageData`. */
  pixels: Uint8ClampedArray<ArrayBuffer>;
};
/** `first`: the number of the first row given, as a spreadsheet counts. */
export type TableRows = { head: string[]; first: number; rows: string[][] };

const HEAD = 16;

/** Takes apart the bytes of a picture: four little-endian numbers, then the pixels. */
export function readPicture(answer: ArrayBuffer | number[] | Refusal): Picture | Refusal {
  if ('code' in answer) return answer;
  // Without the app's own protocol the bytes come as a list of numbers.
  const { buffer } = new Uint8Array(answer);
  const view = new DataView(buffer);
  const number = (at: number) => (buffer.byteLength < HEAD ? 0 : view.getUint32(at * 4, true));
  const [width, height] = [number(0), number(1)];
  if (!width || !height || !number(2) || !number(3) || buffer.byteLength !== HEAD + width * height * 4) return { code: 'fault' };
  return { width, height, pageWidth: number(2), pageHeight: number(3), pixels: new Uint8ClampedArray(buffer, HEAD) };
}

export const pageImage = async (document: string, page: number, width: number) =>
  readPicture(await invoke<ArrayBuffer | Refusal>('page_image', { document, page, width: Math.round(width) }));
export const tableRows = (document: string, row: number) => invoke<TableRows | Refusal>('table_rows', { document, row });
