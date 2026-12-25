// W3 task 12: the page of one payment (section 7). The picture is a stand-in here; the smoke test
// looks at the real canvas. Every name and amount is invented.
import { act, cleanup, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { StrictMode } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import App from './App';
import { StoreWait } from './Click';
import { Clock } from './clock';
import type { DetailView, OnFile, Told1 } from './detailIpc';
import { unsavedScreen, type Filed, type Piece, type PlaceRef, type Shown, type YearView } from './ipc';
import { CODES, TEXT } from './messages';
import { DW } from './screens/detail/words';
import { backend, opened, type Call } from './testing';

vi.mock('./screens/detail/paint', () => ({ paint: vi.fn() }));
const { paint } = await import('./screens/detail/paint');

const BANK = 'urn:harvest:account/1';
const CARD = 'urn:harvest:account/2';
const SUPPLIES = 'urn:harvest:category/1';
const RENT = 'urn:harvest:category/2';
const DOC = 'urn:harvest:document/1';
const OTHER_DOC = 'urn:harvest:document/2';
const SHEET = 'urn:harvest:document/3';
const T1 = 1760000000; // Oct 9, 2025 at 8:53 AM, in UTC
const T2 = 1765000000; // Dec 6, 2025 at 5:46 AM
const T3 = 1765100000; // Dec 7, 2025 at 9:33 AM
const READ = 1770000000; // Feb 2, 2026

const YEAR: YearView = {
  year: 2025, places: [], you_and_business: '0.00', on_the_way: '0.00', open_sum: { count: 0, out: '0.00', into: '0.00' },
  income: '0.00', expenses: '0.00', exported: null, own_only: { count: 0, out: '0.00', into: '0.00' }, share: 40, papers: true, sorted: false, open: [],
  categories: [
    { id: SUPPLIES, name: 'Supplies', kind: 'expense' },
    { id: RENT, name: 'Rent income', kind: 'income' },
  ],
  accounts: [
    { id: BANK, name: 'Checking 4417', ending: '4417', layout: null },
    { id: CARD, name: 'Card 8820', ending: '8820', layout: null },
  ],
};

const business = (id: string, name: string): PlaceRef => ({ kind: 'business', id, name });
const piece = (place: PlaceRef, amount: string, step = 'filed', more: Partial<Piece> = {}): Piece => ({ place, amount, step, ...more });
const LINE: [number, number, number, number] = [7200, 14400, 28800, 18000];
const AMOUNT: [number, number, number, number] = [24000, 14400, 28800, 18000];
const pdf = (more: Partial<OnFile> = {}): OnFile => ({
  document: DOC, name: 'invented statement.pdf', there: true, pages: 3, whole: { page: 2, box: LINE }, amount: '91.37', amount_at: { page: 2, box: AMOUNT },
  date: '2025-12-05', date_at: { page: 2, box: [7200, 14400, 10000, 18000] }, read: READ, ...more,
});
const filed = (answer: string, at: number, more: Partial<Told1> = {}): Told1 => ({ answer, kind: 'filed', at, filed: { used: 'business', category: SUPPLIES }, ...more });

let id = 0;
const view = (more: Partial<DetailView> = {}): DetailView => ({
  id: `urn:harvest:txn/${++id}`, date: '2025-12-05', amount: '91.37', account: BANK, text: 'FIELDWAY MARKET',
  pieces: [piece(business(SUPPLIES, 'Supplies'), '91.37')], notes: [], suggestion: { kind: 'new' }, offers_always: false,
  printed: { amount: '91.37', date: '2025-12-05' }, files: [pdf()], history: [filed('urn:harvest:answer/2', T2, { holds: true })],
  ...more,
});

/** The answer of `page_image`: a white page, packed as the app packs it (one run). */
const bytes = (width = 4, height = 3, pageWidth = 61200, pageHeight = 79200) => {
  const head = new Uint8Array(new Uint32Array([width, height, pageWidth, pageHeight]).buffer);
  const length: number[] = [];
  for (let n = width * height; ; n = Math.floor(n / 128)) {
    length.push(n >= 128 ? (n % 128) | 128 : n);
    if (n < 128) break;
  }
  return btoa(String.fromCharCode(...head, 1, ...length, 255, 255, 255, 255));
};

type Args = Record<string, unknown>;
type Handlers = Record<string, (args: Args) => unknown>;
const stored = (more: object = {}): Filed => ({ click: 'urn:harvest:click/1', changed: [], ...more }) as Filed;
const flush = () => act(() => new Promise((done) => setTimeout(done, 0)));
const settle = async () => {
  for (let i = 0; i < 4; i++) await flush();
};
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);

let calls: Call[];
let open: DetailView;
/** The app on Transactions with `shown` in the list, then the page of `shown`. */
async function page(shown: DetailView = open, more: Handlers = {}, others: DetailView[] = []) {
  const all = [shown, ...others];
  calls = backend(
    opened({
      remembered: () => null,
      remember: () => null,
      years: () => [2025],
      year: () => YEAR,
      todo: () => ({ year: 2025, app_names: [], first: [], suggested: [], groups: [], also_changed: [], then: [] }),
      transactions: () => all,
      detail: (args) => all.find((v) => v.id === args.charge) ?? { code: 'not_there' },
      page_image: () => bytes(),
      file: () => stored(),
      ...more,
    }),
  );
  render(
    <StrictMode>
      <StoreWait.Provider value={0}>
        <Clock.Provider value={() => ({ year: 2026, month: 3, day: 9 })}>
          <App />
        </Clock.Provider>
      </StoreWait.Provider>
    </StrictMode>,
  );
  await settle();
  await userEvent.click(within(screen.getByRole('navigation', { name: 'Main' })).getByRole('button', { name: /^Transactions/ }));
  await settle();
  await userEvent.click(within(screen.getByRole('grid')).getAllByRole('row')[1]);
  await userEvent.click(screen.getByRole('button', { name: TEXT.transactions.openDetail }));
  await settle();
}

const frame = () => document.querySelector('.page-frame') as HTMLElement;
const values = () => screen.getByRole('complementary', { name: 'Recorded values' });
const historyList = () => screen.getByRole('list', { name: TEXT.detail.history });
const mark = (which: 'line' | 'amount') => document.querySelector(`[data-mark="${which}"]`) as HTMLElement | null;
const asked = () => sent(calls, 'page_image').map((a) => [a.page, a.width]);
const dialog = () => screen.getByRole('dialog', { name: 'Change this payment' });
const inDialog = () => within(dialog());
const typeInto = async (name: string, text: string) => {
  const box = inDialog().getByRole('textbox', { name });
  await userEvent.clear(box);
  if (text) await userEvent.type(box, text);
};
const note = () => document.querySelector('.toast') as HTMLElement | null;
const press = async (name: string | RegExp, where: HTMLElement = document.body) => {
  await userEvent.click(within(where).getByRole('button', { name }));
  await flush();
};

const zone = process.env.TZ;
beforeEach(() => {
  process.env.TZ = 'UTC';
  id = 0;
  open = view();
  vi.mocked(paint).mockClear();
  // The frame is 600 wide: jsdom lays nothing out.
  vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockImplementation(function (this: HTMLElement) {
    return this.classList.contains('page-scroll') ? 600 : 0;
  });
});
afterEach(() => {
  process.env.TZ = zone;
  vi.useRealTimers();
  Object.defineProperty(window, 'devicePixelRatio', { value: 1, configurable: true });
});

