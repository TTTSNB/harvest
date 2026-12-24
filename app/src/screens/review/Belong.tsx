// Payments that belong together (W3 section 4.2): which account an app paid from, the same payment
// on two papers, and money between his accounts. Nothing here sounds as if a payment were lost: a
// pair that is the same payment is counted once, one that is not stays as two. What an answer
// settles is told from what it changed, never from what was offered.
import { useId, useState } from 'react';
import { useBooks, type Row } from '../../books';
import { Outcome, PaneHeading, StoreButton } from '../../Click';
import { cents, isoDate } from '../../format';
import { longDate } from '../../messages';
import * as ipc from '../../ipc';
import type { Shown, YearView } from '../../ipc';
import { TEXT, codeText } from '../../messages';
import { BELONG } from './belongWords';
import { useUnsaved } from './draft';
import { accountName, read } from './order';
import { DecideLater, PaneHead, Payments } from './Pane';
import { Saying } from './Accounts';
import { idOf } from './order';
import { useAnswer, type Props } from './useAnswer';
import { SHOP, WORDS } from './words';

const T = TEXT.review;
/** He sees this many of the payments; the app asks about all of them. */
const SHOWN = 5;

const title = (row: Row) => <p className="asks">{WORDS.titles[row.code]}</p>;

/** "Which of yours paid?": one of his accounts for the whole app, or none of those shown. */
export function WhichSource(props: Props) {
  const { row, tools } = props;
  const { year } = tools;
  const item = row.items![0];
  const charges = item.charges ?? [];
  const { form, busy, send, asking, chose, pick, common } = useAnswer(props, true);
  const why = useId();
  const app = accountName(year, item.account!);
  const choices = (year?.accounts ?? []).filter((a) => a.id !== item.account);
  const to = chose.to ?? '';
  const reason = to ? '' : BELONG.chooseSource;
  const charge = charges[0]?.id ?? '';
  useUnsaved(!!to);

  function say(chosen: string) {
    const account = chosen === 'none' ? null : chosen;
    const name = account ? accountName(year, account) : '';
    void send({
      ...common(),
      what: account ? BELONG.sourceWhat(app, name) : BELONG.noSourceWhat(app),
      line: account ? BELONG.paidFrom(app, name) : BELONG.paidFromNone(app),
      send: (on) =>
        ipc.paidFrom({ charge, only_this: false, to: account ? [account] : [], not_from: account ? [] : choices.map((a) => a.id) }, on),
    });
  }

  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        {title(row)}
        <p>{codeText('which_source', 'windows', { app, ending: item.ending })}</p>
        <p className="note">{T.goesFor(charges.length, app)}</p>
        <Payments charges={charges.slice(0, SHOWN)} year={year} open={tools.open} />
        <div role="radiogroup" aria-label={BELONG.whichOfYours} className="account-choices">
          {choices.map((a) => (
            <label key={a.id} className="choice">
              <input type="radio" name={`source-${row.first}`} checked={to === a.id} onChange={() => pick({ to: a.id })} />
              {accountName(year, a.id)}
            </label>
          ))}
          <label className="choice">
            <input type="radio" name={`source-${row.first}`} checked={to === 'none'} onChange={() => pick({ to: 'none' })} />
            {BELONG.none}
          </label>
        </div>
        {to && (
          <>
            <Saying lines={[to === 'none' ? BELONG.sourceSayingNone(app) : BELONG.sourceSaying(app, accountName(year, to))]} />
            <p className="note">{BELONG.sourceDecides(app)}</p>
          </>
        )}
        <Outcome form={form} />
        {!asking && (
          <div className="buttons">
            <StoreButton of="source" className="button primary" disabled={busy || !!reason} aria-describedby={reason ? why : undefined} onClick={() => say(to)}>
              {T.save}
            </StoreButton>
            <DecideLater tools={tools} />
          </div>
        )}
        {reason && (
          <p id={why} className="note">
            {reason}
          </p>
        )}
      </div>
    </>
  );
}

/** One row of a paper, in words: "Mar 4, 2025, INVENTED SHOP, $12.50". */
const lineOf = (c: Shown) => [isoDate(c.date), c.text, read(cents(c.amount))].filter(Boolean).join(', ');

/** The same payment as two papers show it, side by side, each under the name of its account. */
function Papers({ pair, year }: { pair: Shown[]; year: YearView | null }) {
  return (
    <div className="papers">
      {pair.map((c) => (
        <div key={c.id} role="group" aria-label={accountName(year, c.account)} className="paper">
          <p className="paper-name">{accountName(year, c.account)}</p>
          <p>{isoDate(c.date)}</p>
          <p>{c.text}</p>
          <p className="number">{read(cents(c.amount))}</p>
        </div>
      ))}
    </div>
  );
}

