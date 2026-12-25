// "Your categories": one line for each heading of the workbooks, with what it means today. Those he
// has to choose come first, then those HARVEST suggests, so that he can look down the second group and
// save once. What he has answered stands folded in one line, and can be changed.
import { useState } from 'react';
import { Outcome, StoreButton, useClick, useForm } from '../../Click';
import * as ipc from '../../ipc';
import type { HeadingLine } from '../../ipc';
import { useDraft } from '../review/draft';
import { Block, useLedger } from '../settings/Block';
import { LATER, NEW, NONE, OWN, meaningOf, proposedChoice, saidChoice, together, unanswered } from './ask';
import { WB } from './words';

const KEY = { code: 'past:headings', first: '' };
const FORM = 'past-headings';

export function Headings({ lines: all }: { lines: HeadingLine[] }) {
  const { busy, send } = useClick();
  const { asking } = useForm(FORM);
  const { chose, pick } = useDraft(KEY);
  const ledger = useLedger();
  const [open, setOpen] = useState(false);

  const asked = all.filter(unanswered);
  const done = all.filter((l) => !unanswered(l));
  const shown = open ? all : asked;
  const suggestion = (l: HeadingLine) => proposedChoice(l, all);
  const choiceOf = (l: HeadingLine) => chose[l.heading] ?? (unanswered(l) ? suggestion(l) : saidChoice(l));
  const sending = shown.filter((l) => meaningOf(choiceOf(l)) !== undefined && choiceOf(l) !== saidChoice(l));
  const names = ledger.data?.categories ?? [];
  const merges = together(shown, choiceOf);

  const choose = asked.filter((l) => suggestion(l) === '');
  const suggests = asked.filter((l) => suggestion(l) !== '');

  const store = () =>
    void send({
      form: FORM,
      what: WB.storeHeadingsWhat(sending.length),
      keys: [KEY],
      effect: false,
      line: WB.storedHeadings(sending.length),
      saved: async () => {
        const found = await ipc.past();
        return (
          'headings' in found &&
          sending.every((l) => {
            const now = found.headings.find((h) => h.heading === l.heading);
            return now?.said !== undefined && (choiceOf(l).startsWith('new:') || saidChoice(now) === choiceOf(l));
          })
        );
      },
      after: () => setOpen(false),
      send: () => ipc.setHeadings(sending.map((l) => ({ heading: l.heading, to: meaningOf(choiceOf(l))! }))),
    });

  function row(l: HeadingLine) {
    const choice = choiceOf(l);
    const proposal = suggestion(l);
    const suggested = unanswered(l) && chose[l.heading] === undefined && choice !== '' && choice === proposal;
    const category = choice.startsWith('category:') ? choice.slice(9) : null;
    const extra = choice.startsWith('new:') && choice !== NEW(l.name) ? choice : null;
    const others = merges.get(l.heading);
    const small = [l.years.length ? WB.years(l.years) : '', l.rows > 0 ? WB.payments(l.rows) : '', l.shops.length ? WB.shops(l.shops) : ''].filter(Boolean).join(' · ');
    return (
      <li key={l.heading} className="wb-line">
        <div className="wb-row">
          <div className="wb-what">
            <p className="wb-name" title={l.name}>
              {l.name}
            </p>
            <p className="note wb-small" title={small}>
              {small}
            </p>
            {others && <p className="note">{WB.together(others)}</p>}
          </div>
          <div className="wb-choice">
            <select aria-label={WB.meansOf(l.name)} disabled={busy} value={choice} onChange={(e) => pick({ [l.heading]: e.target.value })}>
              <option value="" disabled>
                {WB.choose}
              </option>
              {names
                .filter((c) => c.kind === 'expense' || c.id === category)
                .map((c) => (
                  <option key={c.id} value={OWN(c.id)}>
                    {c.name}
                  </option>
                ))}
              {category && !names.some((c) => c.id === category) && <option value={choice}>{WB.another}</option>}
              <option value={NEW(l.name)}>{WB.newCategory(l.name)}</option>
              {extra && <option value={extra}>{WB.newCategory(extra.slice(4))}</option>}
              <option value={NONE}>{WB.noCost}</option>
              {unanswered(l) && proposal !== '' && <option value={LATER}>{WB.later}</option>}
            </select>
            {suggested && <span className="badge good wb-badge">{WB.proposed}</span>}
          </div>
        </div>
      </li>
    );
  }

  const group = (title: string, lines: HeadingLine[]) =>
    lines.length > 0 && (
      <div role="group" aria-label={title} className="wb-group">
        <h3>{title}</h3>
        <ul className="wb-list">{lines.map(row)}</ul>
      </div>
    );

  return (
    <Block title={WB.headTitle} note={WB.headWhy}>
      {shown.length > 0 && (
        <div className="wb-columns" aria-hidden="true">
          <span>{WB.headingColumn}</span>
          <span>{WB.means}</span>
        </div>
      )}
      {group(WB.pleaseChoose, choose)}
      {group(WB.suggests, suggests)}
      {open && group(WB.answeredAre, done)}
      {shown.some((l) => meaningOf(choiceOf(l)) === undefined && unanswered(l)) && <p className="note">{WB.needMeaning}</p>}
      {done.length > 0 && (
        <div className="wb-folded">
          <p>{WB.answered(done.length)}</p>
          <button type="button" className="button small" aria-expanded={open} onClick={() => setOpen(!open)}>
            {open ? WB.fold : WB.change}
          </button>
        </div>
      )}
      <Outcome form={FORM} />
      {!asking && shown.length > 0 && (
        <div className="buttons">
          <StoreButton of={`headings ${sending.length}`} className="button primary" disabled={busy || sending.length === 0} onClick={store}>
            {WB.storeHeadings(sending.length, shown.length)}
          </StoreButton>
        </div>
      )}
    </Block>
  );
}
