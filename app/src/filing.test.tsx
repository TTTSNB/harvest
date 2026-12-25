// F20, the page's side: every question and refusal of the filing commands has its words and its
// answers, and no answer carries a whole account number.
import { describe, expect, it } from 'vitest';
import filing from './contract/filing.json';
import type { AgainYear, Coverage, PastView, RuleView, Said, TodoView, TxView, Would, YearView } from './ipc';
import { CODES, TEXT, codeText, refusalText } from './messages';

/** A type with its words widened, as an imported file has them. */
type Loose<T> = T extends string ? string : T extends (infer U)[] ? Loose<U>[] : T extends object ? { [K in keyof T]: Loose<T[K]> } : T;
/** `npm run check` proves that what the app writes has the fields the page reads. */
const read: Loose<{ year: YearView; todo: TodoView; transactions: TxView[]; coverage: Coverage; rules: RuleView[]; would: Would; answers: Said[]; past: PastView; past_year: AgainYear | null }> = filing;

/** Every `code` in the contract, as often as it stands there. */
const codes = (value: unknown): string[] =>
  Array.isArray(value) ? value.flatMap(codes)
  : value && typeof value === 'object'
    ? Object.entries(value).flatMap(([key, v]) => (key === 'code' && typeof v === 'string' ? [v] : codes(v)))
    : [];

const TABLE = [
  'whose_account', 'whose_card', 'own_return', 'pay_or_moved', 'which_source', 'route', 'which_payment', 'filed_twice',
  'filed_but_moved', 'not_mine', 'not_shown', 'waiting_paper', 'no_paper', 'rules_differ', 'same_shop', 'payee',
  'split_zero', 'list_ends', 'no_more_papers', 'closed', 'also_changes', 'also_changed', 'app_name',
  'no_name', 'other_party_perhaps', 'file_question', 'waiting_answer',
] as const;

describe('the filing answers', () => {
  const found = codes(filing);

  it('are typed as the page reads them', () => expect(read).toBe(filing));

  it('hold each code of the table once', () => {
    // A line of what also changed is there once for each cause the app sends.
    for (const code of TABLE) expect(found.filter((c) => c === code), code).toHaveLength(code === 'also_changed' ? 3 : 1);
  });

  it('have words for every code they hold', () => {
    for (const code of found) expect(CODES, code).toHaveProperty(code);
  });

  it('have buttons for every question that is answered by one', () => {
    const silent = ['payee', 'no_name', 'other_party_perhaps', 'file_question', 'waiting_answer', 'split_zero', 'no_more_papers', 'closed', 'rules_differ'];
    for (const code of TABLE.filter((c) => !silent.includes(c))) expect(TEXT.filing.answers, code).toHaveProperty(code);
  });

  it('offer each question its answers', () => {
    const offered = Object.fromEntries(Object.entries(TEXT.filing.answers).map(([code, a]) => [code, Object.keys(a).join(' ')]));
    expect(offered).toEqual({
      whose_account: 'business personal both other', whose_card: 'business personal both other', own_return: 'no yes',
      pay_or_moved: 'pay moved', which_source: 'none', route: 'yes none', which_payment: 'none', filed_twice: 'first second',
      filed_but_moved: 'moved another', not_mine: 'account filing', not_shown: 'row balance another_way later',
      waiting_paper: 'add none', no_paper: 'moved split later', same_shop: 'yes no', list_ends: 'nothing add',
      also_changes: 'go stop', also_changed: 'undo remove', app_name: 'yes no none',
    });
    expect(TEXT.filing.answers.app_name).toEqual({ yes: 'Yes, the same payment', no: 'No, two different payments', none: 'None of these' });
    expect(TEXT.filing.answers.whose_account.other).toBe('Belongs to someone else or another company');
    expect([TEXT.filing.answers.not_shown.later, TEXT.filing.answers.no_paper.later]).toEqual(['Decide later', 'Decide later']);
    expect(TEXT.filing.answers.also_changed.remove).toBe('Do not count this statement');
  });

  it('put the names in', () => {
    const say = (code: Parameters<typeof codeText>[0], values = {}) => codeText(code, 'windows', values);
    expect(say('which_source', { app: 'Payapp', ending: '5678' })).toBe('Payapp took this money from an account or card ending 5678. Which of yours is that?');
    expect(say('whose_card', { ending: '8820' })).toBe('Another card, ending 8820, is also used on this account. What is that card used for?');
    expect(say('also_changes', { year: 2024, place: 'Supplies', before: '1,210.00', after: '1,250.00' }))
      .toBe('This also changes 2024: Supplies was 1,210.00, will be 1,250.00.');
    expect(say('not_shown', { app: 'Payapp', account: 'Checking' }))
      .toBe('Payapp says this was paid from Checking, but the statement of Checking for those days does not show it.');
    expect(say('other_party_perhaps', { other: 'Shared checking' })).toBe('This was perhaps paid to Shared checking. HARVEST is not sure.');
    expect(say('waiting_answer', { year: 2025 })).toBe('This waits for a question of 2025. HARVEST asks it there.');
    expect([[2024], [2024, 2026], [2023, 2024, 2026]].map((years) => TEXT.alsoSet(years)))
      .toEqual(['This also set 2024.', 'This also set 2024 and 2026.', 'This also set 2023, 2024 and 2026.']);
    expect(TEXT.seeChanged).toBe('See what changed');
    expect([TEXT.upTo(1), TEXT.upTo(4)]).toEqual(['Up to 1 payment', 'Up to 4 payments']);
    expect(say('no_name')).toBe('The statement gives no name for this payment. What was it?');
    expect(say('app_name', { app: 'Payapp', account: 'Checking', carrier: 'PAYAPP' }))
      .toBe('Checking lists some payments under the name “PAYAPP”. Are these payments you made with Payapp? Here is one that fits:');
    expect(say('route', { account: 'Checking', text: 'CARDCO', other: 'Card 4417' })).toBe('On Checking, some payments are named “CARDCO”. Do they pay Card 4417?');
    expect(say('filed_twice', { app: 'Payapp', other: 'Checking' }))
      .toBe('Payapp and Checking both show this payment, and you filed it differently on each. Which is right?');
    for (const code of ['held', 'not_equal', 'name_blank', 'name_long', 'payee_long', 'reason_long', 'not_one_payment', 'fault'] as const) {
      expect(say(code).length, code).toBeGreaterThan(10);
    }
  });

  it('call nothing a paper, and promise nothing of a click a full disk refused', () => {
    const words = [...found.map((code) => codeText(code as keyof typeof CODES, 'windows')), JSON.stringify(TEXT.filing)];
    for (const text of words) expect(text).not.toMatch(/\bpapers?\b(?!_)/i);
    expect(refusalText('disk_full', 'windows')).toBe('The disk is full, so nothing was changed. Free some space, then try again.');
    expect(refusalText('fault', 'windows')).toBe(CODES.fault);
  });

  it('speak of payments, never of charges', () => {
    const asked = [...TABLE, 'held', 'not_offered', 'suggestion_changed'] as const;
    for (const code of asked) expect(codeText(code, 'windows'), code).not.toMatch(/\bcharges?\b/i);
    expect(JSON.stringify(TEXT.filing)).not.toMatch(/\bcharges?\b/i);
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
