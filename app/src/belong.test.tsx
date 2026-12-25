// W3 task 9: payments that belong together: which account an app paid from, the same payment on two
// papers, and money between his accounts.
import { act, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { AppName, Change, Shown, TodoView } from './ipc';
import { unsavedScreen } from './ipc';
import { quiet } from './testing';
import { books, flush, item, pane, paneHeading, pay, review, sent, todo, year, type Books } from './reviewing';

afterEach(() => vi.useRealTimers());

const A1 = 'urn:harvest:account/1';
const A2 = 'urn:harvest:account/2';
const A3 = 'urn:harvest:account/3';
const APP = 'urn:harvest:account/4';
const accounts = [
  { id: A1, name: 'Checking', ending: '4417', layout: null },
  { id: A2, name: 'Card', ending: '8820', layout: null },
  { id: A3, name: 'Savings', ending: '1002', layout: null },
  { id: APP, name: 'Payapp', ending: null, layout: null },
];
const change = (before: number, after: number, kind: 'held' | 'business' = 'held'): Change => ({
  year: 2031, place: { kind }, before: { count: before, amount: '1.00' }, after: { count: after, amount: '1.00' },
});
const stored = (changed: Change[] = []) => ({ click: 'urn:harvest:click/1', changed });
const data = (first: TodoView['first'], more: Partial<TodoView> = {}): Books =>
  books({ todo: todo({ first, ...more }), year: year({ accounts }), years: [2031], kept: { year: 2031 } });

const inPane = () => within(pane());
const button = (name: string | RegExp) => inPane().getByRole('button', { name });
const click = async (name: string | RegExp) => {
  await userEvent.click(button(name));
  await flush();
};
const note = () => document.querySelector('.toast') as HTMLElement;
const lost = /lost|removed|dropped|deleted|discard|gone|disappear/i;

describe('which account an app paid from', () => {
  const seven = Array.from({ length: 7 }, (_, i) => pay(`w${i}`, '5.00', 'PAYAPP *INVENTED', `2031-02-0${i + 1}`, APP));
  const source = () => data([item('which_source', seven, { account: APP, ending: '5678' })]);

  it('asks it in his words, with five of the payments and how many it goes for', async () => {
    await review(source(), { rules: () => [] });
    expect(paneHeading()).toHaveTextContent('PAYAPP *INVENTED');
    expect(pane()).toHaveTextContent('Which account paid?');
    expect(pane()).toHaveTextContent('Payapp took this money from an account or card ending 5678. Which of yours is that?');
    expect(pane()).toHaveTextContent('This goes for 7 payments of Payapp.');
    expect(inPane().getAllByRole('button', { name: /^See it on the statement/ })).toHaveLength(5);
  });

  it('lists his accounts except the app, and chooses none for him', async () => {
    await review(source());
    const choices = inPane().getAllByRole('radio');
    expect(choices.map((r) => r.closest('label')!.textContent)).toEqual(['Checking 4417', 'Card 8820', 'Savings 1002', 'None of these']);
    expect(choices.some((r) => (r as HTMLInputElement).checked)).toBe(false);
    expect(button('Save')).toBeDisabled();
    expect(button('Save')).toHaveAccessibleDescription('Choose one of the accounts, or None of these.');
  });

  it('stores the account he chose for the whole app', async () => {
    const d = source();
    const { calls } = await review(d, { paid_from: () => ((d.todo = todo()), stored([change(7, 0)])) });
    await userEvent.click(inPane().getByRole('radio', { name: 'Savings 1002' }));
    await click('Save');
    expect(sent(calls, 'paid_from')).toEqual([{ source: { charge: 'w0', only_this: false, to: [A3], not_from: [] }, on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Saved: payments of Payapp were paid from Savings 1002. 7 payments are settled by this.');
  });

  it('has "None of these" as one more choice, with one Save, and nothing beside Save that decides', async () => {
    await review(source());
    expect(inPane().queryByRole('button', { name: 'None of these' })).toBeNull();
    expect([...pane().querySelectorAll('.pane-body .buttons button')].map((b) => b.textContent)).toEqual(['Save', 'Decide later']);
    await userEvent.click(inPane().getByRole('radio', { name: 'Savings 1002' }));
    await userEvent.click(inPane().getByRole('radio', { name: 'None of these' }));
    expect((inPane().getByRole('radio', { name: 'Savings 1002' }) as HTMLInputElement).checked).toBe(false);
  });

  it('reads back what he is about to decide, for every year', async () => {
    await review(source());
    await userEvent.click(inPane().getByRole('radio', { name: 'Savings 1002' }));
    const said = inPane().getByRole('list', { name: 'You are saying:' });
    expect(said).toHaveTextContent('Payments of Payapp were paid from Savings 1002.');
    expect(pane()).toHaveTextContent('This decides about every payment of Payapp, in every year.');
    await userEvent.click(inPane().getByRole('radio', { name: 'None of these' }));
    expect(said).toHaveTextContent('Payments of Payapp were paid from none of the accounts above.');
  });

  it('says that none of the accounts it showed paid, when he chose that', async () => {
    const d = source();
    const { calls } = await review(d, { paid_from: () => ((d.todo = todo()), stored()) });
    await userEvent.click(inPane().getByRole('radio', { name: 'None of these' }));
    await click('Save');
    expect(sent(calls, 'paid_from')[0].source).toEqual({ charge: 'w0', only_this: false, to: [], not_from: [A1, A2, A3] });
    expect(note()).toHaveTextContent('No payment could be settled by it yet');
  });

  it('holds back an update while an account is chosen', async () => {
    await review(source());
    expect(unsavedScreen()).toBeUndefined();
    await userEvent.click(inPane().getByRole('radio', { name: 'Savings 1002' }));
    expect(unsavedScreen()).toBe('Needs review');
  });

  it('does not fall over a question with no payment', async () => {
    await review(data([item('which_source', undefined, { account: APP, ending: '5678' })]));
    expect(pane()).toHaveTextContent('Which account paid?');
  });

  // F17: new papers put another payment first; the choice was kept under the first one's id.
  it('keeps his choice when new papers put another payment first', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const d = source();
    await review(d);
    await userEvent.click(inPane().getByRole('radio', { name: 'Savings 1002' }));
    const newer = pay('w9', '5.00', 'PAYAPP *INVENTED', '2031-02-09', APP);
    d.todo = todo({ first: [item('which_source', [newer, ...seven], { account: APP, ending: '5678' })] });
    d.status = quiet({ read: 90, found: 90, stored: 90 });
    await act(() => vi.advanceTimersByTimeAsync(1100));
    await act(() => vi.advanceTimersByTimeAsync(100));
    await userEvent.click(screen.getByRole('button', { name: 'Show them' }));
    await act(() => vi.advanceTimersByTimeAsync(100));
    expect((inPane().getByRole('radio', { name: 'Savings 1002' }) as HTMLInputElement).checked).toBe(true);
  });

  it('keeps his choice when the payment it was kept under is not asked about any more', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const d = source();
    await review(d);
    await userEvent.click(inPane().getByRole('radio', { name: 'Savings 1002' }));
    d.todo = todo({ first: [item('which_source', seven.slice(1), { account: APP, ending: '5678' })] });
    d.status = quiet({ read: 90, found: 90, stored: 90 });
    await act(() => vi.advanceTimersByTimeAsync(1100));
    await act(() => vi.advanceTimersByTimeAsync(100));
    await userEvent.click(screen.getByRole('button', { name: 'Show them' }));
    await act(() => vi.advanceTimersByTimeAsync(100));
    expect((inPane().getByRole('radio', { name: 'Savings 1002' }) as HTMLInputElement).checked).toBe(true);
  });

  it('can be put off', async () => {
    const { kept } = await review(source());
    await click('Decide later');
    expect(kept().later.map((l) => l.code)).toEqual(['which_source']);
  });
});

describe('the same payment on two papers', () => {
  const mine = (id: string, account: string, text: string, amount = '12.50', date = '2031-03-04'): Shown => ({ id, account, text, amount, date });
  const pair = (n: number): [Shown, Shown] => [mine(`a${n}`, APP, 'INVENTED SHOP', '12.50', `2031-03-0${n}`), mine(`b${n}`, A1, 'PAYAPP *INVENTED', '12.50', `2031-03-0${n}`)];
  const app = (pairs: [Shown, Shown][], frees = 14): AppName => ({ code: 'app_name', app: APP, account: A1, carrier: 'PAYAPP', example: pairs[0], pairs, frees });
  const names = (frees = 14, n = 1) => books({ todo: todo({ app_names: [app(Array.from({ length: n }, (_, i) => pair(i + 1)), frees)] }), year: year({ accounts }), years: [2031], kept: { year: 2031 } });

  it('shows both papers side by side in words, each under its account', async () => {
    await review(names());
    expect(paneHeading()).toHaveTextContent('The same payment on two lists?');
    expect(pane()).toHaveTextContent('Checking 4417 lists some payments under the name “PAYAPP”. Are these payments you made with Payapp? Here is one that fits:');
    const [left, right] = inPane().getAllByRole('group');
    expect(left).toHaveAccessibleName('Payapp');
    expect(left).toHaveTextContent('Mar 1, 2031');
    expect(left).toHaveTextContent('INVENTED SHOP');
    expect(left).toHaveTextContent('$12.50');
    expect(right).toHaveAccessibleName('Checking 4417');
    expect(right).toHaveTextContent('PAYAPP *INVENTED');
    expect(left.compareDocumentPosition(right) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  });

  it('names, under the heading, the pair in the boxes, not the sum of the question', async () => {
    const second: [Shown, Shown] = [mine('a2', APP, 'OTHER SHOP', '8.00', '2031-03-09'), mine('b2', A1, 'PAYAPP *OTHER', '8.00', '2031-03-09')];
    await review(books({ todo: todo({ app_names: [app([pair(1), second])] }), year: year({ accounts }), years: [2031], kept: { year: 2031 } }));
    const head = pane().querySelector('.pane-head')!;
    expect(head).toHaveTextContent('The same payment on two lists?');
    expect(head).toHaveTextContent('INVENTED SHOP, Mar 1, 2031, $12.50, on two lists');
    expect(head).not.toHaveTextContent('OTHER SHOP');
    expect(head).not.toHaveTextContent('$20.50');
    expect(pane()).not.toHaveTextContent('2 payments, Mar');
    expect(inPane().getAllByText('Mar 1, 2031', { selector: '.paper p' })).toHaveLength(2);
  });

  it('labels each line of "See all" by the account of its own row', async () => {
    const swapped: [Shown, Shown][] = [pair(1), [pair(2)[1], pair(2)[0]]];
    await review(books({ todo: todo({ app_names: [app(swapped)] }), year: year({ accounts }), years: [2031], kept: { year: 2031 } }));
    await userEvent.click(inPane().getByText('See all 2 pairs'));
    const lines = inPane().getAllByRole('listitem').map((li) => li.textContent);
    expect(lines[1]).toBe('Checking 4417: Mar 2, 2031, PAYAPP *INVENTED, $12.50 and Payapp: Mar 2, 2031, INVENTED SHOP, $12.50');
  });

  it.each([
    [14, 'If you say yes, HARVEST also matches up to 14 payments like it.'],
    [1, 'If you say yes, HARVEST also matches up to 1 payment like it.'],
  ])('says how many it may settle only as "up to" (%s)', async (frees, said) => {
    await review(names(frees));
    expect(pane()).toHaveTextContent(said);
  });

  it('says, when it settles no other, that yes is about this pair only', async () => {
    await review(names(0));
    expect(pane()).not.toHaveTextContent('also matches');
    expect(pane()).not.toHaveTextContent('Up to 0');
    expect(pane()).toHaveTextContent('If you say yes, only this pair is matched.');
  });

  it('stores yes as the same payment and tells what it settled, 4 offered and 2 settled', async () => {
    const d = names(4);
    const { calls } = await review(d, { same_money: () => ((d.todo = todo()), stored([change(2, 0)])) });
    expect(pane()).toHaveTextContent('up to 4 payments');
    await click('Yes, the same payment');
    expect(sent(calls, 'same_money')).toEqual([{ a: 'a1', b: 'b1', on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Saved: these two are the same payment. HARVEST counts it once. 2 payments are settled by this.');
    expect(note().textContent).not.toMatch(lost);
  });

  it('stores no as two different payments, and none of them stays out of sight', async () => {
    const d = names();
    const { calls } = await review(d, { not_same: () => ((d.todo = todo()), stored()) });
    await click('No, two different payments');
    expect(sent(calls, 'not_same')).toEqual([{ pairs: [['a1', 'b1']], on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Saved: these are two different payments. Both stay in your records.');
    expect(note().textContent).not.toMatch(lost);
  });

  it('offers "None of these" only once all the pairs are open, and sends every pair', async () => {
    const d = names(14, 3);
    const { calls } = await review(d, { not_same: () => ((d.todo = todo()), stored([change(3, 0)])) });
    expect(inPane().queryByRole('button', { name: 'None of these' })).toBeNull();
    await userEvent.click(inPane().getByText('See all 3 pairs'));
    expect(inPane().getAllByRole('listitem')).toHaveLength(3);
    await click('None of these');
    expect(sent(calls, 'not_same')[0].pairs).toEqual([['a1', 'b1'], ['a2', 'b2'], ['a3', 'b3']]);
  });

  it('has no "See all" for one pair', async () => {
    await review(names());
    expect(inPane().queryByText(/^See all/)).toBeNull();
  });

  it('never calls what a pair refused an error that sounds like loss', async () => {
    await review(names(), { same_money: () => ({ code: 'not_equal' }) });
    await click('Yes, the same payment');
    expect(inPane().getByRole('alert')).toHaveTextContent('These amounts differ, so this cannot be one payment.');
    expect(inPane().getByRole('alert').textContent).not.toMatch(lost);
  });

  it('can be put off', async () => {
    const { kept } = await review(names());
    await click('Decide later');
    expect(kept().later.map((l) => l.code)).toEqual(['app_name']);
  });
});

describe('money between his accounts', () => {
  const sending = (n = 2) => Array.from({ length: n }, (_, i) => pay(`r${i}`, '40.00', 'TRANSFER TO 1002', `2031-04-0${i + 1}`, A1));
  const others = (list: Shown[]) => list.map((c, i) => ({ ...c, id: `o${i}`, account: A3 }));
  const route = (to: string[], n = 2) => {
    const list = sending(n);
    return data([item('route', list, { account: A1, accounts: to, others: others(list), pairs: list.map((c, i) => [c, others(list)[i]]) })]);
  };

  it('asks one account in his words, with no list of accounts', async () => {
    await review(route([A3]));
    expect(paneHeading()).toHaveTextContent('TRANSFER TO 1002');
    expect(pane()).toHaveTextContent('Money between your accounts?');
    expect(pane()).toHaveTextContent('On Checking 4417, some payments are named “TRANSFER TO 1002”. Do they pay Savings 1002?');
    expect(inPane().queryByRole('checkbox', { name: /Savings 1002/ })).toBeNull();
  });

  it('asks which of several they pay, all ticked, with another account to add', async () => {
    await review(route([A3, A2]));
    expect(pane()).toHaveTextContent('Which of these do they pay?');
    const ticks = inPane().getAllByRole('checkbox');
    expect(ticks.map((t) => [t.closest('label')!.textContent, (t as HTMLInputElement).checked])).toEqual([['Savings 1002', true], ['Card 8820', true]]);
    expect(inPane().getByRole('combobox', { name: 'Another account' })).toBeTruthy();
  });

  it('keeps the accounts he ticked off when new papers put another payment first', async () => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const d = route([A3, A2], 3);
    await review(d);
    await userEvent.click(inPane().getByRole('checkbox', { name: 'Card 8820' }));
    const [only] = d.todo.first;
    const newer = pay('r9', '9.00', only.charges![0].text, '2031-02-20', A1);
    d.todo = todo({ first: [{ ...only, charges: [newer, ...only.charges!] }] });
    d.status = quiet({ read: 90, found: 90, stored: 90 });
    await act(() => vi.advanceTimersByTimeAsync(1100));
    await act(() => vi.advanceTimersByTimeAsync(100));
    await userEvent.click(screen.getByRole('button', { name: 'Show them' }));
    await act(() => vi.advanceTimersByTimeAsync(100));
    expect((inPane().getByRole('checkbox', { name: 'Card 8820' }) as HTMLInputElement).checked).toBe(false);
  });

  it('says from when the rule holds, and that earlier years stay', async () => {
    await review(route([A3]));
    expect(inPane().getByText(/^Yes, always makes a rule from Jan 1, 2031: payments named “TRANSFER TO 1002” on Checking 4417 are filed as money moved to Savings 1002, and later ones too\. Earlier years stay as they are\. No leaves them as they are\.$/)).toBeTruthy();
  });

  it('holds back an update while an account is ticked off', async () => {
    await review(route([A3, A2]));
    expect(unsavedScreen()).toBeUndefined();
    await userEvent.click(inPane().getByRole('checkbox', { name: 'Card 8820' }));
    expect(unsavedScreen()).toBe('Needs review');
  });

  it('makes a rule for the accounts that stay ticked', async () => {
    const d = route([A3, A2]);
    const { calls } = await review(d, { always: () => ((d.todo = todo()), stored([change(2, 0)])) });
    await userEvent.click(inPane().getByRole('checkbox', { name: 'Card 8820' }));
    await click('Yes, always');
    expect(sent(calls, 'always')).toEqual([{ charge: 'r0', used: { used: 'transfer', to: [A3] }, on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Saved: payments named “TRANSFER TO 1002” on Checking 4417 are always filed as moved to Savings 1002, from Jan 1, 2031. 2 payments are settled by this.');
  });

  it('adds the other account he chose', async () => {
    const d = route([A3, A2]);
    const { calls } = await review(d, { always: () => ((d.todo = todo()), stored()) });
    await userEvent.selectOptions(inPane().getByRole('combobox', { name: 'Another account' }), 'Payapp');
    await click('Yes, always');
    expect(sent(calls, 'always')[0].used).toEqual({ used: 'transfer', to: [A3, A2, APP] });
  });

  it('cannot be a rule for no account at all', async () => {
    await review(route([A3, A2]));
    await userEvent.click(inPane().getByRole('checkbox', { name: 'Savings 1002' }));
    await userEvent.click(inPane().getByRole('checkbox', { name: 'Card 8820' }));
    expect(button('Yes, always')).toBeDisabled();
    expect(button('Yes, always')).toHaveAccessibleDescription('Tick at least one account.');
  });

  it('says no for exactly the open pairs, and names what it does', async () => {
    const d = route([A3]);
    const { calls } = await review(d, { not_same: () => ((d.todo = todo()), stored([change(2, 1)])) });
    await click('No');
    expect(sent(calls, 'not_same')).toEqual([{ pairs: [['r0', 'o0'], ['r1', 'o1']], on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Saved: these payments are not payments to Savings 1002. 1 payment is settled by this.');
  });

  it('has no "No" where the app named no open pair', async () => {
    const list = sending(1);
    await review(data([item('route', list, { account: A1, accounts: [A3], others: others(list) })]));
    expect(inPane().queryByRole('button', { name: 'No' })).toBeNull();
    expect(button('Yes, always')).toBeEnabled();
  });

  it('can be put off', async () => {
    const { kept } = await review(route([A3]));
    await click('Decide later');
    expect(kept().later.map((l) => l.code)).toEqual(['route']);
  });
});
