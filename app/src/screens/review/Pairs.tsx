// Payments that may be one, or that disagree (W3 sections 4.2 and 4.6). After each answer the payment
// is counted exactly once, and he is told so in plain words: which row counts, and that the other
// stays in his records. Both rows stand side by side under the name of their account, with how each
// is filed, and what differs is said. Where the app names no other row there is nothing to compare:
// only "Decide later", and one sentence why.
import { useId, type ReactNode } from 'react';
import { useBooks } from '../../books';
import { Outcome, StoreButton } from '../../Click';
import { detail } from '../../detailIpc';
import { cents, isoDate } from '../../format';
import * as ipc from '../../ipc';
import type { CategoryKind, Shown, Used, YearView } from '../../ipc';
import { TEXT, codeText } from '../../messages';
import { ChangeAccount } from './Accounts';
import { useUnsaved } from './draft';
import { figures } from './filed';
import { accountName, moneyOf, read } from './order';
import { OtherParty } from './OtherParty';
import { PAIRS } from './pairsWords';
import { DecideLater, PaneHead } from './Pane';
import { Decides, Paper, differences, filedLabel, filedWords, signedAmount } from './Papers';
import { useAnswer, type Props } from './useAnswer';
import { NewCategory, Use, categories, usedOf } from './Use';
import { SHOP, WORDS } from './words';

const T = TEXT.review;

export function Pairs(props: Props) {
  switch (props.row.code) {
    case 'which_payment':
      return <WhichPayment {...props} />;
    case 'filed_twice':
      return <FiledTwice {...props} />;
    case 'filed_but_moved':
      return <FiledButMoved {...props} />;
    case 'pay_or_moved':
      return <PayOrMoved {...props} />;
    case 'not_mine':
      return <NotMine {...props} />;
    default:
      return <NotShown {...props} />;
  }
}

type Bag = ReturnType<typeof useAnswer>;
/** Which of the two rows the app counts, and where it stands: the row that is on "counted on the
    other list" does not count; the other does, as filed, or still to be filed, or held, or moved. */
type Count = { who: 'this' | 'other'; kind: string } | null;

async function kindsOf(charge: string): Promise<string[] | null> {
  try {
    const view = await detail(charge);
    return 'code' in view ? null : view.pieces.map((p) => p.place.kind);
  } catch {
    return null;
  }
}

async function counting(mine: Shown, other: Shown): Promise<Count> {
  const here = await kindsOf(mine.id);
  if (!here) return null;
  if (!here.includes('twin')) return { who: 'this', kind: here[0] ?? '' };
  const there = await kindsOf(other.id);
  return there && { who: 'other', kind: there[0] ?? '' };
}

function onceWords(found: Count, mine: string, theirs: string, part: boolean): string {
  if (!found) return PAIRS.onceUnknown;
  const [counts, stays] = found.who === 'this' ? [mine, theirs] : [theirs, mine];
  if (found.kind === 'not_filed') return PAIRS.willCount(counts);
  if (found.kind === 'held') return PAIRS.oneMore;
  if (found.kind === 'moved') return PAIRS.keptMoved;
  return part ? PAIRS.oncePart(counts, stays) : PAIRS.once(counts, stays);
}

/** "These two are the same payment": stored, he is told which row counts, as the records now say. */
function useJoin({ send, common }: Bag, mine: Shown, year: YearView | null) {
  return (other: Shown, part = false) => {
    let found: Count = null;
    void send({
      ...common(),
      what: part ? PAIRS.partWhat : PAIRS.onceWhat,
      line: () => onceWords(found, accountName(year, mine.account), accountName(year, other.account), part),
      send: async (on) => {
        const answer = await ipc.sameMoney(mine.id, other.id, on);
        if ('click' in answer) found = await counting(mine, other);
        return answer;
      },
    });
  };
}

/** The same two rows are "not the same payment": both are counted, each once. */
function useApart({ send, common }: Bag) {
  return (pairs: [string, string][], what: string, line: string) => void send({ ...common(), what, line, send: (on) => ipc.notSame(pairs, on) });
}

