// "Which year is it?": one line for each workbook, the year proposed and why, and one button for all.
import { useState } from 'react';
import { Outcome, StoreButton, useClick, useForm } from '../../Click';
import { dateOf } from '../../format';
import * as ipc from '../../ipc';
import type { BookLine, PastView } from '../../ipc';
import { useToday } from '../../clock';
import { TEXT } from '../../messages';
import { useDraft } from '../review/draft';
import { Block } from '../settings/Block';
import { proposalOf, unsettled } from './ask';
import { WB } from './words';

const KEY = { code: 'past:years', first: '' };
const FORM = 'past-years';
const SPAN = 25;

type Only = { document: string; year: number; rows: number }[];

export function Years({ view }: { view: PastView }) {
  const { busy, send } = useClick();
  const { asking } = useForm(FORM);
  const { chose, pick } = useDraft(KEY);
  const { year: today } = useToday();
  const [editing, setEditing] = useState(false);
  // The workbooks whose list of sheets that are not used is open.
  const [sheets, setSheets] = useState<string[]>([]);
  // What the app said about the rows that only one of two workbooks of a year has.
  const [told, setOnly] = useState<Only | null>(null);

  const waiting = view.books.filter(unsettled);
  const open = editing || waiting.length > 0;
  const lines = editing ? view.books : waiting;

  const yearOf = (b: BookLine) => chose[`year:${b.document}`] ?? (b.year !== undefined ? String(b.year) : proposalOf(b) ? String(proposalOf(b)!.year) : '');
  const notMine = (b: BookLine) => (chose[`mine:${b.document}`] ? chose[`mine:${b.document}`] === 'no' : b.not_mine);
  const answered = (b: BookLine) => notMine(b) || yearOf(b) !== '';
  // What the app said holds while the workbooks still have the years it spoke of.
  const only =
    told && told.every((o) => {
      const b = lines.find((l) => l.document === o.document);
      return !!b && answered(b) && !notMine(b) && Number(yearOf(b)) === o.year;
    })
      ? told
      : null;
  /** What goes: a workbook that has no answer yet and has one now, or one whose answer he changed. */
  const goes = (b: BookLine) =>
    answered(b) && (b.year === undefined && !b.not_mine ? true : notMine(b) !== b.not_mine || (!notMine(b) && yearOf(b) !== String(b.year ?? '')));
  const sending = lines.filter(goes);

  // Two that have one year: he is asked which is the last, once the app has said how the rows differ.
  const byYear = new Map<number, BookLine[]>();
  for (const b of lines) if (answered(b) && !notMine(b)) byYear.set(Number(yearOf(b)), [...(byYear.get(Number(yearOf(b))) ?? []), b]);
  const chosen = [...byYear].filter(([, group]) => group.length > 1);
  // Once the app has said which years have more than one, those are the ones; else what he chose.
  const two: [number, BookLine[]][] = only
    ? [...new Set(only.map((o) => o.year))].map((y) => [y, only.filter((o) => o.year === y).flatMap((o) => view.books.filter((b) => b.document === o.document))])
    : chosen;
  const last = (year: number, group: BookLine[]) => group.find((b) => b.document === chose[`last:${year}`])?.document;
  const lastOf = (year: number) => last(year, two.find(([y]) => y === year)?.[1] ?? []);
  const blocked = only !== null && two.some(([year, group]) => !last(year, group));

  const store = () =>
    void send({
      form: FORM,
      what: WB.storeYearsWhat(sending.length),
      keys: [KEY],
      effect: false,
      line: WB.storedYears(sending.length),
      values: (answer) => ({ year: (answer.only_in as Only | undefined)?.[0]?.year ?? two[0]?.[0] }),
      refused: (answer) => setOnly(answer.code === 'two_of_a_year' ? ((answer.only_in as Only) ?? []) : null),
      saved: async () => {
        const found = await ipc.past();
        return (
          'books' in found &&
          sending.every((b) => {
            const now = found.books.find((f) => f.document === b.document);
            return now?.not_mine === notMine(b) && (notMine(b) || now?.year === Number(yearOf(b)));
          })
        );
      },
      after: (undone) => {
        setOnly(null);
        if (!undone) setEditing(false);
      },
      send: () =>
        ipc.chooseBooks(
          sending.map((b) => ({ document: b.document, year: notMine(b) ? null : Number(yearOf(b)) })),
          two.flatMap(([year, group]) => last(year, group) ?? []),
        ),
    });

  if (!open) {
    const years = [...new Set(view.books.flatMap((b) => (b.year === undefined ? [] : [b.year])))].sort((a, b) => a - b);
    return (
      <Block title={WB.yearTitle} note={WB.yearWhy}>
        <p>{WB.doneYears(view.books.length, years, view.books.filter((b) => b.not_mine).length)}</p>
        <div className="buttons">
          <button type="button" className="button small" aria-expanded="false" onClick={() => setEditing(true)}>
            {WB.change}
          </button>
        </div>
      </Block>
    );
  }
  const range = (b: BookLine) => {
    const years = Array.from({ length: SPAN }, (_, i) => today - i);
    const own = yearOf(b);
    return own && !years.includes(Number(own)) ? [...years, Number(own)].sort((x, y) => y - x) : years;
  };
  return (
    <Block title={WB.yearTitle} note={WB.yearWhy}>
      <ul className="wb-list">
        {lines.map((b) => {
          const proposal = proposalOf(b);
          const suggested = chose[`year:${b.document}`] === undefined && b.year === undefined && proposal !== null && !notMine(b);
          const year = yearOf(b);
          const group = chosen.find(([y]) => String(y) === year)?.[1] ?? two.find(([, g]) => g.includes(b))?.[1];
          const unused = (group && only !== null && lastOf(Number(year)) && lastOf(Number(year)) !== b.document && group.includes(b)) || (b.year !== undefined && !b.in_use && !notMine(b) && !chose[`year:${b.document}`]);
          const field = `${b.document}`;
          return (
            <li key={b.document} className="wb-line">
              <div className="wb-row">
                <div className="wb-what">
                  <p className="wb-name" title={b.name}>
                    {b.name}
                  </p>
                  <p className="note wb-small">
                    {b.rows > 0 && WB.rows(b.rows)}
                    {b.rows > 0 && b.not_used.length > 0 && ', '}
                    {b.not_used.length > 0 && (
                      <button type="button" className="link wb-inline" aria-expanded={sheets.includes(b.document)} aria-controls={`sheets-${b.document}`} onClick={() => setSheets(sheets.includes(b.document) ? sheets.filter((d) => d !== b.document) : [...sheets, b.document])}>
                        {WB.sheetsNotUsed(b.not_used.length)}
                      </button>
                    )}
                  </p>
                </div>
                <div className="wb-choice">
                  <select id={`y-${field}`} aria-label={WB.yearOf(b.name)} disabled={busy || notMine(b)} value={notMine(b) ? '' : year} onChange={(e) => pick({ [`year:${b.document}`]: e.target.value })}>
                    <option value="" disabled>
                      {WB.chooseYear}
                    </option>
                    {range(b).map((y) => (
                      <option key={y} value={String(y)}>
                        {y}
                      </option>
                    ))}
                  </select>
                  {suggested && proposal!.from && <span className="note">{proposal!.from === 'name' ? WB.fromName : WB.fromDates}</span>}
                  <label className="choice">
                    <input type="checkbox" aria-label={WB.notMineOf(b.name)} checked={notMine(b)} disabled={busy} onChange={(e) => pick({ [`mine:${b.document}`]: e.target.checked ? 'no' : 'yes' })} />
                    <span>{WB.notMine}</span>
                  </label>
                </div>
              </div>
              {suggested && b.dates_say !== undefined && <p className="note">{TEXT.workbooks.datesSay(proposal!.year, b.dates_say)}</p>}
              {group && only === null && <p className="note">{WB.twoNote(Number(year))}</p>}
              {unused && <p className="note">{TEXT.workbooks.notUsedFor(Number(year))}</p>}
              {sheets.includes(b.document) && <SheetList book={b} />}
            </li>
          );
        })}
      </ul>
      {only !== null &&
        two.map(([year, group]) => (
          <fieldset key={year} className="wb-last">
            <legend id={`last-${year}`}>{WB.twoAsk(year)}</legend>
            <div role="radiogroup" aria-labelledby={`last-${year}`} className="account-choices">
              {group.map((b) => (
                <label key={b.document} className="choice">
                  <input type="radio" name={`last-${year}`} checked={lastOf(year) === b.document} disabled={busy} onChange={() => pick({ [`last:${year}`]: b.document })} />
                  <span>
                    {`${b.name}. ${WB.added(dateOf(b.added))}. ${WB.rows(b.rows)}. ${WB.onlyIn(only.find((o) => o.document === b.document)?.rows ?? 0)}.`}
                  </span>
                </label>
              ))}
            </div>
          </fieldset>
        ))}
      {lines.some((b) => !answered(b)) && <p className="note">{WB.needYear}</p>}
      <Outcome form={FORM} />
      {!asking && (
        <div className="buttons">
          <StoreButton of={`years ${sending.length}`} className="button primary" disabled={busy || sending.length === 0 || blocked} onClick={store}>
            {WB.storeYears(sending.length, lines.length)}
          </StoreButton>
          {editing && waiting.length === 0 && (
            <button type="button" className="button" onClick={() => setEditing(false)}>
              {WB.fold}
            </button>
          )}
        </div>
      )}
    </Block>
  );
}

/** The sheets that were left out, each with the reason, under the line that asked for them. */
function SheetList({ book }: { book: BookLine }) {
  return (
    <ul id={`sheets-${book.document}`} className="wb-sheets note" aria-label={`Sheets of ${book.name} that are not used`}>
      {book.not_used.map((s) => (
        <li key={s.sheet}>{`${s.sheet}: ${TEXT.workbooks.notUsed[s.why]}`}</li>
      ))}
    </ul>
  );
}
