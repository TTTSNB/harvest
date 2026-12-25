// The one way a click of his reaches the records (W3 sections 4.1, 5 and 9). One at a time. A refusal
// touches nothing he typed. A year he has begun is asked about before it moves. What was done is
// said, with Undo. Every command that changes a record is sent from here.
import { createContext, useCallback, useContext, useEffect, useId, useLayoutEffect, useMemo, useRef, useState, useSyncExternalStore, type ComponentProps, type ReactNode, type RefObject } from 'react';
import { questionsOf, useBook, useBooks } from './books';
import { cents, dollars, money } from './format';
import * as ipc from './ipc';
import type { Change, Code, DocumentRow, PlaceRef, Said, Sorting, System, Told, TodoView } from './ipc';
import { useKept, useKeeper } from './kept';
import type { KeptKey } from './keptIpc';
import { TEXT, refusalText, type Values } from './messages';
import { ReportLink } from './screens/help/Report';
import type { ScreenId } from './shell/Rail';

const T = TEXT.click;
/** What a command answered, in any of its shapes. */
export type Answered = {
  click?: string | null;
  changed?: Change[];
  code?: Code;
  changes?: Change[];
  seen?: string;
  charge?: string;
  [more: string]: unknown;
};
export type NoteButton = { label: string; run: () => void };
/** A changed figure as a line of text. */
export type Line = (change: Change) => string;

type Common = {
  /** The form that sends. Its `Outcome` shows what became of it. Of a question: `formOf(key)`. */
  form: string;
  /** What the click does, as its button says it and with what: "File 3 payments as Personal". The
      question about another year starts with it, since it may stand far from the form. */
  what: string;
  /** `on` goes to the command as it is: the year at the top and, after "Yes", what he has read. */
  send: (on: Sorting) => Promise<object>;
  /** What was done, in the note and under "Your last answers". */
  line?: string | ((changed: Change[], answer: Answered) => string);
  /** A question of accounts or of payments that belong together: says when nothing is settled yet. */
  together?: boolean;
  /** `false`: the note says nothing of what is settled. */
  effect?: boolean;
  /** Lines of the note in place of "This also set ...". `line` words a changed figure. */
  rows?: (answer: Answered, line: Line) => string[] | undefined;
  /** `false`: the command has no click to take back. */
  undo?: boolean;
  /** Further buttons of the note. */
  buttons?: (answer: Answered) => NoteButton[];
  /** Once stored and read again, if he is still on the screen. Of two steps: put it on the second. */
  then?: () => void;
  /** Once stored, and again with `true` once taken back, wherever he is. */
  after?: (undone: boolean) => void;
  refused?: (answer: Answered) => void;
  values?: (answer: Answered) => Values;
  /** The second of two steps, sent once this one is stored whole. `send` answers with its result.
      What settles the question (`keys`, `then`) belongs on it, or his choice goes before it is stored. */
  next?: Request;
  /** Of a second step: what stands, said when it is stopped or refused. */
  partly?: string;
  /** He chose "No", or turned to another year. */
  stopped?: () => void;
};
/** After a fault the records are looked at, to say "It was saved" or "It was not saved": each request
    says by what. */
type Looks =
  /** The questions this settles: their drafts and "Decide later" are done with, and it was saved if
      none of them is asked any more. Where a question can stay after the click, give `stands` too. */
  | { keys: KeptKey[] }
  /** Does his question still stand? */
  | { stands: (todo: TodoView) => boolean }
  /** In Settings: is his answer there? */
  | { holds: (said: Said[]) => boolean }
  /** Where only another list can tell. */
  | { saved: () => Promise<boolean> }
  /** The click this takes back. Nothing tells whether it was, so the fault's own words stand. */
  | { undoes: string };
export type Request = Common & Looks & { keys?: KeptKey[]; stands?: (todo: TodoView) => boolean; holds?: (said: Said[]) => boolean; saved?: () => Promise<boolean>; undoes?: string };
export type Result = 'stored' | 'asked' | 'refused' | 'busy';

