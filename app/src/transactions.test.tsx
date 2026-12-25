// W3 task 11: the list of all payments (section 6). Every name and amount is invented.
import { act, fireEvent, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import filing from './contract/filing.json';
import type { Item, PlaceRef, TxView } from './ipc';
import { CODES, TEXT } from './messages';
import { backend, opened, start, type Call } from './testing';

// Detail is task 12: a stand-in shows that the list hands the right payment on, and comes back.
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

const BANK = 'urn:harvest:account/1';
const CARD = 'urn:harvest:account/2';
const SUPPLIES = 'urn:harvest:category/1';
const RENT = 'urn:harvest:category/2';
const NOTES = 'urn:harvest:category/3';
const YEAR = {
  ...filing.year,
  year: 2025,
  accounts: [
    { id: BANK, name: 'Checking 4417', ending: '4417', layout: 'x' },
    { id: CARD, name: 'Card 8820', ending: '8820', layout: 'x' },
  ],
  categories: [
    { id: SUPPLIES, name: 'Supplies', kind: 'expense' },
    { id: RENT, name: 'Rent income', kind: 'income' },
    { id: NOTES, name: 'My notes', kind: 'not_counted' },
  ],
};

type Piece = TxView['pieces'][number];
const place = (kind: PlaceRef['kind'], more: Partial<PlaceRef> = {}): PlaceRef => ({ kind, ...more });
const business = (id: string, name: string) => place('business', { id, name });
const piece = (where: PlaceRef, amount: string, step = 'filed', more: Partial<Piece> = {}): Piece => ({ place: where, amount, step, ...more });
let serial = 0;
const pay = (text: string, date: string, amount: string, pieces: Piece[] | null, more: Partial<TxView> = {}): TxView => ({
  id: `urn:harvest:txn/${++serial}`,
  date,
  amount,
  account: BANK,
  text,
  pieces: pieces ?? [piece(business(SUPPLIES, 'Supplies'), amount)],
  notes: [],
  suggestion: { kind: 'new' },
  offers_always: false,
  ...more,
});

/** Eight payments of every kind that counts, one that waits, one that does not. */
function small(): TxView[] {
  serial = 0;
  return [
    pay('FIELDWAY MARKET', '2025-12-05', '91.37', null),
    pay('FIELDWAY MARKET', '2025-12-15', '20.00', [piece(business(SUPPLIES, 'Supplies'), '20.00', 'always')]),
    pay('STAYFINDER PAYOUT', '2025-03-27', '-2840.00', [piece(business(RENT, 'Rent income'), '-2840.00', 'always')]),
    pay('PAYMENT TO CARD', '2025-02-28', '763.10', [piece(place('moved'), '763.10', 'route', { partner: { id: 'urn:harvest:txn/90', date: '2025-02-28', amount: '-763.10', account: CARD, text: 'PAYMENT RECEIVED' } })]),
    pay('LOWBRIDGE HARDWARE', '2025-01-09', '50.00', [piece(place('held', { why: 'sources_disagree' }), '50.00', 'nothing')], { account: CARD }),
    pay('SUNDAY DINNER', '2025-06-01', '18.00', [piece(place('personal'), '18.00')], { account: CARD }),
    pay('NEW SHOP', '2025-07-07', '33.00', [piece(place('not_filed'), '33.00', 'nothing')], { suggestion: { kind: 'usual', used: 'business', category: SUPPLIES, times: 3 } }),
    pay('FIELDWAY MARKET', '2025-12-20', '-10.00', [piece(business(SUPPLIES, 'Supplies'), '-10.00')]),
  ];
}

const flush = () => act(() => new Promise((done) => setTimeout(done, 0)));
const settle = async () => {
  for (let i = 0; i < 4; i++) await flush();
};
const rail = (name: RegExp) => within(screen.getByRole('navigation', { name: 'Main' })).getByRole('button', { name });
const grid = () => screen.getByRole('grid');
const body = () => within(grid()).getAllByRole('row').slice(1);
const shops = () => body().map((r) => within(r).getByRole('rowheader').textContent!.replace(/\s+/g, ' ').trim());
const row = (shop: string, nth = 0) => within(grid()).getAllByRole('rowheader', { name: new RegExp(shop) })[nth].closest('tr')!;
const cells = (r: HTMLElement) => Array.from(r.children).map((c) => c.textContent!.replace(/\s+/g, ' ').trim());
/** The row the grid calls its own, as a screen reader is told. */
const active = () => document.getElementById(grid().getAttribute('aria-activedescendant') ?? '-') as HTMLElement | null;
const at = () => Number(active()?.getAttribute('aria-rowindex'));
const shown = () => screen.getByText(/^[\d,]+ payments? shown/);
const foot = () => screen.getByText(/^Of the payments shown:/);
const searchBox = () => screen.getByRole('textbox', { name: 'Search' });
const filter = (name: string) => screen.getByRole('combobox', { name });
const calls = (all: Call[], command: string) => all.filter(([c]) => c === command).map(([, args]) => args);

type Setup = { rows?: TxView[]; kept?: object | null; todo?: object; more?: Record<string, (args: Record<string, unknown>) => unknown> };
async function open({ rows = small(), kept = null, todo, more = {} }: Setup = {}) {
  let stored: string | null = kept ? JSON.stringify({ version: 1, year: 2025, ...kept }) : null;
  const all = backend(
    opened({
      remembered: () => stored,
      remember: (args) => ((stored = args.text as string), null),
      years: () => [2025],
      year: () => YEAR,
      transactions: () => rows,
      todo: () => todo ?? { year: 2025, app_names: [], first: [], suggested: [], groups: [], also_changed: [], then: [] },
      ...more,
    }),
  );
  const view = start();
  await settle();
  await userEvent.click(rail(/^Transactions/));
  await settle();
  const saved = async () => {
    await act(async () => void window.dispatchEvent(new Event('blur')));
    return JSON.parse(stored!);
  };
  return { calls: all, view, saved };
}

beforeEach(() => {
  serial = 0;
});
afterEach(() => vi.useRealTimers());

describe('finding a payment he remembers', () => {
  it('lists every payment of the year, newest first, with the count in the heading', async () => {
    await open();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Transactions');
    expect(screen.getByText(TEXT.transactions.about(2025))).toBeInTheDocument();
    expect(screen.getByText('8 payments')).toBeInTheDocument();
    expect(body().map((r) => cells(r)[0])).toEqual(['Dec 20', 'Dec 15', 'Dec 5', 'Jul 7', 'Jun 1', 'Mar 27', 'Feb 28', 'Jan 9']);
  });

  it('finds by shop, says what was searched and how many were found', async () => {
    await open();
    await userEvent.type(searchBox(), 'fieldway');
    expect(shops().map((s) => s.slice(0, 15))).toEqual(['FIELDWAY MARKET', 'FIELDWAY MARKET', 'FIELDWAY MARKET']);
    expect(shown()).toHaveTextContent('3 payments shown for “fieldway”');
    expect(shown().closest('[role="status"]')).not.toBeNull();
  });

  it('finds by amount, with or without the dollar sign, the plus and the commas', async () => {
    await open();
    for (const typed of ['91.37', '$91.37', '+91.37']) {
      await userEvent.clear(searchBox());
      await userEvent.type(searchBox(), typed);
      expect(body()).toHaveLength(1);
    }
    await userEvent.clear(searchBox());
    await userEvent.type(searchBox(), '2,840');
    expect(shops()).toEqual(['STAYFINDER PAYOUT']);
  });

  it('finds by day, and Dec 5 is not Dec 15', async () => {
    await open();
    await userEvent.type(searchBox(), 'dec 5');
    expect(body().map((r) => cells(r)[0])).toEqual(['Dec 5']);
    await userEvent.clear(searchBox());
    await userEvent.type(searchBox(), 'Dec 15');
    expect(body().map((r) => cells(r)[0])).toEqual(['Dec 15']);
  });

  it('wants every word, in the shop, the account or the category', async () => {
    await open();
    await userEvent.type(searchBox(), 'fieldway 91.37');
    expect(body()).toHaveLength(1);
    await userEvent.clear(searchBox());
    await userEvent.type(searchBox(), 'card dinner');
    expect(shops()).toEqual(['SUNDAY DINNER']);
    await userEvent.clear(searchBox());
    await userEvent.type(searchBox(), 'rent income');
    expect(shops()).toEqual(['STAYFINDER PAYOUT']);
  });

  it('says what to do when nothing is found, and clearing brings everything back', async () => {
    await open();
    await userEvent.type(searchBox(), 'zzz');
    expect(screen.getByText(TEXT.transactions.none)).toBeInTheDocument();
    expect(screen.getByText('Nothing found for “zzz”.')).toBeInTheDocument();
    expect(shown()).toHaveTextContent('0 payments shown for “zzz”');
    await userEvent.click(screen.getByRole('button', { name: TEXT.transactions.clear }));
    expect(body()).toHaveLength(8);
    expect(searchBox()).toHaveValue('');
  });

  it('takes the words he typed in the bar at the top', async () => {
    await open();
    await userEvent.type(screen.getByRole('searchbox', { name: 'Search this year’s payments' }), 'lowbridge{Enter}');
    await settle();
    expect(rail(/^Transactions/)).toHaveAttribute('aria-current', 'page');
    expect(searchBox()).toHaveValue('lowbridge');
    expect(shops()).toEqual(['LOWBRIDGE HARDWARE']);
  });
});

describe('the figures under the list', () => {
  it('are out and in apart, for the payments shown, with what is counted', async () => {
    await open();
    expect(shown()).toHaveTextContent('8 payments shown');
    expect(foot()).toHaveTextContent('Of the payments shown: $975.47 out, $2,850.00 in. Counted: $111.37 out, $2,850.00 in.');
  });

  it('follow the search', async () => {
    await open();
    await userEvent.type(searchBox(), 'fieldway');
    expect(foot()).toHaveTextContent('Of the payments shown: $111.37 out, $10.00 in. Counted: $111.37 out, $10.00 in.');
  });

  it('follow the filters, all of them together', async () => {
    await open();
    await userEvent.selectOptions(filter('Type'), 'Money in');
    expect(shops()).toEqual(['FIELDWAY MARKET Refund', 'STAYFINDER PAYOUT']);
    expect(foot()).toHaveTextContent('Of the payments shown: $0.00 out, $2,850.00 in. Counted: $0.00 out, $2,850.00 in.');
    await userEvent.selectOptions(filter('Category'), 'Rent income');
    expect(shops()).toEqual(['STAYFINDER PAYOUT']);
    await userEvent.selectOptions(filter('Account'), 'Card 8820');
    expect(screen.getByText(TEXT.transactions.none)).toBeInTheDocument();
    expect(foot()).toHaveTextContent('Of the payments shown: $0.00 out, $0.00 in. Counted: $0.00 out, $0.00 in.');
    await userEvent.click(screen.getByRole('button', { name: TEXT.transactions.clear }));
    expect(body()).toHaveLength(8);
  });

  it('filter by who filed, and moved money has a type of its own', async () => {
    await open();
    await userEvent.selectOptions(filter('Filed by'), 'Your rule');
    expect(shops()).toEqual(['FIELDWAY MARKET', 'STAYFINDER PAYOUT', 'PAYMENT TO CARD']);
    await userEvent.click(screen.getByRole('button', { name: TEXT.transactions.clear }));
    await userEvent.selectOptions(filter('Type'), 'Moved or counted elsewhere');
    expect(shops()).toEqual(['PAYMENT TO CARD']);
    expect(foot()).toHaveTextContent('Of the payments shown: $763.10 out, $0.00 in. Counted: $0.00 out, $0.00 in.');
  });

  it('filter by Needs review, which holds what is held and what is not filed', async () => {
    await open();
    await userEvent.selectOptions(filter('Category'), 'Needs review');
    expect(shops()).toEqual(['NEW SHOP', 'LOWBRIDGE HARDWARE']);
  });

  it('sum to the cent, whatever the order', async () => {
    const rows = ['0.10', '0.20', '0.30'].map((a) => pay('SHOP', '2025-01-01', a, null));
    await open({ rows });
    expect(foot()).toHaveTextContent('Of the payments shown: $0.60 out, $0.00 in. Counted: $0.60 out, $0.00 in.');
  });
});

describe('sorting', () => {
  it('starts with the date, newest first, and says so', async () => {
    await open();
    expect(screen.getByRole('columnheader', { name: /Date/ })).toHaveAttribute('aria-sort', 'descending');
    await userEvent.click(screen.getByRole('button', { name: 'Sort by Date' }));
    expect(screen.getByRole('columnheader', { name: /Date/ })).toHaveAttribute('aria-sort', 'ascending');
    expect(body().map((r) => cells(r)[0]).slice(0, 2)).toEqual(['Jan 9', 'Feb 28']);
  });

  it('sorts by shop, A to Z', async () => {
    await open();
    await userEvent.click(screen.getByRole('button', { name: 'Sort by Shop or person' }));
    expect(shops().map((s) => s.split(' ')[0])).toEqual(['FIELDWAY', 'FIELDWAY', 'FIELDWAY', 'LOWBRIDGE', 'NEW', 'PAYMENT', 'STAYFINDER', 'SUNDAY']);
  });

  it('sorts the amount by size, money in and out together, biggest first', async () => {
    await open();
    await userEvent.click(screen.getByRole('button', { name: 'Sort by Amount' }));
    expect(shops().map((s) => s.split(' ')[0])).toEqual(['STAYFINDER', 'PAYMENT', 'FIELDWAY', 'LOWBRIDGE', 'NEW', 'FIELDWAY', 'SUNDAY', 'FIELDWAY']);
    expect(screen.getByRole('columnheader', { name: /Amount/ })).toHaveAttribute('aria-sort', 'descending');
  });
});

describe('money in and money out', () => {
  it('cannot be mistaken, also without colour: a plus and the word received', async () => {
    await open();
    const out = cells(row('LOWBRIDGE'));
    const into = row('STAYFINDER');
    expect(out[5]).toBe('$50.00');
    expect(within(into).getAllByText('+$2,840.00')).toHaveLength(2);
    expect(within(into).getAllByText('$2,840.00 received')).toHaveLength(2);
    expect(within(row('LOWBRIDGE')).queryByText(/received/)).not.toBeInTheDocument();
    expect(within(row('LOWBRIDGE')).queryByText(/\+/)).not.toBeInTheDocument();
  });

  it('shows what a refund is, and what moved is not counted', async () => {
    await open();
    expect(within(row('FIELDWAY', 0)).getByText(TEXT.transactions.tags.refund)).toBeInTheDocument();
    expect(within(row('FIELDWAY', 1)).queryByText(TEXT.transactions.tags.refund)).not.toBeInTheDocument();
    expect(within(row('FIELDWAY', 2)).queryByText(TEXT.transactions.tags.refund)).not.toBeInTheDocument();
    expect(cells(row('PAYMENT TO CARD')).slice(3, 7)).toEqual(['Moved between accounts', 'Your rule', '$763.10', '$0.00']);
  });
});

describe('each place and step has its words', () => {
  const sentence = async (view: TxView) => {
    await open({ rows: [view] });
    await userEvent.click(row('X'));
    return screen.getByRole('complementary', { name: 'Payment details' });
  };
  const one = (where: PlaceRef, more: Partial<TxView> = {}, p: Partial<Piece> = {}) =>
    pay('X SHOP', '2025-04-02', '25.00', [piece(where, '25.00', p.step ?? 'filed', p)], more);

  it.each<[string, PlaceRef, Partial<Piece>, Partial<TxView>, string, string, string]>([
    ['business', business(SUPPLIES, 'Supplies'), {}, {}, 'Supplies', '$25.00', 'Filed under Supplies.'],
    ['personal', place('personal'), {}, {}, 'Personal', '$0.00', 'Personal, so it is in no business total.'],
    ['set_aside', place('set_aside'), {}, {}, 'Not counted again', '$0.00', 'You said it is counted elsewhere.'],
    ['moved', place('moved'), {}, {}, 'Moved between accounts', '$0.00', 'The statement says this was moved, not spent.'],
    ['other_books', place('other_books', { name: 'Invented Co' }), {}, {}, 'Another company’s', '$0.00', 'You said this account belongs to Invented Co.'],
    ['not_final', place('not_final'), {}, {}, 'Not final yet', 'Not yet', 'The bank had not finished this payment. It counts when a statement shows it.'],
    ['waiting', place('waiting', { id: CARD, name: 'Card 8820' }), {}, {}, 'Waiting for a statement', 'Not yet', 'This went to Card 8820. HARVEST has no statement of Card 8820 for that day yet.'],
    ['held', place('held'), {}, {}, 'Needs review', 'Not yet', CODES.held],
    ['held, files disagree', place('held', { why: 'sources_disagree' }), {}, {}, 'Needs review', 'Not yet', TEXT.review.twoAmounts],
    ['held, split no longer fits', place('held', { why: 'split_differs' }), {}, {}, 'Needs review', 'Not yet', TEXT.review.splitAgain],
    ['held, another question', place('held', { why: 'not_shown', name: 'Card 8820' }), {}, {}, 'Needs review', 'Not yet', 'The app says this was paid from Card 8820, but the statement of Card 8820 for those days does not show it.'],
    ['not filed', place('not_filed'), { step: 'nothing' }, { suggestion: { kind: 'new' } }, 'Needs review', 'Not yet', TEXT.review.newShop],
    [
      'not filed, sent back',
      place('not_filed'),
      { step: 'filed' },
      { suggestion: { kind: 'usual', used: 'business', category: SUPPLIES, times: 3 } },
      'Needs review',
      'Not yet',
      'You sent it back. You filed this shop under Supplies 3 times, never otherwise.',
    ],
  ])('%s', async (_, where, p, more, category, counted, why) => {
    const view = one(where, more, p);
    const panel = await sentence(view);
    expect(cells(row('X'))[3]).toBe(category);
    expect(cells(row('X'))[6]).toBe(counted);
    expect(within(panel).getByText(why)).toBeInTheDocument();
  });

  it('says where moved money went', async () => {
    const view = one(place('moved'), {}, { partner: { id: 'urn:harvest:txn/90', date: '2025-04-02', amount: '-25.00', account: CARD, text: 'IN' } });
    const panel = await sentence(view);
    expect(within(panel).getByText('Money moved to Card 8820. It was not spent.')).toBeInTheDocument();
  });

  it('links a twin to the payment that counts, and opens its page', async () => {
    const twin = pay('X SHOP', '2025-04-02', '25.00', [
      piece(place('twin'), '25.00', 'pair', { partner: { id: 'urn:harvest:txn/90', date: '2025-04-03', amount: '25.00', account: CARD, text: 'PARTNER SHOP' } }),
    ]);
    const panel = await sentence(twin);
    expect(within(panel).getByText('This is the same payment as Apr 3, PARTNER SHOP, $25.00 on Card 8820. It is counted there, once.')).toBeInTheDocument();
    expect(cells(row('X'))[3]).toBe('Counted on another list');
    expect(cells(row('X'))[4]).toBe('Matched with Card 8820');
    await userEvent.click(within(panel).getByRole('button', { name: TEXT.detail.seePartner }));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Detail of urn:harvest:txn/90 from transactions');
  });

  it.each([
    ['filed', 'You'],
    ['always', 'Your rule'],
    ['route', 'Your rule'],
    ['account', 'Your answer about the account'],
    ['paper', 'The statement'],
    ['learned', 'HARVEST, from history'],
    ['nothing', 'Not filed'],
  ])('says who filed it: %s', async (step, by) => {
    await open({ rows: [pay('X SHOP', '2025-04-02', '25.00', [piece(business(SUPPLIES, 'Supplies'), '25.00', step)])] });
    expect(cells(row('X'))[4]).toBe(by);
  });

  it('lists the pieces of a split, and counts the business ones', async () => {
    const split = pay('X SPLIT', '2025-04-02', '100.00', [
      piece(business(SUPPLIES, 'Supplies'), '60.00'),
      piece(place('personal'), '40.00'),
    ]);
    const panel = await sentence(split);
    expect(cells(row('X'))[3]).toBe('Split');
    expect(cells(row('X'))[6]).toBe('$60.00');
    expect(Array.from(row('X').querySelectorAll('.tag')).map((t) => t.textContent)).toEqual([TEXT.transactions.tags.split]);
    expect(within(panel).getByText('Filed under Supplies. $60.00')).toBeInTheDocument();
    expect(within(panel).getByText('Personal, so it is in no business total. $40.00')).toBeInTheDocument();
  });

  it('tells the notes the core made', async () => {
    const noted = pay('X SHOP', '2025-04-02', '25.00', null, {
      notes: [
        { kind: 'above_limit', rules: ['a'] },
        { kind: 'rule_on_twin', account: CARD },
        { kind: 'card_is_personal', category: SUPPLIES },
        { kind: 'other_party', account: CARD },
        { kind: 'other_party', account: CARD, code: 'other_party_perhaps' },
        { kind: 'rules_differ', rules: ['a', 'b'] },
        { kind: 'a_kind_not_known' },
      ],
    });
    const panel = await sentence(noted);
    for (const text of [
      TEXT.transactions.notes.above_limit,
      TEXT.transactions.notes.rule_on_twin('Card 8820'),
      TEXT.transactions.notes.card_is_personal('Supplies'),
      TEXT.transactions.notes.other_party('Card 8820'),
      'This was perhaps paid to Card 8820. HARVEST is not sure.',
      CODES.rules_differ,
    ]) expect(within(panel).getByText(text)).toBeInTheDocument();
    expect(within(within(panel).getByRole('list', { name: 'Notes' })).getAllByRole('listitem')).toHaveLength(6);
  });
});

describe('the panel', () => {
  it('opens on a click, with the payment, its day and its account, and closes with its button', async () => {
    await open();
    expect(screen.queryByRole('complementary', { name: 'Payment details' })).not.toBeInTheDocument();
    await userEvent.click(row('STAYFINDER'));
    const panel = screen.getByRole('complementary', { name: 'Payment details' });
    expect(within(panel).getByRole('heading', { level: 2 })).toHaveTextContent('STAYFINDER PAYOUT');
    expect(within(panel).getAllByText('+$2,840.00').length).toBeGreaterThan(0);
    expect(within(panel).getByText('Mar 27, 2025')).toBeInTheDocument();
    expect(within(panel).getAllByText('Checking 4417').length).toBeGreaterThan(0);
    expect(row('STAYFINDER')).toHaveAttribute('aria-selected', 'true');
    await userEvent.click(within(panel).getByRole('button', { name: TEXT.review.backToList }));
    expect(screen.queryByRole('complementary', { name: 'Payment details' })).not.toBeInTheDocument();
    expect(grid()).toHaveFocus();
    expect(active()).toBe(row('STAYFINDER'));
  });

  it('opens the payment’s page', async () => {
    await open();
    await userEvent.click(row('STAYFINDER'));
    await userEvent.click(screen.getByRole('button', { name: TEXT.transactions.openDetail }));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Detail of urn:harvest:txn/3 from transactions');
  });

  it('offers Needs review only for what waits there, at its question', async () => {
    const rows = small();
    const held = rows[4];
    const todo = {
      year: 2025, app_names: [], suggested: [], groups: [], also_changed: [], then: [],
      first: [{ code: 'held', charges: [{ id: held.id, date: held.date, amount: held.amount, account: held.account }] } as Item],
    };
    const { saved } = await open({ rows, todo });
    await userEvent.click(row('STAYFINDER'));
    expect(screen.queryByRole('button', { name: TEXT.transactions.openReview })).not.toBeInTheDocument();
    await userEvent.click(row('LOWBRIDGE'));
    await userEvent.click(screen.getByRole('button', { name: TEXT.transactions.openReview }));
    await settle();
    expect(rail(/^Needs review/)).toHaveAttribute('aria-current', 'page');
    const kept = await saved();
    expect(kept.row).toEqual({ code: 'held', first: held.id });
    expect(kept.screen).toBe('review');
  });

  it('opens Needs review without a row where no question holds the payment', async () => {
    const rows = small();
    await open({ rows });
    await userEvent.click(row('NEW SHOP'));
    await userEvent.click(screen.getByRole('button', { name: TEXT.transactions.openReview }));
    await settle();
    expect(rail(/^Needs review/)).toHaveAttribute('aria-current', 'page');
  });

  it.each(['not_filed', 'waiting', 'held'] as const)('offers Needs review for %s', async (kind) => {
    await open({ rows: [pay('X', '2025-04-02', '25.00', [piece(place(kind), '25.00', 'nothing')])] });
    await userEvent.click(row('X'));
    expect(screen.getByRole('button', { name: TEXT.transactions.openReview })).toBeInTheDocument();
  });
});

describe('the keyboard', () => {
  const focus = () => act(() => grid().focus());

  it('is one stop for Tab, and the arrows move through the rows', async () => {
    await open();
    expect(body().filter((r) => r.getAttribute('tabindex') !== null)).toHaveLength(0);
    expect(grid()).toHaveAttribute('tabindex', '0');
    await userEvent.tab();
    await userEvent.tab({ shift: true });
    focus();
    expect(active()).toBe(body()[0]);
    await userEvent.keyboard('{ArrowDown}');
    expect(active()).toBe(body()[1]);
    await userEvent.keyboard('{ArrowDown}{ArrowUp}{ArrowUp}');
    expect(active()).toBe(body()[0]);
    await userEvent.keyboard('{ArrowUp}');
    expect(active()).toBe(body()[0]);
    await userEvent.keyboard('{End}');
    expect(active()).toBe(body().at(-1));
    await userEvent.keyboard('{ArrowDown}');
    expect(active()).toBe(body().at(-1));
    await userEvent.keyboard('{Home}');
    expect(active()).toBe(body()[0]);
    await userEvent.keyboard('{PageDown}');
    expect(active()).toBe(body().at(-1));
    await userEvent.keyboard('{PageUp}');
    expect(active()).toBe(body()[0]);
    expect(grid()).toHaveFocus();
  });

  it('starts on the row he clicked', async () => {
    await open();
    await userEvent.click(row('STAYFINDER'));
    await userEvent.click(screen.getByRole('button', { name: TEXT.review.backToList }));
    await userEvent.keyboard('{ArrowDown}');
    expect(active()).toBe(body()[6]);
  });

  it('opens the panel on Enter and goes to its heading, and Escape goes back to the row', async () => {
    await open();
    focus();
    await userEvent.keyboard('{ArrowDown}{ArrowDown}{Enter}');
    const panel = screen.getByRole('complementary', { name: 'Payment details' });
    expect(within(panel).getByRole('heading', { level: 2 })).toHaveFocus();
    expect(body()[2]).toHaveAttribute('aria-selected', 'true');
    await userEvent.keyboard('{Escape}');
    expect(grid()).toHaveFocus();
    expect(active()).toBe(body()[2]);
  });

  it('opens the panel on Space without taking the focus', async () => {
    await open();
    focus();
    await userEvent.keyboard('{ArrowDown} ');
    expect(screen.getByRole('complementary', { name: 'Payment details' })).toBeInTheDocument();
    expect(grid()).toHaveFocus();
  });

  it('leaves other keys alone', async () => {
    await open();
    focus();
    await userEvent.keyboard('a{Shift>}{ArrowDown}{/Shift}');
    expect(active()).toBe(body()[0]);
  });

  it('moves to the right row when the list changes under it', async () => {
    await open();
    focus();
    await userEvent.keyboard('{End}');
    await userEvent.type(searchBox(), 'fieldway');
    focus();
    expect(body()).toHaveLength(3);
    expect(active()).toBe(body()[0]);
  });
});

describe('twelve thousand payments', () => {
  const VIEW = 700;
  const HEIGHT = 36;
  beforeEach(() => {
    vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(VIEW);
    vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(HEIGHT);
  });
  const many = (n = 12_000) => {
    serial = 0;
    return Array.from({ length: n }, (_, i) => pay(`SHOP ${String(i).padStart(5, '0')}`, `2025-${String((i % 12) + 1).padStart(2, '0')}-${String((i % 28) + 1).padStart(2, '0')}`, `${(i % 90) + 1}.${String(i % 100).padStart(2, '0')}`, null));
  };
  const scroller = () => grid().closest('.rows') as HTMLElement;
  const scrollTo = (top: number) => act(() => void fireEvent.scroll(scroller(), { target: { scrollTop: top } }));
  const indexes = () => body().map((r) => Number(r.getAttribute('aria-rowindex')));

  it('draw only the rows in view, between two spacers, and tell a screen reader how many there are', async () => {
    await open({ rows: many() });
    expect(grid()).toHaveAttribute('aria-rowcount', '12001');
    expect(body().length).toBeLessThan(80);
    expect(indexes()[0]).toBe(2);
    expect(shown()).toHaveTextContent('12,000 payments shown');
    expect(screen.getByText('12,000 payments')).toBeInTheDocument();
    scrollTo(HEIGHT * 6000);
    expect(body().length).toBeLessThan(80);
    const now = indexes();
    expect(now[0]).toBeGreaterThan(5900);
    expect(now[0]).toBeLessThan(6010);
    expect(now.at(-1)).toBeGreaterThan(6000);
    const spacers = grid().querySelectorAll('tr[aria-hidden="true"]');
    expect(spacers).toHaveLength(2);
    const height = (e: Element) => Number((e as HTMLElement).style.height.replace('px', ''));
    expect(height(spacers[0]) + height(spacers[1]) + body().length * HEIGHT).toBe(12_000 * HEIGHT);
  });

  it('keep the row with the focus when it is scrolled away', async () => {
    await open({ rows: many() });
    act(() => grid().focus());
    expect(at()).toBe(2);
    scrollTo(HEIGHT * 8000);
    expect(body().length).toBeLessThan(81);
    expect(grid()).toHaveFocus();
    expect(at()).toBe(2);
    expect(indexes()[0]).toBe(2);
    scrollTo(0);
    expect(grid()).toHaveFocus();
    expect(at()).toBe(2);
    expect(body().length).toBeLessThan(80);
  });

  it('keep a row below, too', async () => {
    await open({ rows: many() });
    act(() => grid().focus());
    await userEvent.keyboard('{End}');
    expect(at()).toBe(12001);
    scrollTo(0);
    expect(at()).toBe(12001);
    expect(indexes().at(-1)).toBe(12001);
    expect(body().length).toBeLessThan(81);
    expect(grid()).toHaveFocus();
  });

  it('reach the last row with End, and the keys keep a row in view', async () => {
    await open({ rows: many() });
    act(() => grid().focus());
    await userEvent.keyboard('{End}');
    expect(at()).toBe(12001);
    expect(scroller().scrollTop).toBeGreaterThan(HEIGHT * 11_900);
    await userEvent.keyboard('{PageUp}');
    expect(at()).toBeLessThan(11_990);
    expect(at()).toBeGreaterThan(11_950);
    expect(indexes()).toContain(at());
    await userEvent.keyboard('{Home}');
    expect(at()).toBe(2);
    expect(scroller().scrollTop).toBe(0);
    await userEvent.keyboard('{PageDown}');
    expect(at()).toBeGreaterThan(10);
    expect(indexes()).toContain(at());
  });

  it('measure the height of a row, so that large text works', async () => {
    vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(72);
    await open({ rows: many() });
    expect(body().length).toBeLessThan(80);
    scrollTo(72 * 6000);
    expect(indexes()[0]).toBeGreaterThan(5900);
    expect(indexes()[0]).toBeLessThan(6010);
  });

  it('settle on the tallest row, so that rows of two heights do not make the window go back and forth', async () => {
    vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockImplementation(function (this: HTMLElement) {
      // A badge makes a row one pixel taller: which row is first in the window changes with every scroll.
      return this.tagName === 'TR' && Number(this.getAttribute('data-id')?.split('/').at(-1)) % 2 ? 37 : 36;
    });
    await open({ rows: many() });
    for (const top of [0, 3700, 7400, 111_000, 200_000]) scrollTo(top);
    expect(body().length).toBeLessThan(80);
    expect(scroller().scrollTop).toBe(200_000);
    expect(indexes()[0]).toBeGreaterThan(5000);
  });

  it('measure again when the window changes', async () => {
    const offset = vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(36);
    await open({ rows: many() });
    offset.mockReturnValue(54);
    act(() => void window.dispatchEvent(new Event('resize')));
    scrollTo(54 * 4000);
    expect(indexes()[0]).toBeGreaterThan(3900);
    expect(indexes()[0]).toBeLessThan(4010);
  });

  it('answer a key in the search with the rows that match', async () => {
    await open({ rows: many() });
    fireEvent.change(searchBox(), { target: { value: 'shop 11999' } });
    expect(shops()).toEqual(['SHOP 11999']);
    expect(shown()).toHaveTextContent('1 payment shown for “shop 11999”');
  });
});

describe('how he left it', () => {
  const FILTERS = { words: 'fieldway', 'tx.type': 'out', 'tx.sort': 'amount', 'tx.dir': 'up' };

  it('is kept: filter, search, sort and the row', async () => {
    const { saved } = await open();
    await userEvent.selectOptions(filter('Type'), 'Money out');
    await userEvent.selectOptions(filter('Account'), 'Checking 4417');
    await userEvent.selectOptions(filter('Category'), 'Supplies');
    await userEvent.selectOptions(filter('Filed by'), 'You');
    await userEvent.type(searchBox(), 'fieldway');
    await userEvent.click(screen.getByRole('button', { name: 'Sort by Amount' }));
    await userEvent.click(screen.getByRole('button', { name: 'Sort by Amount' }));
    await userEvent.click(row('FIELDWAY'));
    const kept = (await saved()).filter;
    expect(kept).toEqual({
      words: 'fieldway', 'tx.type': 'out', 'tx.category': `category:${SUPPLIES}`, 'tx.account': BANK, 'tx.by': 'you', 'tx.sort': 'amount', 'tx.dir': 'up', 'tx.row': 'urn:harvest:txn/1',
    });
  });

  it('is brought back after a restart', async () => {
    await open({ kept: { filter: { ...FILTERS, 'tx.row': 'urn:harvest:txn/2' } } });
    // The screen the kept text names is not the one he opens first.
    expect(searchBox()).toHaveValue('fieldway');
    expect(filter('Type')).toHaveValue('out');
    expect(screen.getByRole('columnheader', { name: /Amount/ })).toHaveAttribute('aria-sort', 'ascending');
    expect(body().map((r) => cells(r)[5])).toEqual(['$20.00', '$91.37']);
    expect(row('FIELDWAY')).toBeInTheDocument();
    expect(screen.getByRole('complementary', { name: 'Payment details' })).toHaveTextContent('Dec 15, 2025');
    expect(row('FIELDWAY', 0)).toHaveAttribute('aria-selected', 'true');
  });

  it('is the same after he comes back from one payment', async () => {
    await open();
    await userEvent.selectOptions(filter('Type'), 'Money out');
    await userEvent.type(searchBox(), 'fieldway');
    await userEvent.click(screen.getByRole('button', { name: 'Sort by Amount' }));
    await userEvent.click(row('FIELDWAY'));
    await userEvent.click(screen.getByRole('button', { name: TEXT.transactions.openDetail }));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Detail of');
    await userEvent.click(screen.getByRole('button', { name: 'Back' }));
    await settle();
    expect(searchBox()).toHaveValue('fieldway');
    expect(filter('Type')).toHaveValue('out');
    expect(screen.getByRole('columnheader', { name: /Amount/ })).toHaveAttribute('aria-sort', 'descending');
    expect(screen.getByRole('complementary', { name: 'Payment details' })).toHaveTextContent('FIELDWAY MARKET');
    expect(body().filter((r) => r.getAttribute('aria-selected') === 'true')).toHaveLength(1);
  });

  it('is the same on another screen and back', async () => {
    await open();
    await userEvent.selectOptions(filter('Type'), 'Money in');
    await userEvent.click(rail(/^Documents/));
    await settle();
    await userEvent.click(rail(/^Transactions/));
    await settle();
    expect(filter('Type')).toHaveValue('in');
    expect(shops()).toHaveLength(2);
  });

  it('puts the list where it was scrolled, also after the width of the rows was measured', async () => {
    vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(40);
    serial = 0;
    const rows = Array.from({ length: 500 }, (_, i) => pay(`SHOP ${i}`, '2025-01-01', '1.00', null));
    await open({ rows, kept: { filter: { 'tx.scroll': '300', 'tx.sort': 'shop', 'tx.dir': 'up' } } });
    const scroller = grid().closest('.rows') as HTMLElement;
    expect(scroller.scrollTop).toBe(300 * 40);
    expect(Number(body()[0].getAttribute('aria-rowindex'))).toBeGreaterThan(270);
  });

  it('keeps how far he scrolled, half a second after he stopped, and when he leaves', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    vi.spyOn(HTMLElement.prototype, 'clientHeight', 'get').mockReturnValue(700);
    vi.spyOn(HTMLElement.prototype, 'offsetHeight', 'get').mockReturnValue(40);
    serial = 0;
    const rows = Array.from({ length: 500 }, (_, i) => pay(`SHOP ${i}`, '2025-01-01', '1.00', null));
    const { saved } = await open({ rows });
    const scroller = grid().closest('.rows') as HTMLElement;
    act(() => void fireEvent.scroll(scroller, { target: { scrollTop: 40 * 120 } }));
    await act(() => vi.advanceTimersByTimeAsync(1500));
    expect((await saved()).filter['tx.scroll']).toBe('120');
    act(() => void fireEvent.scroll(scroller, { target: { scrollTop: 40 * 200 } }));
    await userEvent.click(rail(/^Documents/), { advanceTimers: vi.advanceTimersByTime });
    expect((await saved()).filter['tx.scroll']).toBe('200');
  });

  it('lets a row that is gone go', async () => {
    await open({ kept: { filter: { 'tx.row': 'urn:harvest:txn/999' } } });
    expect(screen.queryByRole('complementary', { name: 'Payment details' })).not.toBeInTheDocument();
  });

  it('ignores what the kept text says in a wrong shape', async () => {
    await open({ kept: { filter: { 'tx.type': 'nonsense', 'tx.sort': 'nonsense', 'tx.dir': 'sideways', 'tx.scroll': 'far', 'tx.category': 'category:nothing' } } });
    expect(filter('Type')).toHaveValue('');
    expect(screen.getByRole('columnheader', { name: /Date/ })).toHaveAttribute('aria-sort', 'descending');
    expect(body()).toHaveLength(8);
  });

  it('can be set from outside, the way Overview will', async () => {
    const { FILTER, filterFor } = await import('./screens/transactions/filters');
    expect(FILTER.category).toBe('tx.category');
    expect(filterFor({ place: 'personal' })).toEqual({ 'tx.category': 'place:personal' });
    expect(filterFor({ category: SUPPLIES })).toEqual({ 'tx.category': `category:${SUPPLIES}` });
    expect(filterFor({ review: true })).toEqual({ 'tx.category': 'review' });
    expect(filterFor({ ownOnly: true })).toEqual({ 'tx.category': 'own_only' });
    await open({ kept: { filter: filterFor({ place: 'personal' }) } });
    expect(shops()).toEqual(['SUNDAY DINNER']);
    await userEvent.selectOptions(filter('Category'), 'Needs review');
    expect(shops()).toEqual(['NEW SHOP', 'LOWBRIDGE HARDWARE']);
  });

  it('finds own categories, which count in no total', async () => {
    const rows = [...small(), pay('MINE', '2025-01-01', '5.00', [piece(business(NOTES, 'My notes'), '5.00')])];
    await open({ rows });
    await userEvent.selectOptions(filter('Category'), 'Only for my own overview');
    expect(shops()).toEqual(['MINE']);
  });

  it('finds split payments', async () => {
    const rows = [...small(), pay('SPLIT ONE', '2025-01-01', '5.00', [piece(business(SUPPLIES, 'Supplies'), '3.00'), piece(place('personal'), '2.00')])];
    await open({ rows });
    await userEvent.selectOptions(filter('Category'), 'Split');
    expect(shops().map((s) => s.slice(0, 9))).toEqual(['SPLIT ONE']);
  });
});