/** A row in words, for the name of its button. */
const rowOf = (year: YearView | null, c: Shown) => PAIRS.rowOf(accountName(year, c.account), isoDate(c.date), c.text ?? '', read(cents(c.amount)));

/** A filing the page read, as what the app takes. A transfer needs no account to be the same filing. */
function usedOfFiled(filed: { used: string; category?: string }): Used {
  const used = filed.used as Used['used'];
  if (used === 'business') return { used, category: filed.category };
  return used === 'transfer' ? { used, to: [] } : { used };
}

/** Every pane: what it is about, the two rows, the questions, and "Decide later" last. */
function Frame({ props, ask, children }: { props: Props; ask: string; children: ReactNode }) {
  return (
    <>
      <PaneHead row={props.row} />
      <div className="pane-body">
        <p className="asks">{WORDS.titles[props.row.code]}</p>
        <p>{ask}</p>
        {children}
      </div>
    </>
  );
}

/** Where the app names no other row, nothing can be compared. */
function Alone({ props }: { props: Props }) {
  return (
    <>
      <p>{PAIRS.noOther}</p>
      <div className="buttons">
        <DecideLater tools={props.tools} />
      </div>
    </>
  );
}

function WhichPayment(props: Props) {
  const { row, tools } = props;
  const { year } = tools;
  const item = row.items![0];
  const c = item.charges![0];
  const others = item.others ?? [];
  const bag = useAnswer(props, false);
  const { form, busy, asking } = bag;
  const join = useJoin(bag, c, year);
  const apart = useApart(bag);
  const ask = codeText('which_payment', 'windows', { other: accountName(year, c.account), amount: read(cents(c.amount)) });

  return (
    <Frame props={props} ask={ask}>
      <OtherParty charges={[c]} year={year} />
      <div className="papers">
        <Paper charge={c} year={year} />
        {others.map((o) => (
          <div key={o.id} className="candidate">
            <Paper charge={o} year={year} />
            <p className="note">{differences(year, c, o)}</p>
            <StoreButton of={`one ${o.id}`} className="button primary" disabled={busy} aria-label={`${T.thisOne}: ${rowOf(year, o)}`} onClick={() => join(o)}>
              {T.thisOne}
            </StoreButton>
          </div>
        ))}
      </div>
      {others.length > 0 ? (
        <>
          <p className="note">{T.newerMaySettle}</p>
          <Decides payments={1} rows={[c, ...others]} />
          <Outcome form={form} />
          {!asking && (
            <div className="buttons">
              <StoreButton of="none" className="button" disabled={busy} onClick={() => apart(others.map((o): [string, string] => [c.id, o.id]), PAIRS.noneWhat, PAIRS.none)}>
                {TEXT.filing.answers.which_payment.none}
              </StoreButton>
              <DecideLater tools={tools} />
            </div>
          )}
        </>
      ) : (
        <Alone props={props} />
      )}
    </Frame>
  );
}

/** More than one amount, or a part, each is a number of cents. */
const total = (parts: { amount: string }[]) => parts.reduce((n, p) => n + Math.abs(cents(p.amount)), 0);

