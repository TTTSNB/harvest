// W3 task 7: the list of questions.
import { act, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import filing from './contract/filing.json';
import type { FilingCode, TodoView } from './ipc';
import {
  books, flush, go, item, pane, paneHeading, pay, press, queue, review, row, rowNames, sent, shop, todo, usual, year,
} from './reviewing';
import { quiet, STATUS } from './testing';

// The page of one payment is task 12's: a stand-in says which payment it was handed.
vi.mock('./screens/detail/Detail', () => ({ Detail: (p: { charge: string }) => <h1>Detail of {p.charge}</h1> }));

afterEach(() => vi.useRealTimers());

const SINGLE: FilingCode[] = [
  'which_payment', 'filed_twice', 'filed_but_moved', 'pay_or_moved', 'not_mine', 'not_shown', 'waiting_paper', 'no_paper',
  'rules_differ', 'payee', 'no_name', 'held', 'file_question', 'waiting_answer',
];
const every = (): TodoView =>
  todo({
    first: [
      item('whose_account', [pay('t1')], { account: 'urn:harvest:account/1' }),
      item('whose_card', [pay('t2')], { account: 'urn:harvest:account/1', ending: '8820' }),
      item('own_return'),
      item('which_source', [pay('t3', '5.00', 'SOURCE CO')]),
      item('route', [pay('t4', '5.00', 'ROUTE CO')]),
    ],
    app_names: [{ code: 'app_name', app: 'a', account: 'b', carrier: 'PAYAPP', example: [], pairs: [[pay('t5', '7.00', 'PAIR CO'), pay('t6', '7.00', 'PAYAPP')]], frees: 2 }],
    suggested: [shop([pay('s1', '30.00', 'USUAL HARDWARE')], usual())],
    groups: [shop([pay('g1', '20.00', 'NEW MARKET')])],
    then: SINGLE.map((code, i) => item(code, [pay(`n${i}`, '1.00', `SINGLE ${code}`)])),
  });

const headings = () => [...queue().querySelectorAll('th[scope="rowgroup"]')].map((th) => th.textContent);

describe('the order of the questions', () => {
  it('has the five sections, each question of every kind in its place', async () => {
    await review(books({ todo: every() }));
    expect(headings()).toEqual([
      'Your accounts', 'Payments that belong together', 'Shops you have filed before', 'Other shops, the most money first', 'Single payments',
    ]);
    expect(rowNames()).toEqual([
      'Your accounts and cards', 'Your rental and its tax return', 'SOURCE CO', 'PAIR CO', 'ROUTE CO', 'USUAL HARDWARE', 'NEW MARKET',
      ...SINGLE.map((code) => `SINGLE ${code}`),
    ]);
  });

  it('has a row for every question of the contract', async () => {
    const list = filing.todo as unknown as TodoView;
    await review(books({ todo: list }));
    const asked = [...list.first, ...list.then].map((i) => (i.code === 'whose_card' ? 'whose_account' : i.code));
    const rows = [...queue().querySelectorAll('tr[data-row]')].map((tr) => tr.getAttribute('data-code'));
    for (const code of [...asked, ...(list.app_names.length ? ['app_name'] : []), 'suggested', 'shop']) expect(rows).toContain(code);
  });

  it('leaves out a section with nothing in it, and names a row without a printed name by what it asks', async () => {
    await review(books({ todo: todo({ then: [item('no_name', [{ id: 'n', date: '2031-01-01', amount: '1.00', account: 'a' }])] }) }));
    expect(headings()).toEqual(['Single payments']);
    expect(rowNames()).toEqual(['No name on the statement']);
  });

  it('shows of a shop the payments, the money, the word and why', async () => {
    const suggested = [shop([pay('s1', '30.00', 'OLD NAME', '2031-01-01'), pay('s2', '-5.00', 'USUAL HARDWARE', '2031-02-01')], usual())];
    const groups = [
      shop([pay('g1', '-20.00', 'REFUNDS')], { kind: 'once', used: 'personal' }),
      shop([pay('g2', '2.00', 'MIXED')], { kind: 'mixed' }),
    ];
    await review(books({ todo: todo({ suggested, groups }) }));
    const cells = (name: string) => [...row(name).querySelectorAll('td')].slice(1).map((td) => td.textContent);
    expect(cells('USUAL HARDWARE')).toEqual(['2', '$25.00 net', 'Suggested', 'Supplies', 'Filed 3 times under Supplies']);
    expect(cells('REFUNDS')).toEqual(['1', '$20.00 received', 'Needs your answer', 'Personal', 'Filed as Personal last time']);
    expect(cells('MIXED')).toEqual(['1', '$2.00', 'Needs your answer', '', 'Filed in different ways']);
  });
});

describe('how far he is', () => {
  it('says the share the app gave, with the mark, and how many questions are left and put off', async () => {
    const then = Array.from({ length: 14 }, (_, i) => item('no_name', [pay(`n${i}`)]));
    const later = then.slice(0, 6).map((i) => ({ code: 'no_name', first: i.charges![0].id, seen: [i.charges![0].id] }));
    await review(books({ todo: todo({ then }), kept: { later } }));
    expect(screen.getByRole('progressbar', { name: '32% sorted, 90% is enough' })).toHaveAttribute('value', '32');
    expect(screen.getByText('Money sorted: 32%')).toBeInTheDocument();
    expect(screen.getByText('14 questions left, 6 of them put off')).toBeInTheDocument();
    expect(rowNames()).toHaveLength(8);
  });

  it('tells a first-timer where to start, and not after his first answer', async () => {
    const data = books({ todo: every() });
    await review(data);
    expect(screen.getByText(/^Start with the first line and go down/)).toBeInTheDocument();
  });

  it('keeps that line away once he has answered', async () => {
    await review(books({ todo: every(), kept: { clicks: [{ id: 'c', at: 1, line: 'Filed 1 payment.' }] } }));
    expect(screen.queryByText(/^Start with the first line/)).not.toBeInTheDocument();
  });

  const STOP = /^90% of this year’s money is sorted, so you can stop here\./;
  it.each([[89, false], [90, true], [97, true]])('at %i% says whether he may stop', async (share, said) => {
    await review(books({ todo: every(), year: year({ share }) }));
    expect(screen.queryByText(STOP) !== null).toBe(said);
  });

  it('says it in one sentence, the rest behind a link, and aloud once', async () => {
    const { kept } = await review(books({ todo: every(), year: year({ share: 91, papers: false }) }));
    const line = screen.getByText(STOP).closest('p')!;
    expect(line).not.toHaveTextContent('Still open');
    expect(line).toHaveAttribute('role', 'status');
    await press('What is still open');
    expect(line).toHaveTextContent('Still open: 3 payments, $46.90 paid out and $3.10 received.');
    expect(line).toHaveTextContent('Some statements are still missing. Overview lists them.');
    await go(/^Settings/);
    await go(/^Needs review/);
    expect(screen.getByText(STOP).closest('p')).not.toHaveAttribute('role');
    expect(kept().filter.stop).toBe('2031');
  });

  it('never has two notices together', async () => {
    const data = books({ todo: every(), year: year({ share: 91 }) });
    await review(data);
    expect(screen.queryByText(/^Start with the first line/)).not.toBeInTheDocument();
    expect(document.querySelectorAll('.review-screen .notice')).toHaveLength(1);
  });

  it('says of the reading before anything else', async () => {
    await review(books({ todo: every(), year: year({ share: 91 }), status: quiet({ ...STATUS[0], to_read: 2 }) }));
    expect(document.querySelectorAll('.review-screen .notice')).toHaveLength(1);
    expect(screen.getByText(/^HARVEST is still reading 2 files/)).toBeInTheDocument();
  });

  it('says it aloud again when the share reaches 90 anew', async () => {
    const { kept } = await review(books({ todo: every(), year: year({ share: 80 }), kept: { filter: { stop: '2031' } } }));
    expect(screen.queryByText(STOP)).not.toBeInTheDocument();
    await go(/^Settings/);
    expect(kept().filter.stop).toBeUndefined();
  });
});

describe('a queue with nothing to answer', () => {
  it.each([
    [{ sorted: true }, 'Everything of 2031 is sorted.'],
    [{ sorted: false }, 'No question is left. Overview shows what 2031 still waits for.'],
  ])('says which it is: %o', async (more, words) => {
    await review(books({ year: year(more) }));
    expect(screen.getByText(words)).toBeInTheDocument();
  });

  it('leads to Overview', async () => {
    await review(books());
    expect(screen.queryByText(/Everything of/)).not.toBeInTheDocument();
    await press('Open Overview');
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Overview');
  });

  it('shows what he put off when that is all there is', async () => {
    const then = [item('no_name', [pay('a', '1.00', 'ONE')]), item('payee', [pay('b', '1.00', 'TWO')])];
    const later = [{ code: 'no_name', first: 'a', seen: ['a'] }, { code: 'payee', first: 'b', seen: ['b'] }];
    await review(books({ todo: todo({ then }), year: year({ sorted: true }), kept: { later } }));
    expect(screen.getByText('Nothing is left but the 2 questions you put off.')).toBeInTheDocument();
    expect(screen.queryByText(/Everything of/)).not.toBeInTheDocument();
    await press('Show them');
    expect(rowNames()).toEqual(['ONE', 'TWO']);
  });
});

describe('filters', () => {
  const data = () =>
    books({ todo: every(), kept: { later: [{ code: 'shop', first: 'g1', seen: ['g1'] }] } });

  it('shows one part, with the number of each', async () => {
    await review(data());
    const show = screen.getByRole('group', { name: 'Show' });
    expect(within(show).getAllByRole('button').map((b) => b.textContent)).toEqual([
      `All ${SINGLE.length + 7}`, 'Suggested 1', `Needs your answer ${SINGLE.length + 5}`, 'Decide later 1',
    ]);
    await press('Suggested 1');
    expect(rowNames()).toEqual(['USUAL HARDWARE']);
    expect(screen.getByRole('button', { name: 'Suggested 1' })).toHaveAttribute('aria-pressed', 'true');
    expect(paneHeading()).toHaveTextContent('USUAL HARDWARE');
    await press('Decide later 1');
    expect(rowNames()).toEqual(['NEW MARKET']);
  });

  it('finds a shop by what he types, and says when none matches', async () => {
    await review(data());
    const find = screen.getByRole('searchbox', { name: 'Filter by shop' });
    await userEvent.type(find, 'usual');
    expect(rowNames()).toEqual(['USUAL HARDWARE']);
    await userEvent.type(find, 'zzz');
    expect(screen.getByText('No question here matches.')).toBeInTheDocument();
  });

  it('is as he left it after he has been elsewhere', async () => {
    await review(data());
    await press('Suggested 1');
    await go(/^Settings/);
    await go(/^Needs review/);
    expect(rowNames()).toEqual(['USUAL HARDWARE']);
  });
});

describe('a question he put off', () => {
  const groups = [shop([pay('g1', '1.00', 'NEW MARKET'), pay('g2', '2.00', 'NEW MARKET')])];

  it('comes back when the shop has a new payment, and says so', async () => {
    await review(books({ todo: todo({ groups }), kept: { later: [{ code: 'shop', first: 'g1', seen: ['g1'] }] } }));
    expect(rowNames()).toEqual(['NEW MARKET1 new payment since']);
    expect(screen.getByText('1 question left')).toBeInTheDocument();
  });

  it('moves to its filter and the next question opens; it can be taken back', async () => {
    const two = [...groups, shop([pay('h', '1.00', 'SECOND')])];
    const { kept } = await review(books({ todo: todo({ groups: two }) }));
    await userEvent.click(within(pane()).getByRole('button', { name: 'Decide later' }));
    await flush();
    expect(rowNames()).toEqual(['SECOND']);
    expect(paneHeading()).toHaveTextContent('SECOND');
    expect(paneHeading()).toHaveFocus();
    await press('Decide later 1');
    await userEvent.click(within(pane()).getByRole('button', { name: 'Bring it back' }));
    await flush();
    await press(/^All/);
    expect(rowNames()).toEqual(['NEW MARKET', 'SECOND']);
    expect(kept().later).toEqual([]);
  });

  it('is put off again with the payments it has now', async () => {
    const { kept } = await review(books({ todo: todo({ groups }), kept: { later: [{ code: 'shop', first: 'g1', seen: ['g1'] }] } }));
    await userEvent.click(within(pane()).getByRole('button', { name: 'Decide later' }));
    await go(/^Settings/);
    expect(kept().later).toEqual([{ code: 'shop', first: 'g1', seen: ['g1', 'g2'] }]);
  });
});

describe('keyboard and the pane', () => {
  const groups = ['ONE', 'TWO', 'THREE'].map((name) => shop([pay(name, '1.00', name)]));

  it('has one stop for Tab, moves with the arrows, opens with Enter and returns with Escape', async () => {
    await review(books({ todo: todo({ groups }) }));
    expect(paneHeading()).toHaveTextContent('ONE');
    expect([...queue().querySelectorAll('tr[data-row]')].map((tr) => tr.getAttribute('tabindex'))).toEqual(['0', '-1', '-1']);
    row('ONE').focus();
    await userEvent.keyboard('{ArrowDown}');
    expect(row('TWO')).toHaveFocus();
    await userEvent.keyboard('{End}');
    expect(row('THREE')).toHaveFocus();
    await userEvent.keyboard('{Home}{PageDown}{PageUp}{ArrowDown}');
    expect(row('TWO')).toHaveFocus();
    expect(paneHeading()).toHaveTextContent('ONE');
    await userEvent.keyboard('{Enter}');
    expect(paneHeading()).toHaveTextContent('TWO');
    expect(paneHeading()).toHaveFocus();
    expect(row('TWO')).toHaveAttribute('aria-selected', 'true');
    await userEvent.keyboard('{Escape}');
    expect(row('TWO')).toHaveFocus();
  });

  it('opens a row that is clicked, has Back to the list and Next question, and keeps the place', async () => {
    const { kept } = await review(books({ todo: todo({ groups }) }));
    await userEvent.click(row('TWO'));
    expect(paneHeading()).toHaveTextContent('TWO');
    expect(screen.getByTestId('review')).toHaveClass('picked');
    await press('Next question');
    expect(paneHeading()).toHaveTextContent('THREE');
    await press('Next question');
    expect(paneHeading()).toHaveTextContent('ONE');
    await press('Back to the list');
    expect(screen.getByTestId('review')).not.toHaveClass('picked');
    await userEvent.click(row('THREE'));
    await go(/^Settings/);
    await go(/^Needs review/);
    expect(paneHeading()).toHaveTextContent('THREE');
    expect(kept().row).toEqual({ code: 'shop', first: 'THREE' });
  });

  it('opens the next one in order when the kept question is gone', async () => {
    await review(books({ todo: todo({ groups }), kept: { row: { code: 'shop', first: 'gone' }, filter: { 'at 2031': '1' } } }));
    expect(paneHeading()).toHaveTextContent('TWO');
  });

  it('says of a question it cannot ask yet what it is, with its payments, and opens the statement', async () => {
    // A code no pane of its own answers: `list_ends` is asked on Overview, never as a row, but one
    // that came here still is shown as what it is, and can be put off.
    await review(books({ todo: todo({ then: [item('list_ends', [pay('p', '-12.50', 'PAYER', '2031-03-04')])] }) }));
    expect(pane()).toHaveTextContent('This screen is not ready yet.');
    expect(pane()).toHaveTextContent('Mar 4, 2031');
    expect(pane()).toHaveTextContent('$12.50 received');
    expect(pane()).not.toHaveTextContent('+$');
    expect(pane()).toHaveTextContent('Checking 4417');
    await userEvent.click(within(pane()).getByRole('button', { name: 'See it on the statement: Mar 4, 2031, $12.50 received' }));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Detail of p');
  });

  it('has no Decide later for the accounts', async () => {
    await review(books({ todo: todo({ first: [item('whose_account', [pay('t')])] }) }));
    expect(paneHeading()).toHaveTextContent('Your accounts and cards');
    expect(within(pane()).queryByRole('button', { name: 'Decide later' })).not.toBeInTheDocument();
  });
});

describe('the list does not move under his hand', () => {
  it('waits with new files while something of his is on the open question', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const data = books({
      todo: todo({ groups: [shop([pay('g', '1.00', 'OLD')])] }),
      kept: { drafts: [{ code: 'shop', first: 'g', typed: { name: 'half' }, chose: {}, unticked: [] }] },
    });
    await review(data);
    data.todo = todo({ groups: [shop([pay('z', '9.00', 'NEWER')]), ...data.todo.groups] });
    data.status = quiet({ read: 90, found: 90, stored: 90 });
    await act(() => vi.advanceTimersByTimeAsync(1100));
    await act(() => vi.advanceTimersByTimeAsync(100));
    expect(screen.getByText('There are new questions.')).toBeInTheDocument();
    expect(rowNames()).toEqual(['OLD']);
    await userEvent.click(screen.getByRole('button', { name: 'Show them' }));
    await act(() => vi.advanceTimersByTimeAsync(100));
    expect(rowNames()).toEqual(['NEWER', 'OLD']);
    expect(paneHeading()).toHaveTextContent('OLD');
  });
});

