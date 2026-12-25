// W3 task 14: Settings holds what he told HARVEST: his accounts, categories, rules, the other
// answers, and how sure HARVEST must be. Driven through the app, as the other screens are.
import { act, cleanup, fireEvent, screen, within } from '@testing-library/react';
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
  // Every answer of the contract file, which the core's own test writes in the shape it sends.
  const real = (n: number) => (filing.answers as unknown as Said[]).find((a) => a.answer === `urn:harvest:answer/${n}`)!;
  const SENTENCES: [string, Said, string, string][] = [
    ['own_return no', real(4), 'It goes on my own tax return.', 'Nothing is counted differently. Needs review asks this again.'],
    ['own_return yes', real(3), 'The rental files its own tax return.', 'What you filed as pay between you and the rental is no longer counted as a cost, and waits in Needs review. Needs review asks this again.'],
    ['paid_from for an app', real(5), 'Payments of account ending 8820 were paid from Checking 4417.', 'HARVEST asks again which account paid.'],
    ['paid_from for one payment', real(6), 'The payment Mar 4, 2025, INVENTED SHOP, $12.50, on Checking 4417 was paid from Checking 4417.', 'HARVEST asks again which account paid it.'],
    ['paid_from for an app, none of these', { ...real(5), to: [], not_from: [A1, A3] }, 'Payments of account ending 8820 were paid from none of these: Checking 4417 and Savings 1002.', 'HARVEST asks again which account paid.'],
    ['same_money', real(7), 'Mar 4, 2025, INVENTED SHOP, $12.50, on Checking 4417 and Mar 4, 2025, INVENTED SHOP, $12.50, on account ending 8820 are the same payment.', 'HARVEST no longer counts them as one payment, may ask about them again, and may ask again about other payments of the same app that this answer matched.'],
    ['not_same', real(8), 'are two different payments.', 'They stay two payments, and HARVEST may ask again whether they are the same.'],
    ['join', real(9), 'INVENTED SHOP and INVENTED SHOP are one shop.', 'HARVEST treats them as two shops again, and may ask again. Payments a rule filed because of it wait in Needs review again.'],
    ['not_joined', real(10), 'are two shops.', 'HARVEST may ask again whether they are one shop.'],
    ['no_statement', real(11), 'Checking 4417 has no statement for Jul 1, 2025 to Jul 31, 2025.', 'HARVEST asks again for the statement of those days.'],
    ['closed', real(12), 'Checking 4417 was closed on Sep 21, 2025.', 'HARVEST asks again for the statements of that account after that day.'],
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

  it('says of an answer about an app\'s account which app it is, and never that a file is gone', async () => {
    await open({ said: [{ answer: 'urn:harvest:answer/f', kind: 'paid_from', account: APP, to: [A3], click: 'urn:harvest:click/1' }] });
    expect(inBlock(TOLD).getByText('Payments of Payapp were paid from Savings 1002.')).toBeTruthy();
    expect(block(TOLD)).not.toHaveTextContent('whose file is no longer counted');
  });

  it('tells apart the answers about two apps', async () => {
    const two = [APP, A2].map((account, i) => ({ answer: `urn:harvest:answer/f${i}`, kind: 'paid_from' as const, account, to: [A3], click: `urn:harvest:click/${i}` }));
    await open({ said: two });
    const lines = inBlock(TOLD).getAllByRole('listitem').map((li) => li.querySelector('.told-what')!.textContent);
    expect(lines).toEqual(['Payments of Payapp were paid from Savings 1002.', 'Payments of account ending 8820 were paid from Savings 1002.']);
  });

  it('shows every answer of the contract file in a sentence of its own, none as a gone file', async () => {
    await open({ said: filing.answers as unknown as Said[] });
    expect(block(TOLD)).not.toHaveTextContent('whose file is no longer counted');
    // Owners stand in their own block; the rule in the table.
    expect(inBlock(TOLD).getAllByRole('listitem')).toHaveLength((filing.answers as unknown[]).filter((a) => !['owner', 'rule'].includes((a as Said).kind)).length);
  });

  it('puts each kind into its group, in the order of the screen, and leaves accounts and rules to their blocks', async () => {
    await open({
      said: [
        mine('o', 'owner', { account: A1, choice: 'both' }),
        mine('rl', 'rule'),
        mine('c', 'no_statement', { account: A1, from: '2031-07-02' }),
        pair(1, 'not_same'),
        pair(2, 'same_money'),
        { ...real(5), answer: 'urn:harvest:answer/f' },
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
      expect(note()).toHaveTextContent('Taken back: Payapp: 12 pairs are different payments.');
      // The core takes back the ones that still hold, so the note promises no number.
      expect(note()).not.toHaveTextContent('12 answers');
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

  it('says it decides about no payment where the app counts none, which is not that it cannot say', async () => {
    await open({ said: [owner('o1', { per_year: undefined })] });
    expect(inBlock('Your accounts').getAllByRole('listitem')[0]).toHaveTextContent('This decides about every payment on Checking 4417 in every year. None is on it yet.');
    expect(block('Your accounts')).not.toHaveTextContent('HARVEST cannot say');
  });

  // F10: changed twice in one year, two answers begin the same day; only the later holds.
  it('shows only the later of two answers that begin the same day', async () => {
    await open({ said: [owner('o1'), owner('o2', { choice: 'both', from: '2031-01-01', per_year: [] }), owner('o3', { choice: 'personal', from: '2031-01-01', per_year: [{ year: 2031, count: 5 }] })] });
    const line = inBlock('Your accounts').getAllByRole('listitem')[0];
    expect(line).toHaveTextContent('Only personal. Holds from Jan 1, 2031.');
    expect(line).not.toHaveTextContent('Both.');
    expect(line.textContent!.match(/Holds from Jan 1, 2031/g)).toHaveLength(1);
    expect(line).toHaveTextContent('Only for the business. Holds for the years before Jan 1, 2031.');
  });

  // F12: from 2030 and then from 2031: the first says where it ends.
  it('says where an answer from a year ends when another begins later', async () => {
    await open({ said: [owner('o1', { from: '2030-01-01' }), owner('o2', { choice: 'both', from: '2031-01-01' })] });
    const line = inBlock('Your accounts').getAllByRole('listitem')[0];
    expect(line).toHaveTextContent('Only for the business. Holds from Jan 1, 2030, until Jan 1, 2031.');
    expect(line).toHaveTextContent('Both. Holds from Jan 1, 2031.');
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

    // F9: the core stores the name of someone else's account before it asks about another year.
    const other = async (why: RegExp | string, handlers: Handlers) => {
      const run = await open({ said: [owner('o1')] }, handlers);
      await press(block('Your accounts'), 'Change what Checking 4417 is used for');
      await userEvent.click(inBlock('Your accounts').getByRole('radio', { name: why }));
      await userEvent.click(inBlock('Your accounts').getByRole('radio', { name: 'Belongs to someone else or another company' }));
      await userEvent.type(inBlock('Your accounts').getByRole('textbox', { name: 'Whose is it?' }), 'Invented Holdings');
      return run;
    };

    it('says the name may be kept when the Save of a change in a year is refused', async () => {
      await other('It changed in 2031', { own: () => ({ code: 'not_stored' }) });
      await press(block('Your accounts'), 'Save');
      expect(inBlock('Your accounts').getByRole('alert')).toHaveTextContent('Your answer did not change. HARVEST may keep the name Invented Holdings. That changes no figure. The second step: It was not saved. Please try again.');
    });

    it('says it after the old answer was taken back, with the account having no answer', async () => {
      await other('It was wrong from the start', { take_back: () => stored(), own: () => ({ code: 'not_stored' }) });
      await press(block('Your accounts'), 'Save');
      expect(inBlock('Your accounts').getByRole('alert')).toHaveTextContent('Your old answer is taken back. This account has no answer now. HARVEST may keep the name Invented Holdings. That changes no figure.');
    });

    it('says it when he answers No to the question about another year', async () => {
      const changes: Change[] = [{ year: 2030, place: { kind: 'business', id: C1, name: 'Supplies' }, before: { count: 1, amount: '1.00' }, after: { count: 2, amount: '2.00' } }];
      await other('It changed in 2031', { own: () => ({ code: 'also_changes', changes, seen: 'abc' }) });
      await press(block('Your accounts'), 'Save');
      await press(block('Your accounts'), 'No, change nothing');
      expect(inBlock('Your accounts').getByRole('alert')).toHaveTextContent('Your answer did not change. HARVEST may keep the name Invented Holdings.');
    });

    it('says nothing of a name when none was typed', async () => {
      await open({ said: [owner('o1')] }, { own: () => ({ code: 'not_stored' }) });
      await press(block('Your accounts'), 'Change what Checking 4417 is used for');
      await userEvent.click(inBlock('Your accounts').getByRole('radio', { name: 'It changed in 2031' }));
      await userEvent.click(inBlock('Your accounts').getByRole('radio', { name: 'Both' }));
      await press(block('Your accounts'), 'Save');
      expect(block('Your accounts').textContent).not.toContain('may keep the name');
    });

    // F11: Cancel would take the question off the screen with the first step perhaps stored.
    it('has no Cancel while the form asks about another year', async () => {
      const changes: Change[] = [{ year: 2030, place: { kind: 'business', id: C1, name: 'Supplies' }, before: { count: 1, amount: '1.00' }, after: { count: 2, amount: '2.00' } }];
      await open({ said: [owner('o1')] }, { own: () => ({ code: 'also_changes', changes, seen: 'abc' }) });
      await press(block('Your accounts'), 'Change what Checking 4417 is used for');
      expect(inBlock('Your accounts').getByRole('button', { name: 'Cancel' })).toBeTruthy();
      await userEvent.click(inBlock('Your accounts').getByRole('radio', { name: 'It changed in 2031' }));
      await userEvent.click(inBlock('Your accounts').getByRole('radio', { name: 'Both' }));
      await press(block('Your accounts'), 'Save');
      expect(inBlock('Your accounts').getByRole('heading', { name: 'This also changes 2030, which you have worked on' })).toBeTruthy();
      expect(inBlock('Your accounts').queryByRole('button', { name: 'Cancel' })).toBeNull();
      await press(block('Your accounts'), 'No, change nothing');
      expect(inBlock('Your accounts').getByRole('button', { name: 'Cancel' })).toBeTruthy();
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

    // F13: a rule that files into the category goes on filing into it, under the new kind.
    it('says a rule that files into the category goes on doing so under the new kind, and names none else', async () => {
      await open({ year: withBoth(), rules: [rule(1), rule(2, { text: 'OTHER SHOP', category: C2 })] });
      await press(block('Your categories'), 'Change the kind of Supplies');
      expect(inBlock('Your categories').queryByText(/files into it/)).toBeNull();
      await userEvent.click(kindOf('Income'));
      expect(inBlock('Your categories').getByText('Your rule for INVENTED SHOP files into it, and goes on filing into it under the new kind.')).toBeTruthy();
      expect(block('Your categories')).not.toHaveTextContent('OTHER SHOP');
    });

    it('says it of several rules in the plural, and not at all where none files into it', async () => {
      await open({ year: withBoth(), rules: [rule(1), rule(2, { text: 'OTHER SHOP' }), rule(3, { text: 'THIRD SHOP', category: C2 })] });
      await press(block('Your categories'), 'Change the kind of Supplies');
      await userEvent.click(kindOf('Income'));
      expect(inBlock('Your categories').getByText('Your rules for INVENTED SHOP and OTHER SHOP file into it, and go on filing into it under the new kind.')).toBeTruthy();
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
    expect(within(cells).getByRole('button', { name: 'Remove the rule for INVENTED SHOP from Jan 1, 2031' })).toBeTruthy();
    expect(inBlock('Automatic filing rules').getByText('1 rule')).toBeTruthy();
  });

  it('says before he clicks what it files in every year, and what stops when it goes', async () => {
    await open({ rules: [rule(1)] });
    expect(inBlock('Automatic filing rules').getByText('It files 14 payments in 2031 ($612.40) and 9 payments in 2030 ($233.10), and later ones by itself. Without it, they are asked about again in Needs review.')).toBeTruthy();
    expect(inBlock('Automatic filing rules').getByText('A payment above $25.00 is still asked about.')).toBeTruthy();
  });

  it('says that a rule that has filed nothing yet has filed nothing, and shows no figure for a year it did not file', async () => {
    await open({ rules: [rule(1, { filed: [], up_to: null })] });
    expect(inBlock('Automatic filing rules').getByText('It has filed no payment yet. It files later ones of this shop by itself. Without it, they are asked about again in Needs review.')).toBeTruthy();
    const row = inBlock('Automatic filing rules').getAllByRole('row')[1];
    expect(row).toHaveTextContent('None');
    expect(block('Automatic filing rules')).not.toHaveTextContent('still asked about');
  });

  it('does not say that a rule he has just made has filed nothing when his answer filed the payments of the shop', async () => {
    // "Yes, always" files the payments it was asked about as his own answer; the rule itself has filed none.
    await open({ rules: [rule(1, { filed: [], up_to: null, otherwise: 12 })] });
    const rules = inBlock('Automatic filing rules');
    expect(rules.getByText('You filed 12 payments of this shop yourself with this answer. They stay as you filed them when the rule goes.')).toBeTruthy();
    expect(rules.getByText('The rule files later payments of this shop by itself. Without it, they are asked about again in Needs review.')).toBeTruthy();
    expect(block('Automatic filing rules')).not.toHaveTextContent('has filed no payment');
    expect(rules.queryByText(/You filed 12 payments of this shop yourself\. They stay/)).toBeNull();
    // One payment, in the singular.
    cleanup();
    await open({ rules: [rule(1, { filed: [], up_to: null, otherwise: 1 })] });
    expect(inBlock('Automatic filing rules').getByText('You filed 1 payment of this shop yourself with this answer. It stays as you filed it when the rule goes.')).toBeTruthy();
  });

  it('says how many payments of the shop he filed another way, only when there are some', async () => {
    await open({ rules: [rule(1, { otherwise: 1 }), rule(2, { text: 'OTHER SHOP', otherwise: 0 })] });
    expect(inBlock('Automatic filing rules').getAllByText('You filed 1 payment of this shop yourself. They stay as you filed them when the rule goes.')).toHaveLength(1);
  });

  it('says it in the plural', async () => {
    await open({ rules: [rule(1, { otherwise: 3 })] });
    expect(inBlock('Automatic filing rules').getByText('You filed 3 payments of this shop yourself. They stay as you filed them when the rule goes.')).toBeTruthy();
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
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP from Jan 1, 2031');
      expect(sent(calls, 'take_back')).toEqual([{ answers: ['urn:harvest:answer/rule1'], on: { year: 2031 } }]);
      expect(note()).toHaveTextContent('Rule removed: always Supplies, for INVENTED SHOP. 14 payments of 2031 were filed by it: 14 payments now wait in Needs review.');
      expect(note()).toHaveTextContent('Undo');
      expect(inBlock('Automatic filing rules').queryByRole('table')).toBeNull();
    });

    it('says it had filed no payment of this year, only when the rule filed none of it', async () => {
      await open({ rules: [rule(1, { filed: [{ year: 2030, count: 9, amount: '233.10' }] })] }, { take_back: () => stored([]) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP from Jan 1, 2031');
      expect(note()).toHaveTextContent('Rule removed: always Supplies, for INVENTED SHOP. It had filed no payment of 2031.');
    });

    it('says one payment in the singular', async () => {
      await open({ rules: [rule(1)] }, { take_back: () => stored(moved(1)) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP from Jan 1, 2031');
      expect(note()).toHaveTextContent('1 payment now waits in Needs review.');
    });

    // F16: where the payments go is told from what the core's `changed` really gives.
    const place = (kind: string, before: number, after: number, name?: string, id?: string): Change => ({ year: 2031, place: { kind: kind as never, ...(id ? { id } : {}), ...(name ? { name } : {}) }, before: { count: before, amount: '1.00' }, after: { count: after, amount: '1.00' } });

    it('says that an earlier rule of the shop takes the payments over, and not that none was filed or that they wait', async () => {
      const taken = [place('business', 14, 0, 'Supplies', C1), place('business', 0, 14, 'Rent received', C2)];
      await open({ rules: [rule(1, { then: { used: 'business', category: C2, since: '2030-01-01' } })] }, { take_back: () => stored(taken) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP from Jan 1, 2031');
      expect(note()).toHaveTextContent('14 payments of 2031 were filed by it: 14 payments are now filed under Rent received.');
      expect(note()).not.toHaveTextContent('Needs review');
      expect(note()).not.toHaveTextContent('no payment');
    });

    it('says before the click that the rule of an earlier day files them again', async () => {
      await open({ rules: [rule(1, { then: { used: 'business', category: C2, since: '2030-01-01' } })] });
      const text = inBlock('Automatic filing rules').getByText(/Without it/).textContent;
      expect(text).toContain('Without it, your rule from Jan 1, 2030 files them again, as Rent received.');
      expect(text).not.toContain('Needs review');
    });

    it('does not say that a rule files again what it only asks about', async () => {
      await open({ rules: [rule(1, { then: { used: 'review', category: null, since: '2030-01-01' } })] });
      const text = inBlock('Automatic filing rules').getByText(/Without it/).textContent;
      expect(text).toContain('Without it, they are asked about again in Needs review: your rule from Jan 1, 2030 says to ask each time.');
      expect(text).not.toContain('files them again');
    });

    it('names the upper amount of the rule that takes over', async () => {
      await open({ rules: [rule(1, { then: { used: 'business', category: C2, since: '2030-01-01', up_to: '40.00' } })] });
      expect(inBlock('Automatic filing rules').getByText(/Without it/)).toHaveTextContent('files them again, as Rent received. It asks about a payment above $40.00.');
    });

    it('says where a rule for moved money sends its payments, which is not always Needs review', async () => {
      const gone = [place('held', 2, 0), place('not_filed', 5, 7)];
      await open({ rules: [rule(1, { used: 'transfer', category: null, to: [A3], filed: [{ year: 2031, count: 2, amount: '15.00' }] })] }, { take_back: () => stored(gone) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP from Jan 1, 2031');
      expect(note()).toHaveTextContent('2 payments of 2031 were filed by it: 2 payments now wait in Needs review.');
    });

    it('says every part when fewer wait in Needs review than were filed, and where the rest went', async () => {
      const split = [place('business', 14, 0, 'Supplies', C1), place('not_filed', 3, 8), place('personal', 1, 10), place('waiting', 0, 1)];
      await open({ rules: [rule(1)] }, { take_back: () => stored(split) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP from Jan 1, 2031');
      expect(note()).toHaveTextContent('14 payments of 2031 were filed by it: 5 payments now wait in Needs review, 9 payments are now filed as Personal and 1 payment now waits for a statement.');
    });

    it('does not say where they went when the core tells of no place that grew', async () => {
      await open({ rules: [rule(1)] }, { take_back: () => stored([place('business', 14, 0, 'Supplies', C1)]) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP from Jan 1, 2031');
      expect(note()).toHaveTextContent('14 payments of 2031 were filed by it.');
      expect(note().textContent).not.toContain('Needs review');
    });

    it('words every place the payments can go to', async () => {
      const all = [place('set_aside', 0, 1), place('moved', 0, 2), place('held', 0, 1), place('business', 0, 1), place('twin', 0, 1)];
      await open({ rules: [rule(1)] }, { take_back: () => stored(all) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP from Jan 1, 2031');
      expect(note()).toHaveTextContent('1 payment is now not counted again, 2 payments are now money moved between your accounts, 1 payment cannot be counted yet, 1 payment is now filed for the business and 1 payment now stands under “twin”.');
    });

    it('tells two rules for one shop apart by their first day', async () => {
      await open({ rules: [rule(1), rule(2, { since: '2030-01-01' })] });
      expect(inBlock('Automatic filing rules').getAllByRole('button', { name: /^Remove the rule for INVENTED SHOP from/ }).map((b) => b.getAttribute('aria-label'))).toEqual([
        'Remove the rule for INVENTED SHOP from Jan 1, 2031',
        'Remove the rule for INVENTED SHOP from Jan 1, 2030',
      ]);
    });

    it('does not press the next rule, which has moved up under the pointer, until a moment has passed', async () => {
      vi.useFakeTimers({ shouldAdvanceTime: true });
      const tick = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
      const { calls, state } = await open({ rules: [rule(1), rule(2, { since: '2030-01-01', text: 'OTHER SHOP' })] }, { take_back: () => ((state.rules = state.rules.slice(1)), stored(moved(14))) }, 600);
      await tick(700);
      const first = () => inBlock('Automatic filing rules').getAllByRole('button', { name: /^Remove the rule/ })[0];
      fireEvent.click(first());
      await tick(0);
      fireEvent.click(first());
      await tick(0);
      expect(sent(calls, 'take_back')).toHaveLength(1);
      await tick(700);
      fireEvent.click(first());
      await tick(0);
      expect(sent(calls, 'take_back')).toHaveLength(2);
    });

    it('tells the other years as 5.1 says: asks about a year he has begun, goes on with what he read', async () => {
      const other: Change[] = [{ year: 2030, place: { kind: 'business', id: C1, name: 'Supplies' }, before: { count: 9, amount: '233.10' }, after: { count: 0, amount: '0.00' } }];
      const { calls } = await open({ rules: [rule(1)] }, { take_back: (args) => ((args.on as { seen?: string }).seen ? stored(moved(14)) : { code: 'also_changes', changes: other, seen: 'abc' }) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP from Jan 1, 2031');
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
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP from Jan 1, 2031');
      expect(note()).toHaveTextContent('This also set 2030.');
    });

    it('keeps the rule when the records refuse, and says it was saved after a fault if the rule is gone', async () => {
      await open({ rules: [rule(1)] }, { take_back: () => ({ code: 'rule_there' }) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP from Jan 1, 2031');
      expect(inBlock('Automatic filing rules').getByRole('alert')).toBeTruthy();
    });

    it('says it was saved after a fault when the rule is gone', async () => {
      const { state } = await open({ rules: [rule(1)], said: [mine('rule1', 'rule')] }, { take_back: () => ((state.said = []), { code: 'fault' }) });
      await press(block('Automatic filing rules'), 'Remove the rule for INVENTED SHOP from Jan 1, 2031');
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

  // F19: a choice that is picked and not saved must not read as the setting.
  it('says a choice that is not saved is not saved, and what is saved now', async () => {
    await open({});
    expect(inBlock('Filing by itself').getByText('This is what is saved now.')).toBeTruthy();
    await userEvent.click(choice('99%'));
    expect(inBlock('Filing by itself').getByText('Not saved yet. Saved now: 90%.')).toBeTruthy();
    expect(inBlock('Filing by itself').queryByText('This is what is saved now.')).toBeNull();
    expect(inBlock('Filing by itself').getByRole('button', { name: 'Save' })).toHaveAccessibleDescription('Not saved yet. Saved now: 90%.');
  });

  it('says it also when he comes back to a choice he did not save, and when never is what is saved', async () => {
    await open({ certainty: { at_least: 100, may_start: false } });
    await userEvent.click(choice('95%'));
    await go(/^Overview/);
    await go(/^Settings/);
    expect(inBlock('Filing by itself').getByText('Not saved yet. Saved now: Never.')).toBeTruthy();
  });

  it('goes back to what is saved when he picks it again', async () => {
    await open({});
    await userEvent.click(choice('99%'));
    await userEvent.click(choice('90% (as set up)'));
    expect(inBlock('Filing by itself').getByRole('button', { name: 'Save' })).toBeDisabled();
  });
});

// F21: his answers and rules are of all years: a year with nothing in it still shows them.
describe('a year with nothing in it', () => {
  const none = (names: YearView | 'fails' | 'empty') => (args: Record<string, unknown>) =>
    args.year === 2031 ? { code: 'empty_year' } : names === 'fails' ? Promise.reject(new Error('x')) : names === 'empty' ? { code: 'empty_year' } : names;
  const said = [mine('s', 'no_statement', { account: A1, from: '2031-07-02' })];

  it('still shows his answers, rules and accounts, with the names of the newest year that has papers', async () => {
    await open({ said: [...said, { ...mine('o', 'owner'), account: A1, choice: 'business' }], rules: [rule(1)] }, { year: none(ledger()) });
    expect(inBlock(TOLD).getByText('Checking 4417 was closed on Jul 2, 2031.')).toBeTruthy();
    expect(within(inBlock('Automatic filing rules').getAllByRole('row')[1]).getByRole('rowheader')).toHaveTextContent('INVENTED SHOP');
    expect(inBlock('Your accounts').getAllByRole('listitem')[0]).toHaveTextContent('Checking 4417');
    expect(block('Your accounts')).not.toHaveTextContent('Nothing is recorded');
    // What is the year's own still says so.
    expect(inBlock('Your categories').getByText('Nothing is recorded for 2031 yet. Choose another year at the top.')).toBeTruthy();
  });

  it('still takes an answer back from there', async () => {
    const { calls } = await open({ said }, { year: none(ledger()), take_back: () => stored() });
    await press(block(TOLD), /^Take back/);
    expect(sent(calls, 'take_back')[0].answers).toEqual(['urn:harvest:answer/s']);
  });

  it('shows the answers without names where no other year has papers, and says nothing is none', async () => {
    await open({ said, rules: [rule(1)] }, { year: none('empty'), years: () => [2031] });
    expect(inBlock(TOLD).getByText('Unnamed account was closed on Jul 2, 2031.')).toBeTruthy();
    expect(inBlock('Automatic filing rules').getAllByRole('row').length).toBeGreaterThan(1);
  });

  it('says a failed look of the other year so', async () => {
    await open({ said }, { year: none('fails') });
    expect(inBlock(TOLD).getByRole('alert')).toHaveTextContent('HARVEST cannot show this right now.');
  });
});

describe('what one Undo takes back', () => {
  it('offers one Undo after Take back all twelve, which sends the undo of that one click', async () => {
    const twelve = Array.from({ length: 12 }, (_, i) => mine(`p${i}`, 'not_same', { click: 'urn:harvest:click/5', charges: [shown(`a${i}`, APP, 'X'), shown(`b${i}`, A1, 'Y')] }));
    const { calls, state } = await open({ said: twelve }, { take_back: () => ((state.said = []), stored()), undo: () => stored() });
    await press(block(TOLD), /^Take back all 12/);
    expect(within(note()).getAllByRole('button', { name: 'Undo' })).toHaveLength(1);
    await press(note(), 'Undo');
    expect(sent(calls, 'undo')).toEqual([{ click: 'urn:harvest:click/1', year: 2031 }]);
  });
});

describe('the contract', () => {
  it('reads every answer and the rules of filing.json', async () => {
    const said = filing.answers as unknown as Said[];
    await open({ said, rules: filing.rules as unknown as RuleView[], certainty: filing.certainty });
    expect(inBlock('Automatic filing rules').getAllByRole('row')).toHaveLength(5);
    // The rule the core says is taken over by an earlier one says so before the click.
    expect(inBlock('Automatic filing rules').getByText(/your rule from Jan 1, 2024 files them again, as/)).toBeTruthy();
    expect(inBlock('Your accounts').getAllByRole('listitem').length).toBeGreaterThan(0);
    expect(block(TOLD)).not.toHaveTextContent('whose file is no longer counted');
  });
});
