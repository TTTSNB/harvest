// What every screen of the first steps shares: the frame of the set-up, the steps at the side, and under the buttons
// the number he says on the phone beside "Report a problem" (docs/specs/W5-first-start.md section 3).
import { useEffect, useRef, type ReactNode } from 'react';
import type { System } from '../../ipc';
import { TEXT, say } from '../../messages';
import { Frame } from '../../shell/Frame';
import { HW } from '../help/words';
import { useReport } from '../help/Report';
import { FW } from './words';

/** The number and the link, always at the same place under the buttons. */
export function Phone({ number, screen }: { number: string; screen: string }) {
  const report = useReport();
  return (
    <div className="buttons">
      <p className="note">{FW.phone(number)}</p>
      <button type="button" className="link report-link" onClick={() => report({ screen })}>
        {HW.help.report}
      </button>
    </div>
  );
}

type Props = { system: System; number: string; title: string; step: 1 | 2 | 3; lead?: string; children: ReactNode };

export function Step({ system, number, title, step, lead, children }: Props) {
  // Focus goes to the heading when the number changes, and only then.
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), [number]);
  const entries = (
    <nav className="steps" aria-label={FW.steps}>
      <div className="steps-title">{FW.heading}</div>
      {FW.names.map((name, i) => (
        <div key={name} className="step-entry" aria-current={i + 1 === step ? 'step' : undefined}>
          <span className="step-mark">{i + 1}</span>
          <span className="step-name">{name}</span>
          <span className="step-state">{i + 1 < step ? FW.done : i + 1 === step ? FW.current : ''}</span>
        </div>
      ))}
      <p className="steps-where">{say(TEXT.setup.where, system)}</p>
    </nav>
  );
  return (
    <Frame season="spring" label={TEXT.setup.bar} aside={entries}>
      <div>
        <h1 ref={heading} tabIndex={-1}>
          {title}
        </h1>
        {lead && <p className="lead">{say(lead, system)}</p>}
      </div>
      {children}
      <Phone number={number} screen="setup" />
    </Frame>
  );
}
