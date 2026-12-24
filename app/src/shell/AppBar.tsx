import { TEXT } from '../messages';
import { Emblem, Icon } from './Emblem';

type Props = {
  add: () => void;
  /** Newest first. */
  years: number[];
  year: number;
  choose: (year: number) => void;
  /** What is searched for now. */
  words: string;
  search: (words: string) => void;
};

export function AppBar({ add, years, year, choose, words, search }: Props) {
  return (
    <header className="app-bar">
      <div className="brand">
        <Emblem />
      </div>
      <div className="year">
        <label htmlFor="year">{TEXT.bar.year}</label>
        <select id="year" value={year} onChange={(e) => choose(Number(e.target.value))}>
          {years.map((y) => (
            <option key={y}>{y}</option>
          ))}
        </select>
      </div>
      <div className="tools">
        <form
          className="search"
          role="search"
          onSubmit={(e) => {
            e.preventDefault();
            search(new FormData(e.currentTarget).get('words') as string);
          }}
        >
          <Icon name="search" size={16} />
          {/* Drawn anew when the words are changed elsewhere. */}
          <input key={words} type="search" name="words" defaultValue={words} aria-label={TEXT.bar.search} placeholder={TEXT.bar.placeholder} autoComplete="off" spellCheck={false} />
        </form>
        <button type="button" className="button primary small" onClick={add}>
          <Icon name="plus" />
          {TEXT.bar.add}
        </button>
      </div>
    </header>
  );
}
