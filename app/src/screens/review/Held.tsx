// A payment the app holds (W3 section 4.2, `held`): why, in words, for each reason there is, also
// for one this page does not know, and what he can do about it. Two files that disagree are settled
// by the amount he says is right; a split that no longer fits is split again; anything else is
// looked at on its statement, and HARVEST asks again with each new statement.
import { useEffect, useId, useState } from 'react';
import { Outcome, StoreButton } from '../../Click';
import { correct, detail, type DetailView } from '../../detailIpc';
import { cents, money } from '../../format';
import type { Code } from '../../ipc';
import { CODES, TEXT } from '../../messages';
import { ReportLink } from '../help/Report';
import { useUnsaved } from './draft';
import { FileOne } from './One';
import { accountName, read } from './order';
import { OtherParty } from './OtherParty';
import { PAIRS } from './pairsWords';
import { DecideLater, PaneHead } from './Pane';
import { Decides, Paper, signedAmount } from './Papers';
import { useAnswer, type Props } from './useAnswer';
import { WORDS } from './words';

const T = TEXT.review;

export function Held(props: Props) {
  const why = props.row.items![0].why;
  if (why === 'sources_disagree') return <TwoAmounts {...props} />;
  // The choices of any payment to file by hand, and the split among them.
  if (why === 'split_differs') return <FileOne {...props} mode="no_name" says={T.splitAgain} />;
  return <Otherwise {...props} />;
}

/** What the files say of one payment: nothing until it is read, and a failed look says so. */
function useFiles(charge: string) {
  const [found, set] = useState<{ view?: DetailView; code?: Code } | null>(null);
  const [round, again] = useState(0);
  useEffect(() => {
    let here = true;
    set(null);
    detail(charge).then(
      (view) => here && set('code' in view ? { code: view.code } : { view }),
      () => here && set({ code: 'fault' }),
    );
    return () => {
      here = false;
    };
  }, [charge, round]);
  return { ...found, reading: found === null, again: () => again((n) => n + 1) };
}

function TwoAmounts(props: Props) {
  const { row, tools } = props;
  const { year } = tools;
  const c = row.items![0].charges![0];
  const { form, busy, send, asking, typed, chose, type, pick, common } = useAnswer(props, false);
  const files = useFiles(c.id);
  const [field, reasonField, why] = [useId(), useId(), useId()];
  useUnsaved(!!typed.amount || !!typed.reason);

  const text = (typed.amount ?? '').trim();
  const valid = /^\d+(\.\d{1,2})?$/.test(text) && cents(text) > 0;
  const amount = valid ? signedAmount(text, c.amount) : '';
  const printed = files.view?.printed.amount;
  const reason = (typed.reason ?? '').trim();
  const missing = !valid ? PAIRS.chooseAmount : !reason ? PAIRS.giveReason : '';

  const take = (amountOf: string, because: string, line: string) =>
    void send({ ...common(), what: PAIRS.rightAmountWhat(read(cents(amountOf))), line, send: (on) => correct(c.id, { amount: amountOf }, because, on) });

  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        <p className="asks">{WORDS.titles[row.code]}</p>
        <p>{T.twoAmounts}</p>
        <OtherParty charges={[c]} year={year} />
        <Paper charge={c} year={year} />
        <Decides payments={1} rows={[c]} />
        {files.reading && <p role="status">{PAIRS.reading}</p>}
        {files.code && <p className="error">{TEXT.click.lookFailed}</p>}
        {files.view && chose.mode === 'own' && (
          <>
            <label className="field" htmlFor={field}>
              <span>{PAIRS.amountField}</span>
              <input id={field} type="text" inputMode="decimal" value={typed.amount ?? ''} onChange={(e) => type('amount', e.target.value)} />
            </label>
            {valid && printed && cents(amount) !== cents(printed) && <p className="effect">{TEXT.detail.differs(money(printed), money(amount))}</p>}
            <label className="field" htmlFor={reasonField}>
              <span>{TEXT.detail.reason}</span>
              <input id={reasonField} type="text" value={typed.reason ?? ''} onChange={(e) => type('reason', e.target.value)} />
            </label>
            <StoreButton
              of="own amount"
              className="button primary"
              disabled={busy || !!missing}
              aria-describedby={missing ? why : undefined}
              onClick={() => take(amount, reason, PAIRS.rightAmountOwn(read(cents(amount))))}
            >
              {PAIRS.saveAmount}
            </StoreButton>
            {missing && (
              <p id={why} className="note">
                {missing}
              </p>
            )}
          </>
        )}
        <Outcome form={form} />
        {!asking && (
          <div className="buttons">
            {files.view?.files.map((f) => (
              <StoreButton
                key={f.document}
                of={`file ${f.document}`}
                className="button primary"
                disabled={busy}
                onClick={() => take(f.amount, T.takenFrom(f.name), PAIRS.rightAmountSaved(read(cents(f.amount)), f.name))}
              >
                {T.fromFile(read(cents(f.amount)), f.name)}
              </StoreButton>
            ))}
            {files.view && (
              <button type="button" className="button" aria-expanded={chose.mode === 'own'} onClick={() => pick({ mode: chose.mode === 'own' ? '' : 'own' })}>
                {T.anotherAmount}
              </button>
            )}
            {files.code && (
              <button type="button" className="button" onClick={files.again}>
                {TEXT.tryAgain}
              </button>
            )}
            <DecideLater tools={tools} />
          </div>
        )}
        {files.code && <ReportLink code={files.code} />}
      </div>
    </>
  );
}

/** Why it is held, as far as there are words; a reason that is a question of its own is not asked here:
    HARVEST says which answer it waits for, and where that question stands. */
function Otherwise({ row, tools }: Props) {
  const { year } = tools;
  const item = row.items![0];
  const c = item.charges![0];
  const known = item.why !== undefined && item.why in CODES;
  const words = !known ? PAIRS.cannotCount : item.why === 'which_source' ? PAIRS.firstSource(accountName(year, c.account)) : PAIRS.firstOther;
  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        <p className="asks">{WORDS.titles[row.code]}</p>
        <p>{words}</p>
        {!known && <p>{PAIRS.whatYouCanDo}</p>}
        <OtherParty charges={[c]} year={year} />
        <Paper charge={c} year={year} />
        <Decides payments={1} rows={[c]} />
        <div className="buttons">
          <button type="button" className="button primary" onClick={() => tools.open(c.id)}>
            {T.seeStatement}
          </button>
          <DecideLater tools={tools} />
        </div>
      </div>
    </>
  );
}
