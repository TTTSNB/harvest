// W3 6c: the frame around the screens: the year, the search, what is kept over a restart, the share
// that fell, and how the screens reach each other.
import { act, fireEvent, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import filing from './contract/filing.json';
import questions from './contract/questions.json';
import type { ScreenProps } from './screens/props';
import { backend, opened, quiet, start, type Call } from './testing';

// The screens are not built yet: stand-ins show what the frame hands them.
vi.mock('./screens/review/Review', async () => {
  const { useState } = await import('react');
  const { useHold } = await import('./books');
  function Ticks() {
    const [on, set] = useState(false);
    useHold(on);
    return (
      <button type="button" onClick={() => set(true)}>
        Tick something
      </button>
    );
  }
  return {
  Review: (p: ScreenProps) => (
    <div>
      <h1>Needs review</h1>
      <Ticks />
      <button type="button" onClick={() => p.open('urn:harvest:txn/7')}>
        Open a payment
      </button>
      <button type="button" onClick={() => p.go('documents', ASKED.id)}>
        Its file
      </button>
      <button type="button" onClick={p.add}>
        Add a statement
      </button>
    </div>
  ),
  };
});
vi.mock('./screens/detail/Detail', () => ({
  Detail: (p: { charge: string; from: string; back: () => void }) => (
    <div>
      <h1>{`Detail of ${p.charge} from ${p.from}`}</h1>
      <button type="button" onClick={p.back}>
        Back
      </button>
    </div>
  ),
}));

afterEach(() => vi.useRealTimers());

const ASKED = questions.questions[0] as { id: string };
const flush = () => act(() => new Promise((done) => setTimeout(done, 0)));
const settle = async () => {
  for (let i = 0; i < 3; i++) await flush();
};
const yearBox = () => screen.getByRole('combobox', { name: 'Tax year' }) as HTMLSelectElement;
const rail = (name: RegExp) => within(screen.getByRole('navigation', { name: 'Main' })).getByRole('button', { name });
const go = async (name: RegExp) => {
  await userEvent.click(rail(name));
  await settle();
};
const year = (share: number) => ({ ...filing.year, share });
const todo = ({ year }: Record<string, unknown>) => ({ year, app_names: [], first: [], suggested: [], groups: [], also_changed: [], then: [] });

async function open(more: Parameters<typeof opened>[0] = {}, text: string | null = null) {
  let stored = text;
  const calls: Call[] = backend(
    opened({
      remembered: () => stored,
      remember: (args) => ((stored = args.text as string), null),
      years: () => [2029, 2030],
      year: () => year(72),
      todo,
      ...more,
    }),
  );
  const view = start();
  await settle();
  const saved = async () => {
    await act(async () => void window.dispatchEvent(new Event('blur')));
    return JSON.parse(stored!);
  };
  return { calls, view, saved, text: () => stored };
}

describe('the year in the top bar', () => {
  it('lists the years, starts at the newest that is over, and every screen shows the chosen one', async () => {
    const { calls, saved } = await open();
    expect(yearBox()).toBeEnabled();
    expect(within(yearBox()).getAllByRole('option').map((o) => o.textContent)).toEqual(['2031', '2030', '2029']);
    expect(yearBox().value).toBe('2030');
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Overview, tax year 2030');
    await go(/^Needs review/);
    await userEvent.selectOptions(yearBox(), '2029');
    await settle();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Needs review');
    expect(calls.filter(([c]) => c === 'todo').at(-1)![1]).toEqual({ year: 2029 });
    expect((await saved()).year).toBe(2029);
  });
});

describe('the search', () => {
  it('searches this year’s payments on Transactions', async () => {
    const { saved } = await open();
    const box = screen.getByRole('searchbox', { name: 'Search this year’s payments' });
    await userEvent.type(box, 'prairie gas{Enter}');
    await settle();
    expect(rail(/^Transactions/)).toHaveAttribute('aria-current', 'page');
    expect((await saved()).filter.words).toBe('prairie gas');
    expect(screen.getByRole('searchbox')).toHaveValue('prairie gas');
  });
});

describe('a restart', () => {
  const draft = { code: 'shop', first: 'urn:harvest:txn/1', typed: { reason: 'half' }, chose: {}, unticked: [] };
  const KEPT = JSON.stringify({ version: 1, year: 2029, screen: 'review', row: { code: 'shop', first: 'urn:harvest:txn/1' }, drafts: [draft] });
  const shops = ({ year }: Record<string, unknown>) => ({
    ...(todo({ year }) as object),
    groups: [{ charges: [{ id: 'urn:harvest:txn/1', date: '2029-01-01', amount: '1.00', account: 'a' }], suggestion: { kind: 'new' } }],
  });

  it('opens on Overview and brings back the year, the screen, the row and what was typed', async () => {
    const { saved } = await open({ todo: shops }, KEPT);
    expect(rail(/^Overview/)).toHaveAttribute('aria-current', 'page');
    expect(yearBox().value).toBe('2029');
    await go(/^Documents/);
    const kept = await saved();
    // With the payments of its shop, by which it is found again.
    const seen = ['urn:harvest:txn/1'];
    expect([kept.year, kept.screen, kept.row, kept.drafts]).toEqual([2029, 'review', { code: 'shop', first: 'urn:harvest:txn/1' }, [{ ...draft, seen }]]);
  });

  it('remembers where he works', async () => {
    const { saved } = await open();
    await go(/^Transactions/);
    await go(/^Settings/);
    expect((await saved()).screen).toBe('transactions');
  });
});

describe('a share that fell', () => {
  const LOOKED = 'There is more to sort than when you last looked: new files were read, or an answer was undone.';
  const NEW = 'New files came in, so there is more to sort than before.';
  const kept = (share: number) => JSON.stringify({ version: 1, year: 2030, shares: { 2030: share } });

  it('is explained once at the next start', async () => {
    const first = await open({}, kept(90));
    expect(screen.getByText(LOOKED)).toHaveAttribute('role', 'status');
    await go(/^Needs review/);
    expect(screen.getByText(LOOKED)).toBeInTheDocument();
    await go(/^Settings/);
    expect(screen.queryByText(LOOKED)).not.toBeInTheDocument();
    const text = JSON.stringify(await first.saved());
    first.view.unmount();
    await open({}, text);
    expect(screen.queryByText(LOOKED)).not.toBeInTheDocument();
  });

  it('is not spoken of when it rose', async () => {
    await open({}, kept(10));
    expect(screen.queryByText(LOOKED)).not.toBeInTheDocument();
    expect(screen.queryByText(NEW)).not.toBeInTheDocument();
  });

  it('has its own words when files were read in this session', async () => {
    vi.useFakeTimers();
    let read = 0;
    let share = 80;
    backend(
      opened({
        remembered: () => null,
        remember: () => null,
        years: () => [2030],
        year: () => year(share),
        todo,
        intake_status: () => quiet({ read, found: read, stored: read }),
      }),
    );
    start();
    await act(() => vi.advanceTimersByTimeAsync(100));
    read = 90;
    share = 60;
    await act(() => vi.advanceTimersByTimeAsync(1100));
    await act(() => vi.advanceTimersByTimeAsync(100));
    expect(screen.getByText(NEW)).toBeInTheDocument();
    vi.useRealTimers();
  });
});

describe('the number beside Needs review', () => {
  it('is the number of questions', async () => {
    await open({ todo: () => filing.todo });
    expect(rail(/^Needs review/)).toHaveAccessibleName(`Needs review, ${7 + filing.todo.then.length} need you`);
  });
});

describe('papers of another year', () => {
  const LINE = 'New: papers of 2023. Choose the year at the top to see them.';
  const arrive = async () => {
    vi.useFakeTimers();
    let read = 0;
    let years = [2030];
    backend(opened({ remembered: () => null, remember: () => null, years: () => years, year: () => year(72), todo, intake_status: () => quiet({ read, found: read, stored: read }) }));
    start();
    const tick = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
    await tick(100);
    expect(screen.queryByText(LINE)).not.toBeInTheDocument();
    read = 90;
    years = [2023, 2030];
    await tick(1100);
    await tick(100);
    expect(screen.getByText(LINE).closest('[role="status"]')).not.toBeNull();
    return tick;
  };

  it('are told in one line, which a click dismisses', async () => {
    const tick = await arrive();
    act(() => screen.getByRole('button', { name: 'Dismiss' }).click());
    await tick(10);
    expect(screen.queryByText(LINE)).not.toBeInTheDocument();
  });

  it('or choosing that year', async () => {
    const tick = await arrive();
    fireEvent.change(yearBox(), { target: { value: '2023' } });
    await tick(10);
    expect(screen.queryByText(LINE)).not.toBeInTheDocument();
  });
});

describe('new questions held back', () => {
  it('are read once he has left the screen that held them', async () => {
    vi.useFakeTimers();
    let read = 0;
    const calls = backend(opened({ remembered: () => null, remember: () => null, years: () => [2030], year: () => year(72), todo, intake_status: () => quiet({ read, found: read, stored: read }) }));
    start();
    const tick = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
    await tick(100);
    act(() => screen.getByRole('button', { name: /^Needs review/ }).click());
    await tick(10);
    act(() => screen.getByRole('button', { name: 'Tick something' }).click());
    const asked = () => calls.filter(([c]) => c === 'todo').length;
    const before = asked();
    read = 90;
    await tick(1100);
    expect(asked()).toBe(before);
    act(() => screen.getByRole('button', { name: /^Overview/ }).click());
    await tick(10);
    expect(asked()).toBe(before + 1);
    vi.useRealTimers();
  });
});

describe('between the screens', () => {
  it('opens a payment in place of the screen and comes back to where he was', async () => {
    await open();
    await go(/^Needs review/);
    const main = screen.getByRole('main');
    let top = 0;
    Object.defineProperty(main, 'scrollTop', { configurable: true, get: () => top, set: (v: number) => (top = v) });
    top = 140;
    await userEvent.click(screen.getByRole('button', { name: 'Open a payment' }));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Detail of urn:harvest:txn/7 from review');
    expect(top).toBe(0);
    await userEvent.click(screen.getByRole('button', { name: 'Back' }));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Needs review');
    expect(top).toBe(140);
    await userEvent.click(screen.getByRole('button', { name: 'Open a payment' }));
    await go(/^Needs review/);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Needs review');
  });

  it('opens Documents at a file’s question, and the file window', async () => {
    const { calls } = await open({ questions: () => questions.questions, add_files: () => ({ code: 'started' }) });
    await go(/^Needs review/);
    await userEvent.click(screen.getByRole('button', { name: 'Its file' }));
    await settle();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Documents');
    expect(document.querySelector(`[data-answer="${ASKED.id}"]`)).toHaveAttribute('aria-expanded', 'true');
    await go(/^Needs review/);
    await userEvent.click(screen.getByRole('button', { name: 'Add a statement' }));
    expect(calls.filter(([c]) => c === 'add_files')).toHaveLength(1);
  });

  it('asks in Documents before a year he has begun moves', async () => {
    const row = { id: 'urn:harvest:document/01', name: 'invented.pdf', added: 1_900_000_000, kind: 'application/pdf', code: 'filed', period: null, lines: 2, account: null, put_back: false, copy: false };
    const changes = [{ year: 2029, place: { kind: 'personal' }, before: { count: 1, amount: '10.00' }, after: { count: 0, amount: '0.00' } }];
    const { calls } = await open({
      documents: () => [row],
      remove_document: ({ seen }) => (seen ? { click: 'urn:harvest:click/1', changed: changes } : { code: 'also_changes', changes, seen: 's1' }),
    });
    await go(/^Documents/);
    await userEvent.click(screen.getByRole('button', { name: 'invented.pdf' }));
    await userEvent.click(screen.getByRole('button', { name: 'Stop counting' }));
    await settle();
    expect(screen.getByRole('heading', { name: 'This also changes 2029, which you have worked on' })).toHaveFocus();
    expect(screen.queryByText(/another heading/)).not.toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: 'Yes, change 2029 too' }));
    await settle();
    expect(calls.filter(([c]) => c === 'remove_document').map(([, a]) => a)).toEqual([
      { id: row.id, year: 2030 },
      { id: row.id, year: 2030, seen: 's1' },
    ]);
    expect(screen.getByText('invented.pdf is no longer counted. HARVEST keeps the stored copy.')).toBeInTheDocument();
    expect(screen.getByText('This changed 2029: Personal was $10.00, now $0.00.')).toBeInTheDocument();
  });
});

