// Shared by the tests of Needs review: a year of invented questions, and the app opened on it. It
// answers as the app does, from `books`, which a test changes between two looks.
import { act, render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { StrictMode } from 'react';
import App from './App';
import { StoreWait } from './Click';
import { Clock } from './clock';
import type { Item, Group, Shown, Suggest, TodoView, YearView } from './ipc';
import type { Kept } from './keptIpc';
import { backend, opened, quiet } from './testing';

type Args = Record<string, unknown>;

export const pay = (id: string, amount = '10.00', text = 'INVENTED SHOP', date = '2031-01-05', account = 'urn:harvest:account/1'): Shown => ({
  id, amount, text, date, account,
});
export const usual = (times = 3, category = 'urn:harvest:category/1'): Suggest => ({ kind: 'usual', used: 'business', category, times });
export const shop = (charges: Shown[], suggestion: Suggest = { kind: 'new' }, card?: string): Group => ({ charges, suggestion, ...(card ? { card } : {}) });
export const item = (code: Item['code'], charges?: Shown[], more: Partial<Item> = {}): Item => ({ code, ...(charges ? { charges } : {}), ...more });
export const todo = (more: Partial<TodoView> = {}): TodoView => ({
  year: 2031, app_names: [], first: [], suggested: [], groups: [], then: [], also_changed: [], ...more,
});
export const year = (more: Partial<YearView> = {}): YearView => ({
  year: 2031, places: [{ place: { kind: 'not_filed' }, count: 3, amount: '10.00' }], you_and_business: '0.00', on_the_way: '0.00',
  open_sum: { count: 3, out: '46.90', into: '3.10' }, income: '0.00', expenses: '0.00', exported: null, own_only: { count: 0, out: '0.00', into: '0.00' },
  share: 32, papers: true, sorted: false, open: [],
  categories: [
    { id: 'urn:harvest:category/1', name: 'Supplies', kind: 'expense' },
    { id: 'urn:harvest:category/2', name: 'Rent received', kind: 'income' },
  ],
  accounts: [
    { id: 'urn:harvest:account/1', name: 'Checking', ending: '4417', layout: null },
    { id: 'urn:harvest:account/2', name: null, ending: '8820', layout: null },
  ],
  ...more,
});

export type Books = { todo: TodoView; year: YearView; years: number[]; kept: Partial<Kept> | null; status: ReturnType<typeof quiet> };
export const books = (more: Partial<Books> = {}): Books => ({ todo: todo(), year: year(), years: [2031], kept: null, status: quiet(), ...more });

export const flush = () => act(() => new Promise((done) => setTimeout(done, 0)));
export const sent = (calls: [string, Args][], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);
export const rail = () => screen.getByRole('navigation', { name: 'Main' });
export const go = async (name: RegExp) => {
  await userEvent.click(within(rail()).getByRole('button', { name }));
  await flush();
};
export const press = async (name: string | RegExp) => {
  await userEvent.click(screen.getByRole('button', { name }));
  await flush();
};

/** The app, open on Needs review. `wait`: that of the storing buttons; none, but where it is tested. */
export async function review(data: Books, handlers: Record<string, (args: Args) => unknown> = {}, wait = 0) {
  let saved: string | null = data.kept ? JSON.stringify({ version: 1, ...data.kept }) : null;
  const calls = backend(
    opened({
      remembered: () => saved,
      remember: (args) => ((saved = args.text as string), null),
      years: () => data.years,
      year: () => data.year,
      todo: () => data.todo,
      intake_status: () => data.status,
      ...handlers,
    }),
  );
  const view = render(
    <StrictMode>
      <StoreWait.Provider value={wait}>
        <Clock.Provider value={() => ({ year: 2031, month: 3, day: 9 })}>
          <App />
        </Clock.Provider>
      </StoreWait.Provider>
    </StrictMode>,
  );
  await flush();
  await go(/^Needs review/);
  // What is kept is sent at once when the window loses the focus.
  const kept = () => {
    act(() => void window.dispatchEvent(new Event('blur')));
    return JSON.parse(saved ?? '{}') as Kept;
  };
  return { calls, view, kept };
}

export const queue = () => screen.getByRole('grid', { name: 'Questions' });
export const rowNames = () => [...queue().querySelectorAll('tr[data-row] th')].map((th) => th.textContent);
export const row = (name: RegExp | string) => {
  const found = [...queue().querySelectorAll<HTMLElement>('tr[data-row]')].find((tr) => {
    const text = tr.querySelector('th')!.textContent!;
    return typeof name === 'string' ? text === name : name.test(text);
  });
  if (!found) throw new Error(`no row ${name}`);
  return found;
};
export const pane = () => screen.getByRole('complementary', { name: 'Question' });
export const paneHeading = () => within(pane()).getByRole('heading', { level: 2 });
