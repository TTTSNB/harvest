// W3 task 13: Overview, the first screen he sees. Every figure is the core's; the page only places it.
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { StrictMode } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import App from './App';
import { StoreWait } from './Click';
import { Clock } from './clock';
import filing from './contract/filing.json';
import updates from './contract/updates.json';
import type { Coverage, DocumentRow, Month, OpenRef, PlaceRef, Said, TodoView, TxView, YearView } from './ipc';
import { books, flush, item, pay, shop, sent, todo, year, type Books } from './reviewing';
import { backend, opened, quiet } from './testing';

afterEach(() => vi.useRealTimers());

const A1 = 'urn:harvest:account/1';
const A2 = 'urn:harvest:account/2';
const SUPPLIES = 'urn:harvest:category/1';
const RENT = 'urn:harvest:category/2';
const NOTES = 'urn:harvest:category/3';

const months = (some: Record<number, Month> = {}, base: Month = 'covered'): Month[] => Array.from({ length: 12 }, (_, i) => some[i] ?? base);
const coverage = (more: Partial<Coverage> = {}): Coverage => ({
  year: 2031, accounts: [{ account: A1, months: months() }], missing: [], list_ends: [], said: [], ...more,
});
const place = (kind: PlaceRef['kind'], more: Partial<PlaceRef> = {}): PlaceRef => ({ kind, ...more });
const sum = (kind: PlaceRef['kind'], count: number, amount: string, more: Partial<PlaceRef> = {}) => ({ place: place(kind, more), count, amount });
const category = (id: string, name: string, count: number, amount: string) => sum('business', count, amount, { id, name });

type Data = Partial<Omit<Books, 'year'>> & { year?: YearView | { code: string }; coverage?: Coverage; answers?: Said[]; transactions?: TxView[] };
type Handlers = Record<string, (args: Record<string, unknown>) => unknown>;

/** Lets what is waiting happen, whether the timers are real or a test has made them fake. */
const settle = () => (vi.isFakeTimers() ? act(async () => void (await vi.advanceTimersByTimeAsync(0))) : flush());

/** The app, opened on Overview. */
async function overview(data: Data = {}, handlers: Handlers = {}, wait = 0) {
  const all = { ...books(), coverage: coverage(), answers: [] as Said[], transactions: [] as TxView[], ...data };
  let saved: string | null = all.kept ? JSON.stringify({ version: 1, ...all.kept }) : null;
  const calls = backend(
    opened({
      remembered: () => saved,
      remember: (args) => ((saved = args.text as string), null),
      years: () => all.years,
      year: () => all.year,
      todo: () => all.todo,
      coverage: () => all.coverage,
      answers: () => all.answers,
      transactions: () => all.transactions,
      intake_status: () => all.status,
      ...handlers,
    }),
  );
  const view = render(
    <StrictMode>
      <StoreWait.Provider value={wait}>
        <Clock.Provider value={() => ({ year: 2031, month: 3, day: 9 })}>
          <App />
        </Clock.Provider>
      </StoreWait.Provider>
    </StrictMode>,
  );
  await settle();
  await settle();
  const kept = () => {
    act(() => void window.dispatchEvent(new Event('blur')));
    return JSON.parse(saved ?? '{}');
  };
  return { calls, view, kept };
}

const main = () => within(screen.getByRole('main'));
const press = async (name: string | RegExp) => {
  await userEvent.click(main().getByRole('button', { name }));
  await flush();
};
const here = () => main().getByRole('region', { name: 'Where you stand' });
const panel = (name: string) => main().getByRole('region', { name });
const asked = (name: string) => within(panel('Needs your attention')).getByText(name);

/** A payment of the list, with one piece in this place. */
const payment = (id: number, where: PlaceRef): TxView => ({
  id: `urn:harvest:txn/${id}`, date: '2031-03-04', amount: '10.00', account: A1, text: `SHOP ${id}`, notes: [], offers_always: false, suggestion: { kind: 'new' },
  pieces: [{ place: where, amount: '10.00', step: 'filed' }],
});
const KINDS: PlaceRef['kind'][] = ['personal', 'set_aside', 'moved', 'not_final', 'waiting', 'held', 'not_filed', 'twin', 'other_books'];
const LIST = [
  ...KINDS.map((kind, i) => payment(i + 1, place(kind))),
  payment(20, place('business', { id: SUPPLIES, name: 'Supplies' })),
  payment(21, place('business', { id: NOTES, name: 'My notes' })),
  payment(22, place('business', { id: 'urn:harvest:category/9', name: 'Repairs' })),
];
const QUESTIONS = (n: number) => Array.from({ length: n }, (_, i) => item('no_name', [pay(`n${i}`, '1.00', `SHOP ${i}`)]));

describe('where he stands, and the one next step', () => {
  it('opens the questions with Start sorting, and says how many are left, as Needs review does', async () => {
    await overview({ todo: todo({ then: QUESTIONS(14) }), year: year({ share: 32 }) });
    expect(within(here()).getByText(/14 questions left/)).toBeInTheDocument();
    expect(within(here()).getAllByRole('button')).toHaveLength(1);
    await press('Start sorting');
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Needs review');
  });

  it('counts the questions he put off the way Needs review counts them', async () => {
    const then = QUESTIONS(14);
    const later = then.slice(0, 6).map((i) => ({ code: 'no_name', first: i.charges![0].id, seen: [i.charges![0].id] }));
    await overview({ todo: todo({ then }), kept: { later } });
    expect(within(here()).getByText('14 questions left, 6 of them put off')).toBeInTheDocument();
    expect(within(panel('Totals to date')).getByText('32%')).toBeInTheDocument();
  });

  it('counts the suggested shops as one question', async () => {
    const suggested = [shop([pay('s1')]), shop([pay('s2')]), shop([pay('s3')])];
    await overview({ todo: todo({ suggested, groups: [shop([pay('g1')])] }) });
    expect(within(here()).getByText(/2 questions left/)).toBeInTheDocument();
  });

  it('goes on where he stopped, and opens exactly that question', async () => {
    const groups = ['ALPHA STORE', 'BRAVO STORE', 'CHARLIE STORE'].map((text, i) => shop([pay(`g${i}`, '10.00', text)]));
    await overview({ todo: todo({ groups }), kept: { row: { code: 'shop', first: 'g2' }, filter: { 'row 2031': 'shop g2' } } });
    expect(main().queryByRole('button', { name: 'Start sorting' })).not.toBeInTheDocument();
    await press('Go on where you stopped');
    expect(screen.getByRole('complementary', { name: 'Question' })).toHaveTextContent('CHARLIE STORE');
    expect(within(screen.getByRole('complementary', { name: 'Question' })).getByRole('heading', { level: 2 })).toHaveTextContent('CHARLIE STORE');
  });

  it('shows what he put off when nothing else is left', async () => {
    const then = QUESTIONS(2);
    const later = then.map((i) => ({ code: 'no_name', first: i.charges![0].id, seen: [i.charges![0].id] }));
    const { kept } = await overview({ todo: todo({ then }), kept: { later } });
    expect(within(here()).getByText('Nothing is left but the 2 questions you put off.')).toBeInTheDocument();
    await press('Show them');
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Needs review');
    expect(kept().filter.show).toBe('later');
  });

  it('says that a year is done, and only when it is', async () => {
    await overview({ year: year({ sorted: true, papers: true, share: 100 }) });
    expect(within(here()).getByText(/^Everything of 2031 is sorted\./)).toBeInTheDocument();
    expect(within(here()).getByText(/All its statements are here\./)).toBeInTheDocument();
  });

  it('says that no question is left but the year is not sorted, and where to read what it waits for', async () => {
    await overview({ year: year({ sorted: false, share: 60 }) });
    expect(within(here()).getByText(/^No question is left\./)).toBeInTheDocument();
    expect(within(here()).getByText(/Needs your attention/)).toBeInTheDocument();
  });

  it('says plainly which statements of which months are missing', async () => {
    await overview({
      todo: todo({ then: QUESTIONS(1) }),
      year: year({ papers: false, open: [{ kind: 'days', account: A1, from: '2031-03-01', to: '2031-04-30' }] }),
      coverage: coverage({ accounts: [{ account: A1, months: months({ 2: 'gap', 3: 'gap', 7: 'part' }) }, { account: A2, months: months({ 10: 'gap' }) }] }),
    });
    const line = within(here()).getByText(/^Missing:/);
    // Only accounts the year names: the other account's gap is not needed for the business.
    expect(line).toHaveTextContent('Missing: Checking 4417: Mar, Apr, Aug. 2031 is not complete without them.');
  });

  it('does not count a month he said has no statement as missing', async () => {
    await overview({
      year: year({ papers: false, open: [{ kind: 'days', account: A1, from: '2031-03-01', to: '2031-04-30' }] }),
      coverage: coverage({ accounts: [{ account: A1, months: months({ 2: 'gap', 3: 'gap' }) }], said: [{ code: 'no_more_papers', account: A1, from: '2031-03-01', to: '2031-03-31' }] }),
    });
    expect(within(here()).getByText(/^Missing: Checking 4417: Apr\./)).toBeInTheDocument();
  });

  it('says the statements are missing in general words when no month can be named', async () => {
    await overview({ year: year({ papers: false, open: [{ kind: 'days', account: A1, from: '2031-03-01', to: '2031-03-31' }] }) });
    expect(within(here()).getByText('Some statements are still missing. 2031 is not complete without them.')).toBeInTheDocument();
  });

  it('says nothing of missing statements for a year that is not over', async () => {
    await overview({ year: year({ papers: false, open: [{ kind: 'not_over' }] }) });
    expect(within(here()).queryByText(/not complete/)).not.toBeInTheDocument();
    expect(asked('2031 is not over yet.')).toBeInTheDocument();
  });

  it('takes in one paper after another, each read between two looks at the status', async () => {
    vi.useFakeTimers();
    let changes = 1;
    const { calls } = await overview({}, {
      intake_status: () => quiet({ found: 1, stored: 1, read: 1, changes }),
      year: () => year({ papers: true, expenses: `${changes}00.00` }),
    });
    expect(screen.getByText('$100.00')).toBeInTheDocument();
    const looks = () => calls.filter(([command]) => command === 'year').length;
    const first = looks();
    await act(() => vi.advanceTimersByTimeAsync(3000));
    expect(looks()).toBe(first);
    for (changes = 2; changes < 4; changes += 1) {
      await act(() => vi.advanceTimersByTimeAsync(1100));
      expect(screen.getByText(`$${changes}00.00`)).toBeInTheDocument();
    }
  });

  it('does not read its lists again at every file of a long intake', async () => {
    vi.useFakeTimers();
    let read = 1;
    const { calls } = await overview({}, { intake_status: () => quiet({ found: 30, stored: 30, read, to_read: 30 - read, changes: read }) });
    const looks = () => calls.filter(([command]) => command === 'year').length;
    const first = looks();
    for (read = 2; read < 12; read += 1) await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(looks()).toBe(first);
  });

  it('says that files are being read', async () => {
    await overview({ status: quiet({ adding: false, to_read: 4 }), todo: todo({ then: QUESTIONS(1) }) });
    expect(within(here()).getByText('HARVEST is still reading 4 files. This screen fills in as they are read.')).toBeInTheDocument();
  });
});

