// W3 6a: the one way a click reaches the records.
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import type { ReactNode } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { BooksProvider, useBook, useBooks } from './books';
import { AlsoChanged, ClickProvider, createFlight, formOf, Note, Outcome, PaneHeading, useClick, useStored, type Flight, type Request } from './Click';
import { Clock } from './clock';
import filing from './contract/filing.json';
import * as ipc from './ipc';
import type { Change, TodoView } from './ipc';
import { KeptProvider, useKeeper, type Keeper } from './kept';
import { CODES, TEXT, refusalText } from './messages';
import { backend, type Call } from './testing';

type Args = Record<string, unknown>;
const change = (year: number, before = '1210.00', after = '1250.00', name = 'Supplies'): Change => ({
  year, place: { kind: 'business', id: 'urn:harvest:category/1', name }, before: { count: 3, amount: before }, after: { count: 4, amount: after },
});
const held = (before: number, after: number): Change => ({
  year: 2031, place: { kind: 'held', why: 'which_source' }, before: { count: before, amount: '1.00' }, after: { count: after, amount: '1.00' },
});
const stored = (changed: Change[] = [], click: string | null = 'urn:harvest:click/1') => ({ click, changed });
const asks = (changes: Change[], seen = '0123456789abcdef') => ({ code: 'also_changes', changes, seen });
const empty = (n = 1): TodoView => ({
  year: 2031, app_names: [], first: [], suggested: [], groups: [], also_changed: [],
  then: Array.from({ length: n }, (_, i) => ({ code: 'no_name' as const, charges: [{ id: `t${i}`, date: '2031-01-01', amount: '1.00', account: 'a' }] })),
});

const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);
const flush = () => act(() => new Promise((done) => setTimeout(done, 0)));
const note = () => document.querySelector('.toast') as HTMLElement | null;
const press = async (name: string) => {
  await userEvent.click(screen.getByRole('button', { name }));
  await flush();
};

type Options = { request?: Partial<Request>; handlers?: Record<string, (args: Args) => unknown>; flight?: Flight; extra?: ReactNode };

async function open({ request = {}, handlers = {}, flight, extra }: Options = {}) {
  let todos = 1;
  const calls = backend({
    remembered: () => null,
    remember: () => null,
    years: () => [],
    year: () => ({ ...filing.year, categories: [{ id: 'urn:harvest:category/1', name: 'Supplies', kind: 'expense' }] }),
    todo: () => empty(todos),
    file: () => stored(),
    undo: () => stored([], 'urn:harvest:click/2'),
    ...handlers,
  });
  const recheck = vi.fn();
  const onStored = vi.fn();
  const go = vi.fn();
  const then = vi.fn();
  let keeper!: Keeper;
  const full = {
    form: 'pane', what: 'File 1 payment as Personal', keys: [], line: 'Filed 1 payment.', then,
    send: (on: ipc.Sorting) => ipc.file(['t0'], { used: 'personal' }, on),
    ...request,
  } as Request;
  let counted!: number;
  let say!: (text: string) => void;
  let choose!: (year: number) => void;
  function Pane() {
    choose = useBooks().choose;
    const click = useClick();
    counted = useStored();
    say = click.say;
    const todo = useBook('todo');
    keeper = useKeeper();
    return (
      <section>
        <PaneHeading id={todo.data?.then[0]?.charges?.[0].id ?? ''}>{`Question of ${todo.data?.then.length ?? 0}`}</PaneHeading>
        <input aria-label="Typed" type="text" />
        <input aria-label="Tick" type="checkbox" />
        <button type="button" disabled={click.busy} onClick={() => void click.send(full)}>
          File
        </button>
        <Outcome form="pane" />
      </section>
    );
  }
  const app = (shown: boolean, screenId: string) => (
    <Clock.Provider value={() => ({ year: 2031, month: 3, day: 9 })}>
      <KeptProvider>
        <BooksProvider>
          <ClickProvider flight={flight} screen={screenId} system="windows" recheck={recheck} onStored={onStored} go={go} files={[{ id: 'urn:harvest:document/01', name: 'invented.pdf', code: 'filed' }]}>
            {shown && <Pane />}
            <AlsoChanged />
            {extra}
            <Note />
          </ClickProvider>
        </BooksProvider>
      </KeptProvider>
    </Clock.Provider>
  );
  const view = render(app(true, 'review'));
  await flush();
  const come = async () => {
    view.rerender(app(true, 'review'));
    await flush();
  };
  const leave = async () => {
    view.rerender(app(false, 'settings'));
    await flush();
  };
  const hide = async () => {
    view.rerender(app(false, 'review'));
    await flush();
  };
  return { calls, recheck, onStored, go, moved: then, leave, come, hide, view, stored: () => counted, say: (text: string) => act(async () => say(text)), keeper: () => keeper, choose: (year: number) => act(async () => choose(year)) };
}

const typed = () => screen.getByRole('textbox', { name: 'Typed' });
const heading = () => screen.getByRole('heading', { level: 2, name: /^Question/ });

