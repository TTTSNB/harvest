// What the list says of a question, worked out from the question itself. The order is the app's
// (`questionsOf`); nothing here says where a payment stands.
import type { Row } from '../../books';
import { cents, shownAmount } from '../../format';
import type { Shown, Suggest, YearView } from '../../ipc';
import type { KeptKey, Later } from '../../keptIpc';
import { TEXT } from '../../messages';
import { WORDS } from './words';

export const idOf = (key: KeptKey) => `${key.code}:${key.first}`;

/** The row a kept key means: by the key, else the one of its code that holds that payment. */
export const findRow = (rows: Row[], key: KeptKey): Row | undefined =>
  rows.find((r) => r.code === key.code && r.first === key.first) ?? rows.find((r) => r.code === key.code && r.charges.includes(key.first));

/** Put off, unless the shop has a payment it did not have then. */
export function putOff(row: Row, later: Later[]): { off: boolean; since: number } {
  const entry = later.find((l) => l.code === row.code && l.first === row.first);
  const since = entry?.seen ? row.charges.filter((c) => !entry.seen!.includes(c)).length : 0;
  return { off: !!entry && since === 0, since };
}

/** The payments of a question; of a pair on two lists, one of the two. */
export function chargesOf(row: Row): Shown[] {
  if (row.app) return row.app.pairs.map((pair) => pair[0]);
  if (row.group) return row.group.charges;
  return row.code === 'whose_account' || row.code === 'own_return' ? [] : (row.items?.[0].charges ?? []);
}

const newest = (charges: Shown[]) => charges.reduce<Shown | undefined>((a, b) => (a && a.date > b.date ? a : b), undefined);

/** The shop as printed on the newest payment, else what is asked. */
export function nameOf(row: Row): string {
  const text = newest(chargesOf(row))?.text;
  if (text) return text;
  return row.group ? WORDS.noName : WORDS.titles[row.code];
}

/** Money out and in of some payments: paid less what came back. */
export function moneyOf(charges: Shown[]) {
  const each = charges.map((c) => cents(c.amount));
  const total = each.reduce((a, b) => a + b, 0);
  const net = each.some((c) => c < 0) && each.some((c) => c > 0);
  const amount = shownAmount((total / 100).toFixed(2)).text;
  return { total, net, amount, text: `${amount}${total < 0 ? ` ${TEXT.review.received}` : ''}${net ? ' net' : ''}` };
}

export const categoryName = (year: YearView | null, id?: string) => year?.categories.find((c) => c.id === id)?.name ?? '';

export function accountName(year: YearView | null, id: string): string {
  const found = year?.accounts.find((a) => a.id === id);
  if (found?.name) return [found.name, found.ending].filter(Boolean).join(' ');
  return found?.ending ? TEXT.click.accountEnding(found.ending) : WORDS.someAccount;
}

/** What he filed this shop as before, as a word. */
export const filingName = (year: YearView | null, used?: string, category?: string): string =>
  used === 'personal' ? TEXT.review.personal
  : used === 'set_aside' ? TEXT.review.notAgain
  : used === 'split' ? TEXT.review.split
  : categoryName(year, category);

/** The short reason in the table. */
export function shortWhy(year: YearView | null, s: Suggest): string {
  const filing = filingName(year, s.used, s.category);
  if (s.kind === 'usual') return TEXT.review.filedTimes(s.times ?? 0, filing);
  if (s.kind === 'once') return WORDS.filedLast(filing);
  return s.kind === 'mixed' ? WORDS.differentWays : WORDS.newShop;
}
