import { TEXT } from '../messages';

/** The mark and the name. */
export function Emblem() {
  return (
    <>
      <svg aria-hidden="true" width="28" height="28" viewBox="0 0 28 28" fill="none" stroke="#A87B2D">
        <circle cx="14" cy="14" r="13" />
        <circle cx="14" cy="14" r="9.5" strokeWidth="3" strokeDasharray="1.6 1.7" />
        <path d="M14 20V11M14 15c-3 0-4-2-4-4 3 0 4 2 4 4zM14 13c0-3 2-4 4-4 0 3-2 4-4 4z" stroke="#7A2E17" strokeWidth="1.4" />
      </svg>
      <span className="word">{TEXT.product}</span>
    </>
  );
}

const PATHS = {
  overview: 'M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z',
  documents: 'M7 3h7l5 5v13H7zM14 3v5h5',
  review: 'M4 13l3-8h10l3 8v6H4zM4 13h5l1 2h4l1-2h5',
  transactions: 'M4 7h16M4 12h16M4 17h16',
  taxForms: 'M6 5h12v16H6zM9 5V3h6v2M9 13l2 2 4-4',
  reports: 'M4 4v16h16M8 16v-5M12 16V8M16 16v-3',
  export: 'M12 15V4M8 8l4-4 4 4M5 13v7h14v-7',
  settings: 'M4 7h10M18 7h2M4 17h2M10 17h10M14 7a2 2 0 104 0 2 2 0 10-4 0M6 17a2 2 0 104 0 2 2 0 10-4 0',
  help: 'M12 3a9 9 0 100 18 9 9 0 000-18zM9.5 9.5a2.5 2.5 0 015 .5c0 1.5-2.5 2-2.5 3.5M12 17h.01',
  search: 'M5 11a6 6 0 1012 0 6 6 0 10-12 0M20 20l-4.5-4.5',
  plus: 'M12 5v14M5 12h14',
  lock: 'M5 11h14v9H5zM8 11V8a4 4 0 018 0v3',
  folder: 'M3 6h6l2 2h10v11H3z',
  drive: 'M3 13h18v6H3zM5 13l2-8h10l2 8M7 16h.5',
  print: 'M7 9V4h10v5M4 9h16v8H4zM7 14h10v6H7z',
  check: 'M5 12.5l4.5 4.5L19 7.5',
};
export type IconName = keyof typeof PATHS;

export function Icon({ name, size = 15 }: { name: IconName; size?: number }) {
  return (
    <svg className="icon" aria-hidden="true" width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.7" strokeLinecap="round" strokeLinejoin="round">
      <path d={PATHS[name]} />
    </svg>
  );
}
