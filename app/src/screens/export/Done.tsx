// "Your export is ready": what is for his accountant is kept apart from what is for him to keep. The
// dialog holds the focus; Escape is Done; the page puts the focus back on the button.
import { useEffect, useId, useRef, useState, type KeyboardEvent } from 'react';
import { exportFolder, type ExportDone } from '../../exportIpc';
import { EXPORT_WORDS } from '../../messages';
import { ReportLink } from '../help/Report';
import { XW } from './words';

/** Where the files went, when this page began the export and knows: `service` names who copies the folder. */
type Props = { done: ExportDone; copied: { service?: string } | null; close: () => void; documents: () => void };

export function Done({ done, copied, close, documents }: Props) {
  const title = useId();
  const box = useRef<HTMLDivElement>(null);
  const [told, setTold] = useState('');
  useEffect(() => box.current?.querySelector<HTMLElement>('h3')?.focus(), []);

  function keys(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      close();
    }
    if (event.key !== 'Tab') return;
    const all = [...box.current!.querySelectorAll<HTMLElement>('button:not(:disabled)')];
    const end = event.shiftKey ? all[0] : all[all.length - 1];
    // From the heading, Shift+Tab goes to the last button, as from the first.
    if (document.activeElement !== end && !(event.shiftKey && document.activeElement?.tagName === 'H3')) return;
    event.preventDefault();
    all[event.shiftKey ? all.length - 1 : 0].focus();
  }

  const open = () => {
    setTold('');
    exportFolder(done.year, done.number).then(
      (answer) => answer.code && setTold(EXPORT_WORDS[answer.code] ?? EXPORT_WORDS.fault),
      () => setTold(EXPORT_WORDS.fault),
    );
  };
  const accountant = useId();
  const keep = useId();
  return (
    <div className="shade">
      <div ref={box} className="split export-done" role="dialog" aria-modal="true" aria-labelledby={title} onKeyDown={keys}>
        <h3 id={title} tabIndex={-1}>
          {XW.ready}
        </h3>
        {done.missing.length > 0 && <p className="notice flush">{XW.missing(done.missing)}</p>}
        <div role="group" aria-labelledby={accountant} className="export-file">
          <h4 id={accountant}>{XW.forAccountant}</h4>
          <p className="file-name">{done.workbook}</p>
        </div>
        <div role="group" aria-labelledby={keep} className="export-file">
          <h4 id={keep}>{XW.forYou}</h4>
          <p className="file-name">{done.packet}</p>
          <p className="note">{XW.holds(done.not_read)}</p>
          <p className="note">
            {XW.laterPacket} {XW.takeOut}
          </p>
        </div>
        {copied && <p>{copied.service ? XW.copiedBy(copied.service) : XW.stays}</p>}
        {done.open > 0 && <p>{XW.stillOpen(done.open)}</p>}
        {told && (
          <p className="error" role="alert">
            {told}
          </p>
        )}
        {/* The main button is first in the order and on the right. */}
        <div className="buttons end reverse">
          <button type="button" className="button primary" onClick={open}>
            {XW.openFolder}
          </button>
          {done.missing.length > 0 && (
            <button type="button" className="button" onClick={documents}>
              {XW.openDocuments}
            </button>
          )}
          <button type="button" className="button" onClick={close}>
            {XW.done}
          </button>
        </div>
        {told && <ReportLink />}
      </div>
    </div>
  );
}
