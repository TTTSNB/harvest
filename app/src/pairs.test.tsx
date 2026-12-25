// W3 task 10a: payments that may be one, or that disagree: which payment, filed twice, filed but
// moved, pay or moved, an account that is not his, a payment the paper does not show, and a payment
// the app holds. Each answer says which payment counts and that the other row stays in his records.
import { fireEvent, screen, within, act } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Change, FiledAs, Shown, TodoView } from './ipc';
import { unsavedScreen } from './ipc';
import { books, flush, item, pane, paneHeading, review, sent, todo, year, type Books } from './reviewing';

afterEach(() => vi.useRealTimers());

const A1 = 'urn:harvest:account/1';
const A2 = 'urn:harvest:account/2';
const A3 = 'urn:harvest:account/3';
const APP = 'urn:harvest:account/4';
const SUPPLIES = 'urn:harvest:category/1';
const RENT = 'urn:harvest:category/2';
const accounts = [
  { id: A1, name: 'Checking', ending: '4417', layout: null },
  { id: A2, name: 'Card', ending: '8820', layout: null },
  { id: A3, name: 'Savings', ending: '1002', layout: null },
  { id: APP, name: 'Payapp', ending: null, layout: null },
];
const change = (before: number, after: number): Change => ({
  year: 2031, place: { kind: 'held' }, before: { count: before, amount: '1.00' }, after: { count: after, amount: '1.00' },
});
const stored = (changed: Change[] = []) => ({ click: 'urn:harvest:click/1', changed });
const on = { year: 2031 };

const paper = (id: string, account: string, text: string, filed?: FiledAs, amount = '50.00', date = '2031-03-04', more: Partial<Shown> = {}): Shown => ({
  id, account, text, amount, date, ...(filed ? { filed } : {}), ...more,
});
const cost: FiledAs = { used: 'business', category: SUPPLIES };
const personal: FiledAs = { used: 'personal' };
const split = (...parts: [FiledAs['used'], string, string?][]): FiledAs => ({
  used: 'split',
  parts: parts.map(([used, amount, category]) => ({ used: used as 'business', amount, ...(category ? { category } : {}) })),
});

const data = (then: TodoView['then'], more: Partial<Books> = {}): Books => books({ todo: todo({ then }), year: year({ accounts }), years: [2031], kept: { year: 2031 }, ...more });
/** As the app: what is answered is no longer asked. */
const answered = (d: Books, changed: Change[] = [change(1, 0)]) => () => ((d.todo = todo()), stored(changed));

const inPane = () => within(pane());
const button = (name: string | RegExp) => inPane().getByRole('button', { name });
const click = async (name: string | RegExp) => {
  await userEvent.click(button(name));
  await flush();
};
const note = () => document.querySelector('.toast') as HTMLElement;
const buttons = () => [...pane().querySelectorAll('.pane-body button')].map((b) => b.textContent);
/** The payment as the second list shows it, and as the first does. */
const view = (kinds: Record<string, string>) => (args: Record<string, unknown>) => ({
  id: args.charge, pieces: [{ place: { kind: kinds[args.charge as string] ?? 'not_filed' }, amount: '50.00', step: 'pair' }], notes: [], printed: { amount: '50.00', date: '2031-03-04' }, files: [], history: [],
});
/** The first row counts and is not filed yet: the usual case. */
const unfiled = view({ a1: 'not_filed', b1: 'twin' });