/** The form of a question, so that two panes never share one. */
export const formOf = (key: KeptKey) => `${key.code}:${key.first}`;

type Asking = { changes: Change[]; seen: string; again: boolean; on: Sorting; request: Request; away: boolean };
type Refused = { code: Code; text: string; charge?: string; partly?: boolean };
export type FormState = { asking?: Asking; refused?: Refused; told?: string };
type NoteState = { key: number; text: string; click: string | null; rows?: string[]; also: Change[]; buttons: NoteButton[] };

/** What must outlive the screens: whether a command is out, and what the last one did. */
type Live = { busy: boolean; saving: { form: string; long: boolean } | null; note: NoteState | null; stored: number };
export type Flight = ReturnType<typeof createFlight>;
/** Held above the screens of open records: they are taken down when something breaks, and a command
    that is still out must not get a second one beside it. */
export function createFlight() {
  let live: Live = { busy: false, saving: null, note: null, stored: 0 };
  const listeners = new Set<() => void>();
  return {
    get: () => live,
    set: (part: Partial<Live>) => {
      live = { ...live, ...part };
      listeners.forEach((listener) => listener());
    },
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
  };
}

type Value = {
  busy: boolean;
  saving: Live['saving'];
  forms: Record<string, FormState>;
  shown: Record<string, number>;
  note: NoteState | null;
  stored: number;
  stamp: number;
  wanted: RefObject<boolean>;
  focused: WeakSet<object>;
  system: System;
  files: Pick<DocumentRow, 'id' | 'name' | 'code'>[] | null;
  go: (to: ScreenId, document?: string) => void;
  send: (request: Request) => Promise<Result>;
  goOn: (form: string) => void;
  stop: (form: string) => void;
  clear: (form: string) => void;
  dismiss: () => void;
  say: (text: string) => void;
  undo: (click: string) => Promise<Result>;
  show: (form: string) => () => void;
};
const Context = createContext<Value | null>(null);
function useValue(): Value {
  const value = useContext(Context);
  if (!value) throw new Error('no ClickProvider around this screen');
  return value;
}

/** For a form: `busy` turns every button off; `send` and `undo` are the way to the records; `say`
    puts a word into the one note. After a restart `undo` knows the click only by its line. */
export function useClick() {
  const { busy, send, undo, say } = useValue();
  return { busy, send, undo, say };
}

/** Grows with each stored click: a look made outside `books.tsx` is made again when it does. */
export const useStored = () => useValue().stored;

/** What became of the last click of one form; registers that the form is on the screen. */
export function useForm(form: string): FormState & { saving: 'short' | 'long' | null } {
  const { forms, saving, show } = useValue();
  useEffect(() => show(form), [show, form]);
  return { ...forms[form], saving: saving?.form === form ? (saving.long ? 'long' : 'short') : null };
}

type Props = {
  /** The screen he is on: an answer that comes after he has left it moves nothing. */
  screen: string;
  system: System;
  /** The records can no longer be written. */
  recheck: () => void;
  /** The lists of files are read again. */
  onStored: () => void;
  go: Value['go'];
  files: Value['files'];
  /** From above the screens; without it the provider holds its own. */
  flight?: Flight;
  children: ReactNode;
};

/** Money settled out of the held: what was held before, less what is held after. */
const settled = (changed: Change[], year: number) =>
  changed.filter((c) => c.year === year && c.place.kind === 'held').reduce((n, c) => n + c.before.count - c.after.count, 0);

const GONE: Code[] = ['not_there', 'wrong_state', 'suggestion_changed', 'rule_there'];
/** After one second he is told that it works, after this long what he can do. A command is never
    given up: it may still be stored, and a second one must not be sent beside it. */
const TOO_LONG = 15_000;
const LOOK = 8000;

/** A screen's own step that fails must not take the note and its Undo with it. */
function safely<T>(step: () => T, or: T): T {
  try {
    return step();
  } catch {
    return or;
  }
}

