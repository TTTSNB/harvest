// W3 6a and 6c: the lists as the app has them, never an older one over a newer, and the year.
import { act, render } from '@testing-library/react';
import { useState } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { BooksProvider, leftOf, questionsOf, useBook, useBooks, useHold } from './books';
import { Clock } from './clock';
import filing from './contract/filing.json';
import type { TodoView } from './ipc';
import { KeptProvider, useKeeper, type Keeper } from './kept';
import { backend, type Call } from './testing';

type Args = Record<string, unknown>;
const TODO = filing.todo as unknown as TodoView;
const empty = (year: number): TodoView => ({ year, app_names: [], first: [], suggested: [], groups: [], then: [], also_changed: [] });
const YEAR = filing.year;
const flush = () => act(() => new Promise((done) => setTimeout(done, 0)));
const count = (calls: Call[], command: string) => calls.filter(([c]) => c === command).length;

/** Answers held back until the test lets them go. */
function held<T>() {
  const waiting: ((value: T) => void)[] = [];
  return { ask: () => new Promise<T>((done) => waiting.push(done)), waiting };
}

type Seen = { books: ReturnType<typeof useBooks>; todo: ReturnType<typeof useBook<'todo'>>; year: ReturnType<typeof useBook<'year'>>; keeper: Keeper };

afterEach(() => vi.useRealTimers());

async function open(handlers: Record<string, (args: Args) => unknown>, { kept = null as string | null, today = 2031, broken = () => {}, also = '' } = {}) {
  const calls = backend({
    remembered: () => kept,
    remember: () => null,
    years: () => [],
    year: () => YEAR,
    todo: ({ year }) => empty(year as number),
    ...handlers,
  });
  const seen = {} as Seen;
  let setHold: (on: boolean) => void = () => {};
  function Probe() {
    const [on, set] = useState(false);
    setHold = set;
    useHold(on);
    seen.books = useBooks();
    seen.todo = useBook('todo');
    seen.year = useBook('year');
    seen.keeper = useKeeper();
    useBook(also === 'transactions' ? 'transactions' : 'year');
    return null;
  }
  render(
    <Clock.Provider value={() => ({ year: today, month: 1, day: 1 })}>
      <KeptProvider>
        <BooksProvider broken={broken}>
          <Probe />
        </BooksProvider>
      </KeptProvider>
    </Clock.Provider>,
  );
  await flush();
  return { calls, seen, hold: (on: boolean) => act(() => setHold(on)) };
}

const kept = (year: number) => JSON.stringify({ version: 1, year });

describe('the year at the top', () => {
  it.each([
    ['the newest year that is over and has something', [2031, 2030, 2028], null, 2030],
    ['this year when only it has something', [2031], null, 2031],
    ['this year when nothing is there', [], null, 2031],
    ['the year he sorted last', [2031, 2030], kept(2028), 2028],
  ])('is %s', async (_, years, text, chosen) => {
    const { seen, calls } = await open({ years: () => years }, { kept: text });
    expect(seen.books.year).toBe(chosen);
    expect(calls.filter(([c]) => c === 'todo').at(-1)![1]).toEqual({ year: chosen });
    expect(seen.books.years).toContain(2031);
    expect(seen.books.years).toContain(chosen);
  });

  it('is on January 1 still the year he sorted', async () => {
    const { seen } = await open({ years: () => [2030] }, { kept: kept(2029), today: 2031 });
    expect(seen.books.year).toBe(2029);
  });

  it('lists the years newest first, and keeps one he chooses', async () => {
    const { seen } = await open({ years: () => [2028, 2030] });
    expect(seen.books.years).toEqual([2031, 2030, 2028]);
    await act(async () => seen.books.choose(2028));
    await flush();
    expect(seen.books.year).toBe(2028);
    expect(seen.keeper.get().year).toBe(2028);
  });
});

