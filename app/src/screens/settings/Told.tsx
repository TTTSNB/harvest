// "What you told HARVEST" (W3 section 8.2): his answers, each in one sentence with what stops
// holding if he takes it back. What one click stored stands together and is taken back together.
// Other years are asked about by `Click`, as for any answer.
import { useId, useMemo, useRef, useState } from 'react';
import { useBook } from '../../books';
import { Outcome, StoreButton, useClick, useForm, useStored } from '../../Click';
import * as ipc from '../../ipc';
import type { Said } from '../../ipc';
import { Block, LIMIT, Ready, useLedger } from './Block';
import { toldGroups, type Entry, type Group } from './said';
import { WB } from '../workbooks/words';
import { SET } from './words';

type Take = { focus: () => void };

/** The first ten of a list and, behind a button, the rest. `open` is kept by the caller. */
function Many({ entries, open, flip, label, take }: { entries: Entry[]; open: boolean; flip: () => void; label: string; take: Take }) {
  const shown = open ? entries : entries.slice(0, LIMIT);
  const list = useId();
  return (
    <>
      <ul id={list} className="told-list" aria-label={label}>
        {shown.map((entry) => (
          <Line key={entry.key} entry={entry} take={take} />
        ))}
      </ul>
      {entries.length > LIMIT && (
        <button type="button" className="link" aria-expanded={open} aria-controls={list} onClick={flip}>
          {open ? SET.showFewer : SET.showAll(entries.length)}
        </button>
      )}
    </>
  );
}

function Line({ entry, take }: { entry: Entry; take: Take }) {
  const { busy, send } = useClick();
  const stored = useStored();
  const form = `told:${entry.key}`;
  const { asking } = useForm(form);
  const [open, setOpen] = useState(false);
  const [all, setAll] = useState(false);
  const many = entry.ids.length > 1;
  const gone = (ids: string[]) => (said: Said[]) => ids.every((id) => !said.some((s) => s.answer === id));
  const back = (what: string, ids: string[]) =>
    void send({
      form,
      what: many ? SET.takeBackAllOf(what, ids.length) : SET.takeBackOf(what),
      holds: gone(ids),
      effect: false,
      // The core takes back the ones that still hold, so no number is promised.
      line: SET.takenBack(what),
      then: take.focus,
      send: (on) => ipc.takeBack(ids, on),
    });
  return (
    <li className="told-line">
      <p className="told-what">
        {entry.what}
        {entry.when && <span className="told-when"> {entry.when}</span>}
      </p>
      <p className="note">{SET.stopsLead + entry.stops}</p>
      <Outcome form={form} />
      {!asking && (
        <div className="buttons">
          {/* Every button is armed again after any stored click: the next line moves up under the pointer. */}
          <StoreButton
            of={`${entry.key}:${stored}`}
            className="button small"
            disabled={busy}
            aria-label={many ? SET.takeBackAllOf(entry.what, entry.ids.length) : SET.takeBackOf(entry.what)}
            onClick={() => back(entry.what, entry.ids)}
          >
            {many ? SET.takeBackAll(entry.ids.length) : SET.takeBack}
          </StoreButton>
          {many && (
            <button type="button" className="button small" aria-expanded={open} onClick={() => setOpen(!open)}>
              {open ? SET.hideEach : SET.seeEach(entry.ids.length)}
            </button>
          )}
        </div>
      )}
      {many && open && <Many entries={entry.inside!} open={all} flip={() => setAll(!all)} label={entry.what} take={take} />}
    </li>
  );
}

function Groups({ groups, take }: { groups: Group[]; take: Take }) {
  const [more, setMore] = useState<Record<string, boolean>>({});
  if (!groups.length) return <p>{SET.nothingTold}</p>;
  return (
    <>
      {groups.map((group) => (
        <section key={group.key} className="told-group" aria-labelledby={`told-${group.key}`}>
          <h3 id={`told-${group.key}`}>{SET.groups[group.key]}</h3>
          <Many entries={group.entries} open={!!more[group.key]} flip={() => setMore({ ...more, [group.key]: !more[group.key] })} label={SET.groups[group.key]} take={take} />
        </section>
      ))}
    </>
  );
}

export function Told({ workbooks }: { workbooks: () => void }) {
  const answers = useBook('answers');
  const year = useLedger();
  const head = useRef<HTMLHeadingElement>(null);
  const take: Take = { focus: () => head.current?.focus() };
  const groups = useMemo(() => (answers.data && year.data ? toldGroups(answers.data, year.data) : []), [answers.data, year.data]);
  return (
    <Block title={SET.told} note={SET.toldNote} head={head}>
      <div className="told-group">
        <p>{WB.toldBooks}</p>
        <div className="buttons">
          <button type="button" className="button small" onClick={workbooks}>
            {WB.look}
          </button>
        </div>
      </div>
      <Ready of={[answers, year]}>{() => <Groups groups={groups} take={take} />}</Ready>
    </Block>
  );
}
