// What Transactions keeps of how he left it, and how another screen sets it from outside (W3
// sections 6 and 13: Overview's "Not in these totals" and later the reports open this list with a
// filter). The words he searches for are the one `words` of the bar at the top; the rest has a
// name of its own here, so that the queue's own fields are never touched.
import type { PlaceRef } from '../../ipc';

export const FILTER = {
  words: 'words',
  type: 'tx.type',
  category: 'tx.category',
  account: 'tx.account',
  by: 'tx.by',
  sort: 'tx.sort',
  dir: 'tx.dir',
  /** The first row in view, as its place in the list, not in pixels: a row's height is measured. */
  scroll: 'tx.scroll',
  /** The payment whose panel is open. */
  row: 'tx.row',
} as const;

export type TypeFilter = '' | 'out' | 'in' | 'moved';
export const TYPES: TypeFilter[] = ['', 'out', 'in', 'moved'];

/** What a category filter can ask for: `review` (held, or not filed), `split`, `own_only` (a category
    that is only for his own overview), `place:<kind>` or `category:<id>`. */
export type Where = { place?: PlaceRef['kind']; category?: string; review?: boolean; ownOnly?: boolean; split?: boolean; account?: string; type?: TypeFilter; words?: string };

/** The fields of `filter` that show exactly this; to hand to `keeper.go({ filter })` before the screen opens. */
export function filterFor(where: Where): Record<string, string> {
  const category = where.place
    ? `place:${where.place}`
    : where.category
      ? `category:${where.category}`
      : where.review
        ? 'review'
        : where.ownOnly
          ? 'own_only'
          : where.split
            ? 'split'
            : '';
  return Object.fromEntries(
    [
      [FILTER.category, category],
      [FILTER.account, where.account ?? ''],
      [FILTER.type, where.type ?? ''],
      [FILTER.words, where.words ?? ''],
    ].filter(([, value]) => value),
  );
}
