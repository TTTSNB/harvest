// What the files of a year say of it (F1b): which of those that hold it ask something of him, need a
// step, or were only kept; and how many he left out. Counted from the core's open list and the rows
// of Documents; nothing here is guessed.
import type { DocumentRow, OpenRef } from '../ipc';
import { ASKED, STEP } from './Documents';

export type Files = {
  /** The rows of Documents have answered: nothing below is known before. */
  ready: boolean;
  /** Files that wait for his answer. */
  asked: number;
  /** Files that need a step of his: a better copy, a password, or leaving them out. */
  steps: number;
  /** Files kept that HARVEST did not read. */
  unread: number;
  /** Files he left out (not those that another took the place of). */
  left: number;
};

export function filesOf(open: OpenRef[], rows: DocumentRow[] | null): Files {
  if (!rows) return { ready: false, asked: 0, steps: 0, unread: 0, left: 0 };
  const byId = new Map(rows.map((r) => [r.id, r]));
  const files = { ready: true, asked: 0, steps: 0, unread: 0, left: rows.filter((r) => r.code === 'out' && !r.replaced).length };
  for (const ref of open) {
    if (ref.kind !== 'document') continue;
    const code = ref.document ? byId.get(ref.document)?.code : undefined;
    if (code && ASKED.includes(code)) files.asked += 1;
    else if (code && (STEP.includes(code) || code === 'table_too_large')) files.steps += 1;
    else files.unread += 1;
  }
  return files;
}