describe('which payment is this', () => {
  const app = paper('a1', APP, 'ANN ASH');
  const bank = paper('b1', A1, 'PAYAPP *ANN', cost);
  const which = (others = [bank], more = {}) => data([item('which_payment', [app], { others, ...more })]);

  it('shows the payment and each row it may be, side by side with account, day, amount and how each is filed, and says what differs', async () => {
    await review(which([bank, paper('b2', A2, 'PAYAPP *ANNE', undefined, '48.00', '2031-03-06')]), { detail: unfiled });
    expect(paneHeading()).toHaveTextContent('ANN ASH');
    expect(pane()).toHaveTextContent('Which payment is this?');
    expect(pane()).toHaveTextContent('Payapp shows a payment of $50.00. Which of these is it?');
    const [mine, first, second] = inPane().getAllByRole('group');
    expect(mine).toHaveAccessibleName('Payapp');
    expect(mine).toHaveTextContent('Mar 4, 2031');
    expect(mine).toHaveTextContent('$50.00');
    expect(mine).toHaveTextContent('Not filed yet');
    expect(first).toHaveAccessibleName('Checking 4417');
    expect(first).toHaveTextContent('PAYAPP *ANN');
    expect(first).toHaveTextContent('Supplies');
    expect(first.closest('.candidate')).toHaveTextContent('The amounts are the same. The day is the same. The names differ: ANN ASH and PAYAPP *ANN. Only the row on Checking 4417 is filed.');
    expect(second).toHaveAccessibleName('Card 8820');
    expect(second.closest('.candidate')).toHaveTextContent('The amounts differ: $50.00 and $48.00. The days differ: Mar 4, 2031 and Mar 6, 2031. The names differ: ANN ASH and PAYAPP *ANNE.');
    expect(pane()).toHaveTextContent('If you are not sure, a newer statement may settle it by itself.');
  });

  it('says before he clicks how much it decides about, and in which years', async () => {
    await review(which([paper('b1', A1, 'PAYAPP *ANN', undefined, '50.00', '2032-01-02')]));
    expect(pane()).toHaveTextContent('This decides about this payment, in 2031 and 2032.');
  });

  it('counts it once for the row he picks, and says which counts and that the other stays', async () => {
    const d = which();
    const { calls } = await review(d, { same_money: answered(d), detail: view({ a1: 'business', b1: 'twin' }) });
    await click(/^This one/);
    expect(sent(calls, 'same_money')).toEqual([{ a: 'a1', b: 'b1', on }]);
    expect(sent(calls, 'detail')).toEqual([{ charge: 'a1' }]);
    expect(note()).toHaveTextContent('Saved: these two are the same payment. It counts once, on Payapp. The row on Checking 4417 stays in your records. 1 payment is settled by this.');
  });

  it('says the other row counts when this one is the twin', async () => {
    const d = which();
    await review(d, { same_money: answered(d), detail: view({ a1: 'twin', b1: 'personal' }) });
    await click(/^This one/);
    expect(note()).toHaveTextContent('It counts once, on Checking 4417. The row on Payapp stays in your records.');
  });

  it.each([
    ['is not filed yet', { a1: 'not_filed', b1: 'twin' }, 'It will count once, on Payapp, as soon as you file it. It is in your list.', 'counts once, on'],
    ['is not filed yet, on the other row', { a1: 'twin', b1: 'not_filed' }, 'It will count once, on Checking 4417, as soon as you file it. It is in your list.', 'counts once, on'],
    ['is held for another question', { a1: 'held', b1: 'twin' }, 'HARVEST counts it once. It has one more question about it.', 'counts once, on'],
    ['is money moved', { a1: 'moved', b1: 'moved' }, 'This is money moved between your accounts, kept once.', 'counts once, on'],
  ])('says what is true of the row that counts when it %s', async (_, kinds, words, not) => {
    const d = which();
    await review(d, { same_money: answered(d), detail: view(kinds) });
    await click(/^This one/);
    expect(note()).toHaveTextContent(words);
    expect(note()).not.toHaveTextContent(not);
  });

  it('says only what it knows when it cannot look which counts', async () => {
    const d = which();
    await review(d, { same_money: answered(d), detail: () => ({ code: 'io' }) });
    await click(/^This one/);
    expect(note()).toHaveTextContent('Saved: these two are the same payment. HARVEST counts it once, and both rows stay in your records.');
  });

  it('says the same when the look breaks altogether', async () => {
    const d = which();
    await review(d, {
      same_money: answered(d),
      detail: () => {
        throw new Error('broken');
      },
    });
    await click(/^This one/);
    expect(note()).toHaveTextContent('HARVEST counts it once, and both rows stay in your records.');
  });

  it('has a button for each row, each named after its row', async () => {
    await review(which([bank, paper('b2', A2, 'PAYAPP *ANNE')]));
    expect(inPane().getAllByRole('button', { name: /^This one/ }).map((b) => b.getAttribute('aria-label'))).toEqual([
      'This one: Checking 4417, Mar 4, 2031, PAYAPP *ANN, $50.00',
      'This one: Card 8820, Mar 4, 2031, PAYAPP *ANNE, $50.00',
    ]);
  });

  it('says "none of them" for exactly the rows shown, and that both stay', async () => {
    const d = which([bank, paper('b2', A2, 'PAYAPP *ANNE')]);
    const { calls } = await review(d, { not_same: answered(d) });
    await click('None of them');
    expect(sent(calls, 'not_same')).toEqual([{ pairs: [['a1', 'b1'], ['a1', 'b2']], on }]);
    expect(note()).toHaveTextContent('Saved: none of these rows is this payment. Each is kept as its own payment. What is not filed yet stays in your list.');
  });

  it('offers only "Decide later" and says why where the app names no other row', async () => {
    await review(which([]));
    expect(buttons()).toEqual(['Decide later']);
    expect(pane()).toHaveTextContent('HARVEST has no other row to compare this with right now');
    expect(inPane().queryByText('If you are not sure, a newer statement may settle it by itself.')).toBeNull();
  });

  it('shows that the other party may be this payment’s, above the choices', async () => {
    const d = data([item('which_payment', [{ ...app, notes: [{ kind: 'other_party' }] }], { others: [bank] })]);
    await review(d);
    expect(pane()).toHaveTextContent('This was paid to an account that is not yours.');
    const noted = inPane().getByText('This was paid to an account that is not yours.');
    expect(noted.compareDocumentPosition(button(/^This one/)) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('can be put off', async () => {
    const { kept } = await review(which());
    await click('Decide later');
    expect(kept().later.map((l) => l.code)).toEqual(['which_payment']);
  });

  it('is refused in words, and nothing else changes', async () => {
    const { calls } = await review(which(), { same_money: () => ({ code: 'not_equal' }) });
    await click(/^This one/);
    expect(inPane().getByRole('alert')).toHaveTextContent('These amounts differ, so this cannot be one payment.');
    expect(sent(calls, 'detail')).toEqual([]);
    // The three answers, and the small link "Report this" after the refusal.
    expect(buttons()).toHaveLength(4);
    expect(buttons()).toContain('Report this');
  });

  it('does nothing for about 600 ms, so a second click does not answer the next question', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const d = which();
    const { calls } = await review(d, { same_money: answered(d), detail: unfiled }, 600);
    fireEvent.click(button(/^This one/));
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(sent(calls, 'same_money')).toEqual([]);
    await act(() => vi.advanceTimersByTimeAsync(700));
    fireEvent.click(button(/^This one/));
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(sent(calls, 'same_money')).toHaveLength(1);
  });
});

describe('filed twice', () => {
  const app = (filed: FiledAs) => paper('a1', APP, 'ANN ASH', filed);
  const bank = (filed: FiledAs) => paper('b1', A1, 'PAYAPP *ANN', filed);
  const twice = (a: FiledAs, b: FiledAs) => data([item('filed_twice', [app(a)], { others: [bank(b)] })]);
  const keep = async (d: Books, name: string | RegExp) => {
    const { calls } = await review(d, { file: answered(d), split: answered(d) });
    await click(name);
    return calls;
  };

  it('shows both filings side by side under their accounts, and says they differ and that nothing is counted yet', async () => {
    await review(twice(cost, personal));
    expect(paneHeading()).toHaveTextContent('ANN ASH');
    expect(pane()).toHaveTextContent('Payapp and Checking 4417 both show this payment, and you filed it differently on each. Which is right?');
    const [mine, theirs] = inPane().getAllByRole('group');
    expect(mine).toHaveAccessibleName('Payapp');
    expect(mine).toHaveTextContent('On Payapp: Supplies');
    expect(theirs).toHaveAccessibleName('Checking 4417');
    expect(theirs).toHaveTextContent('On Checking 4417: Personal');
    expect(pane()).toHaveTextContent('On Payapp you filed this as Supplies, and on Checking 4417 as Personal. Only one can count, so it is not counted yet.');
    expect(buttons()).toEqual(['Keep Supplies (as on Payapp)', 'Keep Personal (as on Checking 4417)', 'Decide later']);
    expect(pane()).toHaveTextContent('This decides about this payment, in 2031.');
  });

  it('names each filing by what it is: a category, personal, moved, not counted again, a split', async () => {
    const names = async (a: FiledAs, b: FiledAs) => {
      await review(twice(a, b));
      const found = buttons().slice(0, 2);
      document.body.innerHTML = '';
      return found;
    };
    expect(await names({ used: 'transfer' }, { used: 'set_aside' })).toEqual(['Keep Moved between my accounts (as on Payapp)', 'Keep Not counted again (as on Checking 4417)']);
    expect(await names(split(['personal', '20.00'], ['business', '30.00', SUPPLIES]), { used: 'review' })).toEqual(['Keep the split (as on Payapp)', 'Keep Sent back, to be asked again (as on Checking 4417)']);
  });

  it('shows a split with its parts', async () => {
    await review(twice(split(['personal', '20.00'], ['business', '30.00', SUPPLIES]), cost));
    expect(inPane().getAllByRole('group')[0]).toHaveTextContent('On Payapp: Split: Personal $20.00 + Supplies $30.00');
  });

  it('keeps the app’s filing: the bank’s row is filed the same way, and he is told which counts', async () => {
    const calls = await keep(twice(cost, personal), 'Keep Supplies (as on Payapp)');
    expect(sent(calls, 'file')).toEqual([{ charges: ['b1'], used: { used: 'business', category: SUPPLIES }, offered: false, on }]);
    expect(note()).toHaveTextContent(
      'Saved: you kept Supplies (as on Payapp). It counts once, on Payapp. The row on Checking 4417 stays in your records and is not counted again.',
    );
  });

  it('keeps the app’s filing when it is a plain use', async () => {
    const calls = await keep(twice(personal, cost), 'Keep Personal (as on Payapp)');
    expect(sent(calls, 'file')[0].used).toEqual({ used: 'personal' });
  });

  it('keeps a filing as moved money without naming an account, which the filing does not hold', async () => {
    const calls = await keep(twice({ used: 'transfer' }, cost), /^Keep Moved/);
    expect(sent(calls, 'file')[0].used).toEqual({ used: 'transfer', to: [] });
  });

  it('keeps the app’s split: the bank’s row is sent back, so that it is no second filing', async () => {
    const calls = await keep(twice(split(['personal', '20.00'], ['business', '30.00', SUPPLIES]), cost), 'Keep the split (as on Payapp)');
    expect(sent(calls, 'file')).toEqual([{ charges: ['b1'], used: { used: 'review' }, offered: false, on }]);
    expect(sent(calls, 'split')).toEqual([]);
  });

  it('keeps the bank’s filing: the app’s row is filed the same way', async () => {
    const calls = await keep(twice(personal, cost), 'Keep Supplies (as on Checking 4417)');
    expect(sent(calls, 'file')).toEqual([{ charges: ['a1'], used: { used: 'business', category: SUPPLIES }, offered: false, on }]);
    expect(note()).toHaveTextContent('Saved: you kept Supplies (as on Checking 4417). It counts once, on Payapp. The row on Checking 4417 stays in your records and is not counted again.');
  });

  it('keeps the bank’s split of the same amount: the app’s row is split the same way, with the reason', async () => {
    const parts = split(['personal', '20.00'], ['business', '30.00', SUPPLIES]);
    const calls = await keep(twice(personal, parts), 'Keep the split (as on Checking 4417)');
    expect(sent(calls, 'split')).toEqual([
      {
        charges: ['a1'],
        split: { parts: [{ used: 'personal', amount: '20.00' }, { used: 'business', category: SUPPLIES, amount: '30.00' }] },
        reason: 'As filed on Checking 4417.',
        on,
      },
    ]);
    expect(sent(calls, 'file')).toEqual([]);
  });

  it('gives the parts the sign of the payment it splits', async () => {
    const received = paper('a1', APP, 'ANN ASH', personal, '-50.00');
    const parts = split(['personal', '20.00'], ['business', '30.00', SUPPLIES]);
    const d = data([item('filed_twice', [received], { others: [bank(parts)] })]);
    const calls = await keep(d, 'Keep the split (as on Checking 4417)');
    expect(sent(calls, 'split')[0].split).toEqual({ parts: [{ used: 'personal', amount: '-20.00' }, { used: 'business', category: SUPPLIES, amount: '-30.00' }] });
  });

  it('keeps the app’s filing against a bank split of another amount, and says how to keep the split', async () => {
    const parts = split(['personal', '20.00'], ['business', '25.00', SUPPLIES]);
    const d = twice(cost, parts);
    const { calls } = await review(d, { file: answered(d) });
    expect(inPane().getAllByRole('group')[1]).toHaveTextContent('On Checking 4417: Split: Personal $20.00 + Supplies $25.00');
    expect(buttons().slice(-4)).toEqual(['Keep Supplies (as on Payapp)', 'See the row on Payapp', 'See the row on Checking 4417', 'Decide later']);
    expect(pane()).toHaveTextContent('To keep this split, split the payment on Payapp yourself.');
    expect(pane()).not.toHaveTextContent('does not keep the same split');
    await click('Keep Supplies (as on Payapp)');
    expect(sent(calls, 'file')).toEqual([{ charges: ['b1'], used: { used: 'business', category: SUPPLIES }, offered: false, on }]);
  });

  it('opens either row on its statement from there', async () => {
    await review(twice(cost, split(['personal', '20.00'], ['business', '25.00', SUPPLIES])));
    await click('See the row on Checking 4417');
    expect(screen.queryByRole('complementary', { name: 'Question' })).toBeNull();
  });

  it('says it cannot settle a payment when one row’s filing is not shown, and offers only "Decide later"', async () => {
    await review(data([item('filed_twice', [paper('a1', APP, 'ANN ASH', cost)], { others: [paper('b1', A1, 'PAYAPP *ANN')] })]));
    expect(buttons()).toEqual(['Decide later']);
    expect(pane()).toHaveTextContent('HARVEST cannot show how one of these rows is filed');
  });

  it('offers only "Decide later" and says why where the app names no other row', async () => {
    await review(data([item('filed_twice', [app(cost)])]));
    expect(buttons()).toEqual(['Decide later']);
    expect(pane()).toHaveTextContent('HARVEST has no other row to compare this with right now');
  });

  it('is refused in words and keeps the question', async () => {
    await review(twice(cost, personal), { file: () => ({ code: 'not_possible' }) });
    await click('Keep Supplies (as on Payapp)');
    expect(inPane().getByRole('alert')).toHaveTextContent('HARVEST cannot do that. Nothing was changed. Please look again.');
    expect(buttons()).toHaveLength(4);
    expect(buttons()).toContain('Report this');
  });

  it('does nothing for about 600 ms, so a second click does not answer the next question', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const d = twice(cost, personal);
    const { calls } = await review(d, { file: answered(d) }, 600);
    fireEvent.click(button('Keep Supplies (as on Payapp)'));
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(sent(calls, 'file')).toEqual([]);
    await act(() => vi.advanceTimersByTimeAsync(700));
    fireEvent.click(button('Keep Supplies (as on Payapp)'));
    await act(() => vi.advanceTimersByTimeAsync(0));
    expect(sent(calls, 'file')).toHaveLength(1);
  });

  it('can be undone from the note, with the answer’s own click', async () => {
    const d = twice(cost, personal);
    const back = twice(cost, personal);
    const { calls } = await review(d, { file: answered(d), undo: () => ((d.todo = back.todo), stored()) });
    await click('Keep Supplies (as on Payapp)');
    await userEvent.click(within(note()).getByRole('button', { name: 'Undo' }));
    await flush();
    expect(sent(calls, 'undo')).toEqual([{ click: 'urn:harvest:click/1', year: 2031 }]);
    expect(buttons().slice(-3)).toEqual(['Keep Supplies (as on Payapp)', 'Keep Personal (as on Checking 4417)', 'Decide later']);
  });

  it('says a payment that is already settled is settled', async () => {
    const d = twice(cost, personal);
    await review(d, { file: () => ((d.todo = todo({ then: [item('waiting_answer', [paper('z1', A1, 'ZZ')], { year: 2032 })] })), { code: 'wrong_state' }) });
    await click('Keep Supplies (as on Payapp)');
    expect(pane()).toHaveTextContent('This question is already settled.');
  });
});

describe('filed, but the money only moved', () => {
  const app = paper('a1', APP, 'ANN ASH');
  const bank = paper('b1', A1, 'PAYAPP *ANN', cost);
  const moved = () => data([item('filed_but_moved', [bank], { others: [paper('a1', APP, 'ANN ASH')] })]);

  it('says what was filed and that it was put into the app, and shows both rows', async () => {
    await review(moved());
    expect(paneHeading()).toHaveTextContent('PAYAPP *ANN');
    expect(pane()).toHaveTextContent('You filed this $50.00 under Supplies. But it was not spent: it was put into Payapp.');
    expect(pane()).toHaveTextContent('so counting this too would count it twice.');
    const [mine, theirs] = inPane().getAllByRole('group');
    expect(mine).toHaveAccessibleName('Checking 4417');
    expect(mine).toHaveTextContent('Supplies');
    expect(theirs).toHaveAccessibleName('Payapp');
    expect(buttons()).toEqual(['Right, do not count it here', 'No, this is a separate payment', 'Decide later']);
    expect(pane()).toHaveTextContent('This decides about this payment, in 2031.');
  });

  it('files it as moved to the app’s account and says nothing is counted twice', async () => {
    const d = moved();
    const { calls } = await review(d, { file: answered(d) });
    await click('Right, do not count it here');
    expect(sent(calls, 'file')).toEqual([{ charges: ['b1'], used: { used: 'transfer', to: [APP] }, offered: false, on }]);
    expect(note()).toHaveTextContent('Saved: this is money moved to Payapp, not a cost. What Payapp paid for is counted on Payapp’s own list, so nothing is counted twice. This row stays in your records.');
  });

  it('says it is a separate payment for the pair', async () => {
    const d = moved();
    const { calls } = await review(d, { not_same: answered(d) });
    await click('No, this is a separate payment');
    expect(sent(calls, 'not_same')).toEqual([{ pairs: [['b1', 'a1']], on }]);
    expect(note()).toHaveTextContent('Saved: these are two different payments. Each is kept as its own payment. What is not filed yet stays in your list.');
  });

  it('offers only "Decide later" and says why where the app names no other row', async () => {
    await review(data([item('filed_but_moved', [bank])]));
    expect(buttons()).toEqual(['Decide later']);
    expect(pane()).toHaveTextContent('HARVEST has no other row to compare this with right now');
  });

  it('says what differs between the two rows: the name, and which way the money went', async () => {
    await review(data([item('filed_but_moved', [bank], { others: [paper('a1', APP, 'ANN ASH', undefined, '-50.00')] })]));
    expect(pane()).toHaveTextContent('The amounts are the same. One is money out, the other money in. The day is the same.');
    expect(pane()).toHaveTextContent('The names differ: PAYAPP *ANN and ANN ASH. Only the row on Checking 4417 is filed.');
  });

  it('speaks of money that came in as not income, and as moved from the app', async () => {
    const d = data([item('filed_but_moved', [paper('b1', A1, 'PAYAPP *ANN', cost, '-50.00')], { others: [app] })]);
    const { calls } = await review(d, { file: answered(d) });
    expect(pane()).toHaveTextContent('You filed this $50.00 received under Supplies. But it was not income: it came from Payapp.');
    expect(pane()).not.toHaveTextContent('not spent');
    await click('Right, do not count it here');
    expect(sent(calls, 'file')[0].used).toEqual({ used: 'transfer', to: [APP] });
    expect(note()).toHaveTextContent('Saved: this is money moved from Payapp, not income.');
    expect(note()).not.toHaveTextContent('to Payapp');
  });

  it('knows a filing that is not a category, too', async () => {
    await review(data([item('filed_but_moved', [{ ...bank, filed: personal }], { others: [app] })]));
    expect(pane()).toHaveTextContent('You filed this $50.00 under Personal.');
  });
});

describe('pay, or moved money', () => {
  // As the core makes it: the business account's rows, each followed by the row of his own account that is its other side.
  const lines = [paper('p1', A1, 'INVENTED EMPLOYER', undefined, '100.00', '2031-01-05'), paper('p2', A1, 'INVENTED EMPLOYER', undefined, '100.00', '2032-01-05')];
  const other = [paper('q1', APP, 'TRANSFER IN', undefined, '-100.00', '2031-01-05'), paper('q2', APP, 'TRANSFER IN', undefined, '-100.00', '2032-01-05')];
  const pay = (more: Partial<Books> = {}) => data([item('pay_or_moved', [lines[0], other[0], lines[1], other[1]], { others: other })], more);

  it('asks it in his words at the business account’s rows, ticked, and shows the other side with both accounts named', async () => {
    await review(pay());
    expect(paneHeading()).toHaveTextContent('INVENTED EMPLOYER');
    expect(pane()).toHaveTextContent('Did the business pay you this as wages or rent, or was the money only moved from one account to another?');
    expect(pane()).toHaveTextContent('This is money between Checking 4417 and Payapp.');
    expect(inPane().getAllByRole('checkbox').map((c) => (c as HTMLInputElement).checked)).toEqual([true, true]);
    expect(inPane().getByRole('heading', { name: 'The other side', level: 3 })).toBeTruthy();
    expect(inPane().getAllByRole('group').map((g) => g.getAttribute('aria-label'))).toEqual(['Payapp', 'Payapp']);
    expect(pane()).toHaveTextContent('This decides about 2 payments, in 2031 and 2032.');
    expect(buttons().slice(-3)).toEqual(['It paid me: wages or rent', 'Only moved between accounts', 'Decide later']);
  });

  it('counts the business rows only, in the queue and in the pane’s head', async () => {
    await review(pay());
    expect(paneHeading().closest('.pane-head')).toHaveTextContent('2 payments, Jan 5, 2031 to Jan 5, 2032, $200.00');
  });

  it('counts only what stays ticked', async () => {
    await review(pay());
    await userEvent.click(inPane().getAllByRole('checkbox')[1]);
    expect(pane()).toHaveTextContent('This decides about this payment, in 2031.');
  });

  it('says moved for the ticked business rows, to the account of the other side, once', async () => {
    const d = pay();
    const { calls } = await review(d, { file: answered(d, [change(2, 0)]) });
    await userEvent.click(inPane().getAllByRole('checkbox')[1]);
    await click('Only moved between accounts');
    expect(sent(calls, 'file')).toEqual([{ charges: ['p1'], used: { used: 'transfer', to: [APP] }, offered: false, on }]);
    expect(note()).toHaveTextContent('Saved: this payment is money moved between your accounts, not pay. It is in no total, and it stays in your records. 2 payments are settled by this.');
  });

  it('says it for several payments in the plural', async () => {
    const d = pay();
    const { calls } = await review(d, { file: answered(d) });
    await click('Only moved between accounts');
    expect(sent(calls, 'file')[0].charges).toEqual(['p1', 'p2']);
    expect(note()).toHaveTextContent('Saved: 2 payments are money moved between your accounts, not pay. They are in no total, and they stay in your records.');
  });

  it('opens the list of categories for "It paid me", costs first, and files the ticked business rows', async () => {
    const d = pay();
    const { calls } = await review(d, { file: answered(d, [change(2, 0)]) });
    await click('It paid me: wages or rent');
    const list = inPane().getByRole('combobox', { name: 'Which category is it?' }) as HTMLSelectElement;
    expect([...list.options].map((o) => o.textContent)).toEqual(['Choose one', 'Supplies', 'Rent received', 'Add a category']);
    const go = inPane().getByRole('button', { name: 'File 2 payments' });
    expect(go).toBeDisabled();
    expect(go).toHaveAccessibleDescription('Choose a category first.');
    await userEvent.selectOptions(list, 'Supplies');
    await userEvent.click(go);
    await flush();
    expect(sent(calls, 'file')).toEqual([{ charges: ['p1', 'p2'], used: { used: 'business', category: SUPPLIES }, offered: false, on }]);
    expect(note()).toHaveTextContent('Filed 2 payments, $200.00, as Supplies. 2 payments are settled by this.');
  });

  it('keeps what he chose while he looks at the other answer', async () => {
    await review(pay());
    await click('It paid me: wages or rent');
    await userEvent.selectOptions(inPane().getByRole('combobox', { name: 'Which category is it?' }), 'Rent received');
    expect(unsavedScreen()).toBeUndefined();
    expect((inPane().getByRole('combobox', { name: 'Which category is it?' }) as HTMLSelectElement).value).toBe(`cat:${RENT}`);
  });

  it('adds a category from the list, and chooses it', async () => {
    const d = pay();
    const { calls } = await review(d, { category: () => ({ click: null, changed: [], id: 'urn:harvest:category/9' }), year: () => d.year });
    await click('It paid me: wages or rent');
    await userEvent.selectOptions(inPane().getByRole('combobox', { name: 'Which category is it?' }), 'Add a category');
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name' }), 'Wages');
    expect(unsavedScreen()).toBe('Needs review');
    await userEvent.click(inPane().getByRole('radio', { name: 'A cost' }));
    d.year = year({ accounts, categories: [...d.year.categories, { id: 'urn:harvest:category/9', name: 'Wages', kind: 'expense' }] });
    await userEvent.click(inPane().getByRole('button', { name: 'Add' }));
    await flush();
    expect(sent(calls, 'category')).toEqual([{ name: 'Wages', kind: 'expense', on }]);
    expect(note()).toHaveTextContent('New category: Wages, a cost.');
    expect(inPane().getByRole('button', { name: 'File 2 payments' })).toBeEnabled();
    expect((inPane().getByRole('combobox', { name: 'Which category is it?' }) as HTMLSelectElement).value).toBe('cat:urn:harvest:category/9');
  });

  it('offers only "Decide later" and says why where the app names no other row', async () => {
    await review(data([item('pay_or_moved', lines)]));
    expect(buttons().slice(-1)).toEqual(['Decide later']);
    expect(buttons()).not.toContain('Only moved between accounts');
    expect(pane()).toHaveTextContent('HARVEST has no other row to compare this with right now');
  });

  it('can be undone from the note', async () => {
    const d = pay();
    const { calls } = await review(d, { file: answered(d), undo: () => ((d.todo = pay().todo), stored()) });
    await click('Only moved between accounts');
    await userEvent.click(within(note()).getByRole('button', { name: 'Undo' }));
    await flush();
    expect(sent(calls, 'undo')).toEqual([{ click: 'urn:harvest:click/1', year: 2031 }]);
    expect(paneHeading()).toHaveTextContent('INVENTED EMPLOYER');
  });
});

describe('an account that is not his', () => {
  const mine = paper('c1', A3, 'INVENTED SHOP', cost);
  const notMine = (more: Partial<Books> = {}) => data([item('not_mine', [mine])], more);

  it('says how it was filed and what each answer does', async () => {
    await review(notMine());
    expect(paneHeading()).toHaveTextContent('INVENTED SHOP');
    expect(pane()).toHaveTextContent('You filed this payment, and later said this account belongs to another company or person. Which is right?');
    expect(inPane().getAllByRole('group')[0]).toHaveTextContent('Savings 1002');
    expect(inPane().getAllByRole('group')[0]).toHaveTextContent('Supplies');
    expect(buttons()).toEqual(['The account is not mine: take my filing back', 'The account is mine: keep my filing', 'Decide later']);
    expect(pane()).toHaveTextContent('This decides about this payment, in 2031.');
  });

  it('takes the filing back, and says the payment stays in his records and in no total', async () => {
    const d = notMine();
    const { calls } = await review(d, { file: answered(d) });
    await click('The account is not mine: take my filing back');
    expect(sent(calls, 'file')).toEqual([{ charges: ['c1'], used: { used: 'review' }, offered: false, on }]);
    expect(note()).toHaveTextContent('Saved: your filing is taken back. The account is not yours, so this payment stays in your records and is counted nowhere in your totals.');
  });

  it('leads to the account’s answer through its own form, and back', async () => {
    const answers = [{ answer: 'urn:harvest:answer/7', kind: 'owner', account: A3, choice: 'other', name: 'Invented Company', click: 'urn:harvest:click/7' }];
    await review(notMine(), { answers: () => answers, transactions: () => [] });
    await click('The account is mine: keep my filing');
    expect(inPane().getByRole('radiogroup', { name: 'What was wrong?' })).toBeTruthy();
    expect(buttons()).toEqual(['Back to the question', 'Save']);
    await click('Back to the question');
    expect(buttons()).toEqual(['The account is not mine: take my filing back', 'The account is mine: keep my filing', 'Decide later']);
  });

  it('settles the question when the account’s new answer is stored', async () => {
    const d = notMine();
    const old = [{ answer: 'urn:harvest:answer/7', kind: 'owner', account: A3, choice: 'other', name: 'Invented Company', click: 'urn:harvest:click/7' }];
    const next = todo({ then: [item('waiting_answer', [paper('z1', A1, 'ZZ')], { year: 2032 })] });
    const { calls } = await review(d, { answers: () => old, transactions: () => [], take_back: () => stored(), own: () => ((d.todo = next), stored()) });
    await click('The account is mine: keep my filing');
    await userEvent.click(inPane().getByRole('radio', { name: 'It was wrong from the start' }));
    await userEvent.click(inPane().getByRole('radio', { name: 'Both' }));
    await click('Save');
    expect(sent(calls, 'own')).toHaveLength(1);
    expect(pane()).not.toHaveTextContent('The account is mine: keep my filing');
  });
});

describe('a payment the statement does not show', () => {
  const app = paper('a1', APP, 'ANN ASH');
  const same = paper('s1', A1, 'SHOP BIRCH', undefined, '50.00', '2031-03-22');
  const part = paper('t1', A1, 'SHOP CEDAR', undefined, '12.00', '2031-03-05');
  const shown = (others: Shown[], parts: Shown[], more = {}) => data([item('not_shown', [app], { account: A1, others, parts, ...more })]);

  it('says what is missing, and lists the rows of the same amount apart from the smaller ones', async () => {
    await review(shown([same], [part]));
    expect(paneHeading()).toHaveTextContent('ANN ASH');
    expect(pane()).toHaveTextContent('Payapp says this was paid from Checking 4417, but the statement of Checking 4417 for those days does not show it.');
    expect(inPane().getByRole('heading', { name: 'The same amount', level: 3 })).toBeTruthy();
    expect(inPane().getByRole('heading', { name: 'A part of it', level: 3 })).toBeTruthy();
    expect(pane()).toHaveTextContent('Pick the smaller payment your bank shows. The rest counts as paid from the app’s balance, and the whole payment counts once.');
    expect(pane()).toHaveTextContent('SHOP BIRCH');
    expect(pane()).toHaveTextContent('If it is none of these, the buttons for that are at the end.');
    expect(pane()).toHaveTextContent('The amounts are the same.');
    expect(pane()).toHaveTextContent('The amounts differ: $50.00 and $12.00.');
    expect(buttons()).toEqual(['It is this row', 'Part was paid from the app’s balance', 'It was paid another way', 'Decide later']);
    expect(pane()).toHaveTextContent('This decides about this payment, in 2031.');
  });

  it('shows no heading for rows it has none of', async () => {
    await review(shown([], []));
    expect(inPane().queryByRole('heading', { level: 3 })).toBeNull();
    expect(pane()).not.toHaveTextContent('the buttons for that are at the end');
    expect(buttons()).toEqual(['It was paid another way', 'Decide later']);
  });

  it('takes the row of the same amount for the payment, and says which counts', async () => {
    const d = shown([same], [part]);
    const { calls } = await review(d, { same_money: answered(d), detail: view({ a1: 'business', s1: 'twin' }) });
    await click(/^It is this row/);
    expect(sent(calls, 'same_money')).toEqual([{ a: 'a1', b: 's1', on }]);
    expect(note()).toHaveTextContent('Saved: these two are the same payment. It counts once, on Payapp. The row on Checking 4417 stays in your records.');
  });

  it('takes a smaller row as the bank’s part of the payment, which still counts once', async () => {
    const d = shown([same], [part]);
    const { calls } = await review(d, { same_money: answered(d), detail: view({ a1: 'business', t1: 'twin' }) });
    await click(/^Part was paid from the app’s balance/);
    expect(sent(calls, 'same_money')).toEqual([{ a: 'a1', b: 't1', on }]);
    expect(note()).toHaveTextContent(
      'Saved: the row on Checking 4417 is the bank’s part of this payment. The payment counts once, on Payapp. The row on Checking 4417 stays in your records.',
    );
  });

  it('says it was paid another way for this payment only', async () => {
    const d = shown([same], [part]);
    const { calls } = await review(d, { paid_from: answered(d) });
    await click('It was paid another way');
    expect(sent(calls, 'paid_from')).toEqual([{ source: { charge: 'a1', only_this: true, to: [], not_from: [A1] }, on }]);
    expect(note()).toHaveTextContent('Saved: this payment was paid another way. It is not asked about this account again. If it is not filed yet, it stays in your list.');
  });

  describe('where a rule of his says it went to the account', () => {
    const byRule = () => shown([], [], { by_rule: true });

    it('says so in its own words, with the choices of a payment', async () => {
      await review(byRule());
      expect(pane()).toHaveTextContent('Your rule says this went to Checking 4417, but the statement of Checking 4417 for those days does not show it. What was it?');
      expect(buttons()).toEqual(['File it', 'Moved between my accounts', 'Decide later']);
      expect(inPane().getByRole('combobox', { name: 'File under' })).toBeTruthy();
    });

    it('files it under what he chooses', async () => {
      const d = byRule();
      const { calls } = await review(d, { file: answered(d) });
      expect(button('File it')).toBeDisabled();
      expect(button('File it')).toHaveAccessibleDescription('Choose what to file under first.');
      await userEvent.selectOptions(inPane().getByRole('combobox', { name: 'File under' }), 'Supplies');
      await click('File it');
      expect(sent(calls, 'file')).toEqual([{ charges: ['a1'], used: { used: 'business', category: SUPPLIES }, offered: false, on }]);
      expect(note()).toHaveTextContent('Filed 1 payment, $50.00, as Supplies.');
    });

    it('files it as money moved to that account', async () => {
      const d = byRule();
      const { calls } = await review(d, { file: answered(d) });
      await click('Moved between my accounts');
      expect(sent(calls, 'file')).toEqual([{ charges: ['a1'], used: { used: 'transfer', to: [A1] }, offered: false, on }]);
      expect(note()).toHaveTextContent('Saved: this is money moved to Checking 4417, not a cost. It stays in your records.');
    });
  });
});

describe('a payment the app holds', () => {
  const held = (why: string | undefined, more = {}) => data([item('held', [paper('h1', A1, 'INVENTED SHOP', undefined, '91.37')], { ...(why ? { why } : {}), ...more })]);
  const files = [
    { document: 'urn:harvest:doc/1', name: 'march.pdf', there: true, amount: '91.37', read: 1 },
    { document: 'urn:harvest:doc/2', name: 'export.csv', there: true, amount: '93.17', read: 2 },
  ];
  const seen = () => ({ id: 'h1', pieces: [], notes: [], printed: { amount: '91.37', date: '2031-03-04' }, files, history: [] });

  describe('when two of his files disagree', () => {
    it('says so, and shows each amount with its file, read from the files', async () => {
      await review(held('sources_disagree'), { detail: seen });
      expect(paneHeading()).toHaveTextContent('INVENTED SHOP');
      expect(pane()).toHaveTextContent('Two of your files show different amounts for this payment. Which is right?');
      expect(buttons()).toEqual(['$91.37, from march.pdf', '$93.17, from export.csv', 'Another amount', 'Decide later']);
      expect(pane()).toHaveTextContent('This decides about this payment, in 2031.');
    });

    it('says it is reading until the files are read, and never shows the choices as none', async () => {
      let done: (v: unknown) => void = () => {};
      await review(held('sources_disagree'), { detail: () => new Promise((resolve) => (done = resolve)) });
      expect(pane()).toHaveTextContent('HARVEST is reading what the files say.');
      expect(buttons()).toEqual(['Decide later']);
      await act(async () => done(seen()));
      await flush();
      expect(buttons()).toHaveLength(4);
    });

    it('says a failed look failed, and tries again', async () => {
      let failing = true;
      const { calls } = await review(held('sources_disagree'), { detail: () => (failing ? { code: 'io' } : seen()) });
      expect(pane()).toHaveTextContent('HARVEST cannot show this right now.');
      expect(pane()).not.toHaveTextContent('HARVEST is reading');
      // The link stands after the buttons, so that Try again stays the first.
      expect(buttons()).toEqual(['Try again', 'Decide later', 'Report this']);
      failing = false;
      const before = sent(calls, 'detail').length;
      await click('Try again');
      expect(sent(calls, 'detail').length).toBeGreaterThan(before);
      expect(buttons()).toHaveLength(4);
    });

    it('says a look that breaks failed, too', async () => {
      await review(held('sources_disagree'), {
        detail: () => {
          throw new Error('broken');
        },
      });
      expect(pane()).toHaveTextContent('HARVEST cannot show this right now.');
    });

    it('takes the amount of the file he chooses, with the reason that says so', async () => {
      const d = held('sources_disagree');
      const { calls } = await review(d, { detail: seen, correct: answered(d) });
      await click('$93.17, from export.csv');
      expect(sent(calls, 'correct')).toEqual([{ charge: 'h1', amount: '93.17', reason: 'Taken from export.csv.', on }]);
      expect(note()).toHaveTextContent('Saved: this payment is $93.17, as in export.csv. The other file’s amount stays in your records.');
    });

    it('takes another amount he types, with his own reason, and says what differs from the statement', async () => {
      const d = held('sources_disagree');
      const { calls } = await review(d, { detail: seen, correct: answered(d) });
      await click('Another amount');
      expect(unsavedScreen()).toBeUndefined();
      const save = button('Save this amount');
      expect(save).toBeDisabled();
      expect(save).toHaveAccessibleDescription('Type the amount first, in dollars and cents.');
      await userEvent.type(inPane().getByRole('textbox', { name: 'Amount, without a sign' }), '913.70');
      expect(unsavedScreen()).toBe('Needs review');
      expect(pane()).toHaveTextContent('The statement says $91.37. You are recording $913.70.');
      expect(save).toHaveAccessibleDescription('Please say why, in a few words.');
      await userEvent.type(inPane().getByRole('textbox', { name: 'Why? Your accountant will see it.' }), ' A tip was added. ');
      await userEvent.click(save);
      await flush();
      expect(sent(calls, 'correct')).toEqual([{ charge: 'h1', amount: '913.70', reason: 'A tip was added.', on }]);
      expect(note()).toHaveTextContent('Saved: this payment is $913.70. The amount on the statement stays in your records.');
    });

    it('does not say the statement differs when it does not', async () => {
      await review(held('sources_disagree'), { detail: seen });
      await click('Another amount');
      await userEvent.type(inPane().getByRole('textbox', { name: 'Amount, without a sign' }), '91.37');
      expect(pane()).not.toHaveTextContent('The statement says');
    });

    it('keeps the sign of a payment that was received', async () => {
      const d = data([item('held', [paper('h1', A1, 'INVENTED EMPLOYER', undefined, '-91.37')], { why: 'sources_disagree' })]);
      const { calls } = await review(d, { detail: () => ({ ...seen(), printed: { amount: '-91.37', date: null } }), correct: answered(d) });
      await click('Another amount');
      await userEvent.type(inPane().getByRole('textbox', { name: 'Amount, without a sign' }), '95');
      await userEvent.type(inPane().getByRole('textbox', { name: 'Why? Your accountant will see it.' }), 'Checked');
      expect(pane()).toHaveTextContent('The statement says -$91.37. You are recording -$95.00.');
      await click('Save this amount');
      expect(sent(calls, 'correct')[0].amount).toBe('-95.00');
    });

    it('is refused in words and keeps what he typed', async () => {
      await review(held('sources_disagree'), { detail: seen, correct: () => ({ code: 'reason_needed' }) });
      await click('Another amount');
      await userEvent.type(inPane().getByRole('textbox', { name: 'Amount, without a sign' }), '5');
      await userEvent.type(inPane().getByRole('textbox', { name: 'Why? Your accountant will see it.' }), 'Because');
      await click('Save this amount');
      expect(inPane().getByRole('alert')).toHaveTextContent('Please say why, in a few words.');
      expect(inPane().getByRole('textbox', { name: 'Amount, without a sign' })).toHaveValue('5');
    });
  });

  describe('when the split no longer fits', () => {
    it('says so, and offers to split it again or to file it', async () => {
      await review(held('split_differs'));
      expect(pane()).toHaveTextContent('The amount of this payment changed after you split it. Please split it again.');
      expect(buttons().slice(-4)).toEqual(['File 1 payment', 'Personal', 'Split', 'Decide later']);
    });

    it('splits it again in the dialog', async () => {
      const d = held('split_differs');
      const { calls } = await review(d, { split: answered(d) });
      await click('Split');
      const dialog = within(screen.getByRole('dialog'));
      fireEvent.change(dialog.getByRole('textbox', { name: 'Why this share? Your accountant will see it.' }), { target: { value: 'half' } });
      await userEvent.selectOptions(dialog.getByRole('combobox', { name: 'Category' }), 'Supplies');
      await userEvent.click(dialog.getByRole('button', { name: 'Save split' }));
      await flush();
      expect(sent(calls, 'split')).toHaveLength(1);
      expect(sent(calls, 'split')[0].charges).toEqual(['h1']);
    });

    it('files it whole under a category, too', async () => {
      const d = held('split_differs');
      const { calls } = await review(d, { file: answered(d) });
      await userEvent.selectOptions(inPane().getByRole('combobox', { name: 'File under' }), 'Supplies');
      await click('File 1 payment');
      expect(sent(calls, 'file')).toEqual([{ charges: ['h1'], used: { used: 'business', category: SUPPLIES }, offered: false, on }]);
    });
  });

  describe('for any other reason', () => {
    it('says which other question it waits for, and never prints that question', async () => {
      await review(held('which_source'));
      expect(paneHeading()).toHaveTextContent('INVENTED SHOP');
      expect(pane()).toHaveTextContent('HARVEST cannot count this yet');
      expect(pane()).toHaveTextContent('HARVEST first needs your answer to another question: which of your accounts Checking 4417 takes its money from. It is at the top of this list.');
      expect(pane()).not.toHaveTextContent('Which one is it?');
      expect(pane()).not.toHaveTextContent('Look at it on the statement. HARVEST looks at it again');
      expect(buttons().slice(-2)).toEqual(['See it on the statement', 'Decide later']);
    });

    it('says that another question comes first for any other reason that is a question of its own', async () => {
      await review(held('filed_twice'));
      expect(pane()).toHaveTextContent('HARVEST first needs your answer to another question. It is at the top of this list.');
      expect(pane()).not.toHaveTextContent('you filed it differently');
    });

    it('says it cannot count it yet for a reason the page does not know', async () => {
      await review(held('an_invented_reason'));
      expect(pane()).toHaveTextContent('HARVEST cannot count this payment yet.');
      expect(pane()).toHaveTextContent('Look at it on the statement.');
      expect(buttons()).toEqual(['See it on the statement', 'Decide later']);
    });

    it('says it cannot count it yet when it gave no reason at all', async () => {
      await review(held(undefined));
      expect(pane()).toHaveTextContent('HARVEST cannot count this payment yet.');
    });

    it('opens the payment on its statement', async () => {
      await review(held('an_invented_reason'));
      await click('See it on the statement');
      expect(screen.getByRole('heading', { level: 1 })).toBeTruthy();
    });

    it('can be put off', async () => {
      const { kept } = await review(held('an_invented_reason'));
      await click('Decide later');
      expect(kept().later.map((l) => l.code)).toEqual(['held']);
    });
  });
});

describe('what may be the other party', () => {
  // The two shapes the core sends: sure, with no account; and perhaps, with its code and the account.
  const sure = { kind: 'other_party' };
  const perhaps = (account: string) => ({ kind: 'other_party', code: 'other_party_perhaps' as const, account });

  it('stands in the shop pane above the choices, once for each thing it says', async () => {
    const d = books({
      todo: todo({
        groups: [
          {
            charges: [paper('g1', A1, 'INVENTED MARKET', undefined, '5.00', '2031-01-05', { notes: [sure] }), paper('g2', A1, 'INVENTED MARKET', undefined, '6.00', '2031-01-06', { notes: [sure, perhaps(A2)] })],
            suggestion: { kind: 'new' },
          },
        ],
      }),
      year: year({ accounts }),
      years: [2031],
      kept: { year: 2031 },
    });
    await review(d, { would: () => ({ offered: false, same_shop: [], years: [] }) });
    const lines = [...pane().querySelectorAll('.other-party li')].map((li) => li.textContent);
    expect(lines).toEqual(['This was paid to an account that is not yours. (2 of 2 payments)', 'This was perhaps paid to Card 8820. HARVEST is not sure. (1 of 2 payments)']);
    const list = pane().querySelector('.other-party')!;
    expect(list.compareDocumentPosition(inPane().getByRole('combobox', { name: 'File under' })) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('says the sure one without doubt and without naming an account, for one payment', async () => {
    const d = data([item('which_payment', [paper('a1', APP, 'ANN ASH', undefined, '50.00', '2031-03-04', { notes: [sure, { kind: 'rules_differ' }] })], { others: [paper('b1', A1, 'X')] })]);
    await review(d);
    expect(pane().querySelector('.other-party')).toHaveTextContent(/^This was paid to an account that is not yours\.$/);
    expect(pane()).not.toHaveTextContent('may be the other party');
  });

  it('uses the core’s own words for the unsure one', async () => {
    const d = data([item('which_payment', [paper('a1', APP, 'ANN ASH', undefined, '50.00', '2031-03-04', { notes: [perhaps(A3)] })], { others: [paper('b1', A1, 'X')] })]);
    await review(d);
    expect(pane().querySelector('.other-party')).toHaveTextContent(/^This was perhaps paid to Savings 1002\. HARVEST is not sure\.$/);
  });
});

describe('a rule an "Always" would replace', () => {
  const shop = () =>
    books({
      todo: todo({ groups: [{ charges: [paper('g1', A1, 'INVENTED MARKET', undefined, '5.00', '2031-01-05')], suggestion: { kind: 'new' } }] }),
      year: year({ accounts }),
      years: [2031],
      kept: { year: 2031, drafts: [] },
    });
  const would = (replaces?: { used: 'personal' | 'business' | 'transfer' | 'review'; category?: string }) => () => ({ offered: true, same_shop: [], years: [{ year: 2031, count: 1, amount: '5.00' }], ...(replaces ? { replaces } : {}) });
  const tick = async () => {
    await userEvent.selectOptions(inPane().getByRole('combobox', { name: 'File under' }), 'Supplies');
    await flush();
    await userEvent.click(inPane().getByRole('checkbox', { name: 'Always file this shop this way' }));
    await flush();
  };

  it.each([
    [{ used: 'business' as const, category: SUPPLIES }, 'This replaces your rule: always Supplies.'],
    [{ used: 'personal' as const }, 'This replaces your rule: always Personal.'],
    [{ used: 'transfer' as const }, 'This replaces your rule: always Moved between my accounts.'],
    [{ used: 'review' as const }, 'This replaces your rule: ask me each time.'],
  ])('says so before he makes the rule: %j', async (replaces, words) => {
    await review(shop(), { would: would(replaces) });
    await tick();
    expect(pane()).toHaveTextContent(words);
  });

  it('says nothing where it replaces none', async () => {
    await review(shop(), { would: would() });
    await tick();
    expect(pane()).not.toHaveTextContent('This replaces your rule');
  });
});
