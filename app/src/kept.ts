// What the page keeps over a restart or an update (W3 section 9): where he was, what he has half
// typed, what he put off or dismissed. The screens never see how it is stored.
//
// A screen uses it so: `const later = useKept((k) => k.later)` to read (select a part as it is, never
// build a new list in the selector, or React draws without end), `const keeper = useKeeper()` to tell
// it what he did, `useKept((k) => draftOf(k, question))` to fill a form again, `keeper.setTyped` or
// `keeper.setDraft` on each change of it. The drafts of a question he answered go through `Click`.
//
// Where the kept text cannot be read, or is of a newer version, nothing is written over it: all stays
// in memory, the read is tried again at each flush, and then both are brought together.
import { createContext, createElement, useContext, useEffect, useState, useSyncExternalStore, type ReactNode } from 'react';
import type { Told } from './ipc';
import { remember, remembered, type Draft, type Kept, type KeptKey, type Later } from './keptIpc';

/** What the app takes, in bytes of UTF-8. */
export const LIMIT = 256 * 1024;
const WAIT = 500;
const CLICKS = 100;
const GONE_FOR = 30 * 86_400;
/** A read that takes longer is taken up again later; the screens do not wait for it. */
const READ_LIMIT = 3000;

/** The drafts of pages that are not rows of the queue start with this. */
export const PAGE = 'past:';

const EMPTY: Kept = { version: 1, year: 0, screen: '', row: null, filter: {}, drafts: [], later: [], shares: {}, lines: [], dismissed: [], clicks: [] };

// Seconds, to count from; the day he reads still comes from `clock.ts` alone.
const now = () => Math.floor(Date.now() / 1000);

const same = (a: KeptKey, b: KeptKey) => a.code === b.code && a.first === b.first;
/** Equal whatever the order of the keys. */
const equal = (a: unknown, b: unknown) => stable(a) === stable(b);
const stable = (value: unknown) =>
  JSON.stringify(value, (_, v: unknown) => (isObject(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => (a < b ? -1 : 1))) : v));

/** One line for each paper, and one for each two accounts, as the app holds them. */
const lineOf = (t: Told) => JSON.stringify([t.document, t.because?.account, t.because?.other, t.moved?.year]);
/** What must change for a dismissed line to return. A category's new name is not a new figure. */
const figures = (t: Told) =>
  JSON.stringify([
    t.because?.count,
    t.moved?.count,
    ...t.changes.map((c) => JSON.stringify([c.year, c.place.kind, c.place.id, c.before.count, c.before.amount, c.after.count, c.after.amount])).sort(),
  ]);

// What comes back is checked part by part: a wrong one is dropped, and nothing throws.
function isObject(v: unknown): v is Record<string, unknown> {
  return typeof v === 'object' && v !== null && !Array.isArray(v);
}
const isText = (v: unknown): v is string => typeof v === 'string';
const isNumber = (v: unknown): v is number => typeof v === 'number' && Number.isFinite(v);
const list = <T>(v: unknown, is: (item: unknown) => item is T): T[] => (Array.isArray(v) ? v.filter(is) : []);
const record = <T>(v: unknown, is: (item: unknown) => item is T): Record<string, T> =>
  isObject(v) ? (Object.fromEntries(Object.entries(v).filter(([, item]) => is(item))) as Record<string, T>) : {};
const isKey = (v: unknown): v is KeptKey => isObject(v) && isText(v.code) && isText(v.first);
const isSum = (v: unknown) => isObject(v) && isNumber(v.count) && isText(v.amount);
const isChange = (v: unknown): v is Told['changes'][number] => isObject(v) && isNumber(v.year) && isObject(v.place) && isText(v.place.kind) && isSum(v.before) && isSum(v.after);
const isTold = (v: unknown): v is Told =>
  isObject(v) &&
  v.code === 'also_changed' &&
  (v.why === 'file' || v.why === 'account' || v.why === 'workbook') &&
  (v.click === null || isText(v.click)) &&
  (v.document === undefined || isText(v.document)) &&
  (v.because === undefined || (isObject(v.because) && isText(v.because.account) && isText(v.because.other) && isNumber(v.because.count))) &&
  (v.moved === undefined || (isObject(v.moved) && isNumber(v.moved.year) && isNumber(v.moved.count))) &&
  Array.isArray(v.changes) &&
  v.changes.every(isChange);
const isClick = (v: unknown): v is Kept['clicks'][number] => isObject(v) && isText(v.id) && isNumber(v.at) && isText(v.line);

const expired = (d: Draft) => d.gone !== undefined && now() - d.gone > GONE_FOR;
/** The parts in the order of the contract; what is absent is left out. */
const draft = ({ code, first, typed, chose, unticked, gone, year, seen }: Draft): Draft => ({
  code,
  first,
  typed,
  chose,
  unticked,
  ...(gone === undefined ? {} : { gone }),
  ...(year === undefined ? {} : { year }),
  ...(seen?.length ? { seen } : {}),
});
const later = ({ code, first, seen }: Later): Later => ({ code, first, ...(seen?.length ? { seen } : {}) });