describe('the value on his own paper', () => {
  it('marks the line and the amount where the core says, and says them for a screen reader', async () => {
    await page();
    // The picture of page 2 was drawn, and the marks are shares of that page.
    expect(paint).toHaveBeenCalledTimes(1);
    expect(mark('line')?.style).toMatchObject({ left: '11.765%', top: '18.182%', width: '35.294%', height: '4.545%' });
    expect(mark('amount')?.style).toMatchObject({ left: '39.216%', width: '7.843%' });
    expect(within(mark('line')!).getByText('This line')).toBeInTheDocument();
    expect(screen.getByText('Page 2: Dec 5, FIELDWAY MARKET, 91.37')).toBeInTheDocument();
    expect(screen.getByRole('img', { name: 'Page 2 of invented statement.pdf' })).toHaveAttribute('aria-describedby');
    expect(screen.getByRole('status', { name: 'Page' })).toHaveTextContent('Page 2 of 3');
    // The marks are laid over the picture, not drawn into it.
    expect(mark('line')?.parentElement).toBe(screen.getByRole('img', { name: /^Page 2/ }).parentElement);
    // The page does not know whether the statement adds up, so it does not say.
    expect(screen.queryByText(/adds up/i)).not.toBeInTheDocument();
    expect(screen.getByText('Read on Feb 2, 2026')).toBeInTheDocument();
  });

  it('marks the amount alone, with its pointer, where the printed line has no box', async () => {
    await page(view({ files: [pdf({ whole: undefined })] }));
    expect(mark('line')).toBeNull();
    expect(within(mark('amount')!).getByText('This line')).toBeInTheDocument();
  });

  it('marks nothing on another page, and leads back to the line', async () => {
    await page();
    await press('Next page');
    expect(screen.getByRole('status', { name: 'Page' })).toHaveTextContent('Page 3 of 3');
    expect(mark('line')).toBeNull();
    expect(mark('amount')).toBeNull();
    expect(screen.getByText('The line is on page 2.')).toBeInTheDocument();
    await press('Go to the line');
    expect(screen.getByRole('status', { name: 'Page' })).toHaveTextContent('Page 2 of 3');
    expect(mark('line')).not.toBeNull();
    expect(screen.queryByText('The line is on page 2.')).not.toBeInTheDocument();
  });

  it('says so, and marks nothing, where no place is known', async () => {
    await page(view({ files: [pdf({ whole: undefined, amount_at: undefined, date_at: undefined })] }));
    expect(screen.getByText('HARVEST does not know where on the statement this payment stands, so nothing is marked.')).toBeInTheDocument();
    expect(mark('line')).toBeNull();
    expect(mark('amount')).toBeNull();
    // It opens at the first page, and the values say the same of themselves.
    expect(screen.getByRole('status', { name: 'Page' })).toHaveTextContent('Page 1 of 3');
    expect(within(values()).getAllByText('The place on the statement is not known.')).toHaveLength(2);
  });

  it('says where each value was read from, and what he changed', async () => {
    await page(
      view({
        amount: '913.70',
        printed: { amount: '91.37', date: '2025-12-05' },
        history: [
          { answer: 'urn:harvest:answer/5', kind: 'amount', at: T3, reason: 'The receipt says 913.70', amount: '913.70', holds: true },
          { answer: 'urn:harvest:answer/4', kind: 'date', at: T2, reason: 'Posted late', date: '2025-12-05', holds: true },
        ],
      }),
    );
    const list = values();
    expect(within(list).getByText('Changed by you on Dec 7, 2025: The receipt says 913.70')).toBeInTheDocument();
    expect(within(list).getByText('Changed by you on Dec 6, 2025: Posted late')).toBeInTheDocument();
    expect(within(list).getByText('Amount on the statement').nextElementSibling).toHaveTextContent('$91.37');
    expect(within(list).getByText('Amount recorded').nextElementSibling).toHaveTextContent('$913.70');
  });

  it('says that the date comes from the page where only the amount was changed', async () => {
    await page(view({ amount: '913.70', history: [{ answer: 'urn:harvest:answer/5', kind: 'amount', at: T3, amount: '913.70', holds: true }] }));
    expect(within(values()).getAllByText('Page 2, line marked')).toHaveLength(1);
    expect(within(values()).getByText('Changed by you on Dec 7, 2025')).toBeInTheDocument();
  });

  it('shows the amount recorded only when it differs from the statement', async () => {
    await page();
    expect(within(values()).queryByText('Amount recorded')).not.toBeInTheDocument();
    expect(within(values()).getAllByText('Page 2, line marked')).toHaveLength(2);
  });

  it('tells of a day that is not printed', async () => {
    await page(view({ printed: { amount: '91.37', date: null }, files: [pdf({ date: undefined, date_at: undefined })] }));
    expect(within(values()).getByText(TEXT.detail.noDay)).toBeInTheDocument();
  });

  it('shows money received with a plus, and says it as received', async () => {
    await page(view({ amount: '-250.00', printed: { amount: '-250.00', date: '2025-12-05' }, files: [pdf({ amount: '-250.00' })], pieces: [piece(business(RENT, 'Rent income'), '-250.00')] }));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('FIELDWAY MARKET, +$250.00');
    expect(screen.getAllByText('$250.00 received').length).toBeGreaterThan(0);
  });

  it('shows a table with its own headings, the row and the cell of the amount', async () => {
    const file = pdf({ document: SHEET, name: 'invented list.csv', pages: undefined, whole: { row: 4, column: 1 }, amount_at: { row: 4, column: 3 }, date_at: undefined });
    await page(view({ files: [file] }), {
      table_rows: () => ({ head: ['Date', 'Shop', 'Amount'], first: 2, rows: [['2025-12-01', 'A', '1.00'], ['2025-12-02', 'B', '2.00'], ['2025-12-05', 'FIELDWAY MARKET', '91.37']] }),
    });
    expect(sent(calls, 'table_rows')).toEqual([{ document: SHEET, row: 4 }]);
    expect(sent(calls, 'page_image')).toEqual([]);
    expect(screen.getByText('Row 4 of invented list.csv')).toBeInTheDocument();
    const table = screen.getByRole('table', { name: 'Row 4 of invented list.csv' });
    expect(within(table).getAllByRole('columnheader').map((h) => h.textContent)).toEqual(['', 'Date', 'Shop', 'Amount']);
    const row = within(table).getByRole('row', { selected: true });
    expect(row).toHaveTextContent('FIELDWAY MARKET');
    expect(within(row).getByRole('cell', { name: '91.37' })).toHaveAttribute('data-mark', 'amount');
    expect(within(table).getAllByRole('row')).toHaveLength(4);
    expect(screen.queryByRole('button', { name: 'Next page' })).not.toBeInTheDocument();
  });

  it('says that the rows cannot be shown, and tries again', async () => {
    let n = 0;
    const file = pdf({ document: SHEET, name: 'invented list.csv', pages: undefined, whole: { row: 4, column: 1 }, amount_at: undefined });
    await page(view({ files: [file] }), { table_rows: () => (++n === 1 ? { code: 'fault' } : { head: ['Date'], first: 4, rows: [['2025-12-05']] }) });
    expect(screen.getByRole('alert')).toHaveTextContent(DW.cannot);
    await press('Try again');
    expect(screen.getByRole('table')).toBeInTheDocument();
  });

  it('says the stored copy is missing, and keeps the values readable', async () => {
    await page(view({ files: [pdf({ there: false })] }));
    expect(screen.getByText(CODES.document_missing)).toBeInTheDocument();
    expect(sent(calls, 'page_image')).toEqual([]);
    expect(within(values()).getByText('Supplies')).toBeInTheDocument();
    expect(within(values()).getByText('Amount on the statement').nextElementSibling).toHaveTextContent('$91.37');
  });

  it('switches between the files that show the payment', async () => {
    await page(view({ files: [pdf(), pdf({ document: OTHER_DOC, name: 'second copy.pdf', pages: 1, whole: { page: 1, box: LINE }, amount_at: { page: 1, box: AMOUNT } })] }));
    expect(screen.getByText('Also on:')).toBeInTheDocument();
    await press('second copy.pdf');
    expect(sent(calls, 'page_image').at(-1)).toMatchObject({ document: OTHER_DOC, page: 1 });
    expect(screen.getByRole('img', { name: 'Page 1 of second copy.pdf' })).toBeInTheDocument();
    expect(screen.getByRole('status', { name: 'Page' })).toHaveTextContent('Page 1 of 1');
    expect(screen.getByRole('button', { name: 'invented statement.pdf' })).toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Next page' })).toBeDisabled();
  });

  it('is asked for the shown width, and 1.5 times that at a pixel ratio of 1.5', async () => {
    Object.defineProperty(window, 'devicePixelRatio', { value: 1.5, configurable: true });
    await page();
    expect(asked()[0]).toEqual([2, 900]);
  });

  it('goes larger and smaller, which asks for another picture and keeps the mark where it was', async () => {
    await page();
    const { left, top, width, height } = mark('line')!.style;
    const place = { left, top, width, height };
    expect(screen.getByRole('button', { name: 'Smaller' })).toBeDisabled();
    await press('Larger');
    expect(asked()).toContainEqual([2, 900]);
    expect(frame().style.width).toBe('150%');
    await press('Larger');
    expect(asked()).toContainEqual([2, 1200]);
    expect(screen.getByRole('button', { name: 'Larger' })).toBeDisabled();
    expect(frame().style.width).toBe('200%');
    // The same shares of the page, so the same place on it, at all three sizes.
    for (const key of ['left', 'top', 'width', 'height'] as const) expect(mark('line')!.style[key]).toBe(place[key]);
    await press('Smaller');
    await press('Smaller');
    expect(frame().style.width).toBe('100%');
  });

  it('turns many pages, and keeps only the last three pictures', async () => {
    await page(view({ files: [pdf({ pages: 40 })] }));
    // Page 2 is shown and page 3 is asked for ahead.
    expect(asked()).toEqual([[2, 600], [3, 600]]);
    await press('Next page');
    await press('Next page');
    expect(screen.getByRole('status', { name: 'Page' })).toHaveTextContent('Page 4 of 40');
    // 2, 3, 4 and 5 were drawn: page 2 has gone out, page 3 has not.
    const before = asked().length;
    await press('Previous page');
    expect(asked().length).toBe(before);
    await press('Previous page');
    expect(asked().length).toBe(before + 1);
    expect(asked().at(-1)).toEqual([2, 600]);
    for (let i = 0; i < 37; i++) await press('Next page');
    expect(screen.getByRole('status', { name: 'Page' })).toHaveTextContent('Page 39 of 40');
    await press('Next page');
    expect(screen.getByRole('button', { name: 'Next page' })).toBeDisabled();
    await press('Previous page');
    expect(screen.getByRole('button', { name: 'Next page' })).toBeEnabled();
  });

  it('keeps the frame as it was while the next page comes, so that nothing jumps', async () => {
    const release: (() => void)[] = [];
    let n = 0;
    await page(view(), { page_image: () => (++n === 1 ? bytes() : new Promise((done) => release.push(() => done(bytes())))) });
    const shape = frame().style.getPropertyValue('--aspect');
    const width = frame().style.width;
    await press('Next page');
    // Page 3 is still on its way: its canvas is not shown, and the frame has not moved.
    const picture = () => screen.getByLabelText('Page 3 of invented statement.pdf');
    expect(picture()).toHaveStyle({ visibility: 'hidden' });
    expect(frame().style.getPropertyValue('--aspect')).toBe(shape);
    expect(frame().style.width).toBe(width);
    expect(mark('line')).toBeNull();
    release.forEach((go) => go());
    await settle();
    expect(picture()).toHaveStyle({ visibility: 'visible' });
    expect(frame().style.getPropertyValue('--aspect')).toBe(shape);
  });

  it('says after a second that the page is coming, and not before', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    let release: () => void = () => {};
    const begun = Date.now();
    await page(view(), { page_image: () => new Promise((done) => (release = () => done(bytes()))) });
    // The clock runs on while the page opens: the waits below are counted from where it stands.
    const late = Date.now() - begun;
    expect(screen.queryByText(TEXT.detail.comes)).not.toBeInTheDocument();
    await act(async () => void vi.advanceTimersByTime(1000 - late - 50));
    expect(screen.queryByText(TEXT.detail.comes)).not.toBeInTheDocument();
    await act(async () => void vi.advanceTimersByTime(late + 100));
    expect(screen.getByText(TEXT.detail.comes)).toBeInTheDocument();
    release();
    await settle();
    expect(screen.queryByText(TEXT.detail.comes)).not.toBeInTheDocument();
  });

  it('says that the page cannot be shown, and asks again on Try again', async () => {
    let n = 0;
    await page(view(), { page_image: () => (++n === 1 ? { code: 'fault' } : bytes()) });
    expect(screen.getByRole('alert')).toHaveTextContent('HARVEST cannot show this page right now.');
    await press('Try again');
    expect(screen.queryByRole('alert')).not.toBeInTheDocument();
    expect(paint).toHaveBeenCalled();
  });

  it('gives no menu and no way to drag the page out', async () => {
    await page();
    const menu = fireEvent.contextMenu(frame());
    expect(menu).toBe(false);
    expect(fireEvent.dragStart(frame())).toBe(false);
    expect(screen.getByRole('img', { name: /^Page 2/ })).toHaveAttribute('draggable', 'false');
  });
});

