// What the page keeps over a restart (W3 section 9, A9): one text, which the app seals beside the
// settings and gives back as it was. The app does not look into it.
import { invoke } from '@tauri-apps/api/core';
import type { Told } from './ipc';

/** A question of the queue: its code and its first payment; "" where it has none. */
export type KeptKey = { code: string; first: string };
/** What he typed, chose and unticked for one question. `gone`: since when the question is gone, in
    seconds; such a draft is dropped after 30 days. */
export type Draft = KeptKey & { typed: Record<string, string>; chose: Record<string, string>; unticked: string[]; gone?: number };
/** The shape of the text. A newer `version` is read as nothing. */
export type Kept = {
  version: number;
  year: number;
  screen: string;
  row: KeptKey | null;
  filter: Record<string, string>;
  drafts: Draft[];
  /** "Decide later". */
  later: KeptKey[];
  /** The last share shown, by year. */
  shares: Record<string, number>;
  /** The lines of what changed without a click: those not dismissed, and those dismissed. */
  lines: Told[];
  dismissed: Told[];
  /** The last 100, newest first. */
  clicks: { id: string; at: number; line: string }[];
};

/** `null`: taken, and the app sees to the disk. Else the text taken before stands. */
export const remember = (text: string) => invoke<{ code: 'too_big' } | null>('remember', { text });
/** `io`: a text is there and could not be read now, so it must not be written over. */
export const remembered = () => invoke<string | null | { code: 'io' }>('remembered');
