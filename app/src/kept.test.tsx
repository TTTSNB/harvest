// What the page keeps over a restart (W3 section 9): written as the contract says, read back with
// each part checked, bounded, and never lost on the way.
import { act, render, screen } from '@testing-library/react';
import { StrictMode, useEffect } from 'react';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import contract from './contract/kept.json';
import type { Told } from './ipc';
import { createKeeper, draftOf, KeptProvider, LIMIT, useKeeper, useKept, type Keeper } from './kept';
import type { Kept } from './keptIpc';
import { backend, type Call } from './testing';

const CONTRACT = contract as unknown as Kept;
const TEXT = JSON.stringify(CONTRACT);
const AT = 1_900_000_000; // the contract's click and gone draft
const DAY = 86_400;

const ROW = { code: 'which_shop', first: 'urn:harvest:txn/1' };
const OTHER = { code: 'payee', first: 'urn:harvest:txn/9' };
const [LINE] = CONTRACT.lines;
const [ACCOUNTS] = CONTRACT.dismissed;
const moved = (line: Told, amount: string): Told => ({ ...line, changes: line.changes.map((c) => ({ ...c, after: { ...c.after, amount } })) });

let calls: Call[];
let stored: string | null;
let refuse: 'code' | 'throw' | null;

beforeEach(() => {
  vi.useFakeTimers();
  vi.setSystemTime(AT * 1000);
  stored = null;
  refuse = null;
  calls = backend({
    remembered: () => stored,
    remember: (args) => {
      if (refuse === 'throw') throw new Error('no');
      if (refuse === 'code') return { code: 'disk_full' };
      stored = args.text as string;
      return null;
    },
  });
});
afterEach(() => vi.useRealTimers());

const sent = () => calls.filter(([command]) => command === 'remember').map(([, args]) => args.text as string);
const last = () => JSON.parse(sent().at(-1)!) as Kept;
const tick = (ms = 500) => act(() => vi.advanceTimersByTimeAsync(ms));

async function open(text: string | null = null): Promise<Keeper> {
  stored = text;
  const keeper = createKeeper();
  await keeper.load();
  return keeper;
}
/** The app started again on what was kept. */
async function restart(keeper: Keeper) {
  keeper.flush();
  await tick(0);
  return open(stored);
}

describe('the shape', () => {
  it('gives back the contract as it was, and writes it byte for byte', async () => {
    const keeper = await open(TEXT);
    expect(keeper.get()).toEqual(CONTRACT);
    keeper.go({ year: 2024 });
    keeper.go({ year: 2025 });
    await tick();
    expect(sent()).toEqual([TEXT]);
  });

  it('leaves the drafts of the page of his past workbooks alone when the queue is read', async () => {
    const keeper = await open();
    keeper.at(2025);
    keeper.setDraft({ code: 'past:years', first: '' }, { chose: { 'year:urn:harvest:document/1': '2020' } });
    keeper.queue(2025, []);
    await tick();
    expect(draftOf(keeper.get(), { code: 'past:years', first: '' })).toEqual({
      code: 'past:years', first: '', typed: {}, chose: { 'year:urn:harvest:document/1': '2020' }, unticked: [], year: 2025,
    });
    // Whereas the draft of a question that is not asked any more starts its days.
    keeper.setDraft(ROW, { chose: { used: 'personal' } });
    keeper.queue(2025, []);
    expect(draftOf(keeper.get(), ROW)!.gone).toBe(AT);
  });

  it('writes the contract from what the screens tell it', async () => {
    const keeper = await open();
    const [draft] = CONTRACT.drafts;
    keeper.at(2025);
    keeper.queue(2025, [{ ...ROW, charges: draft.seen! }, { ...CONTRACT.later[0], charges: CONTRACT.later[0].seen! }]);
    keeper.setDraft(ROW, { typed: draft.typed, chose: draft.chose, unticked: draft.unticked });
    keeper.queue(2025, [{ ...CONTRACT.later[0], charges: CONTRACT.later[0].seen! }]); // the question is gone
    keeper.go({ year: 2025, screen: 'review', row: ROW, filter: CONTRACT.filter });
    keeper.later(CONTRACT.later[0], true);
    keeper.share(2025, 72);
    keeper.heard([LINE]);
    keeper.dismiss(ACCOUNTS);
    keeper.click('urn:harvest:click/1', CONTRACT.clicks[0].line);
    await tick();
    expect(sent()).toEqual([TEXT]);
  });
});