describe('whether the years are known', () => {
  it('says they are being read, then known, also when there are none', async () => {
    const years = held<number[]>();
    const { seen } = await open({ years: years.ask });
    expect(seen.books.yearsAre).toBe('reading');
    await act(async () => years.waiting[0]([]));
    await flush();
    expect(seen.books.yearsAre).toBe('known');
    expect(seen.books.papers).toEqual([]);
  });

  it('says they could not be read, and reads them again when told', async () => {
    let fail = true;
    const { seen, calls } = await open({ years: () => (fail ? Promise.reject(new Error('x')) : [2030]) });
    expect(seen.books.yearsAre).toBe('failed');
    fail = false;
    await act(async () => seen.books.askYears());
    await flush();
    expect(seen.books.yearsAre).toBe('known');
    expect(seen.books.papers).toEqual([2030]);
    expect(count(calls, 'years')).toBeGreaterThan(1);
  });

  it('keeps them known when a later look fails', async () => {
    let fail = false;
    const { seen } = await open({ years: () => (fail ? Promise.reject(new Error('x')) : [2030]) });
    fail = true;
    await act(async () => void seen.books.changed());
    await flush();
    expect(seen.books.yearsAre).toBe('known');
  });
});

describe('reading', () => {
  it('asks one at a time and never shows an older answer over a newer one', async () => {
    const todo = held<TodoView>();
    const { seen, calls } = await open({ todo: todo.ask });
    expect(todo.waiting).toHaveLength(1);
    let read = false;
    await act(async () => {
      void seen.books.changed().then(() => (read = true));
      void seen.books.changed();
    });
    expect(count(calls, 'todo')).toBe(1);
    await act(async () => todo.waiting[0]({ ...empty(2031), also_changed: [] }));
    await flush();
    // The first answer was asked for before the change: the change is not yet read.
    expect(read).toBe(false);
    expect(count(calls, 'todo')).toBe(2);
    await act(async () => todo.waiting[1](TODO));
    await flush();
    expect(read).toBe(true);
    expect(count(calls, 'todo')).toBe(2);
    expect(seen.todo.data).toEqual(TODO);
  });

  it('keeps an answer for one year out of another', async () => {
    const todo = held<TodoView>();
    const { seen } = await open({ todo: todo.ask, years: () => [2030, 2031] });
    await act(async () => seen.books.choose(2028));
    await act(async () => todo.waiting.at(-1)!(empty(2028)));
    await act(async () => todo.waiting[0](TODO));
    await flush();
    expect(seen.todo.data?.year).toBe(2028);
  });

  it.each([
    ['empty_year', null, 'empty_year'],
    ['fault', 'kept', 'fault'],
    ['updating', 'kept', null],
  ])('after %s of a look', async (code, data, shown) => {
    let fail = false;
    const { seen } = await open({ year: () => (fail ? { code } : YEAR) });
    expect(seen.year.data).toEqual(YEAR);
    fail = true;
    await act(() => seen.books.changed());
    expect(seen.year.data).toEqual(data ? YEAR : null);
    expect(seen.year.code).toBe(shown);
    fail = false;
    await act(async () => seen.year.again());
    await flush();
    expect(seen.year.data).toEqual(YEAR);
    expect(seen.year.code).toBeNull();
  });

  it('calls a command that does not come back a fault', async () => {
    const { seen } = await open({ year: () => Promise.reject(new Error('gone')) });
    expect(seen.year.code).toBe('fault');
  });

  it('shows the problem screen when the records cannot be read', async () => {
    const broken = vi.fn();
    await open({ year: () => ({ code: 'io' }) }, { broken });
    expect(broken).toHaveBeenCalled();
  });

  it('does not move the list under his hand when a file was read', async () => {
    const { seen, calls, hold } = await open({});
    const before = count(calls, 'todo');
    await hold(true);
    await act(async () => seen.books.filesChanged());
    await flush();
    expect(count(calls, 'todo')).toBe(before);
    expect(seen.books.waiting).toBe(true);
    await act(async () => seen.books.show());
    await flush();
    expect(count(calls, 'todo')).toBe(before + 1);
    expect(seen.books.waiting).toBe(false);
    expect(seen.books.cause).toBe('files');
    await hold(false);
    await act(async () => seen.books.filesChanged());
    await flush();
    expect(count(calls, 'todo')).toBe(before + 2);
    await act(() => seen.books.changed());
    expect(seen.books.cause).toBe('click');
  });

  it('tells the keeper what changed by itself and which questions are there', async () => {
    const text = JSON.stringify({ version: 1, drafts: [{ code: 'gone', first: 'x', typed: { a: 'b' }, chose: {}, unticked: [] }] });
    const { seen } = await open({ todo: () => TODO }, { kept: text });
    expect(seen.keeper.get().lines).toEqual(TODO.also_changed);
    expect(seen.keeper.get().drafts[0].gone).toBeDefined();
  });
});

