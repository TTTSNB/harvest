// Needs review (W3 sections 3 to 5): the questions in the app's order, and the one that is open.
// The list never moves under his hand: the open row is kept, and only his own answer opens another.
import { useCallback, useEffect, useLayoutEffect, useRef, useState, type KeyboardEvent } from 'react';
import { flushSync } from 'react-dom';
import { leftOf, questionsOf, useBook, useBooks, useHold, type Row } from '../../books';
import { AlsoChanged, Outcome, PaneHeading, useClick } from '../../Click';
import { useToday } from '../../clock';
import { moment, money } from '../../format';
import type { Status, TodoView, YearView } from '../../ipc';
import { draftOf, useKeeper, useKept } from '../../kept';
import { TEXT } from '../../messages';
import { Heading } from '../../shell/Frame';
import type { ScreenProps } from '../props';
import { useTicks } from './draft';
import { chargesOf, findRow, idOf, nameOf, putOff } from './order';
import { Unbuilt, type Tools } from './Pane';
import { Queue } from './Queue';
import { Shop } from './Shop';
import { Together } from './Together';
import { SHOP, WORDS } from './words';
import './review.css';

const T = TEXT.review;
type Show = keyof typeof T.filters;
const FILTERS: Record<Show, (row: Row, off: boolean) => boolean> = {
  all: (_, off) => !off,
  suggested: (row, off) => !off && row.section === 3,
  answer: (row, off) => !off && row.section !== 3,
  later: (_, off) => off,
};
/** From here on he may stop. */
const ENOUGH = 90;

export function Review({ status, go, open, add }: ScreenProps) {
  const todo = useBook('todo');
  const year = useBook('year').data;
  const books = useBooks();
  const later = useKept((k) => k.later);
  const show = useKept((k) => k.filter.show ?? 'all') as Show;
  const find = useKept((k) => k.filter.find ?? '');

  const rows = todo.data ? questionsOf(todo.data) : [];
  const offs = new Map(rows.map((row) => [idOf(row), putOff(row, later).off]));
  const wanted = find.trim().toLowerCase();
  const found = (row: Row) =>
    !wanted || [nameOf(row), ...chargesOf(row).map((c) => c.text ?? '')].some((text) => text.toLowerCase().includes(wanted));
  const shown = rows.filter((row) => FILTERS[show]?.(row, offs.get(idOf(row))!) && found(row));

  return (
    <div className="screen review-screen">
      <header className="screen-head">
        <div>
          <Heading>{TEXT.screens.review}</Heading>
          <p className="muted">{WORDS.lead}</p>
        </div>
        {todo.data && <Far todo={todo.data} year={year} />}
      </header>
      <AlsoChanged />
      <Lines todo={todo.data} year={year} status={status} rows={rows.length} />
      {todo.data ? (
        rows.length ? (
          <>
            <Nothing rows={rows} off={rows.every((r) => offs.get(idOf(r)))} year={year} go={go} />
            <Desk rows={rows} shown={shown} offs={offs} show={show} find={find} year={year} open={open} go={go} />
          </>
        ) : (
          <Nothing rows={rows} off={false} year={year} go={go} />
        )
      ) : (
        todo.code && <NoList code={todo.code} again={todo.again} years={books.years} year={books.year} choose={books.choose} add={add} />
      )}
      <LastAnswers />
    </div>
  );
}

/** How far he is: the app's share, never worked out here. */
function Far({ todo, year }: { todo: TodoView; year: YearView | null }) {
  const later = useKept((k) => k.later);
  const rows = questionsOf(todo);
  // A row that has come back with a new payment is not put off.
  const back = new Set(rows.filter((r) => putOff(r, later).since > 0).map(idOf));
  const { left, off } = leftOf(todo, later.filter((l) => !back.has(idOf(l))));
  const share = year?.share ?? null;
  return (
    <div className="far">
      {share !== null && (
        <>
          <p className="far-share">{T.sorted(share)}</p>
          <div className="far-bar">
            <progress max={100} value={share} aria-label={T.bar(share)} />
            <span className="far-mark" style={{ left: `${ENOUGH}%` }}>
              {T.enough}
            </span>
          </div>
        </>
      )}
      {left > 0 && <p className="note">{T.left(left, off)}</p>}
    </div>
  );
}

