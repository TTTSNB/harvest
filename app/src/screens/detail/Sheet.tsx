// The rows of a table around the payment's own (W3 section 7.1): a table has no pages. The file's
// own headings stand over them, the payment's row is marked, and its amount has an outline of its own.
import { useEffect, useRef, useState } from 'react';
import type { OnFile, Spot } from '../../detailIpc';
import type { Refusal } from '../../ipc';
import { tableRows, type TableRows } from '../../pageIpc';
import { TEXT } from '../../messages';
import { ReportLink } from '../help/Report';
import { DW } from './words';

const at = (spot: Spot | undefined) => (spot && 'row' in spot ? spot : null);

/** The row the payment was read from, if the file is a table. */
export const rowOf = (file: OnFile) => (at(file.whole) ?? at(file.amount_at))?.row ?? null;

export function Sheet({ file, row }: { file: OnFile; row: number }) {
  const [got, setGot] = useState<TableRows | Refusal | null>(null);
  const [attempt, setAttempt] = useState(0);
  // Asked once for each look, however often the effect runs.
  const look = useRef<{ key: string; answer: Promise<TableRows | Refusal> } | null>(null);
  useEffect(() => {
    let current = true;
    setGot(null);
    const key = `${file.document} ${row} ${attempt}`;
    if (look.current?.key !== key) look.current = { key, answer: tableRows(file.document, row).catch((): Refusal => ({ code: 'fault' })) };
    void look.current.answer.then((answer) => current && setGot(answer));
    return () => {
      current = false;
    };
  }, [file.document, row, attempt]);

  const name = TEXT.detail.row(row, file.name);
  if (!got) return <p className="muted sheet">{TEXT.detail.comes}</p>;
  if ('code' in got) {
    return (
      <div className="sheet">
        <p className="error" role="alert">
          {DW.cannot}
        </p>
        <button type="button" className="button small" onClick={() => setAttempt((n) => n + 1)}>
          {DW.tryAgain}
        </button>
        <ReportLink code={got.code} />
      </div>
    );
  }
  const column = at(file.amount_at)?.column;
  return (
    <div className="sheet">
      <p className="note">{name}</p>
      <div className="sheet-scroll">
        <table aria-label={name}>
          <thead>
            <tr>
              <th scope="col" />
              {got.head.map((cell, i) => (
                <th key={i} scope="col">
                  {cell}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {got.rows.map((cells, i) => {
              const number = got.first + i;
              const own = number === row;
              return (
                <tr key={number} aria-selected={own} data-mark={own ? 'line' : undefined}>
                  <th scope="row">{number}</th>
                  {got.head.map((_, c) => (
                    <td key={c} data-mark={own && column === c + 1 ? 'amount' : undefined}>
                      {cells[c]}
                    </td>
                  ))}
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>
    </div>
  );
}
