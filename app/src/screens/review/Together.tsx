// Filing the suggested shops together (W3 section 4.5): he sees each in the table, can leave any
// out, and one Undo takes the whole click back.
import { useRef } from 'react';
import { useBooks, type Row } from '../../books';
import { Outcome, useClick, useForm } from '../../Click';
import { dollars, isoDate, shownAmount } from '../../format';
import * as ipc from '../../ipc';
import type { Used } from '../../ipc';
import { TEXT } from '../../messages';
import type { Ticks } from './draft';
import { asked, figures } from './filed';
import { moneyOf } from './order';
import type { Tools } from './Pane';
import { SHOP } from './words';

const T = TEXT.review;
const FORM = 'accept';

type Props = { rows: Row[]; ticks: Ticks; tools: Tools; done: () => void };

export function Together({ rows, ticks, tools, done }: Props) {
  const { year } = useBooks();
  const { busy, send } = useClick();
  const { asking, refused } = useForm(FORM);
  const button = useRef<HTMLButtonElement>(null);

  const groups = rows.map((row) => {
    const { suggestion: s, charges } = row.group!;
    const used: Used = s.used === 'business' ? { used: 'business', category: s.category } : { used: 'personal' };
    return { row, used, charges: charges.filter((c) => !ticks.off.has(c.id)) };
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
      keys: ticked.filter((g) => g.charges.length === g.row.charges.length).map((g) => ({ code: g.row.code, first: g.row.first })),
      stands: asked(ids),
      line: (changed) => {
        const done = figures(changed, year, ticked.map((g) => g.used), charges);
        return T.filedSuggested(done.count, ticked.length, done.amount, left);
      },
      then: tools.advance(),
      after: done,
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
          <button ref={button} type="button" className="button primary" disabled={busy || !ids.length} onClick={file}>
            {label}
          </button>
          <p className="note">{SHOP.eachRow}</p>
        </>
      )}
      <Outcome form={FORM} back={button} refusals={false} />
      {refused && (
        <p className="error" role="alert">
          {refused.code === 'suggestion_changed' ? T.suggestionsChanged : refused.text}
          {inTheWay && ` ${SHOP.inTheWay(inTheWay.text ?? '', isoDate(inTheWay.date), shownAmount(inTheWay.amount).spoken)}`}
        </p>
      )}
    </div>
  );
}