describe('a question he is only reading', () => {
  it('is held when new files are read', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const data = books({ todo: todo({ groups: [shop([pay('g', '1.00', 'OLD')])] }) });
    await review(data);
    data.todo = todo({ groups: [shop([pay('z', '9.00', 'NEWER')])] });
    data.status = quiet({ read: 90, found: 90, stored: 90 });
    await act(() => vi.advanceTimersByTimeAsync(1100));
    await act(() => vi.advanceTimersByTimeAsync(100));
    expect(screen.getByText('There are new questions.')).toBeInTheDocument();
    expect(paneHeading()).toHaveTextContent('OLD');
  });
});

describe('his place in each year', () => {
  const of = (year: number) => todo({ year, groups: [shop([pay(`a${year}`, '1.00', `ONE ${year}`)]), shop([pay(`b${year}`, '1.00', `TWO ${year}`)])] });
  const turn = async (to: string) => {
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Tax year' }), to);
    await flush();
  };

  it('is there when he turns back', async () => {
    await review(books({ years: [2030, 2031], kept: { year: 2031 } }), { todo: (a) => of(a.year as number) });
    await userEvent.click(row('TWO 2031'));
    await turn('2030');
    expect(paneHeading()).toHaveTextContent('ONE 2030');
    await turn('2031');
    expect(paneHeading()).toHaveTextContent('TWO 2031');
  });
});