describe('when it is written', () => {
  it('writes half a second after the first change, once for two', async () => {
    const keeper = await open();
    keeper.go({ year: 2025 });
    await tick(300);
    keeper.go({ screen: 'review' });
    await tick(199);
    expect(sent()).toEqual([]);
    await tick(1);
    expect(sent()).toHaveLength(1);
    expect(last()).toMatchObject({ year: 2025, screen: 'review' });
    await tick(5000);
    expect(sent()).toHaveLength(1);
  });

  it('writes nothing when nothing changed', async () => {
    const keeper = await open(TEXT);
    keeper.go({ year: 2025, screen: 'review', row: { ...ROW }, filter: { ...CONTRACT.filter } });
    keeper.later(CONTRACT.later[0], true);
    keeper.later(OTHER, false);
    keeper.share(2025, 72);
    keeper.heard([LINE, ACCOUNTS]);
    keeper.dropLines(() => false);
    keeper.answered(OTHER);
    keeper.unclick('nothing');
    keeper.setDraft(OTHER, { typed: { payee: '' } });
    await tick();
    expect(sent()).toEqual([]);
  });

  it('takes a draft typed in again to be here, and writes the same draft once', async () => {
    const keeper = await open(TEXT);
    const { typed } = CONTRACT.drafts[0];
    keeper.setDraft(ROW, { typed: { ...typed } });
    expect(keeper.get().drafts[0].gone).toBeUndefined();
    await tick();
    keeper.setDraft(ROW, { typed: { reason: typed.reason, payee: typed.payee } });
    await tick();
    expect(sent()).toHaveLength(1);
  });

  it('tries a refused text again with the next change or when he leaves, and says nothing', async () => {
    const keeper = await open();
    for (const how of ['code', 'throw'] as const) {
      refuse = how;
      keeper.go({ screen: how });
      await tick(5000);
      const tried = sent().length;
      await tick(5000);
      expect(sent()).toHaveLength(tried); // no loop against a full disk
      refuse = null;
      keeper.flush();
      await tick(0);
      expect(sent()).toHaveLength(tried + 1);
      expect(JSON.parse(stored!).screen).toBe(how);
    }
    refuse = 'code';
    keeper.go({ year: 2024 });
    await tick();
    refuse = null;
    keeper.go({ year: 2025 });
    await tick();
    expect(JSON.parse(stored!).year).toBe(2025);
  });
});

