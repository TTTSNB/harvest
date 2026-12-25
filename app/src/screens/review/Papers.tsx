// Payments as two lists show them, side by side (W3 section 4.2): each under the name of its
// account, with its day, its amount and how it is filed; and in words what differs, so that he need
// not look for it. Shared by the questions about payments that may be one, or that disagree.
import { cents, dollars, isoDate } from '../../format';
import type { FiledAs, Shown, YearView } from '../../ipc';
import { TEXT } from '../../messages';
import { PAIRS } from './pairsWords';
import { accountName, filingName, read } from './order';
import { SINGLE } from './singleWords';
import { SHOP } from './words';

const T = TEXT.review;

/** What one filing is, as a word: a category, Personal, moved, not counted again, or asked again. */
function word(year: YearView | null, used: string, category?: string): string {
  if (used === 'transfer') return T.moved;
  if (used === 'review') return PAIRS.sentBack;
  return filingName(year, used, category) || PAIRS.business;
}

/** How a payment is filed, in words; a split with its parts. */
export function filedWords(year: YearView | null, filed?: FiledAs): string {
  if (!filed) return PAIRS.notFiled;
  if (filed.used !== 'split') return word(year, filed.used, filed.category);
  return PAIRS.split((filed.parts ?? []).map((p) => `${word(year, p.used, p.category)} ${read(cents(p.amount))}`));
}

/** A rule's filing: "ask me each time" is a rule too. */
export const ruleWord = (year: YearView | null, rule: { used: FiledAs['used']; category?: string }): string =>
  rule.used === 'review' ? SINGLE.askEachTime : filedWords(year, rule);

/** The same, as the button says it: a split is "the split". */
export const filedLabel = (year: YearView | null, filed?: FiledAs): string => (filed?.used === 'split' ? PAIRS.theSplit : filedWords(year, filed));

/** An amount in the records' own form: two decimals, with the sign of the payment it goes with. */
export function signedAmount(amount: string, like: string): string {
  const total = Math.abs(cents(amount)) * (cents(like) < 0 ? -1 : 1);
  return `${total < 0 ? '-' : ''}${dollars(Math.abs(total)).slice(1).replace(/,/g, '')}`;
}

/** One paper's row of a payment. `line`: how it is filed, as the question words it. */
export function Paper({ charge, year, line }: { charge: Shown; year: YearView | null; line?: string }) {
  const account = accountName(year, charge.account);
  return (
    <div role="group" aria-label={account} className="paper">
      <p className="paper-name">{account}</p>
      <p>{isoDate(charge.date)}</p>
      <p>{charge.text}</p>
      <p className="number">{read(cents(charge.amount))}</p>
      <p className="filed">{line ?? filedWords(year, charge.filed)}</p>
    </div>
  );
}

/** What differs between two rows, said: the amount, which way the money went, the day, the name,
    how each is filed. */
export function differences(year: YearView | null, a: Shown, b: Shown): string {
  const parts: string[] = [Math.abs(cents(a.amount)) === Math.abs(cents(b.amount)) ? PAIRS.sameAmount : PAIRS.amountsDiffer(read(cents(a.amount)), read(cents(b.amount)))];
  if (Math.sign(cents(a.amount)) !== Math.sign(cents(b.amount))) parts.push(PAIRS.direction);
  parts.push(a.date === b.date ? PAIRS.sameDay : PAIRS.daysDiffer(isoDate(a.date), isoDate(b.date)));
  if (a.text && b.text && a.text !== b.text) parts.push(PAIRS.names(a.text, b.text));
  if (a.filed && b.filed) parts.push(JSON.stringify(a.filed) === JSON.stringify(b.filed) ? PAIRS.filedSame : PAIRS.filedDiffer);
  else if (a.filed || b.filed) parts.push(PAIRS.onlyFiled(accountName(year, (a.filed ? a : b).account)));
  return parts.join(' ');
}

/** "This decides about 2 payments, in 2030 and 2031": before he clicks, how much and which years. */
export function Decides({ payments, rows }: { payments: number; rows: Shown[] }) {
  const years = [...new Set(rows.map((r) => Number(r.date.slice(0, 4))))].sort((a, b) => a - b);
  const count = payments === 1 ? PAIRS.thisPayment : SHOP.payments(payments);
  return <p className="note">{PAIRS.decides(count, years)}</p>;
}