describe('the first start, and a year with nothing in it', () => {
  it('welcomes him with one button and shows nothing else', async () => {
    const { calls } = await overview({ year: { code: 'empty_year' }, years: [], todo: { code: 'empty_year' } as never, coverage: { code: 'empty_year' } as never }, { add_files: () => ({ code: 'started' }) });
    expect(within(here()).getByRole('heading', { level: 2 })).toHaveTextContent('Welcome to HARVEST');
    expect(within(here()).getAllByRole('button')).toHaveLength(1);
    expect(screen.queryByRole('region', { name: 'Totals to date' })).not.toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'Year-end process' })).not.toBeInTheDocument();
    await press('Add documents');
    expect(sent(calls, 'add_files')).toHaveLength(1);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Documents');
  });

  it('puts no number on the welcome', async () => {
    await overview({ year: { code: 'empty_year' }, years: [], todo: { code: 'empty_year' } as never, coverage: { code: 'empty_year' } as never });
    expect((here().textContent ?? '').replaceAll('2031', '')).not.toMatch(/\d/);
  });

  it('says that nothing is recorded for the year, and leads to the year that has something', async () => {
    await overview({ year: { code: 'empty_year' }, years: [2030, 2031], todo: { code: 'empty_year' } as never, coverage: { code: 'empty_year' } as never });
    // The year at the start is the newest one that is over.
    expect(within(here()).getByText('Nothing is recorded for 2030 yet.')).toBeInTheDocument();
    await press('Open 2031');
    expect((screen.getByRole('combobox', { name: 'Tax year' }) as HTMLSelectElement).value).toBe('2031');
  });

  it('says that it cannot show a year when the records do not answer, and tries again', async () => {
    let fail = true;
    await overview({}, { year: () => (fail ? { code: 'fault' } : year()) });
    expect(within(here()).getByText('HARVEST cannot show this right now.')).toBeInTheDocument();
    fail = false;
    await press('Try again');
    expect(within(here()).queryByText('HARVEST cannot show this right now.')).not.toBeInTheDocument();
  });
});

describe('the figures', () => {
  it('has each block from the contract, as the core gave it', async () => {
    const data = filing as unknown as { year: YearView; todo: TodoView; coverage: Coverage };
    await overview({ year: { ...data.year, year: 2031 }, todo: { ...data.todo, year: 2031 }, coverage: { ...data.coverage, year: 2031 } });
    const totals = panel('Totals to date');
    expect(within(totals).getByText('$2,400.00')).toBeInTheDocument();
    expect(within(totals).getByText('$1,210.00')).toBeInTheDocument();
    expect(within(totals).getByText('$46.90 out, $3.10 in')).toBeInTheDocument();
    expect(within(totals).getByText('72%')).toBeInTheDocument();
    expect(within(panel('Year-end process')).getByText(/72% of the money is sorted/)).toBeInTheDocument();
  });

  it('prints both headline figures as they came, a refund too', async () => {
    await overview({ year: year({ income: '2400.00', expenses: '-5.00' }) });
    const totals = panel('Totals to date');
    expect(within(totals).getByText('$2,400.00')).toBeInTheDocument();
    expect(within(totals).getByText('-$5.00')).toBeInTheDocument();
  });

  it('keeps money out and money in apart in what is not sorted', async () => {
    await overview({ year: year({ open_sum: { count: 139, out: '100.00', into: '100.00' } }) });
    expect(within(panel('Totals to date')).getByText('$100.00 out, $100.00 in')).toBeInTheDocument();
    expect(within(panel('Totals to date')).getByText(/139 payments\. In no total\./)).toBeInTheDocument();
  });

  it('says that there is nothing to sort, and not 0%, where the year has no payments', async () => {
    await overview({ year: year({ share: null, places: [], open_sum: { count: 0, out: '0.00', into: '0.00' } }) });
    expect(within(panel('Totals to date')).getByText('Nothing to sort yet')).toBeInTheDocument();
    expect(within(panel('Totals to date')).getByText('Nothing is open')).toBeInTheDocument();
    expect(within(panel('Totals to date')).queryByText('0%')).not.toBeInTheDocument();
  });

  it('shows step 1 as the months that are here, and done only when the core says the papers are complete', async () => {
    const accounts = [{ account: A1, months: months({ 0: 'part', 1: 'gap', 2: 'not_expected', 11: 'later' }) }];
    await overview({ coverage: coverage({ accounts }), year: year({ papers: false }) });
    const steps = within(panel('Year-end process'));
    // covered 8 of covered, part and gap 10.
    expect(within(steps.getByText('8 of 10 months here').closest('.step') as HTMLElement).getByText('In progress')).toBeInTheDocument();
  });

  it('marks step 1 and step 2 done, step 3 as coming later, and step 4 as open to him', async () => {
    await overview({ year: year({ papers: true, sorted: true, share: 100 }) });
    const steps = panel('Year-end process');
    expect(within(steps).getAllByText('Done')).toHaveLength(2);
    expect(within(steps).getAllByText('Comes with a later update')).toHaveLength(1);
    expect(within(steps).queryByRole('button', { name: 'Open Tax forms' })).not.toBeInTheDocument();
    expect(within(steps).getByText('Add the forms under Documents. HARVEST keeps them.')).toBeInTheDocument();
  });

  it('tells step 4 as done with the day of the last export, once the core gives one', async () => {
    await overview({ year: { ...year({ papers: true, sorted: true, share: 100 }), exported: '2026-02-20' } });
    const step = within(panel('Year-end process')).getByText('Export for accountant').closest('.step') as HTMLElement;
    expect(within(step).getByText('Done')).toBeInTheDocument();
    expect(within(step).getByText('Last export: Feb 20, 2026.')).toBeInTheDocument();
    expect(within(step).queryByText('Comes with a later update')).not.toBeInTheDocument();
    await userEvent.click(within(step).getByRole('button', { name: 'Open Export' }));
    expect(await screen.findByRole('heading', { level: 1, name: 'Export for accountant' })).toBeInTheDocument();
  });

  it('does not say the export comes later when none was made: it is built, and opens', async () => {
    await overview({ year: { ...year({ papers: true, sorted: true, share: 100 }), exported: null } });
    const step = within(panel('Year-end process')).getByText('Export for accountant').closest('.step') as HTMLElement;
    expect(within(step).queryByText('Comes with a later update')).not.toBeInTheDocument();
    expect(within(step).getByText('No export made')).toBeInTheDocument();
    expect(within(step).getByText('To do')).toBeInTheDocument();
    await userEvent.click(within(step).getByRole('button', { name: 'Open Export' }));
    expect(await screen.findByRole('heading', { level: 1, name: 'Export for accountant' })).toBeInTheDocument();
  });

  it('says "Enough" at 90 on step 2', async () => {
    await overview({ year: year({ share: 90, sorted: false }) });
    expect(within(panel('Year-end process')).getByText('Enough')).toBeInTheDocument();
  });

  it('shows what is nothing yet as nothing, not as a figure', async () => {
    await overview({ coverage: coverage({ accounts: [] }), year: year({ share: null, places: [], papers: false, open_sum: { count: 0, out: '0.00', into: '0.00' } }) });
    expect(within(panel('Year-end process')).getByText('No statements yet')).toBeInTheDocument();
    expect(within(panel('Year-end process')).getAllByText('Not started')).toHaveLength(2);
  });
});

