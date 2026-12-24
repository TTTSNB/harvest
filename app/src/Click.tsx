// The one way a click of his reaches the records (W3 sections 4.1, 5 and 9). One at a time. A refusal
// touches nothing he typed. A year he has begun is asked about before it moves. What was done is
// said, with Undo. Every command that changes a record is sent from here.
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode, type RefObject } from 'react';
import { useBook, useBooks } from './books';
import { money } from './format';
import * as ipc from './ipc';
import type { Change, Code, DocumentRow, PlaceRef, Said, Sorting, System, Told, TodoView } from './ipc';
import { useKept, useKeeper } from './kept';
import type { KeptKey } from './keptIpc';
import { TEXT, refusalText, type Values } from './messages';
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

export type Request = {
  /** The form that sends. Its `Outcome` shows what became of it. */
  form: string;
  /** `on` goes to the command as it is: the year at the top and, after "Go on", what he has read. */
  send: (on: Sorting) => Promise<object>;
  /** What was done, in the note and under "Your last answers". */
  line?: string | ((changed: Change[], answer: Answered) => string);
  /** The questions this settles: their drafts and "Decide later" are done with. */
  keys?: KeptKey[];
  /** A question of accounts or of payments that belong together: says when nothing is settled yet. */
  together?: boolean;
  /** `false`: the note says nothing of what is settled. */
  effect?: boolean;
  /** Every changed figure as a line of the note, instead of "This also set ...". */
  rows?: (answer: Answered) => string[] | undefined;
  /** `false`: the command has no click to take back. */
  undo?: boolean;
  /** Further buttons of the note. */
  buttons?: (answer: Answered) => NoteButton[];
  /** Once stored and read again, if he is still on the screen. */
  then?: () => void;
  /** Once stored, and again with `true` once taken back, wherever he is. */
  after?: (undone: boolean) => void;
  refused?: (answer: Answered) => void;
  values?: (answer: Answered) => Values;
  /** After a fault: does his question still stand? Or, in Settings, is his answer there? */
  stands?: (todo: TodoView) => boolean;
  holds?: (said: Said[]) => boolean;
  /** The second of two steps, sent once this one is stored. */
  next?: Request;
  /** Of a second step: what stands, said when it is stopped or refused. */
  partly?: string;
  /** He chose "Stop". */
  stopped?: () => void;
  /** The click this takes back. */
  undoes?: string;
};
export type Result = 'stored' | 'asked' | 'refused' | 'busy';

type Asking = { changes: Change[]; seen: string; again: boolean; on: Sorting; request: Request };
type Refused = { code: Code; text: string; charge?: string };
export type FormState = { asking?: Asking; refused?: Refused };
type NoteState = { key: number; text: string; click: string | null; rows?: string[]; also: Change[]; buttons: NoteButton[] };

type Value = {
  busy: boolean;
  saving: string | null;
  forms: Record<string, FormState>;
  shown: Record<string, number>;
  note: NoteState | null;
  stamp: number;
  wanted: RefObject<boolean>;
  system: System;
  files: Pick<DocumentRow, 'id' | 'name' | 'code'>[] | null;
  go: (to: ScreenId, document?: string) => void;
  send: (request: Request) => Promise<Result>;
  goOn: (form: string) => void;
  stop: (form: string) => void;
  clear: (form: string) => void;
  dismiss: () => void;
  undo: (click: string) => Promise<Result>;
  show: (form: string) => () => void;
};
const Context = createContext<Value | null>(null);
function useValue(): Value {
  const value = useContext(Context);
  if (!value) throw new Error('no ClickProvider around this screen');
  return value;
}

/** For a form: `busy` turns every button off; `send` and `undo` are the way to the records. */
export function useClick() {
  const { busy, send, undo } = useValue();
  return { busy, send, undo };
}

/** What became of the last click of one form; registers that the form is on the screen. */
export function useForm(form: string): FormState & { saving: boolean } {
  const { forms, saving, show } = useValue();
  useEffect(() => show(form), [show, form]);
  return { ...forms[form], saving: saving === form };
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
  children: ReactNode;
};

/** Money settled out of the held: what was held before, less what is held after. */
const settled = (changed: Change[], year: number) =>
  changed.filter((c) => c.year === year && c.place.kind === 'held').reduce((n, c) => n + c.before.count - c.after.count, 0);

const GONE: Code[] = ['not_there', 'wrong_state', 'suggestion_changed', 'rule_there'];

