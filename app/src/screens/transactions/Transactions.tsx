// Transactions (W3 section 6): every payment of the year at the top, and where it stands. Reading
// goes through `useBook`, and what he did (search, filters, sort, the open payment and how far he
// scrolled) through the keeper, so that it is all there when he comes back from one payment, from
// another screen or from a restart. Nothing here changes a record: the page only words what the
// core sent, and adds up what the core gave for each piece.
import { useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { questionsOf, useBook, useBooks } from '../../books';
import { useToday } from '../../clock';
import { useKeeper, useKept } from '../../kept';
import { TEXT } from '../../messages';
import { Heading } from '../../shell/Frame';
import type { ScreenProps } from '../props';
import { FILTER, TYPES, type TypeFilter } from './filters';
import { Panel } from './Panel';
import { FIRST, SORTS, foot, namesOf, optionsOf, order, rowsOf, select, type Dir, type Filters, type Option, type SortKey } from './rows';
import { Table } from './Table';
import { WORDS } from './words';
import './transactions.css';

const WAIT = 400;
const REVIEWABLE = ['held', 'not_filed', 'waiting'];

const valid = (options: Option[], value: string) => (options.some((o) => o.value === value) ? value : '');
/** Narrow windows show the panel in the place of the list. */
const narrow = () => window.matchMedia?.('(max-width: 1150px)').matches ?? false;

export function Transactions({ system, go, open, add }: ScreenProps) {
  const books = useBooks();
  const today = useToday();
  const keeper = useKeeper();
  const kept = useKept((k) => k.filter);
  const list = useBook('transactions');
  const names = useBook('year');
  const todo = useBook('todo');
  const year = books.year;

  const all = useMemo(() => namesOf(year, names.data), [year, names.data]);
  const rows = useMemo(() => (Array.isArray(list.data) ? rowsOf(list.data, all) : []), [list.data, all]);
  const options = useMemo(() => optionsOf(rows, all), [rows, all]);

  const raw = (key: string) => kept[key] ?? '';
  const filters: Filters = {
    type: TYPES.includes(raw(FILTER.type) as TypeFilter) ? (raw(FILTER.type) as TypeFilter) : '',
    category: valid(options.category, raw(FILTER.category)),
    account: valid(options.account, raw(FILTER.account)),
    by: valid(options.by, raw(FILTER.by)),
    words: raw(FILTER.words),
  };
  const sort = SORTS.includes(raw(FILTER.sort) as SortKey) ? (raw(FILTER.sort) as SortKey) : 'date';
  const dir: Dir = raw(FILTER.dir) === 'up' || raw(FILTER.dir) === 'down' ? (raw(FILTER.dir) as Dir) : FIRST[sort];
  const filterKey = JSON.stringify([filters, sort, dir]);
  const shown = useMemo(() => order(select(rows, filters), sort, dir), [rows, filterKey]);
  const chosen = useMemo(() => rows.find((r) => r.id === raw(FILTER.row)) ?? null, [rows, kept]);
  const [active, setActive] = useState<string | null>(chosen?.id ?? null);
  // Grow when something is to take the focus: the panel's heading after Enter, the list after Back.
  const [toPanel, setToPanel] = useState(0);
  const [toList, setToList] = useState(0);
  const table = useRef<HTMLTableElement>(null);
  useEffect(() => {
    if (toList > 0) table.current?.focus();
  }, [toList]);

  const set = (part: Record<string, string>) => keeper.go({ filter: part });
  const choose = (id: string, enter: boolean) => {
    set({ [FILTER.row]: id });
    setActive(id);
    if (enter) setToPanel((n) => n + 1);
  };
  const back = () => {
    set({ [FILTER.row]: '' });
    setToList((n) => n + 1);
  };
  const sortBy = (key: SortKey) => set(sort === key ? { [FILTER.sort]: key, [FILTER.dir]: dir === 'up' ? 'down' : 'up' } : { [FILTER.sort]: key, [FILTER.dir]: FIRST[key] });
  const clear = () => set({ [FILTER.words]: '', [FILTER.type]: '', [FILTER.category]: '', [FILTER.account]: '', [FILTER.by]: '' });
  const toReview = (id: string) => {
    // The question that holds this payment, if one does.
    const question = todo.data ? questionsOf(todo.data).find((q) => q.charges.includes(id)) : undefined;
    if (question) keeper.go({ row: { code: question.code, first: question.first } });
    go('review');
  };

  // How far he scrolled: the first row in view, kept a little after he stops and when he leaves.
  const start = useRef(Math.max(0, Math.floor(Number(raw(FILTER.scroll))) || 0));
  const look = useRef(start.current);
  const timer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const save = useCallback(() => {
    const index = look.current ? String(look.current) : '';
    if ((keeper.get().filter[FILTER.scroll] ?? '') !== index) keeper.go({ filter: { [FILTER.scroll]: index } });
  }, [keeper]);
  const onLook = useCallback(
    (index: number) => {
      look.current = index;
      clearTimeout(timer.current);
      timer.current = setTimeout(save, WAIT);
    },
    [save],
  );
  useEffect(
    () => () => {
      clearTimeout(timer.current);
      save();
      // Where the keeper is torn down with the screen, its own half second would never come.
      keeper.flush();
    },
    [save, keeper],
  );

  const select_ = (name: string, key: string, value: string, choices: Option[]) => (
    <div className="field">
      <label htmlFor={`tx-${key}`}>{name}</label>
      <select id={`tx-${key}`} value={value} onChange={(e) => set({ [key]: e.target.value })}>
        {choices.map((o) => (
          <option key={o.value} value={o.value}>
            {o.label}
          </option>
        ))}
      </select>
    </div>
  );

  function body() {
    if (list.code === 'empty_year') {
      const others = books.years.filter((y) => y !== year);
      // The years the records hold are not told to a screen: today's year is asked for last.
      const next = others.find((y) => y !== today.year) ?? others[0];
      return (
        <div className="panel">
          <div className="panel-body">
            <p>{next === undefined ? TEXT.review.nothingYet : TEXT.review.empty(year)}</p>
            <div className="buttons">
              <button type="button" className="button primary small" onClick={add}>
                {TEXT.review.addDocuments}
              </button>
              {next !== undefined && (
                <button type="button" className="button small" onClick={() => books.choose(next)}>
                  {TEXT.review.openYear(next)}
                </button>
              )}
            </div>
          </div>
        </div>
      );
    }
    if (list.code) {
      return (
        <div className="panel">
          <div className="panel-body">
            <p>{TEXT.click.lookFailed}</p>
            <div className="buttons">
              <button type="button" className="button small" onClick={list.again}>
                {WORDS.tryAgain}
              </button>
            </div>
          </div>
        </div>
      );
    }
    if (!Array.isArray(list.data)) {
      return (
        <p className="muted" role="status">
          {WORDS.reading}
        </p>
      );
    }
    if (rows.length === 0) return <p className="empty">{TEXT.review.noPayments(year)}</p>;
    const any = Object.values(filters).some(Boolean);
    return (
      <div className="tx-main">
        <section className="panel register" aria-label={TEXT.screens.transactions}>
          <div className="filters">
            <div className="field search-field" role="search" aria-label={WORDS.searchGroup}>
              <label htmlFor="tx-words">{TEXT.transactions.search}</label>
              <input id="tx-words" type="text" autoComplete="off" spellCheck={false} value={filters.words} onChange={(e) => set({ [FILTER.words]: e.target.value })} />
            </div>
            {select_(TEXT.transactions.filters.type, FILTER.type, filters.type, options.type)}
            {select_(TEXT.transactions.filters.category, FILTER.category, filters.category, options.category)}
            {select_(TEXT.transactions.filters.account, FILTER.account, filters.account, options.account)}
            {select_(TEXT.transactions.filters.filedBy, FILTER.by, filters.by, options.by)}
            <button type="button" className="link" disabled={!any} onClick={clear}>
              {TEXT.transactions.clear}
            </button>
          </div>
          <Table
            rows={shown}
            active={active}
            chosen={chosen?.id ?? null}
            sort={sort}
            dir={dir}
            onSort={sortBy}
            onActive={setActive}
            onChoose={choose}
            start={start.current}
            onLook={onLook}
            reset={filterKey}
            table={table}
          />
          {shown.length === 0 && (
            <div className="empty">
              {filters.words && <p>{WORDS.nothingFound(filters.words)}</p>}
              <p>{TEXT.transactions.none}</p>
            </div>
          )}
          <div className="tx-foot">
            <p role="status">
              {TEXT.transactions.shown(shown.length)}
              {filters.words ? WORDS.searched(filters.words) : ''}
            </p>
            <p className="note">{foot(shown)}</p>
          </div>
        </section>
        {chosen && (
          <Panel
            row={chosen}
            names={all}
            system={system}
            focus={toPanel}
            canReview={chosen.kinds.some((k) => REVIEWABLE.includes(k))}
            onBack={back}
            onEscape={() => (narrow() ? back() : setToList((n) => n + 1))}
            onDetail={() => open(chosen.id)}
            onReview={() => toReview(chosen.id)}
            onPartner={open}
          />
        )}
      </div>
    );
  }

  return (
    <div className={`screen tx${chosen ? ' picked' : ''}`}>
      <div className="screen-head">
        <div>
          <Heading>{TEXT.screens.transactions}</Heading>
          <p className="muted">{TEXT.transactions.about(year)}</p>
        </div>
        {Array.isArray(list.data) && <span className="note">{TEXT.transactions.count(rows.length)}</span>}
      </div>
      {body()}
    </div>
  );
}