describe('statement coverage', () => {
  const cells = (name: string) => within(within(panel('Statement coverage')).getByRole('row', { name: new RegExp(`^${name}`) })).getAllByRole('cell').map((c) => c.textContent);

  it('has a mark for each month, and says "not needed" aloud for the months that are not expected', async () => {
    const some: Record<number, Month> = { 1: 'part', 2: 'gap', 3: 'later', 4: 'not_expected' };
    await overview({ coverage: coverage({ accounts: [{ account: A1, months: months(some) }] }) });
    const row = within(panel('Statement coverage')).getByRole('row', { name: /^Checking 4417/ });
    const marks = within(row).getAllByRole('cell');
    expect(marks.map((c) => c.textContent)).toEqual(['', 'Part', 'Missing', 'Later', '', '', '', '', '', '', '', '']);
    expect(within(marks[0]).getByLabelText('Received and adds up to its printed totals')).toBeInTheDocument();
    expect(within(marks[4]).getByLabelText('not needed')).toBeInTheDocument();
  });

  it('says "None" where he said there is no statement, and has no "Error"', async () => {
    await overview({
      coverage: coverage({ accounts: [{ account: A1, months: months({ 5: 'gap', 6: 'gap', 7: 'gap' }) }], said: [{ code: 'no_more_papers', account: A1, from: '2031-06-01', to: '2031-06-30' }] }),
    });
    expect(cells('Checking 4417').slice(4, 8)).toEqual(['', 'None', 'Missing', 'Missing']);
    expect(within(panel('Statement coverage')).queryByText(/Error/)).not.toBeInTheDocument();
    expect(within(panel('Statement coverage')).getByText(/you confirmed there is no statement/)).toBeInTheDocument();
  });

  it('says "None" for the months after an account he said is closed', async () => {
    await overview({ coverage: coverage({ accounts: [{ account: A1, months: months({ 9: 'gap', 10: 'gap', 11: 'gap' }) }], said: [{ code: 'closed', account: A1, from: '2031-09-01', to: null }] }) });
    expect(cells('Checking 4417').slice(8)).toEqual(['', 'None', 'None', 'None']);
  });

  it('says what there is no coverage of, where he has no account', async () => {
    await overview({ coverage: coverage({ accounts: [] }) });
    expect(within(panel('Statement coverage')).getByText('No accounts yet')).toBeInTheDocument();
  });
});

describe('what is in no total, and where to look', () => {
  const PLACES = [
    category(SUPPLIES, 'Supplies', 3, '1210.00'),
    category(RENT, 'Rent received', 2, '-2400.00'),
    category(NOTES, 'My notes', 1, '8.00'),
    sum('personal', 4, '90.00'),
    sum('set_aside', 1, '10.00'),
    sum('moved', 2, '500.00'),
    sum('twin', 6, '20.00'),
    sum('other_books', 1, '30.00'),
    sum('not_final', 2, '15.00'),
    sum('waiting', 3, '120.00'),
    sum('held', 2, '50.00', { why: 'sources_disagree' }),
    sum('not_filed', 5, '-3.10'),
  ];
  const full = (): YearView =>
    year({
      places: PLACES,
      categories: [
        { id: SUPPLIES, name: 'Supplies', kind: 'expense' },
        { id: RENT, name: 'Rent received', kind: 'income' },
        { id: NOTES, name: 'My notes', kind: 'not_counted' },
      ],
      own_only: { count: 1, out: '8.00', into: '0.00' },
      you_and_business: '500.00',
      on_the_way: '12.00',
      income: '2400.00',
      expenses: '1210.00',
    });
  const lines = () => within(panel('Not in these totals')).getAllByRole('listitem').map((li) => li.textContent);

  it('has a line for each, with a sentence why, and none for what is nothing', async () => {
    await overview({ year: full() });
    const found = lines();
    expect(found).toHaveLength(11);
    expect(found[0]).toMatch(/^In your own categories, not counted.*1 payment.*\$8\.00 out/);
    expect(found[1]).toMatch(/^Personal.*4 payments/);
    expect(found[2]).toMatch(/^Not counted again.*1 payment/);
    expect(found[3]).toMatch(/^Moved between accounts.*2 payments/);
    expect(found[4]).toMatch(/^Not final yet.*2 payments/);
    expect(found[5]).toMatch(/^Waiting for a statement.*3 payments/);
    expect(found[6]).toMatch(/^Needs an answer.*7 payments/);
    expect(found[7]).toMatch(/^Counted on another list.*6 payments/);
    expect(found[8]).toMatch(/^Another company’s.*1 payment/);
    expect(found[9]).toMatch(/^Between you and the business.*\$500\.00/);
    expect(found[10]).toMatch(/^On the way at the end of the year.*\$12\.00/);
  });

  it('leaves out a line whose count is nothing', async () => {
    await overview({ year: year({ places: [category(SUPPLIES, 'Supplies', 3, '1210.00')], you_and_business: '0.00', on_the_way: '0.00' }) });
    expect(within(panel('Not in these totals')).getByText('Nothing stands outside the totals.')).toBeInTheDocument();
  });

  it('holds every piece of the year once: the categories and these lines together', async () => {
    const view = full();
    const counts = (name: string) => [...panel(name).querySelectorAll<HTMLElement>('[data-pieces]')].reduce((n, e) => n + Number(e.dataset.pieces), 0);
    await overview({ year: view });
    const pieces = view.places.reduce((n, p) => n + p.count, 0);
    // Supplies, Rent received; my notes are counted in "In your own categories", once.
    const counted = counts('Expenses by category') + counts('Income by category') + counts('Not in these totals');
    expect(counted).toBe(pieces);
  });

  it.each([
    ['Personal', { place: 'personal' }, 'Personal'],
    ['Not counted again', { place: 'set_aside' }, 'Not counted again'],
    ['Moved between accounts', { place: 'moved' }, 'Moved between accounts'],
    ['Not final yet', { place: 'not_final' }, 'Not final yet'],
    ['Waiting for a statement', { place: 'waiting' }, 'Waiting for a statement'],
    ['Needs an answer', { review: true }, 'Needs review'],
    ['Counted on another list', { place: 'twin' }, 'Counted on another list'],
    ['Another company’s', { place: 'other_books' }, 'Another company’s'],
    ['In your own categories, not counted', { ownOnly: true }, 'Only for my own overview'],
  ] as const)('opens Transactions with the filter for "%s"', async (label, _where, shown) => {
    await overview({ year: full(), transactions: LIST });
    await userEvent.click(within(panel('Not in these totals')).getByRole('button', { name: new RegExp(`^${label}`) }));
    await flush();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Transactions');
    expect(await screen.findByRole('combobox', { name: 'Category' })).toHaveDisplayValue(shown);
  });

  it('clears what he had searched for, so that the list is the one he asked for', async () => {
    await overview({ year: full(), transactions: LIST, kept: { filter: { words: 'old words', 'tx.account': A1, 'tx.type': 'out' } } });
    await userEvent.click(within(panel('Not in these totals')).getByRole('button', { name: /^Personal/ }));
    await flush();
    expect(await screen.findByRole('textbox', { name: 'Search' })).toHaveValue('');
    expect(screen.getByRole('combobox', { name: 'Type' })).toHaveValue('');
    expect(screen.getByRole('combobox', { name: 'Account' })).toHaveValue('');
  });

  it('has no link on the figures where no single payment stands', async () => {
    await overview({ year: full() });
    for (const at of [9, 10]) expect(within(within(panel('Not in these totals')).getAllByRole('listitem')[at]).queryByRole('button')).not.toBeInTheDocument();
  });
});

