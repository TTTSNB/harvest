// "Start over" and "Go back", the last block of Settings but Help (W3-help section 6). It only asks: the app makes the
// backup, writes a note and closes, and the next start does the rest. The dialogs say what is cleared and what stays in his own
// numbers, and the first asks for a word, so that it is not done by accident. Cancel has the focus when a dialog opens.
import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { moment } from '../../format';
import * as ipc from '../../ipc';
import type { AgainLook, Earlier, System } from '../../ipc';
import { Frame, Heading } from '../../shell/Frame';
import { ReportLink } from '../help/Report';
import { AGAIN, clears, failure, onlyOther } from './againWords';

type Asked = { kind: 'start' } | { kind: 'back'; earlier: Earlier };
const WORD = 'clear';

export function Again({ system }: { system: System }) {
  const [look, setLook] = useState<AgainLook | { code: string } | null>(null);
  const [asked, setAsked] = useState<Asked | null>(null);
  const [closing, setClosing] = useState(false);
  const back = useRef<HTMLElement | null>(null);
  const id = useId();

  const read = () => {
    ipc.againLook().then(setLook, () => setLook({ code: 'io' }));
  };
  useEffect(read, []);

  const open = (what: Asked) => {
    back.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setAsked(what);
  };
  const close = () => {
    setAsked(null);
    // Back to the button he pressed, if it is still there.
    requestAnimationFrame(() => back.current?.isConnected && back.current.focus());
  };
  const choose = () => {
    ipc.choosePlace('backup').then(read, read);
  };

  return (
    <section className="panel again-block" aria-labelledby={id}>
      <div className="panel-head">
        <h2 id={id}>{AGAIN.title}</h2>
      </div>
      <div className="panel-body">
        {!look ? (
          <p role="status">{AGAIN.reading}</p>
        ) : 'sorted' in look ? (
          <Ready look={look} open={open} choose={choose} />
        ) : (
          <div className="look-failed" role="alert">
            <p>{AGAIN.lookFailed}</p>
            <button type="button" className="button small" onClick={read}>
              {AGAIN.tryAgain}
            </button>
            <ReportLink code="io" />
          </div>
        )}
      </div>
      {asked && look && 'sorted' in look && <Dialog asked={asked} look={look} system={system} close={close} closing={() => setClosing(true)} />}
      {closing && <Closing />}
    </section>
  );
}

function Ready({ look, open, choose }: { look: AgainLook; open: (what: Asked) => void; choose: () => void }) {
  const nothing = look.sorted + look.rules + look.categories + look.accounts + look.other === 0;
  const noPlace = look.backup !== undefined;
  return (
    <>
      {noPlace ? (
        <>
          <p>{AGAIN.noPlace}</p>
          <div className="buttons">
            <button type="button" className="button primary" onClick={choose}>
              {AGAIN.choosePlace}
            </button>
          </div>
        </>
      ) : nothing ? (
        <p>{AGAIN.nothing}</p>
      ) : (
        <>
          <p>{AGAIN.block}</p>
          <div className="buttons">
            <button type="button" className="button" onClick={() => open({ kind: 'start' })}>
              {AGAIN.start}
            </button>
          </div>
        </>
      )}
      {look.earlier.length > 0 && (
        <>
          <p className="again-before">{AGAIN.before}</p>
          <ul className="again-earlier">
            {look.earlier.map((e) => (
              <li key={e.head}>
                <span>{AGAIN.asOf(moment(e.at))}</span>
                <button type="button" className="button small" disabled={noPlace} aria-label={AGAIN.goBackTo(moment(e.at))} onClick={() => open({ kind: 'back', earlier: e })}>
                  {AGAIN.goBack}
                </button>
              </li>
            ))}
          </ul>
        </>
      )}
    </>
  );
}