describe('when there is nothing to list', () => {
  it('says so, with the way on, when the year has nothing', async () => {
    await open({ more: { transactions: () => ({ code: 'empty_year' }), years: () => [2024, 2025] } });
    expect(screen.getByText(TEXT.review.empty(2025))).toBeInTheDocument();
    await userEvent.click(screen.getByRole('button', { name: TEXT.review.openYear(2024) }));
    await settle();
    expect((screen.getByRole('combobox', { name: 'Tax year' }) as HTMLSelectElement).value).toBe('2024');
  });

  it('asks him to add statements where no year has anything', async () => {
    const { calls: all } = await open({ more: { transactions: () => ({ code: 'empty_year' }), years: () => [], add_files: () => ({ code: 'started' }) } });
    expect(screen.getByText(TEXT.review.nothingYet)).toBeInTheDocument();
    await userEvent.click(within(screen.getByRole('main')).getByRole('button', { name: TEXT.review.addDocuments }));
    expect(calls(all, 'add_files')).toHaveLength(1);
  });

  it('says the statements show no payments, when a year has none', async () => {
    await open({ rows: [] });
    expect(screen.getByText(TEXT.review.noPayments(2025))).toBeInTheDocument();
    expect(screen.getByText('0 payments')).toBeInTheDocument();
  });

  it('says that it is reading, and shows nothing until the answer is here', async () => {
    let answer: (rows: TxView[]) => void = () => {};
    const waiting = new Promise<TxView[]>((done) => (answer = done));
    await open({ more: { transactions: () => waiting } });
    expect(screen.getByText('HARVEST is reading your payments.')).toBeInTheDocument();
    expect(screen.queryByRole('grid')).not.toBeInTheDocument();
    await act(async () => answer(small()));
    await settle();
    expect(body()).toHaveLength(8);
  });

  it('says that it cannot show the list, and tries again', async () => {
    let fail = true;
    const { calls: all } = await open({ more: { transactions: () => (fail ? { code: 'fault' } : small()) } });
    expect(screen.getByText(TEXT.click.lookFailed)).toBeInTheDocument();
    fail = false;
    await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
    await settle();
    expect(body()).toHaveLength(8);
    expect(calls(all, 'transactions').length).toBeGreaterThan(1);
  });

  it('shows nothing, and no word, while an update is on', async () => {
    await open({ more: { transactions: () => ({ code: 'updating' }) } });
    expect(screen.getByText('HARVEST is reading your payments.')).toBeInTheDocument();
    expect(screen.queryByText(TEXT.click.lookFailed)).not.toBeInTheDocument();
  });
});