describe('categories', () => {
  const view = () =>
    year({
      places: [category(SUPPLIES, 'Supplies', 3, '600.00'), category('urn:harvest:category/9', 'Repairs', 1, '400.00'), category(RENT, 'Rent received', 2, '-2400.00')],
      categories: [
        { id: SUPPLIES, name: 'Supplies', kind: 'expense' },
        { id: 'urn:harvest:category/9', name: 'Repairs', kind: 'expense' },
        { id: RENT, name: 'Rent received', kind: 'income' },
      ],
    });

  it('works the share out of the cents, one table for costs and one for income, without a sign', async () => {
    await overview({ year: view() });
    const costs = within(panel('Expenses by category')).getAllByRole('row').slice(1).map((r) => [...r.children].map((c) => c.textContent));
    expect(costs).toEqual([
      ['Supplies', '3', '$600.00', '60%'],
      ['Repairs', '1', '$400.00', '40%'],
    ]);
    const income = within(panel('Income by category')).getAllByRole('row').slice(1).map((r) => [...r.children].map((c) => c.textContent));
    expect(income).toEqual([['Rent received', '2', '$2,400.00', '100%']]);
  });

  it('opens Transactions with that category', async () => {
    await overview({ year: view(), transactions: LIST });
    await userEvent.click(within(panel('Expenses by category')).getByRole('button', { name: 'Repairs' }));
    await flush();
    expect(await screen.findByRole('combobox', { name: 'Category' })).toHaveDisplayValue('Repairs');
  });

  it('says that nothing is filed where nothing is, and shows no income table then', async () => {
    await overview({ year: year({ places: [{ place: place('not_filed'), count: 1, amount: '5.00' }] }) });
    expect(within(panel('Expenses by category')).getByText('No expenses filed yet')).toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'Income by category' })).not.toBeInTheDocument();
  });
});

describe('what needs him', () => {
  const open = (...refs: OpenRef[]) => year({ open: refs, papers: false });

  it('says "Nothing needs your attention" only when nothing does', async () => {
    await overview({ year: year({ share: 100, sorted: true }) });
    expect(within(panel('Needs your attention')).getByText('Nothing needs your attention.')).toBeInTheDocument();
  });

  it('puts the questions first, then what Documents says, then what is missing', async () => {
    const days: OpenRef = { kind: 'days', account: A1, from: '2031-03-01', to: '2031-03-31' };
    await overview(
      { todo: todo({ then: QUESTIONS(3) }), year: open(days) },
      { questions: () => [{ id: 'q', code: 'replaces', file: 'a.pdf', other: 'b.pdf' }] },
    );
    const lines = within(panel('Needs your attention')).getAllByRole('listitem').map((li) => li.textContent);
    expect(lines[0]).toMatch(/waits? for you in Documents/);
    expect(lines[1]).toMatch(/^Checking 4417: no statement for Mar 1 to Mar 31, 2031\./);
  });

  it('opens Documents from its line', async () => {
    await overview({ todo: todo({ then: QUESTIONS(3) }) }, { questions: () => [{ id: 'q', code: 'replaces' }] });
    await userEvent.click(within(panel('Needs your attention')).getByRole('button', { name: 'Open Documents' }));
    await flush();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Documents');
  });

  it('lets him add the statement for days that are missing, or say there is none', async () => {
    const days: OpenRef = { kind: 'days', account: A1, from: '2031-03-01', to: '2031-03-31' };
    const filed = { click: 'urn:harvest:click/1', changed: [] };
    const { calls } = await overview({ year: open(days) }, { no_statement: () => filed, add_files: () => ({ code: 'started' }) });
    await userEvent.click(within(panel('Needs your attention')).getByRole('button', { name: 'There is none' }));
    await flush();
    expect(sent(calls, 'no_statement')).toEqual([{ account: A1, from: '2031-03-01', to: '2031-03-31', on: { year: 2031 } }]);
    await userEvent.click(within(panel('Needs your attention')).getByRole('button', { name: 'Add the statement' }));
    await flush();
    expect(sent(calls, 'add_files')).toHaveLength(1);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Documents');
  });

  it('says where a balance does not carry over, and offers only the statement', async () => {
    await overview({ year: open({ kind: 'break', account: A1, from: '2031-03-20', to: '2031-04-22' }) });
    const line = within(panel('Needs your attention')).getAllByRole('listitem').at(-1)!;
    expect(line).toHaveTextContent('Checking 4417: the balance does not carry over between Mar 20, 2031 and Apr 22, 2031. A statement may be missing.');
    expect(within(line).getAllByRole('button').map((b) => b.textContent)).toEqual(['Add the statement']);
  });

  it('asks whether an account was used after its list ends, and sends the right days to each answer', async () => {
    const ends = coverage({ list_ends: [{ code: 'list_ends', account: A1, day: '2031-06-30' }] });
    const filed = { click: 'urn:harvest:click/1', changed: [] };
    const { calls } = await overview({ coverage: ends, year: open() }, { no_statement: () => filed });
    expect(within(panel('Needs your attention')).getByText('The payments of Checking 4417 end on Jun 30, 2031. Was the account used after that day?')).toBeInTheDocument();
    await press('No, not in 2031');
    await press('No, the account was closed');
    expect(sent(calls, 'no_statement')).toEqual([
      { account: A1, from: '2031-07-01', to: '2031-12-31', on: { year: 2031 } },
      { account: A1, from: '2031-07-01', to: null, on: { year: 2031 } },
    ]);
  });

  it('settles every year the assumed days lie in, when a list ends so late in the year that they run over', async () => {
    // Ends on Dec 24: the days that follow, up to ten, reach Jan 3. "No, nothing more" must cover them,
    // or the next year asks the same question again.
    const ends = coverage({ list_ends: [{ code: 'list_ends', account: A1, day: '2031-12-24' }] });
    const { calls } = await overview({ coverage: ends, year: open() }, { no_statement: () => ({ click: 'c', changed: [] }) });
    await press('No, not in 2031');
    expect(sent(calls, 'no_statement')).toEqual([{ account: A1, from: '2031-12-25', to: '2032-01-03', on: { year: 2031 } }]);
  });

  it('takes a list that ends on New Year’s Eve into the next day', async () => {
    const ends = coverage({ list_ends: [{ code: 'list_ends', account: A1, day: '2031-12-31' }] });
    const { calls } = await overview({ coverage: ends, year: open() }, { no_statement: () => ({ click: 'c', changed: [] }) });
    await press('No, the account was closed');
    expect(sent(calls, 'no_statement')[0]).toMatchObject({ from: '2032-01-01', to: null });
  });

  it('says that the account is closed from then on, after the click', async () => {
    const ends = coverage({ list_ends: [{ code: 'list_ends', account: A1, day: '2031-07-01' }] });
    await overview({ coverage: ends, year: open() }, { no_statement: () => ({ click: 'c', changed: [] }) });
    await press('No, the account was closed');
    expect(screen.getByText('Checking 4417 counts as closed from Jul 2, 2031. HARVEST will not ask for its statements after that day.')).toBeInTheDocument();
  });

  it('leads a newer list to Documents', async () => {
    const ends = coverage({ list_ends: [{ code: 'list_ends', account: A1, day: '2031-06-30' }] });
    const { calls } = await overview({ coverage: ends, year: open() }, { add_files: () => ({ code: 'started' }) });
    await press('Yes: add newer statements');
    expect(sent(calls, 'add_files')).toHaveLength(1);
  });

  it('asks what an account is used for, and opens that question', async () => {
    const first = item('whose_account', [pay('t1')], { account: A1 });
    await overview({ todo: todo({ first: [first], groups: [shop([pay('g1', '9.00', 'A SHOP')])] }), year: open({ kind: 'whose', account: A1 }), kept: { row: { code: 'shop', first: 'g1' }, filter: { 'row 2031': 'shop g1' } } });
    expect(asked('HARVEST does not know what Checking 4417 is used for.')).toBeInTheDocument();
    await press('Answer');
    expect(screen.getByRole('complementary', { name: 'Question' })).toHaveTextContent('Your accounts and cards');
  });

  it('names a file that was not read once, in its own quiet line, not by the old words', async () => {
    await overview({ year: open({ kind: 'document', document: 'urn:harvest:document/1' }) }, { documents: () => [file(1, 'not_readable')] });
    expect(asked('1 file was not read. It is kept.')).toBeInTheDocument();
    expect(within(panel('Needs your attention')).queryByText('A file has not been read yet, or could not be.')).not.toBeInTheDocument();
  });

  it('says nothing of an unread file where Documents already has a line for it', async () => {
    await overview({ year: open({ kind: 'document' }) }, { questions: () => [{ id: 'q', code: 'replaces' }] });
    expect(within(panel('Needs your attention')).queryByText('A file has not been read yet, or could not be.')).not.toBeInTheDocument();
  });

  it.each([
    ['waiting', 'Waiting for a statement: 3 payments, $120.00', 'Waiting for a statement'],
    ['not_final', 'Not final yet: 2 payments, $15.00', 'Not final yet'],
  ] as const)('names the %s payments with the sum of that place, and shows them', async (kind, text, shown) => {
    const places = [sum('waiting', 3, '120.00'), sum('not_final', 2, '15.00')];
    await overview({ transactions: LIST, year: year({ places, open: [{ kind: 'place', place: place(kind) }], papers: false }) });
    const line = within(panel('Needs your attention')).getByText(text).closest('li')!;
    await userEvent.click(within(line).getByRole('button', { name: kind === 'waiting' ? 'Show the waiting payments' : 'Show the payments not final yet' }));
    await flush();
    expect(await screen.findByRole('combobox', { name: 'Category' })).toHaveDisplayValue(shown);
  });

  it('reads money received in that sum as received', async () => {
    const places = [sum('waiting', 2, '-40.00')];
    await overview({ year: year({ places, open: [{ kind: 'place', place: place('waiting') }], papers: false }) });
    expect(within(panel('Needs your attention')).getByText('Waiting for a statement: 2 payments, +$40.00')).toBeInTheDocument();
  });

  it('has no line for payments that are held or not filed: the questions are those', async () => {
    await overview({ year: open({ kind: 'place', place: place('held') }, { kind: 'place', place: place('not_filed') }), todo: todo({ then: QUESTIONS(2) }) });
    expect(within(panel('Needs your attention')).queryAllByRole('listitem')).toHaveLength(0);
    expect(within(panel('Needs your attention')).getByText('Your questions are above.')).toBeInTheDocument();
  });

  it('puts missing days of an account the year does not name under "Not needed for the business"', async () => {
    const days: OpenRef = { kind: 'days', account: A2, from: '2031-05-01', to: '2031-05-31' };
    await overview({ year: open(), coverage: coverage({ missing: [days] }) });
    const details = within(panel('Needs your attention')).getByText('Not needed for the business').closest('details')!;
    expect(details).not.toHaveAttribute('open');
    expect(within(details).getByText(/account ending 8820: no statement for May 1 to May 31, 2031\./)).toBeInTheDocument();
  });

  it('does not show a missing day twice', async () => {
    const days: OpenRef = { kind: 'days', account: A1, from: '2031-05-01', to: '2031-05-31' };
    await overview({ year: open(days), coverage: coverage({ missing: [days] }) });
    expect(within(panel('Needs your attention')).getAllByText(/no statement for May 1/)).toHaveLength(1);
    expect(within(panel('Needs your attention')).queryByText('Not needed for the business')).not.toBeInTheDocument();
  });

  it('names an account said to be closed that a statement shows later days of, and takes that answer back', async () => {
    const said: Said = { answer: 'urn:harvest:answer/7', kind: 'no_statement', account: A1, from: '2031-06-01' };
    const closed = coverage({ accounts: [{ account: A1, months: months({ 7: 'covered' }) }], said: [{ code: 'closed', account: A1, from: '2031-06-01', to: null }] });
    const { calls } = await overview({ coverage: closed, answers: [said], year: open() }, { take_back: () => ({ click: 'c', changed: [] }) });
    expect(asked('You said Checking 4417 was closed on Jun 1, 2031, but a statement shows later days.')).toBeInTheDocument();
    await press('Take back that answer');
    expect(sent(calls, 'take_back')).toEqual([{ answers: ['urn:harvest:answer/7'], on: { year: 2031 } }]);
  });

  it('does not say it when no statement is later than the day he gave', async () => {
    const said: Said = { answer: 'urn:harvest:answer/7', kind: 'no_statement', account: A1, from: '2031-06-01' };
    const closed = coverage({ accounts: [{ account: A1, months: months({ 5: 'covered' }, 'gap') }], said: [{ code: 'closed', account: A1, from: '2031-06-01', to: null }] });
    await overview({ coverage: closed, answers: [said], year: open() });
    expect(within(panel('Needs your attention')).queryByText(/but a statement shows later days/)).not.toBeInTheDocument();
  });

  it('says nothing of a closed account whose answer cannot be found, rather than offer a button that does nothing', async () => {
    const closed = coverage({ accounts: [{ account: A1, months: months({ 7: 'covered' }) }], said: [{ code: 'closed', account: A1, from: '2031-06-01', to: null }] });
    await overview({ coverage: closed, answers: [], year: open() });
    const line = asked('You said Checking 4417 was closed on Jun 1, 2031, but a statement shows later days.').closest('li')!;
    expect(within(line).queryByRole('button')).not.toBeInTheDocument();
  });

  it('shows a refusal under the line, and keeps the line', async () => {
    const days: OpenRef = { kind: 'days', account: A1, from: '2031-03-01', to: '2031-03-31' };
    await overview({ year: open(days) }, { no_statement: () => ({ code: 'disk_full' }) });
    await userEvent.click(within(panel('Needs your attention')).getByRole('button', { name: 'There is none' }));
    await flush();
    expect(within(panel('Needs your attention')).getByRole('alert')).toBeInTheDocument();
    expect(within(panel('Needs your attention')).getByRole('button', { name: 'There is none' })).toBeEnabled();
  });
});