function FiledTwice(props: Props) {
  const { row, tools } = props;
  const { year } = tools;
  const item = row.items![0];
  const c = item.charges![0];
  const o = item.others?.[0];
  const bag = useAnswer(props, false);
  const { form, busy, send, asking, common } = bag;
  const [mine, theirs] = [accountName(year, c.account), o ? accountName(year, o.account) : ''];
  const ask = codeText('filed_twice', 'windows', { app: mine, other: theirs });

  if (!o) return <Frame props={props} ask={ask}><Paper charge={c} year={year} /><Alone props={props} /></Frame>;

  // What the core has been shown to carry out is kept, and nothing else. The bank's split of
  // another amount than the payment cannot be copied to it: it has to be made there by hand.
  const missing = !c.filed || !o.filed;
  const byHand = !!o.filed && o.filed.used === 'split' && total(o.filed.parts ?? []) !== Math.abs(cents(c.amount));

  function keep(own: boolean) {
    // The filing he keeps, where it stands, and the row that is to have it too.
    const [kept, on, target] = own ? [c.filed!, mine, o!] : [o!.filed!, theirs, c];
    void send({
      ...common(),
      what: PAIRS.keepWhat(filedLabel(year, kept), on),
      line: PAIRS.kept(filedLabel(year, kept), on, mine, theirs),
      send: (when) => {
        // The app's split cannot be copied to the bank's row: that row is sent back, so that it is no second filing.
        if (kept.used === 'split' && own) return ipc.file([target.id], { used: 'review' }, when);
        if (kept.used !== 'split') return ipc.file([target.id], usedOfFiled(kept), when);
        const parts = (kept.parts ?? []).map((p) => ({ ...usedOfFiled(p), amount: signedAmount(p.amount, target.amount) }));
        return ipc.split([target.id], { parts }, T.asFiledOn(on), when);
      },
    });
  }

  return (
    <Frame props={props} ask={ask}>
      <OtherParty charges={[c]} year={year} />
      <div className="papers">
        <Paper charge={c} year={year} line={T.howFiled(mine, filedWords(year, c.filed))} />
        <Paper charge={o} year={year} line={T.howFiled(theirs, filedWords(year, o.filed))} />
      </div>
      <p className="note">{differences(year, { ...c, filed: undefined }, { ...o, filed: undefined })}</p>
      <p>{PAIRS.twice(mine, filedWords(year, c.filed), theirs, filedWords(year, o.filed))}</p>
      {missing && <p>{PAIRS.missingFiling}</p>}
      {byHand && <p>{PAIRS.splitYourself(mine)}</p>}
      <Decides payments={1} rows={[c, o]} />
      <Outcome form={form} />
      {!asking && (
        <div className="buttons">
          {!missing && (
            <StoreButton of="keep app" className="button primary" disabled={busy} onClick={() => keep(true)}>
              {T.keep(filedLabel(year, c.filed), mine)}
            </StoreButton>
          )}
          {!missing && !byHand && (
            <StoreButton of="keep bank" className="button primary" disabled={busy} onClick={() => keep(false)}>
              {T.keep(filedLabel(year, o.filed), theirs)}
            </StoreButton>
          )}
          {byHand &&
            [c, o].map((row) => (
              <button key={row.id} type="button" className="button" onClick={() => tools.open(row.id)}>
                {PAIRS.seeRow(accountName(year, row.account))}
              </button>
            ))}
          <DecideLater tools={tools} />
        </div>
      )}
    </Frame>
  );
}

function FiledButMoved(props: Props) {
  const { row, tools } = props;
  const { year } = tools;
  const item = row.items![0];
  const c = item.charges![0];
  const o = item.others?.[0];
  const bag = useAnswer(props, false);
  const { form, busy, send, asking, common } = bag;
  const apart = useApart(bag);
  const app = o ? accountName(year, o.account) : '';
  // Money that came in is not "spent" and is not moved "to" the account it came from.
  const came = cents(c.amount) < 0;
  const ask = came ? PAIRS.movedInAsk(read(cents(c.amount)), filedWords(year, c.filed), app) : codeText('filed_but_moved', 'windows', { amount: read(cents(c.amount)), place: filedWords(year, c.filed), app });

  return (
    <Frame props={props} ask={ask}>
      <OtherParty charges={[c]} year={year} />
      {o ? (
        <>
          <div className="papers">
            <Paper charge={c} year={year} />
            <Paper charge={o} year={year} />
          </div>
          <p className="note">{differences(year, c, o)}</p>
          <Decides payments={1} rows={[c, o]} />
          <Outcome form={form} />
          {!asking && (
            <div className="buttons">
              <StoreButton
                of="moved"
                className="button primary"
                disabled={busy}
                onClick={() =>
                  void send({ ...common(), what: came ? PAIRS.movedInWhat(app) : PAIRS.movedWhat(app), line: came ? PAIRS.movedInHere(app) : PAIRS.movedHere(app), send: (on) => ipc.file([c.id], { used: 'transfer', to: [o.account] }, on) })
                }
              >
                {TEXT.filing.answers.filed_but_moved.moved}
              </StoreButton>
              <StoreButton of="another" className="button" disabled={busy} onClick={() => apart([[c.id, o.id]], PAIRS.separateWhat, PAIRS.separate)}>
                {TEXT.filing.answers.filed_but_moved.another}
              </StoreButton>
              <DecideLater tools={tools} />
            </div>
          )}
        </>
      ) : (
        <>
          <Paper charge={c} year={year} />
          <Alone props={props} />
        </>
      )}
    </Frame>
  );
}