describe('what the page says before it is left', () => {
  it('names the payment, and goes back to where it came from', async () => {
    await page();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('FIELDWAY MARKET, $91.37');
    expect(screen.getByRole('heading', { level: 1 })).toHaveFocus();
    expect(screen.getByText('Dec 5, 2025, Checking 4417')).toBeInTheDocument();
    await press('Back to Transactions');
    const grid = screen.getByRole('grid');
    // The list is as he left it: the same row is chosen, and the panel is open.
    expect(within(grid).getAllByRole('row', { selected: true })).toHaveLength(1);
    expect(screen.getByRole('complementary', { name: 'Payment details' })).toBeInTheDocument();
  });

  it('says what it is told when the payment is gone, and offers the way back', async () => {
    await page(open, { detail: () => ({ code: 'not_there' }) });
    expect(screen.getByText('This payment is no longer in your records.')).toBeInTheDocument();
    await press('Back to Transactions');
    expect(screen.getByRole('grid')).toBeInTheDocument();
  });

  it('says that it cannot show the payment now, and reads it again on Try again', async () => {
    let fails = true;
    await page(open, { detail: () => (fails ? { code: 'fault' } : open) });
    expect(screen.getByRole('alert')).toHaveTextContent(DW.cannot);
    fails = false;
    await press('Try again');
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('FIELDWAY MARKET');
  });

  it('says where it stands, who filed it and why, with the way to the rule', async () => {
    await page(view({ pieces: [piece(business(SUPPLIES, 'Supplies'), '91.37', 'always')], notes: [{ kind: 'above_limit' }] }));
    const list = values();
    expect(within(list).getByText('Filed under Supplies.')).toBeInTheDocument();
    expect(within(list).getByText('Your rule')).toBeInTheDocument();
    expect(within(list).getByText(TEXT.detail.decided.always)).toBeInTheDocument();
    expect(within(list).getByText(TEXT.transactions.notes.above_limit)).toBeInTheDocument();
    await press(TEXT.detail.seeRule, list);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Settings');
  });

  it('leads to the other payment of a pair', async () => {
    const partner: Shown = { id: 'urn:harvest:txn/90', date: '2025-12-05', amount: '-91.37', account: CARD, text: 'PAYMENT RECEIVED' };
    const other = view({ id: 'urn:harvest:txn/90', text: 'PAYMENT RECEIVED', account: CARD, amount: '-91.37', printed: { amount: '-91.37', date: '2025-12-05' } });
    await page(view({ pieces: [piece({ kind: 'twin' }, '91.37', 'pair', { partner })] }), {}, [other]);
    await press(TEXT.detail.seePartner, values());
    await settle();
    expect(sent(calls, 'detail').at(-1)).toEqual({ charge: 'urn:harvest:txn/90' });
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('PAYMENT RECEIVED, +$91.37');
  });

  it('sends the payment back to Needs review, and says that rules leave it alone', async () => {
    await page();
    await press('Send to Needs review');
    expect(sent(calls, 'file')).toMatchObject([{ charges: [open.id], used: { used: 'review' }, on: { year: 2025 } }]);
    expect(note()).toHaveTextContent(TEXT.detail.sentBack);
  });
});