export function ClickProvider({ screen, system, recheck, onStored, go, files, flight, children }: Props) {
  const books = useBooks();
  const keeper = useKeeper();
  const words = useWords();
  const [own] = useState(createFlight);
  const store = flight ?? own;
  const live = useSyncExternalStore(store.subscribe, store.get);
  const [forms, setForms] = useState<Record<string, FormState>>({});
  const [shown, setShown] = useState<Record<string, number>>({});
  const [stamp, setStamp] = useState(0);
  const wanted = useRef(false);
  const [focused] = useState(() => new WeakSet<object>());
  /** What a click's own form wants done when it is taken back. */
  const kept = useRef(new Map<string, Pick<Request, 'what' | 'rows' | 'after'>>());
  const here = useRef(true);
  useEffect(() => {
    here.current = true;
    return () => {
      here.current = false;
    };
  }, []);
  // A click stored for screens that are gone: what these show was read before it.
  const made = useRef(live.stored);
  useEffect(() => {
    if (made.current === live.stored) return;
    made.current = live.stored;
    void latest.current.books.changed();
  }, [live.stored]);
  const latest = useRef({ screen, year: books.year, books, forms, shown, recheck, onStored, words });
  latest.current = { screen, year: books.year, books, forms, shown, recheck, onStored, words };

  const set = (form: string, state: FormState | null) =>
    setForms((all) => {
      const { [form]: _, ...rest } = all;
      return state ? { ...rest, [form]: state } : rest;
    });

  /** A question he does not answer "Yes": what stands then, and a word that the rest does not. */
  function stopped(asking: Pick<Asking, 'request' | 'on'>, turned: boolean): FormState {
    const { partly, what, stopped } = asking.request;
    safely(() => stopped?.(), undefined);
    if (partly) return { refused: { code: 'also_changes', text: partly, partly: true } };
    return { told: turned ? T.nothingOf(what, asking.on.year) : T.nothing };
  }

  // A question about one year is not answered from another: it is stopped, and says so. Focus owed
  // to one screen is not paid on the next.
  useEffect(() => {
    const next: Record<string, FormState> = {};
    for (const [form, state] of Object.entries(latest.current.forms)) {
      if (state.asking) next[form] = stopped(state.asking, true);
      else if (state.refused?.partly) next[form] = state;
    }
    setForms(next);
  }, [books.year]);
  useEffect(() => {
    wanted.current = false;
  }, [screen]);
  // A heading that stood on the screen has taken it by now.
  useEffect(() => {
    wanted.current = false;
  }, [stamp]);

  /** After a fault: what the records say. `null`: that cannot be seen either. */
  async function looked(request: Request, year: number): Promise<boolean | null> {
    const { saved, stands, holds, keys } = request;
    const look = async () => {
      if (saved) return saved();
      if (holds) {
        const said = await ipc.answers();
        return Array.isArray(said) ? holds(said) : null;
      }
      if (!stands && !keys?.length) return null;
      const todo = await ipc.todo(year);
      if ('code' in todo) return null;
      return stands ? !stands(todo) : !questionsOf(todo).some((row) => keys!.some((k) => k.code === row.code && k.first === row.first));
    };
    return Promise.race([look().catch(() => null), new Promise<null>((done) => setTimeout(done, LOOK, null))]);
  }

  /** One command. `more`: a second step may follow. */
  async function step(request: Request, on: Sorting, asked: number[]): Promise<{ result: Result; more?: boolean }> {
    // Also two clicks inside one frame, before any button is off.
    if (store.get().busy) return { result: 'busy' };
    const at = latest.current.screen;
    store.set({ busy: true });
    set(request.form, null);
    const slow = setTimeout(() => store.set({ saving: { form: request.form, long: false } }), 1000);
    const long = setTimeout(() => store.set({ saving: { form: request.form, long: true } }), TOO_LONG);
    const done = () => {
      clearTimeout(slow);
      clearTimeout(long);
    };
    try {
      let answer: Answered = await request.send(on).then(
        (a) => (a ?? { code: 'fault' }) as Answered,
        () => ({ code: 'fault' }) as Answered,
      );
      done();
      if (answer.code === 'also_changes') {
        // He has turned the year while it was out: the question would be answered blind.
        if (latest.current.year !== on.year) {
          set(request.form, stopped({ request, on }, true));
          return { result: 'refused' };
        }
        const away = request.form === 'note' || !latest.current.shown[request.form];
        set(request.form, { asking: { changes: answer.changes ?? [], seen: answer.seen ?? '', again: on.seen !== undefined, on, request, away } });
        return { result: 'asked' };
      }
      let found: string | undefined;
      // With a click, something was stored, whatever stood in the way of the rest.
      if (answer.code && !('click' in answer)) {
        const { code } = answer;
        if (request.undoes && (code === 'wrong_state' || code === 'not_there')) {
          keeper.unclick(request.undoes);
          await latest.current.books.changed();
          store.set({ note: { key: (store.get().note?.key ?? 0) + 1, text: T.alreadyUndone, click: null, also: [], buttons: [] } });
          return { result: 'refused' };
        }
        const saved = code === 'fault' ? await looked(request, on.year) : null;
        if (saved) {
          found = T.saved;
          answer = { click: null, changed: [] };
        } else {
          const text = saved === false ? T.notSaved : refusalText(code, system, safely(() => request.values?.(answer), undefined));
          if (code === 'io') latest.current.recheck();
          if (code === 'fault' || GONE.includes(code)) await latest.current.books.changed();
          set(request.form, { refused: { code, text: request.partly ? `${request.partly} ${T.second(text)}` : text, charge: answer.charge, partly: !!request.partly } });
          safely(() => request.refused?.(answer), undefined);
          return { result: 'refused' };
        }
      }

      const changed = answer.changed ?? [];
      const click = answer.click ?? null;
      // Some of it stands and the rest was refused: it is said, and nothing of his is dropped.
      const partly = answer.code;
      const { line } = request;
      let text = found ?? (partly ? refusalText(partly, system) : typeof line === 'function' ? safely(() => line(changed, answer), '') : (line ?? ''));
      if (!found && !request.undoes && request.effect !== false) {
        const n = settled(changed, on.year);
        if (n > 0) text = [text, T.settled(n)].filter(Boolean).join(' ');
        else if (request.together) text = T.nothingSettled;
      }
      // Screens that were taken down meanwhile keep nothing: theirs is an older text than the new one.
      if (here.current) {
        if (request.undoes) keeper.unclick(request.undoes);
        else {
          if (!partly) for (const key of request.keys ?? []) keeper.answered(key);
          if (click && request.undo !== false) {
            keeper.click(click, text);
            kept.current.set(click, { what: request.what, rows: request.rows, after: request.after });
          }
        }
        // The year he last sorted is the one the app opens with: the one at the top now, should he
        // have turned to another meanwhile.
        keeper.go({ year: latest.current.year });
      }
      // The button stays off until the question he answered is off the screen, or the list is late.
      await latest.current.books.changed();
      safely(() => request.after?.(request.undoes !== undefined), undefined);
      safely(() => latest.current.onStored(), undefined);
      const lineOf: Line = (change) => latest.current.words(change, TEXT.documents.changed);
      made.current = store.get().stored + 1;
      store.set({
        stored: made.current,
        note: {
          key: (store.get().note?.key ?? 0) + 1,
          text,
          click: request.undoes || request.undo === false ? null : click,
          rows: safely(() => request.rows?.(answer, lineOf), undefined),
          also: request.rows ? [] : changed.filter((c) => c.year !== on.year && !asked.includes(c.year)),
          buttons: safely(() => request.buttons?.(answer), undefined) ?? [],
        },
      });
      if (here.current && latest.current.screen === at && latest.current.year === on.year) {
        safely(() => request.then?.(), undefined);
        wanted.current = true;
        setStamp((n) => n + 1);
      }
      return { result: 'stored', more: !partly };
    } finally {
      done();
      store.set({ busy: false, saving: null });
    }
  }

  async function run(request: Request, on: Sorting, asked: number[] = []): Promise<Result> {
    const { result, more } = await step(request, on, asked);
    // In the same turn: nothing of his can come between the steps.
    return more && request.next ? run(request.next, { year: on.year }, asked) : result;
  }
  const sending = useRef(run);
  sending.current = run;

  const send = useCallback((request: Request) => sending.current(request, { year: latest.current.year }), []);
  const undo = useCallback(
    (click: string) => {
      const info = kept.current.get(click);
      const what = info?.what ?? keeper.get().clicks.find((c) => c.id === click)?.line ?? '';
      return send({ form: 'note', what: T.undoOf(what), undoes: click, line: T.undone, rows: info?.rows, after: info?.after, send: (on) => ipc.undo(click, on) });
    },
    [send, keeper],
  );
  const goOn = useCallback((form: string) => {
    const asking = latest.current.forms[form]?.asking;
    if (!asking) return;
    void sending.current(
      asking.request,
      { year: asking.on.year, seen: asking.seen },
      asking.changes.map((c) => c.year),
    );
  }, []);
  const stop = useCallback((form: string) => {
    const asking = latest.current.forms[form]?.asking;
    if (asking) set(form, stopped(asking, false));
  }, []);
  const clear = useCallback((form: string) => set(form, null), []);
  const dismiss = useCallback(() => store.set({ note: null }), [store]);
  const say = useCallback((text: string) => store.set({ note: { key: (store.get().note?.key ?? 0) + 1, text, click: null, also: [], buttons: [] } }), [store]);
  const show = useCallback((form: string) => {
    const count = (by: number) => setShown((all) => ({ ...all, [form]: (all[form] ?? 0) + by }));
    count(1);
    return () => count(-1);
  }, []);

  // As Undo of the note does; in a text field the keys undo his typing.
  const last = live.note?.click ?? null;
  useEffect(() => {
    if (!last) return;
    const pressed = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.shiftKey || event.key.toLowerCase() !== 'z') return;
      const at = event.target as HTMLElement;
      if (at.matches?.('input:not([type=checkbox]):not([type=radio]):not([type=button]), textarea, [contenteditable]')) return;
      event.preventDefault();
      void undo(last);
    };
    document.addEventListener('keydown', pressed);
    return () => document.removeEventListener('keydown', pressed);
  }, [last, undo]);

  const { busy, saving, note, stored } = live;
  const value = useMemo<Value>(
    () => ({ busy, saving, forms, shown, note, stored, stamp, wanted, focused, system, files, go, send, goOn, stop, clear, dismiss, say, undo, show }),
    [busy, saving, forms, shown, note, stored, stamp, focused, system, files, go, send, goOn, stop, clear, dismiss, say, undo, show],
  );
  return <Context.Provider value={value}>{children}</Context.Provider>;
}