describe('a search', () => {
  const groups = ['ONE', 'TWO', 'THREE'].map((name) => shop([pay(name, '1.00', name)]));

  it('says how many are shown, can be cleared, and leaves his place', async () => {
    await review(books({ todo: todo({ groups }) }));
    await userEvent.click(row('THREE'));
    expect(screen.queryByText(/ shown$/)).not.toBeInTheDocument();
    await userEvent.type(screen.getByRole('searchbox', { name: 'Filter by shop' }), 'one');
    expect(screen.getByText('1 of 3 shown')).toBeInTheDocument();
    await press('Clear the search');
    expect(rowNames()).toHaveLength(3);
    expect(paneHeading()).toHaveTextContent('THREE');
  });
});

describe('special years', () => {
  it('has nothing to sort before the first statement', async () => {
    await review(books({ years: [] }), { year: () => ({ code: 'empty_year' }), todo: () => ({ code: 'empty_year' }), add_files: () => ({ code: 'started' }) });
    expect(screen.getByText('Nothing to sort yet. Add your statements first.')).toBeInTheDocument();
    await userEvent.click(within(screen.getByRole('main')).getByRole('button', { name: 'Add documents' }));
    await flush();
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Documents');
  });

  it('offers a year that has something, when this one has nothing', async () => {
    const of = (args: Record<string, unknown>, full: unknown) => (args.year === 2029 ? { code: 'empty_year' } : full);
    await review(books({ years: [2028, 2029], kept: { year: 2029 } }), { todo: (a) => of(a, todo()), year: (a) => of(a, year()) });
    expect(screen.getByText('Nothing is recorded for 2029 yet.')).toBeInTheDocument();
    await press('Open 2028');
    expect((screen.getByRole('combobox', { name: 'Tax year' }) as HTMLSelectElement).value).toBe('2028');
  });

  it('says when the statements show no payments', async () => {
    await review(books({ year: year({ places: [], share: null }) }));
    expect(screen.getByText('The statements of 2031 show no payments.')).toBeInTheDocument();
    expect(screen.queryByRole('progressbar')).not.toBeInTheDocument();
  });

  it.each([
    [{ to_read: 2, adding: false }, 'HARVEST is still reading 2 files. You can start already. New questions are added below.'],
    [{ to_read: 0, adding: true }, 'HARVEST is still reading your files. You can start already. New questions are added below.'],
  ])('says that files are still being read: %o', async (more, words) => {
    await review(books({ todo: every(), status: quiet({ ...STATUS[0], ...more }) }));
    expect(screen.getByText(words)).toBeInTheDocument();
  });

  it('says it cannot show the list, and tries again', async () => {
    let broken = true;
    await review(books(), { todo: () => (broken ? { code: 'unreadable' } : every()) });
    expect(screen.getByText('HARVEST cannot show this right now.')).toBeInTheDocument();
    broken = false;
    await press('Try again');
    expect(rowNames()[0]).toBe('Your accounts and cards');
  });
});

