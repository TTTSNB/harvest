// The lists as the app has them (W3 sections 3 and 5.4). One look of a kind at a time, so that an
// older answer never lands on a newer one. Who reads what is up to the screens.
import { createContext, useCallback, useContext, useEffect, useState, useSyncExternalStore, type ReactNode } from 'react';
import { useToday } from './clock';
import * as ipc from './ipc';
import type { AppName, Code, Coverage, Group, Item, PastView, RuleView, Said, TodoView, TxView, YearView } from './ipc';
import { useKeeper, type Keeper } from './kept';
import type { KeptKey, Later } from './keptIpc';
import { asksOf } from './screens/workbooks/ask';

export type Looks = { year: YearView; todo: TodoView; transactions: TxView[]; coverage: Coverage; rules: RuleView[]; answers: Said[]; past: PastView };
export type Look = keyof Looks;
/** `code`: why the last look gave nothing new; `again` asks once more. */
export type Book<T> = { data: T | null; code: Code | null; again: () => void };

const ASK: { [K in Look]: (year: number) => Promise<unknown> } = {
  year: ipc.year,
  todo: ipc.todo,
  transactions: ipc.transactions,
  coverage: ipc.coverage,
  rules: ipc.rules,
  answers: ipc.answers,
  past: ipc.past,
};
/** Of all years at once. */
const TIMELESS: Look[] = ['rules', 'answers', 'past'];

/** A row of the queue (W3 section 3.2), found again by its code and first payment. */
export type Row = KeptKey & { section: 1 | 2 | 3 | 4 | 5; items?: Item[]; app?: AppName; group?: Group; charges: string[] };

/** The questions of a year in the order of the screen. Inside a section the app's order stands. */
export function questionsOf(todo: TodoView, past = false): Row[] {
  const of = (charges: { id: string }[] = []) => ({ first: charges[0]?.id ?? '', charges: charges.map((c) => c.id) });
  const single = (section: 2 | 5) => (item: Item): Row => ({ section, code: item.code, items: [item], ...of(item.charges) });
  const accounts = todo.first.filter((i) => i.code === 'whose_account' || i.code === 'whose_card');
  const own = todo.first.filter((i) => i.code === 'own_return');
  const rest = (code: (c: Item['code']) => boolean) => todo.first.filter((i) => code(i.code)).map(single(2));
  return [
    // One row for all accounts and cards, whatever they are.
    ...(accounts.length ? [{ section: 1 as const, code: 'whose_account', first: '', items: accounts, charges: [] }] : []),
    ...own.map((item): Row => ({ section: 1, code: 'own_return', first: '', items: [item], charges: [] })),
    // What his past workbooks ask is one row for all of it; the page that asks it is its own.
    ...(past ? [{ section: 1 as const, code: 'past_books', first: '', charges: [] }] : []),
    ...rest((c) => !['whose_account', 'whose_card', 'own_return', 'route'].includes(c)),
    ...todo.app_names.map((app): Row => ({ section: 2, code: 'app_name', app, ...of(app.pairs.flat()) })),
    ...rest((c) => c === 'route'),
    ...todo.suggested.map((group): Row => ({ section: 3, code: 'suggested', group, ...of(group.charges) })),
    ...todo.groups.map((group): Row => ({ section: 4, code: 'shop', group, ...of(group.charges) })),
    ...todo.then.map(single(5)),
  ];
}

/** Put off, unless its shop has a payment it did not have then; `since`: how many such. */
export function putOff(row: Row, later: Later[]): { off: boolean; since: number } {
  const entry = later.find((l) => l.code === row.code && l.first === row.first);
  const since = entry?.seen ? row.charges.filter((c) => !entry.seen!.includes(c)).length : 0;
  return { off: !!entry && since === 0, since };
}

/** How many questions are left, and how many of them he has put off. The suggested shops are one. */
export function leftOf(todo: TodoView, later: Later[], past = false): { left: number; off: number } {
  const rows = questionsOf(todo, past);
  const put = (row: Row) => putOff(row, later).off;
  const shops = rows.filter((r) => r.section === 3);
  const others = rows.filter((r) => r.section !== 3);
  const all = shops.length ? [shops.every(put), ...others.map(put)] : others.map(put);
  return { left: all.length, off: all.filter(Boolean).length };
}