/** The income categories: the records keep what came in with a minus, he reads it without. */
function useIncome(): Set<string> {
  const { data } = useBook('year');
  return new Set(data?.categories.filter((c) => c.kind === 'income').map((c) => c.id));
}

function placeName(place: PlaceRef): string {
  const word = TEXT.documents.places[place.kind];
  return place.kind === 'business' ? (place.name ?? word) : [word, place.name].filter(Boolean).join(', ');
}

/** A changed sum as he reads it, for every screen. The records keep money received with a minus: a
    category of income is read without it, any other says "received" in its place. The headline
    figures carry their own sign. */
function figure(place: PlaceRef, amount: string, income: Set<string>): string {
  if (['income', 'expenses', 'own_only'].includes(place.kind)) return money(amount);
  if (place.kind === 'business' && income.has(place.id ?? '')) return dollars(-cents(amount));
  return TEXT.documents.moved(money(amount));
}

/** A changed figure as a line, in the words of `words`. */
export function useWords() {
  const income = useIncome();
  return (change: Change, words: (year: number, place: string, before: string, after: string) => string) =>
    words(change.year, placeName(change.place), figure(change.place, change.before.amount, income), figure(change.place, change.after.amount, income));
}

const yearsOf = (changes: Change[]) => [...new Set(changes.map((c) => c.year))].sort((a, b) => a - b);

