// The list of payments as the screen draws it (W3 section 6): one row for each payment, made once
// for each load of the records, then searched, filtered, sorted and added up. The page never works
// out where a payment stands: it reads that from the pieces the core sends, and only words it.
import { cents, dollars, isoDate } from '../../format';
import type { CategoryKind, PlaceRef, TxView, YearView } from '../../ipc';
import { TEXT } from '../../messages';
import { TYPES, type TypeFilter } from './filters';
import { WORDS } from './words';

type Kind = PlaceRef['kind'];
export type Names = { year: number; accounts: Map<string, string>; categories: Map<string, { name: string; kind: CategoryKind }> };
export type Tag = 'split' | 'refund' | 'card' | 'notFinal';
export type By = keyof typeof WORDS.by;

export type Row = {
  id: string;
  view: TxView;
  date: string;
  day: string;
  shop: string;
  account: string;
  accountName: string;
  /** In cents, as the core signs it: money paid is positive, money received negative. */
  amount: number;
  /** What the Category column says. */
  category: string;
  /** What a category filter can ask for: see `filters.ts`. */
  keys: string[];
  type: Exclude<TypeFilter, ''>;
  by: By;
  byText: string;
  /** What counts in the business totals, in cents; `null` while the payment does not count yet. */
  counted: number | null;
  tags: Tag[];
  kinds: Kind[];
  /** Everything a search looks in, lower case, made once. */
  haystack: string;
  /** For the order of shops. */
  name: string;
};

export function namesOf(year: number, data: Pick<YearView, 'accounts' | 'categories'> | null): Names {
  const accounts = new Map<string, string>();
  for (const a of data?.accounts ?? []) accounts.set(a.id, a.name ?? WORDS.account(a.ending));
  return { year, accounts, categories: new Map((data?.categories ?? []).map((c) => [c.id, { name: c.name, kind: c.kind }])) };
}

export const accountName = (names: Names, id: string | undefined) => (id && names.accounts.get(id)) || WORDS.account(null);

/** `Dec 5`, with the year where it is not the one at the top. */
export function shortDay(iso: string, year: number): string {
  const text = isoDate(iso);
  return Number(iso.slice(0, 4)) === year ? text.replace(/, \d+$/, '') : text;
}

/** A sum in cents as the records write an amount. */
export const plain = (total: number) => `${total < 0 ? '-' : ''}${Math.floor(Math.abs(total) / 100)}.${String(Math.abs(total) % 100).padStart(2, '0')}`;

const MOVED: Kind[] = ['moved', 'set_aside', 'twin'];
/** What stands in a place that is final: a payment whose every piece is there counts. */
const SETTLED: Kind[] = ['business', 'personal', 'set_aside', 'moved', 'twin', 'other_books'];

const placeLabels = TEXT.transactions.categories as Record<string, string>;
const placeName = (kind: Kind) => placeLabels[kind] ?? (TEXT.documents.places as Record<string, string>)[kind] ?? TEXT.transactions.categories.held;

/** The key of a category filter and its words, for each piece of a payment. */
export function keysOf(view: TxView, names: Names): [string, string][] {
  const found = new Map<string, string>();
  for (const { place } of view.pieces) {
    if (place.kind === 'business') {
      const known = place.id ? names.categories.get(place.id) : undefined;
      const label = place.name ?? known?.name ?? TEXT.documents.places.business;
      found.set(`category:${place.id ?? label}`, label);
      if (known?.kind === 'not_counted') found.set('own_only', WORDS.ownOnly);
    } else if (place.kind === 'held' || place.kind === 'not_filed') {
      found.set('review', TEXT.transactions.filters.needsReview);
    } else {
      found.set(`place:${place.kind}`, placeName(place.kind));
    }
  }
  if (view.pieces.length > 1) found.set('split', TEXT.transactions.categories.split);
  return [...found];
}

const BY: Record<string, By> = { filed: 'you', always: 'rule', route: 'rule', account: 'account', pair: 'pair', paper: 'paper', learned: 'learned' };
const BY_TEXT = TEXT.transactions.filedBy;
const PLAIN: Record<Exclude<By, 'pair'>, string> = {
  you: BY_TEXT.filed, rule: BY_TEXT.always, account: BY_TEXT.account, paper: BY_TEXT.paper, learned: BY_TEXT.learned, nothing: BY_TEXT.nothing,
};

