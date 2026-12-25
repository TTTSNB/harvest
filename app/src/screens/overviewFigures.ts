// What Overview works out from the core's figures: placing, never counting anew. Money is added in
// whole cents and only to show a share or the sum of the places the core already named.
import { cents, dollars } from '../format';
import type { Coverage, Month, OpenRef, PlaceRef, Said, YearView } from '../ipc';
import type { Where } from './transactions/filters';
import { WORDS } from './overviewWords';

/** From here on he may stop; the same mark as Needs review. */
export const ENOUGH = 90;

const pad = (n: number) => String(n).padStart(2, '0');
const lastDay = (year: number, month: number) => new Date(Date.UTC(year, month, 0)).getUTCDate();

/** The day after an ISO day. */
export function dayAfter(iso: string): string {
  const [y, m, d] = iso.split('-').map(Number);
  return new Date(Date.UTC(y, m - 1, d + 1)).toISOString().slice(0, 10);
}

/** The last day that "No, nothing more" covers for a list that ends on `day`, answered in `year`: the end
    of the year, or the last of the up to ten days that are only assumed after the list, if those run into
    the next year. The next year is then not asked the same question again. */
export function assumedUntil(year: number, day: string): string {
  const [y, m, d] = day.split('-').map(Number);
  const assumed = new Date(Date.UTC(y, m - 1, d + 10)).toISOString().slice(0, 10);
  const end = `${year}-12-31`;
  return assumed > end ? assumed : end;
}

/** The months that are here, of those that were expected: a month with only some days is not here. */
export function monthsHere(coverage: Coverage | null): { here: number; of: number } {
  const all = (coverage?.accounts ?? []).flatMap((a) => a.months);
  const expected = all.filter((m) => m === 'covered' || m === 'part' || m === 'gap');
  return { here: expected.filter((m) => m === 'covered').length, of: expected.length };
}

export type Mark = 'covered' | 'part' | 'gap' | 'later' | 'none' | 'not_needed';

/** One mark for each month. "None": the month is not here, and he said that no statement exists for
    all of it. */
export function marksOf(coverage: Coverage, account: string, months: Month[]): Mark[] {
  const said = coverage.said.filter((s) => s.account === account);
  return months.map((month, i): Mark => {
    if (month === 'covered' || month === 'part') return month;
    const first = `${coverage.year}-${pad(i + 1)}-01`;
    const last = `${coverage.year}-${pad(i + 1)}-${pad(lastDay(coverage.year, i + 1))}`;
    if (said.some((s) => s.from <= first && (s.to === null || s.to >= last))) return 'none';
    return month === 'not_expected' ? 'not_needed' : month;
  });
}

/** The months still lacking, by account: those with a part or none at all, that he has not said are none. */
export function lacking(coverage: Coverage | null, names: (account: string) => string, monthNames: readonly string[], named: Set<string>) {
  if (!coverage) return [];
  return coverage.accounts
    .filter((a) => named.has(a.account))
    .map((a) => ({
      account: names(a.account),
      months: marksOf(coverage, a.account, a.months).flatMap((mark, i) => (mark === 'part' || mark === 'gap' ? [monthNames[i]] : [])),
    }))
    .filter((a) => a.months.length > 0);
}

export type CategoryRow = { id: string; name: string; count: number; amount: string; share: number };

/** Costs and income apart, each by size. Income stands negative in the places; he reads it without.
    A category only for his own overview is in neither. The share is of that table, from the cents. */
export function categoriesOf(year: YearView): { costs: CategoryRow[]; income: CategoryRow[] } {
  const kind = new Map(year.categories.map((c) => [c.id, c.kind]));
  const rows = year.places.filter((p) => p.place.kind === 'business' && p.place.id).map((p) => ({ id: p.place.id!, name: p.place.name ?? '', count: p.count, cents: cents(p.amount) }));
  const table = (of: 'expense' | 'income') => {
    const mine = rows.filter((r) => (kind.get(r.id) ?? 'expense') === of).map((r) => ({ ...r, cents: of === 'income' ? -r.cents : r.cents }));
    const total = mine.reduce((n, r) => n + r.cents, 0);
    return mine
      .sort((a, b) => Math.abs(b.cents) - Math.abs(a.cents))
      .map((r): CategoryRow => ({ id: r.id, name: r.name, count: r.count, amount: dollars(r.cents), share: total > 0 ? Math.round((r.cents * 100) / total) : 0 }));
  };
  return { costs: table('expense'), income: table('income') };
}

export type Outside = { key: string; label: string; why: string; pieces?: number; amount?: string; where?: Where };
type Line = Outside & { pieces: number };