describe('a look that does not come back', () => {
  /** The first look is answered; what comes afterwards is held. */
  async function held_after() {
    const todo = held<TodoView>();
    let slow = false;
    const opened = await open({ todo: () => (slow ? todo.ask() : empty(2031)) });
    slow = true;
    vi.useFakeTimers();
    return { ...opened, todo };
  }

  it('is given up after 8 s, can be asked again, and its late answer is dropped', async () => {
    const { seen, calls, todo } = await held_after();
    await act(async () => seen.todo.again());
    await act(() => vi.advanceTimersByTimeAsync(7900));
    expect(seen.todo.code).toBeNull();
    await act(() => vi.advanceTimersByTimeAsync(200));
    expect(seen.todo.code).toBe('fault');
    const before = count(calls, 'todo');
    await act(async () => seen.todo.again());
    expect(count(calls, 'todo')).toBe(before + 1);
    await act(async () => todo.waiting[1](empty(2030)));
    await act(async () => todo.waiting[0](TODO));
    await act(() => vi.advanceTimersByTimeAsync(10));
    expect(seen.todo.data).toEqual(empty(2030));
    expect(seen.todo.code).toBeNull();
  });

  it('holds up no click for longer than that, also behind a look that was already out', async () => {
    const { seen } = await held_after();
    await act(async () => seen.todo.again());
    let read = false;
    await act(async () => void seen.books.changed().then(() => (read = true)));
    await act(() => vi.advanceTimersByTimeAsync(7900));
    expect(read).toBe(false);
    await act(() => vi.advanceTimersByTimeAsync(200));
    expect(read).toBe(true);
  });
});

describe('what a click waits for', () => {
  it('is every list on the screen', async () => {
    const rules = held<unknown>();
    let slow = false;
    const { seen } = await open({ transactions: () => (slow ? rules.ask() : []) }, { also: 'transactions' });
    slow = true;
    let read = false;
    await act(async () => void seen.books.changed().then(() => (read = true)));
    await flush();
    expect(read).toBe(false);
    await act(async () => rules.waiting[0]([]));
    await flush();
    expect(read).toBe(true);
  });
});