const MONTHS = /\b(jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*\s+(\d{1,2})\b/g;
/** `$`, `+` and the commas of a number do not count; `dec 5` is one word. */
export function wordsOf(text: string): string[] {
  const plainText = text.toLowerCase().replace(/[$+,]/g, '');
  const days = [...plainText.matchAll(MONTHS)].map((m) => `${m[1]} ${Number(m[2])}`);
  return [...days, ...plainText.replace(MONTHS, ' ').split(/\s+/).filter(Boolean)];
}

export function rowsOf(view: TxView[], names: Names): Row[] {
  return view.map((v): Row => {
    const pieces = v.pieces;
    const kinds = pieces.map((p) => p.place.kind);
    const amount = cents(v.amount);
    const shop = v.payee ?? v.text ?? '';
    const by = BY[pieces[0]?.step] ?? 'nothing';
    const partner = pieces[0]?.partner;
    const known = (p: (typeof pieces)[number]) => (p.place.id ? names.categories.get(p.place.id) : undefined);
    const keys = keysOf(v, names);
    const category = pieces.length > 1 ? TEXT.transactions.categories.split : (keys.find(([k]) => k !== 'own_only')?.[1] ?? placeName('held'));
    const settled = pieces.length > 0 && kinds.every((k) => SETTLED.includes(k));
    const business = pieces.filter((p) => p.place.kind === 'business').reduce((sum, p) => sum + cents(p.amount), 0);
    const refund = amount < 0 && pieces.some((p) => p.place.kind === 'business' && known(p)?.kind === 'expense');
    const tags: Tag[] = [
      ...(pieces.length > 1 ? (['split'] as const) : []),
      ...(refund ? (['refund'] as const) : []),
      ...(v.card ? (['card'] as const) : []),
      ...(kinds.includes('not_final') ? (['notFinal'] as const) : []),
    ];
    const accountText = accountName(names, v.account);
    const day = isoDate(v.date).toLowerCase().replace(',', '');
    return {
      id: v.id,
      view: v,
      date: v.date,
      day: shortDay(v.date, names.year),
      shop: shop || WORDS.noName,
      account: v.account,
      accountName: accountText,
      amount,
      category,
      keys: keys.map(([k]) => k),
      type: kinds.length > 0 && kinds.every((k) => MOVED.includes(k)) ? 'moved' : amount < 0 ? 'in' : 'out',
      by,
      byText: by === 'pair' ? (partner ? BY_TEXT.pair(accountName(names, partner.account)) : WORDS.by.pair) : PLAIN[by],
      counted: settled ? business : null,
      tags,
      kinds,
      haystack: [shop, v.text, accountText, category, day, v.date, plain(Math.abs(amount)), v.card].filter(Boolean).join('\n').toLowerCase(),
      name: shop.toLowerCase(),
    };
  });
}

export type Filters = { type: TypeFilter; category: string; account: string; by: string; words: string };

const DAY = /^([a-z]{3}) (\d+)$/;
export function select(rows: Row[], f: Filters): Row[] {
  const words = wordsOf(f.words).map((w) => (DAY.test(w) ? new RegExp(`${w}(?!\\d)`) : w));
  return rows.filter(
    (r) =>
      (!f.type || r.type === f.type) &&
      (!f.category || r.keys.includes(f.category)) &&
      (!f.account || r.account === f.account) &&
      (!f.by || r.by === f.by) &&
      words.every((w) => (typeof w === 'string' ? r.haystack.includes(w) : w.test(r.haystack))),
  );
}

export type SortKey = 'date' | 'shop' | 'amount';
export type Dir = 'up' | 'down';
export const SORTS: SortKey[] = ['date', 'shop', 'amount'];
/** Where each column starts: the newest, A to Z, the biggest. */
export const FIRST: Record<SortKey, Dir> = { date: 'down', shop: 'up', amount: 'down' };

export function order(rows: Row[], key: SortKey, dir: Dir): Row[] {
  const sign = dir === 'up' ? 1 : -1;
  const newest = (a: Row, b: Row) => (a.date < b.date ? 1 : a.date > b.date ? -1 : 0);
  const compare: Record<SortKey, (a: Row, b: Row) => number> = {
    date: (a, b) => (a.date < b.date ? -1 : a.date > b.date ? 1 : 0),
    shop: (a, b) => (a.name < b.name ? -1 : a.name > b.name ? 1 : 0),
    amount: (a, b) => Math.abs(a.amount) - Math.abs(b.amount),
  };
  // `sort` is stable, so payments of one day keep the order the core gave them.
  return [...rows].sort((a, b) => sign * compare[key](a, b) || (key === 'date' ? 0 : newest(a, b)));
}

/** Out and in apart, never netted; and what counts, in cents. Of the rows given, not of the year. */
export function totals(rows: Row[]) {
  const sum = { out: 0, into: 0, countedOut: 0, countedIn: 0 };
  for (const r of rows) {
    if (r.amount < 0) sum.into -= r.amount;
    else sum.out += r.amount;
    if (r.counted === null) continue;
    if (r.counted < 0) sum.countedIn -= r.counted;
    else sum.countedOut += r.counted;
  }
  return sum;
}

export const foot = (rows: Row[]) => {
  const t = totals(rows);
  return TEXT.transactions.foot(dollars(t.out), dollars(t.into), dollars(t.countedOut), dollars(t.countedIn));
};

export type Option = { value: string; label: string };
export type Options = { type: Option[]; category: Option[]; account: Option[]; by: Option[] };

export function optionsOf(rows: Row[], names: Names): Options {
  const labels = new Map<string, string>();
  const accounts = new Map<string, string>();
  const steps = new Set<By>();
  for (const r of rows) {
    for (const [key, label] of keysOf(r.view, names)) labels.set(key, label);
    accounts.set(r.account, r.accountName);
    steps.add(r.by);
  }
  const named = (prefix: string) => [...labels].filter(([k]) => k.startsWith(prefix));
  const byLabel = (a: [string, string], b: [string, string]) => a[1].localeCompare(b[1]);
  const category = [
    ...(labels.has('review') ? [['review', labels.get('review')!] as [string, string]] : []),
    ...named('category:').sort(byLabel),
    ...(labels.has('own_only') ? [['own_only', WORDS.ownOnly] as [string, string]] : []),
    ...(labels.has('split') ? [['split', labels.get('split')!] as [string, string]] : []),
    ...named('place:').sort(byLabel),
  ];
  return {
    type: TYPES.map((value) => ({ value, label: value ? TEXT.transactions.types[value] : TEXT.transactions.types.all })),
    category: [{ value: '', label: WORDS.allCategories }, ...category.map(([value, label]) => ({ value, label }))],
    account: [{ value: '', label: WORDS.allAccounts }, ...[...accounts].sort(byLabel).map(([value, label]) => ({ value, label }))],
    by: [{ value: '', label: WORDS.anyone }, ...(Object.keys(WORDS.by) as By[]).filter((k) => steps.has(k)).map((value) => ({ value, label: WORDS.by[value] }))],
  };
}
