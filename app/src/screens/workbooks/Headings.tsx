// "Your categories": one line for each heading of the workbooks, with what it means today.
import { useState } from 'react';
import { Outcome, StoreButton, useClick, useForm } from '../../Click';
import * as ipc from '../../ipc';
import type { HeadingLine } from '../../ipc';
import { useDraft } from '../review/draft';
import { Block, useLedger } from '../settings/Block';
import { LATER, NEW, NONE, OWN, meaningOf, proposedChoice, together } from './ask';
import { WB } from './words';

const KEY = { code: 'past:headings', first: '' };
const FORM = 'past-headings';

/** What was stored in this visit, so that it can be looked at and changed. */
export type Stored = { lines: HeadingLine[]; choices: Record<string, string> };

export function Headings({ lines: asked, stored, remember }: { lines: HeadingLine[]; stored: Stored | null; remember: (s: Stored | null) => void }) {
  const { busy, send } = useClick();
  const { asking } = useForm(FORM);
  const { chose, pick } = useDraft(KEY);
  const ledger = useLedger();
  const [opened, setOpened] = useState(false);

  const lines = asked.length ? asked : opened && stored ? stored.lines : [];
  const base = asked.length ? {} : (stored?.choices ?? {});
  const choiceOf = (l: HeadingLine) => chose[l.heading] ?? base[l.heading] ?? proposedChoice(l, lines);
  const sending = lines.filter((l) => meaningOf(choiceOf(l)) !== undefined && choiceOf(l) !== base[l.heading]);
  const names = ledger.data?.categories ?? [];
  const merges = together(lines, choiceOf);

  if (!lines.length) {
    return (
      <Block title={WB.headTitle} note={WB.headWhy}>
        <p>{WB.doneHeadings(Object.keys(stored?.choices ?? {}).length)}</p>
        <div className="buttons">
          <button
            type="button"
            className="button small"
            aria-expanded="false"
            onClick={() => {
              pick(stored!.choices);
              setOpened(true);
            }}
          >
            {WB.change}
          </button>
        </div>
      </Block>
    );
  }

  const store = () =>
    void send({
      form: FORM,
      what: WB.storeHeadingsWhat(sending.length),
      keys: [KEY],
      effect: false,
      line: WB.storedHeadings(sending.length),
      saved: async () => {
        const found = await ipc.past();
        return 'headings' in found && sending.every((l) => !found.headings.some((h) => h.heading === l.heading));
      },
      after: (undone) => {
        if (undone) return remember(null);
        remember({ lines, choices: { ...base, ...Object.fromEntries(sending.map((l) => [l.heading, choiceOf(l)])) } });
        setOpened(false);
      },
      send: () => ipc.setHeadings(sending.map((l) => ({ heading: l.heading, to: meaningOf(choiceOf(l))! }))),
    });

  return (
    <Block title={WB.headTitle} note={WB.headWhy}>
      <ul className="wb-list">
        {lines.map((l) => {
          const choice = choiceOf(l);
          const suggested = chose[l.heading] === undefined && choice !== '' && choice === proposedChoice(l, lines) && base[l.heading] === undefined;
          const category = choice.startsWith('category:') ? choice.slice(9) : null;
          const extra = choice.startsWith('new:') && choice !== NEW(l.name) ? choice : null;
          const field = `h-${l.heading}`;
          const others = merges.get(l.heading);
          return (
            <li key={l.heading} className="wb-line">
              <p className="wb-name" title={l.name}>
                {l.name}
              </p>
              <p className="note">{[WB.years(l.years), WB.payments(l.rows), l.shops.length ? WB.shops(l.shops) : ''].filter(Boolean).join(' · ')}</p>
              <div className="field">
                <label htmlFor={field}>{WB.means}</label>
                <div className="wb-pick">
                  <select id={field} aria-label={WB.meansOf(l.name)} disabled={busy} value={choice} onChange={(e) => pick({ [l.heading]: e.target.value })}>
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
                    <option value={LATER}>{WB.later}</option>
                </select>
                  {suggested && <span className="badge good wb-badge">{WB.proposed}</span>}
                </div>
              </div>
              {others && <p className="note">{WB.together(others)}</p>}
            </li>
          );
        })}
      </ul>
      {lines.some((l) => meaningOf(choiceOf(l)) === undefined) && <p className="note">{WB.needMeaning}</p>}
      <Outcome form={FORM} />
      {!asking && (
        <div className="buttons">
          <StoreButton of={`headings ${sending.length}`} className="button primary" disabled={busy || sending.length === 0} onClick={store}>
            {WB.storeHeadings(sending.length, lines.length)}
          </StoreButton>
        </div>
      )}
    </Block>
  );
}
