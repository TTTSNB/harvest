// The page "Your past workbooks" (W2-workbooks sections 6 and 7, W3-screens): the three things
// `past()` may ask, the ways to the page, what is stored by each button and what is kept meanwhile.
// All names, files and figures are invented.
import { act, cleanup, fireEvent, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { dateOf } from './format';
import { TEXT } from './messages';
import type { AgainYear, BookLine, Change, HeadingLine, PastView } from './ipc';
import { quiet } from './testing';
import { books, flush, pane, paneHeading, press, review, rowNames, sent, todo, year, type Books } from './reviewing';
import { asksOf, meaningOf, proposalOf, proposedChoice, saidChoice, together } from './screens/workbooks/ask';
import words from './screens/workbooks/words.ts?raw';
import { WB } from './screens/workbooks/words';

afterEach(() => vi.useRealTimers());

const D1 = 'urn:harvest:document/1';
const D2 = 'urn:harvest:document/2';
const D3 = 'urn:harvest:document/3';
const D4 = 'urn:harvest:document/4';
const SUPPLIES = 'urn:harvest:category/1';
const DAY = 86_400;

const book = (document: string, name: string, more: Partial<BookLine> = {}): BookLine => ({
  document, name, added: 100 * DAY, rows: 300, not_used: [], in_use: false, not_mine: false,
  ...(more.proposed !== undefined ? { proposed_from: 'dates' as const } : {}), ...more,
});
const heading = (key: string, name: string, more: Partial<HeadingLine> = {}): HeadingLine => ({
  heading: key, name, years: [2020, 2021], rows: 40, shops: [], ...more,
});
const change = (before: string, after: string): Change => ({
  year: 2024, place: { kind: 'business', id: SUPPLIES, name: 'Supplies' }, before: { count: 3, amount: before }, after: { count: 4, amount: after },
});
const view = (more: Partial<PastView> = {}): PastView => ({ reading: 0, books: [], headings: [], again: [], ...more });
/** What `past()` says of a year: how many payments, no figures. */
const again = (count = 4, year = 2024) => ({ year, count });
/** What `past_year()` says of it, when he opens it. */
const figures = (n = 4, more: Partial<AgainYear> = {}): AgainYear => ({
  year: 2024, charges: Array.from({ length: n }, (_, i) => `urn:harvest:txn/${i + 1}`), changes: [change('1210.00', '1250.00')], seen: 'abcd0123', ...more,
});

/** All three parts: two workbooks to ask about, one settled, one not his; four headings; one year of payments. */
const everything = (): PastView =>
  view({
    books: [
      book(D1, 'costs 2021.xlsx', {
        proposed: 2021, proposed_from: 'name', dates_say: 2020, rows: 300,
        not_used: [{ sheet: 'Overview', why: 'summary' }, { sheet: 'Totals', why: 'no_totals' }, { sheet: 'Blank', why: 'no_amounts' }, { sheet: 'Old', why: 'hidden' }],
      }),
      book(D2, 'ledger.xlsx', { proposed: 2019, rows: 120 }),
      book(D3, 'costs 2020.xlsx', { year: 2020, in_use: true, rows: 250, added: 200 * DAY }),
      book(D4, 'notes.xlsx', { not_mine: true, rows: 0 }),
    ],
    headings: [
      heading('POTTERY', 'Pottery', { proposed: { category: SUPPLIES }, rows: 300, shops: ['Cedar Clay Supply', 'Moon Tea', 'Glaze House'] }),
      heading('MATERIALS', 'Materials', { proposed: { as: 'POTTERY' }, years: [2020], rows: 40 }),
      heading('STUDIORENT', 'Studio rent', { proposed: { new: 'Studio rent' }, years: [2021], rows: 12, shops: ['Old Landlord'] }),
      heading('KILNFEES', 'Kiln fees', { years: [2021], rows: 3 }),
    ],
    again: [again()],
  });

type Args = Record<string, unknown>;
type Handlers = Record<string, (args: Args) => unknown>;
const stored = (changed: Change[] = []) => ({ click: 'urn:harvest:click/1', changed });

/** The app on Needs review, with `past()` answering what `data.past` holds. */
function start(data: { past: PastView }, handlers: Handlers = {}, more: Partial<Books> = {}) {
  return review(books({ todo: todo(), year: year(), years: [2031], ...more }), { past: () => data.past, past_year: (args) => figures(4, { year: args.year as number }), ...handlers });
}
/** And the page opened by the button of the pane of its row. */
async function page(data: { past: PastView }, handlers: Handlers = {}, more: Partial<Books> = {}) {
  const run = await start(data, handlers, more);
  await press('Look at your workbooks');
  return run;
}
/** The page opened from Settings, where nothing needs to be asked for it to be there. */
async function fromSettings(data: { past: PastView }, handlers: Handlers = {}) {
  const run = await start(data, { answers: () => [], rules: () => [], ...handlers });
  await userEvent.click(screen.getByRole('button', { name: /^Settings/ }));
  await flush();
  await userEvent.click(screen.getByRole('button', { name: 'Look at your workbooks' }));
  await flush();
  return run;
}

const part = (name: string) => screen.getByRole('region', { name });
const has = (name: string) => screen.queryByRole('region', { name });
const say = () => document.querySelector('.toast') as HTMLElement | null;
const text = () => document.querySelector('.workbooks')!.textContent ?? '';

describe('the way to the page', () => {
  it('is a row of Needs review, in the first section, while there is something to ask', async () => {
    await start({ past: everything() });
    expect(rowNames()).toEqual(['Your past workbooks']);
    const section = document.querySelector('.queue-table .section')!;
    expect(section).toHaveTextContent('Your accounts');
    expect(document.querySelector('.queue-table tr[data-row]')!.parentElement!.firstElementChild).toBe(section);
  });

  it('says in one sentence what is waiting, and has one button', async () => {
    await start({ past: everything() });
    expect(paneHeading()).toHaveTextContent('Your past workbooks');
    expect(pane()).toHaveTextContent(
      'HARVEST has read your past workbooks and would like to know which year 2 workbooks are of, what 4 headings in them mean today and what to do with payments that they list as costs on a card you called only personal.',
    );
    expect(within(pane()).getAllByRole('button').map((b) => b.textContent)).toEqual(['Back to the list', 'Next question', 'Look at your workbooks']);
  });

  it('says only what is waiting', async () => {
    await start({ past: view({ books: [book(D1, 'a.xlsx')], headings: [heading('A', 'A')] }) });
    expect(pane()).toHaveTextContent('would like to know which year a workbook is of and what a heading in them means today.');
    cleanup();
    await start({ past: view({ again: [again()] }) });
    expect(pane()).toHaveTextContent('would like to know what to do with payments that they list as costs on a card you called only personal.');
  });

  it('is not a row when nothing is asked, also not for workbooks that are settled or not his', async () => {
    await start({ past: view({ books: [book(D3, 'costs 2020.xlsx', { year: 2020, in_use: true }), book(D4, 'notes.xlsx', { not_mine: true })] }) });
    expect(screen.queryByText('Your past workbooks')).toBeNull();
  });

  it('counts with the questions left, in Needs review and in the rail', async () => {
    await start({ past: everything() });
    expect(screen.getByText('1 question left')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /^Needs review/ })).toHaveAccessibleName(TEXT.needsYou('Needs review', 1));
  });

  it('opens the page, and its way back goes to Needs review with the row where it was', async () => {
    await page({ past: everything() });
    expect(screen.getByRole('heading', { level: 1, name: 'Your past workbooks' })).toHaveFocus();
    await press('Back to Needs review');
    expect(screen.getByRole('heading', { level: 1, name: 'Needs review' })).toBeInTheDocument();
    expect(paneHeading()).toHaveTextContent('Your past workbooks');
  });

  it('is also a button on the line of a past workbook in Documents, and goes back there', async () => {
    const file = (id: string, name: string, kind: string, code: string) => ({ id, name, added: 100 * DAY, kind, code, period: null, lines: 0, account: null, put_back: false, copy: false });
    const rows = [
      file(D3, 'costs 2020.xlsx', 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet', 'past_workbook'),
      file('urn:harvest:document/9', 'invented.pdf', 'application/pdf', 'filed'),
    ];
    await start({ past: view() }, { documents: () => rows });
    await userEvent.click(screen.getByRole('button', { name: /^Documents/ }));
    await flush();
    await userEvent.click(screen.getByRole('button', { name: 'invented.pdf' }));
    expect(within(screen.getByRole('complementary', { name: 'Document details' })).queryByRole('button', { name: 'Look at your workbooks' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'costs 2020.xlsx' }));
    await press('Look at your workbooks');
    expect(screen.getByRole('heading', { level: 1, name: 'Your past workbooks' })).toBeInTheDocument();
    await press('Back to Documents');
    expect(screen.getByRole('heading', { level: 1, name: 'Documents' })).toBeInTheDocument();
  });

  it('is in Settings, under "What you told HARVEST", also when nothing is asked, and goes back there', async () => {
    await fromSettings({ past: view() });
    expect(screen.getByRole('heading', { level: 1, name: 'Your past workbooks' })).toBeInTheDocument();
    await press('Back to Settings');
    expect(screen.getByRole('heading', { level: 1, name: 'Settings' })).toBeInTheDocument();
    expect(within(screen.getByRole('region', { name: 'What you told HARVEST' })).getByRole('button', { name: 'Look at your workbooks' })).toBeInTheDocument();
  });

  it('is left by any other screen of the rail', async () => {
    await page({ past: everything() });
    await userEvent.click(screen.getByRole('button', { name: /^Documents/ }));
    await flush();
    expect(screen.getByRole('heading', { level: 1, name: 'Documents' })).toBeInTheDocument();
    expect(screen.queryByRole('heading', { name: 'Your past workbooks' })).toBeNull();
  });
});

