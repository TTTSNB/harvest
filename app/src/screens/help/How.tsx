// "How it works" (docs/specs/W3-help.md section 7): fixed words, `how.json`, which the app's own tests tie to the code.
import { useRef } from 'react';
import { TEXT } from '../../messages';
import { Heading } from '../../shell/Frame';
import how from './how.json';
import { Picture } from './Picture';
import { HW } from './words';
import './help.css';

export function How() {
  const heads = useRef(new Map<string, HTMLElement>());
  const go = (id: string) => {
    const head = heads.current.get(id);
    head?.scrollIntoView?.({ block: 'start' });
    head?.focus();
  };
  return (
    <div className="screen help">
      <div>
        <Heading>{TEXT.screens.help}</Heading>
        <p className="muted">{HW.how.lead}</p>
      </div>
      <nav className="how-index" aria-label={HW.how.questions}>
        <ul>
          {how.questions.map((q) => (
            <li key={q.id}>
              <button type="button" className="link" onClick={() => go(q.id)}>
                {q.question}
              </button>
            </li>
          ))}
        </ul>
      </nav>
      {how.questions.map((q) => (
        <section key={q.id} className="how-item" data-how={q.id} aria-labelledby={`how-${q.id}`}>
          <h2 id={`how-${q.id}`} tabIndex={-1} ref={(el) => void (el ? heads.current.set(q.id, el) : heads.current.delete(q.id))}>
            {q.question}
          </h2>
          {q.answer && <p>{q.answer}</p>}
          {q.id === 'files' && (
            <ol className="how-steps-list">
              {how.sorting.map((line) => (
                <li key={line.key}>{line.says}</li>
              ))}
            </ol>
          )}
          {q.id === 'online' && <Picture />}
        </section>
      ))}
    </div>
  );
}
