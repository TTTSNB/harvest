// The grid of payments (W3 sections 6 and 10). Only the rows in view and 20 above and below are in
// the page, between two spacers; the height of a row is measured, so large text works. The grid is
// one stop for Tab and keeps the row he is on in `aria-activedescendant`, so that focus never has
// to leave it, and that row stays in the page also when it is scrolled away.
import { Fragment, useLayoutEffect, useMemo, useRef, useState, type KeyboardEvent, type RefObject } from 'react';
import { TEXT } from '../../messages';
import { Money } from './Money';
import { plain, type Dir, type Row, type SortKey } from './rows';
import { WORDS } from './words';

const SPARE = 20;
/** Before a row is measured, and where the window cannot say how large it is. */
const ROW = 32;
const VIEW = 600;
const COLUMNS = TEXT.transactions.columns;
const COLUMN_COUNT = Object.keys(COLUMNS).length;

export const domId = (id: string) => `row-${id}`;

type Props = {
  rows: Row[];
  /** The row the arrows are on, and the row whose panel is open. */
  active: string | null;
  chosen: string | null;
  sort: SortKey;
  dir: Dir;
  onSort: (key: SortKey) => void;
  onActive: (id: string) => void;
  /** `enter`: by Enter, which takes him to the panel. */
  onChoose: (id: string, enter: boolean) => void;
  /** The first row in view when the screen opens, and each time he scrolls. */
  start: number;
  onLook: (index: number) => void;
  /** Another list than before: it starts at the top. */
  reset: string;
  table: RefObject<HTMLTableElement | null>;
};

