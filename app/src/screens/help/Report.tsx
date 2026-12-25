// "Report a problem" (docs/specs/W3-help.md section 3): one dialog and one small link, shared by every place that draws a
// refusal. The dialog asks the app for the first text of the email; what stands in its field is what is sent. The page is
// only told which screen he is on and which code was shown: nothing he typed ever goes with the call.
import { createContext, useCallback, useContext, useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import * as ipc from '../../ipc';
import type { System } from '../../ipc';
import { say } from '../../messages';
import { HW } from './words';
import './help.css';

/** What the app is told: only looked up in its own lists. */
export type About = { screen: string; code?: string };

const Open = createContext<((about: About) => void) | null>(null);
/** The screen he is on, for the link that does not name one. */
const Where = createContext('overview');
export const Here = Where.Provider;

export function useReport() {
  const open = useContext(Open);
  if (!open) throw new Error('no ReportProvider around this screen');
  return open;
}

/** The small link that stands after a refusal, never as its first button. */
export function ReportLink({ code, screen }: { code?: string; screen?: string }) {
  // Without the dialog around it (a part drawn alone in a test) there is nothing to open.
  const open = useContext(Open);
  const here = useContext(Where);
  if (!open) return null;
  return (
    <button type="button" className="link report-link" onClick={() => open({ screen: screen ?? here, code })}>
      {HW.link}
    </button>
  );
}

export function ReportProvider({ system, children }: { system: System; children: ReactNode }) {
  const [shown, setShown] = useState<{ about: About; at: number } | null>(null);
  const count = useRef(0);
  const back = useRef<HTMLElement | null>(null);
  const open = useCallback((about: About) => {
    back.current = document.activeElement instanceof HTMLElement ? document.activeElement : null;
    setShown({ about, at: ++count.current });
  }, []);
  const close = useCallback(() => setShown(null), []);
  // Back to the link he pressed, if it is still there.
  useEffect(() => {
    if (shown || !back.current) return;
    if (back.current.isConnected) back.current.focus();
    back.current = null;
  }, [shown]);
  return (
    <Open.Provider value={open}>
      {children}
      {shown && <Dialog key={shown.at} about={shown.about} system={system} close={close} />}
    </Open.Provider>
  );
}

type Note = 'opened' | 'report_no_program' | 'report_long' | 'copied' | 'selected';

function Dialog({ about, system, close }: { about: About; system: System; close: () => void }) {
  const [got, setGot] = useState<ipc.ReportText | null>(null);
  const [failed, setFailed] = useState(false);
  const [text, setText] = useState('');
  const [note, setNote] = useState<Note | null>(null);
  const box = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const title = useId();
  const lead = useId();

  // Asked once, also when the page runs its effects twice: the answer is for this dialog only.
  const asked = useRef(false);
  useEffect(() => {
    if (asked.current) return;
    asked.current = true;
    ipc.reportText(about).then(
      (answer) => {
        setGot(answer);
        setText(answer.text);
      },
      () => setFailed(true),
    );
  }, [about]);
  // The text is there: the cursor stands below "What happened:".
  useEffect(() => {
    if (!got || !field.current) return;
    field.current.focus();
    const at = got.text.indexOf('\n') + 1;
    field.current.setSelectionRange(at, at);
  }, [got]);
  useEffect(() => {
    if (!got && !failed) box.current?.focus();
  }, [got, failed]);

  const address = got?.address ?? null;
  const open = () => {
    ipc.reportOpen(text).then(
      (answer) => setNote(answer.code ?? 'opened'),
      () => setNote('report_no_program'),
    );
  };
  const copy = () => {
    const select = () => {
      field.current?.focus();
      field.current?.select();
      setNote('selected');
    };
    if (!navigator.clipboard?.writeText) return select();
    navigator.clipboard.writeText(text).then(() => setNote('copied'), select);
  };
  const keys = (event: KeyboardEvent) => {
    if (event.key === 'Escape') {
      event.stopPropagation();
      close();
    }
    if (event.key !== 'Tab' || !box.current) return;
    // Focus stays inside while the dialog is open.
    const inside = [...box.current.querySelectorAll<HTMLElement>('button:not(:disabled), textarea')];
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
  const said =
    note === 'opened' ? HW.dialog.opened
    : note === 'report_no_program' ? say(HW.dialog.noProgram(address ?? ''), system)
    : note === 'report_long' ? HW.dialog.tooLong(address ?? '')
    : note === 'copied' ? HW.dialog.copied
    : note === 'selected' ? HW.dialog.press(system === 'macos')
    : '';
  return (
    <div className="report-backdrop">
      <div ref={box} className="report" role="dialog" aria-modal="true" aria-labelledby={title} aria-describedby={lead} tabIndex={-1} onKeyDown={keys}>
        <h2 id={title}>{HW.dialog.title}</h2>
        {failed ? (
          <p className="error" role="alert">
            {HW.dialog.failed}
          </p>
        ) : !got ? (
          <p id={lead} className="note" role="status">
            {HW.dialog.making}
          </p>
        ) : (
          <>
            <p id={lead}>{address ? HW.dialog.withAddress : HW.dialog.noAddress}</p>
            {address && (
              <dl className="report-head">
                <div>
                  <dt>{HW.dialog.to}</dt>
                  <dd>{address}</dd>
                </div>
                <div>
                  <dt>{HW.dialog.subject}</dt>
                  <dd>{got.subject}</dd>
                </div>
              </dl>
            )}
            <textarea ref={field} aria-label={HW.dialog.field} spellCheck={false} rows={11} value={text} onChange={(e) => setText(e.target.value)} />
            <p className="note">{HW.dialog.caution}</p>
            {address && <p className="note">{HW.dialog.ifNone(address)}</p>}
          </>
        )}
        <p className="report-said" role="status">
          {said}
        </p>
        <div className="actions end report-actions">
          {got && address && (
            <button type="button" className="button primary" onClick={open}>
              {HW.dialog.open}
            </button>
          )}
          {got && (
            <button type="button" className={address ? 'button' : 'button primary'} onClick={copy}>
              {HW.dialog.copy}
            </button>
          )}
          <button type="button" className="button" onClick={close}>
            {HW.dialog.close}
          </button>
        </div>
      </div>
    </div>
  );
}