export function ClickProvider({ screen, system, recheck, onStored, go, files, children }: Props) {
  const books = useBooks();
  const keeper = useKeeper();
  const [busy, setBusy] = useState(false);
  const [saving, setSaving] = useState<string | null>(null);
  const [forms, setForms] = useState<Record<string, FormState>>({});
  const [shown, setShown] = useState<Record<string, number>>({});
  const [note, setNote] = useState<NoteState | null>(null);
  const [stamp, setStamp] = useState(0);
  const wanted = useRef(false);
  const flight = useRef(false);
  const notes = useRef(0);
  /** What a click's own form wants done when it is taken back. */
  const kept = useRef(new Map<string, Pick<Request, 'rows' | 'after'>>());
  const latest = useRef({ screen, year: books.year, books, forms, recheck, onStored });
  latest.current = { screen, year: books.year, books, forms, recheck, onStored };

  // A question about one year does not stand once he has turned to another; and focus owed to one
  // screen is not paid on the next.
  useEffect(() => setForms({}), [books.year]);
  useEffect(() => {
    wanted.current = false;
  }, [screen]);

  const set = (form: string, state: FormState | null) =>
    setForms((all) => {
      const { [form]: _, ...rest } = all;
      return state ? { ...rest, [form]: state } : rest;
    });

  /** After a fault: what the records say. `null`: that cannot be seen either. */
  async function looked(request: Request, year: number): Promise<boolean | null> {
    try {
      if (request.stands) {
        const todo = await ipc.todo(year);
        return 'code' in todo ? null : !request.stands(todo);
      }
      if (request.holds) {
        const said = await ipc.answers();
        return Array.isArray(said) ? request.holds(said) : null;
      }
    } catch {
      return null;
    }
    return null;
  }

  async function run(request: Request, on: Sorting, asked: number[] = []): Promise<Result> {
    // Also two clicks inside one frame, before any button is off.
    if (flight.current) return 'busy';
    flight.current = true;
    const at = latest.current.screen;
    setBusy(true);
    set(request.form, null);
    const slow = setTimeout(() => setSaving(request.form), 1000);
    let result: Result = 'refused';
    try {
      let answer: Answered = await request.send(on).then(
        (a) => a as Answered,
        () => ({ code: 'fault' }) as Answered,
      );
      if (answer.code === 'also_changes') {
        set(request.form, { asking: { changes: answer.changes ?? [], seen: answer.seen ?? '', again: on.seen !== undefined, on, request } });
        return (result = 'asked');
      }
      let found: string | undefined;
      // With a click, something was stored, whatever stood in the way of the rest.
      if (answer.code && !('click' in answer)) {
        const { code } = answer;
        if (request.undoes && (code === 'wrong_state' || code === 'not_there')) {
          keeper.unclick(request.undoes);
          await latest.current.books.changed();
          setNote({ key: (notes.current += 1), text: T.alreadyUndone, click: null, also: [], buttons: [] });
          return (result = 'refused');
        }
        const saved = code === 'fault' ? await looked(request, on.year) : null;
        if (saved) {
          found = T.saved;
          answer = { click: null, changed: [] };
        } else {
          const text = saved === false ? T.notSaved : refusalText(code, system, request.values?.(answer));
          if (code === 'io') latest.current.recheck();
          if (code === 'fault' || GONE.includes(code)) await latest.current.books.changed();
          set(request.form, { refused: { code, text: request.partly ? `${text} ${request.partly}` : text, charge: answer.charge } });
          request.refused?.(answer);
          return (result = 'refused');
        }
      }

      const changed = answer.changed ?? [];
      const click = answer.click ?? null;
      let text = found ?? (answer.code ? refusalText(answer.code, system) : typeof request.line === 'function' ? request.line(changed, answer) : (request.line ?? ''));
      if (!found && !request.undoes && request.effect !== false) {
        const n = settled(changed, on.year);
        if (n > 0) text = [text, T.settled(n)].filter(Boolean).join(' ');
        else if (request.together) text = T.nothingSettled;
      }
      if (request.undoes) keeper.unclick(request.undoes);
      else {
        for (const key of request.keys ?? []) keeper.answered(key);
        if (click && request.undo !== false) {
          keeper.click(click, text);
          kept.current.set(click, { rows: request.rows, after: request.after });
        }
      }
      // The year he last sorted is the one the app opens with: the one at the top now, should he
      // have turned to another meanwhile.
      keeper.go({ year: latest.current.year });
      // The button stays off until the question he answered is off the screen.
      await latest.current.books.changed();
      request.after?.(request.undoes !== undefined);
      latest.current.onStored();
      setNote({
        key: (notes.current += 1),
        text,
        click: request.undoes || request.undo === false ? null : click,
        rows: request.rows?.(answer),
        also: request.rows ? [] : changed.filter((c) => c.year !== on.year && !asked.includes(c.year)),
        buttons: request.buttons?.(answer) ?? [],
      });
      if (latest.current.screen === at && latest.current.year === on.year) {
        request.then?.();
        wanted.current = true;
        setStamp((n) => n + 1);
      }
      return (result = 'stored');
    } finally {
      clearTimeout(slow);
      setSaving(null);
      flight.current = false;
      setBusy(false);
      if (result === 'stored' && request.next) void run(request.next, { year: on.year }, asked);
    }
  }
  const sending = useRef(run);
  sending.current = run;

  const send = useCallback((request: Request) => sending.current(request, { year: latest.current.year }), []);
  const undo = useCallback(
    (click: string) => {
      const { rows, after } = kept.current.get(click) ?? {};
      return send({ form: 'note', undoes: click, line: T.undone, rows, after, send: (on) => ipc.undo(click, on) });
    },
    [send],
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
    if (!asking) return;
    const { partly, stopped } = asking.request;
    set(form, partly ? { refused: { code: 'also_changes', text: partly } } : null);
    stopped?.();
  }, []);
  const clear = useCallback((form: string) => set(form, null), []);
  const dismiss = useCallback(() => setNote(null), []);
  const show = useCallback((form: string) => {
    const count = (by: number) => setShown((all) => ({ ...all, [form]: (all[form] ?? 0) + by }));
    count(1);
    return () => count(-1);
  }, []);

  // As Undo of the note does; in a text field the keys undo his typing.
  const last = note?.click ?? null;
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

  const value = useMemo<Value>(
    () => ({ busy, saving, forms, shown, note, stamp, wanted, system, files, go, send, goOn, stop, clear, dismiss, undo, show }),
    [busy, saving, forms, shown, note, stamp, system, files, go, send, goOn, stop, clear, dismiss, undo, show],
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

/** A sum of a place as he reads it. The headline figures carry their own sign. */
function figure(place: PlaceRef, amount: string, income: Set<string>): string {
  if (['income', 'expenses', 'own_only'].includes(place.kind)) return money(amount);
  if (place.kind === 'business' && income.has(place.id ?? '')) return money(amount.startsWith('-') ? amount.slice(1) : `-${amount}`);
  return TEXT.documents.moved(money(amount));
}

function useWords() {
  const income = useIncome();
  return (change: Change, words: typeof T.will) =>
    words(change.year, placeName(change.place), figure(change.place, change.before.amount, income), figure(change.place, change.after.amount, income));
}

const yearsOf = (changes: Change[]) => [...new Set(changes.map((c) => c.year))].sort((a, b) => a - b);

/** "This also changes a year you have worked on": nothing is stored until he says so. */
function Ask({ form, asking, focus, stopped }: { form: string; asking: Asking; focus: boolean; stopped?: () => void }) {
  const { busy, goOn, stop } = useValue();
  const words = useWords();
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (focus) heading.current?.focus();
  }, [asking, focus]);
  const years = yearsOf(asking.changes);
  return (
    <div className="also">
      <h3 ref={heading} tabIndex={-1}>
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
          {T.go}
        </button>
        <button
          type="button"
          className="button"
          disabled={busy}
          onClick={() => {
            stop(form);
            stopped?.();
          }}
        >
          {T.stop}
        </button>
      </div>
    </div>
  );
}