/** A row of the queue: its key and its payments. */
export type Asked = KeptKey & { charges?: string[] };
const name = (k: KeptKey) => JSON.stringify([k.code, k.first]);
/** The row that asks `item` now: by its key, else the one of its code that still holds one of its
    payments. A statement that brings an earlier payment, or the first one being filed, does not make
    it another question. */
function found(rows: Asked[], item: KeptKey & { seen?: string[]; unticked?: string[] }): Asked | undefined {
  const of = [item.first, ...(item.unticked ?? []), ...(item.seen ?? [])].filter(Boolean);
  return rows.find((r) => same(r, item)) ?? rows.find((r) => r.code === item.code && r.charges?.some((c) => of.includes(c)));
}
/** One for each key: the last stands. */
const unique = <T extends KeptKey>(items: T[]) => [...new Map(items.map((i) => [name(i), i])).values()];

/** `null`: of a newer version, which may mean something else by the same words. */
function read(text: string | null): Kept | null {
  let v: unknown;
  try {
    v = JSON.parse(text ?? '');
  } catch {
    return EMPTY;
  }
  if (isObject(v) && isNumber(v.version) && v.version > 1) return null;
  if (!isObject(v) || v.version !== 1) return EMPTY;
  return {
    version: 1,
    year: isNumber(v.year) ? v.year : 0,
    screen: isText(v.screen) ? v.screen : '',
    row: isKey(v.row) ? { code: v.row.code, first: v.row.first } : null,
    filter: record(v.filter, isText),
    drafts: list(v.drafts, isKey)
      .map((d) => {
        const { typed, chose, unticked, gone, year, seen } = d as unknown as Record<string, unknown>;
        // An earlier text kept the year among his choices.
        const { _year, ...choices } = record(chose, isText);
        return draft({
          code: d.code,
          first: d.first,
          typed: record(typed, isText),
          chose: choices,
          unticked: list(unticked, isText),
          gone: isNumber(gone) ? gone : undefined,
          year: isNumber(year) ? year : Number(_year) || undefined,
          seen: list(seen, isText),
        });
      })
      .filter((d) => !expired(d)),
    later: list(v.later, isKey).map((k) => later({ code: k.code, first: k.first, seen: list((k as Later).seen, isText) })),
    shares: record(v.shares, isNumber),
    lines: list(v.lines, isTold),
    dismissed: list(v.dismissed, isTold),
    clicks: list(v.clicks, isClick).slice(0, CLICKS),
  };
}

const size = (value: unknown) => new TextEncoder().encode(JSON.stringify(value)).length;

/** The text to send. Over the limit, the least missed goes first: dismissed lines (one may come back),
    old clicks, drafts of questions that are gone, the oldest lines, what he put off, and only then
    what he typed, longest ago first. The screen keeps all of it until the app closes. */
function fit(kept: Kept): string {
  let text = JSON.stringify(kept);
  let over = size(kept) - LIMIT;
  if (over <= 0) return text;
  const order: object[] = [
    ...kept.dismissed,
    ...[...kept.clicks].reverse(),
    ...kept.drafts.filter((d) => d.gone !== undefined).sort((a, b) => a.gone! - b.gone!),
    ...kept.lines,
    ...kept.later,
    ...kept.drafts.filter((d) => d.gone === undefined),
  ];
  const out = new Set<object>();
  const stays = (item: object) => !out.has(item);
  for (const item of order) {
    out.add(item);
    // The comma too; the last of a list has none, so the text is measured again below.
    over -= size(item) + 1;
    if (over > 0) continue;
    const less = {
      ...kept,
      drafts: kept.drafts.filter(stays),
      later: kept.later.filter(stays),
      lines: kept.lines.filter(stays),
      dismissed: kept.dismissed.filter(stays),
      clicks: kept.clicks.filter(stays),
    };
    text = JSON.stringify(less);
    over = size(less) - LIMIT;
    if (over <= 0) break;
  }
  return text;
}

export type Keeper = ReturnType<typeof createKeeper>;

/** One thing he did, as a change of what is kept. `again`: it is made a second time, on the text
    that could not be read before, and must lose nothing of that. */
type Op = (kept: Kept, again: boolean) => Partial<Kept>;