describe('mending a value', () => {
  const change = async () => press('Change');

  it('shows what it was, what it will be and what it is before anything is stored', async () => {
    await page();
    await change();
    expect(dialog()).toHaveTextContent('FIELDWAY MARKET, Dec 5, 2025. The statement says $91.37.');
    expect((inDialog().getByRole('textbox', { name: 'Amount' }) as HTMLInputElement).value).toBe('91.37');
    expect(inDialog().getByLabelText('Day')).toHaveValue('2025-12-05');
    expect(screen.queryByRole('region', { name: 'What changes' })).not.toBeInTheDocument();
    await typeInto('Amount', '913.70');
    const changes = within(screen.getByRole('region', { name: 'What changes' }));
    expect(changes.getByText('Amount: was $91.37, will be $913.70')).toBeInTheDocument();
    expect(changes.getByText('Counted under Supplies: was $91.37, will be $913.70')).toBeInTheDocument();
    expect(dialog()).toHaveTextContent('The statement says $91.37. You are recording $913.70.');
    expect(inDialog().getByText('The value on the statement is kept beside it.')).toBeInTheDocument();
    expect(sent(calls, 'correct')).toEqual([]);
  });

  it('stores an amount with its reason as one correction', async () => {
    await page(open, { correct: () => stored() });
    await change();
    await typeInto('Amount', '$1,913.70');
    expect(inDialog().getByRole('button', { name: 'Save' })).toBeDisabled();
    expect(inDialog().getByText('Say why, in a few words.')).toBeInTheDocument();
    await typeInto(TEXT.detail.reason, 'The receipt says so');
    await press('Save', dialog());
    expect(sent(calls, 'correct')).toEqual([{ charge: open.id, amount: '1913.70', reason: 'The receipt says so', on: { year: 2025 } }]);
    expect(sent(calls, 'file')).toEqual([]);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(note()).toHaveTextContent('Changed: FIELDWAY MARKET, $1,913.70.');
  });

  it('stores a day with the amount in the same click', async () => {
    await page(open, { correct: () => stored() });
    await change();
    await typeInto('Amount', '100');
    fireEvent.change(inDialog().getByLabelText('Day'), { target: { value: '2025-12-06' } });
    await typeInto(TEXT.detail.reason, 'Posted late');
    expect(within(screen.getByRole('region', { name: 'What changes' })).getByText('Day: was Dec 5, 2025, will be Dec 6, 2025')).toBeInTheDocument();
    await press('Save', dialog());
    expect(sent(calls, 'correct')).toEqual([{ charge: open.id, amount: '100.00', date: '2025-12-06', reason: 'Posted late', on: { year: 2025 } }]);
  });

  it('files a category alone without a reason', async () => {
    await page();
    await change();
    await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'File under' }), 'Rent income');
    expect(inDialog().queryByText('Say why, in a few words.')).not.toBeInTheDocument();
    expect(within(screen.getByRole('region', { name: 'What changes' })).getByText('Category: was Supplies, will be Rent income')).toBeInTheDocument();
    await press('Save', dialog());
    expect(sent(calls, 'correct')).toEqual([]);
    expect(sent(calls, 'file')).toMatchObject([{ charges: [open.id], used: { used: 'business', category: RENT }, on: { year: 2025 } }]);
  });

  it('saves a change of both kinds as two steps, each with its own click', async () => {
    let n = 0;
    await page(open, { correct: () => stored({ click: 'urn:harvest:click/7' }), file: () => stored({ click: `urn:harvest:click/${++n + 7}` }) });
    await change();
    await typeInto('Amount', '100');
    await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'File under' }), 'Rent income');
    await typeInto(TEXT.detail.reason, 'Receipt');
    expect(dialog()).toHaveTextContent('This is saved as two steps');
    await press('Save', dialog());
    expect(calls.map(([c]) => c).filter((c) => c === 'correct' || c === 'file')).toEqual(['correct', 'file']);
    // Both clicks are his last answers, each to be undone alone.
    expect(sent(calls, 'file')[0]).toMatchObject({ used: { used: 'business', category: RENT } });
  });

  it('does not store what is not changed', async () => {
    await page();
    await change();
    expect(inDialog().getByRole('button', { name: 'Save' })).toBeDisabled();
    expect(inDialog().getByText('Change something first.')).toBeInTheDocument();
  });

  it('refuses an amount that is not an amount, and one with a sign', async () => {
    await page();
    await change();
    for (const bad of ['abc', '-5', '+5', '1.234', '']) {
      await typeInto('Amount', bad);
      expect(inDialog().getByRole('button', { name: 'Save' })).toBeDisabled();
    }
    await typeInto('Amount', '-5');
    expect(inDialog().getByText('Type the amount without a sign. A sign is asked about below.')).toBeInTheDocument();
  });

  it('keeps what was typed, with the words, when the amount is zero or the day cannot be', async () => {
    let code = 'zero_amount';
    await page(open, { correct: () => ({ code }) });
    await change();
    await typeInto('Amount', '0');
    await typeInto(TEXT.detail.reason, 'Oops');
    await press('Save', dialog());
    expect(inDialog().getByRole('alert')).toHaveTextContent(CODES.zero_amount);
    expect(inDialog().getByRole('textbox', { name: 'Amount' })).toHaveValue('0');
    code = 'day_not_possible';
    await typeInto('Amount', '5');
    await press('Save', dialog());
    expect(inDialog().getByRole('alert')).toHaveTextContent(CODES.day_not_possible);
    expect(inDialog().getByRole('textbox', { name: TEXT.detail.reason })).toHaveValue('Oops');
  });

  describe('turning money paid into money received', () => {
    const turn = async () => userEvent.click(inDialog().getByRole('button', { name: 'This was money I received' }));

    it('asks first in plain words, and sends nothing before the answer', async () => {
      await page(open, { correct: () => stored() });
      await change();
      await typeInto('Amount', '91.37');
      await typeInto(TEXT.detail.reason, 'It was a refund');
      await turn();
      expect(inDialog().getByText('This was money you paid. Make it money you received?')).toBeInTheDocument();
      expect(inDialog().getByRole('button', { name: 'Save' })).toBeDisabled();
      expect(sent(calls, 'correct')).toEqual([]);
      await userEvent.click(inDialog().getByRole('button', { name: 'Yes, make it money you received' }));
      expect(inDialog().getByText('It will be recorded as money you received.')).toBeInTheDocument();
      expect(within(screen.getByRole('region', { name: 'What changes' })).getByText('Direction: was money paid, will be money received')).toBeInTheDocument();
      await press('Save', dialog());
      expect(sent(calls, 'correct')).toEqual([{ charge: open.id, amount: '-91.37', reason: 'It was a refund', turned: true, on: { year: 2025 } }]);
    });

    it('keeps the focus in the dialog while the question comes and goes, so that Escape still closes it', async () => {
      await page();
      await change();
      await turn();
      expect(inDialog().getByRole('button', { name: 'Yes, make it money you received' })).toHaveFocus();
      await userEvent.click(inDialog().getByRole('button', { name: 'Yes, make it money you received' }));
      expect(inDialog().getByRole('button', { name: 'Keep it as money I paid' })).toHaveFocus();
      await userEvent.click(inDialog().getByRole('button', { name: 'Keep it as money I paid' }));
      expect(inDialog().getByRole('button', { name: 'This was money I received' })).toHaveFocus();
      await turn();
      await userEvent.keyboard('{Escape}');
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    });

    it('leaves it as it was on No', async () => {
      await page(open, { correct: () => stored() });
      await change();
      await typeInto('Amount', '95');
      await typeInto(TEXT.detail.reason, 'Typo');
      await turn();
      await userEvent.click(inDialog().getByRole('button', { name: 'No, keep it as money I paid' }));
      expect(inDialog().queryByText('This was money you paid. Make it money you received?')).not.toBeInTheDocument();
      await press('Save', dialog());
      expect(sent(calls, 'correct')).toEqual([{ charge: open.id, amount: '95.00', reason: 'Typo', on: { year: 2025 } }]);
    });

    it('asks the other way round for money that was received, and takes the question back', async () => {
      const received = view({ amount: '-250.00', printed: { amount: '-250.00', date: '2025-12-05' }, pieces: [piece(business(RENT, 'Rent income'), '-250.00')] });
      await page(received, { correct: () => stored() });
      await change();
      expect((inDialog().getByRole('textbox', { name: 'Amount' }) as HTMLInputElement).value).toBe('250.00');
      await userEvent.click(inDialog().getByRole('button', { name: 'This was money I paid' }));
      expect(inDialog().getByText('This was money you received. Make it money you paid?')).toBeInTheDocument();
      await userEvent.click(inDialog().getByRole('button', { name: 'Yes, make it money you paid' }));
      await userEvent.click(inDialog().getByRole('button', { name: 'Keep it as money I received' }));
      expect(inDialog().queryByText('It will be recorded as money you paid.')).not.toBeInTheDocument();
      expect(inDialog().getByRole('button', { name: 'Save' })).toBeDisabled();
    });

    it('is also asked after the core has refused a turned sign', async () => {
      await page(open, { correct: () => ({ code: 'turned' }) });
      await change();
      await typeInto('Amount', '95');
      await typeInto(TEXT.detail.reason, 'Typo');
      await press('Save', dialog());
      expect(inDialog().getByRole('alert')).toHaveTextContent(CODES.turned);
      expect(inDialog().getByText('This was money you paid. Make it money you received?')).toBeInTheDocument();
    });
  });

  describe('where the money is counted at another row', () => {
    it('says so and leads to the row that counts', async () => {
      const counts = view({ id: 'urn:harvest:txn/77', text: 'FIELDWAY MARKET (LIST)', account: CARD });
      await page(open, { correct: () => ({ code: 'counted_elsewhere', charge: 'urn:harvest:txn/77' }) }, [counts]);
      await change();
      await typeInto('Amount', '95');
      await typeInto(TEXT.detail.reason, 'Typo');
      await press('Save', dialog());
      expect(inDialog().getByRole('alert')).toHaveTextContent(CODES.counted_elsewhere);
      await press('Go to the row that counts', dialog());
      await settle();
      expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
      expect(sent(calls, 'detail').at(-1)).toEqual({ charge: 'urn:harvest:txn/77' });
      expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('FIELDWAY MARKET (LIST), $91.37');
    });

    it('offers no way where the core names no row', async () => {
      await page(open, { correct: () => ({ code: 'counted_elsewhere' }) });
      await change();
      await typeInto('Amount', '95');
      await typeInto(TEXT.detail.reason, 'Typo');
      await press('Save', dialog());
      expect(inDialog().getByRole('alert')).toHaveTextContent(CODES.counted_elsewhere);
      expect(inDialog().queryByRole('button', { name: 'Go to the row that counts' })).not.toBeInTheDocument();
    });
  });

  it('asks first about a year he has worked on, and goes on only when he says Yes', async () => {
    const changes = [{ year: 2024, place: business(SUPPLIES, 'Supplies'), before: { count: 3, amount: '1210.00' }, after: { count: 4, amount: '1250.00' } }];
    await page(open, { correct: (a) => (a.seen ? stored({ changed: changes }) : { code: 'also_changes', changes, seen: 'abc' }) });
    await change();
    fireEvent.change(inDialog().getByLabelText('Day'), { target: { value: '2024-12-31' } });
    await typeInto(TEXT.detail.reason, 'It was the year before');
    await press('Save', dialog());
    expect(screen.getByRole('heading', { name: 'This also changes 2024, which you have worked on' })).toBeInTheDocument();
    expect(screen.getByText('2024: Supplies was $1,210.00, will be $1,250.00.')).toBeInTheDocument();
    await press('Yes, change 2024 too');
    expect(sent(calls, 'correct').at(-1)).toMatchObject({ date: '2024-12-31', on: { year: 2025, seen: 'abc' } });
  });

  it('keeps the draft when it is closed, and registers the unfinished screen', async () => {
    await page();
    await change();
    await typeInto('Amount', '77');
    expect(unsavedScreen()).toBe(TEXT.screens.transactions);
    await press('Cancel', dialog());
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(unsavedScreen()).toBe(TEXT.screens.transactions);
    await change();
    expect(inDialog().getByRole('textbox', { name: 'Amount' })).toHaveValue('77');
  });

  it('closes the dialog on Escape and gives the focus back to the button that opened it', async () => {
    await page();
    await change();
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: 'Change' })).toHaveFocus();
  });

  it('keeps focus inside the dialog', async () => {
    await page();
    await change();
    const last = inDialog().getByRole('button', { name: 'Save' });
    const cancel = inDialog().getByRole('button', { name: 'Cancel' });
    cancel.focus();
    await userEvent.tab();
    expect(dialog().contains(document.activeElement)).toBe(true);
    await userEvent.tab({ shift: true });
    expect(dialog().contains(document.activeElement)).toBe(true);
    expect(last).toBeDisabled();
  });

  it('adds a category from the list and chooses it', async () => {
    let known = YEAR;
    await page(open, { year: () => known, category: () => ((known = { ...YEAR, categories: [...YEAR.categories, { id: 'urn:harvest:category/9', name: 'Postage', kind: 'expense' }] }), stored({ id: 'urn:harvest:category/9' })) });
    await change();
    await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'File under' }), 'Add a category');
    await userEvent.type(inDialog().getByRole('textbox', { name: 'Name' }), 'Postage');
    await userEvent.click(inDialog().getByRole('radio', { name: 'A cost' }));
    await userEvent.click(inDialog().getByRole('button', { name: 'Add' }));
    await settle();
    expect(sent(calls, 'category')).toEqual([{ name: 'Postage', kind: 'expense', on: { year: 2025 } }]);
    expect(inDialog().getByRole('combobox', { name: 'File under' })).toHaveValue('cat:urn:harvest:category/9');
  });
});

