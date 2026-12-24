// U2: one answer for each kind of question, then undo; a refused answer keeps the form.
import { screen, within } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { describe, expect, it } from 'vitest';
import contract from './contract/questions.json';
import type { Question } from './ipc';
import { CODES } from './messages';
import { backend, opened, start, type Call } from './testing';

const [ACCOUNT, REPEAT, REPORT, REPLACES, OVERLAPS] = contract.questions as unknown as Question[];
const sent = (calls: Call[], command: string) => calls.filter(([c]) => c === command).map(([, args]) => args);
const button = (name: string | RegExp) => screen.getByRole('button', { name });
const click = (element: Element) => userEvent.click(element);

async function ask(question: Question, more: Parameters<typeof opened>[0] = {}) {
  const calls = backend(opened({
    questions: () => [question],
    answer: () => ({ click: 'urn:harvest:click/1' }),
    undo: () => ({ click: null }),
    ...more,
  }));
  start();
  await click(await screen.findByRole('button', { name: /^Documents/ }));
  await click(await screen.findByRole('button', { name: 'Answer' }));
  return calls;
}
const needs = () => screen.getByRole('region', { name: /^Needs you/ });
const radio = (name: string | RegExp) => within(needs()).getByRole('radio', { name });

async function thenUndo(calls: Call[]) {
  await click(await screen.findByRole('button', { name: 'Undo' }));
  expect(sent(calls, 'undo')).toEqual([{ click: 'urn:harvest:click/1', year: 2031 }]);
}

describe('which account', () => {
  it('asks once for the files of one card, chooses nothing for him, and takes the answer', async () => {
    const calls = await ask(ACCOUNT);
    expect(needs()).toHaveTextContent('a number ending 4417 that HARVEST has not seen before');
    expect(needs()).toHaveTextContent('12 files ask this. One answer is enough.');
    for (const r of within(needs()).getAllByRole('radio')) expect(r).not.toBeChecked();
    expect(button('Save answer')).toBeDisabled();
    await click(radio(/^Yes\. It is the account ending 1111/));
    await click(button('Save answer'));
    expect(sent(calls, 'answer')).toEqual([{ id: ACCOUNT.id, ask: ACCOUNT.ask, answer: { account: 'urn:harvest:account/1' } }]);
    await thenUndo(calls);
  });

  it('can be a new account', async () => {
    const calls = await ask(ACCOUNT);
    await click(radio(/^No\. It is a different account/));
    await click(button('Save answer'));
    expect(sent(calls, 'answer')).toEqual([{ id: ACCOUNT.id, ask: ACCOUNT.ask, answer: { account: 'new' } }]);
  });
});

describe('charges that may repeat', () => {
  it('asks about each line, and keeps a charge already recorded as its own', async () => {
    const calls = await ask(REPEAT);
    expect(needs()).toHaveTextContent('Mar 4, 2025, $12.50, INVENTED SHOP');
    expect(needs()).toHaveTextContent('HARVEST counts it separately');
    for (const r of within(needs()).getAllByRole('radio')) expect(r).not.toBeChecked();
    expect(button('Save answer')).toBeDisabled();
    await click(radio('The same charge as Mar 4, 2025, $12.50, INVENTED SHOP. Count it once.'));
    await click(button('Save answer'));
    expect(sent(calls, 'answer')).toEqual([{ id: REPEAT.id, ask: REPEAT.ask, answer: { lines: [
      { line: 3, charge: null, one: 'urn:harvest:txn/1' },
      { line: null, charge: 'urn:harvest:txn/2', one: null },
    ] } }]);
    await thenUndo(calls);
  });

  it('can be two charges, for a report that disagrees too', async () => {
    const calls = await ask(REPORT);
    await click(radio('Two separate charges. Count both.'));
    await click(button('Save answer'));
    expect(sent(calls, 'answer')).toEqual([{ id: REPORT.id, ask: REPORT.ask, answer: { lines: [{ line: 1, charge: null, one: null }] } }]);
  });

  it('has one answer for a charge already on a paper in force', async () => {
    const held: Question = { ...REPEAT, id: 'urn:harvest:txn/2', lines: [REPEAT.lines![1]] };
    const calls = await ask(held);
    expect(within(needs()).queryByRole('radio')).not.toBeInTheDocument();
    await click(button('Yes, count it separately'));
    expect(sent(calls, 'answer')).toEqual([{ id: held.id, ask: held.ask, answer: { one: null } }]);
  });
});

describe('two files for the same days', () => {
  it.each([
    ['replaces', REPLACES, 'Count invented.pdf', true],
    ['overlaps', OVERLAPS, 'Count earlier.pdf', false],
  ])('%s: names the other file and takes the answer', async (_, question, name, replace) => {
    const calls = await ask(question);
    expect(needs()).toHaveTextContent('earlier.pdf');
    expect(needs()).toHaveTextContent('invented.pdf');
    await click(radio(name));
    await click(button('Save answer'));
    expect(sent(calls, 'answer')).toEqual([{ id: question.id, ask: question.ask, answer: { replace } }]);
    await thenUndo(calls);
  });
});

describe('an answer that was not taken', () => {
  it.each(['wrong_state', 'reader_stuck'] as const)('keeps the form and what was chosen after %s', async (code) => {
    await ask(ACCOUNT, { answer: () => ({ code }) });
    await click(radio(/^No\. It is a different account/));
    await click(button('Save answer'));
    expect(await within(needs()).findByRole('alert')).toHaveTextContent(CODES[code]);
    expect(radio(/^No\. It is a different account/)).toBeChecked();
    expect(screen.queryByRole('button', { name: 'Undo' })).not.toBeInTheDocument();
  });

  it('asks the next thing when the file now asks something else', async () => {
    let next = ACCOUNT;
    await ask(ACCOUNT, {
      questions: () => [next],
      answer: () => {
        next = { ...REPLACES, id: ACCOUNT.id };
        return { code: 'replaces' };
      },
    });
    await click(radio(/^No\. It is a different account/));
    await click(button('Save answer'));
    expect(await screen.findByRole('radio', { name: 'Count earlier.pdf' })).toBeInTheDocument();
    expect(within(needs()).getByRole('alert')).toHaveTextContent('HARVEST now needs another answer for this file.');
  });
});
