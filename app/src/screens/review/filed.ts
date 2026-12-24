// What a note says of a filing: the app's figures, from what it says has changed.
import { questionsOf } from '../../books';
import { cents, dollars } from '../../format';
import type { Change, PlaceRef, Shown, TodoView, Used } from '../../ipc';
import { moneyOf } from './order';

const KIND: Record<string, PlaceRef['kind']> = { business: 'business', personal: 'personal', set_aside: 'set_aside', transfer: 'moved' };

/** How much more stands now under these uses in `year`: payments and cents, without a sign. */
export function gained(changed: Change[], year: number, uses: Used[]) {
  const wanted = (place: PlaceRef) => uses.some((u) => KIND[u.used] === place.kind && (u.used !== 'business' || u.category === place.id));
  const found = changed.filter((c) => c.year === year && wanted(c.place));
  const count = found.reduce((n, c) => n + c.after.count - c.before.count, 0);
  const total = found.reduce((n, c) => n + cents(c.after.amount) - cents(c.before.amount), 0);
  return { count, total: Math.abs(total) };
}

/** The same, or where the answer does not tell, the payments that were sent. */
export function figures(changed: Change[], year: number, uses: Used[], sent: Shown[]) {
  const now = gained(changed, year, uses);
  if (now.count > 0) return { count: now.count, amount: dollars(now.total) };
  return { count: sent.length, amount: dollars(Math.abs(moneyOf(sent).total)) };
}

/** Is any of these payments still asked about? After a fault this tells whether it was saved. */
export const asked = (charges: string[]) => (todo: TodoView) => questionsOf(todo).some((row) => row.charges.some((c) => charges.includes(c)));