type Slot = {
  name: Look;
  year: number;
  snap: { data: unknown; code: Code | null };
  fresh: boolean;
  running: Promise<void> | null;
  next: Promise<void> | null;
  watchers: number;
};
/** `arrived`: years that new papers brought since the screens were opened, until he has seen it. */
/** `papers`: the years that have any, newest first; `years` has also this one and the chosen one. */
/** `yearsAre`: the years of papers are being read, are known (there may be none), or could not be read. */
type State = { year: number; years: number[]; papers: number[]; yearsAre: 'reading' | 'known' | 'failed'; waiting: boolean; cause: 'click' | 'files'; arrived: number[] };

/** How long a look is waited for. A click must not stay without its note because a list hangs. */
const LIMIT = 8000;

/** The answer, or after `LIMIT` `else`; an answer that comes later has nowhere to go. */
function bounded<T>(answer: Promise<T>, or: T): Promise<T> {
  return new Promise((done) => {
    const limit = setTimeout(() => done(or), LIMIT);
    void answer.then((value) => {
      clearTimeout(limit);
      done(value);
    });
  });
}

function createBooks(keeper: Keeper, today: number, broken: () => void) {
  const slots = new Map<string, Slot>();
  const listeners = new Set<() => void>();
  let known: number[] | null = null;
  /** The looks for the years that have been sent: only the last one counts. */
  let asked = 0;
  let chosen = false;
  let holds = 0;
  let started = false;
  /** The year at the top is settled: before that nothing is read for it. */
  let ready = !!keeper.get().year;
  let state: State = { year: keeper.get().year || today, years: [], papers: [], yearsAre: 'reading', waiting: false, cause: 'click', arrived: [] };

  const emit = () => listeners.forEach((listener) => listener());
  function set(part: Partial<State>) {
    const next = { ...state, ...part };
    const years = [...new Set([...(known ?? []), today, next.year])].sort((a, b) => b - a);
    state = { ...next, years: years.join() === state.years.join() ? state.years : years };
    keeper.at(state.year);
    emit();
  }
  set({});

  function slot(name: Look, year: number): Slot {
    const at = TIMELESS.includes(name) ? name : `${name} ${year}`;
    let found = slots.get(at);
    if (!found) slots.set(at, (found = { name, year, snap: { data: null, code: null }, fresh: false, running: null, next: null, watchers: 0 }));
    return found;
  }

  function take(of: Slot, answer: unknown) {
    const code = answer && typeof answer === 'object' && 'code' in answer ? (answer as { code: Code }).code : null;
    if (code === 'io') broken();
    // An update stops all looks for a moment; its own screen says so.
    if (code === 'updating') of.snap = { data: of.snap.data, code: null };
    else if (code) of.snap = { data: code === 'empty_year' ? null : of.snap.data, code };
    else {
      of.snap = { data: answer, code: null };
      if (of.name === 'todo') {
        const todo = answer as TodoView;
        keeper.heard(todo.also_changed);
        keeper.queue(of.year, questionsOf(todo));
      }
    }
    emit();
  }

  /** Ends once an answer is here that was asked for after this call, or none came in time. */
  function read(of: Slot): Promise<void> {
    if (of.running) {
      return (of.next ??= of.running.then(() => {
        of.next = null;
        return read(of);
      }));
    }
    of.fresh = true;
    const answer: Promise<unknown> = ASK[of.name](of.year).catch(() => ({ code: 'fault' }));
    return (of.running = bounded(answer, { code: 'fault' }).then((got) => {
      of.running = null;
      take(of, got);
    }));
  }

  const watched = () => [...slots.values()].filter((of) => of.watchers && (TIMELESS.includes(of.name) || of.year === state.year));

  async function years() {
    const mine = (asked += 1);
    const answer = await bounded(ipc.years().catch(() => null), null);
    if (mine !== asked) return;
    // A later look that fails does not make known years unknown.
    if (!Array.isArray(answer) && state.yearsAre !== 'known') set({ yearsAre: 'failed' });
    if (Array.isArray(answer)) {
      state = { ...state, yearsAre: 'known' };
      const before = known;
      known = answer;
      const papers = [...answer].sort((a, b) => b - a);
      if (papers.join() !== state.papers.join()) state = { ...state, papers };
      // Once: afterwards the year does not move by itself.
      if (!chosen && !keeper.get().year) {
        const newest = [...answer].sort((a, b) => b - a);
        set({ year: newest.find((y) => y < today) ?? newest[0] ?? today });
      }
      chosen = true;
      const come = before ? answer.filter((y) => !before.includes(y) && y !== state.year) : [];
      set(come.length ? { arrived: [...new Set([...state.arrived, ...come])].sort((a, b) => a - b) } : {});
    }
    if (ready) return;
    ready = true;
    for (const of of watched()) if (!of.fresh) void read(of);
  }

  /** Reads again what is on the screen; the rest when it is next shown. Ends once all of it has
      come, which a click waits for, and at the latest after `LIMIT`. */
  function reread(cause: State['cause']): Promise<unknown> {
    set({ cause, waiting: false });
    void years();
    const awaited: Promise<void>[] = [];
    for (const of of slots.values()) {
      of.fresh = false;
      if (of.watchers && ready) awaited.push(read(of));
    }
    return bounded<unknown>(Promise.all(awaited), null);
  }

  return {
    get: () => state,
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    start() {
      if (started) return;
      started = true;
      void years();
    },
    snap: (name: Look, year: number) => slot(name, year).snap,
    watch(name: Look, year: number) {
      const of = slot(name, year);
      of.watchers += 1;
      if (!of.fresh && ready) void read(of);
      return () => void (of.watchers -= 1);
    },
    again: (name: Look, year: number) => void read(slot(name, year)),
    choose(year: number) {
      chosen = true;
      ready = true;
      keeper.go({ year });
      set({ year, arrived: state.arrived.filter((y) => y !== year) });
    },
    dismissArrived: () => set({ arrived: [] }),
    /** Asks for the years again, after they could not be read. */
    askYears() {
      set({ yearsAre: 'reading' });
      void years();
    },
    /** After a click of his. */
    changed: () => reread('click').then(() => {}),
    /** After a file was read: not under an open form or a tick of his. */
    filesChanged: () => (holds ? set({ waiting: true }) : void reread('files')),
    show: () => void reread('files'),
    hold() {
      holds += 1;
      return () => void (holds -= 1);
    },
  };
}

