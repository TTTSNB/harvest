// What the page keeps over a restart or an update (W3 section 9): where he was, what he has half
// typed, what he put off or dismissed. The screens never see how it is stored.
//
// A screen uses it so: `const later = useKept((k) => k.later)` to read (select a part as it is, never
// build a new list in the selector, or React draws without end), `const keeper = useKeeper()` to tell
// it what he did, `useKept((k) => draftOf(k, question))` to fill a form again, `keeper.setDraft` on each
// change of it, and `keeper.answered(question)` only once the answer is stored.
import { createContext, createElement, useContext, useEffect, useState, useSyncExternalStore, type ReactNode } from 'react';
import type { Told } from './ipc';
import { remember, remembered, type Draft, type Kept, type KeptKey } from './keptIpc';

/** What the app takes, in bytes of UTF-8. */
export const LIMIT = 256 * 1024;
const WAIT = 500;
const CLICKS = 100;
const GONE_FOR = 30 * 86_400;
/** In a draft's `chose`: the year at the top when he typed. A queue is read one year at a time, and
    a question of another year is not gone. The shape of the text has no other place for it. */
const YEAR = '_year';

const EMPTY: Kept = { version: 1, year: 0, screen: '', row: null, filter: {}, drafts: [], later: [], shares: {}, lines: [], dismissed: [], clicks: [] };

// Seconds, to count from; the day he reads still comes from `clock.ts` alone.
const now = () => Math.floor(Date.now() / 1000);

const same = (a: KeptKey, b: KeptKey) => a.code === b.code && a.first === b.first;
/** Equal whatever the order of the keys. */
const equal = (a: unknown, b: unknown) => stable(a) === stable(b);
const stable = (value: unknown) =>
  JSON.stringify(value, (_, v: unknown) => (isObject(v) ? Object.fromEntries(Object.entries(v).sort(([a], [b]) => (a < b ? -1 : 1))) : v));

