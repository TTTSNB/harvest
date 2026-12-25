// Whether an export is going on, asked once a second while it is, wherever he is, and once at a
// start (a run may be going on). The app runs it; the page only reads how far it is.
import { useCallback, useEffect, useState } from 'react';
import { exportStatus, exportStop, type ExportDone, type ExportStatus } from '../../exportIpc';
import { useAsk } from '../../poll';

const ACTIVE = ['workbook', 'papers', 'checking', 'stopping'];

export type Run = {
  status: ExportStatus | null;
  /** A start was accepted and no step shows yet. */
  starting: boolean;
  /** Going on: a step shows. */
  active: boolean;
  /** An export that has finished and that he has not closed. */
  ready: ExportDone | null;
  /** The start was accepted. */
  begin: () => void;
  ask: () => void;
  stop: () => void;
  /** He has read that it is ready. */
  close: () => void;
};

/** Which export it is, to tell it from the one before. */
const keyOf = (done: ExportDone) => `${done.year}-${done.number}`;

export function useRun(): Run {
  const [status, ask, set] = useAsk(exportStatus);
  // What the status was when the start was accepted: a start is over once it has moved.
  const [before, setBefore] = useState<string | null>(null);
  const [closed, setClosed] = useState('');
  useEffect(ask, [ask]);

  const now = status ? JSON.stringify(status) : '';
  const active = !!status && ACTIVE.includes(status.step);
  const starting = before !== null && !active && now === before;
  useEffect(() => {
    if (!active && !starting) return;
    const tick = () => {
      if (document.visibilityState === 'visible') ask();
    };
    const timer = setInterval(tick, 1000);
    return () => clearInterval(timer);
  }, [active, starting, ask]);

  const result = status?.step === 'done' && status.result && 'workbook' in status.result ? status.result : null;
  return {
    status,
    starting,
    active,
    ready: result && keyOf(result) !== closed ? result : null,
    begin: useCallback(() => setBefore(now), [now]),
    ask,
    stop: useCallback(() => void exportStop().then(set, () => {}), [set]),
    close: useCallback(() => setClosed(result ? keyOf(result) : ''), [result]),
  };
}