/** Stands beside a form's buttons: "Saving", the question about another year, and why nothing was
    done. While `useForm(form).asking` is there the form leaves its own buttons out. `back` gets the
    focus after "Stop"; `refusals` is off where the form says them itself. */
export function Outcome({ form, back, refusals = true }: { form: string; back?: RefObject<HTMLElement | null>; refusals?: boolean }) {
  const { asking, refused, saving } = useForm(form);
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
      {saving && (
        <span className="note" role="status">
          {T.saving}
        </span>
      )}
      {asking && <Ask form={form} asking={asking} focus stopped={() => setLeft(true)} />}
      {refusals && refused && (
        <p className="error" role="alert">
          {refused.text}
        </p>
      )}
    </>
  );
}

/** The note at the bottom, after the pane: the next stop for Tab. It also shows what became of a click
    whose form is no longer on the screen. */
export function Note() {
  const { note, busy, forms, shown, clear, dismiss, undo } = useValue();
  const words = useWords();
  const [seen, setSeen] = useState(0);
  const away = Object.entries(forms).filter(([form]) => !shown[form]);
  const years = yearsOf(note?.also ?? []);
  return (
    <div className="click-note">
      {away.map(([form, { asking, refused }]) => (
        <div key={form} className="click-away">
          {asking && <Ask form={form} asking={asking} focus={false} />}
          {refused && (
            <>
              <p className="error" role="alert">
                {refused.text}
              </p>
              <button type="button" className="button small" onClick={() => clear(form)}>
                {T.dismiss}
              </button>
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
        <MovedLine key={[line.document, line.because?.account, line.because?.other].join()} line={line} />
      ))}
    </ul>
  );
}

function MovedLine({ line }: { line: Told }) {
  const { busy, send, go, files } = useValue();
  const keeper = useKeeper();
  const words = useWords();
  const { data } = useBook('year');
  const [sure, setSure] = useState(false);
  const form = `moved:${line.document ?? line.because?.account}`;
  const name = files?.find((f) => f.id === line.document)?.name ?? T.aFile;
  const account = (id: string) => {
    const found = data?.accounts.find((a) => a.id === id);
    return found?.name ? [found.name, found.ending].filter(Boolean).join(' ') : found?.ending ? T.accountEnding(found.ending) : T.anAccount;
  };
  const seen = () => keeper.dismiss(line);
  const remove = () =>
    void send({
      form,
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
            onClick={() => void send({ form, undoes: line.click!, line: T.undone, after: seen, send: (on) => ipc.undo(line.click!, on) })}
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
