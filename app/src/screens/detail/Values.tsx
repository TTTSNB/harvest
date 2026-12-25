// The values of one payment (W3 section 7.2), each with where it was read from, and the three things
// he can do with them: change, split, send back to Needs review.
import type { ReactNode } from 'react';
import { cents, dateOf, isoDate } from '../../format';
import type { DetailView } from '../../detailIpc';
import { TEXT } from '../../messages';
import { notesOf, stands } from '../transactions/explain';
import { Money } from '../transactions/Money';
import { accountName, plain, type Names, type Row } from '../transactions/rows';
import type { System } from '../../ipc';
import { DW } from './words';

/** Where the date or the amount came from: his own change, else the page of the statement. */
function sourceOf(view: DetailView, which: 'amount' | 'date'): string {
  const mine = view.history.find((h) => h.kind === which && h.holds);
  if (mine) return DW.changedByYou(mine.at !== undefined ? dateOf(mine.at) : null, mine.reason);
  if (which === 'date' && view.printed.date === null) return TEXT.detail.noDay;
  const file = view.files[0];
  const spot = which === 'amount' ? file?.amount_at : file?.date_at;
  // Under "Also on" the values still come from the first file, so it is named once there are more.
  if (spot && 'page' in spot) return view.files.length > 1 ? DW.fromPageOf(spot.page, file.name) : TEXT.detail.fromPage(spot.page);
  if (spot) return DW.atRow(spot.row);
  return DW.noPlaceValue;
}

type Props = {
  view: DetailView;
  row: Row;
  names: Names;
  system: System;
  busy: boolean;
  onChange: () => void;
  onSplit: () => void;
  onReview: () => void;
  onSettings: () => void;
  onPartner: (id: string) => void;
};

export function Values({ view, row, names, system, busy, onChange, onSplit, onReview, onSettings, onPartner }: Props) {
  const T = TEXT.detail;
  const step = view.pieces[0]?.step ?? 'nothing';
  const partner = view.pieces[0]?.partner;
  const decided = T.decided[step as keyof typeof T.decided];
  const changed = cents(view.amount) !== cents(view.printed.amount);
  const where = stands(row, names, system);
  const notes = notesOf(row, names, system);
  const field = (label: string, value: ReactNode, source?: string) => (
    <div>
      <dt>{label}</dt>
      <dd>
        {value}
        {source && <span className="source note">{source}</span>}
      </dd>
    </div>
  );
  return (
    <aside className="panel values" aria-label={DW.recorded}>
      <div className="panel-head">
        <h2>{DW.recorded}</h2>
      </div>
      <dl>
        {field(T.date, isoDate(view.date), sourceOf(view, 'date'))}
        {field(T.shop, row.shop)}
        {field(T.account, row.accountName)}
        {field(T.onStatement, <Money amount={view.printed.amount} />, changed ? undefined : sourceOf(view, 'amount'))}
        {changed && field(T.recorded, <Money amount={view.amount} />, sourceOf(view, 'amount'))}
        {field(T.category, row.category)}
        {field(T.counted, row.counted === null ? TEXT.transactions.notYet : <Money amount={plain(row.counted)} />)}
        <div>
          <dt>{T.filedBy}</dt>
          <dd>
            <span>{row.byText}</span>
            {decided && <span className="source note">{typeof decided === 'function' ? decided(accountName(names, partner?.account)) : decided}</span>}
            {(step === 'always' || step === 'route') && (
              <button type="button" className="link" onClick={onSettings}>
                {T.seeRule}
              </button>
            )}
            {step === 'account' && (
              <button type="button" className="link" onClick={onSettings}>
                {T.seeAccount}
              </button>
            )}
            {step === 'pair' && partner && (
              <button type="button" className="link" onClick={() => onPartner(partner.id)}>
                {T.seePartner}
              </button>
            )}
          </dd>
        </div>
      </dl>
      <div className="details-body">
        <h3>{TEXT.transactions.whereItStands}</h3>
        <ul className="stands">
          {where.map((s, i) => (
            <li key={i}>
              {s.text}
              {s.amount !== undefined && (
                <>
                  {' '}
                  <Money amount={s.amount} />
                </>
              )}
            </li>
          ))}
        </ul>
        {notes.length > 0 && (
          <ul className="stands" aria-label={TEXT.transactions.whereItStands}>
            {notes.map((text) => (
              <li key={text}>{text}</li>
            ))}
          </ul>
        )}
      </div>
      <div className="details-body">
        <div className="details-actions">
          <button type="button" className="button primary small" disabled={busy} onClick={onChange}>
            {T.change}
          </button>
          <button type="button" className="button small" disabled={busy} onClick={onSplit}>
            {view.pieces.length > 1 ? DW.changeSplit : T.split}
          </button>
          <button type="button" className="button small" disabled={busy} onClick={onReview}>
            {T.sendBack}
          </button>
        </div>
        <p className="note">{T.keptBeside}</p>
      </div>
    </aside>
  );
}