describe('the list of years', () => {
  it('is not put back by an older answer', async () => {
    const years = held<number[]>();
    const { seen } = await open({ years: years.ask });
    await act(async () => years.waiting[0]([2030]));
    await flush();
    await act(async () => {
      void seen.books.changed();
    });
    await act(async () => {
      void seen.books.changed();
    });
    await act(async () => years.waiting[2]([2029, 2030]));
    await act(async () => years.waiting[1]([2030]));
    await flush();
    expect(seen.books.years).toEqual([2031, 2030, 2029]);
  });

  it('is had before anything is read for a year', async () => {
    const years = held<number[]>();
    const { seen, calls } = await open({ years: years.ask });
    expect(calls.filter(([c]) => c === 'todo' || c === 'year')).toEqual([]);
    await act(async () => years.waiting[0]([2030]));
    await flush();
    expect(calls.filter(([c]) => c === 'todo').map(([, a]) => a)).toEqual([{ year: 2030 }]);
    expect(seen.todo.data?.year).toBe(2030);
  });

  it('tells which years arrived, until he sees it or chooses one', async () => {
    let list = [2030];
    const { seen } = await open({ years: () => list });
    expect(seen.books.arrived).toEqual([]);
    list = [2028, 2029, 2030];
    await act(() => seen.books.changed());
    await flush();
    expect(seen.books.arrived).toEqual([2028, 2029]);
    await act(async () => seen.books.choose(2028));
    expect(seen.books.arrived).toEqual([2029]);
    await act(async () => seen.books.dismissArrived());
    expect(seen.books.arrived).toEqual([]);
    await act(() => seen.books.changed());
    await flush();
    expect(seen.books.arrived).toEqual([]);
  });

  it('gives each question of the queue its own key', () => {
    const rows = questionsOf(TODO);
    expect(new Set(rows.map((r) => `${r.code} ${r.first}`)).size).toBe(rows.length);
    for (const row of rows.filter((r) => r.section !== 1 && r.section !== 5)) expect(row.first, row.code).not.toBe('');
  });
});

describe('what is left and what has papers', () => {
  const shop = (...ids: string[]) => ({ charges: ids.map((id) => ({ id, date: '2031-01-01', amount: '1.00', account: 'a' })), suggestion: { kind: 'new' as const } });

  it('does not count as put off a row that came back with a new payment', () => {
    const todo = { ...empty(2031), groups: [shop('a', 'b'), shop('c')] };
    const later = [{ code: 'shop', first: 'a', seen: ['a'] }, { code: 'shop', first: 'c', seen: ['c'] }];
    expect(leftOf(todo, later)).toEqual({ left: 2, off: 1 });
  });

  it('gives the years that have papers apart from this year and the chosen one', async () => {
    const { seen } = await open({ years: () => [2028, 2030] }, { kept: kept(2029) });
    expect(seen.books.years).toEqual([2031, 2030, 2029, 2028]);
    expect(seen.books.papers).toEqual([2030, 2028]);
  });
});

describe('the questions of the queue', () => {
  const rows = questionsOf(TODO);

  it('stand in the sections of the plan', () => {
    expect(rows.map((r) => [r.section, r.code])).toEqual([
      [1, 'whose_account'], [1, 'own_return'],
      [2, 'which_source'], [2, 'app_name'], [2, 'route'],
      [3, 'suggested'],
      [4, 'shop'],
      ...TODO.then.map((i) => [5, i.code]),
    ]);
    expect(rows[0].items?.map((i) => i.code)).toEqual(['whose_account', 'whose_card']);
  });

  it('are found again by their first payment', () => {
    expect(rows.map((r) => r.first).slice(0, 7)).toEqual(['', '', 'urn:harvest:txn/1', 'urn:harvest:txn/1', 'urn:harvest:txn/1', 'urn:harvest:txn/1', 'urn:harvest:txn/2']);
    expect(rows[3].charges).toEqual(['urn:harvest:txn/1', 'urn:harvest:txn/2']);
  });

  it('are counted with the accounts and the suggested shops as one each', () => {
    const two: TodoView = { ...TODO, suggested: [TODO.suggested[0], { ...TODO.suggested[0], charges: [{ ...TODO.suggested[0].charges[0], id: 'other' }] }] };
    const all = leftOf(two, []);
    expect(all).toEqual({ left: 7 + TODO.then.length - 0, off: 0 });
    const some = { code: 'suggested', first: 'urn:harvest:txn/1' };
    expect(leftOf(two, [some]).off).toBe(0);
    expect(leftOf(two, [some, { code: 'suggested', first: 'other' }, { code: 'own_return', first: '' }])).toEqual({ left: all.left, off: 2 });
    expect(leftOf(empty(2031), [some])).toEqual({ left: 0, off: 0 });
  });
});