describe('what changed without a click of his', () => {
  const changed = (): TodoView =>
    todo({
      also_changed: [
        {
          code: 'also_changed', why: 'file', document: 'urn:harvest:document/1', click: null,
          changes: [{ year: 2030, place: place('business', { id: SUPPLIES, name: 'Supplies' }), before: { count: 3, amount: '1210.00' }, after: { count: 3, amount: '1197.00' } }],
        },
      ],
    });

  it('shows the line on Overview and lets him dismiss it for good', async () => {
    const { kept } = await overview({ todo: changed() });
    const line = screen.getByText(/also changed 2030: Supplies was \$1,210\.00, became \$1,197\.00\./);
    expect(line).toBeInTheDocument();
    await press('Dismiss');
    expect(screen.queryByText(/also changed 2030/)).not.toBeInTheDocument();
    expect(kept().dismissed).toHaveLength(1);
  });

  it('keeps it between the Needs review line and the missing ones', async () => {
    await overview({ todo: changed() });
    const panelText = within(panel('Needs your attention')).getByText(/also changed 2030/);
    expect(panelText).toBeInTheDocument();
  });
});

describe('around the figures', () => {
  it('has the update line first in what needs him, as built', async () => {
    const ready = { ...updates[1], state: 'ready' };
    await overview({ todo: todo({ then: QUESTIONS(2) }) }, { update_state: () => ready, app_drawn: () => ready });
    await screen.findByRole('button', { name: 'HARVEST 0.0.2 is ready. See what changed.' }, { timeout: 3000 });
    const lines = within(panel('Needs your attention')).getAllByRole('listitem');
    expect(lines[0]).toHaveTextContent('HARVEST 0.0.2 is ready. See what changed.');
    // The count of questions stands once, above; it is not said again here.
    expect(within(panel('Needs your attention')).queryByText(/questions left/)).not.toBeInTheDocument();
  });

  it('reads the year again after a click, so that the figures follow', async () => {
    let share = 32;
    const days: OpenRef = { kind: 'days', account: A1, from: '2031-03-01', to: '2031-03-31' };
    await overview({}, { year: () => year({ share, open: [days], papers: false }), no_statement: () => ((share = 50), { click: 'c', changed: [] }) });
    expect(within(panel('Totals to date')).getByText('32%')).toBeInTheDocument();
    await userEvent.click(within(panel('Needs your attention')).getByRole('button', { name: 'There is none' }));
    await flush();
    expect(within(panel('Totals to date')).getByText('50%')).toBeInTheDocument();
  });
});

