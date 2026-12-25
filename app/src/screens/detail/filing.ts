// A filing, said the way the page says it (W3 section 7.3): in the history, in the note after an
// Undo, and for the category a split part goes to.
import { dollars, cents, isoDate, money } from '../../format';
import type { FiledAs, Shown } from '../../ipc';
import { TEXT } from '../../messages';
import { SHOP } from '../review/words';
import type { Names } from '../transactions/rows';
import { DW } from './words';

type Part = NonNullable<FiledAs['parts']>[number];

/** What the money was filed as, in one or two words: the category, or Personal. */
export function filingName(filed: Pick<FiledAs, 'used' | 'category'> | Part, names: Names): string {
  switch (filed.used) {
    case 'business':
      return (filed.category && names.categories.get(filed.category)?.name) || DW.thatCategory;
    case 'transfer':
      return TEXT.review.moved;
    case 'set_aside':
      return TEXT.review.notAgain;
    case 'review':
      return TEXT.transactions.categories.held;
    case 'split':
      return TEXT.review.split;
    default:
      return TEXT.review.personal;
  }
}

/** One answer that filed the payment, as a sentence of the history. */
export function filingSentence(filed: FiledAs, names: Names): string {
  if (filed.used === 'review') return DW.backToReview;
  if (filed.used === 'business') return DW.filedUnder(filingName(filed, names));
  if (filed.used === 'split') {
    return DW.splitInto((filed.parts ?? []).map((p) => DW.part(filingName(p, names), money(p.amount.replace('-', '')))).join(', '));
  }
  return DW.filedAs(filingName(filed, names));
}

/** The other payment of an answer "the same as" or "not the same as": its day, its words, its amount. */
export const otherText = (other: Shown | undefined) =>
  other ? [isoDate(other.date), other.text, dollars(Math.abs(cents(other.amount)))].filter(Boolean).join(', ') : DW.anotherPayment;

export const splitSaved = SHOP.splitSaved;
