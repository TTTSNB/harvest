// An export that is being made: a bar that never goes back, the step, and Stop. Each step is said once
// to a screen reader, and the papers at every tenth.
import { useEffect, useId, useRef, useState } from 'react';
import type { ExportStatus } from '../../exportIpc';
import { EXPORT_STEPS } from '../../messages';
import { XW } from './words';

type Step = keyof typeof EXPORT_STEPS;

/** What the bar says of a step; before the first one shows, that it is getting ready. */
const stepText = (status: ExportStatus | null): string => {
  const words: string = status ? (EXPORT_STEPS[status.step as Step] ?? '') : '';
  return (words || XW.starting).replace('{done}', String(status?.done)).replace('{of}', String(status?.of));
};

export function Running({ status, stop }: { status: ExportStatus | null; stop: () => void }) {
  const title = useId();
  const top = useRef(0);
  const [said, setSaid] = useState('');
  const spoken = useRef('');
  const step = status?.step;
  const going = step === 'workbook' || step === 'papers' || step === 'checking' || step === 'stopping';
  const text = stepText(going ? status : null);
  // The bar of this run: what it has shown, it keeps.
  const percent = step === 'checking' ? 100 : going && status!.of > 0 ? Math.round((status!.done / status!.of) * 100) : 0;
  top.current = Math.max(top.current, percent);
  // Said once: at each step, and at each tenth paper.
  const key = !going ? '' : step === 'papers' ? `papers ${Math.floor(status!.done / 10)}` : step;
  useEffect(() => {
    if (!key || key === spoken.current) return;
    spoken.current = key;
    setSaid(text);
  }, [key, text]);
  return (
    <section className="export-running" aria-labelledby={title}>
      <h2 id={title}>{XW.exporting}</h2>
      <div className="export-bar" role="progressbar" aria-label={XW.exporting} aria-valuemin={0} aria-valuemax={100} aria-valuenow={top.current} aria-valuetext={text}>
        <span style={{ width: `${top.current}%` }} />
      </div>
      <p className="export-step">{text}</p>
      <p className="export-said" role="status">
        {said}
      </p>
      <p className="note">{XW.goOn}</p>
      {going && (
        <div className="buttons">
          <button type="button" className="button" disabled={step === 'stopping'} onClick={stop}>
            {XW.stop}
          </button>
        </div>
      )}
    </section>
  );
}
