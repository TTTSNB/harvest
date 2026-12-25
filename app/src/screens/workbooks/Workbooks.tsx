// "Your past workbooks": the page of what HARVEST read in his yearly workbooks and has to ask. It stands
// by itself, not in the rail; its way back goes where he came from.
import { useState } from 'react';
import { useBook, useBooks, useHold } from '../../books';
import { TEXT } from '../../messages';
import { Heading } from '../../shell/Frame';
import type { ScreenId } from '../../shell/Rail';
import { Ready } from '../settings/Block';
import { asksOf } from './ask';
import { Headings, type Stored } from './Headings';
import { Personal } from './Personal';
import { Years } from './Years';
import { WB } from './words';
import './workbooks.css';

type Props = { from: ScreenId; back: () => void; go: (to: ScreenId) => void };

export function Workbooks({ from, back, go }: Props) {
  const past = useBook('past');
  const { waiting, show } = useBooks();
  // A page that he is working on does not move under his hand.
  useHold(true);
  // What he stored in this visit, so that it can be changed.
  const [stored, remember] = useState<Stored | null>(null);
  return (
    <div className="screen workbooks">
      <header className="screen-head">
        <div>
          <button type="button" className="link" onClick={back}>
            {WB.back(TEXT.screens[from])}
          </button>
          <Heading>{WB.title}</Heading>
          <p className="muted">{WB.lead}</p>
        </div>
      </header>
      {waiting && (
        <p className="notice flush" role="status">
          {WB.newLines}{' '}
          <button type="button" className="link" onClick={show}>
            {WB.showThem}
          </button>
        </p>
      )}
      <Ready of={[past]}>
        {() => {
          const view = past.data!;
          const used = view.books.filter((b) => b.in_use);
          const years = [...new Set(used.flatMap((b) => (b.year === undefined ? [] : [b.year])))].sort((a, b) => a - b);
          return (
            <>
              {view.reading > 0 && (
                <p className="notice flush" role="status">
                  {WB.reading(view.reading)}
                </p>
              )}
              {!asksOf(view) && (
                <div className="panel panel-body">
                  <p>{view.reading > 0 ? WB.nothingYet : WB.nothing}</p>
                  {used.length > 0 && <p>{WB.learned(used.length, used.reduce((n, b) => n + b.rows, 0), years)}</p>}
                  {view.books.length === 0 && (
                    <>
                      <p>{WB.noBooks}</p>
                      <div className="buttons">
                        <button type="button" className="button" onClick={() => go('documents')}>
                          {WB.openDocuments}
                        </button>
                      </div>
                    </>
                  )}
                </div>
              )}
              {view.books.length > 0 && <Years view={view} />}
              {(view.headings.length > 0 || stored) && <Headings lines={view.headings} stored={stored} remember={remember} />}
              {view.reading === 0 && view.again.length > 0 && <Personal again={view.again} />}
            </>
          );
        }}
      </Ready>
    </div>
  );
}

