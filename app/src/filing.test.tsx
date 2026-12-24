// F20, the page's side: every question and refusal of the filing commands has its words and its
// answers, and no answer carries a whole account number.
import { describe, expect, it } from 'vitest';
import filing from './contract/filing.json';
import { CODES, TEXT, codeText } from './messages';

/** Every `code` in the contract, as often as it stands there. */
const codes = (value: unknown): string[] =>
  Array.isArray(value) ? value.flatMap(codes)
  : value && typeof value === 'object'
    ? Object.entries(value).flatMap(([key, v]) => (key === 'code' && typeof v === 'string' ? [v] : codes(v)))
    : [];

const TABLE = [
  'whose_account', 'whose_card', 'own_return', 'pay_or_moved', 'which_source', 'route', 'which_payment', 'filed_twice',
  'filed_but_moved', 'not_mine', 'not_shown', 'waiting_paper', 'no_paper', 'rules_differ', 'same_shop', 'payee',
  'split_zero', 'list_ends', 'no_more_papers', 'closed', 'also_changes', 'also_changed',
] as const;

describe('the filing answers', () => {
  const found = codes(filing);

  it('hold each code of the table once', () => {
    for (const code of TABLE) expect(found.filter((c) => c === code), code).toHaveLength(1);
  });

  it('have words for every code they hold', () => {
    for (const code of found) expect(CODES, code).toHaveProperty(code);
  });

  it('have buttons for every question that is answered by one', () => {
    const silent = ['payee', 'split_zero', 'no_more_papers', 'closed', 'rules_differ'];
    for (const code of TABLE.filter((c) => !silent.includes(c))) expect(TEXT.filing.answers, code).toHaveProperty(code);
  });

  it('put the names in', () => {
    expect(codeText('which_source', 'windows', { app: 'Payapp', ending: '5678' })).toBe('Payapp paid with an account ending 5678. Which of yours is it?');
    expect(codeText('whose_card', 'windows', { ending: '8820' })).toBe('Someone buys with card 8820 on this account. What is it used for?');
    expect(codeText('also_changes', 'windows', { year: 2024, place: 'Supplies', before: '1,210.00', after: '1,250.00' }))
      .toBe('This also changes 2024: Supplies was 1,210.00, will be 1,250.00.');
    expect(codeText('not_shown', 'windows', { account: 'Checking' })).toBe('Checking should show this payment, but does not.');
  });

  it('leave no placeholder and give no advice on tax', () => {
    for (const code of found) {
      const text = codeText(code as keyof typeof CODES, 'windows');
      expect(text, code).not.toMatch(/[{}]/);
      expect(text, code).not.toMatch(/\b(tax deductible|deduct\w*|you should claim|IRS)\b/i);
    }
  });

  it('carry no whole account number', () => {
    expect(JSON.stringify(filing)).not.toMatch(/(?<![0-9a-f])\d{7,}(?![0-9a-f])/);
  });
});
