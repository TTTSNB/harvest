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
/** The core draws no page wider or higher than this (`MAX_WIDTH`, `MAX_HEIGHT` of its `pdf.rs`). */
const MOST = { width: 2000, height: 4000 };
/** The most pixels one token holds (`MAX_TOKEN` of the app's `pack.rs`). */
const TOKEN = 1 << 20;
const FAULT: Refusal = { code: 'fault' };

/**
 * Takes apart the answer of `page_image`: the head of the picture (four little-endian numbers), then tokens, each a kind
 * (0 = pixels as they are, 1 = one pixel repeated), a length in LEB128 and the pixels, as one base64 string
 * (`app/src-tauri/src/intake/pack.rs`, `src/contract/picture.json`). Anything that does not fit is a fault: the
 * sizes are settled before the buffer is made, every token is held to what is left of the picture and of the answer,
 * and the answer is read as the text it is, so that no copy of it is made.
 */
export function readPicture(answer: string | Refusal): Picture | Refusal {
  if (typeof answer !== 'string') return answer;
  let packed: string;
  try {
    packed = atob(answer);
  } catch {
    return FAULT;
  }
  const end = packed.length;
  if (end < HEAD) return FAULT;
  const byte = (at: number) => packed.charCodeAt(at);
  const number = (at: number) => (byte(at * 4) + byte(at * 4 + 1) * 256 + byte(at * 4 + 2) * 65536 + byte(at * 4 + 3) * 16777216);
  const [width, height, pageWidth, pageHeight] = [number(0), number(1), number(2), number(3)];
  if (!width || !height || !pageWidth || !pageHeight || width > MOST.width || height > MOST.height) return FAULT;
  const total = width * height;
  const pixels = new Uint8ClampedArray(total * 4);
  let at = HEAD;
  let done = 0;
  while (done < total) {
    if (at >= end) return FAULT;
    const kind = byte(at++);
    let n = 0;
    for (let shift = 0; ; shift += 7) {
      // Four bytes of length are more than the limit needs.
      if (at >= end || shift > 21) return FAULT;
      const next = byte(at++);
      n += (next & 0x7f) * 2 ** shift;
      if (!(next & 0x80)) break;
    }
    if (n < 1 || n > TOKEN || n > total - done) return FAULT;
    const to = done * 4;
    if (kind === 0) {
      const stop = at + n * 4;
      if (stop > end) return FAULT;
      for (let k = to; at < stop; k++, at++) pixels[k] = byte(at);
    } else if (kind === 1) {
      if (at + 4 > end) return FAULT;
      for (let k = 0; k < 4; k++) pixels[to + k] = byte(at + k);
      at += 4;
      // The pixel is written once and copied over itself, doubling, so that a long run is a few copies.
      for (let filled = 4; filled < n * 4; filled *= 2) pixels.copyWithin(to + filled, to, to + Math.min(filled, n * 4 - filled));
    } else {
      return FAULT;
    }
    done += n;
  }
  return at === end ? { width, height, pageWidth, pageHeight, pixels } : FAULT;
}

export const pageImage = async (document: string, page: number, width: number) =>
  readPicture(await invoke<string | Refusal>('page_image', { document, page, width: Math.round(width) }));
export const tableRows = (document: string, row: number) => invoke<TableRows | Refusal>('table_rows', { document, row });
