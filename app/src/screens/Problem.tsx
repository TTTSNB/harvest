import { useState } from 'react';
import type { Apply } from '../App';
import * as ipc from '../ipc';
import type { AppState } from '../ipc';
import { TEXT, codeText } from '../messages';
import { Frame, Heading } from '../shell/Frame';

export function Problem({ state, apply, lost }: { state: AppState; apply: Apply; lost: () => void }) {
  const [busy, setBusy] = useState(false);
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
  return (
    <Frame season="winter">
      <div>
        <Heading>{TEXT.problem.title}</Heading>
        <p className="lead" role="alert">
          {codeText(state.code ?? 'io', state.system)}
        </p>
      </div>
      <div className="actions">
        <button type="button" className="button primary push" disabled={busy} onClick={retry}>
          {TEXT.tryAgain}
        </button>
      </div>
    </Frame>
  );
}