describe('what comes back', () => {
  it.each([['not JSON', '{"version":1,'], ['null', 'null'], ['a list', '[]'], ['newer', TEXT.replace('"version":1', '"version":2')], ['nothing', null]])(
    'starts empty for %s',
    async (_, text) => {
      const keeper = await open(text);
      expect(keeper.get()).toEqual({ version: 1, year: 0, screen: '', row: null, filter: {}, drafts: [], later: [], shares: {}, lines: [], dismissed: [], clicks: [] });
    },
  );

  it('starts empty when it cannot be read', async () => {
    calls = backend({});
    const keeper = createKeeper();
    await expect(keeper.load()).resolves.toBeUndefined();
    expect(keeper.get().year).toBe(0);
  });

  it('drops the part of the wrong kind and keeps the rest', async () => {
    const [draft] = CONTRACT.drafts;
    const keeper = await open(JSON.stringify({
      version: 1,
      year: '2025',
      screen: 7,
      row: { code: 'x' },
      filter: { type: 'all', bad: 3 },
      drafts: [null, 'x', { code: 1, first: '' }, { ...OTHER, typed: 'x', chose: { used: 'personal', bad: null }, unticked: ['a', 4], gone: 'x' }, draft],
      later: {},
      shares: { '2025': 72, '2024': 'much' },
      lines: [null, {}, { ...LINE, changes: [null] }, { ...LINE, changes: [{ ...LINE.changes[0], after: null }] }, { ...LINE, why: 'x' }, { ...LINE, click: 4 },
        { ...LINE, document: 4 }, { ...ACCOUNTS, because: { account: 'a' } }, LINE],
      dismissed: 'x',
      clicks: [{ id: 'a' }, CONTRACT.clicks[0]],
    }));
    expect(keeper.get()).toEqual({
      version: 1,
      year: 0,
      screen: '',
      row: null,
      filter: { type: 'all' },
      drafts: [{ ...OTHER, typed: {}, chose: { used: 'personal' }, unticked: ['a'] }, draft],
      later: [],
      shares: { '2025': 72 },
      lines: [LINE],
      dismissed: [],
      clicks: CONTRACT.clicks,
    });
  });
});

describe('a draft', () => {
  it('is there after a restart and after an update, until an answer is stored', async () => {
    let keeper = await open();
    keeper.go({ year: 2025 });
    keeper.setDraft(ROW, { typed: { reason: 'half a reas' } });
    keeper.setDraft(ROW, { unticked: ['urn:harvest:txn/2'] });
    keeper.later(ROW, true);
    // A refusal such as `updating` tells the keeper nothing: only a stored answer removes a draft.
    keeper = await restart(keeper);
    expect(draftOf(keeper.get(), ROW)).toMatchObject({ typed: { reason: 'half a reas' }, unticked: ['urn:harvest:txn/2'] });
    keeper.answered(ROW);
    expect(draftOf(keeper.get(), ROW)).toBeUndefined();
    expect(keeper.get().later).toEqual([]);
  });

  it('goes when he empties it', async () => {
    const keeper = await open();
    keeper.setDraft(ROW, { typed: { payee: 'Invented' } });
    keeper.setDraft(ROW, { typed: { payee: '' } });
    expect(keeper.get().drafts).toEqual([]);
  });

  it('lives 30 days after its question is gone, over restarts', async () => {
    let keeper = await open();
    keeper.go({ year: 2025 });
    keeper.setDraft(ROW, { typed: { payee: 'Invented' } });
    keeper.queue(2025, []);
    vi.setSystemTime((AT + 29 * DAY) * 1000);
    keeper.queue(2025, []); // still counted from the first time it was missed
    keeper = await restart(keeper);
    expect(draftOf(keeper.get(), ROW)?.gone).toBe(AT);
    keeper.queue(2025, [ROW]); // back: the count starts again
    expect(draftOf(keeper.get(), ROW)?.gone).toBeUndefined();
    keeper.queue(2025, []);
    keeper = await restart(keeper);
    vi.setSystemTime((AT + 29 * DAY + 30 * DAY + 1) * 1000);
    keeper = await restart(keeper);
    keeper.queue(2025, []);
    expect(keeper.get().drafts).toEqual([]);
  });

  it('is not gone because another year is being read', async () => {
    const keeper = await open();
    keeper.go({ year: 2025 });
    keeper.setDraft(ROW, { typed: { payee: 'Invented' } });
    keeper.queue(2024, []);
    expect(draftOf(keeper.get(), ROW)?.gone).toBeUndefined();
  });
});