describe('the page', () => {
  it('has the three parts in order, each with a heading and one sentence why', async () => {
    await page({ past: everything() });
    const headings = [...document.querySelectorAll('.workbooks h2')].map((h) => h.textContent);
    expect(headings).toEqual(['Which year is it?', 'Your categories', 'Costs on a personal card']);
    expect(part('Which year is it?')).toHaveTextContent('Each workbook is of one year.');
    expect(part('Your categories')).toHaveTextContent('Say what each one means today');
    expect(part('Costs on a personal card')).toHaveTextContent('You said a card is only personal.');
  });

  it('has only the parts that have something', async () => {
    await page({ past: view({ headings: [heading('A', 'Alpha')] }) });
    expect(has('Which year is it?')).toBeNull();
    expect(has('Your categories')).not.toBeNull();
    expect(has('Costs on a personal card')).toBeNull();
  });

  it('says while it is still reading, and has no part three then', async () => {
    await page({ past: { ...everything(), reading: 2 } });
    expect(text()).toContain('HARVEST is still reading 2 of your workbooks. You can start with these.');
    expect(has('Which year is it?')).not.toBeNull();
    expect(has('Your categories')).not.toBeNull();
    expect(has('Costs on a personal card')).toBeNull();
  });

  it('says it for one workbook too', async () => {
    await page({ past: { ...everything(), reading: 1 } });
    expect(text()).toContain('HARVEST is still reading 1 of your workbooks. You can start with these.');
  });

  it('says plainly that nothing is waiting, and what HARVEST has learned: rows and years', async () => {
    await fromSettings({
      past: view({ books: [book(D3, 'costs 2020.xlsx', { year: 2020, in_use: true, rows: 250 }), book(D2, 'costs 2019.xlsx', { year: 2019, in_use: true, rows: 120 }), book(D4, 'notes.xlsx', { not_mine: true })] }),
    });
    expect(text()).toContain('Nothing is waiting for your answer.');
    expect(text()).toContain('HARVEST has learned from 2 workbooks: 370 rows of 2019 and 2020.');
    expect(has('Which year is it?')).not.toBeNull();
  });

  it('says what to do when there is no workbook at all, and leads to Documents', async () => {
    await fromSettings({ past: view() }, { documents: () => [] });
    expect(text()).toContain('No past workbook has been added yet.');
    expect(has('Which year is it?')).toBeNull();
    await press('Open Documents');
    expect(screen.getByRole('heading', { level: 1, name: 'Documents' })).toBeInTheDocument();
  });

  it('says "so far" while it reads and nothing is waiting', async () => {
    await fromSettings({ past: view({ reading: 1 }) });
    expect(text()).toContain('Nothing is waiting for your answer so far.');
  });

  it('shows no amount of a workbook, and none of the words of the machinery', async () => {
    await page({ past: everything() });
    const years = part('Which year is it?').textContent! + part('Your categories').textContent!;
    expect(years).not.toMatch(/\$|\d\.\d\d\b/);
    expect(text()).not.toMatch(/RDF|heading key|\blabel|\bmatch|!/i);
  });

  it('has no exclamation mark in any of its words', () => {
    expect(words.replaceAll('!==', '').replaceAll('!=', '')).not.toContain('!');
  });
});