type Store = ReturnType<typeof createBooks>;
const Context = createContext<Store | null>(null);

/** Inside `KeptProvider`, once. `broken`: the records can no longer be read. */
export function BooksProvider({ children, broken = () => {} }: { children: ReactNode; broken?: () => void }) {
  const keeper = useKeeper();
  const { year } = useToday();
  const [store] = useState(() => createBooks(keeper, year, broken));
  useEffect(() => store.start(), [store]);
  return <Context.Provider value={store}>{children}</Context.Provider>;
}

function useStore(): Store {
  const store = useContext(Context);
  if (!store) throw new Error('no BooksProvider around this screen');
  return store;
}

/** The year at the top, the years to choose from, and whether new questions wait to be shown. */
export function useBooks() {
  const store = useStore();
  const state = useSyncExternalStore(store.subscribe, store.get);
  return { ...state, askYears: store.askYears, dismissArrived: store.dismissArrived, choose: store.choose, changed: store.changed, filesChanged: store.filesChanged, show: store.show };
}

/** One list of the year at the top, read when a screen first wants it and after each change. */
export function useBook<K extends Look>(name: K): Book<Looks[K]> {
  const store = useStore();
  const { year } = useSyncExternalStore(store.subscribe, store.get);
  const snap = useSyncExternalStore(store.subscribe, () => store.snap(name, year));
  useEffect(() => store.watch(name, year), [store, name, year]);
  const again = useCallback(() => store.again(name, year), [store, name, year]);
  return { data: snap.data as Looks[K] | null, code: snap.code, again };
}

/** Whether his past workbooks have something to ask: the row of Needs review, and its count. */
export function usePastAsks(): boolean {
  const { data } = useBook('past');
  return !!data && asksOf(data);
}

/** A screen with a form open or something ticked by him says so: the list stays as it is. */
export function useHold(on: boolean) {
  const store = useStore();
  useEffect(() => (on ? store.hold() : undefined), [on, store]);
}
