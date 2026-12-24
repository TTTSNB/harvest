// What every pane has (W3 section 4.1): the heading that takes the focus, the payments, and the
// buttons that stand at the same place.
import type { ReactNode } from 'react';
import type { Row } from '../../books';
import { PaneHeading } from '../../Click';
import { isoDate, periodText, shownAmount } from '../../format';
import type { Shown, YearView } from '../../ipc';
import { TEXT } from '../../messages';
import { accountName, chargesOf, idOf, moneyOf, nameOf } from './order';
import { WORDS } from './words';

/** What the screen does for a pane. */
export type Tools = {
  year: YearView | null;
  /** Put off now, and not come back with a new payment. */
  off: boolean;
  later: (on: boolean) => void;
  /** To be called before a click is sent: what it gives opens the question after this one. */
  advance: () => () => void;
  open: (charge: string) => void;
  settings: () => void;
  showAnswers: () => void;
  /** He ticked or unticked something: new files wait. */
  touched: () => void;
  /** Opens the question that holds this payment. */
  show: (charge: string) => void;
};

/** "14 payments, Jan 3 to Dec 12, 2025, $612.40". */
export function summary(charges: Shown[]): string {
  const days = charges.map((c) => c.date).sort();
  const [from, to] = [days[0], days[days.length - 1]];
  const money = moneyOf(charges);
  const amount = money.total < 0 ? `${money.amount} ${TEXT.review.received}` : money.amount;
  return TEXT.review.summary(charges.length, from === to ? isoDate(from) : periodText([from, to]), amount, money.net);
}

export function PaneHead({ row, title = nameOf(row) }: { row: Row; title?: string }) {
  const charges = chargesOf(row);
  return (
    <div className="pane-head">
      <PaneHeading id={idOf(row)}>{title}</PaneHeading>
      {charges.length > 0 && <p className="note">{summary(charges)}</p>}
    </div>
  );
}

type PaymentsProps = {
  charges: Shown[];
  year: YearView | null;
  /** With ticks: which are off, and what a tick does. `locked`: why they cannot be changed. */
  off?: Set<string>;
  tick?: (charge: string, on: boolean) => void;
  locked?: string;
  /** The payment a refusal names. */
  marked?: string;
};

export function Payments({ charges, year, off, tick, locked, marked }: PaymentsProps) {
  return (
    <table className="payments">
      <caption className="away">{WORDS.payments}</caption>
      <thead>
        <tr>
          {tick && (
            <th scope="col" className="col-tick">
              <span className="away">{WORDS.tick}</span>
            </th>
          )}
          <th scope="col">{WORDS.columns.date}</th>
          <th scope="col">{WORDS.columns.account}</th>
          <th scope="col" className="number">{WORDS.columns.amount}</th>
        </tr>
      </thead>
      <tbody>
        {charges.map((c) => {
          const money = shownAmount(c.amount);
          const account = accountName(year, c.account);
          return (
            <tr key={c.id} className={c.id === marked ? 'marked' : undefined}>
              {tick && (
                <td>
                  <input
                    type="checkbox"
                    aria-label={`${isoDate(c.date)}, ${money.spoken}, ${account}`}
                    checked={!!locked || !off?.has(c.id)}
                    aria-disabled={locked ? true : undefined}
                    title={locked}
                    onChange={(e) => !locked && tick(c.id, e.target.checked)}
                  />
                </td>
              )}
              <td>{isoDate(c.date)}</td>
              <td>{account}</td>
              <td className="number">{`${money.text}${money.text.startsWith('+') ? ` ${TEXT.review.received}` : ''}`}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
  );
}

export const SeeStatement = ({ charges, tools }: { charges: Shown[]; tools: Tools }) =>
  charges.length ? (
    <button type="button" className="link" onClick={() => tools.open(charges[0].id)}>
      {TEXT.review.seeStatement}
    </button>
  ) : null;

/** Always the last button of a pane, except for the accounts. */
export const DecideLater = ({ tools }: { tools: Tools }) => (
  <button type="button" className="button" onClick={() => tools.later(!tools.off)}>
    {tools.off ? WORDS.bringBack : TEXT.review.decideLater}
  </button>
);

/** A question whose own pane is not built: what it is and which payments, and it can be put off. */
export function Unbuilt({ row, tools, children }: { row: Row; tools: Tools; children?: ReactNode }) {
  const charges = chargesOf(row);
  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        {nameOf(row) !== WORDS.titles[row.code] && <p>{WORDS.titles[row.code]}</p>}
        <p className="muted">{TEXT.notReady}</p>
        {children}
        {charges.length > 0 && <Payments charges={charges} year={tools.year} />}
        {row.code !== 'whose_account' && (
          <div className="buttons">
            <DecideLater tools={tools} />
          </div>
        )}
        <SeeStatement charges={charges} tools={tools} />
      </div>
    </>
  );
}
