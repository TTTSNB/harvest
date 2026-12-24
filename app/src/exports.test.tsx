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

async function ask(question: Question, done: object = { click: 'urn:harvest:click/1' }) {
  const calls = backend(opened({ questions: () => [question], answer: () => done }));
  start();
  await click(await screen.findByRole('button', { name: /^Documents/ }));
  await click(await screen.findByRole('button', { name: 'Answer' }));
  return { sent: () => calls.filter(([c]) => c === 'answer').map(([, args]) => args) };
}
const figures = 'This file lists 139 payments: paid $8,410.20, received $9,000.00. Its first is Jan 3, 2025, RIVER HARDWARE, $12.00 and its last is Dec 20, 2025, PRAIRIE GAS, $40.50. Look at the same list on the website: are these the first and the last, with none missing?';
const YES = 'Yes, it is complete: count it';
const ONE_ACCOUNT = 'Yes, it is one account. I downloaded it two ways.';

describe('which account, for several files at once', () => {
  it('has no account chosen, every file ticked, and sends one answer', async () => {
    const { sent } = await ask(MANY);
    expect(needs()).toHaveTextContent('Which account are these 2 files from?');
    const card = within(needs()).getByRole('radio', { name: /^Card/ });
    expect(card).not.toBeChecked();
    for (const box of within(needs()).getAllByRole('checkbox')) expect(box).toBeChecked();
    expect(needs()).toHaveTextContent(figures);
    expect(button('Save answer')).toBeDisabled();
    for (const yes of radios(YES)) await click(yes);
    expect(button('Save answer')).toBeDisabled();
    await click(card);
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
    await click(radios('No, something is missing: do not count it')[0]);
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
    expect(needs()).toHaveTextContent('All 2 files of that account will be counted with Card, number ending 8820.');
    expect(radios('No. This file is not from Card, number ending 8820.')).toHaveLength(1);
    await click(radios(ONE_ACCOUNT)[0]);
    await click(button('Save answer'));
    expect(sent()).toEqual([{ id: SAME.id, ask: SAME.ask, answer: { same: true } }]);
  });
});

describe('two accounts that read alike', () => {
  const alike = { ...SAME.twin!, to: { ...SAME.twin!.from, id: 'urn:harvest:account/2' }, moved: 1 };

  it('are named by their files', async () => {
    await ask({ ...SAME, twin: alike });
    expect(needs()).toHaveTextContent('18 of 19 rows in invented.pdf is also in invented statement.pdf, with the same day and amount. Do both come from the same account?');
    expect(within(needs()).getByRole('table')).toHaveTextContent('In invented.pdfIn invented statement.pdf');
    expect(radios('No. This file is not from the account of invented statement.pdf.')).toHaveLength(1);
    expect(needs()).not.toHaveTextContent('will be counted with');
  });

  it.each([
    [{ code: 'same_days', file: 'invented.pdf', other: 'invented other.pdf' }, 'invented.pdf and invented other.pdf are two statements for the same days'],
    [{ code: 'reads_anew', file: 'invented.csv' }, 'To count them once, open invented.csv under Documents and choose Stop counting.'],
    [{ code: 'read_newer', file: 'invented.csv' }, 'invented.csv was last read by a newer HARVEST than this one.'],
    [{ code: 'not_joined', file: 'invented.csv' }, 'because of a fault of its own'],
  ])('says why the two cannot be joined: %o', async (answer, words) => {
    await ask(SAME, answer);
    await click(radios(ONE_ACCOUNT)[0]);
    await click(button('Save answer'));
    expect(await screen.findByRole('alert')).toHaveTextContent(words);
  });
});

describe('a click that is done in part', () => {
  it('says why, and can still be undone', async () => {
    await ask(ONE, { click: 'urn:harvest:click/1', code: 'disk_full' });
    await click(radios(YES)[0]);
    await click(button('Save answer'));
    expect(await screen.findByText(codeText('disk_full', 'windows'))).toBeInTheDocument();
    expect(button('Undo')).toBeInTheDocument();
  });
});

describe('payments that only one of two joined lists shows', () => {
  const only = [{ date: '2025-03-04', amount: '13.00', text: 'INVENTED SHOP', file: 'invented.csv' }, { date: '2025-03-04', amount: '-12.50', file: 'invented.pdf' }];

  it('are named with the answer, up to five of them, with Undo', async () => {
    await ask(SAME, { click: 'urn:harvest:click/1', count: 7, only });
    await click(radios(ONE_ACCOUNT)[0]);
    await click(button('Save answer'));
    const said = await screen.findByText(/^Joined\. 7 payments are only on one of the two lists\./);
    expect(said).toHaveTextContent('it is counted twice for now. You will find it again in the details of the file.');
    const toast = said.closest('[role="status"]')!;
    expect(toast).toHaveTextContent('Mar 4, 2025, INVENTED SHOP, $13.00, in invented.csv');
    expect(toast).toHaveTextContent('Mar 4, 2025, -$12.50 received, in invented.pdf');
    expect(toast).toHaveTextContent('And 5 more.');
    expect(button('Undo')).toBeInTheDocument();
  });

  it('are not spoken of when there are none', async () => {
    await ask(SAME);
    await click(radios(ONE_ACCOUNT)[0]);
    await click(button('Save answer'));
    await screen.findByRole('button', { name: 'Undo' });
    expect(document.body).not.toHaveTextContent('only on one of the two lists');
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
    expect(codeText('bad_row', 'windows', { at: 14 })).toMatch(/^Row 14 of this file cannot be read safely\. Nothing from this file was counted\./);
    expect(codeText('table_sum', 'windows')).toMatch(/do not add up to the balance it prints/);
    expect(CODES.export).toMatch(/does not know this kind of table yet/);
    const all = [...Object.values(CODES), ...Object.values(TEXT.documents.kinds)].join(' ');
    expect(all).not.toMatch(/\b(CSV|layout|posted)\b/i);
  });
});