/** What stands outside the two headline figures, in the order he meets it. Nothing that is nothing. */
export function outsideOf(year: YearView): Outside[] {
  const W = WORDS.outside;
  const count = (...kinds: PlaceRef['kind'][]) => year.places.filter((p) => kinds.includes(p.place.kind)).reduce((n, p) => n + p.count, 0);
  const own = year.own_only;
  const ownAmount = [cents(own.out) ? WORDS.figures.out(dollars(cents(own.out))) : '', cents(own.into) ? WORDS.figures.into(dollars(cents(own.into))) : ''].filter(Boolean).join(', ');
  const place = (kind: PlaceRef['kind']): Where => ({ place: kind });
  const lines: Line[] = [
    { key: 'own', ...W.own, pieces: own.count, amount: ownAmount, where: { ownOnly: true } },
    { key: 'personal', ...W.personal, pieces: count('personal'), where: place('personal') },
    { key: 'set_aside', ...W.set_aside, pieces: count('set_aside'), where: place('set_aside') },
    { key: 'moved', ...W.moved, pieces: count('moved'), where: place('moved') },
    { key: 'not_final', ...W.not_final, pieces: count('not_final'), where: place('not_final') },
    { key: 'waiting', ...W.waiting, pieces: count('waiting'), where: place('waiting') },
    { key: 'review', ...W.review, pieces: count('held', 'not_filed'), where: { review: true } },
    { key: 'twin', ...W.twin, pieces: count('twin'), where: place('twin') },
    { key: 'other_books', ...W.other_books, pieces: count('other_books'), where: place('other_books') },
  ].filter((l) => l.pieces > 0);
  // Two figures with no single payment behind them: no link.
  const apart = (key: 'you_and_business' | 'on_the_way'): Outside[] => (cents(year[key]) ? [{ key, ...W[key], amount: dollars(cents(year[key])) }] : []);
  return [...lines, ...apart('you_and_business'), ...apart('on_the_way')];
}

export type Missing =
  | { kind: 'days' | 'break'; account: string; from: string; to: string }
  | { kind: 'list_ends'; account: string; day: string }
  | { kind: 'whose'; account: string }
  | { kind: 'document' }
  | { kind: 'place'; place: PlaceRef; count: number; sum: string; account?: string }
  | { kind: 'not_over' }
  | { kind: 'closed'; account: string; from: string; answer?: string };

/** What the sum of a place reads like: paid out as it is, money received with its plus. */
const readSum = (total: number) => (total < 0 ? `+${dollars(-total)}` : dollars(total));

const ORDER: Missing['kind'][] = ['days', 'break', 'list_ends', 'whose', 'document', 'place', 'closed', 'not_over'];
const key = (m: Missing) => JSON.stringify(m);

/** The accounts whose missing days the year names: the others are not needed for the business. */
export const namedAccounts = (year: YearView) => new Set(year.open.flatMap((r) => ((r.kind === 'days' || r.kind === 'break') && r.account ? [r.account] : [])));

/** What is missing, from `year.open` and `coverage`. `side`: missing days of an account the year does
    not name, which the business does not need. */
export function missingOf(year: YearView, coverage: Coverage | null, said: Said[]): { main: Missing[]; side: Missing[] } {
  const main: Missing[] = [];
  const named = new Set<string>();
  const days = (r: OpenRef): Extract<Missing, { kind: 'days' | 'break' }> | null => (r.account && r.from && r.to ? { kind: r.kind as 'days' | 'break', account: r.account, from: r.from, to: r.to } : null);
  for (const ref of year.open) {
    if (ref.kind === 'days' || ref.kind === 'break') {
      const found = days(ref);
      if (found) (main.push(found), named.add(ref.account!));
    } else if (ref.kind === 'whose' && ref.account) main.push({ kind: 'whose', account: ref.account });
    else if (ref.kind === 'document') main.push({ kind: 'document' });
    else if (ref.kind === 'not_over') main.push({ kind: 'not_over' });
    else if (ref.kind === 'place' && ref.place && (ref.place.kind === 'waiting' || ref.place.kind === 'not_final')) {
      // One line for each account that waits, with its own figures.
      const account = ref.place.id;
      const of = year.places.filter((p) => p.place.kind === ref.place!.kind && p.place.id === account);
      const count = of.reduce((n, p) => n + p.count, 0);
      const line: Missing = { kind: 'place', place: ref.place, count, sum: readSum(of.reduce((n, p) => n + cents(p.amount), 0)), account };
      if (count > 0 && !main.some((m) => key(m) === key(line))) main.push(line);
    }
  }
  const side: Missing[] = [];
  for (const ref of coverage?.missing ?? []) {
    const found = ref.kind === 'days' || ref.kind === 'break' ? days(ref) : null;
    if (found && !named.has(found.account) && !side.some((s) => key(s) === key(found))) side.push(found);
  }
  for (const end of coverage?.list_ends ?? []) main.push({ kind: 'list_ends', account: end.account, day: end.day });
  if (coverage) {
    for (const s of coverage.said) {
      if (s.code !== 'closed' || s.to !== null) continue;
      const later = coverage.accounts
        .filter((a) => a.account === s.account)
        .some((a) => a.months.some((m, i) => (m === 'covered' || m === 'part') && `${coverage.year}-${pad(i + 1)}-01` > s.from));
      if (!later) continue;
      const answer = said.find((a) => a.kind === 'no_statement' && a.account === s.account && a.from === s.from && !a.until);
      main.push({ kind: 'closed', account: s.account, from: s.from, answer: answer?.answer });
    }
  }
  return { main: main.sort((a, b) => ORDER.indexOf(a.kind) - ORDER.indexOf(b.kind)), side };
}