function Dialog({ asked, look, system, close, closing }: { asked: Asked; look: AgainLook; system: System; close: () => void; closing: () => void }) {
  const [word, setWord] = useState('');
  const [working, setWorking] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  const title = useId();
  const lead = useId();
  const T = asked.kind === 'start' ? AGAIN.startDialog : AGAIN.backDialog;
  const ok = asked.kind === 'back' || word.trim().toLowerCase() === WORD;

  useEffect(() => cancel.current?.focus(), []);

  const go = () => {
    setWorking(true);
    setFailed(null);
    const sent = asked.kind === 'start' ? ipc.againStart(word) : ipc.againBack(asked.earlier.head);
    sent.then(
      (said) => {
        if (said.code === 'started') closing();
        else {
          setWorking(false);
          setFailed(said.code);
        }
      },
      () => {
        setWorking(false);
        setFailed('again_failed');
      },
    );
  };
  const keys = (event: KeyboardEvent) => {
    if (event.key === 'Escape' && !working) {
      event.stopPropagation();
      close();
    }
    if (event.key !== 'Tab' || !box.current) return;
    const inside = [...box.current.querySelectorAll<HTMLElement>('button:not(:disabled), input')];
    const [first, last] = [inside[0], inside[inside.length - 1]];
    if (!first) return;
    if (event.shiftKey && (document.activeElement === first || document.activeElement === box.current)) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  };
  const said = failed ? failure(failed, system) : null;
  return (
    <div className="report-backdrop">
      <div ref={box} className="report again-dialog" role="dialog" aria-modal="true" aria-labelledby={title} aria-describedby={lead} tabIndex={-1} onKeyDown={keys}>
        <h2 id={title}>{T.title}</h2>
        <div id={lead} className="again-text">
          {asked.kind === 'start' ? <StartText look={look} /> : <p>{AGAIN.backDialog.text(moment(asked.earlier.at))}</p>}
        </div>
        {asked.kind === 'start' && (
          <label className="again-word">
            <span>{AGAIN.startDialog.word}</span>
            <input type="text" value={word} autoComplete="off" spellCheck={false} aria-label={AGAIN.startDialog.wordLabel} disabled={working} onChange={(e) => setWord(e.target.value)} />
          </label>
        )}
        {working && (
          <p className="note" role="status">
            {AGAIN.making}
          </p>
        )}
        {said && (
          <>
            <p className="error" role="alert">
              {said.text}
            </p>
            <ReportLink code={failed ?? undefined} />
          </>
        )}
        <div className="actions end report-actions">
          <button type="button" className="button primary" disabled={!ok || working} onClick={go}>
            {T.go}
          </button>
          <button type="button" ref={cancel} className="button" disabled={working} onClick={close}>
            {AGAIN.cancel}
          </button>
        </div>
      </div>
    </div>
  );
}

function StartText({ look }: { look: AgainLook }): ReactNode {
  const T = AGAIN.startDialog;
  const list = clears(look);
  return (
    <>
      <p>
        <strong>{T.clears}</strong> {onlyOther(look) ? T.clearsOther : list ? T.clearsAfter(list) : T.clearsNothing}
      </p>
      <p>
        <strong>{T.stays}</strong> {T.staysAfter(look.files)}
      </p>
      <p>{T.backup}</p>
      {look.taken_out > 0 && <p>{T.takenOut(look.taken_out)}</p>}
      {look.exported.length > 0 && <p>{T.exported(look.exported)}</p>}
      {look.missing > 0 && <p>{T.missing(look.missing)}</p>}
    </>
  );
}

/** Until the program has gone: nothing can be pressed. */
function Closing() {
  return (
    <div className="again-closing" role="alert">
      {/* report-exempt: it says no refusal; it says that HARVEST closes. */}
      <Frame season="winter">
        <div>
          <Heading>{AGAIN.closingTitle}</Heading>
          <p className="lead">{AGAIN.closing}</p>
        </div>
      </Frame>
    </div>
  );
}

/** The screen at a start, while the records are put in order and the app has not answered. */
export function PuttingInOrder() {
  return (
    <Frame season="winter">
      <div>
        <Heading>{AGAIN.waitingTitle}</Heading>
        <p className="lead" role="status">
          {AGAIN.waiting}
        </p>
      </div>
    </Frame>
  );
}
