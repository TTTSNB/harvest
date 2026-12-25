// W3 task 14: Settings holds what he told HARVEST: his accounts, categories, rules, the other
// answers, and how sure HARVEST must be. Driven through the app, as the other screens are.
import { act, fireEvent, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import contract from './contract/settings.json';
import filing from './contract/filing.json';
import type { Change, Said, RuleView, Settings, Shown, YearView } from './ipc';
import { unsavedScreen } from './ipc';
import { books, flush, go, review, sent, todo, year, type Books } from './reviewing';

afterEach(() => vi.useRealTimers());

const FIRST = (contract.settings as unknown as Settings[])[0];
const A1 = 'urn:harvest:account/1';
const A2 = 'urn:harvest:account/2';
const A3 = 'urn:harvest:account/3';
const APP = 'urn:harvest:account/4';
const C1 = 'urn:harvest:category/1';
const C2 = 'urn:harvest:category/2';
const accounts = [
  { id: A1, name: 'Checking', ending: '4417', layout: null },
  { id: A2, name: null, ending: '8820', layout: null },
  { id: A3, name: 'Savings', ending: '1002', layout: null },
  { id: APP, name: 'Payapp', ending: null, layout: null },
];
const places = [
  { place: { kind: 'business' as const, id: C1, name: 'Supplies' }, count: 14, amount: '612.40' },
  { place: { kind: 'not_filed' as const }, count: 3, amount: '10.00' },
];
const ledger = (more: Partial<YearView> = {}) => year({ accounts, places, ...more });

type Handlers = Record<string, (args: Record<string, unknown>) => unknown>;
type Settled = { said?: Said[]; rules?: RuleView[]; certainty?: unknown; year?: YearView };

const stored = (changed: Change[] = []) => ({ click: 'urn:harvest:click/1', changed });
const mine = (id: string, kind: Said['kind'], more: Partial<Said> = {}): Said => ({ answer: `urn:harvest:answer/${id}`, kind, ...more });
const shown = (id: string, account: string, text: string, amount = '12.50', date = '2031-03-04'): Shown => ({ id, account, text, amount, date });
const rule = (n: number, more: Partial<RuleView> = {}): RuleView => ({
  answer: `urn:harvest:answer/rule${n}`, charge: 'urn:harvest:txn/1', text: 'INVENTED SHOP', used: 'business', category: C1, up_to: '25.00',
  since: '2031-01-01', to: [], filed: [{ year: 2031, count: 14, amount: '612.40' }, { year: 2030, count: 9, amount: '233.10' }], otherwise: 0, ...more,
});

/** Settings, opened on a year of invented records. */
async function open(settled: Settled = {}, handlers: Handlers = {}, wait = 0) {
  const state = { said: settled.said ?? [], rules: settled.rules ?? [], certainty: settled.certainty ?? { at_least: 90, may_start: false }, year: settled.year ?? ledger() };
  const d: Books = books({ todo: todo(), year: state.year, years: [2029, 2030, 2031], kept: { year: 2031 } });
  const run = await review(
    d,
    {
      settings: () => FIRST,
      answers: () => state.said,
      rules: () => state.rules,
      certainty: () => state.certainty,
      transactions: () => [],
      ...handlers,
    },
    wait,
  );
  await go(/^Settings/);
  await flush();
  return { ...run, state, d };
}
const block = (name: string) => screen.getByRole('region', { name });
const inBlock = (name: string) => within(block(name));
const note = () => document.querySelector('.toast') as HTMLElement;
const press = async (scope: HTMLElement, name: string | RegExp) => {
  await userEvent.click(within(scope).getByRole('button', { name }));
  await flush();
};

const TOLD = 'What you told HARVEST';

describe('what is not read, or could not be read', () => {
  it('says it is reading, and shows nothing as none, before the looks have come', async () => {
    await open({}, { answers: () => new Promise(() => {}), rules: () => new Promise(() => {}), certainty: () => new Promise(() => {}) });
    for (const name of [TOLD, 'Automatic filing rules', 'Your accounts', 'Filing by itself']) {
      expect(inBlock(name).getByText('HARVEST is reading this.')).toBeTruthy();
    }
    expect(block(TOLD)).not.toHaveTextContent('nothing else yet');
    expect(block('Automatic filing rules')).not.toHaveTextContent('no rules');
    expect(within(block('Filing by itself')).queryAllByRole('radio')).toHaveLength(0);
  });

  it('says a failed look so, with Try again, and shows the answers once it comes', async () => {
    let fails = true;
    const { calls } = await open({ said: [mine('1', 'own_return', { choice: 'yes' })] }, { answers: () => (fails ? { code: 'fault' } : [mine('1', 'own_return', { choice: 'yes' })]) });
    for (const name of [TOLD, 'Your accounts']) {
      expect(inBlock(name).getByRole('alert')).toHaveTextContent('HARVEST cannot show this right now.');
      expect(inBlock(name).queryByText('Take back')).toBeNull();
    }
    fails = false;
    await press(block(TOLD), 'Try again');
    expect(sent(calls, 'answers').length).toBeGreaterThan(1);
    expect(inBlock(TOLD).getByText('The rental files its own tax return.')).toBeTruthy();
  });

  it('says nothing is recorded for a year that has nothing, not that the lists are empty', async () => {
    await open({}, { year: () => ({ code: 'empty_year' }) });
    expect(inBlock('Your categories').getByText('Nothing is recorded for 2031 yet. Choose another year at the top.')).toBeTruthy();
  });

  it('says a look of the rules failed, and what it cannot read is not "no rules"', async () => {
    await open({}, { rules: () => ({ code: 'fault' }) });
    expect(inBlock('Automatic filing rules').getByRole('alert')).toHaveTextContent('HARVEST cannot show this right now.');
    expect(block('Automatic filing rules')).not.toHaveTextContent('You have no rules');
  });

  it('says a failed look of the setting so, with Try again, and does not show the choices', async () => {
    let fails = true;
    await open({}, { certainty: () => (fails ? { code: 'fault' } : { at_least: 95, may_start: false }) });
    expect(inBlock('Filing by itself').getByRole('alert')).toHaveTextContent('HARVEST cannot show this right now.');
    expect(inBlock('Filing by itself').queryAllByRole('radio')).toHaveLength(0);
    fails = false;
    await press(block('Filing by itself'), 'Try again');
    expect((inBlock('Filing by itself').getByRole('radio', { name: '95%' }) as HTMLInputElement).checked).toBe(true);
  });

  it('says a setting that is rejected is not read yet, and the "updating" screen speaks for itself', async () => {
    await open({}, { certainty: () => ({ code: 'updating' }) });
    expect(inBlock('Filing by itself').getByText('HARVEST is reading this.')).toBeTruthy();
    expect(inBlock('Filing by itself').queryByRole('alert')).toBeNull();
  });
});

describe('What you told HARVEST', () => {
  const pair = (n: number, kind: 'same_money' | 'not_same', click?: string): Said =>
    mine(`p${n}`, kind, { charges: [shown(`a${n}`, APP, 'INVENTED SHOP'), shown(`b${n}`, A1, 'PAYAPP *INVENTED')], ...(click ? { click } : {}) });
  const SENTENCES: [string, Said, string, string][] = [
    ['own_return no', mine('r', 'own_return', { choice: 'no' }), 'It goes on my own tax return.', 'Until you answer again, HARVEST lists money between you and the business apart and counts it nowhere.'],
    ['own_return yes', mine('r', 'own_return', { choice: 'yes' }), 'The rental files its own tax return.', 'Until you answer again'],
    ['paid_from', mine('f', 'paid_from', { charges: [shown('w1', APP, 'PAYAPP *INVENTED')], to: [A3] }), 'Payments of Payapp were paid from Savings 1002.', 'HARVEST asks again which account paid.'],
    ['paid_from none', mine('f', 'paid_from', { charges: [shown('w1', APP, 'PAYAPP')], not_from: [A1, A3], to: [] }), 'Payments of Payapp were paid from none of these: Checking 4417 and Savings 1002.', 'HARVEST asks again which account paid.'],
    ['same_money', pair(1, 'same_money'), 'Mar 4, 2031, INVENTED SHOP, $12.50, on Payapp and Mar 4, 2031, PAYAPP *INVENTED, $12.50, on Checking 4417 are the same payment.', 'HARVEST no longer counts them as one payment, and may ask about them again.'],
    ['not_same', pair(1, 'not_same'), 'two different payments.', 'They stay two payments, and HARVEST may ask again whether they are the same.'],
    ['join', mine('j', 'join', { charges: [shown('x1', A1, 'LOWBRIDGE HARDWARE'), shown('x2', A1, 'LOWBRIDGE HARDWARE #114')] }), 'LOWBRIDGE HARDWARE and LOWBRIDGE HARDWARE #114 are one shop.', 'HARVEST treats them as two shops again, and may ask again.'],
    ['not_joined', mine('j', 'not_joined', { charges: [shown('x1', A1, 'LOWBRIDGE HARDWARE'), shown('x2', A1, 'LOWBRIDGE HARDWARE #114')] }), 'are two shops.', 'HARVEST may ask again whether they are one shop.'],
    ['no_statement', mine('n', 'no_statement', { account: A1, from: '2031-02-01', until: '2031-02-28' }), 'Checking 4417 has no statement for Feb 1, 2031 to Feb 28, 2031.', 'HARVEST asks again for the statement of those days.'],
    ['closed', mine('n', 'no_statement', { account: A1, from: '2031-07-02' }), 'Checking 4417 was closed on Jul 2, 2031.', 'HARVEST asks again for the statements of that account after that day.'],
  ];

  it.each(SENTENCES)('says %s in one sentence, what stops holding, and takes it back by its id', async (_, answer, sentence, stops) => {
    const said = [answer];
    const { calls, state } = await open({ said }, { take_back: () => ((state.said = []), stored()) });
    const line = within(inBlock(TOLD).getByRole('listitem'));
    expect(line.getByText(new RegExp(sentence.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')))).toBeTruthy();
    expect(line.getByText(`If you take it back: ${stops}`, { exact: false })).toBeTruthy();
    await userEvent.click(line.getByRole('button', { name: /^Take back/ }));
    await flush();
    expect(sent(calls, 'take_back')).toEqual([{ answers: [answer.answer], on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Taken back:');
    expect(note()).toHaveTextContent('Undo');
    expect(inBlock(TOLD).queryByText('Take back')).toBeNull();
  });

  it('puts each kind into its group, in the order of the screen, and leaves accounts and rules to their blocks', async () => {
    await open({
      said: [
        mine('o', 'owner', { account: A1, choice: 'both' }),
        mine('rl', 'rule'),
        mine('c', 'no_statement', { account: A1, from: '2031-07-02' }),
        pair(1, 'not_same'),
        pair(2, 'same_money'),
        mine('f', 'paid_from', { charges: [shown('w1', APP, 'PAYAPP')], to: [A3] }),
        mine('r', 'own_return', { choice: 'no' }),
        mine('j', 'join', { charges: [shown('x1', A1, 'ONE'), shown('x2', A1, 'TWO')] }),
      ],
    });
    const groups = inBlock(TOLD).getAllByRole('heading', { level: 3 }).map((h) => h.textContent);
    expect(groups).toEqual(['Your business', 'Which account an app paid from', 'Payments that are the same', 'Payments that are not the same', 'Shops', 'Statements that do not exist']);
    expect(block(TOLD)).not.toHaveTextContent('Belongs to');
  });

  it('says there is nothing else, when every answer stands in the blocks above', async () => {
    await open({ said: [mine('o', 'owner', { account: A1, choice: 'both' })] });
    expect(inBlock(TOLD).getByText('You have told HARVEST nothing else yet.')).toBeTruthy();
  });

  it('says of an answer whose payments are gone that its file is no longer counted, and still lets him take it back', async () => {
    const gone = [mine('g1', 'same_money', { charges: [shown('a', APP, 'X')] }), mine('g2', 'join'), mine('g3', 'paid_from', { to: [A1] })];
    const { calls } = await open({ said: gone }, { take_back: () => stored() });
    expect(inBlock(TOLD).getAllByText('About a payment whose file is no longer counted.')).toHaveLength(3);
    await userEvent.click(inBlock(TOLD).getAllByRole('button', { name: /^Take back: About a payment/ })[0]);
    await flush();
    // The group of the app comes first on the screen.
    expect(sent(calls, 'take_back')[0].answers).toEqual(['urn:harvest:answer/g3']);
  });

  it('puts the days of an answer beside it where there are some', async () => {
    await open({ said: [mine('f', 'paid_from', { charges: [shown('w1', APP, 'PAYAPP')], to: [A3], from: '2031-01-01', until: '2031-03-31' }), mine('g', 'paid_from', { charges: [shown('w2', APP, 'PAYAPP')], to: [A3], from: '2031-01-01' }), mine('h', 'paid_from', { charges: [shown('w3', APP, 'PAYAPP')], to: [A3], until: '2031-03-31' })] });
    const lines = inBlock(TOLD).getAllByRole('listitem').map((li) => li.querySelector('.told-what')!.textContent);
    expect(lines).toEqual([
      'Payments of Payapp were paid from Savings 1002. From Jan 1, 2031 until Mar 31, 2031.',
      'Payments of Payapp were paid from Savings 1002. From Jan 1, 2031.',
      'Payments of Payapp were paid from Savings 1002. Until Mar 31, 2031.',
    ]);
  });

  describe('what one click stored', () => {
    const twelve = Array.from({ length: 12 }, (_, i) => pair(i, 'not_same', 'urn:harvest:click/5'));

    it('stands as one line with the count, and one Take back takes all twelve back with one call', async () => {
      const { calls, state } = await open({ said: [...twelve, mine('s', 'no_statement', { account: A1, from: '2031-07-02' })] }, { take_back: () => ((state.said = []), stored()) });
      const group = within(inBlock(TOLD).getByRole('region', { name: 'Payments that are not the same' }));
      expect(group.getAllByRole('listitem')).toHaveLength(1);
      expect(group.getByText('Payapp: 12 pairs are different payments.')).toBeTruthy();
      expect(group.getByText(/They stay two payments/)).toBeTruthy();
      await userEvent.click(group.getByRole('button', { name: /^Take back all 12/ }));
      await flush();
      expect(sent(calls, 'take_back')).toEqual([{ answers: twelve.map((s) => s.answer), on: { year: 2031 } }]);
      expect(note()).toHaveTextContent('Taken back, 12 answers:');
    });

    it('opens to the single ones, ten first, and each single one is taken back alone', async () => {
      const { calls, state } = await open({ said: twelve }, { take_back: () => ((state.said = state.said.slice(1)), stored()) });
      const group = within(inBlock(TOLD).getByRole('region', { name: 'Payments that are not the same' }));
      await press(group.getByRole('listitem'), 'See the 12');
      const singles = within(group.getAllByRole('list')[1]);
      expect(singles.getAllByRole('listitem')).toHaveLength(10);
      await userEvent.click(group.getByRole('button', { name: 'Show all 12' }));
      expect(within(group.getAllByRole('list')[1]).getAllByRole('listitem')).toHaveLength(12);
      await userEvent.click(within(group.getAllByRole('list')[1]).getAllByRole('button', { name: /^Take back:/ })[2]);
      await flush();
      expect(sent(calls, 'take_back')).toEqual([{ answers: [twelve[2].answer], on: { year: 2031 } }]);
      await press(group.getAllByRole('listitem')[0], 'Hide them');
      expect(group.getAllByRole('list')).toHaveLength(1);
    });

    it('does not join answers of one click that are of another kind, or answers of no click', async () => {
      await open({ said: [pair(1, 'not_same', 'urn:harvest:click/5'), pair(2, 'same_money', 'urn:harvest:click/5'), pair(3, 'not_same')] });
      expect(inBlock(TOLD).getAllByRole('listitem')).toHaveLength(3);
    });

    it('names no account when the answers of a click are about several', async () => {
      const mixed = [mine('a', 'not_same', { charges: [shown('a1', APP, 'A'), shown('b1', A1, 'B')], click: 'c' }), mine('b', 'not_same', { charges: [shown('a2', A2, 'A'), shown('b2', A1, 'B')], click: 'c' })];
      await open({ said: mixed });
      expect(inBlock(TOLD).getByText('2 pairs are different payments.')).toBeTruthy();
    });

    it.each([
      ['same_money', 'Payapp: 2 pairs are the same payment.'],
      ['join', '2 pairs of shops are one shop.'],
      ['not_joined', '2 pairs of shops are two shops.'],
    ] as const)('words the click of %s', async (kind, text) => {
      const two = [1, 2].map((n) => mine(`k${n}`, kind, { charges: [shown(`a${n}`, kind === 'same_money' ? APP : A1, 'ONE'), shown(`b${n}`, A1, 'TWO')], click: 'urn:harvest:click/9' }));
      await open({ said: two });
      expect(inBlock(TOLD).getAllByRole('listitem')[0]).toHaveTextContent(text);
    });

    it.each([
      ['paid_from', 'Checking 4417: 2 answers about which account an app paid from.'],
      ['no_statement', 'Checking 4417: 2 periods without a statement.'],
    ] as const)('words the click of %s, naming the account the answers have', async (kind, text) => {
      const two = [1, 2].map((n) => mine(`k${n}`, kind, { account: A1, from: `2031-0${n}-01`, until: `2031-0${n}-28`, charges: [shown(`w${n}`, A1, 'PAYAPP')], to: [A3], click: 'urn:harvest:click/9' }));
      await open({ said: two });
      expect(inBlock(TOLD).getAllByRole('listitem')[0]).toHaveTextContent(text);
    });
  });

  describe('long lists', () => {
    const many = (n: number) => Array.from({ length: n }, (_, i) => mine(`n${i}`, 'no_statement', { account: A1, from: `2030-01-${String(i + 1).padStart(2, '0')}`, until: `2030-02-${String((i % 27) + 1).padStart(2, '0')}` }));

    it('shows ten and Show all, and shows fewer again', async () => {
      await open({ said: many(34) });
      const group = within(inBlock(TOLD).getByRole('region', { name: 'Statements that do not exist' }));
      expect(group.getAllByRole('listitem')).toHaveLength(10);
      const all = group.getByRole('button', { name: 'Show all 34' });
      expect(all).toHaveAttribute('aria-expanded', 'false');
      await userEvent.click(all);
      expect(group.getAllByRole('listitem')).toHaveLength(34);
      await userEvent.click(group.getByRole('button', { name: 'Show fewer' }));
      expect(group.getAllByRole('listitem')).toHaveLength(10);
    });

    it('has no button for ten', async () => {
      await open({ said: many(10) });
      expect(inBlock(TOLD).queryByRole('button', { name: /^Show all/ })).toBeNull();
    });

    it('keeps hundreds of answers to the lines in view, with every one still to be had', async () => {
      await open({ said: many(600) });
      expect(inBlock(TOLD).getAllByRole('listitem')).toHaveLength(10);
      expect(inBlock(TOLD).getByRole('button', { name: 'Show all 600' })).toBeTruthy();
    });
  });

  describe('the click after a take back', () => {
    const three = [1, 2, 3].map((n) => mine(`s${n}`, 'no_statement', { account: A1, from: `2031-0${n}-01`, until: `2031-0${n}-28` }));

    it('does not press the next line, which has moved up under the pointer, until a moment has passed', async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      const tick = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
      const { calls, state } = await open({ said: three }, { take_back: () => ((state.said = state.said.slice(1)), stored()) }, 600);
      await tick(700);
      const first = () => inBlock(TOLD).getAllByRole('button', { name: /^Take back:/ })[0];
      fireEvent.click(first());
      await tick(0);
      expect(sent(calls, 'take_back')).toHaveLength(1);
      fireEvent.click(first());
      await tick(0);
      expect(sent(calls, 'take_back')).toHaveLength(1);
      await tick(700);
      fireEvent.click(first());
      await tick(0);
      expect(sent(calls, 'take_back')).toHaveLength(2);
    });

    it('moves the focus to the heading of the block, and says it in a note', async () => {
      const { state } = await open({ said: three }, { take_back: () => ((state.said = state.said.slice(1)), stored()) });
      await press(block(TOLD), /^Take back: Checking 4417 has no statement for Jan/);
      expect(within(block(TOLD)).getByRole('heading', { level: 2 })).toHaveFocus();
      expect(note()).toHaveTextContent('Taken back: Checking 4417 has no statement for Jan 1, 2031 to Jan 28, 2031.');
    });
  });

  describe('another year', () => {
    const changes: Change[] = [
      { year: 2030, place: { kind: 'business', id: C1, name: 'Supplies' }, before: { count: 3, amount: '10.00' }, after: { count: 2, amount: '5.00' } },
    ];
    const one = mine('s', 'no_statement', { account: A1, from: '2031-02-01', until: '2031-02-28' });

    it('is asked about before it is stored, in the line, and stored with what he read once he says yes', async () => {
      const { calls } = await open(
        { said: [one] },
        { take_back: (args) => ((args.on as { seen?: string }).seen ? stored() : { code: 'also_changes', changes, seen: 'abc' }) },
      );
      await press(block(TOLD), /^Take back/);
      const line = within(inBlock(TOLD).getByRole('listitem'));
      expect(line.getByRole('heading', { name: 'This also changes 2030, which you have worked on' })).toBeTruthy();
      expect(line.queryByRole('button', { name: /^Take back/ })).toBeNull();
      await userEvent.click(line.getByRole('button', { name: 'Yes, change 2030 too' }));
      await flush();
      expect(sent(calls, 'take_back').map((a) => a.on)).toEqual([{ year: 2031 }, { year: 2031, seen: 'abc' }]);
    });

    it('stores nothing and says so when he says no', async () => {
      const { calls } = await open({ said: [one] }, { take_back: () => ({ code: 'also_changes', changes, seen: 'abc' }) });
      await press(block(TOLD), /^Take back/);
      await userEvent.click(inBlock(TOLD).getByRole('button', { name: 'No, change nothing' }));
      await flush();
      expect(sent(calls, 'take_back')).toHaveLength(1);
      expect(inBlock(TOLD).getByText(/Nothing was changed/)).toBeTruthy();
      expect(inBlock(TOLD).getByRole('button', { name: /^Take back/ })).toBeTruthy();
    });

    it('says what a year he has not begun got, in the note, with See what changed', async () => {
      await open({ said: [one] }, { take_back: () => stored(changes) });
      await press(block(TOLD), /^Take back/);
      expect(note()).toHaveTextContent('This also set 2030.');
      expect(within(note()).getByRole('button', { name: 'See what changed' })).toBeTruthy();
    });
  });

  it('keeps the line and says why when the records refuse', async () => {
    await open({ said: [mine('s', 'no_statement', { account: A1, from: '2031-02-01' })] }, { take_back: () => ({ code: 'not_stored' }) });
    await press(block(TOLD), /^Take back/);
    expect(inBlock(TOLD).getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
    expect(inBlock(TOLD).getByRole('button', { name: /^Take back/ })).toBeTruthy();
  });

  it('says it was saved after a fault when the answer is gone', async () => {
    const { state } = await open({ said: [mine('s', 'no_statement', { account: A1, from: '2031-02-01' })] }, { take_back: () => ((state.said = []), { code: 'fault' }) });
    await press(block(TOLD), /^Take back/);
    expect(note()).toHaveTextContent('It was saved.');
  });
});

describe('Your accounts', () => {
  const owner = (id: string, more: Partial<Said> = {}): Said => mine(id, 'owner', { account: A1, choice: 'business', click: 'urn:harvest:click/1', per_year: [{ year: 2031, count: 5 }, { year: 2030, count: 212 }], ...more });

  it('shows each account with what it is used for, since when, and how much that decides about', async () => {
    await open({ said: [owner('o1'), owner('o2', { card: '8820', choice: 'other', name: 'Invented Holdings', from: '2031-01-01', per_year: [{ year: 2031, count: 1 }] }), owner('o3', { account: A3, choice: 'both' })] });
    const lines = inBlock('Your accounts').getAllByRole('listitem');
    expect(lines).toHaveLength(5);
    expect(lines[0]).toHaveTextContent('Checking 4417');
    expect(lines[0]).toHaveTextContent('Only for the business. Holds for all years.');
    expect(lines[0]).toHaveTextContent('This decides about every payment on Checking 4417 in every year: 5 payments in 2031, 212 in 2030.');
    expect(lines[1]).toHaveTextContent('Card 8820');
    expect(lines[1]).toHaveTextContent('Belongs to Invented Holdings. Holds from Jan 1, 2031.');
    expect(lines[1]).toHaveTextContent('payment on Card 8820 in every year: 1 payment in 2031.');
  });

  it('says when an account has no answer yet, and does not call it nothing', async () => {
    await open({ said: [owner('o1')] });
    const line = inBlock('Your accounts').getAllByRole('listitem')[1];
    expect(line).toHaveTextContent('8820');
    expect(line).toHaveTextContent('Not answered yet.');
    expect(within(line).getByRole('button', { name: 'Say what account ending 8820 is used for' })).toBeTruthy();
  });

  it('says that an answer which changed in a year holds for the years before it, and the new one from it', async () => {
    await open({ said: [owner('o1'), owner('o2', { choice: 'both', from: '2031-01-01', per_year: [{ year: 2031, count: 5 }] })] });
    const line = inBlock('Your accounts').getAllByRole('listitem')[0];
    expect(line).toHaveTextContent('Only for the business. Holds for the years before Jan 1, 2031.');
    expect(line).toHaveTextContent('Both. Holds from Jan 1, 2031.');
  });

  it('says there is no number where the app gives none', async () => {
    await open({ said: [owner('o1', { per_year: undefined })] });
    expect(inBlock('Your accounts').getAllByRole('listitem')[0]).toHaveTextContent('This decides about every payment on Checking 4417, in every year.');
  });

  it('names someone else without a name as someone else', async () => {
    await open({ said: [owner('o1', { choice: 'other' })] });
    expect(inBlock('Your accounts').getAllByRole('listitem')[0]).toHaveTextContent('Belongs to someone else or another company. Holds for all years.');
  });

  it('lists an account the year does not name, answered earlier', async () => {
    await open({ said: [owner('o1', { account: 'urn:harvest:account/9' })] });
    expect(inBlock('Your accounts').getAllByRole('listitem')).toHaveLength(5);
  });

  it('says no account is known where none is', async () => {
    await open({ year: ledger({ accounts: [] }) });
    expect(inBlock('Your accounts').getByText('No account is known yet. Add your statements first.')).toBeTruthy();
  });

  describe('Change', () => {
    it('opens the form that first asks what was wrong, with nothing chosen, and closes with Cancel', async () => {
      await open({ said: [owner('o1')] });
      await press(block('Your accounts'), 'Change what Checking 4417 is used for');
      const form = inBlock('Your accounts');
      expect(form.getByRole('radiogroup', { name: 'What was wrong?' })).toBeTruthy();
      expect(form.getByRole('button', { name: 'Save' })).toBeDisabled();
      expect(form.queryByRole('button', { name: 'Change what Checking 4417 is used for' })).toBeNull();
      await press(block('Your accounts'), 'Cancel');
      expect(form.queryByRole('radiogroup', { name: 'What was wrong?' })).toBeNull();
    });

    it('takes the old answer back and stores the new one when it was wrong from the start, and closes', async () => {
      const said = [owner('o1')];
      const { calls, state } = await open(
        { said },
        {
          take_back: () => ((state.said = []), stored()),
          own: () => ((state.said = [owner('o2', { choice: 'personal' })]), stored()),
        },
      );
      await press(block('Your accounts'), 'Change what Checking 4417 is used for');
      await userEvent.click(inBlock('Your accounts').getByRole('radio', { name: 'It was wrong from the start' }));
      await userEvent.click(inBlock('Your accounts').getByRole('radio', { name: 'Only personal' }));
      await press(block('Your accounts'), 'Save');
      expect(sent(calls, 'take_back')[0].answers).toEqual(['urn:harvest:answer/o1']);
      expect(sent(calls, 'own')[0].accounts).toEqual([{ account: A1, choice: 'personal' }]);
      expect(inBlock('Your accounts').queryByRole('radiogroup', { name: 'What was wrong?' })).toBeNull();
      expect(inBlock('Your accounts').getAllByRole('listitem')[0]).toHaveTextContent('Only personal.');
      expect(block('Your accounts').querySelector('h2')).toHaveFocus();
    });

    it('asks an account with no answer like a new one', async () => {
      await open({ said: [owner('o1')] });
      await press(block('Your accounts'), 'Say what account ending 8820 is used for');
      expect(inBlock('Your accounts').queryByRole('radiogroup', { name: 'What was wrong?' })).toBeNull();
      expect(inBlock('Your accounts').getByRole('radiogroup', { name: 'account ending 8820' })).toBeTruthy();
    });

    it('holds back "Update now" for Settings, not for Needs review, while an answer is chosen', async () => {
      await open({ said: [owner('o1')] });
      expect(unsavedScreen()).toBeUndefined();
      await press(block('Your accounts'), 'Change what Checking 4417 is used for');
      await userEvent.click(inBlock('Your accounts').getByRole('radio', { name: 'It was wrong from the start' }));
      expect(unsavedScreen()).toBe('Settings');
    });
  });
});

describe('Your categories', () => {
  const rent = { id: C2, name: 'Rent received', kind: 'income' as const };
  const supplies = { id: C1, name: 'Supplies', kind: 'expense' as const };
  const withBoth = () => ledger({ categories: [supplies, rent] });

  it('lists each with its kind and its payments in the year at the top, and does not offer to remove one', async () => {
    await open({ year: withBoth() });
    const lines = inBlock('Your categories').getAllByRole('listitem');
    expect(lines[0]).toHaveTextContent('Supplies');
    expect(lines[0]).toHaveTextContent('A cost');
    expect(lines[0]).toHaveTextContent('14 payments in 2031');
    expect(lines[1]).toHaveTextContent('Rent received');
    expect(lines[1]).toHaveTextContent('Income');
    expect(lines[1]).toHaveTextContent('No payment in 2031');
    expect(inBlock('Your categories').queryByRole('button', { name: /Remove|Delete/ })).toBeNull();
    expect(block('Your categories')).toHaveTextContent('A category cannot be removed. One without payments counts nothing, and can be renamed and used for something else.');
  });

  it('says a category of his own overview in his words', async () => {
    await open({ year: ledger({ categories: [{ id: C1, name: 'Loans', kind: 'not_counted' }] }) });
    expect(inBlock('Your categories').getAllByRole('listitem')[0]).toHaveTextContent('Only for my own overview');
  });

  it('says so when there is no category', async () => {
    await open({ year: ledger({ categories: [] }) });
    expect(inBlock('Your categories').getByText(/No category yet/)).toBeTruthy();
  });

  describe('its kind', () => {
    const kindOf = (name: string) => inBlock('Your categories').getByRole('radio', { name });
    const start = async (extra: Handlers = {}) => {
      const run = await open({ year: withBoth() }, extra);
      await press(block('Your categories'), 'Change the kind of Supplies');
      return run;
    };

    it('says before he clicks that the whole category moves, in every year, with this year counted', async () => {
      await start();
      await userEvent.click(kindOf('Income'));
      expect(inBlock('Your categories').getByText('Every payment filed under Supplies, in every year, would count as income: 14 payments in 2031, and all of them in the other years.')).toBeTruthy();
      expect(inBlock('Your categories').getByRole('button', { name: 'Save kind' })).toBeEnabled();
    });

    it('cannot be saved before another kind is chosen, and the kind it has is not offered', async () => {
      await start();
      expect(inBlock('Your categories').getByRole('button', { name: 'Save kind' })).toBeDisabled();
      expect(kindOf('A cost')).toBeDisabled();
    });

    it('sends the kind, names what it is now, and says Change again opens it', async () => {
      const { calls, state } = await start({ category_kind: () => ({ click: null, changed: [] }) });
      await userEvent.click(kindOf('Income'));
      await press(block('Your categories'), 'Save kind');
      expect(sent(calls, 'category_kind')).toEqual([{ category: C1, kind: 'income', on: { year: 2031 } }]);
      expect(note()).toHaveTextContent('Supplies is now income, no longer a cost.');
      expect(within(note()).queryByRole('button', { name: 'Undo' })).toBeNull();
      expect(inBlock('Your categories').queryByRole('radio', { name: 'Income' })).toBeNull();
      expect(state).toBeTruthy();
      await userEvent.click(within(note()).getByRole('button', { name: 'Change' }));
      expect(kindOf('Income')).toBeTruthy();
    });

    it('says Rent received is now a cost, no longer income', async () => {
      await open({ year: withBoth() }, { category_kind: () => ({ click: null, changed: [] }) });
      await press(block('Your categories'), 'Change the kind of Rent received');
      await userEvent.click(kindOf('A cost'));
      await press(block('Your categories'), 'Save kind');
      expect(note()).toHaveTextContent('Rent received is now a cost, no longer income.');
    });

    it('asks first about a year he has begun, and goes on with what he read', async () => {
      const changes: Change[] = [{ year: 2030, place: { kind: 'income' }, before: { count: 0, amount: '0.00' }, after: { count: 2, amount: '30.00' } }];
      const { calls } = await start({ category_kind: (args) => ((args.on as { seen?: string }).seen ? { click: null, changed: [] } : { code: 'also_changes', changes, seen: 'abc' }) });
      await userEvent.click(kindOf('Income'));
      await press(block('Your categories'), 'Save kind');
      expect(inBlock('Your categories').getByRole('heading', { name: 'This also changes 2030, which you have worked on' })).toBeTruthy();
      await press(block('Your categories'), 'Yes, change 2030 too');
      expect(sent(calls, 'category_kind').map((a) => a.on)).toEqual([{ year: 2031 }, { year: 2031, seen: 'abc' }]);
      expect(note()).toHaveTextContent('Supplies is now income, no longer a cost.');
    });

    it('says what a year he has not begun got, and keeps what he chose when it is refused', async () => {
      await start({ category_kind: () => ({ code: 'not_stored' }) });
      await userEvent.click(kindOf('Income'));
      await press(block('Your categories'), 'Save kind');
      expect(inBlock('Your categories').getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
      expect(kindOf('Income')).toBeChecked();
    });

    it('says it was saved after a fault when the records hold the kind', async () => {
      let done = false;
      await start({
        category_kind: () => ((done = true), { code: 'fault' }),
        year: () => ledger({ categories: [{ ...supplies, kind: done ? 'income' : 'expense' }, rent] }),
      });
      await userEvent.click(kindOf('Income'));
      await press(block('Your categories'), 'Save kind');
      expect(note()).toHaveTextContent('It was saved.');
    });

    it('closes without saving', async () => {
      await start();
      await press(block('Your categories'), 'Cancel');
      expect(inBlock('Your categories').queryByRole('radiogroup')).toBeNull();
    });
  });

  describe('its name', () => {
    const start = async (extra: Handlers = {}) => {
      const run = await open({ year: withBoth() }, extra);
      await press(block('Your categories'), 'Change the name of Supplies');
      await userEvent.type(inBlock('Your categories').getByRole('textbox', { name: 'Name' }), 'Parts');
      return run;
    };

    it('is changed here, saved by itself, with nothing to undo', async () => {
      const { calls } = await start({ rename: () => ({ click: null, changed: [] }) });
      expect(inBlock('Your categories').getByRole('textbox', { name: 'Name' })).toHaveAttribute('placeholder', 'Supplies');
      await press(block('Your categories'), 'Save name');
      expect(sent(calls, 'rename')).toEqual([{ id: C1, name: 'Parts', on: { year: 2031 } }]);
      expect(note()).toHaveTextContent('Renamed: Parts.');
      expect(within(note()).queryByRole('button', { name: 'Undo' })).toBeNull();
      expect(inBlock('Your categories').queryByRole('textbox', { name: 'Name' })).toBeNull();
    });

    it('holds back "Update now" for Settings while a name is typed', async () => {
      await start();
      expect(unsavedScreen()).toBe('Settings');
    });

    it('cannot be saved empty or unchanged', async () => {
      await open({ year: withBoth() });
      await press(block('Your categories'), 'Change the name of Supplies');
      expect(inBlock('Your categories').getByRole('button', { name: 'Save name' })).toBeDisabled();
      await userEvent.type(inBlock('Your categories').getByRole('textbox', { name: 'Name' }), 'Supplies');
      expect(inBlock('Your categories').getByRole('button', { name: 'Save name' })).toBeDisabled();
    });

    it('keeps what he typed when it was refused', async () => {
      await start({ rename: () => ({ code: 'name_taken' }) });
      await press(block('Your categories'), 'Save name');
      expect(inBlock('Your categories').getByRole('alert')).toHaveTextContent('There is already one with that name.');
      expect(inBlock('Your categories').getByRole('textbox', { name: 'Name' })).toHaveValue('Parts');
    });

    it('says it was saved after a fault when the records hold the name', async () => {
      let done = false;
      await start({
        rename: () => ((done = true), { code: 'fault' }),
        year: () => ledger({ categories: [{ ...supplies, name: done ? 'Parts' : 'Supplies' }, rent] }),
      });
      await press(block('Your categories'), 'Save name');
      expect(note()).toHaveTextContent('It was saved.');
    });

    it('closes without saving', async () => {
      await start();
      await press(block('Your categories'), 'Cancel');
      expect(inBlock('Your categories').queryByRole('textbox', { name: 'Name' })).toBeNull();
    });
  });
});

describe('Automatic filing rules', () => {
  it('shows shop, filed under, from, the count and amount of the year at the top, and Remove', async () => {
    await open({ rules: [rule(1)] });
    const table = inBlock('Automatic filing rules').getByRole('table', { name: 'Automatic filing rules' });
    expect(within(table).getAllByRole('columnheader').map((h) => h.textContent)).toEqual(['Shop', 'Always filed under', 'From', 'Filed in 2031', 'Amount', 'Action']);
    const cells = within(table).getAllByRole('row')[1];
    expect(within(cells).getByRole('rowheader')).toHaveTextContent('INVENTED SHOP');
    expect(cells).toHaveTextContent('Supplies');
    expect(cells).toHaveTextContent('From Jan 1, 2031');
    expect(cells).toHaveTextContent('14');
    expect(cells).toHaveTextContent('$612.40');
    expect(within(cells).getByRole('button', { name: 'Remove the rule for INVENTED SHOP' })).toBeTruthy();
    expect(inBlock('Automatic filing rules').getByText('1 rule')).toBeTruthy();
  });

  it('says before he clicks what it files in every year, and what stops when it goes', async () => {
    await open({ rules: [rule(1)] });
    expect(inBlock('Automatic filing rules').getByText('It files 14 payments in 2031 ($612.40) and 9 payments in 2030 ($233.10), and later ones by itself. Without it they wait in Needs review.')).toBeTruthy();
    expect(inBlock('Automatic filing rules').getByText('A payment above $25.00 is still asked about.')).toBeTruthy();
  });

  it('says that a rule that has filed nothing yet has filed nothing, and shows no figure for a year it did not file', async () => {
    await open({ rules: [rule(1, { filed: [], up_to: null })] });
    expect(inBlock('Automatic filing rules').getByText('It has filed no payment yet. It files later ones of this shop by itself.')).toBeTruthy();
    const row = inBlock('Automatic filing rules').getAllByRole('row')[1];
    expect(row).toHaveTextContent('None');
    expect(block('Automatic filing rules')).not.toHaveTextContent('still asked about');
  });

  it('says how many payments of the shop he filed another way, only when there are some', async () => {
    await open({ rules: [rule(1, { otherwise: 1 }), rule(2, { text: 'OTHER SHOP', otherwise: 0 })] });
    expect(inBlock('Automatic filing rules').getAllByText('You filed 1 payment of this shop another way.')).toHaveLength(1);
  });

  it('says it in the plural', async () => {
    await open({ rules: [rule(1, { otherwise: 3 })] });
    expect(inBlock('Automatic filing rules').getByText('You filed 3 payments of this shop another way.')).toBeTruthy();
  });

  it.each([
    ['personal', { used: 'personal' as const, category: null }, 'Personal'],
    ['set_aside', { used: 'set_aside' as const, category: null }, 'Not counted again'],
    ['transfer', { used: 'transfer' as const, category: null, to: [A3, A1] }, 'Payment to Savings 1002 and Checking 4417'],
    ['review', { used: 'review' as const, category: null }, 'Ask me each time'],
    ['unknown category', { category: 'urn:harvest:category/99' }, 'A shop'],
  ])('words a rule of %s', async (_, more, filed) => {
    await open({ rules: [rule(1, more)] });
    expect(inBlock('Automatic filing rules').getAllByRole('row')[1]).toHaveTextContent(filed);
  });

  it('words a rule whose payments are all gone as a shop, and money received as received', async () => {
    await open({ rules: [rule(1, { text: null, filed: [{ year: 2031, count: 2, amount: '-30.00' }] })] });
    const row = inBlock('Automatic filing rules').getAllByRole('row')[1];
    expect(within(row).getByRole('rowheader')).toHaveTextContent('A shop');
    expect(row).toHaveTextContent('+$30.00');
  });

  it('says there is no rule when there is none, once it is read', async () => {
    await open({ rules: [] });
    expect(inBlock('Automatic filing rules').getByText(/You have no rules/)).toBeTruthy();
    expect(inBlock('Automatic filing rules').queryByRole('table')).toBeNull();
  });

  describe('Remove', () => {
    const moved = (n: number): Change[] => [{ year: 2031, place: { kind: 'not_filed' }, before: { count: 3, amount: '10.00' }, after: { count: 3 + n, amount: '622.40' } }];

    it('sends one take back of the rule, and tells what changed in this year in the note', async () => {
      const { calls, state } = await open({ rules: [rule(1)] }, { take_back: () => ((state.rules = []), stored(moved(14))) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP');
      expect(sent(calls, 'take_back')).toEqual([{ answers: ['urn:harvest:answer/rule1'], on: { year: 2031 } }]);
      expect(note()).toHaveTextContent('Rule removed: always Supplies, for INVENTED SHOP. 14 payments of this year are no longer filed by it and wait in Needs review.');
      expect(note()).toHaveTextContent('Undo');
      expect(inBlock('Automatic filing rules').queryByRole('table')).toBeNull();
    });

    it('says no payment of this year was filed by it, when none was', async () => {
      await open({ rules: [rule(1)] }, { take_back: () => stored([]) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP');
      expect(note()).toHaveTextContent('Rule removed: always Supplies, for INVENTED SHOP. No payment of this year was filed by it.');
    });

    it('says one payment in the singular', async () => {
      await open({ rules: [rule(1)] }, { take_back: () => stored(moved(1)) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP');
      expect(note()).toHaveTextContent('1 payment of this year is no longer filed by it and wait');
    });

    it('tells the other years as 5.1 says: asks about a year he has begun, goes on with what he read', async () => {
      const other: Change[] = [{ year: 2030, place: { kind: 'business', id: C1, name: 'Supplies' }, before: { count: 9, amount: '233.10' }, after: { count: 0, amount: '0.00' } }];
      const { calls } = await open({ rules: [rule(1)] }, { take_back: (args) => ((args.on as { seen?: string }).seen ? stored(moved(14)) : { code: 'also_changes', changes: other, seen: 'abc' }) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP');
      const asking = inBlock('Automatic filing rules');
      expect(asking.getByText('Remove your rule: always Supplies, for INVENTED SHOP, tax year 2031')).toBeTruthy();
      expect(asking.getByRole('heading', { name: 'This also changes 2030, which you have worked on' })).toBeTruthy();
      expect(asking.queryByRole('button', { name: /^Remove/ })).toBeNull();
      await press(block('Automatic filing rules'), 'Yes, change 2030 too');
      expect(sent(calls, 'take_back').map((a) => a.on)).toEqual([{ year: 2031 }, { year: 2031, seen: 'abc' }]);
    });

    it('says what a year he has not begun got, in the note', async () => {
      const other: Change[] = [{ year: 2030, place: { kind: 'business', id: C1, name: 'Supplies' }, before: { count: 9, amount: '233.10' }, after: { count: 0, amount: '0.00' } }];
      await open({ rules: [rule(1)] }, { take_back: () => stored([...moved(14), ...other]) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP');
      expect(note()).toHaveTextContent('This also set 2030.');
    });

    it('keeps the rule when the records refuse, and says it was saved after a fault if the rule is gone', async () => {
      await open({ rules: [rule(1)] }, { take_back: () => ({ code: 'rule_there' }) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP');
      expect(inBlock('Automatic filing rules').getByRole('alert')).toBeTruthy();
    });

    it('says it was saved after a fault when the rule is gone', async () => {
      const { state } = await open({ rules: [rule(1)], said: [mine('rule1', 'rule')] }, { take_back: () => ((state.said = []), { code: 'fault' }) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP');
      expect(note()).toHaveTextContent('It was saved.');
    });
  });
});

describe('Filing by itself', () => {
  const choice = (name: string) => inBlock('Filing by itself').getByRole('radio', { name });

  it('shows the four choices with the set one chosen, and says first that it files nothing by itself yet', async () => {
    await open({ certainty: { at_least: 95, may_start: false } });
    const where = inBlock('Filing by itself');
    expect(where.getAllByRole('radio').map((r) => r.closest('label')!.textContent)).toEqual(['90% (as set up)', '95%', '99%', 'Never: only suggest']);
    expect(choice('95%')).toBeChecked();
    expect(block('Filing by itself').querySelector('.panel-body')!.firstElementChild).toHaveTextContent('HARVEST does not file from your history yet. It only suggests. Your choice is kept for the day it may.');
    expect(where.getByRole('radiogroup', { name: 'How sure must HARVEST be before it files by itself?' })).toBeTruthy();
    expect(where.getByRole('button', { name: 'Save' })).toBeDisabled();
    expect(where.getByRole('button', { name: 'Save' })).toHaveAccessibleDescription('This is what is saved now.');
    expect(block('Filing by itself')).not.toHaveTextContent('at least');
  });

  it('shows no figure of past cases', async () => {
    await open({});
    expect(block('Filing by itself').textContent).not.toMatch(/\d+ (of|cases|times)/);
  });

  it('stores the choice with one click, and says again that it files nothing by itself yet', async () => {
    const { calls, state } = await open({}, { set_certainty: (args) => ((state.certainty = { at_least: args.at_least, may_start: false }), stored()) });
    await userEvent.click(choice('99%'));
    await press(block('Filing by itself'), 'Save');
    expect(sent(calls, 'set_certainty')).toEqual([{ at_least: 99, on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Saved: HARVEST must be at least 99% sure. It files nothing by itself yet.');
    expect(note()).toHaveTextContent('Undo');
    expect(choice('99%')).toBeChecked();
    expect(inBlock('Filing by itself').getByRole('button', { name: 'Save' })).toBeDisabled();
  });

  it('reads Never as only suggesting', async () => {
    const { calls, state } = await open({}, { set_certainty: (args) => ((state.certainty = { at_least: args.at_least, may_start: false }), stored()) });
    await userEvent.click(choice('Never: only suggest'));
    await press(block('Filing by itself'), 'Save');
    expect(sent(calls, 'set_certainty')[0].at_least).toBe(100);
    expect(note()).toHaveTextContent('Saved: HARVEST only suggests. It files nothing by itself yet.');
  });

  it('says what it does once HARVEST may file from his history, and no longer that it does not', async () => {
    await open({ certainty: { at_least: 95, may_start: true } });
    expect(inBlock('Filing by itself').getByText('HARVEST files a payment by itself only when it is at least 95% sure. Each filing can be undone.')).toBeTruthy();
    expect(block('Filing by itself')).not.toHaveTextContent('does not file from your history yet');
    await userEvent.click(choice('Never: only suggest'));
    expect(inBlock('Filing by itself').getByText('HARVEST files a payment by itself only when it is at least 95% sure. Each filing can be undone.')).toBeTruthy();
  });

  it('says Never reads as never', async () => {
    await open({ certainty: { at_least: 100, may_start: true } });
    expect(inBlock('Filing by itself').getByText('HARVEST only suggests, and never files a payment by itself.')).toBeTruthy();
  });

  it('says it with no "files nothing yet" once it may', async () => {
    const { state } = await open({ certainty: { at_least: 90, may_start: true } }, { set_certainty: () => ((state.certainty = { at_least: 99, may_start: true }), stored()) });
    await userEvent.click(choice('99%'));
    await press(block('Filing by itself'), 'Save');
    expect(note()).toHaveTextContent('Saved: HARVEST must be at least 99% sure.');
    expect(note()).not.toHaveTextContent('files nothing by itself yet');
  });

  it('is held to 5.1: asks about a year he has begun, and stores with what he read', async () => {
    const changes: Change[] = [{ year: 2030, place: { kind: 'business', id: C1, name: 'Supplies' }, before: { count: 3, amount: '10.00' }, after: { count: 4, amount: '20.00' } }];
    const { calls, state } = await open({}, { set_certainty: (args) => ((args.on as { seen?: string }).seen ? ((state.certainty = { at_least: 95, may_start: false }), stored()) : { code: 'also_changes', changes, seen: 'abc' }) });
    await userEvent.click(choice('95%'));
    await press(block('Filing by itself'), 'Save');
    expect(inBlock('Filing by itself').getByRole('heading', { name: 'This also changes 2030, which you have worked on' })).toBeTruthy();
    expect(inBlock('Filing by itself').queryByRole('button', { name: 'Save' })).toBeNull();
    await press(block('Filing by itself'), 'Yes, change 2030 too');
    expect(sent(calls, 'set_certainty').map((a) => a.on)).toEqual([{ year: 2031 }, { year: 2031, seen: 'abc' }]);
  });

  it('keeps his choice when the records refuse', async () => {
    await open({}, { set_certainty: () => ({ code: 'not_stored' }) });
    await userEvent.click(choice('95%'));
    await press(block('Filing by itself'), 'Save');
    expect(inBlock('Filing by itself').getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
    expect(choice('95%')).toBeChecked();
  });

  it('says it was saved after a fault when the records hold the choice', async () => {
    const { state } = await open({}, { set_certainty: (args) => ((state.certainty = { at_least: args.at_least, may_start: false }), { code: 'fault' }) });
    await userEvent.click(choice('95%'));
    await press(block('Filing by itself'), 'Save');
    expect(note()).toHaveTextContent('It was saved.');
  });

  it('keeps a choice he has not saved when he goes to another screen and comes back', async () => {
    await open({});
    await userEvent.click(choice('99%'));
    await go(/^Overview/);
    await go(/^Settings/);
    expect(choice('99%')).toBeChecked();
  });

  it('goes back to what is saved when he picks it again', async () => {
    await open({});
    await userEvent.click(choice('99%'));
    await userEvent.click(choice('90% (as set up)'));
    expect(inBlock('Filing by itself').getByRole('button', { name: 'Save' })).toBeDisabled();
  });
});

describe('the contract', () => {
  it('reads the answers of filing.json: the owner answer, and the pair of the shop', async () => {
    const said = filing.answers as unknown as Said[];
    await open({ said, rules: filing.rules as unknown as RuleView[], certainty: filing.certainty });
    expect(inBlock(TOLD).getAllByRole('listitem')).toHaveLength(1);
    expect(inBlock('Automatic filing rules').getAllByRole('row')).toHaveLength(3);
    expect(inBlock('Your accounts').getAllByRole('listitem').length).toBeGreaterThan(0);
  });
});
