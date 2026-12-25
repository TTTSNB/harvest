// What the blocks of Settings that hold his answers share: a panel whose heading can take the focus,
// and the three states of a look. What is not read yet, or could not be read, is never shown as none,
// zero or done: it says so, and a failed look has Try again.
import type { ReactNode, RefObject } from 'react';
import { useId } from 'react';
import { useBooks, type Book } from '../../books';
import { TEXT } from '../../messages';
import { SET } from './words';

type BlockProps = {
  title: string;
  note: string;
  /** After a click the focus goes to the heading: the line he pressed has gone from under him. */
  head?: RefObject<HTMLHeadingElement | null>;
  children: ReactNode;
};

export function Block({ title, note, head, children }: BlockProps) {
  const id = useId();
  return (
    <section className="panel" aria-labelledby={id}>
      <div className="panel-head">
        <h2 id={id} ref={head} tabIndex={-1}>
          {title}
        </h2>
        <span>{note}</span>
      </div>
      <div className="panel-body">{children}</div>
    </section>
  );
}

/** The block's content once every look it needs has come. */
export function Ready({ of, children }: { of: Book<unknown>[]; children: () => ReactNode }) {
  const { year } = useBooks();
  const failed = of.find((book) => book.code);
  if (failed) {
    if (failed.code === 'empty_year') return <p role="status">{SET.nothingYet(year)}</p>;
    return (
      <div className="look-failed" role="alert">
        <p>{TEXT.click.lookFailed}</p>
        <button type="button" className="button small" onClick={() => of.forEach((book) => book.code && book.again())}>
          {TEXT.tryAgain}
        </button>
      </div>
    );
  }
  if (of.some((book) => !book.data)) return <p role="status">{SET.reading}</p>;
  return <>{children()}</>;
}

/** The first `LIMIT` of a list, and the rest behind "Show all": a long list stays quick. */
export const LIMIT = 10;
