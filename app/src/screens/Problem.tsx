import { useState } from 'react';
import type { Apply } from '../App';
import * as ipc from '../ipc';
import type { AppState } from '../ipc';
import { TEXT, codeText } from '../messages';
import { Frame, Heading } from '../shell/Frame';
import { useSlow } from './Opening';
import { ReportLink } from './help/Report';
import { Restore } from './Restore';
import { UpdateBlock } from './Updates';

/** Where the records cannot be opened and a backup may bring them back. */
const RESTORABLE = ['damaged', 'no_key_possible', 'records_gone'];

export function Problem({ state, apply, lost }: { state: AppState; apply: Apply; lost: () => void }) {
  const [busy, setBusy] = useState(false);
  const [restoring, setRestoring] = useState(false);
  const slow = useSlow(busy);
  const restorable = RESTORABLE.includes(state.code ?? '');
  const retry = () => {
    setBusy(true);
    ipc.retry().then((answer) => {
      setBusy(false);
      apply(answer);
    }, () => {
      // The same screen may stay, so the button has to work again.
      setBusy(false);
      lost();
    });
  };
  if (restoring && restorable) {
    // Taking the same state again looks once more when the words have left the page.
    const back = () => {
      setRestoring(false);
      apply(state);
    };
    return <Restore system={state.system} apply={apply} lost={lost} back={back} />;
  }
  return (
    <Frame season="winter">
      <div>
        <Heading>{TEXT.problem.title}</Heading>
        <p className="lead" role="alert">
          {codeText(state.code ?? 'io', state.system)}
        </p>
      </div>
      {/* Another copy is using the records: no update. */}
      {state.code !== 'busy' && <UpdateBlock first />}
      <div className="actions">
        {restorable && (
          <button type="button" className="button" onClick={() => setRestoring(true)}>
            {TEXT.restore.have}
          </button>
        )}
        {busy && slow && (
          <span className="note push" role="status">
            {TEXT.opening}
          </span>
        )}
        <button type="button" className={busy && slow ? 'button primary' : 'button primary push'} disabled={busy} onClick={retry}>
          {TEXT.tryAgain}
        </button>
      </div>
      <ReportLink code={state.code ?? 'io'} />
    </Frame>
  );
}