/** "This also changes a year you have worked on": nothing is stored until he says so. */
function Ask({ form, asking, focus, onStop }: { form: string; asking: Asking; focus: boolean; onStop?: () => void }) {
  const { busy, goOn, stop, focused } = useValue();
  const words = useWords();
  const heading = useRef<HTMLHeadingElement>(null);
  const what = useId();
  // Once for each question: coming back to it does not pull him there again.
  useEffect(() => {
    if (!focus || focused.has(asking)) return;
    focused.add(asking);
    heading.current?.focus();
  }, [asking, focus, focused]);
  const years = yearsOf(asking.changes);
  return (
    <div className="also">
      <p id={what} className="also-what">
        {T.what(asking.request.what, asking.on.year)}
      </p>
      <h3 ref={heading} tabIndex={-1} aria-describedby={what}>
        {T.alsoChanges(years)}
      </h3>
      {asking.again && <p role="status">{T.moved}</p>}
      {years.map((year) => {
        const lines = asking.changes.filter((c) => c.year === year).map((c, i) => <p key={i}>{words(c, T.will)}</p>);
        return lines.length > 2 ? (
          <details key={year}>
            <summary>{T.figures(year, lines.length)}</summary>
            {lines}
          </details>
        ) : (
          <div key={year}>{lines}</div>
        );
      })}
      <div className="buttons">
        <button type="button" className="button primary" disabled={busy} onClick={() => goOn(form)}>
          {years.length === 1 ? T.yes(years) : TEXT.filing.answers.also_changes.go}
        </button>
        <button
          type="button"
          className="button"
          disabled={busy}
          onClick={() => {
            stop(form);
            onStop?.();
          }}
        >
          {TEXT.filing.answers.also_changes.stop}
        </button>
      </div>
    </div>
  );
}