describe('Which year is it?', () => {
  const years = () => part('Which year is it?');
  const select = (name: string) => within(years()).getByRole('combobox', { name: `Year of ${name}` }) as HTMLSelectElement;

  it('has one line for each workbook that is his and has no year, with its rows', async () => {
    await page({ past: everything() });
    expect(years()).toHaveTextContent('costs 2021.xlsx');
    expect(years()).toHaveTextContent('300 rows');
    expect(years()).toHaveTextContent('ledger.xlsx');
    expect(years()).toHaveTextContent('120 rows');
    expect(years()).not.toHaveTextContent('costs 2020.xlsx');
    expect(years()).not.toHaveTextContent('notes.xlsx');
  });

  it('fills the year in where it is proposed, and says why: from its name', async () => {
    await page({ past: everything() });
    expect(select('costs 2021.xlsx').value).toBe('2021');
    expect(select('costs 2021.xlsx').closest('li')).toHaveTextContent('Suggested from its name.');
  });

  it('says both when the days say another year', async () => {
    await page({ past: everything() });
    expect(select('costs 2021.xlsx').closest('li')).toHaveTextContent('The name says 2021, most dates in it are from 2020.');
  });

  it('says "from the dates in it" when the name has no year', async () => {
    await page({ past: everything() });
    expect(select('ledger.xlsx').value).toBe('2019');
    expect(select('ledger.xlsx').closest('li')).toHaveTextContent('Suggested from the dates in it.');
  });

  it('has no year where there is no proposal, and stores nothing for it', async () => {
    await page({ past: view({ books: [book(D1, 'old stuff.xlsx')] }) });
    expect(select('old stuff.xlsx').value).toBe('');
    expect(within(select('old stuff.xlsx')).getByRole('option', { name: 'Choose a year' })).toBeInTheDocument();
    expect(years()).not.toHaveTextContent('Suggested');
    expect(within(years()).getByRole('button', { name: 'Save 0 of 1 year' })).toBeDisabled();
    expect(years()).toHaveTextContent('A workbook without a year is not stored until you choose one.');
  });

  it('lists the sheets that are not used, each with its reason, behind a button', async () => {
    await page({ past: everything() });
    const more = within(years()).getByRole('button', { name: '4 sheets not used' });
    expect(more).toHaveAttribute('aria-expanded', 'false');
    expect(years()).not.toHaveTextContent('Overview');
    await userEvent.click(more);
    expect(more).toHaveAttribute('aria-expanded', 'true');
    const list = within(years()).getByRole('list', { name: 'Sheets of costs 2021.xlsx that are not used' });
    expect([...list.querySelectorAll('li')].map((li) => li.textContent)).toEqual([
      'Overview: a summary of other sheets',
      'Totals: no totals that fit',
      'Blank: no amounts',
      'Old: hidden',
    ]);
    await userEvent.click(more);
    expect(years()).not.toHaveTextContent('Overview');
  });

  it('says "1 sheet not used" for one', async () => {
    await page({ past: view({ books: [book(D1, 'a.xlsx', { proposed: 2020, not_used: [{ sheet: 'Old', why: 'hidden' }] })] }) });
    expect(within(years()).getByRole('button', { name: '1 sheet not used' })).toBeInTheDocument();
  });

  it('stores all with one button that says how many, and says what it did, with Undo', async () => {
    const { calls } = await page({ past: everything() }, { choose_books: () => stored() });
    await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 years' }));
    await flush();
    expect(sent(calls, 'choose_books')).toEqual([{ books: [{ document: D1, year: 2021 }, { document: D2, year: 2019 }], last: [] }]);
    expect(say()).toHaveTextContent('Saved: the year of 2 workbooks.');
    expect(within(say()!).getByRole('button', { name: 'Undo' })).toBeInTheDocument();
  });

  it('stores only what he has chosen, and says "Save 1 of 2 years" until he has chosen the other', async () => {
    const { calls } = await page({ past: view({ books: [book(D1, 'a.xlsx', { proposed: 2020 }), book(D2, 'b.xlsx')] }) }, { choose_books: () => stored() });
    await userEvent.click(within(years()).getByRole('button', { name: 'Save 1 of 2 years' }));
    await flush();
    expect(sent(calls, 'choose_books')).toEqual([{ books: [{ document: D1, year: 2020 }], last: [] }]);
  });

  it('takes the year he chooses, not the proposed one', async () => {
    const { calls } = await page({ past: everything() }, { choose_books: () => stored() });
    await userEvent.selectOptions(select('costs 2021.xlsx'), '2020');
    expect(select('costs 2021.xlsx').closest('li')).not.toHaveTextContent('Suggested');
    await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 years' }));
    await flush();
    expect(sent(calls, 'choose_books')[0].books).toEqual([{ document: D1, year: 2020 }, { document: D2, year: 2019 }]);
  });

  it('offers the years from this one back, and the one proposed if it is older', async () => {
    await page({ past: view({ books: [book(D1, 'a.xlsx', { proposed: 1999 })] }) });
    const options = within(select('a.xlsx')).getAllByRole('option').map((o) => o.textContent);
    expect(options.slice(0, 3)).toEqual(['Choose a year', '2031', '2030']);
    expect(options).toContain('1999');
    expect(select('a.xlsx').value).toBe('1999');
  });

  it('takes "This is not mine" as an answer: no year, stored as none', async () => {
    const { calls } = await page({ past: everything() }, { choose_books: () => stored() });
    await userEvent.click(within(years()).getByRole('checkbox', { name: 'ledger.xlsx is not a workbook of mine' }));
    expect(select('ledger.xlsx')).toBeDisabled();
    await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 years' }));
    await flush();
    expect(sent(calls, 'choose_books')[0].books).toEqual([{ document: D1, year: 2021 }, { document: D2, year: null }]);
  });

  it('counts a workbook that is not his as answered, and one with no year as not', async () => {
    await page({ past: view({ books: [book(D1, 'a.xlsx'), book(D2, 'b.xlsx')] }) });
    expect(within(years()).getByRole('button', { name: 'Save 0 of 2 years' })).toBeDisabled();
    await userEvent.click(within(years()).getByRole('checkbox', { name: 'a.xlsx is not a workbook of mine' }));
    expect(within(years()).getByRole('button', { name: 'Save 1 of 2 years' })).toBeEnabled();
  });

  it('says in advance that two workbooks have one year', async () => {
    await page({ past: view({ books: [book(D1, 'a 2021.xlsx', { proposed: 2021 }), book(D2, 'b.xlsx', { proposed: 2021 })] }) });
    expect(years()).toHaveTextContent('Two workbooks have 2021. HARVEST will ask which is the last one.');
  });

  describe('two of one year', () => {
    const two = () =>
      view({ books: [book(D1, 'a 2021.xlsx', { proposed: 2021, rows: 300, added: 100 * DAY }), book(D2, 'b 2021.xlsx', { proposed: 2021, rows: 280, added: 150 * DAY })] });
    const refused = () => ({ code: 'two_of_a_year', only_in: [{ document: D1, year: 2021, rows: 20 }, { document: D2, year: 2021, rows: 0 }] });

    it('asks which is the last one, with the day each was added, its rows and the rows only it has; nothing is stored before', async () => {
      const { calls } = await page({ past: two() }, { choose_books: () => refused() });
      await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 years' }));
      await flush();
      const group = within(years()).getByRole('radiogroup', { name: 'You have two workbooks for 2021. Which is the last one?' });
      const radios = within(group).getAllByRole('radio');
      expect(radios.map((r) => (r as HTMLInputElement).checked)).toEqual([false, false]);
      expect(radios.map((r) => r.closest('label')!.textContent)).toEqual([
        `a 2021.xlsx. Added ${dateOf(100 * DAY)}. 300 rows. 20 rows only this one has.`,
        `b 2021.xlsx. Added ${dateOf(150 * DAY)}. 280 rows. 0 rows only this one has.`,
      ]);
      expect(within(years()).getByRole('alert')).toHaveTextContent('You have more than one workbook for 2021. Which is the last one? Nothing was changed.');
      expect(within(years()).getByRole('button', { name: 'Save 2 years' })).toBeDisabled();
      expect(sent(calls, 'choose_books')).toHaveLength(1);
      expect(say()).toBeNull();
    });

    it('stores with the one he picked as the last, and says on the other that it is not used', async () => {
      let first = true;
      const { calls } = await page({ past: two() }, { choose_books: () => (first ? ((first = false), refused()) : stored()) });
      await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 years' }));
      await flush();
      await userEvent.click(within(years()).getByRole('radio', { name: /^b 2021\.xlsx/ }));
      expect(select('a 2021.xlsx').closest('li')).toHaveTextContent('Not used: another workbook of 2021 is');
      expect(select('b 2021.xlsx').closest('li')).not.toHaveTextContent('Not used');
      await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 years' }));
      await flush();
      expect(sent(calls, 'choose_books')[1]).toEqual({ books: [{ document: D1, year: 2021 }, { document: D2, year: 2021 }], last: [D2] });
    });

    it('asks for each year that has two, and sends the last of each', async () => {
      const four = view({
        books: [
          book(D1, 'a 2021.xlsx', { proposed: 2021 }), book(D2, 'b 2021.xlsx', { proposed: 2021 }),
          book(D3, 'a 2020.xlsx', { proposed: 2020 }), book(D4, 'b 2020.xlsx', { proposed: 2020 }),
        ],
      });
      let first = true;
      const { calls } = await page({ past: four }, {
        choose_books: () =>
          first ? ((first = false), { code: 'two_of_a_year', only_in: [{ document: D1, year: 2021, rows: 1 }, { document: D2, year: 2021, rows: 2 }, { document: D3, year: 2020, rows: 3 }, { document: D4, year: 2020, rows: 4 }] }) : stored(),
      });
      await userEvent.click(within(years()).getByRole('button', { name: 'Save 4 years' }));
      await flush();
      expect(within(years()).getAllByRole('radiogroup')).toHaveLength(2);
      await userEvent.click(within(years()).getByRole('radio', { name: /^a 2021\.xlsx/ }));
      expect(within(years()).getByRole('button', { name: 'Save 4 years' })).toBeDisabled();
      await userEvent.click(within(years()).getByRole('radio', { name: /^b 2020\.xlsx/ }));
      await userEvent.click(within(years()).getByRole('button', { name: 'Save 4 years' }));
      await flush();
      expect(sent(calls, 'choose_books')[1].last).toEqual([D1, D4]);
    });

    it('forgets the question when one of the two gets another year', async () => {
      await page({ past: two() }, { choose_books: () => refused() });
      await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 years' }));
      await flush();
      await userEvent.selectOptions(select('b 2021.xlsx'), '2020');
      expect(within(years()).queryByRole('radiogroup')).toBeNull();
      expect(within(years()).getByRole('button', { name: 'Save 2 years' })).toBeEnabled();
    });
  });

  describe('once all are answered', () => {
    const done = () =>
      view({
        books: [book(D3, 'costs 2020.xlsx', { year: 2020, in_use: true }), book(D2, 'costs 2019.xlsx', { year: 2019, in_use: true }), book(D4, 'notes.xlsx', { not_mine: true })],
        headings: [heading('A', 'Alpha')],
      });

    it('folds to one line, with Change', async () => {
      await page({ past: done() });
      expect(years()).toHaveTextContent('3 workbooks, of 2019 and 2020; 1 not yours.');
      expect(within(years()).queryByRole('combobox')).toBeNull();
      expect(within(years()).getByRole('button', { name: 'Change' })).toHaveAttribute('aria-expanded', 'false');
    });

    it('opens all the lines with what he said, and stores only what he changed', async () => {
      const { calls } = await page({ past: done() }, { choose_books: () => stored() });
      await userEvent.click(within(years()).getByRole('button', { name: 'Change' }));
      expect(select('costs 2020.xlsx').value).toBe('2020');
      expect(select('costs 2019.xlsx').value).toBe('2019');
      expect(within(years()).getByRole('checkbox', { name: 'notes.xlsx is not a workbook of mine' })).toBeChecked();
      expect(years()).not.toHaveTextContent('Suggested');
      expect(within(years()).getByRole('button', { name: 'Save 0 of 3 years' })).toBeDisabled();
      await userEvent.selectOptions(select('costs 2019.xlsx'), '2018');
      await userEvent.click(within(years()).getByRole('checkbox', { name: 'notes.xlsx is not a workbook of mine' }));
      await userEvent.selectOptions(select('notes.xlsx'), '2017');
      await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 of 3 years' }));
      await flush();
      expect(sent(calls, 'choose_books')).toEqual([{ books: [{ document: D2, year: 2018 }, { document: D4, year: 2017 }], last: [] }]);
    });

    it('can be folded again without storing', async () => {
      await page({ past: done() });
      await userEvent.click(within(years()).getByRole('button', { name: 'Change' }));
      await userEvent.click(within(years()).getByRole('button', { name: 'Fold' }));
      expect(within(years()).queryByRole('combobox')).toBeNull();
    });

    it('says that the older of two workbooks of a year is not used', async () => {
      await fromSettings({ past: view({ books: [book(D3, 'new 2020.xlsx', { year: 2020, in_use: true }), book(D2, 'old 2020.xlsx', { year: 2020, in_use: false })] }) });
      await userEvent.click(within(years()).getByRole('button', { name: 'Change' }));
      expect(select('old 2020.xlsx').closest('li')).toHaveTextContent('Not used: another workbook of 2020 is');
      expect(select('new 2020.xlsx').closest('li')).not.toHaveTextContent('Not used');
    });
  });
});

