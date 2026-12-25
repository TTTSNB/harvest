// The block "Help" of Settings: the two ways in. It stands apart from the blocks around it and does not wait for them.
import { useId } from 'react';
import { useReport } from './Report';
import { HW } from './words';

export function HelpBlock({ how }: { how: () => void }) {
  const id = useId();
  const report = useReport();
  return (
    <section className="panel help-block" aria-labelledby={id}>
      <div className="panel-head">
        <h2 id={id}>{HW.help.title}</h2>
      </div>
      <div className="panel-body">
        <p>{HW.help.lead}</p>
        <div className="buttons">
          <button type="button" className="button primary" onClick={() => report({ screen: 'settings' })}>
            {HW.help.report}
          </button>
          <button type="button" className="button" onClick={how}>
            {HW.help.how}
          </button>
        </div>
      </div>
    </section>
  );
}