describe('a line of what changed without a click', () => {
  it('is there after a restart while not dismissed, and takes the newest figures', async () => {
    let keeper = await open();
    keeper.heard([LINE, ACCOUNTS]);
    keeper = await restart(keeper);
    expect(keeper.get().lines).toEqual([LINE, ACCOUNTS]);
    keeper.heard([moved(LINE, '15.00')]);
    expect(keeper.get().lines).toEqual([ACCOUNTS, moved(LINE, '15.00')]);
    keeper.dropLines((line) => line.why === 'account');
    expect(keeper.get().lines).toEqual([moved(LINE, '15.00')]);
  });

  it('stays away once dismissed, and returns with other figures', async () => {
    let keeper = await open();
    keeper.heard([LINE, ACCOUNTS]);
    keeper.dismiss(LINE);
    keeper.dismiss(ACCOUNTS);
    keeper = await restart(keeper);
    // The same figures, under a new name of the category.
    const renamed = { ...LINE, changes: LINE.changes.map((c) => ({ ...c, place: { ...c.place, name: 'Materials' } })) };
    keeper.heard([renamed, ACCOUNTS]);
    expect(keeper.get().lines).toEqual([]);
    const more = { ...ACCOUNTS, because: { ...ACCOUNTS.because!, count: 13 } };
    keeper.heard([moved(LINE, '15.00'), more]);
    expect(keeper.get().lines).toEqual([moved(LINE, '15.00'), more]);
    expect(keeper.get().dismissed).toEqual([]);
  });
});

describe('a line of what his workbooks moved', () => {
  const WORKBOOK: Told = { ...LINE, why: 'workbook', document: 'urn:harvest:document/02', click: 'urn:harvest:click/2', moved: { year: 2022, count: 4 } };

  it('is kept, one for each year, and comes back after a restart', async () => {
    let keeper = await open();
    const next = { ...WORKBOOK, moved: { year: 2023, count: 1 } };
    keeper.heard([WORKBOOK, next]);
    keeper = await restart(keeper);
    expect(keeper.get().lines).toEqual([WORKBOOK, next]);
  });

  it('stays away once dismissed, and returns when more payments were moved', async () => {
    let keeper = await open();
    keeper.heard([WORKBOOK]);
    keeper.dismiss(WORKBOOK);
    keeper = await restart(keeper);
    keeper.heard([WORKBOOK]);
    expect(keeper.get().lines).toEqual([]);
    const more = { ...WORKBOOK, moved: { year: 2022, count: 5 } };
    keeper.heard([more]);
    expect(keeper.get().lines).toEqual([more]);
  });

  it('is dropped by what is read back if it is not in the form the app sends', async () => {
    const bad = { ...WORKBOOK, moved: { year: '2022', count: 4 } };
    const keeper = await open(JSON.stringify({ ...CONTRACT, lines: [WORKBOOK, bad] }));
    expect(keeper.get().lines).toEqual([WORKBOOK]);
  });
});

