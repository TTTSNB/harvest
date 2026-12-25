// Filing the suggested shops together (W3 section 4.5): he sees each in the table, can leave any
// out, and one Undo takes the whole click back.
import { useRef } from 'react';
import { useBooks, type Row } from '../../books';
import { Outcome, StoreButton, useClick, useForm } from '../../Click';
import { cents, dollars, isoDate } from '../../format';
import * as ipc from '../../ipc';
import type { Used } from '../../ipc';
import { TEXT } from '../../messages';
import { ReportLink } from '../help/Report';
import { asked, figures } from './filed';
import { idOf, moneyOf, read } from './order';
import type { Tools } from './Pane';
import { SHOP } from './words';

const T = TEXT.review;
const FORM = 'accept';

/** `off`: the payments he unticked. `chose`: he chose or typed something for this shop. */
type Props = { rows: Row[]; off: Set<string>; chose: (row: Row) => boolean; tools: Tools };

/** A shop he chose something for is his to finish in its pane: it is not filed as suggested behind
    him. Of one where he only unticked payments, the others are filed (W3 section 4.5). */
export function Together({ rows, off, chose, tools }: Props) {
  const { year } = useBooks();
  const { busy, send } = useClick();
  const { asking, refused } = useForm(FORM);
  const button = useRef<HTMLButtonElement>(null);

  const groups = rows.map((row) => {
    const { suggestion: s, charges } = row.group!;
    const used: Used = s.used === 'business' ? { used: 'business', category: s.category } : { used: 'personal' };
    return { row, used, charges: chose(row) ? [] : charges.filter((c) => !off.has(c.id)) };
  });
  const ticked = groups.filter((g) => g.charges.length);
  const charges = ticked.flatMap((g) => g.charges);
  const ids = charges.map((c) => c.id);
  const left = rows.flatMap((r) => r.charges).length - ids.length;
  const money = moneyOf(charges);
  const amount = dollars(Math.abs(money.total));
  const label = ticked.length === rows.length ? T.fileAll(rows.length) : SHOP.fileSome(ticked.length);

  const inTheWay = rows.flatMap((r) => r.group!.charges).find((c) => c.id === refused?.charge);

  if (!rows.length && !asking && !refused) return null;

  function file() {
    void send({
      form: FORM,
      what: label,
      // Of a shop filed in part the question stays, and with it what he left out.
      keys: ticked.filter((g) => g.charges.length === g.row.charges.length).map((g) => ({ code: g.row.code, first: g.row.first })),
      stands: asked(ids),
      line: (changed) => {
        const done = figures(changed, year, ticked.map((g) => g.used), charges);
        return T.filedSuggested(done.count, ticked.length, done.amount, left);
      },
      // A question this click does not answer stays open.
      then: ticked.some((g) => idOf(g.row) === tools.current) ? tools.advance() : () => {},
      refused: (answer) => answer.charge && tools.show(answer.charge),
      buttons: () => (window.innerWidth <= 1150 ? [{ label: T.lastAnswers, run: tools.showAnswers }] : []),
      send: (on) => ipc.accept(ticked.map((g) => ({ charges: g.charges.map((c) => c.id), used: g.used })), on),
    });
  }

  return (
    <div className="together">
      {!asking && rows.length > 0 && (
        <>
          <p>{T.suggestedSum(ticked.length, ids.length, amount, money.net)}</p>
          <StoreButton ref={button} of={rows.map(idOf).join()} className="button primary" disabled={busy || !ids.length} onClick={file}>
            {label}
          </StoreButton>
          <p className="note">{SHOP.eachRow}</p>
        </>
      )}
      <Outcome form={FORM} back={button} refusals={false} />
      {refused && (
        <>
          <p className="error" role="alert">
            {refused.code === 'suggestion_changed' ? T.suggestionsChanged : refused.text}
            {inTheWay && ` ${SHOP.inTheWay(inTheWay.text ?? '', isoDate(inTheWay.date), read(cents(inTheWay.amount)))}`}
          </p>
          <ReportLink code={refused.code} />
        </>
      )}
    </div>
  );
}