describe('Your categories', () => {
  const cats = () => part('Your categories');
  const pick = (name: string) => within(cats()).getByRole('combobox', { name: `${name}, today this is` }) as HTMLSelectElement;
  const line = (name: string) => pick(name).closest('li')!;

  it('has one line for each heading: its name, years, payments and its most frequent shops', async () => {
    await page({ past: everything() });
    expect(line('Pottery')).toHaveTextContent('Pottery');
    expect(line('Pottery')).toHaveTextContent('Years: 2020 and 2021');
    expect(line('Pottery')).toHaveTextContent('300 payments');
    expect(line('Pottery')).toHaveTextContent('Often at Cedar Clay Supply, Moon Tea and Glaze House');
    expect(line('Studio rent')).toHaveTextContent('Often at Old Landlord');
    expect(line('Kiln fees')).not.toHaveTextContent('Often at');
    expect(line('Materials')).toHaveTextContent('Years: 2020');
  });

  it('offers his categories, a new one of this name, and no cost of the business', async () => {
    await page({ past: everything() });
    expect(within(pick('Kiln fees')).getAllByRole('option').map((o) => o.textContent)).toEqual([
      'Choose…', 'Supplies', 'A new category: Kiln fees', 'No cost of the business',
    ]);
    // "Leave for now" is only where there is a suggestion to leave.
    expect(within(pick('Pottery')).getByRole('option', { name: 'Leave for now' })).toBeInTheDocument();
  });

  it('fills the proposals in and marks them as suggested', async () => {
    await page({ past: everything() });
    expect(pick('Pottery').value).toBe(`category:${SUPPLIES}`);
    expect(pick('Studio rent').value).toBe('new:Studio rent');
    expect(pick('Kiln fees').value).toBe('');
    expect(within(line('Pottery')).getByText('Suggested')).toBeInTheDocument();
    expect(within(line('Studio rent')).getByText('Suggested')).toBeInTheDocument();
    expect(within(line('Kiln fees')).queryByText('Suggested')).toBeNull();
  });

  it('gives the heading that goes with another the choice of that one, and shows that they become one category', async () => {
    await page({ past: everything() });
    expect(pick('Materials').value).toBe(`category:${SUPPLIES}`);
    expect(line('Materials')).toHaveTextContent('Becomes one category with “Pottery”.');
    expect(line('Pottery')).toHaveTextContent('Becomes one category with “Materials”.');
    expect(line('Studio rent')).not.toHaveTextContent('Becomes one category');
  });

  it('follows a proposal that points at another one, also a new category, and has none when it leads nowhere', async () => {
    await page({
      past: view({
        headings: [
          heading('B', 'Beta', { proposed: { as: 'A' } }),
          heading('A', 'Alpha', { proposed: { new: 'Alpha things' } }),
          heading('C', 'Cee', { proposed: { as: 'GONE' } }),
          heading('D', 'Dee', { proposed: { as: 'E' } }),
          heading('E', 'Eff', { proposed: { as: 'D' } }),
        ],
      }),
    });
    expect(pick('Beta').value).toBe('new:Alpha things');
    expect(within(pick('Beta')).getByRole('option', { name: 'A new category: Alpha things' })).toBeInTheDocument();
    expect(line('Beta')).toHaveTextContent('Becomes one category with “Alpha”.');
    expect(pick('Cee').value).toBe('');
    expect(pick('Dee').value).toBe('');
    expect(pick('Eff').value).toBe('');
  });

  it('stores nothing for a line without a proposal until he has chosen, and says how many it stores', async () => {
    const { calls } = await page({ past: everything() }, { set_headings: () => stored() });
    expect(cats()).toHaveTextContent('A heading without an answer is not stored until you choose one.');
    await userEvent.click(within(cats()).getByRole('button', { name: 'Save 3 of 4 categories' }));
    await flush();
    expect(sent(calls, 'set_headings')).toEqual([
      {
        headings: [
          { heading: 'POTTERY', to: { category: SUPPLIES } },
          { heading: 'MATERIALS', to: { category: SUPPLIES } },
          { heading: 'STUDIORENT', to: { new: 'Studio rent' } },
        ],
      },
    ]);
    expect(say()).toHaveTextContent('Saved: what 3 headings mean.');
    expect(within(say()!).getByRole('button', { name: 'Undo' })).toBeInTheDocument();
  });

  it('stores all, with no cost of the business as none, and his choice in place of the proposal', async () => {
    const { calls } = await page({ past: everything() }, { set_headings: () => stored() });
    await userEvent.selectOptions(pick('Kiln fees'), 'No cost of the business');
    await userEvent.selectOptions(pick('Pottery'), 'A new category: Pottery');
    expect(within(line('Pottery')).queryByText('Suggested')).toBeNull();
    await userEvent.click(within(cats()).getByRole('button', { name: 'Save 4 categories' }));
    await flush();
    expect(sent(calls, 'set_headings')[0].headings).toEqual([
      { heading: 'POTTERY', to: { new: 'Pottery' } },
      { heading: 'MATERIALS', to: { category: SUPPLIES } },
      { heading: 'STUDIORENT', to: { new: 'Studio rent' } },
      { heading: 'KILNFEES', to: null },
    ]);
  });

  it('leaves out a heading he leaves for now, also when it had a proposal', async () => {
    const { calls } = await page({ past: everything() }, { set_headings: () => stored() });
    await userEvent.selectOptions(pick('Studio rent'), 'Leave for now');
    expect(pick('Studio rent').value).toBe('later');
    await userEvent.click(within(cats()).getByRole('button', { name: 'Save 2 of 4 categories' }));
    await flush();
    expect((sent(calls, 'set_headings')[0].headings as { heading: string }[]).map((h) => h.heading)).toEqual(['POTTERY', 'MATERIALS']);
  });

  it('cannot store while none has an answer', async () => {
    await page({ past: view({ headings: [heading('A', 'Alpha')] }) });
    expect(within(cats()).getByRole('button', { name: 'Save 0 of 1 category' })).toBeDisabled();
  });

  it('says which headings flow into one when he picks the same category for another', async () => {
    await page({ past: everything() });
    expect(line('Kiln fees')).not.toHaveTextContent('Becomes one category');
    await userEvent.selectOptions(pick('Kiln fees'), 'Supplies');
    expect(line('Kiln fees')).toHaveTextContent('Becomes one category with “Pottery” and “Materials”.');
    expect(line('Pottery')).toHaveTextContent('Becomes one category with “Materials” and “Kiln fees”.');
  });

  it('keeps the choice of a category it does not list, with a name of its own', async () => {
    await page({
      past: view({
        headings: [
          heading('A', 'Alpha', { proposed: { category: 'urn:harvest:category/2' } }),
          heading('B', 'Beta', { proposed: { category: 'urn:harvest:category/9' } }),
        ],
      }),
    });
    expect(within(pick('Alpha')).getByRole('option', { name: 'Rent received' })).toBeInTheDocument();
    expect(within(pick('Beta')).getByRole('option', { name: 'Another category' })).toBeInTheDocument();
    expect(pick('Beta').value).toBe('category:urn:harvest:category/9');
  });

  it('shows 25 headings, each with a name for its field, and one button below them', async () => {
    const many = Array.from({ length: 25 }, (_, i) =>
      heading(`H${i}`, `Heading number ${i}`, { proposed: i % 2 ? { new: `Heading number ${i}` } : undefined, shops: ['Shop A', 'Shop B', 'Shop C'] }),
    );
    await page({ past: view({ headings: many }) });
    expect(within(cats()).getAllByRole('combobox')).toHaveLength(25);
    for (const box of within(cats()).getAllByRole('combobox')) expect(box).toHaveAccessibleName(/^Heading number \d+, today this is$/);
    expect(within(cats()).getByRole('button', { name: 'Save 12 of 25 categories' })).toBeInTheDocument();
    expect(within(cats()).getAllByRole('button', { name: /^Save/ })).toHaveLength(1);
  });

  it('shows a very long heading without a break of the line', async () => {
    const long = 'A heading with a very long name '.repeat(8).trim();
    await page({ past: view({ headings: [heading('L', long, { shops: ['Another very long shop name '.repeat(6).trim()] })] }) });
    expect(within(cats()).getByRole('combobox', { name: `${long}, today this is` })).toBeInTheDocument();
  });

  describe('the headings he has answered', () => {
    const mixed = () =>
      view({
        headings: [
          heading('OPEN', 'Open one'),
          heading('FARES', 'Fares', { said: { no_cost: true }, shops: ['Bus'] }),
          heading('RENT', 'Rent', { said: { category: SUPPLIES }, years: [], rows: 0 }),
        ],
      });

    it('stand folded in one line, with Change, after the questions; only the unanswered are lines', async () => {
      await page({ past: mixed() });
      expect(cats()).toHaveTextContent('2 answered');
      expect(within(cats()).getAllByRole('combobox')).toHaveLength(1);
      expect(within(cats()).getByRole('button', { name: 'Change' })).toHaveAttribute('aria-expanded', 'false');
      expect(within(cats()).getByRole('button', { name: 'Save 0 of 1 category' })).toBeDisabled();
    });

    it('open with what he said, and save only what he changes', async () => {
      const { calls } = await page({ past: mixed() }, { set_headings: () => stored() });
      await userEvent.click(within(cats()).getByRole('button', { name: 'Change' }));
      expect(pick('Fares').value).toBe('none');
      expect(pick('Rent').value).toBe(`category:${SUPPLIES}`);
      expect(line('Rent')).not.toHaveTextContent('payments');
      expect(line('Rent')).not.toHaveTextContent('Years');
      expect(within(cats()).getByRole('group', { name: 'Your answers' })).toBeInTheDocument();
      expect(within(cats()).getByRole('button', { name: 'Save 0 of 3 categories' })).toBeDisabled();
      await userEvent.selectOptions(pick('Fares'), 'A new category: Fares');
      await userEvent.click(within(cats()).getByRole('button', { name: 'Save 1 of 3 categories' }));
      await flush();
      expect(sent(calls, 'set_headings')).toEqual([{ headings: [{ heading: 'FARES', to: { new: 'Fares' } }] }]);
      expect(within(cats()).queryByRole('group', { name: 'Your answers' })).toBeNull();
    });

    it('can be folded again', async () => {
      await page({ past: mixed() });
      await userEvent.click(within(cats()).getByRole('button', { name: 'Change' }));
      await userEvent.click(within(cats()).getByRole('button', { name: 'Fold' }));
      expect(within(cats()).getAllByRole('combobox')).toHaveLength(1);
    });

    it('are the whole part when all are answered, also from Settings, and are no question anywhere', async () => {
      await fromSettings({ past: view({ headings: mixed().headings.slice(1) }) });
      expect(cats()).toHaveTextContent('2 answered');
      expect(within(cats()).queryByRole('combobox')).toBeNull();
      expect(within(cats()).queryByRole('button', { name: /^Save/ })).toBeNull();
      expect(text()).toContain('Nothing is waiting for your answer.');
    });

    it('is no row of Needs review and no count when all are answered', async () => {
      await start({ past: view({ headings: mixed().headings.slice(1) }) });
      expect(screen.queryByText('Your past workbooks')).toBeNull();
    });

    it('counts only the unanswered in what the pane says is waiting', async () => {
      await start({ past: mixed() });
      expect(pane()).toHaveTextContent('would like to know what a heading in them means today.');
    });
  });

  it('puts the headings he has to choose first, then those HARVEST suggests, under a heading over the choices', async () => {
    await page({ past: everything() });
    const groups = within(cats()).getAllByRole('group');
    expect(groups.map((g) => g.getAttribute('aria-label'))).toEqual(['Please choose', 'HARVEST suggests']);
    expect(within(groups[0]).getAllByRole('combobox')).toHaveLength(1);
    expect(within(groups[0]).getByRole('combobox', { name: 'Kiln fees, today this is' })).toBeInTheDocument();
    expect(within(groups[1]).getAllByRole('combobox')).toHaveLength(3);
    expect(cats()).toHaveTextContent('Today this is');
    expect(cats()).not.toHaveTextContent('Means');
  });

  it('keeps a line in its group when he has chosen for it', async () => {
    await page({ past: everything() });
    await userEvent.selectOptions(pick('Kiln fees'), 'No cost of the business');
    expect(within(within(cats()).getByRole('group', { name: 'Please choose' })).getByRole('combobox', { name: 'Kiln fees, today this is' })).toHaveValue('none');
  });
});

