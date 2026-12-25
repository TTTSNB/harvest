// "Costs on a personal card": payments his workbooks list as costs, on a card he said is only personal.
import { useId } from 'react';
import { Outcome, StoreButton, useClick, useForm, useWords } from '../../Click';
import * as ipc from '../../ipc';
import type { Again } from '../../ipc';
import { TEXT } from '../../messages';
import { Block } from '../settings/Block';
import { WB } from './words';

export function Personal({ again }: { again: Again[] }) {
  return (
    <Block title={WB.cardTitle} note={WB.cardWhy}>
      <ul className="wb-list">
        {again.map((a) => (
          <Year key={a.year} again={a} />
        ))}
      </ul>
    </Block>
  );
}

function Year({ again: a }: { again: Again }) {
  const { busy, send } = useClick();
  const words = useWords();
  const form = `past-card:${a.year}`;
  const { asking } = useForm(form);
  const what = useId();
  const n = a.charges.length;
  const saved = async () => {
    const found = await ipc.past();
    return 'again' in found && !found.again.some((x) => x.year === a.year);
  };
  const say = (ask: boolean) =>
    void send({
      form,
      what: ask ? WB.putWhat(n, a.year) : WB.personalWhat(n, a.year),
      effect: false,
      saved,
      line: ask ? WB.putLine(n, a.year) : WB.personalLine(n, a.year),
      rows: (answer) => (answer.changed ?? []).map((c) => words(c, TEXT.click.became)),
      send: (on) => ipc.sayAgain(a.year, a.charges, ask, ask ? (on.seen ?? a.seen) : undefined),
    });
  return (
    <li className="wb-line">
      <p id={what}>{TEXT.workbooks.asked(n, a.year)}</p>
      {a.changes.length ? a.changes.map((c, i) => <p key={i} className="note">{words(c, TEXT.click.will)}</p>) : <p className="note">{WB.noChange(a.year)}</p>}
      <Outcome form={form} />
      {!asking && (
        <div className="buttons">
          <StoreButton of={`put ${a.seen}`} className="button primary" disabled={busy} aria-describedby={what} onClick={() => say(true)}>
            {TEXT.workbooks.put}
          </StoreButton>
          <StoreButton of={`personal ${a.seen}`} className="button" disabled={busy} aria-describedby={what} onClick={() => say(false)}>
            {TEXT.workbooks.personal}
          </StoreButton>
        </div>
      )}
    </li>
  );
}
