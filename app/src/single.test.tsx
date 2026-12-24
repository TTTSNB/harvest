// W3 task 10b: the single questions of the first hour: a check's payee, a payment without a name,
// two rules that differ, papers waited for, and the questions that lead to another screen.
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { afterEach, describe, expect, it, vi } from 'vitest';
import type { Change, RuleView, Shown, TodoView } from './ipc';
import { unsavedScreen } from './ipc';
import { books, flush, item, pane, paneHeading, pay, review, sent, todo, year, type Books } from './reviewing';

afterEach(() => vi.useRealTimers());

const A1 = 'urn:harvest:account/1';
const A2 = 'urn:harvest:account/2';
const SUPPLIES = 'urn:harvest:category/1';
const change = (before: number, after: number): Change => ({
  year: 2031, place: { kind: 'held' }, before: { count: before, amount: '1.00' }, after: { count: after, amount: '1.00' },
});
const stored = (changed: Change[] = []) => ({ click: 'urn:harvest:click/1', changed });
const data = (then: TodoView['then'], more: Partial<TodoView> = {}): Books =>
  books({ todo: todo({ then, ...more }), year: year({ accounts: [{ id: A1, name: 'Checking', ending: '4417', layout: null }, { id: A2, name: 'Card', ending: '8820', layout: null }] }), years: [2031, 2032], kept: { year: 2031 } });

const inPane = () => within(pane());
const button = (name: string | RegExp) => inPane().getByRole('button', { name });
const click = async (name: string | RegExp) => {
  await userEvent.click(button(name));
  await flush();
};
const note = () => document.querySelector('.toast') as HTMLElement;
const under = () => inPane().getByRole('combobox', { name: 'File under' }) as HTMLSelectElement;
const choose = async (label: string) => {
  await userEvent.selectOptions(under(), label);
  await flush();
};
const lastButton = () => [...pane().querySelectorAll('.pane-body .buttons button')].at(-1)!.textContent;
/** As the app: what is answered is no longer asked. */
const answered = (d: Books) => () => ((d.todo = todo()), stored([change(1, 0)]));

