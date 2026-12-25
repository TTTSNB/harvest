// The pane of the row "Your past workbooks" in Needs review: what is waiting, in one sentence, and the way to it.
import type { Row } from '../../books';
import { useBook } from '../../books';
import { PaneHeading, StoreButton } from '../../Click';
import { idOf } from '../review/order';
import { unanswered } from './ask';
import { WB } from './words';

export function PastPane({ row, workbooks }: { row: Row; workbooks: () => void }) {
  const { data } = useBook('past');
  return (
    <>
      <div className="pane-head">
        <PaneHeading id={idOf(row)}>{WB.row}</PaneHeading>
      </div>
      <div className="pane-body">
        {data && <p>{WB.waiting(data.books.filter((b) => b.year === undefined && !b.not_mine).length, data.headings.filter(unanswered).length, data.again.length > 0)}</p>}
        <div className="buttons">
          <StoreButton of="workbooks" className="button primary" onClick={workbooks}>
            {WB.look}
          </StoreButton>
        </div>
      </div>
    </>
  );
}
