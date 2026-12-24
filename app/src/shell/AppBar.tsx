import { useToday } from '../clock';
import { TEXT } from '../messages';
import { Emblem, Icon } from './Emblem';

export function AppBar({ add }: { add: () => void }) {
  const { year } = useToday();
  // Shown, so that the shape of the app is visible, and disabled with the reason.
  const off = { disabled: true, title: TEXT.notReady, 'aria-describedby': 'not-ready' };
  return (
    <header className="app-bar">
      <div className="brand">
        <Emblem />
      </div>
      <div className="year">
        <label htmlFor="year">{TEXT.bar.year}</label>
        <select id="year" {...off}>
          <option>{year}</option>
        </select>
      </div>
      <div className="tools">
        <div className="search">
          <Icon name="search" size={16} />
          <input type="search" aria-label={TEXT.bar.search} placeholder={TEXT.bar.placeholder} {...off} />
        </div>
        <button type="button" className="button primary small" onClick={add}>
          <Icon name="plus" />
          {TEXT.bar.add}
        </button>
      </div>
      <span id="not-ready" hidden>
        {TEXT.notReady}
      </span>
    </header>
  );
}