function PayOrMoved(props: Props) {
  const { row, tools } = props;
  const { year } = tools;
  const books = useBooks();
  const item = row.items![0];
  // The question stands at the business account's rows; the row of his own account that is the
  // other side of each is in `charges` too, so that it is asked once, and in `others`.
  const others = item.others ?? [];
  const lines = (item.charges ?? []).filter((c) => !others.some((o) => o.id === c.id));
  const o = others[0];
  // The core puts each business row's partner right after it.
  const partnerOf = new Map(lines.flatMap((l) => { const at = (item.charges ?? []).findIndex((c) => c.id === l.id); const next = item.charges?.[at + 1]; return next && others.some((x) => x.id === next.id) ? [[l.id, next] as const] : []; }));
  const bag = useAnswer(props, false);
  const { form, busy, send, asking, typed, chose, type, pick, common } = bag;
  const [catForm, why, under] = [`category:${form}`, useId(), useId()];
  const ticked = lines.filter((l) => chose[`off ${l.id}`] !== '1');
  const use = chose.use ?? '';
  const how = usedOf(year, use, '');
  const received = moneyOf(ticked).total < 0;
  const reason = !ticked.length ? SHOP.tickOne : !how ? PAIRS.chooseCategory : '';
  useUnsaved(use === 'add' && !!typed.name);
  const n = SHOP.payments(ticked.length);
  const ask = codeText('pay_or_moved', 'windows');

  function addCategory(name: string, kind: CategoryKind) {
    let made = '';
    void send({
      form: catForm,
      what: SHOP.addCategoryOf(name),
      saved: async () => {
        const now = await ipc.year(books.year);
        return 'categories' in now && now.categories.some((c) => c.name === name);
      },
      effect: false,
      undo: false,
      line: T.newCategory(name, kind),
      buttons: () => [{ label: T.change, run: tools.settings }],
      after: () => {
        type('name', '');
        pick({ kind: '', ...(made ? { use: `cat:${made}` } : {}) });
      },
      send: async (on) => {
        const answer = await ipc.category(name, kind, on);
        if ('id' in answer) made = answer.id ?? '';
        return answer;
      },
    });
  }

  return (
    <Frame props={props} ask={ask}>
      <OtherParty charges={lines} year={year} />
      {o && lines[0] && <p className="note">{PAIRS.between(accountName(year, lines[0].account), accountName(year, o.account))}</p>}
      <ul className="payments-box" aria-label={WORDS.payments}>
        {lines.map((l) => (
          <li key={l.id}>
            <label className="choice">
              <input
                type="checkbox"
                checked={chose[`off ${l.id}`] !== '1'}
                aria-label={`${isoDate(l.date)}, ${read(cents(l.amount))}, ${accountName(year, l.account)}`}
                onChange={(e) => pick({ [`off ${l.id}`]: e.target.checked ? '' : '1' })}
              />
              {rowOf(year, l)}
            </label>
          </li>
        ))}
      </ul>
      {o ? (
        <>
          <h3>{PAIRS.otherSide}</h3>
          <div className="papers">
            {others.map((p) => (
              <Paper key={p.id} charge={p} year={year} />
            ))}
          </div>
          <Decides payments={ticked.length} rows={[...ticked, ...ticked.flatMap((l) => partnerOf.get(l.id) ?? [])]} />
          {chose.mode === 'pay' && (
            <>
              <div className="field">
                <label htmlFor={under}>{PAIRS.payUnder}</label>
                <select id={under} value={use} onChange={(e) => pick({ use: e.target.value || 'none' })}>
                  <option value="">{SHOP.chooseOne}</option>
                  {categories(year, received).map((c) => (
                    <option key={c.id} value={`cat:${c.id}`}>
                      {c.name}
                    </option>
                  ))}
                  <option value="add">{T.addCategory}</option>
                </select>
              </div>
              {use === 'add' && (
                <>
                  <NewCategory name={typed.name ?? ''} kind={chose.kind ?? ''} type={(text) => type('name', text)} pickKind={(kind) => pick({ kind })} busy={busy} add={addCategory} />
                  <Outcome form={catForm} />
                </>
              )}
              <StoreButton
                of={`pay ${use}`}
                className="button primary"
                disabled={busy || !!reason}
                aria-describedby={reason ? why : undefined}
                onClick={() => {
                  const filing = how!;
                  void send({
                    ...common(),
                    what: PAIRS.payFileWhat(n, filedWords(year, filing)),
                    line: (changed) => {
                      const done = figures(changed, books.year, [filing], ticked);
                      return T.filedUnder(done.count, done.amount, filedWords(year, filing));
                    },
                    send: (on) =>
                      ipc.file(
                        ticked.map((l) => l.id),
                        filing,
                        on,
                      ),
                  });
                }}
              >
                {T.fileN(ticked.length)}
              </StoreButton>
              {reason && (
                <p id={why} className="note">
                  {reason}
                </p>
              )}
            </>
          )}
          <Outcome form={form} />
          {!asking && (
            <div className="buttons">
              <button type="button" className="button primary" aria-expanded={chose.mode === 'pay'} onClick={() => pick({ mode: chose.mode === 'pay' ? '' : 'pay' })}>
                {TEXT.filing.answers.pay_or_moved.pay}
              </button>
              <StoreButton
                of="moved"
                className="button"
                disabled={busy || !ticked.length}
                onClick={() =>
                  void send({
                    ...common(),
                    what: PAIRS.payMovedWhat(n),
                    line: PAIRS.payMoved(n, ticked.length > 1),
                    send: (on) =>
                      ipc.file(
                        ticked.map((l) => l.id),
                        { used: 'transfer', to: [o.account] },
                        on,
                      ),
                  })
                }
              >
                {TEXT.filing.answers.pay_or_moved.moved}
              </StoreButton>
              <DecideLater tools={tools} />
            </div>
          )}
        </>
      ) : (
        <Alone props={props} />
      )}
    </Frame>
  );
}