describe('Costs on a personal card', () => {
  const card = () => part('Costs on a personal card');
  const see = (year = 2024) => within(card()).getByRole('button', { name: `See what changes in ${year}` });
  const look = async (year = 2024) => {
    await userEvent.click(see(year));
    await flush();
  };

  it('says for each year how many payments, and asks for no figures until he opens it', async () => {
    const { calls } = await page({ past: everything() });
    expect(card()).toHaveTextContent('Your workbooks list 4 payments of 2024 as costs, on a card you said is only personal.');
    expect(within(card()).getAllByRole('button').map((b) => b.textContent)).toEqual(['See what changes in 2024']);
    expect(card()).not.toHaveTextContent('Supplies was');
    expect(sent(calls, 'past_year')).toEqual([]);
  });

  it('says it for one payment', async () => {
    await page({ past: view({ again: [again(1)] }) });
    expect(card()).toHaveTextContent('Your workbooks list 1 payment of 2024 as a cost, on a card you said is only personal.');
  });

  it('works out the figures of the year when he opens it, and shows what changes and the two buttons', async () => {
    const { calls } = await page({ past: everything() });
    await look();
    expect(sent(calls, 'past_year')).toEqual([{ year: 2024 }]);
    expect(card()).toHaveTextContent('2024: Supplies was $1,210.00, will be $1,250.00.');
    expect(within(card()).getAllByRole('button').map((b) => b.textContent)).toEqual(['Put them under “To sort”', 'They are personal']);
  });

  it('says quietly that it is being worked out, and a second click does nothing', async () => {
    let done: (v: unknown) => void = () => {};
    const { calls } = await page({ past: everything() }, { past_year: () => new Promise((resolve) => (done = resolve)) });
    await userEvent.click(see());
    expect(within(card()).getByText('Working out what changes in 2024…')).toBeInTheDocument();
    expect(see()).toBeDisabled();
    fireEvent.click(see());
    expect(sent(calls, 'past_year')).toHaveLength(1);
    await act(async () => done(figures()));
    expect(within(card()).queryByText('Working out what changes in 2024…')).toBeNull();
    expect(card()).toHaveTextContent('2024: Supplies was $1,210.00, will be $1,250.00.');
  });

  it('says when no figure of the year changes', async () => {
    await page({ past: everything() }, { past_year: () => figures(1, { changes: [] }) });
    await look();
    expect(card()).toHaveTextContent('No figure of 2024 changes.');
  });

  it('reads the list again and says so when nothing is asked of the year any more', async () => {
    const { calls } = await page({ past: everything() }, { past_year: () => null });
    const before = sent(calls, 'past').length;
    await look();
    expect(card()).toHaveTextContent('Nothing is asked about 2024 any more.');
    expect(sent(calls, 'past').length).toBeGreaterThan(before);
    expect(within(card()).queryByRole('button', { name: 'They are personal' })).toBeNull();
  });

  it('says that it cannot show it, and can be tried again', async () => {
    let answer: unknown = { code: 'fault' };
    const { calls } = await page({ past: everything() }, { past_year: () => answer });
    await look();
    expect(within(card()).getByRole('alert')).toHaveTextContent('HARVEST cannot show this right now.');
    answer = figures();
    await userEvent.click(within(card()).getByRole('button', { name: 'Try again' }));
    await flush();
    expect(sent(calls, 'past_year')).toHaveLength(2);
    expect(card()).toHaveTextContent('2024: Supplies was $1,210.00, will be $1,250.00.');
  });

  it('says that it cannot show it when the call is lost', async () => {
    await page({ past: everything() }, { past_year: () => { throw new Error('lost'); } });
    await look();
    expect(within(card()).getByRole('alert')).toHaveTextContent('HARVEST cannot show this right now.');
  });

  it('opens one year at a time, for each year that has payments', async () => {
    const { calls } = await page({ past: view({ again: [again(2, 2024), again(3, 2023)] }) }, { past_year: (a) => figures(Number(a.year) === 2023 ? 3 : 2, { year: a.year as number }) });
    expect(within(card()).getAllByRole('listitem')).toHaveLength(2);
    await look(2023);
    expect(sent(calls, 'past_year')).toEqual([{ year: 2023 }]);
    const [first, second] = within(card()).getAllByRole('listitem');
    expect(second).toHaveTextContent('3 payments of 2023');
    expect(within(second).getByRole('button', { name: 'They are personal' })).toHaveAccessibleDescription(/3 payments of 2023/);
    expect(within(first).queryByRole('button', { name: 'They are personal' })).toBeNull();
  });

  it('puts them under "To sort" with the figures he read, and says it, with Undo', async () => {
    const { calls } = await page({ past: everything() }, { say_again: () => stored([change('1210.00', '1250.00')]) });
    await look();
    await userEvent.click(within(card()).getByRole('button', { name: 'Put them under “To sort”' }));
    await flush();
    expect(sent(calls, 'say_again')).toEqual([{ year: 2024, charges: figures().charges, ask: true, seen: 'abcd0123' }]);
    expect(say()).toHaveTextContent('4 payments of 2024 are now under “To sort”.');
    expect(say()).toHaveTextContent('2024: Supplies was $1,210.00, became $1,250.00.');
    expect(within(say()!).getByRole('button', { name: 'Undo' })).toBeInTheDocument();
  });

  it('says they are personal, and that HARVEST will not ask again', async () => {
    const { calls } = await page({ past: view({ again: [again(1)] }) }, { say_again: () => stored(), past_year: () => figures(1) });
    await look();
    await userEvent.click(within(card()).getByRole('button', { name: 'They are personal' }));
    await flush();
    expect(sent(calls, 'say_again')).toEqual([{ year: 2024, charges: ['urn:harvest:txn/1'], ask: false }]);
    expect(say()).toHaveTextContent('1 payment of 2024 is personal. HARVEST will not ask about it again.');
  });

  it('shows the figures anew when they have moved since he looked, and stores only when he says yes', async () => {
    let first = true;
    const { calls } = await page({ past: everything() }, {
      say_again: (args) => {
        if (first) {
          first = false;
          return { code: 'also_changes', changes: [change('1210.00', '1300.00')], seen: 'new0001' };
        }
        return args.seen === 'new0001' ? stored([change('1210.00', '1300.00')]) : { code: 'also_changes', changes: [], seen: 'x' };
      },
    });
    await look();
    await userEvent.click(within(card()).getByRole('button', { name: 'Put them under “To sort”' }));
    await flush();
    expect(screen.getByRole('heading', { level: 3, name: 'This also changes 2024, which you have worked on' })).toBeInTheDocument();
    expect(text()).toContain('2024: Supplies was $1,210.00, will be $1,300.00.');
    expect(say()).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Yes, change 2024 too' }));
    await flush();
    expect(sent(calls, 'say_again').map((a) => a.seen)).toEqual(['abcd0123', 'new0001']);
    expect(say()).toHaveTextContent('4 payments of 2024 are now under “To sort”.');
  });

  it('starts again from the count when the count of the year changed', async () => {
    const data = { past: everything() };
    await page(data, { choose_books: () => stored() });
    await look();
    data.past = { ...data.past, again: [again(5)] };
    // A click elsewhere reads the list again.
    await userEvent.click(within(part('Which year is it?')).getByRole('button', { name: 'Save 2 years' }));
    await flush();
    expect(card()).toHaveTextContent('Your workbooks list 5 payments of 2024');
    expect(within(card()).getAllByRole('button').map((b) => b.textContent)).toEqual(['See what changes in 2024']);
  });
});