describe('a check', () => {
  const check = () => data([item('payee', [pay('c1', '50.00', 'CHECK 1042')])]);

  it('asks who it was written to, with a field for the name and the choices of a shop, but no Always', async () => {
    const d = check();
    const { calls } = await review(d, { would: () => ({ offered: true, same_shop: [], years: [] }) });
    expect(paneHeading()).toHaveTextContent('CHECK 1042');
    expect(pane()).toHaveTextContent('Who was this check written to?');
    expect(inPane().getByRole('textbox', { name: 'Name of person or company' })).toBeTruthy();
    expect([...under().options].map((o) => o.textContent)).toEqual([
      'Choose one', 'Supplies', 'Rent received', 'Add a category', '──────', 'Moved between my accounts', 'Not counted again',
    ]);
    expect(inPane().queryByRole('checkbox', { name: /Always/ })).toBeNull();
    expect(calls.filter(([c]) => c === 'would')).toEqual([]);
    expect([...pane().querySelectorAll('.pane-body .buttons button')].map((b) => b.textContent)).toEqual(['File this check', 'Personal', 'Split', 'Decide later']);
  });

  it('needs a name and a choice before it files, and says which is missing', async () => {
    await review(check());
    expect(button('File this check')).toBeDisabled();
    expect(button('File this check')).toHaveAccessibleDescription('Please say who the check was written to.');
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name of person or company' }), 'Invented Plumbing');
    expect(button('File this check')).toHaveAccessibleDescription('Choose what to file under first.');
    await choose('Supplies');
    expect(button('File this check')).toBeEnabled();
  });

  it('files the check with the name', async () => {
    const d = check();
    const { calls } = await review(d, { file: answered(d) });
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name of person or company' }), '  Invented Plumbing ');
    await choose('Supplies');
    await click('File this check');
    expect(sent(calls, 'file')).toEqual([
      { charges: ['c1'], used: { used: 'business', category: SUPPLIES }, payee: 'Invented Plumbing', offered: false, on: { year: 2031 } },
    ]);
    expect(note()).toHaveTextContent('Filed 1 payment, $50.00, as Supplies. 1 payment is settled by this.');
  });

  it('files it as personal without a name', async () => {
    const d = check();
    const { calls } = await review(d, { file: answered(d) });
    await click('Personal');
    expect(sent(calls, 'file')).toEqual([{ charges: ['c1'], used: { used: 'personal' }, offered: false, on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Filed 1 payment, $50.00, as Personal.');
  });

  /** As the core on a check: a part that is a cost needs the name of the payee. */
  const core = (d: Books) => (args: Record<string, unknown>) => (args.payee ? answered(d)() : { code: 'payee' });

  it('splits it with the name he typed, which the core needs for a part that is a cost', async () => {
    const d = check();
    const { calls } = await review(d, { split: core(d) });
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name of person or company' }), ' Invented Plumber ');
    await choose('Supplies');
    await click('Split');
    const dialog = screen.getByRole('dialog', { name: 'Split between business and personal' });
    await userEvent.type(within(dialog).getByRole('textbox', { name: /Why this share/ }), 'Half was for the house');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Save split' }));
    await flush();
    // The field `payee` of `split` is new in the core (branch w3/core-more): it is mocked here.
    expect(sent(calls, 'split')).toEqual([
      { charges: ['c1'], split: { percent: { percent: 5000, category: SUPPLIES } }, reason: 'Half was for the house', payee: 'Invented Plumber', on: { year: 2031 } },
    ]);
    expect(screen.queryByRole('dialog')).toBeNull();
  });

  it('holds Split back until there is a name, and says why', async () => {
    await review(check());
    expect(button('Split')).toBeDisabled();
    expect(button('Split')).toHaveAccessibleDescription('Please say who the check was written to.');
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name of person or company' }), 'Invented Plumber');
    expect(button('Split')).toBeEnabled();
  });

  it('says what to do when the core still asks for the name', async () => {
    const d = check();
    await review(d, { split: () => ({ code: 'payee' }) });
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name of person or company' }), 'Invented Plumber');
    await choose('Supplies');
    await click('Split');
    const dialog = screen.getByRole('dialog');
    await userEvent.type(within(dialog).getByRole('textbox', { name: /Why this share/ }), 'Half');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Save split' }));
    await flush();
    expect(within(dialog).getByRole('alert')).toHaveTextContent('Who was this check written to?');
    expect(inPane().getByRole('textbox', { name: 'Name of person or company' })).toHaveValue('Invented Plumber');
  });

  it('sends no name with the split of a payment that is not a check', async () => {
    const d = data([item('no_name', [{ ...pay('n1', '8.00', 'x'), text: undefined }])]);
    const { calls } = await review(d, { split: answered(d) });
    await choose('Supplies');
    await click('Split');
    const dialog = screen.getByRole('dialog');
    await userEvent.type(within(dialog).getByRole('textbox', { name: /Why this share/ }), 'Half');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Save split' }));
    await flush();
    expect(sent(calls, 'split')[0]).not.toHaveProperty('payee');
  });

  it('adds a category from the list and files under it', async () => {
    const d = check();
    const { calls } = await review(d, {
      category: () => ({ click: null, changed: [], id: 'urn:harvest:category/9' }),
      year: () => ((d.year = year({ categories: [...d.year.categories, { id: 'urn:harvest:category/9', name: 'Repairs', kind: 'expense' }] })), d.year),
      file: answered(d),
    });
    await choose('Add a category');
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name' }), 'Repairs');
    await userEvent.click(inPane().getByRole('radio', { name: 'A cost' }));
    await userEvent.click(inPane().getByRole('button', { name: 'Add' }));
    await flush();
    expect(sent(calls, 'category')).toEqual([{ name: 'Repairs', kind: 'expense', on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('New category: Repairs, a cost.');
    expect(under().value).toBe('cat:urn:harvest:category/9');
  });

  it('closes the split without filing, and goes back to its button', async () => {
    await review(check());
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name of person or company' }), 'Invented Plumber');
    await click('Split');
    await userEvent.click(within(screen.getByRole('dialog')).getByRole('button', { name: 'Cancel' }));
    await flush();
    expect(screen.queryByRole('dialog')).toBeNull();
    expect(button('Split')).toHaveFocus();
  });

  it('says a category was saved when a fault hides it', async () => {
    const d = check();
    await review(d, {
      category: () => ({ code: 'fault' }),
      year: () => ((d.year = year({ categories: [...d.year.categories, { id: 'urn:harvest:category/9', name: 'Repairs', kind: 'expense' }] })), d.year),
    });
    await choose('Add a category');
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name' }), 'Repairs');
    await userEvent.click(inPane().getByRole('radio', { name: 'A cost' }));
    await userEvent.click(inPane().getByRole('button', { name: 'Add' }));
    await flush();
    expect(note()).toHaveTextContent('It was saved.');
  });

  it('holds back an update while a name is typed', async () => {
    await review(check());
    expect(unsavedScreen()).toBeUndefined();
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name of person or company' }), 'In');
    expect(unsavedScreen()).toBe('Needs review');
  });

  it('keeps what he typed when the records refuse', async () => {
    await review(check(), { file: () => ({ code: 'payee_long' }) });
    await userEvent.type(inPane().getByRole('textbox', { name: 'Name of person or company' }), 'Invented Plumbing');
    await choose('Supplies');
    await click('File this check');
    expect(inPane().getByRole('alert')).toHaveTextContent('That name is too long. Please use 120 characters or fewer.');
    expect(inPane().getByRole('textbox', { name: 'Name of person or company' })).toHaveValue('Invented Plumbing');
  });

  it('puts the question off with the last button', async () => {
    const { kept } = await review(check());
    expect(lastButton()).toBe('Decide later');
    await click('Decide later');
    expect(kept().later.map((l) => l.code)).toEqual(['payee']);
  });
});

describe('a payment without a name', () => {
  const nameless = () => data([item('no_name', [{ ...pay('n1', '8.00', 'x'), text: undefined }])]);

  it('asks what it was, with the choices of a shop and no rule', async () => {
    await review(nameless());
    expect(paneHeading()).toHaveTextContent('No name on the statement');
    expect(pane()).toHaveTextContent('The statement gives no name for this payment. What was it?');
    expect(inPane().queryByRole('textbox', { name: 'Name of person or company' })).toBeNull();
    expect(inPane().queryByRole('checkbox', { name: /Always/ })).toBeNull();
  });

  it('files it, sending no name', async () => {
    const d = nameless();
    const { calls } = await review(d, { file: answered(d) });
    await choose('Rent received');
    expect(button('File 1 payment')).toBeEnabled();
    await click('File 1 payment');
    expect(sent(calls, 'file')).toEqual([{ charges: ['n1'], used: { used: 'business', category: 'urn:harvest:category/2' }, offered: false, on: { year: 2031 } }]);
  });

  it('files it as moved, to the account he names', async () => {
    const d = nameless();
    const { calls } = await review(d, { file: answered(d) });
    await choose('Moved between my accounts');
    await userEvent.selectOptions(inPane().getByRole('combobox', { name: 'Which account?' }), 'I do not know');
    await click('File 1 payment');
    expect(sent(calls, 'file')[0].used).toEqual({ used: 'transfer', to: [] });
  });

  it('says why it cannot be filed yet', async () => {
    await review(nameless());
    expect(button('File 1 payment')).toBeDisabled();
    expect(button('File 1 payment')).toHaveAccessibleDescription('Choose what to file under first.');
  });
});

describe('a payment no paper will show', () => {
  const nopaper = () => data([item('no_paper', [pay('p1', '90.00', 'TO A FRIEND', '2031-06-01', A1)])]);

  it('asks what it was and offers the four ways', async () => {
    await review(nopaper());
    expect(pane()).toHaveTextContent('This went to an account HARVEST will get no statement for. What was it?');
    expect([...pane().querySelectorAll('.pane-body .buttons button')].map((b) => b.textContent)).toEqual([
      'File it', 'Money moved between my accounts', 'Part cost, part moved', 'Decide later',
    ]);
  });

  it('files it as money moved, to no account he knows', async () => {
    const d = nopaper();
    const { calls } = await review(d, { file: answered(d) });
    await click('Money moved between my accounts');
    expect(sent(calls, 'file')).toEqual([{ charges: ['p1'], used: { used: 'transfer', to: [] }, offered: false, on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Filed 1 payment, $90.00, as Moved between my accounts.');
  });

  it('files it under a category he chooses', async () => {
    const d = nopaper();
    const { calls } = await review(d, { file: answered(d) });
    expect(button('File it')).toBeDisabled();
    await choose('Supplies');
    await click('File it');
    expect(sent(calls, 'file')[0].used).toEqual({ used: 'business', category: SUPPLIES });
  });

  it('splits it into one cost and one moved part, in dollars', async () => {
    const d = nopaper();
    const { calls } = await review(d, { split: answered(d) });
    await click('Part cost, part moved');
    const dialog = screen.getByRole('dialog', { name: 'Split between business and personal' });
    expect((within(dialog).getByRole('combobox', { name: 'Part 1, filed as' }) as HTMLSelectElement).value).toBe('business');
    expect((within(dialog).getByRole('combobox', { name: 'Part 2, filed as' }) as HTMLSelectElement).value).toBe('transfer');
    await userEvent.selectOptions(within(dialog).getByRole('combobox', { name: 'Part 1, category' }), 'Supplies');
    await userEvent.selectOptions(within(dialog).getByRole('combobox', { name: 'Part 2, account' }), 'I do not know');
    await userEvent.type(within(dialog).getByRole('textbox', { name: 'Part 1, amount' }), '30');
    await userEvent.type(within(dialog).getByRole('textbox', { name: 'Part 2, amount' }), '60');
    await userEvent.type(within(dialog).getByRole('textbox', { name: /Why this share/ }), 'Part was a repair');
    await userEvent.click(within(dialog).getByRole('button', { name: 'Save split' }));
    await flush();
    expect(sent(calls, 'split')[0]).toMatchObject({
      charges: ['p1'],
      split: { parts: [{ used: 'business', category: SUPPLIES, amount: '30.00' }, { used: 'transfer', to: [], amount: '60.00' }] },
    });
  });
});

describe('two rules that differ', () => {
  const rule = (answer: string, more: Partial<RuleView> = {}): RuleView => ({
    answer, charge: 'r', text: 'LOWBRIDGE', used: 'business', category: SUPPLIES, up_to: null, since: '2025-01-01', to: [], filed: [], otherwise: 0, ...more,
  });
  const differ = () => data([item('rules_differ', [pay('d1', '20.00', 'LOWBRIDGE')], { rules: ['urn:harvest:answer/1', 'urn:harvest:answer/2'] })]);
  const rules = () => [rule('urn:harvest:answer/1'), rule('urn:harvest:answer/2', { used: 'personal', category: null, since: '2025-06-15' })];

  it('shows both rules in words, each with what happens to the other', async () => {
    await review(differ(), { rules });
    expect(pane()).toHaveTextContent('Two of your rules fit this shop. Which one should be used?');
    const groups = inPane().getAllByRole('group');
    expect(groups.map((g) => g.textContent)).toEqual([
      'Always Supplies, from Jan 1, 2025The other rule is removed.Use this one',
      'Always Personal, from Jun 15, 2025The other rule is removed.Use this one',
    ]);
  });

  it('removes the other rule, and says which one is used', async () => {
    const d = differ();
    const { calls } = await review(d, { rules, take_back: answered(d) });
    await userEvent.click(within(inPane().getAllByRole('group')[1]).getByRole('button', { name: 'Use this one' }));
    await flush();
    expect(sent(calls, 'take_back')).toEqual([{ answers: ['urn:harvest:answer/1'], on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Saved: your rule Always Personal, from Jun 15, 2025 is used. The other rule is removed.');
  });

  it('cannot choose where a rule is not known', async () => {
    await review(differ(), { rules: () => [] });
    for (const b of inPane().getAllByRole('button', { name: /^Use this one/ })) expect(b).toBeDisabled();
  });

  it('can be put off', async () => {
    const { kept } = await review(differ(), { rules });
    expect(lastButton()).toBe('Decide later');
    await click('Decide later');
    expect(kept().later.map((l) => l.code)).toEqual(['rules_differ']);
  });
});

describe('papers waited for', () => {
  const days = [pay('w1', '12.00', 'TO SAVINGS', '2031-03-09', A1), pay('w2', '30.00', 'TO SAVINGS', '2031-03-02', A1), pay('w3', '5.00', 'TO SAVINGS', '2031-03-20', A1)];
  const waiting = () => data([item('waiting_paper', days, { account: A2 })]);

  it('says which statement is missing, and lists the payments', async () => {
    await review(waiting());
    expect(pane()).toHaveTextContent('This went to Card 8820. HARVEST has no statement of Card 8820 for that day yet.');
    expect(inPane().getAllByRole('button', { name: /^See it on the statement/ })).toHaveLength(3);
  });

  it('opens the window for adding statements', async () => {
    const { calls } = await review(waiting(), { add_files: () => ({ code: 'started' }) });
    await click('Add the statement');
    expect(calls.filter(([c]) => c === 'add_files')).toHaveLength(1);
  });

  it('says there is none, for the days of these payments', async () => {
    const d = waiting();
    const { calls } = await review(d, { no_statement: answered(d) });
    await click('There is none');
    expect(sent(calls, 'no_statement')).toEqual([{ account: A2, from: '2031-03-02', to: '2031-03-20', on: { year: 2031 } }]);
    expect(note()).toHaveTextContent('Saved: Card 8820 has no statement for Mar 2 to Mar 20, 2031.');
  });

  it('can be put off', async () => {
    const { kept } = await review(waiting());
    expect(lastButton()).toBe('Decide later');
    await click('Decide later');
    expect(kept().later.map((l) => l.code)).toEqual(['waiting_paper']);
  });
});

describe('questions that lead to another screen', () => {
  it('opens the file’s question in Documents', async () => {
    const d = data([item('file_question', [pay('f1', '9.00', 'HELD SHOP')], { document: 'urn:harvest:document/01' })]);
    await review(d, { documents: () => [] });
    expect(pane()).toHaveTextContent('A question about this file is open under Documents. HARVEST counts the payment once you have answered it.');
    expect([...pane().querySelectorAll('.pane-body .buttons button')].map((b) => b.textContent)).toEqual(['Open it in Documents', 'Decide later']);
    await click('Open it in Documents');
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Documents');
  });

  it('turns to the year that asks it', async () => {
    const d = data([item('waiting_answer', [pay('y1', '9.00', 'LATER SHOP')], { year: 2032 })]);
    const { calls } = await review(d, { year: (a) => ({ ...d.year, year: a.year }), todo: (a) => ({ ...d.todo, year: a.year }) });
    expect(pane()).toHaveTextContent('This waits for a question of 2032. HARVEST asks it there.');
    await click('Open 2032');
    expect(sent(calls, 'todo').map((a) => a.year)).toContain(2032);
    expect(screen.getByRole('combobox', { name: 'Tax year' })).toHaveValue('2032');
  });

  it('names no year when the app named none', async () => {
    await review(data([item('waiting_answer', [pay('y1', '9.00', 'LATER SHOP')])]));
    expect(pane()).toHaveTextContent('This waits for a question of another year. HARVEST asks it there.');
    expect(inPane().queryByRole('button', { name: /^Open 20/ })).toBeNull();
  });
});

// So that a pane never sounds like a loss or blames him.
describe('words', () => {
  it.each(['payee', 'no_name', 'rules_differ', 'waiting_paper', 'no_paper'] as const)('%s says "payment", never "charge"', async (code) => {
    const charge: Shown = pay('z1', '3.00', 'INVENTED');
    await review(data([item(code, [charge], { account: A2, rules: ['a', 'b'] })]), { rules: () => [] });
    expect(pane().textContent).not.toMatch(/charge/i);
  });
});