describe('a split', () => {
  const split = () => screen.getByRole('dialog', { name: 'Split between business and personal' });

  it('is sent with the name of a check, and says what became of it', async () => {
    const check = view({ payee: 'INVENTED PAYEE' });
    await page(check, { split: () => stored() });
    await press('Split', values());
    await userEvent.type(within(split()).getByRole('textbox', { name: TEXT.review.why }), 'Half of it was private');
    await press('Save split', split());
    expect(sent(calls, 'split')).toEqual([
      { charges: [check.id], split: { percent: { percent: 5000, category: SUPPLIES } }, reason: 'Half of it was private', payee: 'INVENTED PAYEE', on: { year: 2025 } },
    ]);
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('asks for the name where the core says it needs one', async () => {
    let said = false;
    await page(open, { split: (a) => (a.payee ? stored() : ((said = true), { code: 'payee' })) });
    await press('Split', values());
    await userEvent.type(within(split()).getByRole('textbox', { name: TEXT.review.why }), 'Half');
    await press('Save split', split());
    expect(said).toBe(true);
    await userEvent.type(within(split()).getByRole('textbox', { name: TEXT.review.payeeField }), 'INVENTED NAME');
    await press('Save split', split());
    expect(sent(calls, 'split').at(-1)).toMatchObject({ payee: 'INVENTED NAME' });
  });

  it('says that it is a split, and splits again with its own parts', async () => {
    const parts = filed('urn:harvest:answer/6', T2, { holds: true, filed: { used: 'split', parts: [{ used: 'business', category: SUPPLIES, amount: '50.00' }, { used: 'personal', amount: '41.37' }] } });
    await page(view({ history: [parts], pieces: [piece(business(SUPPLIES, 'Supplies'), '50.00'), piece({ kind: 'personal' }, '41.37')] }));
    expect(within(historyList()).getByText('Split: Supplies $50.00, Personal $41.37')).toBeInTheDocument();
    expect(within(values()).getByRole('button', { name: 'Change the split' })).toBeInTheDocument();
  });
});

describe('the history', () => {
  const diary = () => [
    filed('urn:harvest:answer/3', T3, { holds: true, reason: 'It was supplies', filed: { used: 'business', category: SUPPLIES } }),
    { answer: 'urn:harvest:answer/2', kind: 'filed', at: T2, filed: { used: 'personal' } } as Told1,
    { answer: 'urn:harvest:answer/1', kind: 'not_same', at: T1, gone: T2, other: { id: 'urn:harvest:txn/50', date: '2025-12-04', amount: '91.37', account: BANK, text: 'OTHER SHOP' } } as Told1,
  ];

  it('reads like a diary: what, when, what holds now and what was taken back', async () => {
    await page(view({ history: diary() }));
    const items = within(historyList()).getAllByRole('listitem');
    expect(items[0]).toHaveTextContent('Filed under Supplies');
    expect(items[0]).toHaveTextContent('Dec 7, 2025 at 9:33 AM');
    expect(items[0]).toHaveTextContent('It was supplies');
    expect(items[0]).toHaveTextContent('Counts now');
    expect(items[1]).toHaveTextContent('Filed as Personal');
    expect(items[1]).not.toHaveTextContent('Counts now');
    expect(items[2]).toHaveTextContent('Not the same as Dec 4, 2025, OTHER SHOP, $91.37');
    expect(items[2]).toHaveTextContent('Taken back on Dec 6, 2025');
    expect(within(items[2]).queryByRole('button', { name: /Undo/ })).not.toBeInTheDocument();
    // The line of how it was read is the last of all.
    expect(items.at(-1)).toHaveTextContent('Read from invented statement.pdf, page 2, on Feb 2, 2026');
  });

  it('tells of a step taken back with no day stored', async () => {
    await page(view({ history: [{ answer: 'urn:harvest:answer/1', kind: 'not_same', at: T1, gone: null } as Told1] }));
    const item = within(historyList()).getAllByRole('listitem')[0];
    expect(item).toHaveTextContent('Taken back');
    expect(item).not.toHaveTextContent('Taken back on');
  });

  it('puts an Undo beside each step in force, which takes back that answer alone', async () => {
    await page(view({ history: diary() }), { take_back: () => stored() });
    const items = () => within(historyList()).getAllByRole('listitem');
    expect(within(items()[0]).getByRole('button', { name: 'Undo: Filed under Supplies' })).toBeInTheDocument();
    // An answer that was replaced does not count: it says so and has no Undo.
    expect(items()[1]).toHaveTextContent('No longer counts');
    expect(within(items()[1]).queryByRole('button', { name: /^Undo/ })).not.toBeInTheDocument();
    await press('Undo: Filed under Supplies', items()[0]);
    expect(sent(calls, 'take_back')).toEqual([{ answers: ['urn:harvest:answer/3'], on: { year: 2025 } }]);
    expect(note()).toHaveTextContent('Undone for this payment only. Your earlier answer counts again: Personal.');
  });

  it('does not say an earlier answer counts where there is none', async () => {
    await page(view({ history: [filed('urn:harvest:answer/3', T3, { holds: true })] }), { take_back: () => stored() });
    await press('Undo: Filed under Supplies', historyList());
    expect(note()).toHaveTextContent('Undone for this payment only.');
    expect(note()).not.toHaveTextContent('counts again');
  });

  it('is read again after an Undo, so that the answer shows as taken back', async () => {
    const answers = [filed('urn:harvest:answer/3', T3, { holds: true })];
    let now = view({ history: answers });
    await page(now, { detail: () => now, take_back: () => ((now = { ...now, history: [{ ...answers[0], holds: undefined, gone: T3 }] }), stored()) });
    await press('Undo: Filed under Supplies', historyList());
    await settle();
    expect(within(historyList()).getAllByRole('listitem')[0]).toHaveTextContent('Taken back on Dec 7, 2025');
  });

  it('says that a rule holds and leads to Settings, since undoing it changes more than this payment', async () => {
    await page(view({ pieces: [piece(business(SUPPLIES, 'Supplies'), '91.37', 'always')], history: [] }));
    const list = historyList();
    expect(within(list).getByText(TEXT.detail.decided.always)).toBeInTheDocument();
    expect(within(list).queryByRole('button', { name: /^Undo/ })).not.toBeInTheDocument();
    await press(TEXT.detail.openSettings, list);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Settings');
  });

  it('says that an answer about the account holds, with the way to Settings', async () => {
    await page(view({ pieces: [piece({ kind: 'personal' }, '91.37', 'account')], history: [] }));
    expect(within(historyList()).getByText(TEXT.detail.decided.account)).toBeInTheDocument();
    expect(within(historyList()).getByRole('button', { name: TEXT.detail.openSettings })).toBeInTheDocument();
  });

  it('words every kind of answer', async () => {
    const other = { id: 'urn:harvest:txn/50', date: '2025-12-04', amount: '91.37', account: BANK, text: 'OTHER SHOP' };
    await page(
      view({
        history: [
          { answer: 'a/9', kind: 'filed', at: T3, filed: { used: 'review' } },
          { answer: 'a/8', kind: 'filed', at: T3, filed: { used: 'set_aside' } },
          { answer: 'a/7', kind: 'filed', at: T3, filed: { used: 'transfer' } },
          { answer: 'a/6', kind: 'amount', at: T3, amount: '12.00' },
          { answer: 'a/5', kind: 'date', at: T3, date: '2025-11-30' },
          { answer: 'a/4', kind: 'same_money', at: T3, other },
          { answer: 'a/3', kind: 'same_file_payment', at: T3, other },
          { answer: 'a/2', kind: 'same_money', at: T3 },
          { answer: 'a/1', kind: 'paid_from', at: T3 },
          { answer: 'a/0', kind: 'filed', filed: { used: 'business' } },
        ] as Told1[],
      }),
    );
    const text = within(historyList()).getAllByRole('listitem').map((li) => li.textContent);
    expect(text[0]).toContain('Sent back to Needs review');
    expect(text[1]).toContain('Filed as Not counted again');
    expect(text[2]).toContain('Filed as Moved between my accounts');
    expect(text[3]).toContain('Amount changed to $12.00');
    expect(text[4]).toContain('Day changed to Nov 30, 2025');
    expect(text[5]).toContain('The same payment as Dec 4, 2025, OTHER SHOP, $91.37');
    expect(text[6]).toContain('The same payment as Dec 4, 2025, OTHER SHOP, $91.37');
    expect(text[7]).toContain('The same payment as another payment');
    expect(text[8]).toContain('Paid another way');
    expect(text[9]).toContain('Filed under that category');
  });

  it('reads from a table by the row', async () => {
    const file = pdf({ document: SHEET, name: 'invented list.csv', pages: undefined, whole: { row: 4, column: 1 }, amount_at: undefined });
    await page(view({ files: [file] }), { table_rows: () => ({ head: ['Date'], first: 4, rows: [['x']] }) });
    expect(within(historyList()).getAllByRole('listitem').at(-1)).toHaveTextContent('Read from invented list.csv, row 4, on Feb 2, 2026');
  });

  it('keeps the page whole when a file has no day it was read', async () => {
    await page(view({ files: [pdf({ read: undefined })] }));
    expect(within(historyList()).getAllByRole('listitem').at(-1)).toHaveTextContent('Read from invented statement.pdf, page 2');
    expect(within(historyList()).getAllByRole('listitem').at(-1)).not.toHaveTextContent(' on ');
  });
});

describe('coming back', () => {
  it('reads the page again after what he stored, and not for another payment’s click', async () => {
    let now = open;
    await page(open, { detail: () => now, file: () => ((now = { ...now, pieces: [piece({ kind: 'held', why: 'sources_disagree' }, '91.37', 'nothing')] }), stored()) });
    const reads = sent(calls, 'detail').length;
    await press('Send to Needs review');
    await settle();
    expect(sent(calls, 'detail').length).toBeGreaterThan(reads);
    expect(within(values()).getByText('Needs review')).toBeInTheDocument();
  });

  it('starts another payment’s page at its first values', async () => {
    const other = view({ id: 'urn:harvest:txn/60', text: 'SECOND SHOP', amount: '5.00', printed: { amount: '5.00', date: '2025-12-05' }, files: [pdf({ whole: { page: 1, box: LINE }, amount_at: { page: 1, box: AMOUNT } })] });
    const partner: Shown = { id: other.id, date: '2025-12-05', amount: '-5.00', account: BANK, text: 'SECOND SHOP' };
    await page(view({ pieces: [piece({ kind: 'twin' }, '91.37', 'pair', { partner })] }), {}, [other]);
    await press('Next page');
    await press(TEXT.detail.seePartner, values());
    await settle();
    expect(screen.getByRole('status', { name: 'Page' })).toHaveTextContent('Page 1 of 3');
  });
});

describe('when something goes wrong', () => {
  it('tells by looking that sending back was saved, or that it was not', async () => {
    let held = false;
    const back = () => ({ ...open, pieces: [piece({ kind: 'held' }, '91.37', 'nothing')] });
    await page(open, { detail: () => (held ? back() : open), file: () => ((held = true), { code: 'fault' }) });
    await press('Send to Needs review');
    expect(note()).toHaveTextContent('It was saved.');
  });

  it('says it was not saved where the payment is as it was', async () => {
    await page(open, { file: () => ({ code: 'fault' }) });
    await press('Send to Needs review');
    expect(screen.getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
  });

  it('tells by looking that an Undo was saved', async () => {
    let gone = false;
    const now = () => view({ id: open.id, history: [{ ...filed('urn:harvest:answer/2', T2, { holds: gone ? undefined : true }), gone: gone ? T3 : undefined }] });
    await page(open, { detail: () => now(), take_back: () => ((gone = true), { code: 'fault' }) });
    await press('Undo: Filed under Supplies', historyList());
    expect(note()).toHaveTextContent('It was saved.');
  });

  it('tells by looking that a correction was saved, and keeps the dialog where it was not', async () => {
    let amount = '91.37';
    await page(open, { detail: () => ({ ...open, amount }), correct: () => ((amount = '100.00'), { code: 'fault' }) });
    await press('Change');
    await typeInto('Amount', '100');
    await typeInto(TEXT.detail.reason, 'Receipt');
    await press('Save', dialog());
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(note()).toHaveTextContent('It was saved.');
  });

  it('keeps the dialog and says that it was not saved', async () => {
    await page(open, { correct: () => ({ code: 'fault' }) });
    await press('Change');
    await typeInto('Amount', '100');
    await typeInto(TEXT.detail.reason, 'Receipt');
    await press('Save', dialog());
    expect(inDialog().getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
    expect(inDialog().getByRole('textbox', { name: 'Amount' })).toHaveValue('100');
  });

  it('tells by looking that a filing was saved, for a category, for moved money and for money counted elsewhere', async () => {
    const as = (kind: PlaceRef['kind'], id?: string) => () => ({ ...open, pieces: [piece({ kind, ...(id ? { id, name: 'Rent income' } : {}) }, '91.37')] });
    for (const [choice, to, shown] of [['Rent income', '', as('business', RENT)], ['Moved between my accounts', 'Card 8820 8820', as('moved')], ['Not counted again', '', as('set_aside')]] as const) {
      let saved = false;
      id = 0;
      open = view();
      await page(open, { detail: () => (saved ? shown() : open), file: () => ((saved = true), { code: 'fault' }) });
      await press('Change');
      await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'File under' }), choice);
      if (to) {
        expect(inDialog().getByText('Choose which account.')).toBeInTheDocument();
        expect(inDialog().getByRole('button', { name: 'Save' })).toBeDisabled();
        await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'Which account?' }), to);
      }
      await press('Save', dialog());
      expect(note()).toHaveTextContent('It was saved.');
      cleanup();
    }
  });

  it('tells by looking that a split was saved', async () => {
    let saved = false;
    const two = () => ({ ...open, pieces: [piece(business(SUPPLIES, 'Supplies'), '45.69'), piece({ kind: 'personal' }, '45.68')] });
    await page(open, { detail: () => (saved ? two() : open), split: () => ((saved = true), { code: 'fault' }) });
    await press('Split', values());
    await userEvent.type(within(screen.getByRole('dialog')).getByRole('textbox', { name: TEXT.review.why }), 'Half');
    await press('Save split', screen.getByRole('dialog'));
    expect(note()).toHaveTextContent('It was saved.');
  });

  it('finds a category that was added though the answer did not come', async () => {
    let known = YEAR;
    const added = { ...YEAR, categories: [...YEAR.categories, { id: 'urn:harvest:category/9', name: 'Postage', kind: 'expense' as const }] };
    await page(open, { year: () => known, category: () => ((known = added), { code: 'fault' }) });
    await press('Change');
    await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'File under' }), 'Add a category');
    await userEvent.type(inDialog().getByRole('textbox', { name: 'Name' }), 'Postage');
    await userEvent.click(inDialog().getByRole('radio', { name: 'A cost' }));
    await userEvent.click(inDialog().getByRole('button', { name: 'Add' }));
    await settle();
    expect(inDialog().getByRole('combobox', { name: 'File under' })).toHaveValue('cat:urn:harvest:category/9');
    expect(note()).toHaveTextContent('It was saved.');
  });

  it('tells where the category list did not get the new one', async () => {
    await page(open, { category: () => ({ code: 'fault' }) });
    await press('Change');
    await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'File under' }), 'Add a category');
    await userEvent.type(inDialog().getByRole('textbox', { name: 'Name' }), 'Postage');
    await userEvent.click(inDialog().getByRole('radio', { name: 'A cost' }));
    await userEvent.click(inDialog().getByRole('button', { name: 'Add' }));
    await settle();
    expect(inDialog().getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
  });

  it('says the same when a call cannot be made at all', async () => {
    let n = 0;
    await page(open, { detail: () => { if (++n < 3) throw new Error('down'); return open; } });
    expect(screen.getByRole('alert')).toHaveTextContent(DW.cannot);
    await press('Try again');
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('FIELDWAY MARKET');
  });

  it('says that a page could not be asked for, and a table too', async () => {
    await page(view(), { page_image: () => { throw new Error('down'); } });
    expect(screen.getByRole('alert')).toHaveTextContent(DW.pageFailed);
    cleanup();
    const file = pdf({ document: SHEET, name: 'invented list.csv', pages: undefined, whole: { row: 4, column: 1 }, amount_at: undefined });
    await page(view({ files: [file] }), { table_rows: () => { throw new Error('down'); } });
    expect(screen.getByRole('alert')).toHaveTextContent(DW.cannot);
  });

  it('keeps what he reads when a later look fails, and says so', async () => {
    let fails = false;
    await page(open, { detail: () => (fails ? { code: 'fault' } : open), file: () => stored() });
    fails = true;
    await press('Send to Needs review');
    await settle();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('FIELDWAY MARKET');
    expect(screen.getByRole('alert')).toHaveTextContent(DW.cannot);
  });

  it('shows a payment that no file shows, and says so', async () => {
    await page(view({ files: [] }));
    expect(screen.getByText(DW.noFile)).toBeInTheDocument();
    expect(within(values()).getByText('Supplies')).toBeInTheDocument();
  });

  it('draws the first page of a file with no pages and no place, with nothing marked', async () => {
    await page(view({ files: [pdf({ pages: undefined, whole: undefined, amount_at: undefined })] }));
    expect(screen.getByText(DW.noPlace)).toBeInTheDocument();
    expect(asked()).toEqual([[1, 600]]);
    expect(screen.getByRole('img', { name: 'Page 1 of invented statement.pdf' })).toBeInTheDocument();
    expect(mark('line')).toBeNull();
  });

  it('draws the page of the line where the file gives no page count, and never an empty frame', async () => {
    await page(view({ files: [pdf({ pages: undefined })] }));
    expect(asked()).toEqual([[2, 600]]);
    expect(screen.getByRole('status', { name: 'Page' })).toHaveTextContent(/^Page 2$/);
    expect(screen.queryByRole('button', { name: 'Next page' })).not.toBeInTheDocument();
    expect(mark('line')).not.toBeNull();
  });
});

