// What the page sends to the filing commands. The same file is read by the Rust types
// (`filing/contract.rs`), so a name spelled otherwise on either side fails one of the two.
import { describe, expect, it, vi } from 'vitest';
import sent from './contract/filing_sent.json';
import { correct, detail } from './detailIpc';
import * as ipc from './ipc';
import { certainty, setCertainty } from './settingsIpc';

const calls: { cmd: string; args: unknown }[] = [];
vi.mock('@tauri-apps/api/core', () => ({
  invoke: (cmd: string, args: unknown = {}) => {
    // As it crosses to the app: what is undefined is not sent.
    calls.push({ cmd, args: JSON.parse(JSON.stringify(args)) });
    return Promise.resolve({});
  },
}));

const id = (kind: string, n: number) => `urn:harvest:${kind}/${n}`;
const [a, b, account, category] = [id('txn', 1), id('txn', 2), id('account', 1), id('category', 1)];
const on = { year: 2025 };

describe('the filing commands', () => {
  it('are sent what the app reads', () => {
    void ipc.year(2025);
    void ipc.todo(2025);
    void ipc.transactions(2025);
    void ipc.coverage(2025);
    void ipc.rules();
    void ipc.answers();
    void ipc.years();
    void ipc.would(a, { used: 'business', category }, 2025);
    void ipc.file([a], { used: 'personal' }, on);
    void ipc.file([a], { used: 'transfer', to: [account] }, { year: 2025, seen: '0123456789abcdef' }, 'Invented Person', true);
    void ipc.split([a], { percent: { percent: 5000, category } }, 'half', on);
    void ipc.split([a], { parts: [{ used: 'business', category, amount: '6.25' }, { used: 'transfer', to: [account], amount: '6.25' }] }, 'two', on);
    void ipc.split([a], { percent: { percent: 5000, category } }, 'half', on, 'Invented Person');
    void ipc.own([{ account, choice: 'both' }, { account, card: '8820', choice: 'other', name: 'Invented Holdings' }], on);
    void ipc.ownReturn(true, on);
    void ipc.paidFrom({ charge: a, only_this: true, to: [account], not_from: [] }, on);
    void ipc.always(a, { used: 'review' }, on);
    void ipc.join(a, b, false, on);
    void ipc.sameMoney(a, b, on);
    void ipc.notSame([[a, b]], on);
    void ipc.noStatement(account, '2025-01-01', null, on);
    void ipc.rename(category, 'Repairs', on);
    void ipc.category('Supplies', 'expense', on);
    void ipc.takeBack([id('answer', 1)], on);
    void ipc.thatPayment(a, b);
    void ipc.accept([{ charges: [a], used: { used: 'business', category } }, { charges: [b], used: { used: 'personal' } }], on);
    void ipc.categoryKind(category, 'income', on);
    void detail(a);
    void correct(a, { amount: '13.00', date: '2025-06-04' }, 'misread', on);
    void correct(a, { amount: '13.00' }, 'misread', on);
    void correct(a, { amount: '-13.00' }, 'a refund', on, true);
    void certainty();
    void setCertainty(95, on);
    void setCertainty(100, { year: 2025, seen: '0123456789abcdef' });
    void ipc.past();
    void ipc.pastYear(2025);
    void ipc.chooseBooks([{ document: id('document', 1), year: 2021 }, { document: id('document', 2), year: null }], [id('document', 1)]);
    void ipc.setHeadings([
      { heading: 'POTTERY', to: { category } },
      { heading: 'STUDIORENT', to: { new: 'Studio rent' } },
      { heading: 'FARES', to: null },
    ]);
    void ipc.sayAgain(2025, [a, b], true, '0123456789abcdef');
    void ipc.sayAgain(2025, [a], false);
    expect(calls).toEqual(sent);
  });
});
