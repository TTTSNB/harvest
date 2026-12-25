// W3 6c: the frame around what is not built yet.
import { render, screen } from '@testing-library/react';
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
