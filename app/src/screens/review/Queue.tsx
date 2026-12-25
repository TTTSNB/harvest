// The table of questions (W3 sections 3.2 and 10): the app's order under a heading for each section.
// One stop for Tab; the arrows move, Enter opens.
import { useState, type KeyboardEvent } from 'react';
import { putOff, type Row } from '../../books';
import type { YearView } from '../../ipc';
import type { Later } from '../../keptIpc';
import { TEXT } from '../../messages';
import { chargesOf, filingName, idOf, moneyOf, nameOf, shortWhy } from './order';
import { SHOP, WORDS } from './words';

const PAGE = 10;

type Props = {
  rows: Row[];
  current: Row | undefined;
  later: Later[];
  year: YearView | null;
  open: (row: Row, focus: boolean) => void;
  /** Of the suggested shops only. */
  off: Set<string>;
  tick: (row: Row, on: boolean) => void;
  /** He chose or typed something for this shop. */
  chose: (row: Row) => boolean;
};

/** A shop's tick: all of its payments, none, or some. One he chose something for is not ticked here. */
function Tick({ row, off, tick, own }: { row: Row; off: Set<string>; tick: Props['tick']; own: boolean }) {
  const charges = chargesOf(row);
  const on = charges.filter((c) => !off.has(c.id)).length;
  const some = !own && on > 0 && on < charges.length;
  return (
    <>
      <input
        ref={(box) => {
          if (box) box.indeterminate = some;
        }}
        type="checkbox"
        tabIndex={-1}
        aria-label={TEXT.review.tick(nameOf(row), charges.length, moneyOf(charges).text)}
        checked={!own && on === charges.length}
        disabled={own}
        onClick={(e) => e.stopPropagation()}
        onChange={(e) => tick(row, e.target.checked)}
      />
      {some && <span className="partly">{TEXT.review.partly(on, charges.length)}</span>}
    </>
  );
}

export function Queue({ rows, current, later, year, open, off, tick, chose }: Props) {
  const [focused, setFocused] = useState('');
  const stop = rows.some((r) => idOf(r) === focused) ? focused : current ? idOf(current) : '';
  const sections = [...new Set(rows.map((r) => r.section))];

  function keys(event: KeyboardEvent<HTMLTableElement>) {
    const all = [...event.currentTarget.querySelectorAll<HTMLElement>('tr[data-row]')];
    const at = all.indexOf(event.target as HTMLElement);
    if (at < 0) return;
    const to = { ArrowUp: at - 1, ArrowDown: at + 1, PageUp: at - PAGE, PageDown: at + PAGE, Home: 0, End: all.length - 1 }[event.key];
    if (to !== undefined) all[Math.max(0, Math.min(all.length - 1, to))].focus();
    else if (event.key === 'Enter') open(rows[at], true);
    else if (event.key === ' ' && rows[at].section === 3) {
      if (!chose(rows[at])) tick(rows[at], rows[at].charges.some((c) => off.has(c)));
    }
    else return;
    event.preventDefault();
  }

  return (
    <table className="queue-table" role="grid" aria-label={WORDS.grid} onKeyDown={keys}>
      <thead>
        <tr>
          <th scope="col" className="col-tick">
            <span className="away">{WORDS.tick}</span>
          </th>
          <th scope="col" className="col-shop">{TEXT.review.columns.shop}</th>
          <th scope="col" className="col-n">{TEXT.review.columns.payments}</th>
          <th scope="col" className="col-amount">{TEXT.review.columns.amount}</th>
          <th scope="col" className="col-status">{WORDS.status}</th>
          <th scope="col" className="col-category">{TEXT.review.columns.category}</th>
          <th scope="col" className="col-why">{WORDS.why}</th>
        </tr>
      </thead>
      {sections.map((section) => (
        <tbody key={section}>
          <tr className="section">
            {/* Four columns are always there. The other three are hidden on a narrow screen, so they are not in the span:
                a span over a hidden column makes an empty one that takes its width from the shops. */}
            <th scope="rowgroup" colSpan={4}>
              {TEXT.review.sections[section - 1]}
            </th>
            <td className="col-n" />
            <td className="col-category" />
            <td className="col-why" />
          </tr>
          {rows
            .filter((r) => r.section === section)
            .map((row) => {
              const id = idOf(row);
              const charges = chargesOf(row);
              const s = row.group?.suggestion;
              const { since } = putOff(row, later);
              return (
                <tr
                  key={id}
                  data-row={id}
                  data-code={row.code}
                  tabIndex={id === stop ? 0 : -1}
                  aria-selected={id === (current && idOf(current))}
                  onFocus={() => setFocused(id)}
                  onClick={() => open(row, false)}
                >
                  <td>{row.section === 3 && <Tick row={row} off={off} tick={tick} own={chose(row)} />}</td>
                  <th scope="row">
                    {nameOf(row)}
                    {since > 0 && <span className="since">{TEXT.review.newSince(since)}</span>}
                    {row.section === 3 && chose(row) && <span className="since">{SHOP.started}</span>}
                  </th>
                  <td className="number">{row.code === 'whose_account' ? row.items!.length : charges.length || ''}</td>
                  <td className="number">{charges.length ? moneyOf(charges).text : ''}</td>
                  <td>
                    <span className={row.section === 3 ? 'badge good' : 'badge wants'}>{row.section === 3 ? WORDS.suggested : WORDS.needsYou}</span>
                  </td>
                  {/* Not beside a choice of his own: it would read as that. */}
                  <td>{!chose(row) && s && (s.kind === 'usual' || s.kind === 'once') ? filingName(year, s.used, s.category) : ''}</td>
                  <td className="why">{s ? shortWhy(year, s) : WORDS.titles[row.code]}</td>
                </tr>
              );
            })}
        </tbody>
      ))}
    </table>
  );
}
