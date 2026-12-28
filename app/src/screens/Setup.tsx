// First run: welcome, then print the recovery sheet twice and type a pair of it back (docs/specs/W5-first-start.md,
// steps 1 and 2). The words live only in this component, so they leave the page with it, and they are on the screen
// only while the sheet is shown to be printed or written down.
import { useEffect, useState, type FormEvent } from 'react';
import type { Apply } from '../App';
import { useToday } from '../clock';
import * as ipc from '../ipc';
import type { Refusal, Setup as Code, System } from '../ipc';
import { TEXT, codeText, longDate, say } from '../messages';
import { Icon } from '../shell/Emblem';
import { FW } from './first/words';
import { Step } from './first/Step';
import { ReportLink } from './help/Report';
import { QUIET } from './quiet';
import { Restore } from './Restore';

const T = TEXT.setup;

type Props = { system: System; printed: boolean; onPrint: () => void; apply: Apply; lost: () => void };
/** 1.1, 2.1, 2.2, 2.3 and 2.4. */
type Screen = 'welcome' | 'sheet' | 'look' | 'paper' | 'type';

export function Setup({ system, printed, onPrint, apply, lost }: Props) {
  const day = useToday();
  const [code, setCode] = useState<Code | null>(null);
  const [screen, setScreen] = useState<Screen>('welcome');
  const [typed, setTyped] = useState('');
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const [busy, setBusy] = useState(false);
  // The code stays here meanwhile, so a sheet already printed stays good.
  const [restoring, setRestoring] = useState(false);
  // "Print again" is pressed where the sheet is not: it is shown first, then printed.
  const [again, setAgain] = useState(false);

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

  const show = (next: Screen) => {
    setRefusal(null);
    setScreen(next);
  };
  const print = () => {
    onPrint();
    window.print();
  };
  // Where the sheet is on the screen, the print window ending leads on. Closing it without printing looks the same.
  const sheeted = screen === 'sheet' || screen === 'paper';
  useEffect(() => {
    if (!sheeted) return;
    const ended = () => {
      onPrint();
      show('look');
    };
    window.addEventListener('afterprint', ended);
    return () => window.removeEventListener('afterprint', ended);
  }, [sheeted, onPrint]);
  useEffect(() => {
    if (!again || screen !== 'sheet' || !code) return;
    setAgain(false);
    print();
  });
  const finish = (event: FormEvent) => {
    event.preventDefault();
    if (busy) return;
    setBusy(true);
    setRefusal(null);
    // Typed from paper, all eight words are asked for, whatever was printed before.
    ipc.setupFinish(typed, screen === 'look').then((answer) => {
      setBusy(false);
      setRefusal(apply(answer));
    }, lost);
  };

  if (restoring) return <Restore system={system} apply={apply} lost={lost} back={() => setRestoring(false)} />;

  const sheets = code && (
    <>
      {[1, 2].map((n) => (
        <div key={n} className={n === 1 ? 'sheet' : 'sheet sheet-copy'}>
          <p className="print-only">{FW.sheet.copy(n)}</p>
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
      ))}
    </>
  );
  const printButton = (label: string, primary: boolean) => (
    <button type="button" className={primary ? 'button primary' : 'button'} onClick={print}>
      <Icon name="print" />
      {label}
    </button>
  );
  const error = (
    <p className="error" role="alert">
      {refusal && codeText(refusal.code, system, { at: refusal.at })}
    </p>
  );
  // report-exempt above: the link stands below the form, after the buttons.

  if (screen === 'welcome') {
    const W = FW.welcome;
    return (
      <Step system={system} number={W.number} title={W.title} step={1} lead={W.text}>
        <div className="actions">
          <button type="button" className="button primary" onClick={() => show('sheet')}>
            {W.start}
          </button>
          <button type="button" className="button" aria-describedby="backup-note" onClick={() => setRestoring(true)}>
            {TEXT.restore.have}
          </button>
        </div>
        <p id="backup-note" className="note">
          {say(W.note, system)}
        </p>
      </Step>
    );
  }
  if (screen === 'sheet') {
    const S = FW.sheet;
    return (
      <Step system={system} number={S.number} title={S.title} step={2} lead={S.text}>
        {sheets}
        <div className="actions">
          {printButton(S.print, true)}
          <button type="button" className="button" onClick={() => show('paper')}>
            {S.noPrinter}
          </button>
          <button type="button" className="button push" onClick={() => show(printed ? 'look' : 'paper')}>
            {S.next}
          </button>
        </div>
        <p className="note">{say(S.note, system)}</p>
      </Step>
    );
  }
  if (screen === 'paper') {
    const P = FW.paper;
    return (
      <Step system={system} number={P.number} title={P.title} step={2} lead={P.text}>
        {sheets}
        <div className="actions">
          <button type="button" className="button primary" onClick={() => show('type')}>
            {P.written}
          </button>
          {printButton(P.print, false)}
        </div>
      </Step>
    );
  }
  if (screen === 'look') {
    const L = FW.look;
    return (
      <Step system={system} number={L.number} title={L.title} step={2} lead={L.text}>
        <form className="step-form" onSubmit={finish}>
          <div className="field">
            <label htmlFor="words">{code ? L.field(code.ask) : ''}</label>
            <input id="words" type="text" {...QUIET} value={typed} onChange={(e) => setTyped(e.target.value)} />
          </div>
          {error}
          <div className="actions">
            <button type="submit" className="button primary" disabled={busy}>
              {L.next}
            </button>
            <button
              type="button"
              className="button"
              onClick={() => {
                setAgain(true);
                show('sheet');
              }}
            >
              {L.again}
            </button>
            <button type="button" className="button" onClick={() => show('sheet')}>
              {L.show}
            </button>
          </div>
        </form>
        {refusal && <ReportLink code={refusal.code} />}
      </Step>
    );
  }
  const Y = FW.type;
  return (
    <Step system={system} number={Y.number} title={Y.title} step={2}>
      <form className="step-form" onSubmit={finish}>
        <div className="field">
          <label htmlFor="words">{Y.field}</label>
          <input id="words" type="text" {...QUIET} value={typed} onChange={(e) => setTyped(e.target.value)} />
        </div>
        {error}
        <div className="actions">
          <button type="submit" className="button primary" disabled={busy}>
            {Y.next}
          </button>
          <button type="button" className="button" onClick={() => show('paper')}>
            {Y.show}
          </button>
        </div>
      </form>
      {refusal && <ReportLink code={refusal.code} />}
    </Step>
  );
}
