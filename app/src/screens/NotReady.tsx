import { TEXT } from '../messages';
import { Heading } from '../shell/Frame';
import type { ScreenId } from '../shell/Rail';

/** A screen that is not built. Tax forms and Reports say what is true today and what happens to his
    papers meanwhile; any other says only that it is not ready. */
export function NotReady({ screen, go }: { screen: ScreenId; go?: (to: ScreenId) => void }) {
  const said = screen === 'taxForms' || screen === 'reports' ? TEXT.later[screen] : null;
  return (
    <div className="screen">
      <Heading>{TEXT.screens[screen]}</Heading>
      {said ? (
        <section className="panel later">
          <p>
            <strong>{said.lead}</strong>
          </p>
          {said.lines.map((line) => (
            <p key={line}>{line}</p>
          ))}
          {go && (
            <div className="buttons">
              <button type="button" className="button primary" onClick={() => go(said.to)}>
                {said.open}
              </button>
            </div>
          )}
        </section>
      ) : (
        <p className="muted">{TEXT.notReady}</p>
      )}
    </div>
  );
}
