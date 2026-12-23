// What he is asked about exports: which account, whether a list is complete, and whether two
// accounts are one. Every value is invented.
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import contract from './contract/questions.json';
import type { Question } from './ipc';
import { CODES, TEXT, codeText } from './messages';
import { backend, opened, start } from './testing';

const questions = contract.questions as unknown as Question[];
const [MANY, ONE, SAME] = questions.slice(-3);
const REPEAT = questions[1];
const click = (element: Element) => userEvent.click(element);
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const needs = () => screen.getByRole('region', { name: /^Needs you/ });
const radios = (name: string | RegExp) => within(needs()).getAllByRole('radio', { name });

async function ask(question: Question) {
  const calls = backend(opened({ questions: () => [question], answer: () => ({ click: 'urn:harvest:click/1' }) }));
  start();
  await click(await screen.findByRole('button', { name: /^Documents/ }));
  await click(await screen.findByRole('button', { name: 'Answer' }));
  return { sent: () => calls.filter(([c]) => c === 'answer').map(([, args]) => args) };
}
const figures = 'It has 139 rows: paid $8,410.20, received $9,000.00. Look at the same list on the website. Does it run from Jan 3, 2025, RIVER HARDWARE, $12.00, to Dec 20, 2025, PRAIRIE GAS, $40.50?';

describe('which account, for several files at once', () => {
  it('has the only account chosen, every file ticked, and sends one answer', async () => {
    const { sent } = await ask(MANY);
    expect(needs()).toHaveTextContent('Which account are these 2 files from?');
    expect(within(needs()).getByRole('radio', { name: /^Card/ })).toBeChecked();
    for (const box of within(needs()).getAllByRole('checkbox')) expect(box).toBeChecked();
    expect(needs()).toHaveTextContent(figures);
    expect(button('Save answer')).toBeDisabled();
    for (const yes of radios('Yes, count it')) await click(yes);
    await click(within(needs()).getByRole('checkbox', { name: 'invented 2.csv' }));
    await click(button('Save answer'));
    expect(sent()).toEqual([{ id: MANY.id, ask: MANY.ask, answer: { files: {
      account: 'urn:harvest:account/1',
      files: [{ id: 'urn:harvest:document/01', ask: '0000000000000001', count: true }],
    } } }]);
  });
});

describe('whether a list is complete', () => {
  it('shows both ends and takes no for an answer', async () => {
    const { sent } = await ask(ONE);
    expect(needs()).toHaveTextContent('This file prints no total, so HARVEST cannot check it.');
    expect(needs()).toHaveTextContent(figures);
    await click(radios('No, leave it out')[0]);
    await click(button('Save answer'));
    expect(sent()).toEqual([{ id: ONE.id, ask: ONE.ask, answer: { files: {
      account: null, files: [{ id: 'urn:harvest:document/01', ask: '0000000000000001', count: false }],
    } } }]);
  });

  it('can be left for later, which sends nothing', async () => {
    const { sent } = await ask(ONE);
    await click(radios('Ask me later')[0]);
    await click(button('Save answer'));
    expect(sent()).toEqual([]);
    expect(within(needs()).queryByRole('radio')).not.toBeInTheDocument();
  });
});

describe('two accounts that look like one', () => {
  it('shows the rows side by side and asks', async () => {
    const { sent } = await ask(SAME);
    expect(needs()).toHaveTextContent('Are these the same account?');
    expect(needs()).toHaveTextContent('18 of 19 rows in invented.pdf, which is on your account Card, number ending 4417, are also on Card, number ending 8820, with the same day and amount. Is this file from Card, number ending 8820?');
    expect(within(needs()).getByRole('table')).toHaveTextContent('Mar 4, 2025, $12.50, INVENTED SHOP');
    await click(radios('Yes. Count each payment once.')[0]);
    await click(button('Save answer'));
    expect(sent()).toEqual([{ id: SAME.id, ask: SAME.ask, answer: { same: true } }]);
  });
});

describe('a charge with nothing to compare', () => {
  it('does not sound like a loss', async () => {
    await ask({ ...REPEAT, id: 'urn:harvest:txn/2', lines: [REPEAT.lines![1]] });
    expect(needs()).toHaveTextContent('Please confirm a payment.');
    expect(needs()).toHaveTextContent('Mar 4, 2025, $12.50, INVENTED SHOP: no other row matches it. HARVEST counts it as a payment of its own once you confirm.');
  });
});

describe('the words for a table that was not read', () => {
  it('names the row, and never a word he does not know', () => {
    expect(codeText('bad_row', 'windows', { at: 14 })).toMatch(/^Row 14 of this file cannot be read safely\. Nothing from it was counted\./);
    expect(codeText('table_sum', 'windows')).toMatch(/do not add up to the balance it prints/);
    expect(CODES.export).toMatch(/does not know this kind of table yet/);
    const all = [...Object.values(CODES), ...Object.values(TEXT.documents.kinds)].join(' ');
    expect(all).not.toMatch(/\b(CSV|layout|posted)\b/i);
  });
});