describe('the columns', () => {
  it('are as approved, with Account and Filed by to go first in a narrow window', async () => {
    await open();
    expect(within(grid()).getAllByRole('columnheader').map((h) => h.textContent!.replace(/\s+/g, ' ').trim())).toEqual([
      'Date',
      'Shop or person',
      'Account',
      'Category',
      'Filed by',
      'Amount',
      'Counted',
    ]);
    expect(grid().className).toContain('tx-table');
  });

  it('shows the shop or the payee, the card and the state of the payment as tags', async () => {
    const rows = [
      pay('A SHOP', '2025-01-01', '5.00', [piece(place('not_final'), '5.00', 'nothing')], { card: '8820', payee: 'Invented Person' }),
    ];
    await open({ rows });
    const r = row('Invented');
    expect(within(r).getByText('Card 8820')).toBeInTheDocument();
    expect(within(r).getByText('Not final')).toBeInTheDocument();
    expect(cells(r)[2]).toBe('Checking 4417');
  });

  it('names the account, also when the year does not', async () => {
    await open({ more: { year: () => ({ ...YEAR, accounts: [{ id: BANK, name: null, ending: '4417', layout: null }] }) } });
    expect(cells(body()[0])[2]).toBe('account ending 4417');
    expect(cells(row('LOWBRIDGE'))[2]).toBe('Unnamed account');
  });

  it('shows a payment with no name, and shows the day with its year when it is another year', async () => {
    await open({ rows: [pay('', '2024-12-31', '5.00', null)] });
    expect(cells(body()[0]).slice(0, 2)).toEqual(['Dec 31, 2024', 'No name on the statement']);
  });

  it('does not wait for the names of the year', async () => {
    await open({ more: { year: () => ({ code: 'fault' }) } });
    expect(body()).toHaveLength(8);
    expect(cells(row('STAYFINDER'))[3]).toBe('Rent income');
    expect(cells(row('STAYFINDER'))[2]).toBe('Unnamed account');
  });
});