function NotMine(props: Props) {
  const { row, tools } = props;
  const { year } = tools;
  const c = row.items![0].charges![0];
  const bag = useAnswer(props, false);
  const { form, busy, send, asking, chose, pick, common } = bag;
  const ask = codeText('not_mine', 'windows');
  const changing = chose.change === '1';

  return (
    <Frame props={props} ask={ask}>
      <OtherParty charges={[c]} year={year} />
      <Paper charge={c} year={year} />
      <Decides payments={1} rows={[c]} />
      {changing ? (
        <>
          <button type="button" className="link" onClick={() => pick({ change: '' })}>
            {PAIRS.backToQuestion}
          </button>
          <ChangeAccount account={c.account} done={() => pick({ change: '' })} />
        </>
      ) : (
        <>
          <Outcome form={form} />
          {!asking && (
            <div className="buttons">
              <StoreButton
                of="back"
                className="button primary"
                disabled={busy}
                onClick={() => void send({ ...common(), what: PAIRS.takeBackWhat, line: PAIRS.takenBack, send: (on) => ipc.file([c.id], { used: 'review' }, on) })}
              >
                {TEXT.filing.answers.not_mine.account}
              </StoreButton>
              <button type="button" className="button" onClick={() => pick({ change: '1' })}>
                {TEXT.filing.answers.not_mine.filing}
              </button>
              <DecideLater tools={tools} />
            </div>
          )}
        </>
      )}
    </Frame>
  );
}

