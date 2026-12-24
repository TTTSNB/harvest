// Every place a figure will stand, saying that there is none yet. No invented name or number.
import type { ReactNode } from 'react';
import { useToday } from '../clock';
import { TEXT } from '../messages';
import { Icon } from '../shell/Emblem';
import { Heading } from '../shell/Frame';
import type { ScreenId } from '../shell/Rail';
import { UPDATE_TEXT } from '../updateMessages';

const T = TEXT.overview;

function Panel({ title, note, children }: { title: string; note?: string; children: ReactNode }) {
  return (
    <section className="panel" aria-label={title}>
      <div className="panel-head">
        <h2>{title}</h2>
        {note && <span>{note}</span>}
      </div>
      {children}
    </section>
  );
}

function Empty({ name, columns, text }: { name: string; columns: string[]; text: string }) {
  return (
    <table className={name}>
      <thead>
        <tr>
          {columns.map((c) => (
            <th key={c} scope="col">
              {c}
            </th>
          ))}
        </tr>
      </thead>
      <tbody>
        <tr>
          <td className="empty" colSpan={columns.length}>
            {text}
          </td>
        </tr>
      </tbody>
    </table>
  );
}

export function Overview({ go, update }: { go: (to: ScreenId) => void; update?: string }) {
  const { year } = useToday();
  return (
    <div className="screen">
      <header>
        <Heading>{T.title(year)}</Heading>
        <p className="muted">{T.about(year)}</p>
      </header>

      <section className="strip" aria-label={T.process}>
        {T.steps.map((step, i) => (
          <div key={step.title} className="cell step">
            <div className="step-head">
              <span className="step-number">{i + 1}</span>
              <b>{step.title}</b>
              <span className="badge">{T.notStarted}</span>
            </div>
            <div className="step-now">{step.now}</div>
            <div className="note">{step.note}</div>
            <button type="button" className="link" onClick={() => go(step.to)}>
              {step.open}
            </button>
          </div>
        ))}
      </section>

      <section className="strip" aria-label={T.totals}>
        {T.figures.map((figure) => (
          <div key={figure.title} className="cell">
            <div className="figure-title">{figure.title}</div>
            <div className="figure">{T.nothing}</div>
            <div className="note">{figure.note}</div>
          </div>
        ))}
      </section>

      <div className="columns">
        <div className="column wide">
          <Panel title={T.coverage} note={T.coverageNote(year)}>
            <table className="coverage">
              <thead>
                <tr className="seasons">
                  <th className="first" />
                  {T.quarters.map((q) => (
                    <th key={q.season} scope="colgroup" colSpan={3}>
                      <div className={`quarter ${q.season}`}>
                        <span>{q.months}</span>
                      </div>
                    </th>
                  ))}
                </tr>
                <tr>
                  <th scope="col" className="first">
                    {T.account}
                  </th>
                  {T.months.map((m) => (
                    <th key={m} scope="col" className="month">
                      {m}
                    </th>
                  ))}
                </tr>
              </thead>
              <tbody>
                <tr>
                  <td className="empty" colSpan={13}>
                    {T.noAccounts}
                  </td>
                </tr>
              </tbody>
            </table>
            <div className="legend">
              {T.legend.map(([mark, meaning]) => (
                <span key={meaning}>
                  {mark === '✓' && <Icon name="check" size={14} />}
                  <span>
                    {mark !== '✓' && (
                      <>
                        <b className={mark === 'None' ? undefined : 'bad'}>{mark}</b>:{' '}
                      </>
                    )}
                    {meaning}
                  </span>
                </span>
              ))}
            </div>
          </Panel>
          <Panel title={T.categories} note={T.categoriesNote}>
            <Empty name="categories" columns={T.categoryColumns} text={T.noCategories} />
          </Panel>
        </div>
        <div className="column">
          <Panel title={T.attention}>
            {update ? (
              <button type="button" className="link update-line" onClick={() => go('settings')}>
                {UPDATE_TEXT.ready(update)}
              </button>
            ) : (
              <p className="empty">{T.noAttention}</p>
            )}
          </Panel>
          <Panel title={T.forms}>
            <Empty name="forms" columns={T.formColumns} text={T.noForms} />
          </Panel>
        </div>
      </div>
    </div>
  );
}