describe('the size of the window', () => {
  const resizing = async (more: Handlers = {}) => {
    let width = 600;
    let tell: () => void = () => {};
    vi.stubGlobal('ResizeObserver', class { constructor(cb: () => void) { tell = cb; } observe() {} disconnect() {} });
    vi.spyOn(HTMLElement.prototype, 'clientWidth', 'get').mockImplementation(function (this: HTMLElement) {
      return this.classList.contains('page-scroll') ? width : 0;
    });
    await page(open, more);
    return async (to: number) => {
      width = to;
      await act(async () => tell());
    };
  };

  it('asks for the new width in steps of 100, 150 ms after the last change, and not before', async () => {
    const resize = await resizing();
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const before = asked().length;
    for (const w of [610, 650, 701, 790]) await resize(w);
    await act(async () => void vi.advanceTimersByTime(140));
    expect(asked().length).toBe(before);
    await act(async () => void vi.advanceTimersByTime(30));
    await settle();
    expect(asked().slice(before)).toContainEqual([2, 800]);
    expect(asked().slice(before).filter(([page]) => page === 2)).toHaveLength(1);
    vi.unstubAllGlobals();
  });

  it('keeps the old picture on the page until the new one is there', async () => {
    const release: (() => void)[] = [];
    let first = true;
    const resize = await resizing({ page_image: () => (first ? ((first = false), bytes()) : new Promise((done) => release.push(() => done(bytes())))) });
    vi.useFakeTimers({ shouldAdvanceTime: true });
    await resize(900);
    await act(async () => void vi.advanceTimersByTime(200));
    expect(screen.getByRole('img', { name: /^Page 2/ })).toBeVisible();
    expect(mark('line')).not.toBeNull();
    release.forEach((go) => go());
    await settle();
    expect(screen.getByRole('img', { name: /^Page 2/ })).toBeVisible();
    vi.unstubAllGlobals();
  });

  it('never lets a late picture of one page land on another', async () => {
    const release: Record<number, () => void> = {};
    await page(view(), {
      page_image: (a) => (a.page === 2 ? new Promise((done) => (release[2] = () => done(bytes(8, 6)))) : bytes(4, 3)),
    });
    await press('Next page');
    expect(paint).toHaveBeenCalledTimes(1);
    release[2]();
    await settle();
    expect(paint).toHaveBeenCalledTimes(1);
    expect(vi.mocked(paint).mock.calls[0][1]).toMatchObject({ width: 4 });
  });

  it('keeps Tab inside the dialog, round and back', async () => {
    await page();
    await press('Change');
    const first = inDialog().getByRole('textbox', { name: 'Amount' });
    const cancel = inDialog().getByRole('button', { name: 'Cancel' });
    // Save is off: Cancel is the last button that can be reached.
    cancel.focus();
    await userEvent.tab();
    expect(first).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(cancel).toHaveFocus();
  });
});