function NotShown(props: Props) {
  const { row, tools } = props;
  const { year } = tools;
  const books = useBooks();
  const item = row.items![0];
  const c = item.charges![0];
  const [same, parts] = [item.others ?? [], item.parts ?? []];
  const account = item.account!;
  const bag = useAnswer(props, false);
  const { form, busy, send, asking, chose, pick, common } = bag;
  const join = useJoin(bag, c, year);
  const why = useId();
  const [app, there] = [accountName(year, c.account), accountName(year, account)];
  const use = chose.use ?? '';
  const how = usedOf(year, use, chose.to ?? '');
  const reason = how ? '' : SHOP.chooseFirst;
  const filing = (u: Used) => filedWords(year, { used: u.used, category: u.category });

  function put(u: Used, what: string, line: string | ((changed: Parameters<typeof figures>[0]) => string)) {
    void send({ ...common(), what, line, send: (on) => ipc.file([c.id], u, on) });
  }

  const rowsOf = (list: Shown[], label: string, part: boolean) =>
    list.map((o) => (
      <div key={o.id} className="candidate">
        <Paper charge={o} year={year} />
        <p className="note">{differences(year, c, o)}</p>
        <StoreButton of={`${part ? 'part' : 'row'} ${o.id}`} className="button primary" disabled={busy} aria-label={`${label}: ${rowOf(year, o)}`} onClick={() => join(o, part)}>
          {label}
        </StoreButton>
      </div>
    ));

  if (item.by_rule)
    return (
      <Frame props={props} ask={T.byRule(there)}>
        <OtherParty charges={[c]} year={year} />
        <Paper charge={c} year={year} />
        <Decides payments={1} rows={[c]} />
        <Use year={year} received={cents(c.amount) < 0} use={use} to={chose.to ?? ''} pick={pick} />
        <Outcome form={form} />
        {!asking && (
          <>
            <div className="buttons">
              <StoreButton
                of="file"
                className="button primary"
                disabled={busy || !!reason}
                aria-describedby={reason ? why : undefined}
                onClick={() =>
                  put(how!, SHOP.fileAs(T.fileN(1), filing(how!)), (changed) => {
                    const done = figures(changed, books.year, [how!], [c]);
                    return T.filedUnder(done.count, done.amount, filing(how!));
                  })
                }
              >
                {T.fileIt}
              </StoreButton>
              <StoreButton of="moved" className="button" disabled={busy} onClick={() => put({ used: 'transfer', to: [account] }, PAIRS.movedToWhat(there), PAIRS.movedToAccount(there))}>
                {T.moved}
              </StoreButton>
              <DecideLater tools={tools} />
            </div>
            {reason && (
              <p id={why} className="note">
                {reason}
              </p>
            )}
          </>
        )}
      </Frame>
    );

  return (
    <Frame props={props} ask={codeText('not_shown', 'windows', { app, account: there })}>
      <OtherParty charges={[c]} year={year} />
      <Paper charge={c} year={year} />
      {same.length + parts.length > 0 && <p className="note">{PAIRS.noneAtEnd}</p>}
      {same.length > 0 && (
        <>
          <h3>{T.sameAmount}</h3>
          <div className="papers">{rowsOf(same, TEXT.filing.answers.not_shown.row, false)}</div>
        </>
      )}
      {parts.length > 0 && (
        <>
          <h3>{T.partOfIt}</h3>
          <p className="note">{TEXT.filingHints.not_shown}</p>
          <div className="papers">{rowsOf(parts, TEXT.filing.answers.not_shown.balance, true)}</div>
        </>
      )}
      <Decides payments={1} rows={[c, ...same, ...parts]} />
      <Outcome form={form} />
      {!asking && (
        <div className="buttons">
          <StoreButton
            of="another"
            className="button"
            disabled={busy}
            onClick={() =>
              void send({
                ...common(),
                what: PAIRS.anotherWayWhat(there),
                line: PAIRS.anotherWay,
                send: (on) => ipc.paidFrom({ charge: c.id, only_this: true, to: [], not_from: [account] }, on),
              })
            }
          >
            {TEXT.filing.answers.not_shown.another_way}
          </StoreButton>
          <DecideLater tools={tools} />
        </div>
      )}
    </Frame>
  );
}