/** "Are these payments you made with the app?": yes is `same_money` of the pair shown. */
export function AppName(props: Props) {
  const { row, tools } = props;
  const { year } = tools;
  const app = row.app!;
  const { form, busy, send, asking, common } = useAnswer(props, false);
  const [all, setAll] = useState(false);
  const [shown, list] = [app.pairs[0], app.pairs];
  const ids = (pair: Shown[]): [string, string] => [pair[0].id, pair[1].id];
  const [one, bank] = [accountName(year, app.app), accountName(year, app.account)];

  return (
    <>
      <div className="pane-head">
        <PaneHeading id={idOf(row)}>{WORDS.titles[row.code]}</PaneHeading>
        <p className="note">{BELONG.pairHead(shown[0].text ?? '', isoDate(shown[0].date), read(cents(shown[0].amount)))}</p>
      </div>
      <div className="pane-body">
        <p>{codeText('app_name', 'windows', { account: bank, carrier: app.carrier, app: one })}</p>
        <Papers pair={shown} year={year} />
        <p className="note">{app.frees > 0 ? T.matches(TEXT.upTo(app.frees)) : BELONG.onlyPair}</p>
        {list.length > 1 && (
          <details open={all} className="all-pairs">
            <summary
              onClick={(e) => {
                e.preventDefault();
                setAll(!all);
              }}
            >
              {BELONG.seeAll(list.length)}
            </summary>
            <ul>
              {list.map((pair) => (
                <li key={pair[0].id}>{BELONG.pairLine(...(pair.map((c) => `${accountName(year, c.account)}: ${lineOf(c)}`) as [string, string]))}</li>
              ))}
            </ul>
          </details>
        )}
        <Outcome form={form} />
        {!asking && (
          <div className="buttons">
            <StoreButton
              of="yes"
              className="button primary"
              disabled={busy}
              onClick={() => void send({ ...common(), together: true, what: BELONG.yesWhat, line: BELONG.yes, send: (on) => ipc.sameMoney(...ids(shown), on) })}
            >
              {TEXT.filing.answers.app_name.yes}
            </StoreButton>
            <StoreButton
              of="no"
              className="button"
              disabled={busy}
              onClick={() => void send({ ...common(), what: BELONG.noWhat, line: BELONG.no, send: (on) => ipc.notSame([ids(shown)], on) })}
            >
              {TEXT.filing.answers.app_name.no}
            </StoreButton>
            {all && (
              <StoreButton
                of="none"
                className="button"
                disabled={busy}
                onClick={() =>
                  void send({ ...common(), what: BELONG.noneWhat(list.length), line: BELONG.noneSaid, send: (on) => ipc.notSame(list.map(ids), on) })
                }
              >
                {TEXT.filing.answers.app_name.none}
              </StoreButton>
            )}
            <DecideLater tools={tools} />
          </div>
        )}
      </div>
    </>
  );
}

/** "Do these payments pay another of your accounts?": yes is a rule, no names the open pairs. */
export function Route(props: Props) {
  const { row, tools } = props;
  const { year } = tools;
  const books = useBooks();
  const item = row.items![0];
  const charges = item.charges ?? [];
  const { form, busy, send, asking, chose, pick, common } = useAnswer(props, true);
  const why = useId();
  const [another, what] = [useId(), useId()];
  const offered = item.accounts ?? [];
  const here = accountName(year, item.account!);
  const text = charges[0]?.text ?? '';
  const off = (id: string) => chose[`off ${id}`] === '1';
  const extra = chose.another ?? '';
  const to = [...offered.filter((id) => !off(id)), ...(extra ? [extra] : [])];
  const named = to.map((id) => accountName(year, id));
  const pairs = (item.pairs ?? []).map((p): [string, string] => [p[0].id, p[1].id]);
  useUnsaved(Object.values(chose).some(Boolean));
  const reason = to.length ? '' : BELONG.noAccount;
  const several = offered.length > 1;
  const from = longDate({ year: books.year, month: 1, day: 1 });
  const free = (year?.accounts ?? []).filter((a) => a.id !== item.account && !offered.includes(a.id));

  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        {title(row)}
        <p id={what}>{several ? `${BELONG.routeOn(here, text)} ${T.whichOfThese}` : codeText('route', 'windows', { account: here, text, other: accountName(year, offered[0]) })}</p>
        <Payments charges={charges.slice(0, SHOWN)} year={year} open={tools.open} />
        {several && (
          <div className="account-choices" role="group" aria-labelledby={what}>
            {offered.map((id) => (
              <label key={id} className="choice">
                <input type="checkbox" checked={!off(id)} onChange={(e) => pick({ [`off ${id}`]: e.target.checked ? '' : '1' })} />
                {accountName(year, id)}
              </label>
            ))}
            <div className="field">
              <label htmlFor={another}>{T.anotherAccount}</label>
              <select id={another} value={extra} onChange={(e) => pick({ another: e.target.value })}>
                <option value="">{SHOP.chooseOne}</option>
                {free.map((a) => (
                  <option key={a.id} value={a.id}>
                    {accountName(year, a.id)}
                  </option>
                ))}
              </select>
            </div>
          </div>
        )}
        {to.length > 0 && <p className="effect">{BELONG.rule(from, text, here, named)}</p>}
        <Outcome form={form} />
        {!asking && (
          <div className="buttons">
            <StoreButton
              of={`always ${to.join()}`}
              className="button primary"
              disabled={busy || !!reason}
              aria-describedby={reason ? why : undefined}
              onClick={() =>
                void send({
                  ...common(),
                  what: BELONG.alwaysWhat(text, named),
                  line: BELONG.always(from, text, here, named),
                  send: (on) => ipc.always(charges[0].id, { used: 'transfer', to }, on),
                })
              }
            >
              {TEXT.filing.answers.route.yes}
            </StoreButton>
            {pairs.length > 0 && (
              <StoreButton
                of="no"
                className="button"
                disabled={busy}
                onClick={() =>
                  void send({
                    ...common(),
                    what: BELONG.noRouteWhat(offered.map((id) => accountName(year, id))),
                    line: BELONG.notTo(offered.map((id) => accountName(year, id))),
                    send: (on) => ipc.notSame(pairs, on),
                  })
                }
              >
                {TEXT.filing.answers.route.none}
              </StoreButton>
            )}
            <DecideLater tools={tools} />
          </div>
        )}
        {reason && (
          <p id={why} className="note">
            {reason}
          </p>
        )}
      </div>
    </>
  );
}
