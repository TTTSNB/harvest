// First run: print the recovery sheet, then type it back. The words live only in this component,
// so they leave the page with it.
import { useEffect, useState, type FormEvent } from 'react';
import type { Apply } from '../App';
import { useToday } from '../clock';
import * as ipc from '../ipc';
import type { Refusal, Setup as Code, System } from '../ipc';
import { TEXT, codeText, longDate, say } from '../messages';
import { Icon } from '../shell/Emblem';
import { Frame, Heading } from '../shell/Frame';
import { ReportLink } from './help/Report';
import { QUIET } from './quiet';
import { Restore } from './Restore';

const T = TEXT.setup;

type Props = { system: System; printed: boolean; onPrint: () => void; apply: Apply; lost: () => void };

export function Setup({ system, printed, onPrint, apply, lost }: Props) {
  const day = useToday();
  const [code, setCode] = useState<Code | null>(null);
  const [typing, setTyping] = useState(false);
  const [typed, setTyped] = useState('');
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const [busy, setBusy] = useState(false);
  // The code stays here meanwhile, so a sheet already printed stays good.
  const [restoring, setRestoring] = useState(false);

  useEffect(() => {
    let live = true;
    ipc.setupBegin().then((answer) => {
      if (!live) return;
      if (ipc.isSetup(answer)) setCode(answer);
      else apply(answer);
    }, lost);
    return () => {
      live = false;
    };
  }, [apply, lost]);

  const show = (typingNow: boolean) => {
    setRefusal(null);
    setTyping(typingNow);
  };
  const print = () => {
    onPrint();
    window.print();
  };
  const finish = (event: FormEvent) => {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    setRefusal(null);
    ipc.setupFinish(typed, printed).then((answer) => {
      setBusy(false);
      setRefusal(apply(answer));
    }, lost);
  };

  if (restoring) return <Restore system={system} apply={apply} lost={lost} back={() => setRestoring(false)} />;

  const steps = (
    <nav className="steps" aria-label={T.steps}>
      <div className="steps-title">{T.heading}</div>
      <div className="step-entry" aria-current="step">
        <span className="step-mark">1</span>
        <span className="step-name">{T.step}</span>
        <span className="step-state">{T.current}</span>
      </div>
      <p className="steps-where">{say(T.where, system)}</p>
    </nav>
  );

  return (
    <Frame season="spring" label={T.bar} aside={steps}>
      <div>
        <Heading>{T.title}</Heading>
        <p className="lead">{say(T.text, system)}</p>
      </div>
      {code && !typing && (
        <>
          <div className="sheet">
            <p className="sheet-title">{T.made(longDate(day))}</p>
            <ol className="words">
              {[0, 1, 2, 3].map((i) => (
                <li key={i}>
                  <span className="pair-number">{i + 1}</span>
                  {`${code.words[2 * i]} ${code.words[2 * i + 1]}`}
                </li>
              ))}
            </ol>
            <p className="sheet-number">{T.number(code.sheet)}</p>
            <p className="warning">{say(T.only, system)}</p>
            <p className="print-only">{say(T.keep, system)}</p>
          </div>
          <div>
            <button type="button" className="button" onClick={print}>
              <Icon name="print" />
              {T.print}
            </button>
          </div>
          <div className="actions">
            <button type="button" className="button" onClick={() => setRestoring(true)}>
              {TEXT.restore.have}
            </button>
            <button type="button" className="button primary push" onClick={() => show(true)}>
              {T.continue}
            </button>
          </div>
        </>
      )}
      {code && typing && (
        <form className="step-form" onSubmit={finish}>
          <div className="field">
            <label htmlFor="words">{printed ? T.typePair(code.ask) : T.typeAll}</label>
            <input id="words" type="text" {...QUIET} value={typed} onChange={(e) => setTyped(e.target.value)} />
          </div>
          <p className="error" role="alert">
            {refusal && codeText(refusal.code, system, { at: refusal.at })}
          </p>
          <div className="actions">
            <button type="button" className="button" onClick={() => show(false)}>
              {T.again}
            </button>
            <button type="submit" className="button primary push" disabled={busy}>
              {T.finish}
            </button>
          </div>
        </form>
      )}
      {refusal && code && typing && <ReportLink code={refusal.code} />}
    </Frame>
  );
}
