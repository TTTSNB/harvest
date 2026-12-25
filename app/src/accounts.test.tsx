// W3 task 9: the questions about accounts, and the question whether the rental has its own return.
import { act, fireEvent, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { StrictMode } from 'react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import { BooksProvider } from './books';
import { ClickProvider, Note, StoreWait } from './Click';
import { Clock } from './clock';
import type { Change, Said, TodoView, TxView } from './ipc';
import { KeptProvider } from './kept';
import { backend, opened } from './testing';
import { ChangeAccount } from './screens/review/Accounts';
import { books, flush, item, pane, paneHeading, pay, review, row, sent, todo, year, type Books } from './reviewing';

afterEach(() => vi.useRealTimers());

const A1 = 'urn:harvest:account/1';
const A2 = 'urn:harvest:account/2';
const A3 = 'urn:harvest:account/3';
const stored = (changed: Change[] = []) => ({ click: 'urn:harvest:click/1', changed });
const tx = (id: string, account: string, card?: string): TxView => ({
  ...pay(id, '10.00', 'INVENTED SHOP', '2031-01-05', account),
  ...(card ? { card } : {}),
  pieces: [], notes: [], suggestion: { kind: 'new' }, offers_always: false,
});
const accounts = [
  { id: A1, name: 'Checking', ending: '4417', layout: null },
  { id: A2, name: null, ending: '8820', layout: null },
  { id: A3, name: 'Savings', ending: '1002', layout: null },
];
const two = () =>
  todo({
    first: [
      item('whose_account', undefined, { account: A1 }),
      item('whose_card', undefined, { account: A1, ending: '8820' }),
      item('whose_account', undefined, { account: A3 }),
    ],
  });
const data = (more: Partial<Books> = {}) => books({ todo: two(), year: year({ accounts }), years: [2029, 2030, 2031], kept: { year: 2031 }, ...more });
const payments = [tx('t1', A1), tx('t2', A1), tx('t3', A1, '8820'), tx('t4', A3)];

/** As the app: an account that was answered is not asked again. */
function answering(d: Books, more: Record<string, (args: Record<string, unknown>) => unknown> = {}, wait = 0) {
  return review(
    d,
    {
      transactions: () => payments,
      rules: () => [],
      answers: () => [],
      own: (args) => {
        const given = args.accounts as { account: string; card?: string }[];
        d.todo = {
          ...d.todo,
          first: d.todo.first.filter((i) => !given.some((g) => g.account === i.account && g.card === i.ending)),
        };
        return stored();
      },
      ...more,
    },
    wait,
  );
}

const inPane = () => within(pane());
const group = (name: string) => inPane().getByRole('radiogroup', { name });
const choose = async (name: string, label: string) => {
  await userEvent.click(within(group(name)).getByRole('radio', { name: label }));
  await flush();
};
const save = () => inPane().getByRole('button', { name: 'Save' });
const note = () => document.querySelector('.toast') as HTMLElement;
const button = (name: string) => within(pane()).getByRole('button', { name });

describe('Your accounts', () => {
  it('is the first row, and says once what is asked', async () => {
    await answering(data());
    expect(paneHeading()).toHaveTextContent('Your accounts and cards');
    expect(pane()).toHaveTextContent('Say once what each account is used for. The answer holds for all years.');
    expect(pane()).toHaveTextContent('If you use an account for both, choose Both. HARVEST then asks you about each shop.');
    expect(row('Your accounts and cards')).toBeTruthy();
  });

  it('has a group of four radio buttons for each account and each card, named after it', async () => {
    await answering(data());
    for (const name of ['Checking 4417', 'Card 8820', 'Savings 1002']) {
      const radios = within(group(name)).getAllByRole('radio');
      expect(radios.map((r) => r.closest('label')!.textContent)).toEqual([
        'Only for the business', 'Only personal', 'Both', 'Belongs to someone else or another company',
      ]);
      expect(new Set(radios.map((r) => (r as HTMLInputElement).name)).size).toBe(1);
      expect(radios.some((r) => (r as HTMLInputElement).checked)).toBe(false);
    }
    expect(inPane().queryByRole('button', { name: 'Decide later' })).toBeNull();
  });

  it('tells, before he clicks, what the answer decides: this year counted, the other years named', async () => {
    await answering(data());
    expect(inPane().getByText('This decides about every payment on Checking 4417 in every year: 2 in 2031, and all of them in 2029 and 2030, which are not counted here. It also holds for papers you add later.')).toBeTruthy();
    expect(inPane().getByText(/payment on Card 8820 in every year: 1 in 2031/)).toBeTruthy();
    expect(inPane().getByText(/payment on Savings 1002 in every year: 1 in 2031/)).toBeTruthy();
  });

  it('says so where no payment of the year is on it, and names each year only once', async () => {
    await answering(data(), { transactions: () => [] });
    expect(inPane().getByText('This decides about every payment on Checking 4417 in every year. None of 2031 is on it; the payments of 2029 and 2030 are not counted here. It also holds for papers you add later.')).toBeTruthy();
  });

  it('counts every year when the app gives the payments of each', async () => {
    const perYear = [{ year: 2031, count: 5 }, { year: 2030, count: 212 }, { year: 2029, count: 1 }];
    const d = data({ todo: todo({ first: [{ ...item('whose_account', undefined, { account: A1 }), per_year: perYear } as never] }) });
    await answering(d);
    expect(inPane().getByText('This decides about every payment on Checking 4417 in every year: 5 payments in 2031, 212 in 2030, 1 in 2029. It also holds for papers you add later.')).toBeTruthy();
    expect(pane().textContent).not.toContain('not counted here');
  });

  it('says it of a card the same way', async () => {
    const d = data({ todo: todo({ first: [{ ...item('whose_card', undefined, { account: A1, ending: '8820' }), per_year: [{ year: 2031, count: 1 }] } as never] }) });
    await answering(d);
    expect(inPane().getByText('This decides about every payment on Card 8820 in every year: 1 payment in 2031. It also holds for papers you add later.')).toBeTruthy();
  });

  it('gives the sentence about the payments as the description of its group', async () => {
    await answering(data());
    expect(group('Checking 4417')).toHaveAccessibleDescription(/^This decides about every payment on Checking 4417 in every year: 2 in 2031/);
    expect(group('Card 8820')).toHaveAccessibleDescription(/payment on Card 8820/);
  });

  it('reads his answers back above Save, one sentence each, before he clicks', async () => {
    await answering(data());
    expect(inPane().queryByText('You are saying:')).toBeNull();
    await choose('Checking 4417', 'Only for the business');
    await choose('Savings 1002', 'Both');
    const said = inPane().getByRole('list', { name: 'You are saying:' });
    expect(within(said).getAllByRole('listitem').map((li) => li.textContent)).toEqual(['Checking 4417 only for the business.', 'Savings 1002 both.']);
    expect(said.compareDocumentPosition(save()) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
    await choose('Checking 4417', 'Belongs to someone else or another company');
    await userEvent.type(inPane().getByRole('textbox', { name: 'Whose is it?' }), 'Invented Holdings');
    expect(within(said).getAllByRole('listitem')[0]).toHaveTextContent('Checking 4417 someone else’s (Invented Holdings).');
  });

  it('puts nothing under the button: it is not sticky', async () => {
    await answering(data());
    expect(save().closest('.buttons')).not.toHaveClass('stays');
  });

  it('keeps nothing from being saved before he has chosen', async () => {
    await answering(data());
    expect(save()).toBeDisabled();
    expect(save()).toHaveAccessibleDescription('Choose what at least one account is used for.');
  });

  it('sends every answer in one click, and reads each back in the note', async () => {
    const { calls } = await answering(data());
    await choose('Checking 4417', 'Only for the business');
    await choose('Card 8820', 'Only personal');
    await choose('Savings 1002', 'Both');
    await userEvent.click(save());
    await flush();
    expect(sent(calls, 'own')).toEqual([
      {
        accounts: [
          { account: A1, choice: 'business' },
          { account: A1, card: '8820', choice: 'personal' },
          { account: A3, choice: 'both' },
        ],
        on: { year: 2031 },
      },
    ]);
    expect(note()).toHaveTextContent('Saved: Checking 4417 only for the business; Card 8820 only personal; Savings 1002 both.');
    expect(note()).toHaveTextContent('Undo');
  });

  it('files a name for an account that belongs to someone else, and waits for it', async () => {
    const { calls } = await answering(data());
    await choose('Savings 1002', 'Belongs to someone else or another company');
    expect(save()).toBeDisabled();
    expect(pane()).toHaveTextContent('Please say whose it is.');
    await userEvent.type(inPane().getByRole('textbox', { name: 'Whose is it?' }), 'Invented Holdings');
    expect(save()).toBeEnabled();
    await userEvent.click(save());
    await flush();
    expect(sent(calls, 'own')[0].accounts).toEqual([{ account: A3, choice: 'other', name: 'Invented Holdings' }]);
    expect(note()).toHaveTextContent('Saved: Savings 1002 someone else’s (Invented Holdings).');
  });

  it('sends only the accounts he answered, and leaves the others as one open row', async () => {
    const d = data();
    const { calls } = await answering(d);
    await choose('Checking 4417', 'Both');
    expect(pane()).toHaveTextContent('2 accounts left');
    await userEvent.click(save());
    await flush();
    expect(sent(calls, 'own')[0].accounts).toEqual([{ account: A1, choice: 'both' }]);
    expect(paneHeading()).toHaveTextContent('Your accounts and cards');
    expect(inPane().queryByRole('radiogroup', { name: 'Checking 4417' })).toBeNull();
    expect(group('Card 8820')).toBeTruthy();
    expect(paneHeading()).toHaveFocus();
  });

  it('opens the next question once the last account is answered', async () => {
    const d = data({ todo: { ...two(), first: [item('whose_account', undefined, { account: A1 })], groups: [{ charges: [pay('s1', '4.00', 'MARKET')], suggestion: { kind: 'new' } }] } });
    await answering(d);
    await choose('Checking 4417', 'Only personal');
    await userEvent.click(save());
    await flush();
    expect(paneHeading()).toHaveTextContent('MARKET');
  });

  it('keeps what he chose when he goes to another question and comes back', async () => {
    const d = data({ todo: { ...two(), groups: [{ charges: [pay('s1', '4.00', 'MARKET')], suggestion: { kind: 'new' } }] } });
    await answering(d);
    await choose('Checking 4417', 'Both');
    await userEvent.click(row('MARKET'));
    await userEvent.click(row('Your accounts and cards'));
    expect((within(group('Checking 4417')).getByRole('radio', { name: 'Both' }) as HTMLInputElement).checked).toBe(true);
  });

  it('keeps his choices when the records refuse', async () => {
    await answering(data(), { own: () => ({ code: 'not_stored' }) });
    await choose('Checking 4417', 'Both');
    await userEvent.click(save());
    await flush();
    expect(pane()).toHaveTextContent('It was not saved. Please try again.');
    expect((within(group('Checking 4417')).getByRole('radio', { name: 'Both' }) as HTMLInputElement).checked).toBe(true);
  });

  it('asks about another year he has begun before it stores, and stores with what he has read', async () => {
    const changes = [{ year: 2030, place: { kind: 'business' as const, id: 'c', name: 'Supplies' }, before: { count: 3, amount: '10.00' }, after: { count: 4, amount: '20.00' } }];
    const { calls } = await answering(data(), {
      own: (args) => (args.on && (args.on as { seen?: string }).seen ? stored() : { code: 'also_changes', changes, seen: 'abc' }),
    });
    await choose('Checking 4417', 'Both');
    await userEvent.click(save());
    await flush();
    expect(pane()).toHaveTextContent('This also changes 2030, which you have worked on');
    await userEvent.click(inPane().getByRole('button', { name: 'Yes, change 2030 too' }));
    await flush();
    expect(sent(calls, 'own').map((a) => a.on)).toEqual([{ year: 2031 }, { year: 2031, seen: 'abc' }]);
  });

  it('says it was saved when a fault hides it, if the answer is there', async () => {
    const d = data();
    const said: Said[] = [];
    await answering(d, {
      answers: () => said,
      own: () => {
        said.push({ answer: 'urn:harvest:answer/1', kind: 'owner', account: A1, choice: 'both' });
        return { code: 'fault' };
      },
    });
    await choose('Checking 4417', 'Both');
    await userEvent.click(save());
    await flush();
    expect(pane()).not.toHaveTextContent('It was not saved');
    expect(note()).toHaveTextContent('It was saved.');
  });

  it('does not call it saved when the answer there is another than he chose', async () => {
    await answering(data(), {
      own: () => ({ code: 'fault' }),
      answers: () => [{ answer: 'urn:harvest:answer/1', kind: 'owner', account: A1, choice: 'personal' }],
    });
    await choose('Checking 4417', 'Both');
    await userEvent.click(save());
    await flush();
    expect(pane()).toHaveTextContent('It was not saved. Please try again.');
  });

  it('says it was not saved when a fault leaves no answer', async () => {
    await answering(data(), { own: () => ({ code: 'fault' }) });
    await choose('Checking 4417', 'Both');
    await userEvent.click(save());
    await flush();
    expect(pane()).toHaveTextContent('It was not saved. Please try again.');
  });

  it('holds back an update while an account is chosen or a name is typed', async () => {
    await answering(data());
    const { unsavedScreen } = await import('./ipc');
    expect(unsavedScreen()).toBeUndefined();
    await choose('Checking 4417', 'Both');
    expect(unsavedScreen()).toBe('Needs review');
  });

  describe('the name of an account', () => {
    const rename = async (handlers: Record<string, (args: Record<string, unknown>) => unknown>) => {
      const run = await answering(data(), handlers);
      await userEvent.click(inPane().getAllByRole('button', { name: 'Change the name' })[0]);
      await userEvent.type(inPane().getByRole('textbox', { name: 'Name of this account' }), 'Rental checking');
      return run;
    };

    it('is changed here, saved by itself, with nothing to undo', async () => {
      const { calls } = await rename({ rename: () => ({ click: null, changed: [] }) });
      expect(inPane().getByRole('textbox', { name: 'Name of this account' })).toHaveAttribute('placeholder', 'Checking');
      await userEvent.click(inPane().getByRole('button', { name: 'Save name' }));
      await flush();
      expect(sent(calls, 'rename')).toEqual([{ id: A1, name: 'Rental checking', on: { year: 2031 } }]);
      expect(note()).toHaveTextContent('Renamed: Rental checking.');
      expect(within(note()).queryByRole('button', { name: 'Undo' })).toBeNull();
      expect(inPane().queryByRole('textbox', { name: 'Name of this account' })).toBeNull();
    });

    it('has no card to rename, and no empty name to save', async () => {
      await answering(data());
      expect(inPane().getAllByRole('button', { name: 'Change the name' })).toHaveLength(2);
      await userEvent.click(inPane().getAllByRole('button', { name: 'Change the name' })[0]);
      expect(inPane().getByRole('button', { name: 'Save name' })).toBeDisabled();
    });

    it('says it was saved when a fault hides it and the records hold the name', async () => {
      const d = data();
      await rename({
        rename: () => ({ code: 'fault' }),
        year: () => ({ ...d.year, accounts: accounts.map((a) => (a.id === A1 ? { ...a, name: 'Rental checking' } : a)) }),
      });
      await userEvent.click(inPane().getByRole('button', { name: 'Save name' }));
      await flush();
      expect(note()).toHaveTextContent('It was saved.');
    });

    it('keeps what he typed when it was refused', async () => {
      await rename({ rename: () => ({ code: 'name_taken' }) });
      await userEvent.click(inPane().getByRole('button', { name: 'Save name' }));
      await flush();
      expect(inPane().getByRole('alert')).toHaveTextContent('There is already one with that name.');
      expect(inPane().getByRole('textbox', { name: 'Name of this account' })).toHaveValue('Rental checking');
    });
  });

  // F11: a card he answered on an earlier evening has its own answer; its payments are not the account's.
  it('does not count, for an account, the payments of a card that has its own answer already', async () => {
    const d = data({ todo: todo({ first: [item('whose_account', undefined, { account: A1 })] }) });
    await answering(d, { answers: () => [{ answer: 'urn:harvest:answer/9', kind: 'owner', account: A1, card: '8820', choice: 'personal' }] });
    expect(inPane().getByText(/payment on Checking 4417 in every year: 2 in 2031,/)).toBeTruthy();
  });

  it('does not say a count of the account before it knows which cards have an answer', async () => {
    const d = data({ todo: todo({ first: [item('whose_account', undefined, { account: A1 })] }) });
    await answering(d, { answers: () => ({ code: 'fault' }) });
    expect(inPane().getByText('This decides about every payment on Checking 4417, in every year.')).toBeTruthy();
    expect(pane().textContent).not.toContain('in 2031');
  });

  // F5b: the core keeps the name of someone else's account before it knows the whole Save will go through.
  it('says the name for someone else may be kept when the records refused the Save', async () => {
    await answering(data(), { own: () => ({ code: 'not_stored' }) });
    await choose('Checking 4417', 'Only for the business');
    await choose('Savings 1002', 'Belongs to someone else or another company');
    await userEvent.type(inPane().getByRole('textbox', { name: 'Whose is it?' }), 'Invented Holdings');
    await userEvent.click(save());
    await flush();
    expect(inPane().getByRole('alert')).toHaveTextContent('Your answer did not change. HARVEST may keep the name Invented Holdings. That changes no figure. The second step: It was not saved. Please try again.');
    expect(inPane().getByRole('textbox', { name: 'Whose is it?' })).toHaveValue('Invented Holdings');
  });

  it('says it too when he answers No to the question about another year', async () => {
    const changes = [{ year: 2030, place: { kind: 'business' as const, id: 'c', name: 'Supplies' }, before: { count: 3, amount: '10.00' }, after: { count: 4, amount: '20.00' } }];
    await answering(data(), { own: () => ({ code: 'also_changes', changes, seen: 'abc' }) });
    await choose('Savings 1002', 'Belongs to someone else or another company');
    await userEvent.type(inPane().getByRole('textbox', { name: 'Whose is it?' }), 'Invented Holdings');
    await userEvent.click(save());
    await flush();
    await userEvent.click(inPane().getByRole('button', { name: 'No, change nothing' }));
    await flush();
    expect(pane()).toHaveTextContent('Your answer did not change. HARVEST may keep the name Invented Holdings. That changes no figure.');
  });

  it('says nothing of a name when none was typed', async () => {
    await answering(data(), { own: () => ({ code: 'not_stored' }) });
    await choose('Checking 4417', 'Both');
    await userEvent.click(save());
    await flush();
    expect(pane().textContent).not.toContain('may keep the name');
  });

  it('does nothing in the first moments after the pane opens, and works once they are over', async () => {
    // The clock is a stand-in from the start, and moves with the real one while the app opens.
    vi.useFakeTimers({ shouldAdvanceTime: true });
    const tick = (ms: number) => act(() => vi.advanceTimersByTimeAsync(ms));
    const { calls } = await answering(data(), {}, 600);
    fireEvent.click(within(group('Checking 4417')).getByRole('radio', { name: 'Both' }));
    await tick(0);
    fireEvent.click(save());
    await tick(0);
    expect(sent(calls, 'own')).toEqual([]);
    await tick(700);
    fireEvent.click(save());
    await tick(0);
    expect(sent(calls, 'own')).toHaveLength(1);
  });
});

describe('an account he answered before', () => {
  const answered = (more: Partial<Said> = {}): Said => ({ answer: 'urn:harvest:answer/7', kind: 'owner', account: A1, choice: 'business', click: 'urn:harvest:click/7', ...more });

  async function open(said: Said[], handlers: Record<string, (args: Record<string, unknown>) => unknown> = {}, props: { card?: string } = {}) {
    const done = vi.fn();
    const calls = backend(
      opened({
        remembered: () => JSON.stringify({ version: 1, year: 2031 }),
        remember: () => null,
        years: () => [2030, 2031],
        year: () => year({ accounts }),
        todo: () => todo(),
        answers: () => said,
        rules: () => [],
        transactions: () => payments,
        own: () => stored(),
        take_back: () => stored(),
        ...handlers,
      }),
    );
    render(
      <StrictMode>
        <StoreWait.Provider value={0}>
          <Clock.Provider value={() => ({ year: 2031, month: 3, day: 9 })}>
            <KeptProvider>
              <BooksProvider>
                <ClickProvider screen="settings" system="windows" recheck={() => {}} onStored={() => {}} go={() => {}} files={[]}>
                  <ChangeAccount account={A1} done={done} {...props} />
                  <Note />
                </ClickProvider>
              </BooksProvider>
            </KeptProvider>
          </Clock.Provider>
        </StoreWait.Provider>
      </StrictMode>,
    );
    await flush();
    return { calls, done };
  }
  const why = () => screen.getByRole('radiogroup', { name: 'What was wrong?' });
  const pick = async (label: string | RegExp) => {
    await userEvent.click(within(why()).getByRole('radio', { name: label }));
    await flush();
  };
  const useFor = async (label: string) => {
    await userEvent.click(within(screen.getByRole('radiogroup', { name: 'Checking 4417' })).getByRole('radio', { name: label }));
    await flush();
  };
  const saveIt = () => screen.getByRole('button', { name: 'Save' });

  it('first asks what was wrong, with nothing chosen and nothing to save', async () => {
    await open([answered()]);
    expect(within(why()).getAllByRole('radio').map((r) => (r as HTMLInputElement).checked)).toEqual([false, false]);
    expect(within(why()).getByRole('radio', { name: 'It was wrong from the start' })).toBeTruthy();
    expect(within(why()).getByRole('radio', { name: 'It changed in 2031' })).toBeTruthy();
    expect(screen.queryByRole('radiogroup', { name: 'Checking 4417' })).toBeNull();
    expect(saveIt()).toBeDisabled();
  });

  it('counts the payments of each year, also when an answer that changed left two', async () => {
    await open([
      answered({ per_year: [{ year: 2029, count: 1 }, { year: 2030, count: 212 }] }),
      answered({ answer: 'urn:harvest:answer/8', choice: 'both', per_year: [{ year: 2030, count: 2 }, { year: 2031, count: 5 }] }),
      answered({ answer: 'urn:harvest:answer/9', card: '8820', per_year: [{ year: 2031, count: 40 }] }),
    ]);
    expect(screen.getByText(/5 payments in 2031, 214 in 2030, 1 in 2029/)).toBeTruthy();
  });

  it('takes the old answer back, then stores the new one, as two steps with an Undo each', async () => {
    const { calls } = await open([answered(), answered({ answer: 'urn:harvest:answer/8', choice: 'both', card: '8820' }), answered({ answer: 'urn:harvest:answer/9', kind: 'paid_from' })]);
    await pick('It was wrong from the start');
    expect(screen.getByText('This holds for all years.')).toBeTruthy();
    expect(screen.getByText('This is saved as two steps.')).toBeTruthy();
    await useFor('Only personal');
    await userEvent.click(saveIt());
    await flush();
    expect(calls.filter(([c]) => ['take_back', 'own'].includes(c)).map(([c, a]) => [c, a])).toEqual([
      ['take_back', { answers: ['urn:harvest:answer/7'], on: { year: 2031 } }],
      ['own', { accounts: [{ account: A1, choice: 'personal' }], on: { year: 2031 } }],
    ]);
    expect(note()).toHaveTextContent('Saved: Checking 4417 only personal.');
  });

  it('takes back what is said of one card only for that card', async () => {
    const { calls } = await open([answered(), answered({ answer: 'urn:harvest:answer/8', choice: 'both', card: '8820' })], {}, { card: '8820' });
    await pick('It was wrong from the start');
    await userEvent.click(within(screen.getByRole('radiogroup', { name: 'Card 8820' })).getByRole('radio', { name: 'Both' }));
    await userEvent.click(saveIt());
    await flush();
    expect(sent(calls, 'take_back')[0].answers).toEqual(['urn:harvest:answer/8']);
    expect(sent(calls, 'own')[0].accounts).toEqual([{ account: A1, card: '8820', choice: 'both' }]);
  });

  it('stores the new answer alone when it changed, and says from when it holds', async () => {
    const { calls } = await open([answered()]);
    await pick(/^It changed in 2031$/);
    expect(screen.getByText('This holds from Jan 1, 2031. Earlier years stay as they are. For another year, choose that year at the top first.')).toBeTruthy();
    await useFor('Both');
    await userEvent.click(saveIt());
    await flush();
    expect(sent(calls, 'take_back')).toEqual([]);
    expect(sent(calls, 'own')).toHaveLength(1);
  });

  it('says exactly what stands when the second step is refused', async () => {
    const { calls } = await open([answered()], { own: () => ({ code: 'not_stored' }) });
    await pick('It was wrong from the start');
    await useFor('Both');
    await userEvent.click(saveIt());
    await flush();
    expect(sent(calls, 'take_back')).toHaveLength(1);
    const text = screen.getByRole('alert').textContent;
    expect(text).toBe('Your old answer is taken back. This account has no answer now. The second step: It was not saved. Please try again.');
    // The pane stays open with his choice.
    expect(screen.getByRole('radiogroup', { name: 'Checking 4417' })).toBeTruthy();
  });

  it('does not store the second step when the first is refused', async () => {
    const { calls } = await open([answered()], { take_back: () => ({ code: 'not_there' }) });
    await pick('It was wrong from the start');
    await useFor('Both');
    await userEvent.click(saveIt());
    await flush();
    expect(sent(calls, 'own')).toEqual([]);
    expect(screen.getByRole('alert')).not.toHaveTextContent('Your old answer is taken back');
  });

  it('tells the screen once the new answer is stored, and starts again from nothing', async () => {
    const { done } = await open([answered()]);
    await pick('It was wrong from the start');
    await useFor('Both');
    expect(done).not.toHaveBeenCalled();
    await userEvent.click(saveIt());
    await flush();
    expect(done).toHaveBeenCalledTimes(1);
    expect(within(why()).getAllByRole('radio').map((r) => (r as HTMLInputElement).checked)).toEqual([false, false]);
  });

  it('needs a name for an account that belongs to someone else', async () => {
    const { calls } = await open([answered()]);
    await pick(/^It changed in 2031$/);
    await useFor('Belongs to someone else or another company');
    expect(saveIt()).toBeDisabled();
    expect(saveIt()).toHaveAccessibleDescription('Please say whose it is.');
    await userEvent.type(screen.getByRole('textbox', { name: 'Whose is it?' }), 'Invented Holdings');
    await userEvent.click(saveIt());
    await flush();
    expect(sent(calls, 'own')[0].accounts).toEqual([{ account: A1, choice: 'other', name: 'Invented Holdings' }]);
  });

  it('goes on to the new answer when a fault hid that the old one was taken back', async () => {
    let taken = false;
    const { calls } = await open([answered()], {
      take_back: () => ((taken = true), { code: 'fault' }),
      answers: () => (taken ? [] : [answered()]),
    });
    await pick('It was wrong from the start');
    await useFor('Both');
    await userEvent.click(saveIt());
    await flush();
    expect(sent(calls, 'own')).toHaveLength(1);
  });

  it('says it was saved when a fault hides the second step and the new answer is there', async () => {
    let taken = false;
    const { calls } = await open([answered()], {
      take_back: () => ((taken = true), stored()),
      own: () => ({ code: 'fault' }),
      answers: () => (taken ? [answered({ answer: 'urn:harvest:answer/20', choice: 'both' })] : [answered()]),
    });
    await pick('It was wrong from the start');
    await useFor('Both');
    await userEvent.click(saveIt());
    await flush();
    expect(sent(calls, 'own')).toHaveLength(1);
    expect(note()).toHaveTextContent('It was saved.');
  });

  it('asks like a new account when the records hold no answer: no reasons, all years', async () => {
    const { calls } = await open([]);
    expect(screen.queryByRole('radiogroup', { name: 'What was wrong?' })).toBeNull();
    expect(screen.getByText('This holds for all years.')).toBeTruthy();
    await useFor('Both');
    await userEvent.click(saveIt());
    await flush();
    expect(sent(calls, 'take_back')).toEqual([]);
    expect(sent(calls, 'own')).toHaveLength(1);
  });

  describe('while his old answers are not read', () => {
    it('sends nothing, and says it is still reading', async () => {
      const { calls } = await open([answered()], { answers: () => new Promise(() => {}) });
      expect(screen.getByText('HARVEST is still reading your answers.')).toBeTruthy();
      expect(screen.queryByRole('radiogroup', { name: 'What was wrong?' })).toBeNull();
      expect(saveIt()).toBeDisabled();
      expect(saveIt()).toHaveAccessibleDescription('HARVEST is still reading your answers.');
      expect(calls.filter(([c]) => ['take_back', 'own'].includes(c))).toEqual([]);
    });

    it('says when the read failed, offers Try again, and stores nothing until it is read', async () => {
      let broken = true;
      const { calls } = await open([answered()], { answers: () => (broken ? { code: 'fault' } : [answered()]) });
      expect(screen.getByText('HARVEST cannot show this right now.')).toBeTruthy();
      expect(saveIt()).toBeDisabled();
      expect(calls.filter(([c]) => ['take_back', 'own'].includes(c))).toEqual([]);
      broken = false;
      await userEvent.click(screen.getByRole('button', { name: 'Try again' }));
      await flush();
      await pick('It was wrong from the start');
      await useFor('Both');
      await userEvent.click(saveIt());
      await flush();
      expect(calls.filter(([c]) => ['take_back', 'own'].includes(c)).map(([c]) => c)).toEqual(['take_back', 'own']);
    });
  });

  it('asks like a new account once the first step stood alone', async () => {
    let taken = false;
    const { calls } = await open([answered()], {
      take_back: () => ((taken = true), stored()),
      own: () => ({ code: 'not_stored' }),
      answers: () => (taken ? [] : [answered()]),
    });
    await pick('It was wrong from the start');
    await useFor('Both');
    await userEvent.click(saveIt());
    await flush();
    expect(screen.getByRole('alert')).toHaveTextContent('Your old answer is taken back. This account has no answer now.');
    expect(screen.queryByRole('radiogroup', { name: 'What was wrong?' })).toBeNull();
    expect(screen.getByText('This holds for all years.')).toBeTruthy();
    expect(screen.queryByText(/This holds from Jan 1/)).toBeNull();
    await useFor('Both');
    await userEvent.click(saveIt());
    await flush();
    expect(sent(calls, 'take_back')).toHaveLength(1);
  });

  it('says what stands when he answers No to the other year at the second step', async () => {
    const changes = [{ year: 2030, place: { kind: 'business' as const, id: 'c', name: 'Supplies' }, before: { count: 3, amount: '10.00' }, after: { count: 4, amount: '20.00' } }];
    const { calls } = await open([answered()], { own: () => ({ code: 'also_changes', changes, seen: 'abc' }) });
    await pick('It was wrong from the start');
    await useFor('Both');
    await userEvent.click(saveIt());
    await flush();
    expect(screen.getByText('This also changes 2030, which you have worked on')).toBeTruthy();
    await userEvent.click(screen.getByRole('button', { name: 'No, change nothing' }));
    await flush();
    expect(screen.getByRole('alert')).toHaveTextContent('Your old answer is taken back. This account has no answer now.');
    expect(sent(calls, 'own')).toHaveLength(1);
  });

  it('does not call it saved when a change to the same choice hit a fault and nothing new is there', async () => {
    await open([answered()], { own: () => ({ code: 'fault' }) });
    await pick(/^It changed in 2031$/);
    await useFor('Only for the business');
    await userEvent.click(saveIt());
    await flush();
    expect(screen.getByRole('alert')).toHaveTextContent('It was not saved. Please try again.');
  });

  it('gives the notes about the years as the description of the reasons', async () => {
    await open([answered()]);
    await pick('It was wrong from the start');
    expect(why()).toHaveAccessibleDescription('This holds for all years. This is saved as two steps.');
  });

  it('reads the answer back above Save, and names the account once', async () => {
    await open([answered()]);
    await pick(/^It changed in 2031$/);
    await useFor('Both');
    expect(screen.getByRole('list', { name: 'You are saying:' })).toHaveTextContent('Checking 4417 both.');
    expect(screen.getAllByText('Checking 4417')).toHaveLength(1);
  });
});

describe('the rental and its tax return', () => {
  const ownReturn = () => todo({ first: [item('own_return')] });

  it('asks it in his words and builds no category question', async () => {
    await review(books({ todo: ownReturn() }), { rules: () => [] });
    expect(paneHeading()).toHaveTextContent('Your rental and its tax return');
    expect(pane()).toHaveTextContent('Is the rental run in your own name, or does it have its own company and its own tax return?');
    expect([...pane().querySelectorAll('.buttons button')].map((b) => b.textContent)).toEqual([
      'It goes on my own tax return', 'The rental files its own tax return', 'Not sure yet',
    ]);
    expect(pane().querySelector('select')).toBeNull();
  });

  it('says on each button what it does, and what waiting does', async () => {
    await review(books({ todo: ownReturn() }), { rules: () => [] });
    expect(button('It goes on my own tax return')).toHaveAccessibleDescription('Money between you and the business stays money moved, as it is now. Nothing new is asked.');
    expect(button('The rental files its own tax return')).toHaveAccessibleDescription(
      'HARVEST then asks you about each payment between you and the business: was it pay or rent, or only moved?',
    );
    expect(button('Not sure yet')).toHaveAccessibleDescription(
      'Nothing is stored. Until you answer, HARVEST lists money between you and the business apart and counts it nowhere.',
    );
    expect(pane()).toHaveTextContent('HARVEST then asks you about each payment between you and the business');
  });

  it('stores nothing on "Not sure yet", and leaves the question where it is', async () => {
    const d = books({ todo: ownReturn() });
    const { calls, kept } = await review(d, { rules: () => [] });
    await userEvent.click(button('Not sure yet'));
    await flush();
    expect(calls.filter(([c]) => c === 'own_return')).toEqual([]);
    expect(kept().later.map((l) => l.code)).toEqual(['own_return']);
    expect(note()).toBeNull();
  });

  it.each<[string, boolean, string]>([
    ['It goes on my own tax return', false, 'Saved: the rental goes on your own tax return.'],
    ['The rental files its own tax return', true, 'Saved: the rental files its own tax return.'],
  ])('%s sends own_return(%s) and reads it back', async (label, says, said) => {
    const d = books({ todo: ownReturn() });
    const { calls } = await review(d, {
      own_return: () => ((d.todo = todo()), stored()),
    });
    await userEvent.click(within(pane()).getByRole('button', { name: label }));
    await flush();
    expect(sent(calls, 'own_return')).toEqual([{ says, on: { year: 2031 } }]);
    expect(note()).toHaveTextContent(said);
  });

  it('says it was saved when a fault hides it and the answer is there', async () => {
    await review(books({ todo: ownReturn() }), {
      own_return: () => ({ code: 'fault' }),
      answers: () => [{ answer: 'urn:harvest:answer/1', kind: 'own_return', choice: 'yes' }],
    });
    await userEvent.click(within(pane()).getByRole('button', { name: 'The rental files its own tax return' }));
    await flush();
    expect(note()).toHaveTextContent('It was saved.');
  });

  it('says it was not saved when a fault leaves no answer', async () => {
    await review(books({ todo: ownReturn() }), { own_return: () => ({ code: 'fault' }), answers: () => [] });
    await userEvent.click(within(pane()).getByRole('button', { name: 'It goes on my own tax return' }));
    await flush();
    expect(pane()).toHaveTextContent('It was not saved. Please try again.');
  });

});

describe('the contract', () => {
  it('prints a card on a shop as the question about it prints its ending', async () => {
    const filing = (await import('./contract/filing.json')).default as { todo: TodoView };
    const ending = filing.todo.first.find((i) => i.code === 'whose_card')!.ending;
    expect(filing.todo.groups.map((g) => g.card)).toContain(ending);
  });
});