describe('what the review of the page found', () => {
  const kept = (chose: Record<string, string>) => JSON.stringify({ version: 1, year: 2025, drafts: [{ code: 'detail', first: 'urn:harvest:txn/1', typed: {}, chose, unticked: [] }] });
  const rejects = { code: 'not_possible' };

  /** The payment as the records have it once `correct` is stored. */
  const mending = (more: Handlers = {}) => {
    let current = open;
    const handlers: Handlers = {
      detail: () => current,
      correct: (a) => ((current = { ...current, amount: String(a.amount ?? current.amount) }), stored()),
      file: () => rejects,
      ...more,
    };
    return handlers;
  };
  const turnAndPick = async (category = 'Rent income') => {
    await press('Change');
    await userEvent.click(inDialog().getByRole('button', { name: 'This was money I received' }));
    await userEvent.click(inDialog().getByRole('button', { name: 'Yes, make it money you received' }));
    await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'File under' }), category);
    await typeInto(TEXT.detail.reason, 'It was a refund');
  };

  describe('the direction after half of it was saved', () => {
    it('is not turned back by a second Save: only the category is sent again', async () => {
      await page(open, mending());
      await turnAndPick();
      await press('Save', dialog());
      expect(sent(calls, 'correct')).toEqual([{ charge: open.id, amount: '-91.37', reason: 'It was a refund', turned: true, on: { year: 2025 } }]);
      await settle();
      expect(inDialog().queryByText(/Direction:/)).not.toBeInTheDocument();
      expect(inDialog().queryByText(/It will be recorded as money/)).not.toBeInTheDocument();
      expect(inDialog().getByRole('textbox', { name: TEXT.detail.reason })).toHaveValue('');
      await press('Save', dialog());
      expect(sent(calls, 'correct')).toHaveLength(1);
      expect(sent(calls, 'file')).toHaveLength(2);
    });

    it('says what was saved and what was not', async () => {
      await page(open, mending());
      await turnAndPick();
      await press('Save', dialog());
      expect(inDialog().getByRole('alert')).toHaveTextContent('The amount was saved. The category was not.');
    });

    it('says the day, or both, as they were saved', async () => {
      await page(open, mending());
      await press('Change');
      fireEvent.change(inDialog().getByLabelText('Day'), { target: { value: '2025-12-06' } });
      await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'File under' }), 'Rent income');
      await typeInto(TEXT.detail.reason, 'Late');
      await press('Save', dialog());
      expect(inDialog().getByRole('alert')).toHaveTextContent('The day was saved. The category was not.');
    });

    it('says it too when he answers No to the question about another year', async () => {
      const changes = [{ year: 2024, place: business(SUPPLIES, 'Supplies'), before: { count: 3, amount: '1210.00' }, after: { count: 4, amount: '1250.00' } }];
      await page(open, mending({ file: () => ({ code: 'also_changes', changes, seen: 'abc' }) }));
      await press('Change');
      await typeInto('Amount', '100');
      await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'File under' }), 'Rent income');
      await typeInto(TEXT.detail.reason, 'Receipt');
      await press('Save', dialog());
      await press('No, change nothing');
      expect(inDialog().getByRole('alert')).toHaveTextContent('The amount was saved. The category was not.');
    });

    it('does not read a direction left in an old draft on the disk', async () => {
      await page(open, { remembered: () => kept({ turn: 'yes' }) });
      await press('Change');
      expect(inDialog().queryByText(/It will be recorded as money/)).not.toBeInTheDocument();
      expect(inDialog().queryByText(/Direction:/)).not.toBeInTheDocument();
      expect(inDialog().getByRole('button', { name: 'This was money I received' })).toBeInTheDocument();
    });
  });

  describe('a turned sign the core refused', () => {
    it('is asked once, and No ends it', async () => {
      await page(open, { correct: () => ({ code: 'turned' }) });
      await press('Change');
      await typeInto('Amount', '95');
      await typeInto(TEXT.detail.reason, 'Typo');
      await press('Save', dialog());
      expect(inDialog().getByText('This was money you paid. Make it money you received?')).toBeInTheDocument();
      await userEvent.click(inDialog().getByRole('button', { name: 'No, keep it as money I paid' }));
      expect(inDialog().queryByText('This was money you paid. Make it money you received?')).not.toBeInTheDocument();
      expect(sent(calls, 'correct')).toHaveLength(1);
    });
  });

  describe('what the dialog promises', () => {
    it('does not say where a payment filed by a rule will count', async () => {
      await page(view({ pieces: [piece(business(SUPPLIES, 'Supplies'), '91.37', 'always')] }));
      await press('Change');
      await typeInto('Amount', '913.70');
      const region = within(screen.getByRole('region', { name: 'What changes' }));
      expect(region.queryByText(/Counted under/)).not.toBeInTheDocument();
      expect(region.getByText('HARVEST files it again after the change. The note will say where it counts.')).toBeInTheDocument();
    });

    it('says that a split no longer holds after a new amount, and offers Split after saving', async () => {
      const split = view({ pieces: [piece(business(SUPPLIES, 'Supplies'), '50.00'), piece({ kind: 'personal' }, '41.37')] });
      await page(split, { correct: () => stored() });
      await press('Change');
      await typeInto('Amount', '99.37');
      await typeInto(TEXT.detail.reason, 'Receipt');
      const region = within(screen.getByRole('region', { name: 'What changes' }));
      expect(region.getByText('Your split no longer holds after this. Split it again with the new amount.')).toBeInTheDocument();
      expect(region.queryByText(/Counted under/)).not.toBeInTheDocument();
      await press('Save', dialog());
      await press('Split', note()!);
      expect(screen.getByRole('dialog', { name: 'Split between business and personal' })).toBeInTheDocument();
    });

    it('says that a category ends a split', async () => {
      const split = view({ pieces: [piece(business(SUPPLIES, 'Supplies'), '50.00'), piece({ kind: 'personal' }, '41.37')] });
      await page(split);
      await press('Change');
      await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'File under' }), 'Rent income');
      expect(inDialog().getByText('The whole payment is filed under it. The split ends.')).toBeInTheDocument();
    });

    it('says that a day in another year leaves this tax year', async () => {
      await page();
      await press('Change');
      fireEvent.change(inDialog().getByLabelText('Day'), { target: { value: '2024-12-05' } });
      expect(within(screen.getByRole('region', { name: 'What changes' })).getByText('It leaves tax year 2025 and counts in 2024.')).toBeInTheDocument();
      fireEvent.change(inDialog().getByLabelText('Day'), { target: { value: '2025-12-06' } });
      expect(screen.queryByText(/It leaves tax year/)).not.toBeInTheDocument();
    });

    it('holds an amount to 12 digits', async () => {
      await page();
      await press('Change');
      await typeInto('Amount', '1234567890123');
      expect(inDialog().getByRole('button', { name: 'Save' })).toBeDisabled();
      expect(inDialog().getByText('Type an amount, like 91.37.')).toBeInTheDocument();
    });
  });

  describe('a check', () => {
    it('is filed under another category with its name', async () => {
      await page(view({ payee: 'INVENTED PAYEE' }), { file: () => stored() });
      await press('Change');
      await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'File under' }), 'Rent income');
      await press('Save', dialog());
      expect(sent(calls, 'file')[0]).toMatchObject({ payee: 'INVENTED PAYEE' });
    });

    it('asks for its name where the core says it needs one, and sends it', async () => {
      await page(open, { file: (a) => (a.payee ? stored() : { code: 'payee' }) });
      await press('Change');
      await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'File under' }), 'Rent income');
      await press('Save', dialog());
      await userEvent.type(inDialog().getByRole('textbox', { name: TEXT.review.payeeField }), 'INVENTED NAME');
      await press('Save', dialog());
      expect(sent(calls, 'file').at(-1)).toMatchObject({ payee: 'INVENTED NAME' });
    });
  });

  describe('a payment that is counted at another row', () => {
    const partner: Shown = { id: 'urn:harvest:txn/77', date: '2025-12-05', amount: '-91.37', account: CARD, text: 'LIST ROW' };
    const twin = () => view({ pieces: [piece({ kind: 'twin' }, '91.37', 'pair', { partner })] });

    it('says so at the top of the dialog, leads to that row, and offers no amount', async () => {
      const other = view({ id: 'urn:harvest:txn/77', text: 'LIST ROW', account: CARD });
      await page(twin(), {}, [other]);
      await press('Change');
      expect(dialog()).toHaveTextContent(CODES.counted_elsewhere);
      expect(inDialog().queryByRole('textbox', { name: 'Amount' })).not.toBeInTheDocument();
      expect(inDialog().queryByRole('button', { name: /This was money/ })).not.toBeInTheDocument();
      await press('Go to the row that counts', dialog());
      await settle();
      expect(sent(calls, 'detail').at(-1)).toEqual({ charge: 'urn:harvest:txn/77' });
    });
  });

  describe('where a value came from', () => {
    it('names the file when there is more than one', async () => {
      await page(view({ files: [pdf(), pdf({ document: OTHER_DOC, name: 'second copy.pdf' })] }));
      expect(within(values()).getAllByText('Page 2 of invented statement.pdf, line marked')).toHaveLength(2);
    });

    it('does not name it where there is one', async () => {
      await page();
      expect(within(values()).queryByText(/invented statement.pdf/)).not.toBeInTheDocument();
    });

    it('says the file was read on a day only where it says so', async () => {
      await page(view({ files: [pdf({ read: undefined })] }));
      expect(screen.queryByText(/^Read on/)).not.toBeInTheDocument();
    });
  });

  describe('the history', () => {
    it('says what filed it where HARVEST did, with no button', async () => {
      for (const [step, words] of [['learned', TEXT.detail.decided.learned], ['paper', TEXT.detail.decided.paper]] as const) {
        id = 0;
        await page(view({ pieces: [piece({ kind: 'personal' }, '91.37', step)], history: [] }));
        const list = historyList();
        expect(within(list).getByText(words)).toBeInTheDocument();
        expect(within(list).queryByRole('button', { name: TEXT.detail.openSettings })).not.toBeInTheDocument();
        cleanup();
      }
    });

    it('words a pair by its account', async () => {
      const partner: Shown = { id: 'urn:harvest:txn/90', date: '2025-12-05', amount: '-91.37', account: CARD };
      await page(view({ pieces: [piece({ kind: 'twin' }, '91.37', 'pair', { partner })], history: [] }));
      expect(within(historyList()).getByText('It is matched with a payment on Card 8820.')).toBeInTheDocument();
    });

    it('says of an answer about two payments that HARVEST looks at both again', async () => {
      const other = { id: 'urn:harvest:txn/50', date: '2025-12-04', amount: '91.37', account: BANK, text: 'OTHER SHOP' };
      await page(view({ history: [{ answer: 'urn:harvest:answer/8', kind: 'same_money', at: T3, other, holds: true }] }), { take_back: () => stored() });
      await press(/^Undo/, historyList());
      expect(note()).toHaveTextContent('Undone. HARVEST looks again whether this and Dec 4, 2025, OTHER SHOP, $91.37 are one payment.');
      expect(note()).not.toHaveTextContent('this payment only');
    });

    it('says plain Undone for an answer about the way it was paid', async () => {
      await page(view({ history: [{ answer: 'urn:harvest:answer/8', kind: 'paid_from', at: T3, holds: true }] }), { take_back: () => stored() });
      await press(/^Undo/, historyList());
      expect(note()?.textContent).toMatch(/^Undone\./);
      expect(note()).not.toHaveTextContent('this payment only');
    });

    it('is one list under one name', async () => {
      await page();
      expect(screen.getAllByRole('list', { name: TEXT.detail.history })).toHaveLength(1);
      expect(screen.queryByRole('region', { name: TEXT.detail.history })).not.toBeInTheDocument();
    });
  });

  it('says the zoom aloud when it changes', async () => {
    await page();
    await press('Larger');
    expect(screen.getByText('150%')).toHaveAttribute('role', 'status');
  });

  it('goes back to the list at the same place after a change that takes the payment out of it', async () => {
    let listed = true;
    await page(open, { transactions: () => (listed ? [open] : [view({ text: 'ANOTHER SHOP' })]), file: () => ((listed = false), stored()) });
    await press('Send to Needs review');
    await press('Back to Transactions');
    await settle();
    expect(screen.getByRole('grid')).toBeInTheDocument();
    expect(screen.queryByRole('complementary', { name: 'Payment details' })).not.toBeInTheDocument();
  });
});