/** How long a storing button of a pane that has just opened does nothing. */
export const StoreWait = createContext(600);

/** Every button of a pane that stores. After an answer the next question opens with its button where
    the last one was, so a second click must not reach it: for a moment after the button appears, or
    after `of` (what it would do) changes, it does nothing, and it never does on the second click of
    a double click or a held key. It looks and reads as always: a grey flash would look broken.
    `held`: what it would do is not yet known. */
export function StoreButton({ of, held, type = 'button', onClick, onKeyDown, ...rest }: ComponentProps<'button'> & { of: string; held?: boolean }) {
  const wait = useContext(StoreWait);
  const open = useRef(false);
  useLayoutEffect(() => {
    open.current = wait === 0;
    if (!wait) return;
    const timer = setTimeout(() => (open.current = true), wait);
    return () => clearTimeout(timer);
  }, [of, wait]);
  return (
    <button
      {...rest}
      type={type}
      onKeyDown={(event) => {
        if (event.repeat && (event.key === 'Enter' || event.key === ' ')) event.preventDefault();
        onKeyDown?.(event);
      }}
      onClick={(event) => {
        // Prevented too, so that a submit button does not send its form.
        if (!open.current || held || event.detail > 1) event.preventDefault();
        else onClick?.(event);
      }}
    />
  );
}

/** "Saving", and after long enough what he can do. */
const Saving = ({ how }: { how: 'short' | 'long' }) => <span className={how === 'long' ? 'error' : 'note'}>{how === 'long' ? T.tooLong : T.saving}</span>;

/** Stands beside a form's buttons: "Saving", the question about another year, and why nothing was
    done. While `useForm(form).asking` is there the form leaves its own buttons out. `back` gets the
    focus after "No"; `refusals` is off where the form says them itself. */