function Lines({ todo, year, status, rows }: { todo: TodoView | null; year: YearView | null; status: Status | null; rows: number }) {
  const keeper = useKeeper();
  const books = useBooks();
  const answered = useKept((k) => k.clicks.length > 0);
  const share = year?.share ?? null;
  useEffect(() => {
    if (share !== null && share < ENOUGH && keeper.get().filter.stop === String(books.year)) keeper.go({ filter: { stop: '' } });
  }, [share, books.year, keeper]);
  const reading = status && (status.adding || status.to_read > 0);
  return (
    <>
      {reading && (
        <p className="notice flush" role="status">
          {status.to_read > 0 ? T.reading(status.to_read) : WORDS.reading}
        </p>
      )}
      {books.waiting && (
        <p className="notice flush" role="status">
          {T.newQuestions}{' '}
          <button type="button" className="link" onClick={books.show}>
            {T.showThem}
          </button>
        </p>
      )}
      {todo && rows > 0 && !answered && <p className="notice flush calm">{T.first}</p>}
      {year && share !== null && share >= ENOUGH && <Stop key={books.year} year={year} at={books.year} />}
    </>
  );
}

/** Said aloud once for each time the share reaches it. */
function Stop({ year, at }: { year: YearView; at: number }) {
  const keeper = useKeeper();
  const [aloud] = useState(() => keeper.get().filter.stop !== String(at));
  useEffect(() => keeper.go({ filter: { stop: String(at) } }), [at, keeper]);
  const { count, out, into } = year.open_sum;
  return (
    <p className="notice flush good" role={aloud ? 'status' : undefined}>
      {T.stopHere(count, money(out), money(into))}
      {!year.papers && ` ${T.missing}`}
    </p>
  );
}

/** What stands where there is nothing to answer. */
function Nothing({ rows, off, year, go }: { rows: Row[]; off: boolean; year: YearView | null; go: ScreenProps['go'] }) {
  const keeper = useKeeper();
  const books = useBooks();
  const show = useKept((k) => k.filter.show ?? 'all');
  if (rows.length) {
    if (!off || show === 'later') return null;
    return (
      <p className="panel panel-body">
        {T.onlyLater(rows.length)}
        <button type="button" className="link" onClick={() => keeper.go({ filter: { show: 'later' } })}>
          {T.showThem}
        </button>
      </p>
    );
  }
  if (!year) return null;
  if (year.share === null && year.places.length === 0) return <p className="panel panel-body">{T.noPayments(books.year)}</p>;
  if (year.sorted) return <p className="panel panel-body">{T.allSorted(books.year)}</p>;
  return (
    <div className="panel panel-body">
      <p>{T.noQuestion(books.year)}</p>
      <div className="buttons">
        <button type="button" className="button" onClick={() => go('overview')}>
          {T.openOverview}
        </button>
      </div>
    </div>
  );
}

type NoListProps = { code: string; again: () => void; years: number[]; year: number; choose: (year: number) => void; add: () => void };

function NoList({ code, again, years, year, choose, add }: NoListProps) {
  const today = useToday().year;
  if (code !== 'empty_year')
    return (
      <div className="panel panel-body">
        <p>{TEXT.click.lookFailed}</p>
        <div className="buttons">
          <button type="button" className="button" onClick={again}>
            {TEXT.tryAgain}
          </button>
        </div>
      </div>
    );
  // This year is in the list also when nothing is in it.
  const others = years.filter((y) => y !== year);
  const other = others.find((y) => y !== today) ?? others[0];
  return (
    <div className="panel panel-body">
      <p>{other === undefined ? T.nothingYet : T.empty(year)}</p>
      <div className="buttons">
        <button type="button" className="button primary" onClick={add}>
          {T.addDocuments}
        </button>
        {other !== undefined && (
          <button type="button" className="button" onClick={() => choose(other)}>
            {T.openYear(other)}
          </button>
        )}
      </div>
    </div>
  );
}

