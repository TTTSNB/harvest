// W3 task 8: a shop, the split, and filing the suggested shops together.
import { act, fireEvent, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import * as ipc from './ipc';
import type { Change, PlaceRef, Suggest, TodoView } from './ipc';
import { books, flush, go, pane, paneHeading, pay, press, queue, review, row, rowNames, sent, shop, todo, usual, year, type Books } from './reviewing';

// The detail page is not built: this one says which payment it was handed.
vi.mock('./screens/detail/Detail', () => ({ Detail: (p: { charge: string }) => <h1>Detail of {p.charge}</h1> }));

afterEach(() => vi.useRealTimers());

const SUPPLIES = 'urn:harvest:category/1';
const place = (kind: PlaceRef['kind'], id?: string): PlaceRef => ({ kind, ...(id ? { id, name: 'Supplies' } : {}) });
const moved = (p: PlaceRef, count: number, amount: string, y = 2031): Change => ({
  year: y, place: p, before: { count: 0, amount: '0.00' }, after: { count, amount },
});
const stored = (changed: Change[] = []) => ({ click: 'urn:harvest:click/1', changed });
const offered = (more: object = {}) => ({ offered: true, same_shop: [], years: [{ year: 2031, count: 2, amount: '30.00' }], ...more });

const hardware = [pay('h1', '10.00', 'HARDWARE', '2031-01-03'), pay('h2', '20.00', 'HARDWARE', '2031-12-12')];
const market = [pay('m1', '5.00', 'MARKET')];
const two = (suggestion: Suggest = { kind: 'new' }) => todo({ groups: [shop(hardware, suggestion), shop(market)] });

/** As the app: what is filed is not asked again. */
function filing(data: Books, more: Record<string, (args: Record<string, unknown>) => unknown> = {}, wait = 0) {
  const drop = (ids: string[]) => {
    const keep = (groups: TodoView['groups']) =>
      groups.map((g) => ({ ...g, charges: g.charges.filter((c) => !ids.includes(c.id)) })).filter((g) => g.charges.length);
    data.todo = { ...data.todo, groups: keep(data.todo.groups), suggested: keep(data.todo.suggested) };
  };
  return review(data, {
    would: () => ({ offered: false, same_shop: [], years: [] }),
    rules: () => [],
    file: (args) => (drop(args.charges as string[]), stored()),
    accept: (args) => (drop((args.groups as { charges: string[] }[]).flatMap((g) => g.charges)), stored()),
    split: (args) => (drop(args.charges as string[]), stored()),
    ...more,
  }, wait);
}

const inPane = () => within(pane());
const button = (name: string | RegExp) => inPane().getByRole('button', { name });
const click = async (name: string | RegExp) => {
  await userEvent.click(button(name));
  await flush();
};
const under = () => inPane().getByRole('combobox', { name: 'File under' }) as HTMLSelectElement;
const choose = async (label: string, box: HTMLElement = under()) => {
  await userEvent.selectOptions(box, label);
  await flush();
};
const options = (box: HTMLSelectElement) => [...box.options].map((o) => o.textContent);
const note = () => document.querySelector('.toast') as HTMLElement;
const tick = (name: RegExp) => inPane().getByRole('checkbox', { name });

describe('what is asked of a shop', () => {
  it('names the shop, the payments, their days and money', async () => {
    await filing(books({ todo: two() }));
    expect(paneHeading()).toHaveTextContent('HARDWARE');
    expect(pane()).toHaveTextContent('2 payments, Jan 3 to Dec 12, 2031, $30.00');
    expect(pane()).toHaveTextContent('How should this be filed?');
  });

  it('says "net" with a refund, and "received" for money that came in', async () => {
    const groups = [shop([pay('a', '10.00', 'BOTH'), pay('b', '-2.00', 'BOTH')]), shop([pay('c', '-9.00', 'PAYER')])];
    await filing(books({ todo: todo({ groups }) }));
    expect(pane()).toHaveTextContent('2 payments, Jan 5, 2031, $8.00 net');
    expect(pane()).toHaveTextContent('$2.00 received');
    expect(pane()).not.toHaveTextContent('+$');
    await press('Next question');
    expect(pane()).toHaveTextContent('1 payment, Jan 5, 2031, $9.00 received');
    expect(options(under()).slice(1, 3)).toEqual(['Rent received', 'Supplies']);
  });

  it.each<[Suggest, string | null, string]>([
    [usual(3), 'Suggested: Supplies', 'You filed this shop under Supplies 3 times, never otherwise.'],
    [{ kind: 'once', used: 'business', category: SUPPLIES }, 'Suggested: Supplies', 'Last time you filed this shop under Supplies.'],
    [{ kind: 'once', used: 'personal' }, 'Suggested: Personal', 'Last time you filed this shop under Personal.'],
    [{ kind: 'mixed', ways: [{ used: 'business', category: SUPPLIES, times: 3 }, { used: 'personal', times: 5 }] }, null,
      'You filed this shop as Supplies 3 times and as Personal 5 times. Please look at what was bought.'],
    [{ kind: 'mixed' }, null, 'HARVEST suggests different things for these payments. Please look at them one by one.'],
    [{ kind: 'new' }, null, 'This shop is new.'],
  ])('says why it is here: %o', async (suggestion, suggested, why) => {
    await filing(books({ todo: two(suggestion) }));
    expect(pane()).toHaveTextContent(why);
    if (suggested) {
      expect(pane()).toHaveTextContent(suggested);
      expect(pane()).toHaveTextContent('Nothing is filed until you click.');
    } else expect(pane()).not.toHaveTextContent('Suggested');
    expect(under().value).toBe(suggestion.category ? `cat:${SUPPLIES}` : '');
  });

  it('has the uses in one list, and chooses none for him', async () => {
    await filing(books({ todo: two() }));
    expect(options(under())).toEqual([
      'Choose one', 'Supplies', 'Rent received', 'Add a category', '──────', 'Moved between my accounts', 'Not counted again',
    ]);
    expect(button('File 2 payments')).toBeDisabled();
    expect(button('File 2 payments')).toHaveAccessibleDescription('Choose what to file under first.');
  });

  it('says what the click will change before he makes it', async () => {
    await filing(books({ todo: two() }));
    await choose('Supplies');
    expect(pane()).toHaveTextContent('This files 2 payments, $30.00, as Supplies. One Undo takes it back.');
  });
});

describe('filing a shop', () => {
  it('sends the ticked payments, prints the app’s figures and opens the next question', async () => {
    const data = books({ todo: two(usual()) });
    const { calls, kept } = await filing(data, {
      file: () => {
        data.todo = todo({ groups: [shop(market)] });
        return stored([moved(place('business', SUPPLIES), 2, '30.00'), moved(place('not_filed'), 0, '0.00')]);
      },
    });
    await click('File 2 payments');
    expect(sent(calls, 'file')).toEqual([{ charges: ['h1', 'h2'], used: { used: 'business', category: SUPPLIES }, offered: true, on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Filed 2 payments, $30.00, as Supplies.');
    expect(paneHeading()).toHaveTextContent('MARKET');
    expect(paneHeading()).toHaveFocus();
    expect(kept().clicks.map((c) => c.line)).toEqual(['Filed 2 payments, $30.00, as Supplies.']);
    expect(kept().drafts).toEqual([]);
  });

  it('opens the next one in order, also when what was left out stays', async () => {
    const data = books({ todo: two() });
    const { calls } = await filing(data);
    await userEvent.click(tick(/^Dec 12, 2031/));
    await choose('Supplies');
    expect(button('File 1 payment')).toBeEnabled();
    await click('File 1 payment');
    expect(sent(calls, 'file')[0].charges).toEqual(['h1']);
    expect(paneHeading()).toHaveTextContent('MARKET');
    expect(rowNames()).toEqual(['HARDWARE', 'MARKET']);
    await userEvent.click(row('HARDWARE'));
    expect(tick(/^Dec 12, 2031/)).not.toBeChecked();
    // What he chose went with what was filed.
    expect(under().value).toBe('');
  });

  it('keeps what he unticked and chose over a restart', async () => {
    const first = await filing(books({ todo: two() }));
    await userEvent.click(tick(/^Jan 3, 2031/));
    await choose('Supplies');
    const text = first.kept();
    first.view.unmount();
    await filing(books({ todo: two(), kept: text }));
    expect(tick(/^Jan 3, 2031/)).not.toBeChecked();
    expect(under().value).toBe(`cat:${SUPPLIES}`);
    await userEvent.click(tick(/^Jan 3, 2031/));
    expect(tick(/^Jan 3, 2031/)).toBeChecked();
  });

  it('keeps an unticked payment when its shop has moved to another part of the list', async () => {
    const gone = Math.floor(Date.now() / 1000);
    const drafts = [{ code: 'suggested', first: 'old', typed: {}, chose: {}, unticked: ['h2', 'elsewhere'], gone }];
    const { kept } = await filing(books({ todo: two() , kept: { drafts } }));
    expect(tick(/^Dec 12/)).not.toBeChecked();
    expect(kept().drafts.map((d) => [d.code, d.first, d.unticked, d.gone === undefined])).toEqual([
      ['suggested', 'old', ['elsewhere'], false],
      ['shop', 'h1', ['h2'], true],
    ]);
  });

  it('has nothing to file with every tick off', async () => {
    await filing(books({ todo: two(usual()) }));
    await userEvent.click(tick(/^Jan 3/));
    await userEvent.click(tick(/^Dec 12/));
    expect(button('File 0 payments')).toHaveAccessibleDescription('Tick at least one payment.');
  });

  it('files as personal with one button', async () => {
    const data = books({ todo: two() });
    const { calls } = await filing(data);
    await click('Personal');
    expect(sent(calls, 'file')[0].used).toEqual({ used: 'personal' });
    expect(note()).toHaveTextContent('Filed 2 payments, $30.00, as Personal.');
  });

  it('asks which account for money moved, and takes "I do not know"', async () => {
    const { calls } = await filing(books({ todo: two() }));
    await choose('Moved between my accounts');
    const which = inPane().getByRole('combobox', { name: 'Which account?' }) as HTMLSelectElement;
    expect(options(which)).toEqual(['Choose one', 'Checking 4417', 'account ending 8820', 'I do not know']);
    expect(button('File 2 payments')).toBeDisabled();
    await choose('I do not know', which);
    await click('File 2 payments');
    expect(sent(calls, 'file')[0].used).toEqual({ used: 'transfer', to: [] });
  });

  it('names the account he chose, and says what "Not counted again" is for', async () => {
    const { calls } = await filing(books({ todo: two() }));
    await choose('Not counted again');
    expect(pane()).toHaveTextContent('For a payment that is already counted somewhere else.');
    await choose('Moved between my accounts');
    await choose('account ending 8820', inPane().getByRole('combobox', { name: 'Which account?' }));
    await click('File 2 payments');
    expect(sent(calls, 'file')[0].used).toEqual({ used: 'transfer', to: ['urn:harvest:account/2'] });
  });

  it('marks the payment a refusal names, and keeps what he chose', async () => {
    await filing(books({ todo: two() }), { file: () => ({ code: 'not_stored', charge: 'h2' }) });
    await choose('Supplies');
    await click('File 2 payments');
    expect(inPane().getByRole('alert')).not.toBeEmptyDOMElement();
    expect(pane().querySelector('tr.marked')).toHaveTextContent('Dec 12, 2031');
    expect(under().value).toBe(`cat:${SUPPLIES}`);
  });

  it('says when the question was already settled, and goes on', async () => {
    const data = books({ todo: two() });
    await filing(data, {
      file: () => ((data.todo = todo({ groups: [shop(market)] })), { code: 'not_there' }),
    });
    await choose('Supplies');
    await click('File 2 payments');
    expect(paneHeading()).toHaveTextContent('This question is already settled.');
    expect(paneHeading()).toHaveFocus();
    await click('Next question');
    expect(paneHeading()).toHaveTextContent('MARKET');
    expect(paneHeading()).toHaveFocus();
  });

  it('keeps the pane for a refusal that leaves the question', async () => {
    await filing(books({ todo: two() }), { file: () => ({ code: 'wrong_state' }) });
    await click('Personal');
    expect(paneHeading()).toHaveTextContent('HARDWARE');
  });

  it('leaves out its own buttons while another year is asked about, and returns to them', async () => {
    const asks = { code: 'also_changes', changes: [moved(place('business', SUPPLIES), 1, '1.00', 2030)], seen: 'abc' };
    await filing(books({ todo: two() }), { file: () => asks });
    await choose('Supplies');
    await click('File 2 payments');
    expect(pane()).toHaveTextContent('This also changes 2030, which you have worked on');
    expect(inPane().queryByRole('button', { name: 'Personal' })).not.toBeInTheDocument();
    await click('No, change nothing');
    expect(button('File 2 payments')).toHaveFocus();
    expect(under().value).toBe(`cat:${SUPPLIES}`);
  });

  it('has a link to the last answers in the note where the pane covers the table', async () => {
    await filing(books({ todo: two() }));
    await click('Personal');
    await userEvent.click(within(note()).getByRole('button', { name: 'Your last answers' }));
    expect(screen.getByText('Your last answers', { selector: 'summary' }).closest('details')).toHaveAttribute('open');
    expect(screen.getByTestId('review')).not.toHaveClass('picked');
  });

  it('counts it as saved after a fault when the payments are asked no more', async () => {
    const data = books({ todo: two() });
    await filing(data, { file: () => ((data.todo = todo({ groups: [shop(market)] })), { code: 'fault' }) });
    await click('Personal');
    expect(note()).toHaveTextContent('It was saved.');
  });

  it('after a fault looks whether the new category is there', async () => {
    const data = books({ todo: two() });
    await filing(data, {
      category: () => {
        data.year = year({ categories: [{ id: 'urn:harvest:category/9', name: 'Repairs', kind: 'income' }] });
        return { code: 'fault' };
      },
    });
    await choose('Add a category');
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name' }), 'Repairs{Enter}');
    expect(button('Add')).toBeDisabled();
    await userEvent.click(inPane().getByRole('radio', { name: 'Income' }));
    await click('Add');
    expect(note()).toHaveTextContent('It was saved.');
  });

  it('leads from each payment to its own statement', async () => {
    await filing(books({ todo: two() }));
    await click('See it on the statement: Dec 12, 2031, $20.00');
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Detail of h2');
  });
});

describe('what counts as his own choice', () => {
  const offeredOf = (calls: [string, Record<string, unknown>][]) => sent(calls, 'file').map((a) => a.offered);

  it.each<[string, Suggest, () => Promise<void>, boolean]>([
    ['the offered category, untouched', usual(), () => click('File 2 payments'), true],
    ['a category he picked, also the same one', usual(), async () => (await choose('Rent received'), await choose('Supplies'), await click('File 2 payments')), false],
    ['Personal where that is offered', { kind: 'once', used: 'personal' }, () => click('Personal'), true],
    ['Personal where a category is offered', usual(), () => click('Personal'), false],
    ['Personal on a new shop', { kind: 'new' }, () => click('Personal'), false],
  ])('%s', async (_, suggestion, act_, offeredWanted) => {
    const { calls } = await filing(books({ todo: two(suggestion) }));
    await act_();
    expect(offeredOf(calls)).toEqual([offeredWanted]);
  });

  it('does not look like the suggestion, and can be taken back to nothing', async () => {
    await filing(books({ todo: two(usual()) }));
    expect(pane()).toHaveTextContent('HARVEST chose this from your past answers. Change it if it is wrong.');
    await choose('Rent received');
    expect(pane()).toHaveTextContent('You chose this.');
    expect(pane()).not.toHaveTextContent('HARVEST chose this');
    await choose('Choose one');
    expect(under().value).toBe('');
    expect(button('File 2 payments')).toBeDisabled();
  });
});

describe('a rule', () => {
  const always = () => inPane().getByRole('checkbox', { name: 'Always file this shop this way' });

  it('is offered only where the app offers it', async () => {
    await filing(books({ todo: two() }));
    expect(inPane().queryByRole('checkbox', { name: /^Always/ })).not.toBeInTheDocument();
  });

  it('says what it files, locks the ticks, and sends only the rule', async () => {
    const data = books({ todo: two(usual()) });
    const would = vi.fn(() => offered({ years: [{ year: 2032, count: 9, amount: '233.10' }, { year: 2031, count: 14, amount: '612.40' }] }));
    const { calls } = await filing(data, { would, always: () => stored([moved(place('business', SUPPLIES), 14, '612.40')]) });
    await userEvent.click(tick(/^Jan 3/));
    await userEvent.click(always());
    expect(pane()).toHaveTextContent(
      'This files 14 payments in 2031 ($612.40) and 9 in 2032 ($233.10), and later ones by itself. A payment more than twice the largest of these is still asked about.',
    );
    expect(pane()).toHaveTextContent('A rule is for every payment of this shop.');
    for (const box of [tick(/^Jan 3/), tick(/^Dec 12/)]) {
      expect(box).toBeChecked();
      expect(box).toHaveAttribute('aria-disabled', 'true');
      expect(box).toBeEnabled();
      await userEvent.click(box);
      expect(box).toBeChecked();
    }
    expect(inPane().queryByRole('button', { name: 'Split' })).not.toBeInTheDocument();
    await click('Make this rule');
    expect(sent(calls, 'always')).toEqual([{ charge: 'h1', used: { used: 'business', category: SUPPLIES }, on: { year: 2031 } }]);
    expect(sent(calls, 'file')).toEqual([]);
    expect(note()).toHaveTextContent('New rule: always Supplies. It filed 14 payments, $612.40.');
  });

  it('can be "always Personal"', async () => {
    const { calls } = await filing(books({ todo: two() }), { would: () => offered(), always: () => stored() });
    await userEvent.click(always());
    expect(button('Make this rule')).toBeDisabled();
    await click('Make this rule: always Personal');
    expect(sent(calls, 'always')[0].used).toEqual({ used: 'personal' });
    expect(note()).toHaveTextContent('New rule: always Personal. It filed 2 payments, $30.00.');
  });

  it('waits for the account to be answered', async () => {
    const data = books({ todo: { ...two(), first: [{ code: 'whose_account', account: 'urn:harvest:account/1' }] } });
    await filing(data, { would: () => offered({ years: [] }) });
    await userEvent.click(row('HARDWARE'));
    await userEvent.click(always());
    expect(pane()).toHaveTextContent('Rules start to work once you have said what this account is used for.');
  });

  it.each([['Yes, treat them as one', true], ['No', false]])('asks after it whether another shop is the same: %s', async (name, same) => {
    const other = pay('o1', '1.00', 'HARDWARE #114');
    const same_shop = [{ code: 'same_shop', charges: [hardware[0]], others: [other] }];
    const { calls } = await filing(books({ todo: two(usual()) }), {
      would: () => offered({ same_shop }), always: () => stored(), join: () => stored(),
    });
    await userEvent.click(always());
    await click('Make this rule');
    expect(note()).toHaveTextContent('Is HARDWARE #114 the same shop?');
    await userEvent.click(within(note()).getByRole('button', { name }));
    await flush();
    expect(sent(calls, 'join')).toEqual([{ a: 'h1', b: 'o1', same, on: { year: 2031 } }]);
  });
});

describe('the first category', () => {
  it('is named by him, says its kind in the note with Change, and is chosen', async () => {
    const data = books({ todo: two(), year: year({ categories: [] }) });
    const { calls } = await filing(data, {
      category: () => {
        data.year = year({ categories: [{ id: 'urn:harvest:category/9', name: 'Repairs', kind: 'expense' }] });
        return { click: null, changed: [], id: 'urn:harvest:category/9' };
      },
    });
    expect(pane()).toHaveTextContent('You have no categories yet. Use the names your accountant knows');
    await choose('Add a category');
    expect(button('Add')).toBeDisabled();
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name' }), 'Repairs');
    expect(button('Add')).toBeDisabled();
    expect(ipc.unsavedScreen()).toBe('Needs review');
    await userEvent.click(inPane().getByRole('radio', { name: 'A cost' }));
    await click('Add');
    expect(sent(calls, 'category')).toEqual([{ name: 'Repairs', kind: 'expense', on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('New category: Repairs, a cost.');
    expect(within(note()).queryByRole('button', { name: 'Undo' })).not.toBeInTheDocument();
    expect(under().value).toBe('cat:urn:harvest:category/9');
    expect(ipc.unsavedScreen()).toBeUndefined();
    await userEvent.click(within(note()).getByRole('button', { name: 'Change' }));
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Settings');
  });
});

describe('filing the suggested shops together', () => {
  const five = Array.from({ length: 5 }, (_, i) => pay(`t${i}`, '2.00', 'TOOLS', `2031-02-0${i + 1}`));
  const suggested = () =>
    todo({ suggested: [shop(hardware, usual()), shop(five, { kind: 'usual', used: 'personal', times: 4 })], groups: [shop(market)] });
  const box = (name: RegExp) => within(queue()).getByRole('checkbox', { name }) as HTMLInputElement;
  const all = () => screen.getByRole('button', { name: /as suggested$/ });

  it('shows each shop ticked, with the sum, and what the click does', async () => {
    await filing(books({ todo: suggested() }));
    expect(box(/^HARDWARE, 2 payments, \$30.00$/)).toBeChecked();
    expect(box(/^TOOLS, 5 payments, \$10.00$/)).toBeChecked();
    expect(screen.getByText('2 shops, 7 payments, $40.00')).toBeInTheDocument();
    expect(all()).toHaveTextContent('File all 2 as suggested');
    expect(screen.getByText('Each goes to the category in its row. No rule is made.')).toBeInTheDocument();
    expect(within(queue()).getAllByRole('checkbox')).toHaveLength(2);
  });

  it('leaves out a shop he has started, keeps what he did, and says the figures', async () => {
    const data = books({ todo: suggested() });
    const { calls, kept } = await filing(data, {
      accept: () => {
        data.todo = todo({ suggested: [shop(five, { kind: 'usual', used: 'personal', times: 4 })], groups: [shop(market)] });
        return stored([moved(place('business', SUPPLIES), 2, '30.00'), moved(place('not_filed'), 0, '0.00')]);
      },
    });
    await userEvent.click(row('TOOLS'));
    await userEvent.click(tick(/^Feb 1, 2031/));
    expect(box(/^TOOLS/).indeterminate).toBe(true);
    expect(row(/^TOOLS/)).toHaveTextContent('4 of 5');
    expect(row(/^TOOLS/)).toHaveTextContent('You have started this one');
    expect(all()).toHaveTextContent('File 1 shop as suggested');
    expect(screen.getByText('1 shop, 2 payments, $30.00')).toBeInTheDocument();
    await userEvent.click(all());
    await flush();
    expect(sent(calls, 'accept')).toEqual([
      { groups: [{ charges: ['h1', 'h2'], used: { used: 'business', category: SUPPLIES } }], on: { year: 2031 } },
    ]);
    expect(note()).toHaveTextContent('Filed 2 payments of 1 shop as suggested, $30.00. 5 payments you left out are still in the list.');
    expect(within(note()).getAllByRole('button', { name: 'Undo' })).toHaveLength(1);
    expect(row(/^TOOLS/)).toHaveTextContent('4 of 5');
    expect(kept().drafts.map((d) => d.unticked)).toEqual([['t0']]);
    expect(paneHeading()).toHaveTextContent('TOOLS');
    expect(paneHeading()).toHaveFocus();
    await userEvent.click(box(/^TOOLS/));
    expect(row(/^TOOLS/)).not.toHaveTextContent('You have started this one');
    expect(all()).toBeEnabled();
  });

  it('opens the next one when the open shop is among those filed', async () => {
    const data = books({ todo: suggested() });
    await filing(data);
    expect(paneHeading()).toHaveTextContent('HARDWARE');
    await userEvent.click(all());
    await flush();
    expect(paneHeading()).toHaveTextContent('MARKET');
    expect(paneHeading()).toHaveFocus();
  });

  it('leaves out a shop for which he chose something else, and keeps his choice', async () => {
    const { calls, kept } = await filing(books({ todo: suggested() }));
    await choose('Rent received');
    expect(row(/^HARDWARE/)).toHaveTextContent('You have started this one');
    expect(box(/^HARDWARE/)).not.toBeChecked();
    expect(box(/^HARDWARE/)).toBeDisabled();
    row(/^HARDWARE/).focus();
    await userEvent.keyboard(' ');
    expect(all()).toHaveTextContent('File 1 shop as suggested');
    await userEvent.click(all());
    await flush();
    expect((sent(calls, 'accept')[0].groups as { charges: string[] }[]).map((g) => g.charges)).toEqual([['t0', 't1', 't2', 't3', 't4']]);
    expect(kept().drafts.map((d) => [d.first, d.chose.use])).toEqual([['h1', 'cat:urn:harvest:category/2']]);
  });

  it('leaves out a shop with something typed', async () => {
    const drafts = [{ code: 'suggested', first: 'h1', typed: { why: 'half' }, chose: {}, unticked: [] }];
    await filing(books({ todo: suggested(), kept: { drafts } }));
    expect(row(/^HARDWARE/)).toHaveTextContent('You have started this one');
    expect(all()).toHaveTextContent('File 1 shop as suggested');
  });

  it('can leave out a whole shop, by the tick or with Space, also over a restart', async () => {
    const first = await filing(books({ todo: suggested() }));
    await userEvent.click(box(/^HARDWARE/));
    expect(all()).toHaveTextContent('File 1 shop as suggested');
    row(/^TOOLS/).focus();
    await userEvent.keyboard(' ');
    expect(box(/^TOOLS/)).not.toBeChecked();
    expect(all()).toBeDisabled();
    await userEvent.keyboard(' ');
    expect(box(/^TOOLS/)).toBeChecked();
    const text = first.kept();
    first.view.unmount();
    await filing(books({ todo: suggested(), kept: text }));
    expect(box(/^HARDWARE/)).not.toBeChecked();
    expect(box(/^TOOLS/)).toBeChecked();
    await userEvent.click(box(/^HARDWARE/));
    expect(box(/^HARDWARE/)).toBeChecked();
  });

  it('files only what the search shows', async () => {
    const { calls } = await filing(books({ todo: suggested() }));
    await userEvent.type(screen.getByRole('searchbox', { name: 'Filter by shop' }), 'tools');
    await userEvent.click(all());
    await flush();
    expect((sent(calls, 'accept')[0].groups as unknown[]).length).toBe(1);
  });

  it('files nothing when a suggestion has changed, says so, and keeps his ticks', async () => {
    await filing(books({ todo: suggested() }), { accept: () => ({ code: 'suggestion_changed' }) });
    await userEvent.click(box(/^HARDWARE/));
    await userEvent.click(all());
    await flush();
    expect(screen.getByRole('alert')).toHaveTextContent('The suggestions have changed. Nothing was filed. Please look again.');
    expect(box(/^HARDWARE/)).not.toBeChecked();
  });

  it('says another refusal in its own words, and marks the payment', async () => {
    await filing(books({ todo: suggested() }), { accept: () => ({ code: 'not_stored', charge: 'h2' }) });
    await userEvent.click(row('TOOLS'));
    await userEvent.click(all());
    await flush();
    expect(screen.getByRole('alert')).toHaveTextContent('It is about HARDWARE, Dec 12, 2031, $20.00.');
    expect(paneHeading()).toHaveTextContent('HARDWARE');
    expect(pane().querySelector('tr.marked')).toHaveTextContent('Dec 12, 2031');
  });

  it('gives way to the question about another year', async () => {
    const asks = { code: 'also_changes', changes: [moved(place('business', SUPPLIES), 1, '1.00', 2030)], seen: 'abc' };
    await filing(books({ todo: suggested() }), { accept: () => asks });
    await userEvent.click(all());
    await flush();
    expect(screen.queryByRole('button', { name: /as suggested$/ })).not.toBeInTheDocument();
    await press('No, change nothing');
    expect(all()).toHaveFocus();
  });
});

describe('a split', () => {
  const open = async (data: Books = books({ todo: two(usual()) }), more = {}) => {
    const out = await filing(data, more);
    await click('Split');
    return out;
  };
  const dialog = () => screen.getByRole('dialog', { name: 'Split between business and personal' });
  const inDialog = () => within(dialog());
  const field = (name: string) => inDialog().getByRole('textbox', { name }) as HTMLInputElement;
  const save = () => inDialog().getByRole('button', { name: 'Save split' });
  const why = 'Why this share? Your accountant will see it.';
  const type = async (name: string, text: string) => {
    await userEvent.clear(field(name));
    if (text) await userEvent.type(field(name), text);
  };

  it('starts at 50, previews to the cent as the app rounds, and the note says the same', async () => {
    const odd = [pay('a', '0.05', 'ODD'), pay('b', '0.05', 'ODD')];
    const data = books({ todo: todo({ groups: [shop(odd, usual())] }) });
    const { calls } = await open(data, {
      split: () => {
        data.todo = todo();
        return stored([moved(place('business', SUPPLIES), 2, '0.06'), moved(place('personal'), 2, '0.04')]);
      },
    });
    expect(field('Business share, in percent').value).toBe('50');
    expect(dialog()).toHaveTextContent('Business $0.06 + personal $0.04 = $0.10');
    expect(dialog()).toHaveTextContent('Each payment is split this way');
    expect(save()).toBeDisabled();
    await type(why, 'half');
    await userEvent.click(save());
    await flush();
    expect(sent(calls, 'split')).toEqual([
      { charges: ['a', 'b'], split: { percent: { percent: 5000, category: SUPPLIES } }, reason: 'half', on: { year: 2031 } },
    ]);
    expect(note()).toHaveTextContent('Split: Business $0.06 + personal $0.04.');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('takes a share with two decimals, and no share outside 0.01 to 99.99', async () => {
    await open();
    await type('Business share, in percent', '33.33');
    expect(dialog()).toHaveTextContent('Business $10.00 + personal $20.00 = $30.00');
    for (const bad of ['0', '100', 'x', '1.234']) {
      await type('Business share, in percent', bad);
      expect(dialog()).toHaveTextContent('To file all of it one way, close this and choose there.');
      expect(save()).toBeDisabled();
    }
  });

  it('gives out 12.34 in three parts with nothing left over, with the payment’s sign', async () => {
    const data = books({ todo: todo({ groups: [shop([pay('r', '-12.34', 'REFUND')])] }) });
    const { calls } = await open(data);
    await userEvent.click(inDialog().getByRole('radio', { name: 'In dollars' }));
    await userEvent.click(inDialog().getByRole('button', { name: 'Add a part' }));
    const use = (n: number) => inDialog().getByRole('combobox', { name: `Part ${n}, filed as` });
    await userEvent.selectOptions(use(1), 'Business');
    await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'Part 1, category' }), 'Supplies');
    await userEvent.selectOptions(use(2), 'Personal');
    await userEvent.selectOptions(use(3), 'Moved between my accounts');
    await userEvent.selectOptions(inDialog().getByRole('combobox', { name: 'Part 3, account' }), 'account ending 8820');
    await type(why, 'shared');
    expect(dialog()).toHaveTextContent('Left to give out: $12.34');
    await type('Part 1, amount', '4.11');
    await type('Part 2, amount', '$4.11');
    await type('Part 3, amount', '5');
    expect(dialog()).toHaveTextContent('Too much by $0.88');
    expect(save()).toBeDisabled();
    await type('Part 3, amount', '4.12');
    expect(dialog()).toHaveTextContent('Left to give out: $0.00');
    await userEvent.click(save());
    await flush();
    expect(sent(calls, 'split')[0].split).toEqual({
      parts: [
        { used: 'business', category: SUPPLIES, amount: '-4.11' },
        { used: 'personal', amount: '-4.11' },
        { used: 'transfer', to: ['urn:harvest:account/2'], amount: '-4.12' },
      ],
    });
  });

  it('has at most eight parts', async () => {
    await open(books({ todo: todo({ groups: [shop(market)] }) }));
    await userEvent.click(inDialog().getByRole('radio', { name: 'In dollars' }));
    const add = () => inDialog().queryByRole('button', { name: 'Add a part' });
    for (let i = 0; i < 6; i += 1) await userEvent.click(add()!);
    expect(inDialog().getByRole('textbox', { name: 'Part 8, amount' })).toBeInTheDocument();
    expect(add()).not.toBeInTheDocument();
  });

  it('is in percent only for several payments', async () => {
    await open();
    expect(inDialog().queryByRole('radio', { name: 'In dollars' })).not.toBeInTheDocument();
  });

  it('keeps the focus inside, and keeps the draft after Escape', async () => {
    await open();
    expect(field('Business share, in percent')).toHaveFocus();
    await userEvent.tab({ shift: true });
    expect(inDialog().getByRole('button', { name: 'Cancel' })).toHaveFocus();
    await userEvent.tab();
    expect(field('Business share, in percent')).toHaveFocus();
    await type(why, 'half typed');
    expect(ipc.unsavedScreen()).toBe('Needs review');
    await userEvent.keyboard('{Escape}');
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
    expect(button('Split')).toHaveFocus();
    await go(/^Settings/);
    await go(/^Needs review/);
    await click('Split');
    expect(field(why).value).toBe('half typed');
    await userEvent.click(inDialog().getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('dialog')).not.toBeInTheDocument();
  });

  it('says a refusal in the dialog and keeps what he typed', async () => {
    await open(books({ todo: two(usual()) }), { split: () => ({ code: 'reason_long' }) });
    await type(why, 'long');
    await userEvent.click(save());
    await flush();
    expect(inDialog().getByRole('alert')).not.toBeEmptyDOMElement();
    expect(field(why).value).toBe('long');
  });
});

describe('a storing button of a pane that has just opened', () => {
  const tick_ = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
  /** The clock is a stand-in from the start, and moves with the real one while the app opens. */
  const open = async (data: Books, more = {}) => {
    vi.useFakeTimers({ shouldAdvanceTime: true });
    return filing(data, more, 600);
  };
  const shops = () =>
    books({ todo: todo({ groups: [shop(hardware, usual()), shop(market, usual()), shop([pay('z', '1.00', 'ZOO')], usual())] }) });
  const hit = async (name: string | RegExp, more = {}) => {
    fireEvent.click(button(name), more);
    await tick_(0);
  };

  it('does nothing for about 600 ms, so a second click does not file the next one', async () => {
    const { calls } = await open(shops());
    await hit('File 2 payments');
    expect(sent(calls, 'file')).toEqual([]);
    await tick_(700);
    await hit('File 2 payments');
    expect(sent(calls, 'file')).toHaveLength(1);
    await tick_(100);
    expect(paneHeading()).toHaveTextContent('MARKET');
    // Nothing shows or says that it waits.
    for (const name of ['File 1 payment', 'Personal']) {
      expect(button(name)).toBeEnabled();
      expect(button(name)).not.toHaveAttribute('aria-disabled');
      await hit(name);
    }
    expect(sent(calls, 'file')).toHaveLength(1);
    await tick_(600);
    await hit('File 1 payment');
    expect(sent(calls, 'file')).toHaveLength(2);
  });

  it('never stores on the second click of a double click, or on a held Enter', async () => {
    const { calls } = await open(shops());
    await tick_(700);
    await hit('File 2 payments', { detail: 2 });
    expect(sent(calls, 'file')).toEqual([]);
    expect(fireEvent.keyDown(button('File 2 payments'), { key: 'Enter', repeat: true })).toBe(false);
    expect(fireEvent.keyDown(button('File 2 payments'), { key: ' ', repeat: true })).toBe(false);
    expect(fireEvent.keyDown(button('File 2 payments'), { key: 'Enter' })).toBe(true);
    await hit('File 2 payments', { detail: 1 });
    expect(sent(calls, 'file')).toHaveLength(1);
  });

  it('holds "Decide later" and the split the same', async () => {
    const { calls, kept } = await open(shops(), {});
    await hit('Decide later');
    expect(kept().later ?? []).toEqual([]);
    await tick_(700);
    await hit('Split');
    const dialog = within(screen.getByRole('dialog'));
    fireEvent.change(dialog.getByRole('textbox', { name: 'Why this share? Your accountant will see it.' }), { target: { value: 'half' } });
    fireEvent.click(dialog.getByRole('button', { name: 'Save split' }));
    await tick_(0);
    expect(sent(calls, 'split')).toEqual([]);
    await tick_(600);
    fireEvent.click(dialog.getByRole('button', { name: 'Save split' }));
    await tick_(0);
    expect(sent(calls, 'split')).toHaveLength(1);
  });

  it('holds "File all as suggested" too', async () => {
    const { calls } = await open(books({ todo: todo({ suggested: [shop(hardware, usual())] }) }));
    const all = () => screen.getByRole('button', { name: /as suggested$/ });
    fireEvent.click(all());
    await tick_(0);
    expect(sent(calls, 'accept')).toEqual([]);
    await tick_(700);
    fireEvent.click(all());
    await tick_(0);
    expect(sent(calls, 'accept')).toHaveLength(1);
  });

  it('waits anew when "would" turns it into "Make this rule", and takes nothing before', async () => {
    const drafts = [{ code: 'shop', first: 'h1', typed: {}, chose: { always: '1' }, unticked: ['h2'] }];
    let answer!: (value: unknown) => void;
    const { calls } = await open(books({ todo: two(usual()), kept: { drafts } }), {
      would: () => new Promise((done) => (answer = done)), always: () => stored(),
    });
    await tick_(700);
    // He asked for a rule last time: the ticked payments alone are not filed meanwhile.
    await hit('File 1 payment');
    await hit('Personal');
    expect(sent(calls, 'file')).toEqual([]);
    expect(button('File 1 payment')).toBeEnabled();
    await act(async () => answer(offered()));
    await hit('Make this rule');
    expect(sent(calls, 'always')).toEqual([]);
    await tick_(600);
    await hit('Make this rule');
    expect(sent(calls, 'always')).toHaveLength(1);
  });

  it('files after all where "would" cannot be had', async () => {
    const drafts = [{ code: 'shop', first: 'h1', typed: {}, chose: { always: '1' }, unticked: [] }];
    const { calls } = await open(books({ todo: two(usual()), kept: { drafts } }), { would: () => ({ code: 'fault' }) });
    await tick_(700);
    await hit('File 2 payments');
    expect(sent(calls, 'file')).toHaveLength(1);
  });
});

describe('where the pane takes the place of the table', () => {
  const width = window.innerWidth;
  afterEach(() => {
    window.innerWidth = width;
    delete (Element.prototype as { scrollIntoView?: unknown }).scrollIntoView;
  });
  const scrolled = () => {
    const found: Element[] = [];
    Element.prototype.scrollIntoView = function (this: Element) {
      found.push(this);
    };
    return found;
  };

  it('opens on the question, brought to the top, also after each answer', async () => {
    window.innerWidth = 1100;
    const found = scrolled();
    await filing(books({ todo: two(usual()) }));
    expect(screen.getByTestId('review')).toHaveClass('picked');
    expect(found.at(-1)).toBe(pane());
    const before = found.length;
    await click('File 2 payments');
    expect(found.length).toBeGreaterThan(before);
    expect(found.at(-1)).toBe(pane());
    await click('Back to the list');
    expect(screen.getByTestId('review')).not.toHaveClass('picked');
  });

  it('moves nothing where both stand side by side', async () => {
    window.innerWidth = 1440;
    const found = scrolled();
    await filing(books({ todo: two(usual()) }));
    await click('File 2 payments');
    expect(found).toEqual([]);
  });
});