afterEach(() => vi.useRealTimers());

describe('a click that is stored', () => {
  it('sends the year, reads again, moves to the next heading and says what was done with Undo', async () => {
    let n = 2;
    const { calls, onStored, moved, keeper } = await open({ handlers: { todo: () => empty(n), file: () => ((n = 1), stored()) } });
    keeper().setDraft({ code: 'no_name', first: 't0' }, { typed: { reason: 'x' } });
    keeper().later({ code: 'no_name', first: 't0' }, true);
    await press('File');
    expect(sent(calls, 'file')).toEqual([{ charges: ['t0'], used: { used: 'personal' }, offered: false, on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Filed 1 payment.');
    expect(within(note()!).getByRole('button', { name: 'Undo' })).toBeInTheDocument();
    expect(note()!.closest('[role="status"]')).not.toBeNull();
    expect(heading()).toHaveTextContent('Question of 1');
    expect(heading()).toHaveFocus();
    expect(moved).toHaveBeenCalledTimes(1);
    expect(onStored).toHaveBeenCalledTimes(1);
    expect(keeper().get().clicks.map((c) => [c.id, c.line])).toEqual([['urn:harvest:click/1', 'Filed 1 payment.']]);
    expect(keeper().get().year).toBe(2031);
    await press('File');
    expect(keeper().get().clicks).toHaveLength(2);
  });

  it('drops the draft and "Decide later" of its question', async () => {
    const key = { code: 'no_name', first: 't0' };
    const { keeper } = await open({ request: { keys: [key] } });
    keeper().setDraft(key, { typed: { reason: 'x' } });
    keeper().later(key, true);
    await press('File');
    expect([keeper().get().drafts, keeper().get().later]).toEqual([[], []]);
  });

  it('puts the note after the pane for Tab', async () => {
    await open();
    await press('File');
    screen.getByRole('button', { name: 'File' }).focus();
    await userEvent.tab();
    expect(screen.getByRole('button', { name: 'Undo' })).toHaveFocus();
  });

  it('tells the years he has not begun', async () => {
    await open({ handlers: { file: () => stored([change(2024), change(2031, '1.00', '2.00'), change(2026)]) } });
    await press('File');
    expect(note()).toHaveTextContent('This also set 2024 and 2026.');
    expect(note()).not.toHaveTextContent('became');
    await press('See what changed');
    expect(note()).toHaveTextContent('2024: Supplies was $1,210.00, became $1,250.00.');
    expect(note()).toHaveTextContent('2026: Supplies was $1,210.00, became $1,250.00.');
    expect(note()).not.toHaveTextContent('2031:');
  });

  it.each([
    [[held(6, 2)], false, 'Filed 1 payment. 4 payments are settled by this.'],
    [[held(2, 1)], true, 'Filed 1 payment. 1 payment is settled by this.'],
    [[], false, 'Filed 1 payment.'],
    [[], true, 'Saved. No payment could be settled by it yet. HARVEST looks again with each new statement.'],
  ])('counts the effect from the answer', async (changed, together, words) => {
    await open({ request: { together }, handlers: { file: () => stored(changed) } });
    await press('File');
    expect(note()!.querySelector('span')!.textContent).toBe(words);
  });

  it('can be a note with a button of its own and no Undo', async () => {
    const run = vi.fn();
    await open({ request: { undo: false, line: (changed) => `${changed.length} figures.`, buttons: () => [{ label: 'Change', run }] } });
    await press('File');
    expect(note()).toHaveTextContent('0 figures.');
    expect(screen.queryByRole('button', { name: 'Undo' })).not.toBeInTheDocument();
    await press('Change');
    expect(run).toHaveBeenCalled();
    await press('Dismiss');
    expect(note()).toBeNull();
  });
});

describe('one at a time', () => {
  it('sends one of two quick clicks, also while the list is read again', async () => {
    let file!: (value: unknown) => void;
    let todo!: (value: unknown) => void;
    let reading = false;
    const { calls, moved } = await open({
      handlers: {
        file: () => new Promise((done) => (file = done)),
        todo: () => (reading ? new Promise((done) => (todo = done)) : empty()),
      },
    });
    const button = screen.getByRole('button', { name: 'File' });
    act(() => {
      fireEvent.click(button);
      fireEvent.click(button);
    });
    expect(sent(calls, 'file')).toHaveLength(1);
    expect(button).toBeDisabled();
    reading = true;
    await act(async () => file(stored()));
    await flush();
    expect(button).toBeDisabled();
    expect(moved).not.toHaveBeenCalled();
    await act(async () => todo(empty()));
    await flush();
    expect(button).toBeEnabled();
    expect(moved).toHaveBeenCalled();
  });

  it('says "Saving" after one second', async () => {
    let file!: (value: unknown) => void;
    await open({ handlers: { file: () => new Promise((done) => (file = done)) } });
    vi.useFakeTimers();
    fireEvent.click(screen.getByRole('button', { name: 'File' }));
    await act(() => vi.advanceTimersByTimeAsync(999));
    expect(screen.queryByText('Saving')).not.toBeInTheDocument();
    await act(() => vi.advanceTimersByTimeAsync(1));
    expect(screen.getByText('Saving')).toBeInTheDocument();
    await act(async () => {
      file(stored());
      await vi.advanceTimersByTimeAsync(10);
    });
    expect(screen.queryByText('Saving')).not.toBeInTheDocument();
  });

  it('does not move him when the answer comes after he has left, and still says it', async () => {
    let file!: (value: unknown) => void;
    const key = { code: 'no_name', first: 't0' };
    const { leave, moved, keeper } = await open({ request: { keys: [key] }, handlers: { file: () => new Promise((done) => (file = done)) } });
    keeper().setDraft(key, { typed: { reason: 'x' } });
    await press('File');
    await leave();
    await act(async () => file(stored()));
    await flush();
    expect(moved).not.toHaveBeenCalled();
    expect(note()).toHaveTextContent('Filed 1 payment.');
    expect(keeper().get().drafts).toEqual([]);
  });

  it('shows a refusal and a question of years that arrive after he has left', async () => {
    let file!: (value: unknown) => void;
    const { leave, calls } = await open({ handlers: { file: () => new Promise((done) => (file = done)) } });
    await press('File');
    await leave();
    await act(async () => file(asks([change(2024)])));
    await flush();
    expect(screen.getByRole('heading', { name: 'This also changes 2024, which you have worked on' })).toBeInTheDocument();
    await press('Yes, change 2024 too');
    expect(sent(calls, 'file')[1].on).toEqual({ year: 2031, seen: '0123456789abcdef' });
    await act(async () => file({ code: 'disk_full' }));
    await flush();
    expect(screen.getByRole('alert')).toHaveTextContent(TEXT.refusedFull);
  });
});

describe('the year he turns to while a click is under way', () => {
  it('is the one kept, and the answer moves nothing', async () => {
    let file!: (value: unknown) => void;
    const { choose, keeper, moved } = await open({ handlers: { years: () => [2030, 2031], file: () => new Promise((done) => (file = done)) } });
    await press('File');
    // The newest year that is over is at the top; he turns to this one.
    await choose(2031);
    await act(async () => file(stored()));
    await flush();
    expect(keeper().get().year).toBe(2031);
    expect(moved).not.toHaveBeenCalled();
  });
});

describe('another year he has begun', () => {
  const answers = (...list: unknown[]) => () => list.shift() ?? stored();

  it('asks first, and "Go on" sends what he has read', async () => {
    const { calls, moved } = await open({ handlers: { file: answers(asks([change(2024)]), stored([change(2024), change(2026)])) } });
    await press('File');
    const title = screen.getByRole('heading', { name: 'This also changes 2024, which you have worked on' });
    expect(title).toHaveFocus();
    expect(screen.getByText('2024: Supplies was $1,210.00, will be $1,250.00.')).toBeInTheDocument();
    expect(sent(calls, 'file')).toHaveLength(1);
    expect(note()).toBeNull();
    expect(moved).not.toHaveBeenCalled();
    await press('Yes, change 2024 too');
    expect(sent(calls, 'file')[1].on).toEqual({ year: 2031, seen: '0123456789abcdef' });
    expect(screen.queryByRole('heading', { name: /^This also changes/ })).not.toBeInTheDocument();
    // What he was asked about is not told again; the others are.
    expect(note()).toHaveTextContent('This also set 2026.');
  });

  it('stops without sending, with everything he typed still there', async () => {
    const stopped = vi.fn();
    const { calls, keeper } = await open({ request: { stopped }, handlers: { file: () => asks([change(2024)]) } });
    await userEvent.type(typed(), 'half a reason');
    keeper().setDraft({ code: 'no_name', first: 't0' }, { typed: { reason: 'half' } });
    await press('File');
    await press('No, change nothing');
    expect(screen.queryByRole('heading', { name: /^This also changes/ })).not.toBeInTheDocument();
    expect(typed()).toHaveValue('half a reason');
    expect(keeper().get().drafts).toHaveLength(1);
    expect(sent(calls, 'file')).toHaveLength(1);
    expect(stopped).toHaveBeenCalled();
  });

  it('asks again when the figures have moved since', async () => {
    await open({ handlers: { file: () => asks([change(2024)]) } });
    await press('File');
    expect(screen.queryByText('The figures have changed since you looked. Please look again.')).not.toBeInTheDocument();
    await press('Yes, change 2024 too');
    expect(screen.getByText('The figures have changed since you looked. Please look again.')).toBeInTheDocument();
  });

  it('counts the figures of a year that has many, and opens to them', async () => {
    const many = [change(2024, '1.00', '2.00', 'A'), change(2024, '1.00', '2.00', 'B'), change(2024, '1.00', '2.00', 'C'), change(2025)];
    await open({ handlers: { file: () => asks(many) } });
    await press('File');
    expect(screen.getByRole('heading', { name: 'This also changes 2024 and 2025, which you have worked on' })).toBeInTheDocument();
    expect(screen.getByText('2024: 3 figures change').tagName).toBe('SUMMARY');
    expect(screen.getByText('2024: B was $1.00, will be $2.00.')).not.toBeVisible();
    expect(screen.getByText('2025: Supplies was $1,210.00, will be $1,250.00.')).toBeVisible();
  });

  it('words the headline figures of a category that changes its kind', async () => {
    const headline = (kind: 'income' | 'expenses' | 'own_only', before: string, after: string): Change => ({
      year: 2024, place: { kind }, before: { count: 1, amount: before }, after: { count: 1, amount: after },
    });
    await open({ handlers: { file: () => asks([headline('income', '1250.00', '0.00'), headline('expenses', '0.00', '1250.00')]) } });
    await press('File');
    expect(screen.getByText('2024: Income was $1,250.00, will be $0.00.')).toBeInTheDocument();
    expect(screen.getByText('2024: Business expenses was $0.00, will be $1,250.00.')).toBeInTheDocument();
  });

  it('says the first step stands alone when the second is stopped', async () => {
    const next: Request = { form: 'pane', what: 'Say it again', keys: [], send: (on) => ipc.own([], on), partly: 'Your old answer is taken back. This account has no answer now.' };
    const { calls } = await open({ request: { next }, handlers: { own: () => asks([change(2024)]) } });
    await press('File');
    expect(sent(calls, 'own')).toEqual([{ accounts: [], on: { year: 2031 } }]);
    await press('No, change nothing');
    expect(screen.getByRole('alert')).toHaveTextContent('Your old answer is taken back. This account has no answer now.');
  });

  it('says it also when the second is refused', async () => {
    const next: Request = { form: 'pane', what: 'Say it again', keys: [], send: (on) => ipc.own([], on), partly: 'The first step stands.' };
    await open({ request: { next }, handlers: { own: () => ({ code: 'disk_full' }) } });
    await press('File');
    expect(screen.getByRole('alert')).toHaveTextContent(`The first step stands. The second step: ${TEXT.refusedFull}`);
  });
});

describe('a click that is refused', () => {
  const codes = filing.refused.map((r) => r.code as ipc.Code).filter((c) => c !== 'fault' && c !== 'io');

  it.each(codes)('keeps what was typed after %s', async (code) => {
    const reread = ['not_there', 'wrong_state', 'suggestion_changed', 'rule_there'].includes(code);
    const { calls, moved, keeper } = await open({ handlers: { file: () => ({ code }) } });
    await userEvent.type(typed(), 'half a reason');
    keeper().setDraft({ code: 'no_name', first: 't0' }, { typed: { reason: 'half' } });
    const reads = sent(calls, 'todo').length;
    await press('File');
    expect(screen.getByRole('alert')).toHaveTextContent(refusalText(code, 'windows'));
    expect(typed()).toHaveValue('half a reason');
    expect(keeper().get().drafts).toHaveLength(1);
    expect(sent(calls, 'todo').length - reads).toBe(reread ? 1 : 0);
    expect(moved).not.toHaveBeenCalled();
    expect(note()).toBeNull();
    expect(screen.getByRole('button', { name: 'File' })).toBeEnabled();
  });

  it('says "It was not saved" for a fault of storing', () => {
    expect(CODES.not_stored).toBe('It was not saved. Please try again.');
  });

  it('shows the problem screen for io', async () => {
    const { recheck } = await open({ handlers: { file: () => ({ code: 'io' }) } });
    await press('File');
    expect(recheck).toHaveBeenCalled();
  });

  it.each([
    ['is gone', 0, 'It was saved.'],
    ['is still there', 1, 'It was not saved. Please try again.'],
  ])('after a fault looks, and says so when the question %s', async (_, left, words) => {
    let n = 1;
    await open({
      request: { stands: (todo) => todo.then.length > 0 },
      handlers: { todo: () => empty(n), file: () => ((n = left), { code: 'fault' }) },
    });
    await press('File');
    expect(document.body).toHaveTextContent(words);
    expect(screen.queryByRole('button', { name: 'Undo' })).not.toBeInTheDocument();
  });

  it('looks too when the command does not come back', async () => {
    await open({ request: { stands: () => true }, handlers: { file: () => Promise.reject(new Error('gone')) } });
    await press('File');
    expect(screen.getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
  });

  it.each([
    ['there', [{ answer: 'a', kind: 'own_return' }], 'It was saved.'],
    ['not there', [], 'It was not saved. Please try again.'],
  ])('looks at his answers in Settings: %s', async (_, said, words) => {
    await open({ request: { holds: (all) => all.length > 0 }, handlers: { file: () => ({ code: 'fault' }), answers: () => said } });
    await press('File');
    expect(document.body).toHaveTextContent(words);
  });

  it('keeps the words of the fault only when the look fails too', async () => {
    let fail = false;
    await open({
      request: { stands: () => true },
      handlers: { todo: () => (fail ? { code: 'fault' } : empty()), file: () => ((fail = true), { code: 'fault' }) },
    });
    await press('File');
    expect(screen.getByRole('alert')).toHaveTextContent(CODES.fault);
  });
});

describe('Undo', () => {
  it('takes the click back with the year, and says so', async () => {
    const { calls, keeper } = await open();
    await press('File');
    await press('Undo');
    expect(sent(calls, 'undo')).toEqual([{ click: 'urn:harvest:click/1', year: 2031 }]);
    expect(note()).toHaveTextContent('Undone.');
    expect(screen.queryByRole('button', { name: 'Undo' })).not.toBeInTheDocument();
    expect(keeper().get().clicks).toEqual([]);
    expect(heading()).toHaveFocus();
  });

  it('tells the form that took the click that it is taken back', async () => {
    const after = vi.fn();
    await open({ request: { after } });
    await press('File');
    await press('Undo');
    expect(after.mock.calls).toEqual([[false], [true]]);
  });

  it('asks about another year as any answer does', async () => {
    let first = true;
    const { calls } = await open({ handlers: { undo: () => (first ? ((first = false), asks([change(2024)])) : stored([], 'c')) } });
    await press('File');
    await press('Undo');
    await press('Yes, change 2024 too');
    expect(sent(calls, 'undo')[1]).toEqual({ click: 'urn:harvest:click/1', year: 2031, seen: '0123456789abcdef' });
    expect(note()).toHaveTextContent('Undone.');
  });

  it.each(['wrong_state', 'not_there'])('that finds nothing left (%s) says so, and its button goes', async (code) => {
    const { keeper } = await open({ handlers: { undo: () => ({ code }) } });
    await press('File');
    await press('Undo');
    expect(note()).toHaveTextContent('This was already undone.');
    expect(screen.queryByRole('button', { name: 'Undo' })).not.toBeInTheDocument();
    expect(keeper().get().clicks).toEqual([]);
  });

  it('that is refused keeps its button', async () => {
    await open({ handlers: { undo: () => ({ code: 'disk_full' }) } });
    await press('File');
    await press('Undo');
    expect(screen.getByRole('alert')).toHaveTextContent(TEXT.refusedFull);
    expect(screen.getByRole('button', { name: 'Undo' })).toBeInTheDocument();
  });

  it.each([['{Control>}z{/Control}'], ['{Meta>}z{/Meta}'], ['{Control>}Z{/Control}']])('is also %s, but not in a text field', async (keys) => {
    const { calls } = await open();
    await userEvent.keyboard(keys);
    await press('File');
    typed().focus();
    await userEvent.keyboard(keys);
    await flush();
    expect(sent(calls, 'undo')).toEqual([]);
    screen.getByRole('checkbox', { name: 'Tick' }).focus();
    await userEvent.keyboard(keys);
    await flush();
    expect(sent(calls, 'undo')).toHaveLength(1);
    await userEvent.keyboard(keys);
    await flush();
    expect(sent(calls, 'undo')).toHaveLength(1);
  });
});

describe('what changed without a click of his', () => {
  const told = (more: object) => ({ code: 'also_changed', why: 'file', document: 'urn:harvest:document/01', click: null, changes: [change(2024, '1210.00', '1197.00')], ...more });
  const todo = (line: object) => () => ({ ...empty(), also_changed: [line] });
  const lines = () => screen.getByRole('list', { name: 'Changed without a click of yours' });
  const buttons = () => within(lines()).getAllByRole('button').map((b) => b.textContent);

  it('has Undo where there is a click, and then Dismiss', async () => {
    const { calls, keeper } = await open({ handlers: { todo: todo(told({ click: 'urn:harvest:click/9' })) } });
    expect(lines()).toHaveTextContent('invented.pdf also changed 2024: Supplies was $1,210.00, became $1,197.00.');
    expect(buttons()).toEqual(['Undo', 'Dismiss']);
    await press('Undo');
    expect(sent(calls, 'undo')).toEqual([{ click: 'urn:harvest:click/9', year: 2031 }]);
    expect(screen.queryByRole('list', { name: 'Changed without a click of yours' })).not.toBeInTheDocument();
    expect(keeper().get().dismissed).toHaveLength(1);
  });

  it('asks once more before a whole statement is taken out, where there is no click', async () => {
    const { calls } = await open({ handlers: { todo: todo(told({})), remove_document: () => stored() } });
    expect(buttons()).toEqual(['Dismiss', 'Do not count this statement']);
    await press('Do not count this statement');
    expect(lines()).toHaveTextContent('This takes the whole statement out, not only this change.');
    expect(sent(calls, 'remove_document')).toEqual([]);
    await press('Cancel');
    await press('Do not count this statement');
    await press('Do not count this statement');
    expect(sent(calls, 'remove_document')).toEqual([{ id: 'urn:harvest:document/01', year: 2031 }]);
    expect(note()).toHaveTextContent('invented.pdf is no longer counted. HARVEST keeps the stored copy.');
  });

  it('is gone once dismissed', async () => {
    await open({ handlers: { todo: todo(told({})) } });
    await press('Dismiss');
    expect(screen.queryByRole('list', { name: 'Changed without a click of yours' })).not.toBeInTheDocument();
  });

  it('about two accounts names them, leads to Documents, and undoes nothing', async () => {
    const line = told({ why: 'account', document: undefined, because: { account: 'urn:harvest:account/1', other: 'urn:harvest:account/2', count: 12 } });
    const year = () => ({ ...filing.year, accounts: [{ id: 'urn:harvest:account/1', name: 'Checking', ending: '4417', layout: null }, { id: 'urn:harvest:account/2', name: null, ending: '8820', layout: null }] });
    const { go } = await open({ handlers: { todo: todo(line), year } });
    expect(lines()).toHaveTextContent('HARVEST asks whether Checking 4417 and account ending 8820 are the same. Until you answer, 12 payments wait.');
    expect(buttons()).toEqual(['Open it in Documents', 'Dismiss']);
    await press('Open it in Documents');
    expect(go).toHaveBeenCalledWith('documents');
  });

  describe('what his workbooks put under "To sort"', () => {
    const workbook = (count: number, more: object = {}) =>
      told({ why: 'workbook', document: undefined, click: 'urn:harvest:click/9', moved: { year: 2024, count }, ...more });

    it('says it as it is told, with the figures, Undo and Dismiss, for four payments and no file name', async () => {
      await open({ handlers: { todo: todo(workbook(4)) } });
      expect(lines()).toHaveTextContent('4 payments of 2024 are now under “To sort”: your workbooks list them as costs, and the card is only personal.');
      expect(lines()).toHaveTextContent('2024: Supplies was $1,210.00, became $1,197.00.');
      expect(lines()).not.toHaveTextContent('also changed');
      expect(buttons()).toEqual(['Undo', 'Dismiss']);
    });

    it('says it for one payment', async () => {
      await open({ handlers: { todo: todo(workbook(1)) } });
      expect(lines()).toHaveTextContent('1 payment of 2024 is now under “To sort”: your workbooks list it as a cost, and the card is only personal.');
    });

    it('says it with the name of the workbook that gave most of them too', async () => {
      await open({ handlers: { todo: todo(workbook(4, { document: 'urn:harvest:document/01' })) } });
      expect(lines()).toHaveTextContent('4 payments of 2024 are now under “To sort”');
      expect(lines()).not.toHaveTextContent('invented.pdf also changed');
    });

    it('is undone with its Undo, which then says plainly that they stay personal', async () => {
      const { calls, keeper } = await open({ handlers: { todo: todo(workbook(4)) } });
      await press('Undo');
      expect(sent(calls, 'undo')).toEqual([{ click: 'urn:harvest:click/9', year: 2031 }]);
      expect(note()).toHaveTextContent('They stay personal, and HARVEST will not put them under “To sort” again.');
      expect(keeper().get().dismissed).toHaveLength(1);
    });

    it('says it for one payment that it stays', async () => {
      await open({ handlers: { todo: todo(workbook(1)) } });
      await press('Undo');
      expect(note()).toHaveTextContent('It stays personal, and HARVEST will not put it under “To sort” again.');
    });

    it('keeps two lines of two years apart, and keeps them for the next start', async () => {
      const two = [workbook(4), workbook(2, { moved: { year: 2023, count: 2 }, click: 'urn:harvest:click/10' })];
      const { keeper } = await open({ handlers: { todo: () => ({ ...empty(), also_changed: two }) } });
      expect(within(lines()).getAllByRole('listitem')).toHaveLength(2);
      expect(keeper().get().lines).toHaveLength(2);
    });
  });
});

const later = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
const file = () => fireEvent.click(screen.getByRole('button', { name: 'File' }));
const button = () => screen.getByRole('button', { name: 'File' });
const TOO_LONG = 'This takes longer than it should. If nothing happens, close HARVEST and open it again; nothing you typed is lost.';

describe('a command or a list that does not come back', () => {
  it('gives a stored click its note and Undo, and frees the buttons, when the list hangs', async () => {
    let hang = false;
    const { moved } = await open({ handlers: { todo: () => (hang ? new Promise(() => {}) : empty()), file: () => ((hang = true), stored()) } });
    vi.useFakeTimers();
    file();
    await later(7900);
    expect(button()).toBeDisabled();
    await later(200);
    expect(button()).toBeEnabled();
    expect(note()).toHaveTextContent('Filed 1 payment.');
    expect(screen.getByRole('button', { name: 'Undo' })).toBeInTheDocument();
    expect(moved).toHaveBeenCalled();
  });

  it('keeps the buttons off while the command is out, and after 15 s says what to do', async () => {
    let done!: (value: unknown) => void;
    const { calls, leave } = await open({ handlers: { file: () => new Promise((d) => (done = d)) } });
    vi.useFakeTimers();
    file();
    await later(14_000);
    expect(screen.getByText('Saving')).toBeInTheDocument();
    expect(screen.queryByText(TOO_LONG)).not.toBeInTheDocument();
    await later(1000);
    expect(screen.queryByText('Saving')).not.toBeInTheDocument();
    expect(screen.getByText(TOO_LONG)).toBeInTheDocument();
    await later(120_000);
    expect(button()).toBeDisabled();
    expect(sent(calls, 'file')).toHaveLength(1);
    vi.useRealTimers();
    await leave();
    expect(screen.getByText(TOO_LONG)).toBeInTheDocument();
    await act(async () => done(stored()));
    await flush();
    expect(screen.queryByText(TOO_LONG)).not.toBeInTheDocument();
    expect(note()).toHaveTextContent('Filed 1 payment.');
  });

  it('is still out after the screens were taken down and put up again', async () => {
    let done!: (value: unknown) => void;
    const flight = createFlight();
    const first = await open({ flight, handlers: { file: () => new Promise((d) => (done = d)) } });
    await press('File');
    first.view.unmount();
    const { calls } = await open({ flight });
    expect(button()).toBeDisabled();
    file();
    expect(sent(calls, 'file')).toEqual([]);
    await act(async () => done(stored()));
    await flush();
    expect(button()).toBeEnabled();
    expect(note()).toHaveTextContent('Filed 1 payment.');
  });
});

describe('the question about another year says what would be done', () => {
  const ask = () => asks([change(2024)]);
  const block = () => document.querySelector('.also') as HTMLElement;

  it('on its first line, with the year, and names the year on its buttons', async () => {
    await open({ handlers: { file: ask } });
    await press('File');
    expect(block().firstElementChild).toHaveTextContent('File 1 payment as Personal, tax year 2031');
    expect(within(block()).getAllByRole('button').map((b) => b.textContent)).toEqual(['Yes, change 2024 too', 'No, change nothing']);
  });

  it('asks of several years in one', async () => {
    await open({ handlers: { file: () => asks([change(2024), change(2025)]) } });
    await press('File');
    expect(within(block()).getAllByRole('button')[0]).toHaveTextContent('Yes, change those years too');
  });

  it('says after "No" that nothing was changed', async () => {
    await open({ handlers: { file: ask } });
    await press('File');
    await press('No, change nothing');
    expect(screen.getByText('Nothing was changed.').closest('[role="status"]')).not.toBeNull();
  });

  it('is stopped, not wiped, when he turns the year', async () => {
    const stopped = vi.fn();
    const next: Request = { form: 'pane', what: 'Say it again', keys: [], send: (on) => ipc.own([], on), partly: 'Your old answer is taken back.', stopped };
    const { choose } = await open({ request: { next }, handlers: { years: () => [2030, 2031], own: ask } });
    await press('File');
    await choose(2031);
    await flush();
    expect(block()).toBeNull();
    expect(stopped).toHaveBeenCalled();
    expect(screen.getByRole('alert')).toHaveTextContent('Your old answer is taken back.');
    await choose(2030);
    expect(screen.getByRole('alert')).toHaveTextContent('Your old answer is taken back.');
  });

  it('is stopped with a word when it arrives after he has turned the year', async () => {
    let done!: (value: unknown) => void;
    const { choose } = await open({ handlers: { years: () => [2030, 2031], file: () => new Promise((d) => (done = d)) } });
    await press('File');
    await choose(2031);
    await act(async () => done(ask()));
    await flush();
    expect(block()).toBeNull();
    expect(document.body).toHaveTextContent('File 1 payment as Personal, tax year 2030. Nothing was changed.');
  });

  it('takes the focus when an Undo from the keys or the list meets it', async () => {
    await open({ handlers: { undo: () => asks([change(2024)]) } });
    await press('File');
    await userEvent.keyboard('{Control>}z{/Control}');
    await flush();
    expect(screen.getByRole('heading', { name: /^This also changes 2024/ })).toHaveFocus();
    expect(block().firstElementChild).toHaveTextContent('Undo: File 1 payment as Personal, tax year 2031');
  });
});

describe('two steps', () => {
  const next: Request = { form: 'pane', what: 'Say it again', keys: [], send: (on) => ipc.own([], on) };

  it('answers with what became of the last, and lets nothing in between', async () => {
    let done!: (value: unknown) => void;
    let send!: ReturnType<typeof useClick>['send'];
    const Spy = () => ((send = useClick().send), null);
    const { calls } = await open({ extra: <Spy />, handlers: { own: () => new Promise((d) => (done = d)) } });
    const result = vi.fn();
    act(() => void send({ form: 'x', what: 'Both steps', keys: [], send: (on) => ipc.file(['t0'], { used: 'personal' }, on), next }).then(result));
    await flush();
    expect(result).not.toHaveBeenCalled();
    expect(button()).toBeDisabled();
    file();
    expect(sent(calls, 'file')).toHaveLength(1);
    await act(async () => done({ code: 'disk_full' }));
    await flush();
    expect(result).toHaveBeenCalledWith('refused');
  });

  it('does not send the second when the first was only partly done', async () => {
    const key = { code: 'no_name', first: 't0' };
    const { calls, keeper } = await open({ request: { next, keys: [key] }, handlers: { file: () => ({ click: 'urn:harvest:click/1', code: 'disk_full' }), own: () => stored() } });
    keeper().setDraft(key, { typed: { reason: 'x' } });
    await press('File');
    expect(sent(calls, 'own')).toEqual([]);
    expect(keeper().get().drafts).toHaveLength(1);
    expect(note()).toHaveTextContent(TEXT.refusedFull);
    expect(screen.getByRole('button', { name: 'Undo' })).toBeInTheDocument();
  });
});

describe('small guards', () => {
  it('looks after a fault by the questions the click was to settle', async () => {
    for (const [left, words] of [[0, 'It was saved.'], [1, 'It was not saved. Please try again.']] as const) {
      let n = 1;
      const { view } = await open({ request: { keys: [{ code: 'no_name', first: 't0' }] }, handlers: { todo: () => empty(n), file: () => ((n = left), { code: 'fault' }) } });
      await press('File');
      expect(document.body).toHaveTextContent(words);
      view.unmount();
    }
  });

  it('asks the form itself where only it can tell', async () => {
    await open({ request: { saved: async () => true }, handlers: { file: () => ({ code: 'fault' }) } });
    await press('File');
    expect(document.body).toHaveTextContent('It was saved.');
  });

  it('takes an answer of nothing for a fault', async () => {
    await open({ handlers: { file: () => null } });
    await press('File');
    expect(screen.getByRole('alert')).toHaveTextContent(CODES.fault);
  });

  it('says what was done although the screen’s own step fails', async () => {
    const fails = () => {
      throw new Error('a screen');
    };
    await open({ request: { then: fails, after: fails, line: fails, buttons: fails, rows: fails } });
    await press('File');
    expect(screen.getByRole('button', { name: 'Undo' })).toBeInTheDocument();
    expect(button()).toBeEnabled();
  });

  it('does not keep the focus for a heading that comes later', async () => {
    let done!: (value: unknown) => void;
    const { hide, come } = await open({ handlers: { file: () => new Promise((d) => (done = d)) } });
    await press('File');
    // Still on the screen, but with no question on it.
    await hide();
    await act(async () => done(stored()));
    await flush();
    await come();
    expect(heading()).not.toHaveFocus();
  });

  it('counts what was stored, for a look outside the books', async () => {
    const { stored: count } = await open();
    const before = count();
    await press('File');
    expect(count()).toBe(before + 1);
  });

  it('puts a word of a screen into the one note', async () => {
    const { say } = await open();
    await say('Nothing was changed.');
    expect(note()).toHaveTextContent('Nothing was changed.');
    expect(screen.queryByRole('button', { name: 'Undo' })).not.toBeInTheDocument();
  });

  it('names a form by its question', () => {
    expect(formOf({ code: 'shop', first: 't1' })).not.toBe(formOf({ code: 'suggested', first: 't1' }));
  });

  it('undoes, after a restart, a click made in another year than the one at the top', async () => {
    let undo!: ReturnType<typeof useClick>['undo'];
    const Spy = () => ((undo = useClick().undo), null);
    const { calls, choose } = await open({ extra: <Spy />, handlers: { years: () => [2030, 2031] } });
    await choose(2031);
    await act(() => undo('urn:harvest:click/77'));
    await flush();
    expect(sent(calls, 'undo')).toEqual([{ click: 'urn:harvest:click/77', year: 2031 }]);
    expect(note()).toHaveTextContent('Undone.');
  });
});

describe('a figure that changed', () => {
  const income = () => ({ ...filing.year, categories: [{ id: 'urn:harvest:category/1', name: 'Rent', kind: 'income' }] });

  it('of income is read without the sign of the records, and never as minus nothing', async () => {
    await open({ handlers: { year: income, file: () => asks([change(2024, '0.00', '-1200.00', 'Rent')]) } });
    await press('File');
    expect(screen.getByText('2024: Rent was $0.00, will be $1,200.00.')).toBeInTheDocument();
  });

  it('of money received says so without a minus', async () => {
    await open({ handlers: { file: () => asks([change(2024, '-0.00', '-5.00')]) } });
    await press('File');
    expect(screen.getByText('2024: Supplies was $0.00, will be $5.00 received.')).toBeInTheDocument();
  });
});

describe('the lines of two accounts that share one', () => {
  it('keep a refusal to their own line', async () => {
    const told = (other: string) => ({ code: 'also_changed', why: 'file', click: 'urn:harvest:click/9', because: { account: 'a', other, count: 1 }, changes: [change(2024)] });
    await open({ handlers: { todo: () => ({ ...empty(), also_changed: [{ ...told('b'), why: 'account', click: 'c1' }, { ...told('c'), why: 'account', click: 'c2' }] }), undo: () => ({ code: 'disk_full' }) } });
    await userEvent.click(screen.getAllByRole('button', { name: 'Undo' })[0]);
    await flush();
    expect(screen.getAllByRole('alert')).toHaveLength(1);
  });
});
