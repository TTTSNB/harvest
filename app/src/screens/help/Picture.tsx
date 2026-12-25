// The one picture of "How it works" (docs/specs/W3-help.md section 8): three steps side by side, below each other at 200%
// text. It is drawn as elements with classes, since the content policy forbids inline style, and has a text of its own.
import { HW } from './words';

const P = HW.picture;

export function Picture() {
  return (
    <figure className="how-picture" role="img" aria-label={P.label(P.check, P.filed, P.asks)}>
      <div className="how-steps" aria-hidden="true">
        <div className="how-step">
          <h3>{P.steps[0]}</h3>
          <div className="how-paper">
            <div className="how-paper-head">{P.statement}</div>
            {P.lines.map(([day, shop, amount]) => (
              <div key={shop} className="how-line">
                <span>{day}</span>
                <span className="how-shop">{shop}</span>
                <span className="how-amount">{amount}</span>
              </div>
            ))}
            <div className="how-more">{P.more}</div>
          </div>
        </div>
        <div className="how-step">
          <h3>{P.steps[1]}</h3>
          <div className="how-check">
            <p className="how-sum">{P.check}</p>
            <p className="how-good">{P.match}</p>
          </div>
        </div>
        <div className="how-step">
          <h3>{P.steps[2]}</h3>
          <div className="how-result how-done">
            <span className="how-mark">{'✓'}</span>
            <p>{P.filed}</p>
          </div>
          <div className="how-result how-ask">
            <span className="how-mark">{'?'}</span>
            <p>{P.asks}</p>
          </div>
        </div>
      </div>
    </figure>
  );
}
