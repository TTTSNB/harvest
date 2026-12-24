// What HARVEST suggests for a shop and why (W3 section 4.3), never so that it reads as done.
import type { Suggest, YearView } from '../../ipc';
import { TEXT } from '../../messages';
import { filingName } from './order';
import { SHOP } from './words';

const T = TEXT.review;

function why(year: YearView | null, s: Suggest): string {
  const filing = filingName(year, s.used, s.category);
  if (s.kind === 'usual') return T.usual(filing, s.times ?? 0);
  if (s.kind === 'once') return T.once(filing);
  if (s.kind === 'new') return T.newShop;
  return s.ways?.length ? T.mixed(...s.ways.map((w) => T.way(filingName(year, w.used, w.category), w.times))) : T.differs;
}

export function Suggested({ year, suggestion }: { year: YearView | null; suggestion: Suggest }) {
  const filing = suggestion.kind === 'usual' || suggestion.kind === 'once' ? filingName(year, suggestion.used, suggestion.category) : '';
  return (
    <div className="suggestion">
      {filing && (
        <p>
          <span className="badge good">{SHOP.suggested(filing)}</span>
        </p>
      )}
      <p>{why(year, suggestion)}</p>
      {filing && <p className="note">{SHOP.untilClick}</p>}
    </div>
  );
}