describe('while he works', () => {
  const years = () => part('Which year is it?');
  const cats = () => part('Your categories');

  it('keeps what he chose over a kill of the app', async () => {
    const { kept } = await page({ past: everything() });
    await userEvent.selectOptions(within(years()).getByRole('combobox', { name: 'Year of ledger.xlsx' }), '2018');
    await userEvent.selectOptions(within(cats()).getByRole('combobox', { name: 'Kiln fees, today this is' }), 'No cost of the business');
    await userEvent.click(within(years()).getByRole('checkbox', { name: 'costs 2021.xlsx is not a workbook of mine' }));
    const saved = kept();
    expect(saved.drafts.map((d) => d.code).sort()).toEqual(['past:headings', 'past:years']);
    cleanup();
    await page({ past: everything() }, {}, { kept: { year: 2031, drafts: saved.drafts } });
    expect((within(years()).getByRole('combobox', { name: 'Year of ledger.xlsx' }) as HTMLSelectElement).value).toBe('2018');
    expect(within(years()).getByRole('checkbox', { name: 'costs 2021.xlsx is not a workbook of mine' })).toBeChecked();
    expect((within(cats()).getByRole('combobox', { name: 'Kiln fees, today this is' }) as HTMLSelectElement).value).toBe('none');
  });

  it('has the draft gone once stored', async () => {
    const { kept } = await page({ past: everything() }, { choose_books: () => stored() });
    await userEvent.selectOptions(within(years()).getByRole('combobox', { name: 'Year of ledger.xlsx' }), '2018');
    expect(kept().drafts.map((d) => d.code)).toEqual(['past:years']);
    await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 years' }));
    await flush();
    expect(kept().drafts).toEqual([]);
  });

  it('does not store by leaving a field, or by going away', async () => {
    const { calls } = await page({ past: everything() });
    await userEvent.selectOptions(within(years()).getByRole('combobox', { name: 'Year of ledger.xlsx' }), '2018');
    await userEvent.tab();
    await press('Back to Needs review');
    expect(sent(calls, 'choose_books')).toEqual([]);
    expect(sent(calls, 'set_headings')).toEqual([]);
    expect(sent(calls, 'say_again')).toEqual([]);
  });

  it('turns every button off while a command is out', async () => {
    let done: (v: unknown) => void = () => {};
    await page({ past: everything() }, { choose_books: () => new Promise((resolve) => (done = resolve)) });
    await userEvent.click(within(part('Costs on a personal card')).getByRole('button', { name: 'See what changes in 2024' }));
    await flush();
    await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 years' }));
    expect(within(cats()).getByRole('button', { name: 'Save 3 of 4 categories' })).toBeDisabled();
    expect(within(part('Costs on a personal card')).getByRole('button', { name: 'They are personal' })).toBeDisabled();
    await act(async () => done(stored()));
  });

  it('shows a refusal under the part it came from, and keeps what he chose', async () => {
    await page({ past: everything() }, { set_headings: () => ({ code: 'not_stored' }) });
    await userEvent.selectOptions(within(cats()).getByRole('combobox', { name: 'Kiln fees, today this is' }), 'No cost of the business');
    await userEvent.click(within(cats()).getByRole('button', { name: 'Save 4 categories' }));
    await flush();
    expect(within(cats()).getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
    expect((within(cats()).getByRole('combobox', { name: 'Kiln fees, today this is' }) as HTMLSelectElement).value).toBe('none');
  });

  it('keeps what he chose in the other part while a save is on its way, and after it was refused', async () => {
    let release: (v: unknown) => void = () => {};
    await page({ past: everything() }, { choose_books: () => new Promise((resolve) => (release = resolve)), set_headings: () => ({ code: 'not_stored' }) });
    const kiln = () => within(cats()).getByRole('combobox', { name: 'Kiln fees, today this is' }) as HTMLSelectElement;
    await userEvent.selectOptions(kiln(), 'No cost of the business');
    await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 years' }));
    expect(kiln().value).toBe('none');
    await act(async () => release({ code: 'not_stored' }));
    await flush();
    expect(within(years()).getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
    expect(kiln().value).toBe('none');
    expect(kiln()).toBeEnabled();
    // And the other way round: a refused save of the headings leaves his years.
    await userEvent.selectOptions(within(years()).getByRole('combobox', { name: 'Year of ledger.xlsx' }), '2018');
    await userEvent.click(within(cats()).getByRole('button', { name: 'Save 4 categories' }));
    await flush();
    expect(within(cats()).getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
    expect((within(years()).getByRole('combobox', { name: 'Year of ledger.xlsx' }) as HTMLSelectElement).value).toBe('2018');
  });

  it('looks whether it was saved when the app has a fault of its own, for each part', async () => {
    const data = { past: everything() };
    await page(data, {
      say_again: () => ((data.past = { ...data.past, again: [] }), { code: 'fault' }),
      set_headings: () => ({ code: 'fault' }),
      choose_books: () => ({ code: 'fault' }),
    });
    await userEvent.click(within(part('Costs on a personal card')).getByRole('button', { name: 'See what changes in 2024' }));
    await flush();
    await userEvent.click(within(part('Costs on a personal card')).getByRole('button', { name: 'They are personal' }));
    await flush();
    expect(say()).toHaveTextContent('It was saved.');
    // Nothing of the others is there: they say it was not.
    await userEvent.click(within(cats()).getByRole('button', { name: 'Save 3 of 4 categories' }));
    await flush();
    expect(within(cats()).getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
    await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 years' }));
    await flush();
    expect(within(years()).getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
  });

  it('says it was saved when the look finds that the headings and years are answered', async () => {
    const data = { past: everything() };
    await page(data, {
      set_headings: () => ((data.past = { ...data.past, headings: [] }), { code: 'fault' }),
      choose_books: () => ((data.past = { ...data.past, books: data.past.books.map((b) => ({ ...b, year: b.year ?? b.proposed })) }), { code: 'fault' }),
    });
    await userEvent.click(within(years()).getByRole('button', { name: 'Save 2 years' }));
    await flush();
    expect(say()).toHaveTextContent('It was saved.');
    await userEvent.selectOptions(within(cats()).getByRole('combobox', { name: 'Kiln fees, today this is' }), 'No cost of the business');
    await userEvent.click(within(cats()).getByRole('button', { name: 'Save 4 categories' }));
    await flush();
    expect(say()).toHaveTextContent('It was saved.');
  });

  it('says plainly that the workbooks are still being read, and keeps what he chose', async () => {
    await page({ past: everything() }, { say_again: () => ({ code: 'reading_books' }) });
    await userEvent.click(within(part('Costs on a personal card')).getByRole('button', { name: 'See what changes in 2024' }));
    await flush();
    await userEvent.click(within(part('Costs on a personal card')).getByRole('button', { name: 'Put them under “To sort”' }));
    await flush();
    expect(within(part('Costs on a personal card')).getByRole('alert')).toHaveTextContent('HARVEST is still reading your workbooks. Nothing was changed. Please try again in a moment.');
    expect(say()).toBeNull();
  });

  it('shows two headings that read the same after the cut as they are sent, each with its own field', async () => {
    const cut = 'A very long heading that was cut after many words of it';
    await page({ past: view({ headings: [heading('H1', `${cut} #1`), heading('H2', `${cut} #2`)] }) });
    expect(within(cats()).getByRole('combobox', { name: `${cut} #1, today this is` })).toBeInTheDocument();
    expect(within(cats()).getByRole('combobox', { name: `${cut} #2, today this is` })).toBeInTheDocument();
  });

  it('does not move under his hand when more is read, says so, and has a button to see it', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const data = { past: everything() };
    const state = books({ todo: todo(), year: year(), years: [2031], status: quiet() });
    await review(state, { past: () => data.past });
    await press('Look at your workbooks');
    data.past = { ...everything(), headings: [heading('NEWHEAD', 'Brand new'), ...everything().headings] };
    state.status = quiet({ read: 90, found: 90, stored: 90 });
    await act(() => vi.advanceTimersByTimeAsync(1100));
    await act(() => vi.advanceTimersByTimeAsync(100));
    expect(text()).toContain('There is more to ask than when you started.');
    expect(within(cats()).queryByRole('combobox', { name: 'Brand new, today this is' })).toBeNull();
    await userEvent.click(screen.getByRole('button', { name: 'Show it' }));
    await act(() => vi.advanceTimersByTimeAsync(100));
    expect(within(cats()).getByRole('combobox', { name: 'Brand new, today this is' })).toBeInTheDocument();
  });
});

describe('Tab order and names', () => {
  it('reaches every control in reading order, each with a name', async () => {
    await page({ past: everything() });
    const controls = [...document.querySelectorAll<HTMLElement>('.workbooks button, .workbooks select, .workbooks input')];
    expect(controls.length).toBeGreaterThan(10);
    for (const control of controls) {
      expect(control.tabIndex).toBeGreaterThanOrEqual(0);
      expect(control).toHaveAccessibleName();
    }
    const order = controls.map((c) => c.closest('section')?.getAttribute('aria-labelledby') ?? '');
    // The way back, then the three parts.
    expect(order.filter((id, i) => id !== order[i - 1])).toHaveLength(4);
  });
});

describe('what the page works out from past()', () => {
  it('asks only for a workbook of his without a year, for a heading, or for payments', () => {
    expect(asksOf(view())).toBe(false);
    expect(asksOf(view({ books: [book(D1, 'a', { year: 2020 }), book(D2, 'b', { not_mine: true })] }))).toBe(false);
    expect(asksOf(view({ books: [book(D1, 'a')] }))).toBe(true);
    expect(asksOf(view({ headings: [heading('A', 'A')] }))).toBe(true);
    expect(asksOf(view({ headings: [heading('A', 'A', { said: { category: SUPPLIES } }), heading('B', 'B', { said: { no_cost: true } })] }))).toBe(false);
    expect(asksOf(view({ again: [again()] }))).toBe(true);
  });

  it('knows where a proposal comes from, as the app says it', () => {
    expect(proposalOf(book(D1, 'costs 2021.xlsx', { proposed: 2021, proposed_from: 'name' }))).toEqual({ year: 2021, from: 'name' });
    expect(proposalOf(book(D1, 'ledger.xlsx', { proposed: 2021 }))).toEqual({ year: 2021, from: 'dates' });
    expect(proposalOf(book(D1, 'ledger.xlsx'))).toBeNull();
  });

  it('reads his answer as a choice', () => {
    expect(saidChoice(heading('A', 'A'))).toBe('');
    expect(saidChoice(heading('A', 'A', { said: { category: SUPPLIES } }))).toBe(`category:${SUPPLIES}`);
    expect(saidChoice(heading('A', 'A', { said: { no_cost: true } }))).toBe('none');
  });

  it('reads a choice into what is sent', () => {
    expect(meaningOf('')).toBeUndefined();
    expect(meaningOf('later')).toBeUndefined();
    expect(meaningOf('none')).toBeNull();
    expect(meaningOf('new:Rent')).toEqual({ new: 'Rent' });
    expect(meaningOf('category:urn:x/1')).toEqual({ category: 'urn:x/1' });
  });

  it('follows proposals, and says which headings come together', () => {
    const lines = [heading('A', 'Alpha', { proposed: { as: 'B' } }), heading('B', 'Beta', { proposed: { category: 'c' } })];
    expect(proposedChoice(lines[0], lines)).toBe('category:c');
    expect(proposedChoice(heading('Z', 'Zed'), lines)).toBe('');
    const choice = (l: HeadingLine) => proposedChoice(l, lines);
    expect(together(lines, choice).get('A')).toEqual(['Beta']);
    expect(together(lines, () => 'none').size).toBe(0);
  });
});

describe('the notes that say what was saved', () => {
  it('read as English with one and with many', () => {
    expect([1, 2, 12].map((n) => WB.storedHeadings(n))).toEqual(['Saved: what 1 heading means.', 'Saved: what 2 headings mean.', 'Saved: what 12 headings mean.']);
    expect([1, 2].map((n) => WB.storedYears(n))).toEqual(['Saved: the year of 1 workbook.', 'Saved: the year of 2 workbooks.']);
  });
});