describe('the ways on, and a fault', () => {
  const days: OpenRef = { kind: 'days', account: A1, from: '2031-03-01', to: '2031-03-31' };

  it('opens Documents and Needs review from the steps', async () => {
    await overview({});
    await userEvent.click(within(panel('Year-end process')).getByRole('button', { name: 'Open Documents' }));
    await flush();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Documents');
    await userEvent.click(screen.getByRole('button', { name: /^Overview/ }));
    await userEvent.click(within(panel('Year-end process')).getByRole('button', { name: 'Open Needs review' }));
    await flush();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Needs review');
  });

  it('opens Settings from the update line', async () => {
    const ready = { ...updates[1], state: 'ready' };
    await overview({ todo: todo({ then: QUESTIONS(2) }) }, { update_state: () => ready, app_drawn: () => ready });
    await userEvent.click(await within(panel('Needs your attention')).findByRole('button', { name: 'HARVEST 0.0.2 is ready. See what changed.' }, { timeout: 3000 }));
    await flush();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Settings');
  });

  it('opens Documents from the sentence about files that were kept without being read', async () => {
    await overview({ year: year({ papers: false, sorted: true, open: [{ kind: 'document', document: 'urn:harvest:document/1' }] }) }, { documents: () => [file(1, 'not_readable')] });
    await press('Look at these files');
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Documents');
  });

  it('says that a list cannot be shown, and reads it again', async () => {
    let fail = true;
    const { calls } = await overview({ todo: todo({ then: QUESTIONS(2) }) }, { todo: () => (fail ? { code: 'fault' } : todo({ then: QUESTIONS(2) })) });
    expect(within(here()).getByText('HARVEST cannot show this right now.')).toBeInTheDocument();
    fail = false;
    await press('Try again');
    expect(within(here()).getByText(/2 questions left/)).toBeInTheDocument();
    expect(sent(calls, 'todo').length).toBeGreaterThan(1);
  });

  it('shows the way on and an update when the figures cannot be shown, and no figure', async () => {
    const ready = { ...updates[1], state: 'ready' };
    await overview({ year: { code: 'fault' } }, { update_state: () => ready, app_drawn: () => ready });
    expect(within(here()).getByText('HARVEST cannot show this right now.')).toBeInTheDocument();
    expect(within(panel('Year-end process')).getByRole('button', { name: 'Open Needs review' })).toBeInTheDocument();
    expect(within(panel('Year-end process')).queryByText('Done')).not.toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'Totals to date' })).not.toBeInTheDocument();
    expect(await within(panel('Needs your attention')).findByRole('button', { name: 'HARVEST 0.0.2 is ready. See what changed.' }, { timeout: 3000 })).toBeInTheDocument();
  });

  it('shows a short wait, not a failure, while the first look is on its way', async () => {
    await overview({}, { year: () => new Promise(() => {}) });
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Overview, tax year 2031');
    expect(screen.queryByText('HARVEST cannot show this right now.')).not.toBeInTheDocument();
    expect(screen.queryByRole('region', { name: 'Where you stand' })).not.toBeInTheDocument();
  });

  it('asks the records after a fault whether "There is none" was stored, and says so', async () => {
    const said: Said = { answer: 'urn:harvest:answer/1', kind: 'no_statement', account: A1, from: '2031-03-01', until: '2031-03-31' };
    await overview({ year: year({ papers: false, open: [days] }), answers: [said] }, { no_statement: () => ({ code: 'fault' }) });
    await userEvent.click(within(panel('Needs your attention')).getByRole('button', { name: 'There is none' }));
    await flush();
    expect(screen.getByText('It was saved.')).toBeInTheDocument();
  });

  it('says that "There is none" was not saved when the records show no answer', async () => {
    await overview({ year: year({ papers: false, open: [days] }), answers: [] }, { no_statement: () => ({ code: 'fault' }) });
    await userEvent.click(within(panel('Needs your attention')).getByRole('button', { name: 'There is none' }));
    await flush();
    expect(screen.getByText('It was not saved. Please try again.')).toBeInTheDocument();
  });

  it('asks the same after a fault in taking an answer back', async () => {
    const said: Said = { answer: 'urn:harvest:answer/7', kind: 'no_statement', account: A1, from: '2031-06-01' };
    const closed = coverage({ accounts: [{ account: A1, months: months({ 7: 'covered' }) }], said: [{ code: 'closed', account: A1, from: '2031-06-01', to: null }] });
    await overview({ coverage: closed, answers: [said] }, { take_back: () => ({ code: 'fault' }) });
    await press('Take back that answer');
    // The answer is still there: it was not taken back.
    expect(screen.getByText('It was not saved. Please try again.')).toBeInTheDocument();
  });

  it('shows money in own categories as received', async () => {
    await overview({ year: year({ places: [category(NOTES, 'My notes', 1, '-4.00')], categories: [{ id: NOTES, name: 'My notes', kind: 'not_counted' }], own_only: { count: 1, out: '0.00', into: '4.00' } }) });
    expect(within(panel('Not in these totals')).getByText('1 payment, $4.00 in')).toBeInTheDocument();
  });
});

/** The rule of this screen: a look that has not answered, or failed, says nothing about its subject. */
describe('what is not known is not said to be nothing', () => {
  const never = () => new Promise(() => {});
  const failed = () => ({ code: 'fault' });
  const NOT_NONE = ['No question is left', 'No statements yet', 'No accounts yet', 'Not started', 'Nothing needs your attention', 'Welcome to HARVEST'];
  const none = () => {
    const page = screen.getByRole('main').textContent ?? '';
    for (const words of NOT_NONE) expect(page).not.toContain(words);
  };

  it('says nothing of the questions while they are being read, and does not send him to add files', async () => {
    await overview({}, { todo: never });
    none();
    expect(within(here()).queryByRole('button', { name: 'Add documents' })).not.toBeInTheDocument();
    expect(within(here()).getByText('HARVEST is reading your questions.')).toBeInTheDocument();
    expect(within(panel('Year-end process')).queryByText('In progress')).toBeInTheDocument();
  });

  it('says nothing of the questions when they could not be read, in step 2 and in what needs him', async () => {
    await overview({}, { todo: failed });
    none();
    const step = within(panel('Year-end process')).getByText(/Review transactions/).closest('.step') as HTMLElement;
    expect(within(step).queryByText(/questions? left|No question|Everything is sorted/)).not.toBeInTheDocument();
    expect(within(step).getByText('HARVEST cannot show this right now.')).toBeInTheDocument();
    expect(within(here()).getAllByRole('button', { name: 'Try again' })).toHaveLength(1);
  });

  it('says nothing of statements while the coverage is being read', async () => {
    await overview({ todo: todo({ then: QUESTIONS(1) }) }, { coverage: never });
    none();
    const step = within(panel('Year-end process')).getByText(/Add documents/).closest('.step') as HTMLElement;
    expect(within(step).queryByText(/months here|Done|In progress/)).not.toBeInTheDocument();
    expect(within(panel('Statement coverage')).queryByRole('table')).not.toBeInTheDocument();
    expect(within(panel('Statement coverage')).queryByText('HARVEST cannot show this right now.')).not.toBeInTheDocument();
  });

  it('says where the coverage would stand that it cannot be shown, and reads it again', async () => {
    let fail = true;
    const { calls } = await overview({ todo: todo({ then: QUESTIONS(1) }) }, { coverage: () => (fail ? failed() : coverage()) });
    none();
    const where = panel('Statement coverage');
    expect(within(where).getByText('HARVEST cannot show this right now.')).toBeInTheDocument();
    expect(within(where).queryByRole('table')).not.toBeInTheDocument();
    fail = false;
    await userEvent.click(within(where).getByRole('button', { name: 'Try again' }));
    await flush();
    expect(within(panel('Statement coverage')).getByRole('table')).toBeInTheDocument();
    expect(sent(calls, 'coverage').length).toBeGreaterThan(1);
  });

  it('does not say a year is complete when it does not know the coverage', async () => {
    await overview({ year: year({ sorted: true, papers: true, share: 100 }) }, { coverage: failed });
    expect(within(here()).getByText('Everything of 2031 is sorted.')).toBeInTheDocument();
    expect(within(here()).queryByText(/All its statements/)).not.toBeInTheDocument();
    expect(within(panel('Year-end process')).queryByText('Done')).toBeInTheDocument();
  });

  it('does not welcome him while the years are being read', async () => {
    await overview({ year: { code: 'empty_year' } }, { years: never });
    none();
    expect(main().queryByRole('heading', { level: 2 })).not.toBeInTheDocument();
  });

  it('does not welcome him when the years could not be read, and tries again', async () => {
    let fail = true;
    const { calls } = await overview({ year: { code: 'empty_year' }, years: [] }, { years: () => (fail ? Promise.reject(new Error('x')) : []) });
    none();
    expect(within(here()).getByText('HARVEST cannot show this right now.')).toBeInTheDocument();
    fail = false;
    await press('Try again');
    expect(within(here()).getByRole('heading', { level: 2 })).toHaveTextContent('Welcome to HARVEST');
    expect(sent(calls, 'years').length).toBeGreaterThan(1);
  });

  it('does not tell him to begin while the files he added are being read', async () => {
    await overview({ year: { code: 'empty_year' }, years: [], status: quiet({ adding: true, to_read: 3 }) });
    const page = here().textContent ?? '';
    expect(page).not.toContain('Begin by adding');
    expect(within(here()).getByText('HARVEST is reading your 3 files. This screen fills in when they are read.')).toBeInTheDocument();
    expect(within(here()).getAllByRole('button').map((b) => b.textContent)).toEqual(['Open Documents']);
  });

  it('does not call the steps done while files are being read', async () => {
    await overview({ year: year({ sorted: true, papers: true, share: 100 }), status: quiet({ to_read: 2 }) });
    const steps = within(panel('Year-end process'));
    expect(steps.queryByText('Done')).not.toBeInTheDocument();
    expect(steps.queryByText('Everything is sorted')).not.toBeInTheDocument();
  });

  it('says that nothing needs him only when everything is known', async () => {
    await overview({ year: year({ share: 100, sorted: true }) }, { todo: never });
    expect(screen.getByRole('main').textContent).not.toContain('Nothing needs your attention');
  });

  it('does not say the year is done while files are being read, and does not point below', async () => {
    await overview({ year: year({ sorted: true, papers: true, share: 100 }), status: quiet({ to_read: 2 }) });
    expect(within(here()).getByText('HARVEST is still reading 2 files. This screen fills in as they are read.')).toBeInTheDocument();
    expect(here().textContent).not.toMatch(/is sorted/);
    expect(screen.getByRole('main').textContent).not.toContain('Nothing needs your attention');
  });
});