type DeskProps = {
  rows: Row[];
  shown: Row[];
  offs: Map<string, boolean>;
  show: Show;
  find: string;
  year: YearView | null;
  open: (charge: string) => void;
  go: ScreenProps['go'];
};

/** The table and beside it the pane; where both do not fit, one in place of the other. */
function Desk({ rows, shown, offs, show, find, year, open, go }: DeskProps) {
  const ticks = useTicks(rows);
  const [touched, setTouched] = useState(false);
  /** The form of a question that a refusal found gone. */
  const [gone, setGone] = useState<{ id: string; form: string } | null>(null);
  const keeper = useKeeper();
  const later = useKept((k) => k.later);
  const kept = useKept((k) => k.row);
  const at = useKept((k) => Number(k.filter.at ?? 0));
  const picked = useKept((k) => k.filter.picked === '1');
  // Gone: the one that took its place in the order.
  const current = (kept && findRow(shown, kept)) ?? shown[Math.min(at, shown.length - 1)];
  const place = current ? shown.indexOf(current) : -1;
  const id = current ? idOf(current) : '';

  // Once it is open it stays: a list read again does not choose another.
  useEffect(() => {
    if (!current) return;
    if (kept?.code !== current.code || kept.first !== current.first) {
      keeper.go({ row: { code: current.code, first: current.first }, filter: { at: String(place) } });
    } else if (at !== place) keeper.go({ filter: { at: String(place) } });
  }, [current, place, kept, at, keeper]);

  const draft = useKept((k) => (current ? draftOf(k, current) : undefined));
  // Something of his is on the open question, or ticked: new files wait.
  useHold(!!draft || touched);

  const pane = useRef<HTMLElement>(null);
  const focus = useRef(false);
  const [asked, setAsked] = useState(0);
  useLayoutEffect(() => {
    if (!focus.current) return;
    focus.current = false;
    pane.current?.querySelector('h2')?.focus();
  }, [id, asked]);

  const settled = gone && !rows.some((row) => idOf(row) === gone.id) ? gone : null;
  useLayoutEffect(() => {
    if (settled) pane.current?.querySelector('h2')?.focus();
  }, [settled]);

  const select = useCallback(
    (row: Row, take: boolean, to = true) => {
      focus.current = take;
      keeper.go({ row: { code: row.code, first: row.first }, filter: { picked: to ? '1' : '' } });
      setAsked((n) => n + 1);
    },
    [keeper],
  );

  const latest = useRef(shown);
  latest.current = shown;
  /** The questions after this one, then those before it, by what they are now. */
  function advance() {
    const order = [...shown.slice(place + 1), ...shown.slice(0, Math.max(place, 0))];
    return () => {
      for (const old of order) {
        const now =
          latest.current.find((r) => idOf(r) === idOf(old)) ??
          latest.current.find((r) => r.code === old.code && r.charges.some((c) => old.charges.includes(c)));
        if (now) return void keeper.go({ row: { code: now.code, first: now.first } });
      }
    };
  }

  const tools: Tools = {
    year,
    off: !!current && offs.get(id)!,
    advance,
    open,
    settings: () => go('settings'),
    touched: () => setTouched(true),
    show(charge) {
      const row = latest.current.find((r) => r.charges.includes(charge));
      if (row) select(row, false);
    },
    showAnswers() {
      keeper.go({ filter: { picked: '' } });
      const list = document.querySelector<HTMLDetailsElement>('details.last');
      if (!list) return;
      list.open = true;
      list.querySelector('summary')!.focus();
    },
    later(on) {
      const move = advance();
      const key = { code: current!.code, first: current!.first };
      // Also one that came back: the payments it has now are what he puts off.
      keeper.later(key, false);
      if (on) keeper.later(key, true);
      focus.current = true;
      move();
      setAsked((n) => n + 1);
    },
  };

  function escape(event: KeyboardEvent) {
    if (event.key !== 'Escape' || event.defaultPrevented) return;
    flushSync(() => keeper.go({ filter: { picked: '' } }));
    document.querySelector<HTMLElement>(`tr[data-row="${CSS_ESCAPE(id)}"]`)?.focus();
  }

  const count = (f: Show) => rows.filter((row) => FILTERS[f](row, offs.get(idOf(row))!)).length;

  return (
    <div className={picked ? 'desk picked' : 'desk'} data-testid="review">
      <section className="panel queue">
        <div className="queue-head">
          <div role="group" aria-label={WORDS.show} className="segments">
            {(Object.keys(FILTERS) as Show[]).map((f) => (
              <button key={f} type="button" aria-pressed={show === f} onClick={() => keeper.go({ filter: { show: f === 'all' ? '' : f } })}>
                {T.filters[f]} <b>{count(f)}</b>
              </button>
            ))}
          </div>
          <input
            type="search"
            aria-label={WORDS.find}
            placeholder={WORDS.find}
            value={find}
            onChange={(e) => keeper.go({ filter: { find: e.target.value } })}
          />
        </div>
        <Together
          rows={shown.filter((r) => r.section === 3 && !offs.get(idOf(r)))}
          ticks={ticks}
          tools={tools}
          done={() => setTouched(false)}
        />
        {shown.length ? (
          <Queue
            rows={shown}
            current={current}
            later={later}
            year={year}
            open={(row, take) => select(row, take)}
            off={ticks.off}
            tick={(row, on) => {
              setTouched(true);
              ticks.tick(row, row.charges, on);
            }}
          />
        ) : (
          <p className="empty">{WORDS.noMatch}</p>
        )}
      </section>
      {current && (
        <aside ref={pane} className="panel pane" aria-label={WORDS.pane} onKeyDown={escape}>
          <div className="pane-moves">
            <button type="button" className="link" onClick={() => keeper.go({ filter: { picked: '' } })}>
              {T.backToList}
            </button>
            {!settled && (
              <button type="button" className="link" onClick={() => select(shown[(place + 1) % shown.length], true)}>
                {T.nextQuestion}
              </button>
            )}
          </div>
          {settled ? (
            <Settled
              form={settled.form}
              next={() => {
                focus.current = true;
                setGone(null);
                setAsked((n) => n + 1);
              }}
            />
          ) : current.group ? (
            <Shop key={id} row={current} tools={tools} ticks={ticks} gone={(form) => setGone(form ? { id, form } : null)} />
          ) : (
            <Unbuilt key={id} row={current} tools={tools} />
          )}
        </aside>
      )}
    </div>
  );
}