describe('the bounds', () => {
  it('keeps the last 100 clicks, newest first', async () => {
    let keeper = await open();
    for (let i = 1; i <= 101; i++) keeper.click(`click/${i}`, 'Filed.');
    keeper = await restart(keeper);
    expect(keeper.get().clicks).toHaveLength(100);
    expect(keeper.get().clicks[0].id).toBe('click/101');
    expect(keeper.get().clicks[99].id).toBe('click/2');
    keeper.unclick('click/101');
    expect(keeper.get().clicks[0].id).toBe('click/100');
  });

  it('cuts a longer list it reads', async () => {
    const keeper = await open(JSON.stringify({ ...CONTRACT, clicks: Array.from({ length: 150 }, () => CONTRACT.clicks[0]) }));
    expect(keeper.get().clicks).toHaveLength(100);
  });

  // Each step is bigger than what stands before it, so that each must give way in turn.
  it('stays under 256 KB: what was dismissed goes first, typed text last', async () => {
    const big = 'é'.repeat(20_000); // 40,000 bytes
    const line = (n: number): Told => ({ ...LINE, document: `doc/${n}-${big}` });
    const keeper = await open(JSON.stringify({
      ...CONTRACT,
      dismissed: [line(1)],
      clicks: [{ id: 'new', at: AT, line: 'short' }, { id: 'old', at: AT, line: big }],
      drafts: [
        { code: 'a', first: '', typed: { reason: big }, chose: {}, unticked: [] },
        { code: 'gone', first: '', typed: { reason: big }, chose: {}, unticked: [], gone: AT },
        { code: 'b', first: '', typed: { reason: big }, chose: {}, unticked: [] },
      ],
      lines: [line(2)],
      later: [],
    }));
    const write = async (n: number) => {
      keeper.share(2000 + n, n);
      await tick();
      const text = sent().at(-1)!;
      expect(new TextEncoder().encode(text).length).toBeLessThanOrEqual(LIMIT);
      return JSON.parse(text) as Kept;
    };
    const codes = (kept: Kept) => kept.drafts.map((d) => d.code);
    let kept = await write(1); // 240 KB: all fits
    expect([kept.dismissed.length, kept.clicks.length, kept.drafts.length, kept.lines.length]).toEqual([1, 2, 3, 1]);
    keeper.setDraft({ code: 'c', first: '' }, { typed: { reason: big } });
    kept = await write(2);
    expect([kept.dismissed.length, kept.clicks.length, kept.drafts.length]).toEqual([0, 2, 4]);
    keeper.setDraft({ code: 'd', first: '' }, { typed: { reason: big } });
    kept = await write(3);
    expect(kept.clicks.map((c) => c.id)).not.toContain('old');
    expect(codes(kept)).toContain('gone');
    keeper.setDraft({ code: 'e', first: '' }, { typed: { reason: big } });
    kept = await write(4);
    expect(codes(kept)).toEqual(['a', 'b', 'c', 'd', 'e']);
    expect(kept.lines).toHaveLength(1);
    keeper.setDraft({ code: 'f', first: '' }, { typed: { reason: big } });
    kept = await write(5);
    expect(kept.lines).toEqual([]);
    keeper.setDraft({ code: 'g', first: '' }, { typed: { reason: big } });
    kept = await write(6);
    expect(codes(kept)).toEqual(['b', 'c', 'd', 'e', 'f', 'g']); // the one typed longest ago
    expect(keeper.get().drafts).toHaveLength(8); // what is on the screen is untouched
  });
});

describe('in the page', () => {
  let keeper: Keeper;
  let drawn: number;
  function Screen() {
    keeper = useKeeper();
    const year = useKept((kept) => kept.year);
    const typed = useKept((kept) => draftOf(kept, ROW)?.typed.reason);
    useEffect(() => {
      drawn++;
    });
    return <p>{`${year} ${typed}`}</p>;
  }
  async function show() {
    drawn = 0;
    const view = render(
      <StrictMode>
        <KeptProvider>
          <Screen />
        </KeptProvider>
      </StrictMode>,
    );
    await tick(0);
    return view;
  }

  it('draws its screens once what was kept is read, and again only for what they use', async () => {
    stored = TEXT;
    await show();
    expect(screen.getByText('2025 half a reas')).toBeInTheDocument();
    const before = drawn;
    act(() => keeper.click('x', 'y'));
    expect(drawn).toBe(before);
    act(() => keeper.setDraft(ROW, { typed: { reason: 'half a reason' } }));
    expect(screen.getByText('2025 half a reason')).toBeInTheDocument();
  });

  it.each(['blur', 'pagehide', 'beforeunload', 'hidden'])('writes at once on %s', async (event) => {
    await show();
    act(() => keeper.go({ year: 2024 }));
    act(() => {
      if (event !== 'hidden') return void window.dispatchEvent(new Event(event));
      document.dispatchEvent(new Event('visibilitychange')); // still to be seen: nothing
      expect(sent()).toEqual([]);
      vi.spyOn(document, 'visibilityState', 'get').mockReturnValue('hidden');
      document.dispatchEvent(new Event('visibilitychange'));
    });
    expect(sent()).toHaveLength(1);
  });

  it('writes what is left when it is taken down', async () => {
    const view = await show();
    act(() => keeper.go({ year: 2024 }));
    view.unmount();
    expect(sent()).toHaveLength(1);
  });

  it('cannot be used outside it', () => {
    vi.spyOn(console, 'error').mockImplementation(() => {});
    expect(() => render(<Screen />)).toThrow('KeptProvider');
  });
});

