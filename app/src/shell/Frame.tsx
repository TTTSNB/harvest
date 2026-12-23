// The frame of the screens that stand before the records are open, and the heading of every screen.
import { useEffect, useRef, type ReactNode } from 'react';
import { TEXT, type Season } from '../messages';
import { Emblem } from './Emblem';

/** Moving to a screen moves focus to its heading. */
export function Heading({ children }: { children: string }) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), [children]);
  return (
    <h1 ref={heading} tabIndex={-1}>
      {children}
    </h1>
  );
}

export function Frame({ season, label, aside, children }: { season: Season; label?: string; aside?: ReactNode; children: ReactNode }) {
  return (
    <div className="frame">
      <header className="frame-bar">
        <Emblem />
        {label && <span className="frame-label">{label}</span>}
      </header>
      <main className="frame-body">
        <div className="card">
          <figure className={`art tall ${season}`} role="img" aria-label={TEXT.art(season)} />
          {aside}
          <div className="content">{children}</div>
        </div>
      </main>
    </div>
  );
}
