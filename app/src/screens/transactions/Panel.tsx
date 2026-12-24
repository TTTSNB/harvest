// What is known of one payment, beside the list (W3 section 6): where it stands, who filed it, the
// notes. In a narrow window it stands in the place of the list.
import { useEffect, useMemo, useRef } from 'react';
import { isoDate } from '../../format';
import type { System } from '../../ipc';
import { TEXT } from '../../messages';
import { notesOf, stands } from './explain';
import { Money } from './Money';
import { plain, type Names, type Row } from './rows';
import { WORDS } from './words';

type Props = {
  row: Row;
  names: Names;
  system: System;
  /** Grows each time Enter takes him here. */
  focus: number;
  /** The payment waits for an answer. */
  canReview: boolean;
  onBack: () => void;
  onEscape: () => void;
  onDetail: () => void;
  onReview: () => void;
  onPartner: (id: string) => void;
};

export function Panel({ row, names, system, focus, canReview, onBack, onEscape, onDetail, onReview, onPartner }: Props) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (focus > 0) heading.current?.focus();
  }, [focus]);
  const where = useMemo(() => stands(row, names, system), [row, names, system]);
  const notes = useMemo(() => notesOf(row, names, system), [row, names, system]);
  return (
    <aside
      className="panel details tx-panel"
      aria-label={WORDS.panel}
      onKeyDown={(e) => {
        if (e.key !== 'Escape') return;
        e.preventDefault();
        onEscape();
      }}
    >
      <div className="details-head">
        <div className="details-title">
          <h2 ref={heading} tabIndex={-1}>
            {row.shop}
          </h2>
          <strong>
            <Money amount={plain(row.amount)} />
          </strong>
        </div>
        <span className="note">{isoDate(row.date)}</span>
        <span className="note">{row.accountName}</span>
      </div>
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
              {s.partner && (
                <>
                  {' '}
                  <button type="button" className="link" onClick={() => onPartner(s.partner!)}>
                    {TEXT.detail.seePartner}
                  </button>
                </>
              )}
            </li>
          ))}
        </ul>
        {notes.length > 0 && (
          <>
            <h3>{WORDS.notes}</h3>
            <ul className="stands" aria-label={WORDS.notes}>
              {notes.map((text) => (
                <li key={text}>{text}</li>
              ))}
            </ul>
          </>
        )}
      </div>
      <dl>
        <div>
          <dt>{WORDS.filedBy}</dt>
          <dd>{row.byText}</dd>
        </div>
        <div>
          <dt>{TEXT.transactions.columns.counted}</dt>
          <dd>{row.counted === null ? TEXT.transactions.notYet : <Money amount={plain(row.counted)} />}</dd>
        </div>
      </dl>
      <div className="details-body">
        <div className="details-actions">
          <button type="button" className="button primary small" onClick={onDetail}>
            {TEXT.transactions.openDetail}
          </button>
          {canReview && (
            <button type="button" className="button small" onClick={onReview}>
              {TEXT.transactions.openReview}
            </button>
          )}
          <button type="button" className="button small" onClick={onBack}>
            {TEXT.review.backToList}
          </button>
        </div>
      </div>
    </aside>
  );
}