export function createKeeper() {
  let kept = EMPTY;
  let first = EMPTY;
  let dirty = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let loading: Promise<void> | undefined;
  let reading: Promise<void> | undefined;
  /** What he did while the kept text could not be read; `null` once it is. */
  let unread: Op[] | null = null;
  /** The kept text is here: a read begun earlier, that answers late, holds only an older one. */
  let have = false;
  let top = 0;
  let rows: Asked[] = [];
  const listeners = new Set<() => void>();

  /** Reads the kept text, if it can be had and is not of a newer version. */
  function attempt(): Promise<void> {
    return (reading ??= new Promise<void>((done) => {
      const failed = () => {
        if (!have) unread ??= [];
        done();
      };
      const limit = setTimeout(failed, READ_LIMIT);
      remembered().then(
        (text) => {
          clearTimeout(limit);
          if (have) return done();
          // `{code}`: the app could not read the file, which may be whole.
          const old = text === null || isText(text) ? read(text) : null;
          if (!old) return failed();
          have = true;
          const ops = unread ?? [];
          unread = null;
          first = old;
          kept = ops.reduce((all, op) => ({ ...all, ...op(all, true) }), old);
          dirty = ops.length > 0;
          listeners.forEach((listener) => listener());
          done();
        },
        () => {
          clearTimeout(limit);
          failed();
        },
      );
    }).finally(() => {
      reading = undefined;
    }));
  }

  function send() {
    if (!dirty) return;
    dirty = false;
    // Refused: it goes again with the next change or when he leaves. No timer of its own, which
    // would knock on a full disk for ever, and no word to him: nothing he did has failed.
    const again = () => {
      dirty = true;
    };
    remember(fit(kept)).then((refusal) => {
      if (refusal) again();
    }, again);
  }

  /** Sends what has changed, without waiting out the half second. */
  function flush() {
    clearTimeout(timer);
    timer = undefined;
    if (!unread) return send();
    void attempt().then(() => {
      if (!unread) send();
    });
  }

  function put(op: Op) {
    const part = op(kept, false);
    unread?.push(op);
    const changed = (Object.keys(part) as (keyof Kept)[]).filter((name) => !equal(kept[name], part[name]));
    if (changed.length === 0) return;
    // A part that is equal keeps its old object, so that no screen is drawn for it.
    kept = { ...kept, ...Object.fromEntries(changed.map((name) => [name, part[name]])) };
    dirty = true;
    // From the first change, not the last: someone who types without a pause is saved too.
    timer ??= setTimeout(flush, WAIT);
    listeners.forEach((listener) => listener());
  }

  /** A draft with some parts changed; `typed` and `chose` from the parts as they are then. */
  function change(key: KeptKey, parts: (old?: Draft, again?: boolean) => Partial<Pick<Draft, 'typed' | 'chose' | 'unticked'>>) {
    const year = top;
    const asked = found(rows, key)?.charges;
    put((k, again) => {
      const old = k.drafts.find((d) => same(d, key));
      const given = parts(old, again);
      const typed = given.typed ?? old?.typed ?? {};
      const chose = given.chose ?? old?.chose ?? {};
      const unticked = given.unticked ?? old?.unticked ?? [];
      const others = k.drafts.filter((d) => d !== old);
      if (!Object.values(typed).some(Boolean) && Object.keys(chose).length === 0 && unticked.length === 0) return { drafts: others };
      const next = draft({ ...key, typed, chose, unticked, year: old?.year ?? (year || k.year || undefined), seen: asked ?? old?.seen });
      // The one typed in last stands last: the size limit takes from the front.
      return !old || !equal(old, next) ? { drafts: [...others, next] } : {};
    });
  }

  return {
    get: () => kept,
    /** As it was read at the start: the share shown then, for one. */
    atStart: () => first,
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    /** Once. Where the text cannot be had, the screens start empty and it is asked for again. */
    load: () => (loading ??= attempt()),
    flush,
    /** The year at the top, for the drafts. Not kept: only a year he sorted or chose is. */
    at: (year: number) => {
      top = year;
    },
    /** Where he is. Of `filter` the fields given change; an empty one is cleared. */
    go: (to: Partial<Pick<Kept, 'year' | 'screen' | 'row' | 'filter'>>) =>
      put((k) =>
        to.filter ? { ...to, filter: Object.fromEntries(Object.entries({ ...k.filter, ...to.filter }).filter(([, v]) => v !== '')) } : to,
      ),
    /** What he typed, chose or unticked for a question; a part not given stays. All empty: no draft. */
    setDraft: (key: KeptKey, parts: Partial<Pick<Draft, 'typed' | 'chose' | 'unticked'>>) =>
      change(key, (old, again) =>
        again
          ? {
              typed: parts.typed && { ...old?.typed, ...parts.typed },
              chose: parts.chose && { ...old?.chose, ...parts.chose },
              unticked: parts.unticked && [...new Set([...(old?.unticked ?? []), ...parts.unticked])],
            }
          : parts,
      ),
    /** One typed field; the others stay. */
    setTyped: (key: KeptKey, field: string, text: string) => change(key, (old) => ({ typed: { ...old?.typed, [field]: text } })),
    /** A stored answer: the draft and "Decide later" are done with. */
    answered: (key: KeptKey) => put((k) => ({ drafts: k.drafts.filter((d) => !same(d, key)), later: k.later.filter((l) => !same(l, key)) })),
    /** The questions of `year` as just read: a draft or "Decide later" moves to the row that holds its
        payments now; a draft of a question that is not among them starts its 30 days. */
    queue(year: number, asked: Asked[]) {
      rows = asked;
      const at = now();
      put((k) => {
        const drafts = k.drafts.map((d) => {
          // The page of his past workbooks is no question of the queue: its drafts wait for him.
          if (d.code.startsWith(PAGE)) return d;
          const here = (d.year ?? year) === year;
          // By key in any year; by payments only in its own.
          const row = here ? found(asked, d) : asked.find((r) => same(r, d));
          if (row) return draft({ ...d, first: row.first, gone: undefined, seen: row.charges ?? d.seen });
          return here && d.gone === undefined ? draft({ ...d, gone: at }) : d;
        });
        return {
          drafts: unique(drafts).filter((d) => !expired(d)),
          later: unique(k.later.map((l) => later({ ...l, first: found(asked, l)?.first ?? l.first }))),
        };
      });
    },
    /** "Decide later", or taken back. The payments it has now are kept with it. */
    later(key: KeptKey, on: boolean) {
      const seen = found(rows, key)?.charges;
      put((k) => {
        if (k.later.some((l) => same(l, key)) === on) return {};
        return { later: on ? [...k.later, later({ ...key, seen })] : k.later.filter((l) => !same(l, key)) };
      });
    },
    /** The share just shown for a year. */
    share: (year: number, share: number) => put((k) => ({ shares: { ...k.shares, [year]: share } })),
    /** The lines the app tells (`todo.also_changed`). What to show is `lines`. */
    heard(told: Told[]) {
      put((k) => {
        let { lines, dismissed } = k;
        for (const line of told) {
          const at = lineOf(line);
          const gone = dismissed.find((d) => lineOf(d) === at);
          if (gone && figures(gone) === figures(line)) continue;
          if (gone) dismissed = dismissed.filter((d) => d !== gone);
          const old = lines.find((l) => lineOf(l) === at);
          if (old && equal(old, line)) continue;
          lines = [...lines.filter((l) => l !== old), line];
        }
        return { lines, dismissed };
      });
    },
    /** "I have seen it". */
    dismiss(line: Told) {
      const other = (t: Told) => lineOf(t) !== lineOf(line);
      put((k) => ({ lines: k.lines.filter(other), dismissed: [...k.dismissed.filter(other), line] }));
    },
    /** Lines that have nothing left to say: the file no longer counts, or it was undone. */
    dropLines: (gone: (line: Told) => boolean) => put((k) => ({ lines: k.lines.filter((line) => !gone(line)) })),
    /** A stored click, for "Your last answers". */
    click(id: string, line: string) {
      const at = now();
      put((k) => ({ clicks: [{ id, at, line }, ...k.clicks].slice(0, CLICKS) }));
    },
    /** Nothing of it is left to undo. */
    unclick: (id: string) => put((k) => ({ clicks: k.clicks.filter((c) => c.id !== id) })),
  };
}

