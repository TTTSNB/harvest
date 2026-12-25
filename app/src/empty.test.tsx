// W3 6c: the frame around what is not built yet.
import { render, screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import { NotReady } from './screens/NotReady';
import { backend, opened, start } from './testing';

describe('a screen that is not built', () => {
  it('says so under the name of the screen', () => {
    render(<NotReady screen="transactions" />);
    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Transactions');
    expect(screen.getByText('This screen is not ready yet.')).toBeInTheDocument();
  });

  it('is reached from the steps of Overview', async () => {
    backend(opened());
    start();
    await userEvent.click(await screen.findByRole('button', { name: 'Open Needs review' }));
    expect(await screen.findByRole('heading', { level: 1, name: 'Needs review' })).toBeInTheDocument();
  });
});

describe('Tax forms and Reports, which are not built (F1b)', () => {
  const rail = () => screen.getByRole('navigation', { name: 'Main' });
  const there = async (name: string) => {
    backend(opened());
    start();
    await userEvent.click(await screen.findByRole('button', { name }));
    return screen.findByRole('heading', { level: 1, name });
  };

  it('says on Tax forms what is true, and what happens to his forms meanwhile', async () => {
    await there('Tax forms');
    const main = screen.getByRole('main');
    expect(main).toHaveTextContent('HARVEST does not read tax forms yet.');
    expect(main).toHaveTextContent('Add your forms under Documents all the same, as a PDF if you can choose. HARVEST keeps them safely, and you will not have to add them again.');
    expect(main).toHaveTextContent('Your export can put them in the packet of papers for your accountant, who takes the figures from the forms themselves. Nothing printed on them is in any total.');
    expect(main).toHaveTextContent('If a form asks for a password, save a copy without it and add that.');
    expect(main).not.toHaveTextContent('not ready yet');
    // No promise of a day.
    expect(main.textContent).not.toMatch(/\b(soon|next week|in \d|by (?:the )?end|january|february|march|april|june|july|august|september|october|november|december|20\d\d)\b/i);
    await userEvent.click(within(main).getByRole('button', { name: 'Open Documents' }));
    expect(await screen.findByRole('heading', { level: 1, name: 'Documents' })).toBeInTheDocument();
    expect(within(rail()).getByRole('button', { name: /^Documents/ })).toHaveAttribute('aria-current', 'page');
  });

  it('says on Reports what Overview has today, and where to find it', async () => {
    await there('Reports');
    const main = screen.getByRole('main');
    expect(main).toHaveTextContent('The reports come with a later update.');
    expect(main).toHaveTextContent('Overview has your income and your costs by category today, and each opens its payments.');
    expect(main).not.toHaveTextContent('not ready yet');
    await userEvent.click(within(main).getByRole('button', { name: 'Open Overview' }));
    expect(await screen.findByRole('heading', { level: 1, name: /^Overview/ })).toBeInTheDocument();
  });
});