describe('Documents', () => {
  const row = { id: 'urn:harvest:document/01', name: 'invented.pdf', added: 1_900_000_000, kind: 'application/pdf', code: 'filed', period: null, lines: 2, account: null, put_back: false, copy: false };
  const income = () => ({ ...year(72), categories: [{ id: 'urn:harvest:category/1', name: 'Rent', kind: 'income' }] });
  const changes = [{ year: 2029, place: { kind: 'business', id: 'urn:harvest:category/1', name: 'Rent' }, before: { count: 1, amount: '-500.00' }, after: { count: 0, amount: '0.00' } }];
  const stop = async () => {
    await go(/^Documents/);
    await userEvent.click(screen.getByRole('button', { name: 'invented.pdf' }));
    await userEvent.click(screen.getByRole('button', { name: 'Stop counting' }));
    await settle();
  };

  it('words a changed figure as the question did', async () => {
    await open({ year: income, documents: () => [row], remove_document: ({ seen }) => (seen ? { click: 'urn:harvest:click/1', changed: changes } : { code: 'also_changes', changes, seen: 's1' }) });
    await stop();
    expect(screen.getByText('2029: Rent was $500.00, will be $0.00.')).toBeInTheDocument();
    expect(document.querySelector('.also')!.firstElementChild).toHaveTextContent('Stop counting invented.pdf, tax year 2030');
    await userEvent.click(screen.getByRole('button', { name: 'Yes, change 2029 too' }));
    await settle();
    expect(screen.getByText('This changed 2029: Rent was $500.00, now $0.00.')).toBeInTheDocument();
  });

  it('looks whether the file still counts when a removal ends in a fault', async () => {
    let code = 'filed';
    await open({ documents: () => [{ ...row, code }], remove_document: () => ((code = 'out'), { code: 'fault' }) });
    await stop();
    expect(document.body).toHaveTextContent('It was saved.');
  });
});
