// What he told HARVEST (W3 section 8.2): each answer of `answers()` as one sentence with what stops
// holding if he takes it back, and what one click stored kept together. Pure: no word here says
// where a payment stands.
import { isoDate, shownAmount } from '../../format';
import type { Said, Shown, YearView } from '../../ipc';
import { accountName } from '../review/order';
import { SET } from './words';

export type GroupKey = keyof typeof SET.groups;
/** One line. `ids`: every answer that taking it back takes back; `inside`: the single answers of a
    click that was stored together. */
export type Entry = { key: string; ids: string[]; what: string; stops: string; when: string; inside?: Entry[] };
export type Group = { key: GroupKey; entries: Entry[] };

const GROUP: Partial<Record<Said['kind'], GroupKey>> = {
  own_return: 'business',
  paid_from: 'paid_from',
  same_money: 'same_money',
  not_same: 'not_same',
  join: 'shops',
  not_joined: 'shops',
  no_statement: 'no_statement',
};
const ORDER: GroupKey[] = ['business', 'paid_from', 'same_money', 'not_same', 'shops', 'no_statement'];

type Words = { what: string; stops: string; when: string };

/** A payment in a sentence: day, shop, amount and the account it stands on. */
const paymentOf = (year: YearView | null, c: Shown) => SET.payment(isoDate(c.date), c.text ?? '', shownAmount(c.amount).text, accountName(year, c.account));

function wordsOf(s: Said, year: YearView | null): Words | null {
  const gone = (stops: string, when = ''): Words => ({ what: SET.goneFile, stops, when });
  const [a, b] = s.charges ?? [];
  switch (s.kind) {
    case 'own_return':
      return s.choice === 'yes'
        ? { what: SET.sentence.own_return_yes, stops: SET.stops.own_return_yes, when: '' }
        : { what: SET.sentence.own_return_no, stops: SET.stops.own_return_no, when: '' };
    case 'paid_from': {
      // For the whole app the answer names the app's account and no payment; for one payment, that
      // payment and no account.
      const to = (s.to ?? []).map((id) => accountName(year, id));
      const not = (s.not_from ?? []).map((id) => accountName(year, id));
      if (s.account) {
        const app = accountName(year, s.account);
        return { what: to.length ? SET.sentence.paid_from(app, to) : SET.sentence.paid_from_none(app, not), stops: SET.stops.paid_from, when: '' };
      }
      if (!a) return gone(SET.stops.paid_from);
      const payment = paymentOf(year, a);
      return { what: to.length ? SET.sentence.paid_from_one(payment, to) : SET.sentence.paid_from_one_none(payment, not), stops: SET.stops.paid_from_one, when: '' };
    }
    case 'same_money':
    case 'not_same':
      return a && b ? { what: SET.sentence[s.kind](paymentOf(year, a), paymentOf(year, b)), stops: SET.stops[s.kind], when: '' } : gone(SET.stops[s.kind]);
    case 'join':
    case 'not_joined':
      return a && b ? { what: SET.sentence[s.kind](a.text ?? SET.aShop, b.text ?? SET.aShop), stops: SET.stops[s.kind], when: '' } : gone(SET.stops[s.kind]);
    case 'no_statement': {
      const account = s.account ? accountName(year, s.account) : '';
      if (!s.from) return null;
      return s.until
        ? { what: SET.sentence.no_statement(account, isoDate(s.from), isoDate(s.until)), stops: SET.stops.no_statement, when: '' }
        : { what: SET.sentence.closed(account, isoDate(s.from)), stops: SET.stops.closed, when: '' };
    }
    default:
      return null;
  }
}

/** The account a click's answers are about, when it is one. */
const accountOf = (s: Said) => s.account ?? s.charges?.[0]?.account;

export function toldGroups(said: Said[], year: YearView | null): Group[] {
  const entries = new Map<GroupKey, Entry[]>();
  // The first answer of a click stands for the click, where the click has more than one.
  const together = new Map<string, Said[]>();
  for (const s of said) if (s.click && GROUP[s.kind]) together.set(`${s.kind} ${s.click}`, [...(together.get(`${s.kind} ${s.click}`) ?? []), s]);
  const done = new Set<string>();
  for (const s of said) {
    const group = GROUP[s.kind];
    if (!group) continue;
    const click = s.click ? `${s.kind} ${s.click}` : '';
    const many = click ? together.get(click)! : [];
    const single = (one: Said): Entry | null => {
      const words = wordsOf(one, year);
      return words && { key: one.answer, ids: [one.answer], ...words };
    };
    let entry: Entry | null;
    if (many.length > 1) {
      if (done.has(click)) continue;
      done.add(click);
      const inside = many.map(single).filter((e): e is Entry => !!e);
      const account = new Set(many.map(accountOf)).size === 1 && accountOf(many[0]) ? accountName(year, accountOf(many[0])!) : '';
      const sentence = SET.together[s.kind as keyof typeof SET.together];
      entry =
        inside.length > 1 && sentence
          ? { key: click, ids: inside.flatMap((e) => e.ids), what: sentence(inside.length, account), stops: inside[0].stops, when: '', inside }
          : (inside[0] ?? null);
    } else entry = single(s);
    if (entry) entries.set(group, [...(entries.get(group) ?? []), entry]);
  }
  return ORDER.filter((key) => entries.has(key)).map((key) => ({ key, entries: entries.get(key)! }));
}
