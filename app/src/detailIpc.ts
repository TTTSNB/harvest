// Everything about one payment (W3 section 7, A4), and mending a value that was read wrongly (A6).
import { invoke } from '@tauri-apps/api/core';
import type { Filed, FiledAs, Read, Shown, Sorting, TxView } from './ipc';

/** Where a value stands: a box on a page (left, top, right, bottom in hundredths of a point from the
    top left of the page as shown), or a cell of a table, from 1. */
export type Spot = { page: number; box: [number, number, number, number] } | { row: number; column: number };
/** One file that shows the payment. `whole`: the printed row. `there`: the stored copy is there.
    `read`: when it was first read from this file, in seconds. A part the records do not hold is left out. */
export type OnFile = {
  document: string; name: string; there: boolean; pages?: number; whole?: Spot; amount: string; amount_at?: Spot;
  date?: string; date_at?: Spot; read?: number;
};
/** One answer of his. `at`, `gone`: when it was stored and when it was taken back, in seconds; `gone` is
    null where it is taken back and the day is not stored. `holds`: it is what holds now. One that is neither
    gone nor holds was set aside, as a split is by a new amount. */
export type Told1 = {
  answer: string; kind: 'filed' | 'amount' | 'date' | 'same_file_payment' | 'same_money' | 'not_same' | 'paid_from';
  at?: number; reason?: string; filed?: FiledAs; amount?: string; date?: string; other?: Shown; gone?: number | null;
  holds?: true;
};
/** `printed`: what the statement says, whatever he has changed. `files`: the one the values are taken
    from first. `history`: the newest first. */
export type DetailView = TxView & { printed: { amount: string; date: string | null }; files: OnFile[]; history: Told1[] };

export const detail = (charge: string) => invoke<Read<DetailView>>('detail', { charge });
/** `amount` carries the sign of the records; `date` is `YYYY-MM-DD`. One click, one undo. `turned`: he has
    said that money paid out was received, or the other way round; without it such a change is refused. */
export const correct = (charge: string, mend: { amount?: string; date?: string }, reason: string, on: Sorting, turned?: true) =>
  invoke<Filed>('correct', { charge, ...mend, reason, ...(turned && { turned }), on });
