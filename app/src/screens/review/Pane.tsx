// What every pane has (W3 section 4.1): the heading that takes the focus, the payments, and the
// buttons that stand at the same place.
import type { ReactNode } from 'react';
import type { Row } from '../../books';
import { PaneHeading, StoreButton } from '../../Click';
import { cents, isoDate, periodText } from '../../format';
import type { Shown, YearView } from '../../ipc';
import { TEXT } from '../../messages';
import { accountName, chargesOf, idOf, moneyOf, nameOf, read } from './order';
import { WORDS } from './words';

/** What the screen does for a pane. */
export type Tools = {
  year: YearView | null;
  /** The id of the open row. */
  current: string;
  /** Put off now, and not come back with a new payment. */
  off: boolean;
  later: (on: boolean) => void;
  /** To be called before a click is sent: what it gives opens the question after this one. */
  advance: () => () => void;
  open: (charge: string) => void;
  settings: () => void;
  showAnswers: () => void;
  /** Opens the question that holds this payment. */
  show: (charge: string) => void;
};

/** "14 payments, Jan 3 to Dec 12, 2025, $612.40". */
export function summary(charges: Shown[]): string {
  const days = charges.map((c) => c.date).sort();
  const [from, to] = [days[0], days[days.length - 1]];
  const money = moneyOf(charges);
  return TEXT.review.summary(charges.length, from === to ? isoDate(from) : periodText([from, to]), money.amount, money.net);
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
  /** To the payment on its statement. */
  open: (charge: string) => void;
};

export function Payments({ charges, year, off, tick, locked, marked, open }: PaymentsProps) {
  return (
    <div className="payments-box">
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
          const money = read(cents(c.amount));
          const account = accountName(year, c.account);
          return (
            <tr key={c.id} className={c.id === marked ? 'marked' : undefined}>
              {tick && (
                <td>
                  <input
                    type="checkbox"
                    aria-label={`${isoDate(c.date)}, ${money}, ${account}`}
                    checked={!!locked || !off?.has(c.id)}
                    aria-disabled={locked ? true : undefined}
                    title={locked}
                    onChange={(e) => !locked && tick(c.id, e.target.checked)}
                  />
                </td>
              )}
              <td>
                <button type="button" className="link" aria-label={`${TEXT.review.seeStatement}: ${isoDate(c.date)}, ${money}`} onClick={() => open(c.id)}>
                  {isoDate(c.date)}
                </button>
              </td>
              <td>{account}</td>
              <td className="number">{money}</td>
            </tr>
          );
        })}
      </tbody>
    </table>
    </div>
  );
}

/** Always the last button of a pane, except for the accounts. */
export const DecideLater = ({ tools }: { tools: Tools }) => (
  <StoreButton of="later" className="button" onClick={() => tools.later(!tools.off)}>
    {tools.off ? WORDS.bringBack : TEXT.review.decideLater}
  </StoreButton>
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
        {charges.length > 0 && <Payments charges={charges} year={tools.year} open={tools.open} />}
        {row.code !== 'whose_account' && (
          <div className="buttons">
            <DecideLater tools={tools} />
          </div>
        )}
      </div>
    </>
  );
}