describe('your last answers', () => {
  const clicks = [{ id: 'urn:harvest:click/2', at: 1_900_000_000, line: 'Filed 2 payments.' }, { id: 'urn:harvest:click/1', at: 1_890_000_000, line: 'Filed 1 payment.' }];

  it('lists them closed, newest first, each with its own Undo, also after a restart', async () => {
    const { calls } = await review(books({ todo: every(), kept: { clicks } }), { undo: () => ({ click: 'u', changed: [] }) });
    const list = screen.getByText('Your last answers').closest('details')!;
    expect(list.open).toBe(false);
    await userEvent.click(screen.getByText('Your last answers'));
    const lines = within(list).getAllByRole('listitem');
    expect(lines.map((li) => li.querySelector('span')!.textContent)).toEqual(['Filed 2 payments.', 'Filed 1 payment.']);
    await userEvent.click(within(lines[1]).getByRole('button', { name: 'Undo' }));
    await flush();
    expect(sent(calls, 'undo')).toEqual([{ click: 'urn:harvest:click/1', year: 2031 }]);
    expect(within(list).getAllByRole('listitem')).toHaveLength(1);
  });

  it('says when there is none', async () => {
    await review(books({ todo: every() }));
    expect(screen.getByText('No answer yet')).toBeInTheDocument();
  });
});

it('shows what changed without a click above the queue', async () => {
  const told = (filing.todo as unknown as TodoView).also_changed;
  await review(books({ todo: { ...every(), also_changed: told } }));
  expect(screen.getByRole('list', { name: 'Changed without a click of yours' })).toBeInTheDocument();
});