export function Outcome({ form, back, refusals = true }: { form: string; back?: RefObject<HTMLElement | null>; refusals?: boolean }) {
  const { asking, refused, told, saving } = useForm(form);
  const { clear } = useValue();
  const [left, setLeft] = useState(false);
  useEffect(() => {
    if (!left || asking) return;
    setLeft(false);
    back?.current?.focus();
  }, [left, asking, back]);
  // What the form says itself does not follow him to another screen.
  useEffect(() => (refusals ? undefined : () => clear(form)), [refusals, clear, form]);
  return (
    <>
      {/* There before its words are, so that they are read out. */}
      <span role="status">
        {saving && <Saving how={saving} />}
        {told && <span className="note">{told}</span>}
      </span>
      {asking && <Ask form={form} asking={asking} focus onStop={() => setLeft(true)} />}
      {refusals && refused && (
        <>
          <p className="error" role="alert">
            {refused.text}
          </p>
          <ReportLink code={refused.code} />
        </>
      )}
    </>
  );
}

/** The note at the bottom, after the pane: the next stop for Tab. It also shows what became of a click
    whose form is no longer on the screen. */
export function Note() {
  const { note, busy, saving, forms, shown, clear, dismiss, undo } = useValue();
  const words = useWords();
  const [seen, setSeen] = useState(0);
  const away = Object.entries(forms).filter(([form]) => !shown[form]);
  const years = yearsOf(note?.also ?? []);
  return (
    <div className="click-note">
      {saving && !shown[saving.form] && (
        <div className="click-away" role="status">
          <Saving how={saving.long ? 'long' : 'short'} />
        </div>
      )}
      {away.map(([form, { asking, refused, told }]) => (
        <div key={form} className="click-away">
          {asking && <Ask form={form} asking={asking} focus={asking.away} />}
          {(refused || told) && (
            <>
              <p className={refused ? 'error' : 'note'} role={refused ? 'alert' : 'status'}>
                {refused?.text ?? told}
              </p>
              <button type="button" className="button small" onClick={() => clear(form)}>
                {T.dismiss}
              </button>
              {refused && <ReportLink code={refused.code} />}
            </>
          )}
        </div>
      ))}
      {/* There before the note is, so that the note is read out. */}
      <div role="status">
        {note && (
          <div className="toast" key={note.key}>
            <span>{years.length ? `${note.text} ${TEXT.alsoSet(years)}`.trim() : note.text}</span>
            {note.rows && (
              <ul>
                {note.rows.map((row, i) => (
                  <li key={i}>{row}</li>
                ))}
              </ul>
            )}
            {years.length > 0 && (
              <button type="button" className="button small" aria-expanded={seen === note.key} onClick={() => setSeen(seen === note.key ? 0 : note.key)}>
                {TEXT.seeChanged}
              </button>
            )}
            {seen === note.key && (
              <ul>
                {[...note.also].sort((a, b) => a.year - b.year).map((change, i) => (
                  <li key={i}>{words(change, T.became)}</li>
                ))}
              </ul>
            )}
            {note.buttons.map((button) => (
              <button key={button.label} type="button" className="button small" disabled={busy} onClick={button.run}>
                {button.label}
              </button>
            ))}
            {note.click && (
              <button type="button" className="button small" disabled={busy} onClick={() => void undo(note.click!)}>
                {T.undo}
              </button>
            )}
            <button type="button" className="button small" onClick={dismiss}>
              {T.dismiss}
            </button>
          </div>
        )}
      </div>
    </div>
  );
}

/** The heading of a question: after an answer the next one takes the focus, so that its name is
    read. `id` changes with the question. */
export function PaneHeading({ id, children }: { id: string; children: ReactNode }) {
  const { stamp, wanted } = useValue();
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (!wanted.current) return;
    wanted.current = false;
    heading.current?.focus();
  }, [id, stamp, wanted]);
  return (
    <h2 ref={heading} tabIndex={-1}>
      {children}
    </h2>
  );
}