describe('done, and what is still to check', () => {
  const done = () => year({ sorted: true, papers: true, share: 100 });
  const ends = (day = '2031-12-24') => coverage({ list_ends: [{ code: 'list_ends', account: A1, day }] });
  const closed = () => coverage({ accounts: [{ account: A1, months: months({ 7: 'covered' }) }], said: [{ code: 'closed', account: A1, from: '2031-06-01', to: null }] });
  const said: Said = { answer: 'urn:harvest:answer/7', kind: 'no_statement', account: A1, from: '2031-06-01' };

  it('says all statements are here only when nothing about them is open', async () => {
    await overview({ year: done() });
    expect(within(here()).getByText('Everything of 2031 is sorted. All its statements are here.')).toBeInTheDocument();
    expect(within(panel('Year-end process')).getAllByText('Done')).toHaveLength(2);
  });

  it.each([
    ['a list ends near the end of the year', () => ends()],
    ['an account he said is closed shows later days', () => closed()],
  ])('says one thing is left to check, and step 1 is not done, when %s', async (_, cov) => {
    await overview({ year: done(), coverage: cov(), answers: [said] });
    expect(within(here()).getByText('Everything of 2031 is sorted. One thing is left to check below.')).toBeInTheDocument();
    expect(within(here()).queryByText(/All its statements/)).not.toBeInTheDocument();
    expect(within(panel('Year-end process')).getAllByText('Done')).toHaveLength(1);
  });

  it('counts them', async () => {
    const both = coverage({ ...closed(), list_ends: [{ code: 'list_ends', account: A1, day: '2031-12-24' }] });
    await overview({ year: done(), coverage: both, answers: [said] });
    expect(within(here()).getByText('Everything of 2031 is sorted. 2 things are left to check below.')).toBeInTheDocument();
  });
});

describe('what is missing, and for whom', () => {
  it('does not say the year is not complete for an account the business does not need', async () => {
    await overview({
      year: year({ papers: false, open: [{ kind: 'not_over' }] }),
      coverage: coverage({ accounts: [{ account: A2, months: months({ 9: 'gap' }) }], missing: [{ kind: 'days', account: A2, from: '2031-10-01', to: '2031-10-31' }] }),
    });
    expect(within(here()).queryByText(/not complete/)).not.toBeInTheDocument();
    expect(within(panel('Needs your attention')).getByText('Not needed for the business')).toBeInTheDocument();
  });

  it('offers no button to add files where only the end of the year is open', async () => {
    await overview({ year: year({ sorted: false, papers: false, open: [{ kind: 'not_over' }] }) });
    expect(within(here()).getByText('No question is left. 2031 is not over yet: come back when its last statements are here.')).toBeInTheDocument();
    expect(within(here()).queryAllByRole('button')).toHaveLength(0);
  });

  it('keeps the button where a statement is missing', async () => {
    await overview({ year: year({ papers: false, open: [{ kind: 'days', account: A1, from: '2031-03-01', to: '2031-03-31' }] }) });
    expect(within(here()).getByRole('button', { name: 'Add documents' })).toBeInTheDocument();
  });

  it('has one line for each account that waits, with its own count, sum and name, linking to that account', async () => {
    const places = [sum('waiting', 3, '120.00', { id: A1 }), sum('waiting', 2, '30.00', { id: A2 })];
    const open = [{ kind: 'place', place: place('waiting', { id: A1 }) }, { kind: 'place', place: place('waiting', { id: A2 }) }] as OpenRef[];
    const { kept } = await overview({ transactions: LIST, year: year({ places, open, papers: false }) });
    const lines = within(panel('Needs your attention')).getAllByRole('listitem').map((li) => li.querySelector('.need-what')!.textContent);
    expect(lines).toEqual(['Waiting for a statement of Checking 4417: 3 payments, $120.00', 'Waiting for a statement of account ending 8820: 2 payments, $30.00']);
    await userEvent.click(within(panel('Needs your attention')).getAllByRole('button', { name: 'Show the waiting payments' })[1]);
    await flush();
    expect(kept().filter['tx.account']).toBe(A2);
    expect(kept().filter['tx.category']).toBe('place:waiting');
  });
});

describe('the buttons that store', () => {
  const two: OpenRef[] = [
    { kind: 'days', account: A1, from: '2031-03-01', to: '2031-03-31' },
    { kind: 'days', account: A1, from: '2031-05-01', to: '2031-05-31' },
  ];

  it('send one answer for a double click, not one for the next line too', async () => {
    const { calls } = await overview({ year: year({ papers: false, open: two }) }, { no_statement: () => ({ click: 'c', changed: [] }) });
    await userEvent.dblClick(within(panel('Needs your attention')).getAllByRole('button', { name: 'There is none' })[0]);
    await flush();
    expect(sent(calls, 'no_statement')).toHaveLength(1);
  });

  it('ignore a click that meets the next line, which has moved under the pointer', async () => {
    vi.useFakeTimers();
    let left = [...two];
    const { calls } = await overview({}, { year: () => year({ papers: false, open: left }), no_statement: () => ((left = left.slice(1)), { click: 'c', changed: [] }) }, 600);
    await act(async () => void (await vi.advanceTimersByTimeAsync(700)));
    const none = () => within(panel('Needs your attention')).getAllByRole('button', { name: 'There is none' })[0];
    fireEvent.click(none());
    await act(async () => void (await vi.advanceTimersByTimeAsync(100)));
    expect(sent(calls, 'no_statement')).toHaveLength(1);
    expect(within(panel('Needs your attention')).getAllByRole('button', { name: 'There is none' })).toHaveLength(1);
    // The second line now stands under the pointer: it must not take the click meant for the first.
    fireEvent.click(none());
    await act(async () => void (await vi.advanceTimersByTimeAsync(100)));
    expect(sent(calls, 'no_statement')).toHaveLength(1);
    await act(async () => void (await vi.advanceTimersByTimeAsync(700)));
    fireEvent.click(none());
    await act(async () => void (await vi.advanceTimersByTimeAsync(100)));
    expect(sent(calls, 'no_statement')).toHaveLength(2);
  });

  it('say what "closed" does before the click, and in the question about another year', async () => {
    const ends = coverage({ list_ends: [{ code: 'list_ends', account: A1, day: '2031-11-20' }] });
    await overview({ coverage: ends, year: year({ papers: false, open: [] }) }, {
      no_statement: () => ({ code: 'also_changes', seen: 's', changes: [{ year: 2032, place: place('business', { id: SUPPLIES, name: 'Supplies' }), before: { count: 1, amount: '1.00' }, after: { count: 2, amount: '2.00' } }] }),
    });
    expect(within(panel('Needs your attention')).getByText('If the account was closed, HARVEST then asks for no statement after that day, in later years too.')).toBeInTheDocument();
    await press('No, the account was closed');
    expect(screen.getByText(/^Count Checking 4417 as closed from Nov 21, 2031/)).toBeInTheDocument();
    expect(screen.queryByText(/Say there is no statement of/)).not.toBeInTheDocument();
  });

  it('do not offer "No, not in 2031" in a year that is not over', async () => {
    const ends = coverage({ list_ends: [{ code: 'list_ends', account: A1, day: '2031-11-20' }] });
    await overview({ coverage: ends, year: year({ papers: false, open: [{ kind: 'not_over' }] }) });
    expect(within(panel('Needs your attention')).queryByRole('button', { name: 'No, not in 2031' })).not.toBeInTheDocument();
    expect(within(panel('Needs your attention')).getByRole('button', { name: 'No, the account was closed' })).toBeInTheDocument();
  });

  it('leave the focus on what needs him, not on the page', async () => {
    await overview({ year: year({ papers: false, open: two }) }, { no_statement: () => ({ click: 'c', changed: [] }) });
    await userEvent.click(within(panel('Needs your attention')).getAllByRole('button', { name: 'There is none' })[0]);
    await flush();
    expect(document.activeElement).toBe(within(panel('Needs your attention')).getByRole('heading', { name: 'Needs your attention' }));
  });

  it('names what each "Show" shows', async () => {
    const places = [sum('waiting', 3, '120.00'), sum('not_final', 2, '15.00')];
    await overview({ year: year({ places, papers: false, open: [{ kind: 'place', place: place('waiting') }, { kind: 'place', place: place('not_final') }] }) });
    const names = within(panel('Needs your attention')).getAllByRole('button').map((b) => b.textContent);
    expect(names).toEqual(['Show the waiting payments', 'Show the payments not final yet']);
  });
});