const EMPTY_KEPT = { version: 1, year: 0, screen: '', row: null, filter: {}, drafts: [], later: [], shares: {}, lines: [], dismissed: [], clicks: [] };

describe('a first read that fails is not taken for "nothing kept"', () => {
  const [draft] = CONTRACT.drafts;
  let answer: () => unknown;
  beforeEach(() => {
    calls = backend({
      remembered: () => answer(),
      remember: (args) => ((stored = args.text as string), null),
    });
  });
  const blind: [string, () => unknown][] = [
    ['the app says it could not read', () => ({ code: 'io' })],
    ['the call fails', () => Promise.reject(new Error('held'))],
    ['the call does not come back', () => new Promise(() => {})],
  ];

  it.each(blind)('nothing is written over while %s, and both come together afterwards', async (_, failing) => {
    answer = failing;
    const keeper = createKeeper();
    const loaded = keeper.load();
    await tick(3000);
    await loaded;
    expect(keeper.get()).toEqual(EMPTY_KEPT);
    keeper.go({ screen: 'transactions' });
    keeper.setTyped(ROW, 'payee', 'Invented New');
    keeper.click('urn:harvest:click/2', 'Filed 1 payment.');
    keeper.answered(CONTRACT.later[0]);
    await tick(4000);
    keeper.flush();
    await tick(4000);
    expect(sent()).toEqual([]);
    expect(keeper.get().screen).toBe('transactions');

    answer = () => TEXT;
    keeper.flush();
    await tick(1000);
    expect(sent()).toHaveLength(1);
    const now = last();
    expect([now.year, now.screen, now.later]).toEqual([2025, 'transactions', []]);
    expect(now.lines).toEqual(CONTRACT.lines);
    expect(now.dismissed).toEqual(CONTRACT.dismissed);
    expect(now.clicks.map((c) => c.id)).toEqual(['urn:harvest:click/2', 'urn:harvest:click/1']);
    expect(now.drafts[0].typed).toEqual({ payee: 'Invented New', reason: draft.typed.reason });
    expect(keeper.get()).toEqual(now);
    expect(keeper.atStart()).toEqual(CONTRACT);
  });

  it('a text of a newer version is never written over', async () => {
    answer = () => TEXT.replace('"version":1', '"version":2');
    const keeper = createKeeper();
    await keeper.load();
    keeper.go({ screen: 'review' });
    await tick(5000);
    keeper.flush();
    await tick(5000);
    expect(sent()).toEqual([]);
    expect(keeper.get().screen).toBe('review');
  });

  it('a second read that answers after the first takes nothing back', async () => {
    const ends: ((text: string) => void)[] = [];
    answer = () => new Promise<string>((done) => ends.push(done)) as never;
    const keeper = createKeeper();
    void keeper.load();
    await tick(5000);
    keeper.go({ screen: 'review' });
    await tick();
    expect(ends).toHaveLength(2);
    ends[0](TEXT);
    await tick();
    keeper.setTyped(OTHER, 'note', 'typed between the two');
    ends[1](TEXT);
    await tick(5000);
    expect(keeper.get().screen).toBe('review');
    expect(draftOf(keeper.get(), OTHER)?.typed.note).toBe('typed between the two');
  });

  it('a damaged text starts empty and is written over', async () => {
    answer = () => '{"version":';
    const keeper = createKeeper();
    await keeper.load();
    keeper.go({ screen: 'review' });
    await tick();
    expect(sent()).toHaveLength(1);
  });
});

