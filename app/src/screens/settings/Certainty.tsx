// "Filing by itself" (W3 section 8.2, D22): how sure HARVEST must be before it files by itself, and
// the line that it files nothing by itself yet. A choice is saved with Save and held to 5.1.
import { useEffect, useId, useRef } from 'react';
import { Outcome, StoreButton, useClick, useForm, useStored } from '../../Click';
import { TEXT } from '../../messages';
import type { Code } from '../../ipc';
import { useAsk } from '../../poll';
import { ReportLink } from '../help/Report';
import { useDraft } from '../review/draft';
import { certainty, setCertainty, type AtLeast, type Certainty as Setting } from '../../settingsIpc';
import { Block } from './Block';
import { SET } from './words';

const CHOICES: AtLeast[] = [90, 95, 99, 100];
const key = { code: 'certainty', first: 'now' };

export function Certainty() {
  // A look that fails is told, not left reading for ever.
  const [read, ask] = useAsk<Setting | { code: Code }>(() => certainty().catch(() => ({ code: 'fault' as Code })));
  const stored = useStored();
  useEffect(ask, [ask, stored]);
  const { busy, send } = useClick();
  const form = 'certainty';
  const { asking } = useForm(form);
  const { chose, pick } = useDraft(key);
  const [group, why] = [useId(), useId()];
  const head = useRef<HTMLHeadingElement>(null);

  const set = read && 'at_least' in read ? read : null;
  const failed = read && !set && 'code' in read && read.code !== 'updating';
  const picked = (chose.at ? Number(chose.at) : set?.at_least) as AtLeast | undefined;

  function save() {
    if (!set || !picked) return;
    const at = picked;
    void send({
      form,
      what: SET.certaintyWhat(at),
      keys: [key],
      saved: async () => {
        const now = await certainty();
        return 'at_least' in now && now.at_least === at;
      },
      effect: false,
      line: SET.certaintySaved(at, set.may_start),
      then: () => head.current?.focus(),
      send: (on) => setCertainty(at, on),
    });
  }

  return (
    <Block title={SET.certainty} note={SET.certaintyNote} head={head}>
      {!read && <p role="status">{SET.reading}</p>}
      {failed && (
        <div className="look-failed" role="alert">
          <p>{TEXT.click.lookFailed}</p>
          <button type="button" className="button small" onClick={ask}>
            {TEXT.tryAgain}
          </button>
        </div>
      )}
      {failed && <ReportLink />}
      {read && !set && !failed && <p role="status">{SET.reading}</p>}
      {set && (
        <>
          {!set.may_start && <p className="notice flush calm">{SET.notYet}</p>}
          <div role="radiogroup" aria-labelledby={group} className="certainty-choices">
            <p id={group} className="asks">
              {SET.question}
            </p>
            {CHOICES.map((value) => (
              <label key={value} className="choice">
                <input type="radio" name={group} checked={picked === value} onChange={() => pick({ at: value === set.at_least ? '' : String(value) })} />
                {SET.choices[value]}
              </label>
            ))}
          </div>
          {set.may_start && <p className="note">{SET.mayFile(set.at_least)}</p>}
          <Outcome form={form} />
          {!asking && (
            <div className="buttons">
              <StoreButton of={`certainty ${picked}`} className="button primary" disabled={busy || picked === set.at_least} aria-describedby={why} onClick={save}>
                {SET.save}
              </StoreButton>
            </div>
          )}
          <p id={why} className="note">
            {picked === set.at_least ? SET.unchanged : SET.notSaved(set.at_least === 100 ? 'Never' : `${set.at_least}%`)}
          </p>
        </>
      )}
    </Block>
  );
}