/** The pane of a question that was settled before his click reached it. */
function Settled({ form, next }: { form: string; next: () => void }) {
  return (
    <>
      <div className="pane-head">
        <PaneHeading id="settled">{SHOP.settledHead}</PaneHeading>
      </div>
      <div className="pane-body">
        <Outcome form={form} />
        <div className="buttons">
          <button type="button" className="button primary" onClick={next}>
            {T.nextQuestion}
          </button>
        </div>
      </div>
    </>
  );
}

/** A row's id in a selector: payments are named by addresses. */
const CSS_ESCAPE = (text: string) => text.replace(/["\\]/g, '\\$&');

/** The last clicks, each with its Undo, also after a restart (W3 section 9). */
function LastAnswers() {
  const clicks = useKept((k) => k.clicks);
  const { busy, undo } = useClick();
  return (
    <details className="panel last">
      <summary>{T.lastAnswers}</summary>
      {clicks.length ? (
        <ul>
          {clicks.map((click) => (
            <li key={click.id}>
              <span>{click.line}</span>
              <time className="note">{moment(click.at)}</time>
              <button type="button" className="button small" disabled={busy} onClick={() => void undo(click.id)}>
                {TEXT.click.undo}
              </button>
            </li>
          ))}
        </ul>
      ) : (
        <p className="empty">{T.noAnswers}</p>
      )}
    </details>
  );
}
