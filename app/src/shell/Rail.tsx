import { TEXT, type Season } from '../messages';
import { Icon } from './Emblem';

export type ScreenId = keyof typeof TEXT.screens;

export const SEASONS: Record<ScreenId, Season> = {
  overview: 'autumn',
  documents: 'spring',
  review: 'summer',
  transactions: 'summer',
  taxForms: 'winter',
  reports: 'winter',
  export: 'autumn',
  settings: 'winter',
  help: 'winter',
};

const GROUPS: [string, ScreenId[]][] = [
  [TEXT.rail.records, ['overview', 'documents', 'review', 'transactions']],
  [TEXT.rail.yearEnd, ['taxForms', 'reports', 'export']],
  [TEXT.rail.application, ['settings', 'help']],
];

/** `waiting`: what needs him in Documents; `questions`: how many Needs review has. */
export function Rail({ screen, go, waiting = 0, questions = 0 }: { screen: ScreenId; go: (to: ScreenId) => void; waiting?: number; questions?: number }) {
  const season = SEASONS[screen];
  return (
    <div className="rail">
      <nav aria-label={TEXT.rail.label}>
        {GROUPS.map(([title, ids]) => (
          <div key={title} role="group" aria-label={title} className="group">
            <div className="group-title" aria-hidden="true">
              {title}
            </div>
            {ids.map((id) => {
              const count = id === 'documents' ? waiting : id === 'review' ? questions : 0;
              return (
                <button
                  key={id}
                  type="button"
                  className="nav"
                  aria-current={id === screen ? 'page' : undefined}
                  aria-label={count ? TEXT.needsYou(TEXT.screens[id], count) : undefined}
                  onClick={() => go(id)}
                >
                  <Icon name={id} size={17} />
                  <span>{TEXT.screens[id]}</span>
                  {count > 0 && <span className="count">{count}</span>}
                </button>
              );
            })}
          </div>
        ))}
      </nav>
      <figure className={`art ${season}`} role="img" aria-label={TEXT.art(season)} />
      <div className="caption">{TEXT.caption(season)}</div>
    </div>
  );
}
