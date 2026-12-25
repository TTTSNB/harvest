// The stored key is gone or will not do: the sheet alone opens the records.
import { useEffect, useState, type FormEvent } from 'react';
import type { Apply } from '../App';
import * as ipc from '../ipc';
import type { AppState, Refusal } from '../ipc';
import { TEXT, codeText } from '../messages';
import { Frame, Heading } from '../shell/Frame';
import { ReportLink } from './help/Report';
import { QUIET } from './quiet';
import { UpdateBlock } from './Updates';

const T = TEXT.recover;

export function Recover({ state, apply, lost }: { state: AppState; apply: Apply; lost: () => void }) {
  const [typed, setTyped] = useState('');
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const [busy, setBusy] = useState(false);
  const started = typed !== '';
  useEffect(() => (started ? ipc.unsaved(T.title) : undefined), [started]);

  const send = (call: () => Promise<AppState | Refusal>) => {
    if (busy) return;
    setBusy(true);
    setRefusal(null);
    call().then((answer) => {
      setBusy(false);
      setRefusal(apply(answer));
    }, lost);
  };
  const open = (event: FormEvent) => {
    event.preventDefault();
    send(() => ipc.recover(typed));
  };

  // When the store merely did not answer, looking again comes first.
  const again = state.code === 'unavailable';
  const retry = (
    <button key="retry" type="button" className={again ? 'button primary' : 'button'} disabled={busy} onClick={() => send(ipc.retry)}>
      {TEXT.tryAgain}
    </button>
  );
  const submit = (
    <button key="open" type="submit" className={again ? 'button' : 'button primary'} disabled={busy}>
      {T.open}
    </button>
  );

  return (
    <Frame season="summer">
      <div>
        <Heading>{T.title}</Heading>
        {state.code && <p className="lead">{codeText(state.code, state.system)}</p>}
        <p className="look">{T.look(state.sheet ?? '')}</p>
      </div>
      <form className="step-form" onSubmit={open}>
        <div className="field">
          <label htmlFor="words">{T.field}</label>
          <input id="words" type="text" {...QUIET} value={typed} onChange={(e) => setTyped(e.target.value)} />
        </div>
        <p className="error" role="alert">
          {refusal && codeText(refusal.code, state.system, { at: refusal.at, sheet: state.sheet })}
        </p>
        <div className="actions end">{again ? [retry, submit] : [retry, submit].reverse()}</div>
      </form>
      {refusal && <ReportLink code={refusal.code} />}
      <UpdateBlock />
    </Frame>
  );
}