/** Figures that moved without a click of his (W3 section 5.3), above the queue and on Overview. */
export function AlsoChanged() {
  const lines = useKept((k) => k.lines);
  const keeper = useKeeper();
  const { files } = useValue();
  // A file he has since taken out has nothing left to say.
  useEffect(() => {
    if (files) keeper.dropLines((line) => files.some((f) => f.id === line.document && f.code === 'out'));
  }, [files, lines, keeper]);
  if (!lines.length) return null;
  return (
    <ul className="moved panel" aria-label={T.lines}>
      {lines.map((line) => (
        <MovedLine key={movedForm(line)} line={line} />
      ))}
    </ul>
  );
}

const movedForm = (line: Told) => `moved:${[line.document, line.because?.account, line.because?.other, line.moved?.year].join(' ')}`;

function MovedLine({ line }: { line: Told }) {
  const { busy, send, go, files } = useValue();
  const keeper = useKeeper();
  const words = useWords();
  const { data } = useBook('year');
  const [sure, setSure] = useState(false);
  const form = movedForm(line);
  const name = files?.find((f) => f.id === line.document)?.name ?? T.aFile;
  const account = (id: string) => {
    const found = data?.accounts.find((a) => a.id === id);
    return found?.name ? [found.name, found.ending].filter(Boolean).join(' ') : found?.ending ? T.accountEnding(found.ending) : T.anAccount;
  };
  const seen = () => keeper.dismiss(line);
  const remove = () =>
    void send({
      form,
      what: T.stopCounting(name),
      saved: async () => (await ipc.documents()).some((row) => row.id === line.document && row.code === 'out'),
      line: T.removed(name),
      after: seen,
      send: (on) => ipc.removeDocument(line.document!, on),
      values: () => ({ file: name }),
    });
  return (
    <li className="need">
      {line.why === 'account' && line.because ? (
        <>
          <p className="need-what">{T.sameAccount(account(line.because.account), account(line.because.other), line.because.count)}</p>
          {line.changes.map((change, i) => (
            <p key={i}>{words(change, T.became)}</p>
          ))}
        </>
      ) : line.why === 'workbook' && line.moved ? (
        <>
          <p className="need-what">{TEXT.workbooks.moved(line.moved.count, line.moved.year)}</p>
          {line.changes.map((change, i) => (
            <p key={i}>{words(change, T.became)}</p>
          ))}
        </>
      ) : (
        line.changes.map((change, i) => (
          <p key={i} className="need-what">
            {words(change, (year, place, before, after) => T.fileChanged(name, year, place, before, after))}
          </p>
        ))
      )}
      <div className="buttons">
        {line.click && (
          <button
            type="button"
            className="button small"
            disabled={busy}
            onClick={() =>
              void send({
                form,
                what: line.why === 'workbook' && line.moved ? TEXT.workbooks.undoWhat(line.moved.count, line.moved.year) : T.undoFile(name),
                undoes: line.click!,
                line: line.why === 'workbook' && line.moved ? TEXT.workbooks.stays(line.moved.count) : T.undone,
                after: seen,
                send: (on) => ipc.undo(line.click!, on),
              })
            }
          >
            {T.undo}
          </button>
        )}
        {line.why === 'account' && (
          <button type="button" className="button small" onClick={() => go('documents')}>
            {T.openDocuments}
          </button>
        )}
        {!sure && (
          <button type="button" className="button small" onClick={seen}>
            {T.dismiss}
          </button>
        )}
        {/* Never beside an Undo: it takes out far more than this change. */}
        {line.why === 'file' && !line.click && !sure && (
          <button type="button" className="button small" disabled={busy} onClick={() => setSure(true)}>
            {T.remove}
          </button>
        )}
        {sure && (
          <>
            <span>{T.removeSure}</span>
            <button type="button" className="button small" disabled={busy} onClick={remove}>
              {T.remove}
            </button>
            <button type="button" className="button small" onClick={() => setSure(false)}>
              {T.cancel}
            </button>
          </>
        )}
      </div>
      <Outcome form={form} />
    </li>
  );
}