describe('a question is found again by its payments', () => {
  const shop = (first: string, ...rest: string[]) => ({ code: 'suggested', first, charges: [first, ...rest] });
  const key = (first: string) => ({ code: 'suggested', first });

  it('keeps what he left out unticked after the first payment was filed, also after a restart', async () => {
    let keeper = await open();
    keeper.at(2025);
    keeper.queue(2025, [shop('t1', 't2', 't3')]);
    keeper.setDraft(key('t1'), { unticked: ['t2'] });
    keeper.queue(2025, [shop('t2')]);
    expect(draftOf(keeper.get(), key('t2'))?.unticked).toEqual(['t2']);
    expect(draftOf(keeper.get(), key('t2'))?.gone).toBeUndefined();
    keeper = await restart(keeper);
    keeper.queue(2025, [shop('t2')]);
    expect(draftOf(keeper.get(), key('t2'))?.unticked).toEqual(['t2']);
  });

  it('keeps a half typed reason when an earlier payment arrives, and when the first one goes', async () => {
    const keeper = await open();
    keeper.queue(2025, [shop('t1', 't2')]);
    keeper.setTyped(key('t1'), 'reason', 'half');
    keeper.queue(2025, [shop('t0', 't1', 't2')]);
    expect(draftOf(keeper.get(), key('t0'))?.typed).toEqual({ reason: 'half' });
    keeper.queue(2025, [shop('t2')]);
    expect(draftOf(keeper.get(), key('t2'))?.typed).toEqual({ reason: 'half' });
  });

  it('keeps a shop put off, with the payments he had seen', async () => {
    const keeper = await open();
    keeper.queue(2025, [shop('t1', 't2')]);
    keeper.later(key('t1'), true);
    keeper.queue(2025, [shop('t0', 't1', 't2')]);
    expect(keeper.get().later).toEqual([{ ...key('t0'), seen: ['t1', 't2'] }]);
    keeper.later(key('t0'), false);
    expect(keeper.get().later).toEqual([]);
  });

  it('does not move a question to a shop of another code', async () => {
    const keeper = await open();
    keeper.queue(2025, [shop('t1', 't2')]);
    keeper.setTyped(key('t1'), 'reason', 'half');
    keeper.queue(2025, [{ code: 'shop', first: 't2', charges: ['t2'] }]);
    expect(draftOf(keeper.get(), key('t1'))?.gone).toBeDefined();
  });

  it('shows a form no choice of the year, and reads the year an older text put there', async () => {
    const old = JSON.stringify({ version: 1, drafts: [{ ...OTHER, typed: {}, chose: { _year: '2028', used: 'personal' }, unticked: [] }] });
    const keeper = await open(old);
    expect(draftOf(keeper.get(), OTHER)).toEqual({ ...OTHER, typed: {}, chose: { used: 'personal' }, unticked: [], year: 2028 });
    keeper.at(2025);
    keeper.setDraft(ROW, { chose: { used: 'business' } });
    expect(draftOf(keeper.get(), ROW)?.chose).toEqual({ used: 'business' });
  });

  it('knows the year of a draft before any year is kept', async () => {
    const keeper = await open();
    keeper.at(2031);
    keeper.setDraft(ROW, { typed: { reason: 'x' } });
    keeper.queue(2030, []);
    expect(draftOf(keeper.get(), ROW)?.gone).toBeUndefined();
    expect(keeper.get().year).toBe(0);
  });

  it('takes one typed field without losing the other, and one filter without losing the other', async () => {
    const keeper = await open();
    keeper.setTyped(ROW, 'payee', 'A');
    keeper.setTyped(ROW, 'reason', 'B');
    expect(draftOf(keeper.get(), ROW)?.typed).toEqual({ payee: 'A', reason: 'B' });
    keeper.setTyped(ROW, 'payee', '');
    keeper.setTyped(ROW, 'reason', '');
    expect(keeper.get().drafts).toEqual([]);
    keeper.go({ filter: { type: 'out' } });
    keeper.go({ filter: { words: 'gas' } });
    expect(keeper.get().filter).toEqual({ type: 'out', words: 'gas' });
    keeper.go({ filter: { type: '' } });
    expect(keeper.get().filter).toEqual({ words: 'gas' });
  });
});