export const draftOf = (kept: Kept, key: KeptKey): Draft | undefined => kept.drafts.find((d) => same(d, key));

const Context = createContext<Keeper | null>(null);

/** Goes around the screens of open records, once: the app gives the text only while they are open.
    Its screens are drawn when the text is read, so that none starts empty and writes over it. */
export function KeptProvider({ children }: { children: ReactNode }) {
  const [keeper] = useState(createKeeper);
  const [ready, setReady] = useState(false);
  useEffect(() => {
    let here = true;
    keeper.load().then(() => {
      if (here) setReady(true);
    });
    // Closing may come inside the half second.
    const hidden = () => {
      if (document.visibilityState === 'hidden') keeper.flush();
    };
    const leaving = ['blur', 'pagehide', 'beforeunload'];
    leaving.forEach((event) => window.addEventListener(event, keeper.flush));
    document.addEventListener('visibilitychange', hidden);
    return () => {
      here = false;
      leaving.forEach((event) => window.removeEventListener(event, keeper.flush));
      document.removeEventListener('visibilitychange', hidden);
      keeper.flush();
    };
  }, [keeper]);
  return ready ? createElement(Context.Provider, { value: keeper }, children) : null;
}

export function useKeeper(): Keeper {
  const keeper = useContext(Context);
  if (!keeper) throw new Error('no KeptProvider around this screen');
  return keeper;
}

export function useKept<T>(select: (kept: Kept) => T): T {
  const keeper = useKeeper();
  return useSyncExternalStore(keeper.subscribe, () => select(keeper.get()));
}
