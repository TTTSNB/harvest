// What the blocks of Settings that hold his answers share: a panel whose heading can take the focus,
// and the three states of a look. What is not read yet, or could not be read, is never shown as none,
// zero or done: it says so, and a failed look has Try again.
import type { ReactNode, RefObject } from 'react';
import { useEffect, useId, useState } from 'react';
import { useBook, useBooks, type Book } from '../../books';
import * as ipc from '../../ipc';
import type { YearView } from '../../ipc';
import { TEXT } from '../../messages';
import { ReportLink } from '../help/Report';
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
      <>
        <div className="look-failed" role="alert">
          <p>{TEXT.click.lookFailed}</p>
          <button type="button" className="button small" onClick={() => of.forEach((book) => book.code && book.again())}>
            {TEXT.tryAgain}
          </button>
        </div>
        <ReportLink code={failed.code ?? undefined} />
      </>
    );
  }
  if (of.some((book) => !book.data)) return <p role="status">{SET.reading}</p>;
  return <>{children()}</>;
}

/** The first `LIMIT` of a list, and the rest behind "Show all": a long list stays quick. */
export const LIMIT = 10;

const NO_NAMES = { accounts: [], categories: [], places: [] } as unknown as YearView;

/** The accounts and categories of the year at the top, for names. His answers and rules are of all
    years, so for a year with nothing in it the names come from the newest year that has papers: the
    answers still show. */
export function useLedger(): Book<YearView> {
  const book = useBook('year');
  const { papers, year } = useBooks();
  const empty = book.code === 'empty_year';
  const near = papers.find((y) => y !== year);
  const [other, setOther] = useState<{ of: number; view: YearView | null; failed: boolean } | null>(null);
  useEffect(() => {
    if (!empty || near === undefined) return;
    let live = true;
    ipc.year(near).then(
      (view) => live && setOther({ of: near, view: 'accounts' in view ? view : null, failed: false }),
      () => live && setOther({ of: near, view: null, failed: true }),
    );
    return () => {
      live = false;
    };
  }, [empty, near]);
  if (!empty) return book;
  if (near === undefined) return { data: NO_NAMES, code: null, again: book.again };
  const here = other?.of === near ? other : null;
  return { data: here ? (here.view ?? (here.failed ? null : NO_NAMES)) : null, code: here?.failed ? 'fault' : null, again: book.again };
}