/** One line for each paper, and one for each two accounts, as the app holds them. */
const lineOf = (t: Told) => JSON.stringify([t.document, t.because?.account, t.because?.other]);
/** What must change for a dismissed line to return. A category's new name is not a new figure. */
const figures = (t: Told) =>
  JSON.stringify([
    t.because?.count,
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
  (v.why === 'file' || v.why === 'account') &&
  (v.click === null || isText(v.click)) &&
  (v.document === undefined || isText(v.document)) &&
  (v.because === undefined || (isObject(v.because) && isText(v.because.account) && isText(v.because.other) && isNumber(v.because.count))) &&
  Array.isArray(v.changes) &&
  v.changes.every(isChange);
const isClick = (v: unknown): v is Kept['clicks'][number] => isObject(v) && isText(v.id) && isNumber(v.at) && isText(v.line);

const expired = (d: Draft) => d.gone !== undefined && now() - d.gone > GONE_FOR;
const draft = (key: KeptKey, parts: Pick<Draft, 'typed' | 'chose' | 'unticked'>, gone?: number): Draft => ({
  code: key.code,
  first: key.first,
  typed: parts.typed,
  chose: parts.chose,
  unticked: parts.unticked,
  ...(gone === undefined ? {} : { gone }),
});

function read(text: string | null): Kept {
  let v: unknown;
  try {
    v = JSON.parse(text ?? '');
  } catch {
    return EMPTY;
  }
  // A newer shape may mean something else by the same words.
  if (!isObject(v) || v.version !== 1) return EMPTY;
  return {
    version: 1,
    year: isNumber(v.year) ? v.year : 0,
    screen: isText(v.screen) ? v.screen : '',
    row: isKey(v.row) ? { code: v.row.code, first: v.row.first } : null,
    filter: record(v.filter, isText),
    drafts: list(v.drafts, isKey)
      .map((d) => {
        const { typed, chose, unticked, gone } = d as unknown as Record<string, unknown>;
        return draft(d, { typed: record(typed, isText), chose: record(chose, isText), unticked: list(unticked, isText) }, isNumber(gone) ? gone : undefined);
      })
      .filter((d) => !expired(d)),
    later: list(v.later, isKey),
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

export function createKeeper() {
  let kept = EMPTY;
  let first = EMPTY;
  let dirty = false;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let loading: Promise<void> | undefined;
  const listeners = new Set<() => void>();

  /** Sends what has changed, without waiting out the half second. */
  function flush() {
    clearTimeout(timer);
    timer = undefined;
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

  function put(part: Partial<Kept>) {
    const changed = (Object.keys(part) as (keyof Kept)[]).filter((name) => !equal(kept[name], part[name]));
    if (changed.length === 0) return;
    // A part that is equal keeps its old object, so that no screen is drawn for it.
    kept = { ...kept, ...Object.fromEntries(changed.map((name) => [name, part[name]])) };
    dirty = true;
    // From the first change, not the last: someone who types without a pause is saved too.
    timer ??= setTimeout(flush, WAIT);
    listeners.forEach((listener) => listener());
  }

  return {
    get: () => kept,
    /** As it was read at the start: the share shown then, for one. */
    atStart: () => first,
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    /** Once. A text that cannot be had is as none. */
    load: () =>
      (loading ??= remembered().then(
        (text) => {
          if (text === null || typeof text === 'string') kept = first = read(text);
        },
        () => {},
      )),
    flush,
    /** Where he is. */
    go: (to: Partial<Pick<Kept, 'year' | 'screen' | 'row' | 'filter'>>) => put(to),
    /** What he typed, chose or unticked for a question; a part not given stays. All empty: no draft. */
    setDraft(key: KeptKey, parts: Partial<Pick<Draft, 'typed' | 'chose' | 'unticked'>>) {
      const old = kept.drafts.find((d) => same(d, key));
      const typed = parts.typed ?? old?.typed ?? {};
      const chose = { ...(parts.chose ?? old?.chose ?? {}) };
      const unticked = parts.unticked ?? old?.unticked ?? [];
      delete chose[YEAR];
      const others = kept.drafts.filter((d) => d !== old);
      if (!Object.values(typed).some(Boolean) && Object.keys(chose).length === 0 && unticked.length === 0) return put({ drafts: others });
      const year = old?.chose[YEAR] ?? (kept.year ? String(kept.year) : undefined);
      if (year) chose[YEAR] = year;
      const next = draft(key, { typed, chose, unticked });
      // The one typed in last stands last: the size limit takes from the front.
      if (!old || !equal(old, next)) put({ drafts: [...others, next] });
    },
    /** A stored answer: the draft and "Decide later" are done with. */
    answered: (key: KeptKey) => put({ drafts: kept.drafts.filter((d) => !same(d, key)), later: kept.later.filter((k) => !same(k, key)) }),
    /** The questions of `year` as just read: a draft of one that is not among them starts its 30 days. */
    queue(year: number, keys: KeptKey[]) {
      const drafts = kept.drafts
        .map((d) => {
          if (keys.some((k) => same(k, d))) return d.gone === undefined ? d : draft(d, d);
          const here = (d.chose[YEAR] ?? String(year)) === String(year);
          return here && d.gone === undefined ? draft(d, d, now()) : d;
        })
        .filter((d) => !expired(d));
      put({ drafts });
    },
    /** "Decide later", or taken back. */
    later(key: KeptKey, on: boolean) {
      if (kept.later.some((k) => same(k, key)) === on) return;
      put({ later: on ? [...kept.later, { code: key.code, first: key.first }] : kept.later.filter((k) => !same(k, key)) });
    },
    /** The share just shown for a year. */
    share: (year: number, share: number) => put({ shares: { ...kept.shares, [year]: share } }),
    /** The lines the app tells (`todo.also_changed`). What to show is `lines`. */
    heard(told: Told[]) {
      let { lines, dismissed } = kept;
      for (const line of told) {
        const at = lineOf(line);
        const gone = dismissed.find((d) => lineOf(d) === at);
        if (gone && figures(gone) === figures(line)) continue;
        if (gone) dismissed = dismissed.filter((d) => d !== gone);
        const old = lines.find((l) => lineOf(l) === at);
        if (old && equal(old, line)) continue;
        lines = [...lines.filter((l) => l !== old), line];
      }
      put({ lines, dismissed });
    },
    /** "I have seen it". */
    dismiss(line: Told) {
      const other = (t: Told) => lineOf(t) !== lineOf(line);
      put({ lines: kept.lines.filter(other), dismissed: [...kept.dismissed.filter(other), line] });
    },
    /** Lines that have nothing left to say: the file no longer counts, or it was undone. */
    dropLines: (gone: (line: Told) => boolean) => put({ lines: kept.lines.filter((line) => !gone(line)) }),
    /** A stored click, for "Your last answers". */
    click: (id: string, line: string) => put({ clicks: [{ id, at: now(), line }, ...kept.clicks].slice(0, CLICKS) }),
    /** Nothing of it is left to undo. */
    unclick: (id: string) => put({ clicks: kept.clicks.filter((c) => c.id !== id) }),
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