export function Table({ rows, active, chosen, sort, dir, onSort, onActive, onChoose, start: opening, onLook, reset, table }: Props) {
  const box = useRef<HTMLDivElement>(null);
  const [top, setTop] = useState(0);
  const [size, setSize] = useState({ row: ROW, head: 0, view: VIEW });
  const index = useMemo(() => new Map(rows.map((r, i) => [r.id, i])), [rows]);
  const named = active !== null && index.has(active) ? active : chosen !== null && index.has(chosen) ? chosen : null;
  const current = named ?? rows[0]?.id ?? '';
  const at = index.get(current) ?? 0;
  // Once he has a row, or the grid has the focus, that row stays in the page wherever the window is.
  const [focused, setFocused] = useState(false);
  const keep = named !== null || focused;
  const opened = useRef(false);
  const before = useRef(reset);

  /** The row is in view, below the sticky heading. */
  function reveal(i: number, measured = size) {
    const el = box.current!;
    const body = measured.view - measured.head;
    let next = el.scrollTop;
    if (i * measured.row < next) next = i * measured.row;
    else if ((i + 1) * measured.row > next + body) next = (i + 1) * measured.row - body;
    if (next === el.scrollTop) return;
    el.scrollTop = next;
    setTop(next);
    onLook(Math.round(next / measured.row));
  }

  /** The tallest row in the page: the rows are made equally high, and a taller one only means that
      the text is larger. Measured once the rows are there and again when the window changes, never
      after each drawing: which rows are in the page depends on it, and it must not go back and forth. */
  const measured = useRef(false);
  const rowHeight = (el: HTMLElement) => Math.max(0, ...Array.from(el.querySelectorAll<HTMLElement>('tbody tr[data-id]'), (tr) => tr.offsetHeight));
  useLayoutEffect(() => {
    const el = box.current!;
    const remeasure = () => measured.current && setSize((s) => ({ ...s, row: rowHeight(el) || s.row }));
    window.addEventListener('resize', remeasure);
    return () => window.removeEventListener('resize', remeasure);
  }, []);

  // After every drawing: the heading and the window, which do not depend on the rows in the page.
  useLayoutEffect(() => {
    const el = box.current!;
    const first = !measured.current && rows.length > 0;
    if (first) measured.current = true;
    const next = {
      row: first ? rowHeight(el) || size.row : size.row,
      head: el.querySelector<HTMLElement>('thead')?.offsetHeight ?? 0,
      view: el.clientHeight || VIEW,
    };
    // Only what was measured now: the second run of a strict-mode check must not undo the first.
    if (first || next.head !== size.head || next.view !== size.view) setSize((s) => ({ row: first ? next.row : s.row, head: next.head, view: next.view }));
    if (!opened.current && rows.length > 0) {
      opened.current = true;
      if (opening > 0) {
        el.scrollTop = opening * next.row;
        setTop(el.scrollTop);
      } else if (chosen !== null && index.has(chosen)) reveal(index.get(chosen)!, next);
    }
    // The records were read again and the list is shorter: the window has moved by itself.
    if (el.scrollTop !== top) setTop(el.scrollTop);
  });

  // A search or a filter shows another list, which starts at its top.
  useLayoutEffect(() => {
    if (before.current === reset) return;
    before.current = reset;
    box.current!.scrollTop = 0;
    setTop(0);
    onLook(0);
  }, [reset, onLook]);

  function press(e: KeyboardEvent) {
    if (e.shiftKey || e.ctrlKey || e.altKey || e.metaKey || rows.length === 0) return;
    const page = Math.max(1, Math.floor((size.view - size.head) / size.row));
    const to: Record<string, number> = { ArrowDown: at + 1, ArrowUp: at - 1, PageDown: at + page, PageUp: at - page, Home: 0, End: rows.length - 1 };
    if (Object.hasOwn(to, e.key)) {
      e.preventDefault();
      const i = Math.min(rows.length - 1, Math.max(0, to[e.key]));
      onActive(rows[i].id);
      reveal(i);
    } else if (e.key === 'Enter' || e.key === ' ') {
      e.preventDefault();
      onChoose(current, e.key === 'Enter');
    }
  }

  const n = rows.length;
  const first = Math.floor(top / size.row);
  const last = Math.ceil((top + size.view) / size.row);
  const from = Math.min(Math.max(0, first - SPARE), n);
  const to = Math.max(from, Math.min(n, last + SPARE));
  // The row he is on stays in the page, outside the window, without moving the rest.
  const above = keep && n > 0 && at < from;
  const below = keep && n > 0 && at >= to;
  const shownActive = keep || (at >= from && at < to);
  const gap = (height: number) => (
    <tr aria-hidden="true" className="gap" style={{ height: Math.max(0, height) }}>
      <td colSpan={COLUMN_COUNT} />
    </tr>
  );

  const line = (r: Row, i: number) => (
    <tr
      key={r.id}
      id={domId(r.id)}
      data-id={r.id}
      aria-rowindex={i + 2}
      aria-selected={chosen === r.id}
      className={r.id === current ? 'active' : undefined}
      onClick={() => onChoose(r.id, false)}
    >
      <td>{r.day}</td>
      <th scope="row">
        {r.shop}
        {r.tags.map((tag) => (
          <Fragment key={tag}>
            {' '}
            <span className="tag">{tag === 'card' ? TEXT.transactions.tags.card(r.view.card!) : TEXT.transactions.tags[tag]}</span>
          </Fragment>
        ))}
      </th>
      <td title={r.accountName}>{r.accountName}</td>
      <td title={r.category}>{r.keys.includes('review') ? <span className="badge wants">{r.category}</span> : r.category}</td>
      <td>{r.byText}</td>
      <td className="num">
        <Money amount={plain(r.amount)} />
      </td>
      <td className="num">{r.counted === null ? TEXT.transactions.notYet : <Money amount={plain(r.counted)} />}</td>
    </tr>
  );

  const heading = (key: SortKey | null, name: string, right = false) => (
    <th scope="col" className={right ? 'num' : undefined} aria-sort={key && sort === key ? (dir === 'up' ? 'ascending' : 'descending') : undefined}>
      {key ? (
        <button type="button" className="sort" aria-label={TEXT.transactions.sortBy(name)} onClick={() => onSort(key)}>
          {name}
        </button>
      ) : (
        name
      )}
    </th>
  );

  return (
    <div
      className="rows"
      ref={box}
      onScroll={(e) => {
        setTop(e.currentTarget.scrollTop);
        onLook(Math.round(e.currentTarget.scrollTop / size.row));
      }}
    >
      <table
        ref={table}
        role="grid"
        className="tx-table"
        aria-label={WORDS.rows}
        aria-rowcount={n + 1}
        aria-activedescendant={current && shownActive ? domId(current) : undefined}
        tabIndex={0}
        onKeyDown={press}
        onFocus={() => setFocused(true)}
        onBlur={() => setFocused(false)}
      >
        <thead>
          <tr>
            {heading('date', COLUMNS.date)}
            {heading('shop', COLUMNS.shop)}
            {heading(null, COLUMNS.account)}
            {heading(null, COLUMNS.category)}
            {heading(null, COLUMNS.filedBy)}
            {heading('amount', COLUMNS.amount, true)}
            {heading(null, COLUMNS.counted, true)}
          </tr>
        </thead>
        <tbody>
          {above && line(rows[at], at)}
          {gap(from * size.row - (above ? size.row : 0))}
          {rows.slice(from, to).map((r, i) => line(r, from + i))}
          {gap((n - to) * size.row - (below ? size.row : 0))}
          {below && line(rows[at], at)}
        </tbody>
      </table>
    </div>
  );
}