describe('the order of the page', () => {
  it('puts what needs him before the figures in the markup, which is the order of Tab in a small window', async () => {
    await overview({ year: year({ papers: false, open: [{ kind: 'days', account: A1, from: '2031-03-01', to: '2031-03-31' }] }) });
    const before = panel('Needs your attention').compareDocumentPosition(panel('Statement coverage'));
    expect(before & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });
});

describe('going on after the question was settled elsewhere', () => {
  it('opens the question that now stands at that place', async () => {
    const groups = ['ALPHA STORE', 'BRAVO STORE', 'CHARLIE STORE'].map((text, i) => shop([pay(`g${i}`, '10.00', text)]));
    await overview({ todo: todo({ groups }), kept: { row: { code: 'shop', first: 'gone' }, filter: { 'row 2031': 'shop gone', 'at 2031': '1' } } });
    await press('Go on where you stopped');
    expect(within(screen.getByRole('complementary', { name: 'Question' })).getByRole('heading', { level: 2 })).toHaveTextContent('BRAVO STORE');
  });
});

/** A row of Documents, as the core lists it. */
const file = (n: number, code: DocumentRow['code'], more: Partial<DocumentRow> = {}): DocumentRow => ({
  id: `urn:harvest:document/${n}`, name: `invented ${n}.pdf`, added: 1_900_000_000, kind: 'application/pdf', code, period: null, lines: 0, account: null, put_back: false, copy: false, ...more,
});
const doc = (n: number) => ({ kind: 'document', document: `urn:harvest:document/${n}` }) as OpenRef;

describe('files that hold a year, and files he left out (F1b)', () => {
  const held = (...open: OpenRef[]) => year({ papers: false, sorted: true, open });

  it('does not say "nothing to do" or offer to add a document for a file that was only kept', async () => {
    await overview({ year: held(doc(1), doc(2)) }, { documents: () => [file(1, 'not_readable'), file(2, 'later', { kind: 'image/jpeg' })] });
    expect(within(here()).getByText('Everything HARVEST could read of 2031 is sorted. 2 files are kept but were not read. If one of them is a statement, its payments are missing here.')).toBeInTheDocument();
    expect(here().textContent).not.toMatch(/No question is left/);
    expect(within(here()).queryByRole('button', { name: 'Add documents' })).not.toBeInTheDocument();
    expect(within(here()).getByRole('button', { name: 'Look at these files' })).toBeInTheDocument();
    expect(asked('2 files were not read. They are kept.')).toBeInTheDocument();
  });

  it('says which files need a step, and that one can be left out', async () => {
    await overview({ year: held(doc(1), doc(2), doc(3)) }, { documents: () => [file(1, 'locked'), file(2, 'statement_not_read'), file(3, 'not_readable')] });
    expect(within(here()).getByText('Everything HARVEST could read of 2031 is sorted. 2 files need a step from you. If you have added a better copy, or do not need a file, leave it out. 1 file is kept but was not read. If it is a statement, its payments are missing here.')).toBeInTheDocument();
  });

  it('puts a question about a file first, and sends him to Documents, not to add one', async () => {
    await overview({ year: held(doc(1), doc(2)) }, { documents: () => [file(1, 'not_proven', { kind: 'text/csv' }), file(2, 'locked')] });
    expect(within(here()).getByText(/^No payment question is left\. 1 file waits for your answer in Documents\. 1 file needs a step/)).toBeInTheDocument();
    expect(within(here()).queryByRole('button', { name: 'Add documents' })).not.toBeInTheDocument();
    await userEvent.click(within(here()).getByRole('button', { name: 'Open Documents' }));
    await flush();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Documents');
  });

  it('names the files that were not read once, before Documents has answered and after, and never again', async () => {
    let answer: (rows: DocumentRow[]) => void = () => {};
    const later = new Promise<DocumentRow[]>((resolve) => (answer = resolve));
    await overview({ year: held(doc(1), doc(2), doc(3)) }, { documents: () => later });
    const lines = () => within(panel('Needs your attention')).queryAllByText(/^A file has not been read yet|files were not read/).map((e) => e.textContent);
    expect(lines()).toEqual(['A file has not been read yet, or could not be.']);
    await act(async () => answer([file(1, 'not_readable'), file(2, 'not_readable'), file(3, 'later', { kind: 'image/jpeg' })]));
    await flush();
    expect(lines()).toEqual(['3 files were not read. They are kept.']);
  });

  it('says nothing about the files until Documents has answered', async () => {
    await overview({ year: held(doc(1)) }, { documents: () => new Promise(() => {}) });
    expect(within(here()).getByText('HARVEST is reading your questions.')).toBeInTheDocument();
    expect(here().textContent).not.toMatch(/kept but|No question is left|Add documents/);
  });

  it('says that the year is not over, and what is left to check, after the sentence about the files', async () => {
    const ends = coverage({ list_ends: [{ code: 'list_ends', account: A1, day: '2031-12-24' }] });
    await overview({ year: held(doc(1), { kind: 'not_over' }), coverage: ends }, { documents: () => [file(1, 'not_readable')] });
    expect(within(here()).getByText('Everything HARVEST could read of 2031 is sorted. 1 file is kept but was not read. If it is a statement, its payments are missing here. 2031 is not over yet. One thing is left to check below.')).toBeInTheDocument();
  });

  it('keeps the button to add a document where a statement is missing, with files beside it', async () => {
    await overview({ year: year({ papers: false, open: [{ kind: 'days', account: A1, from: '2031-03-01', to: '2031-03-31' }, doc(1)] }) }, { documents: () => [file(1, 'not_readable')] });
    expect(within(here()).getByRole('button', { name: 'Add documents' })).toBeInTheDocument();
  });

  it('counts the files in step 1', async () => {
    await overview({ year: held(doc(1)) }, { documents: () => [file(1, 'not_readable')] });
    const step = within(panel('Year-end process')).getByText('Add documents').closest('.step') as HTMLElement;
    expect(within(step).getByText(/· 1 file not read$/)).toBeInTheDocument();
    expect(within(step).getByText('In progress')).toBeInTheDocument();
  });

  it('says in the panel of tax forms what happens to them, and leads to Documents', async () => {
    await overview({ year: year({ papers: true, sorted: true, share: 100 }) });
    const forms = panel('Tax forms and schedules');
    expect(forms).toHaveTextContent('Add your tax forms under Documents. HARVEST keeps them, and your accountant can get them in the packet. Nothing printed on them is in any total.');
    expect(forms).not.toHaveTextContent('Comes with a later update');
    await userEvent.click(within(forms).getByRole('button', { name: 'Open Documents' }));
    await flush();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Documents');
  });

  it('says a year with a file left out is sorted, never that all its statements are here, and says what he left out', async () => {
    const done = year({ sorted: true, papers: true, share: 100 });
    await overview({ year: done }, { documents: () => [file(1, 'out'), file(2, 'out'), file(3, 'out', { replaced: true })] });
    expect(within(here()).getByText('Everything of 2031 is sorted.')).toBeInTheDocument();
    expect(here().textContent).not.toMatch(/All its statements/);
    expect(asked('2 files are left out. Nothing in them is counted.')).toBeInTheDocument();
    await userEvent.click(within(panel('Needs your attention')).getByRole('button', { name: 'Look at them' }));
    await flush();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Documents');
  });

  it('says "all its statements are here" only with no file left out, and not before Documents has answered', async () => {
    await overview({ year: year({ sorted: true, papers: true, share: 100 }) }, { documents: () => [file(3, 'out', { replaced: true })] });
    expect(within(here()).getByText('Everything of 2031 is sorted. All its statements are here.')).toBeInTheDocument();
    expect(within(panel('Needs your attention')).queryByText(/left out/)).not.toBeInTheDocument();
  });

  it('says "a file is left out" in the singular', async () => {
    await overview({ year: year({ sorted: true, papers: true, share: 100 }) }, { documents: () => [file(1, 'out')] });
    expect(asked('1 file is left out. Nothing in it is counted.')).toBeInTheDocument();
  });
});
