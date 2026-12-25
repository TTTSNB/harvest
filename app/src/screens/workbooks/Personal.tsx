// "Costs on a personal card": payments his workbooks list as costs, on a card he said is only personal.
// The page is told only how many there are for each year; what a year would change is worked out when
// he opens it, which may take a moment.
import { useId, useRef, useState } from 'react';
import { Outcome, StoreButton, useClick, useForm, useWords } from '../../Click';
import * as ipc from '../../ipc';
import type { Again, AgainYear } from '../../ipc';
import { TEXT } from '../../messages';
import { ReportLink } from '../help/Report';
import { Block } from '../settings/Block';
import { WB } from './words';

export function Personal({ again, reread }: { again: Again[]; reread: () => void }) {
  return (
    <Block title={WB.cardTitle} note={WB.cardWhy}>
      <ul className="wb-list">
        {again.map((a) => (
          // Another count is another question: it starts again from the count.
          <Year key={`${a.year}:${a.count}`} again={a} reread={reread} />
        ))}
      </ul>
    </Block>
  );
}

type Opening = { how: 'closed' } | { how: 'working' } | { how: 'open'; year: AgainYear } | { how: 'gone' } | { how: 'failed' };

function Year({ again: a, reread }: { again: Again; reread: () => void }) {
  const { busy, send } = useClick();
  const words = useWords();
  const form = `past-card:${a.year}`;
  const { asking } = useForm(form);
  const what = useId();
  const [opening, setOpening] = useState<Opening>({ how: 'closed' });
  // A second click while it is being worked out does nothing.
  const going = useRef(false);

  async function open() {
    if (going.current) return;
    going.current = true;
    setOpening({ how: 'working' });
    try {
      const found = await ipc.pastYear(a.year).catch(() => ({ code: 'fault' }) as const);
      if (found === null) {
        setOpening({ how: 'gone' });
        reread();
      } else if ('code' in found) setOpening({ how: 'failed' });
      else setOpening({ how: 'open', year: found });
    } finally {
      going.current = false;
    }
  }

  const sentence = <p id={what}>{TEXT.workbooks.asked(a.count, a.year)}</p>;
  if (opening.how !== 'open')
    return (
      <li className="wb-line">
        {sentence}
        {opening.how === 'working' && (
          <p className="note" role="status">
            {WB.working(a.year)}
          </p>
        )}
        {opening.how === 'gone' && (
          <p className="note" role="status">
            {WB.gone(a.year)}
          </p>
        )}
        {opening.how === 'failed' && (
          <p className="error" role="alert">
            {TEXT.click.lookFailed}
          </p>
        )}
        {opening.how !== 'gone' && (
          <div className="buttons">
            <button type="button" className="button" disabled={opening.how === 'working'} aria-describedby={what} onClick={() => void open()}>
              {opening.how === 'failed' ? TEXT.tryAgain : WB.seeYear(a.year)}
            </button>
          </div>
        )}
        {opening.how === 'failed' && <ReportLink />}
      </li>
    );

  const { charges, changes, seen } = opening.year;
  const n = charges.length;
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
      send: (on) => ipc.sayAgain(a.year, charges, ask, ask ? (on.seen ?? seen) : undefined),
    });
  return (
    <li className="wb-line">
      {sentence}
      {changes.length ? changes.map((c, i) => <p key={i} className="note">{words(c, TEXT.click.will)}</p>) : <p className="note">{WB.noChange(a.year)}</p>}
      <Outcome form={form} />
      {!asking && (
        <div className="buttons">
          <StoreButton of={`put ${seen}`} className="button primary" disabled={busy} aria-describedby={what} onClick={() => say(true)}>
            {TEXT.workbooks.put}
          </StoreButton>
          <StoreButton of={`personal ${seen}`} className="button" disabled={busy} aria-describedby={what} onClick={() => say(false)}>
            {TEXT.workbooks.personal}
          </StoreButton>
        </div>
      )}
    </li>
  );
}
