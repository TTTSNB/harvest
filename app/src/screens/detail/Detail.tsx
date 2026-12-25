// Transaction detail (W3 section 7): one payment, the statement page it was read from with its line
// marked, every value with where it came from, and everything that was done about it. `back` returns
// to the screen it was opened from, which keeps its list as he left it.
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react';
import { useBook, useBooks } from '../../books';
import { Outcome, useClick } from '../../Click';
import { cents, dollars, isoDate } from '../../format';
import { detail, type DetailView, type Told1 } from '../../detailIpc';
import * as ipc from '../../ipc';
import { unsaved } from '../../ipc';
import { draftOf, useKept } from '../../kept';
import { TEXT } from '../../messages';
import type { ScreenId } from '../../shell/Rail';
import type { ScreenProps } from '../props';
import { Money } from '../transactions/Money';
import { namesOf, rowsOf, shortDay } from '../transactions/rows';
import { filingName, otherText } from './filing';
import { History, describe } from './History';
import { ReportLink } from '../help/Report';
import { Mend, mendKey } from './Mend';
import { Page } from './Page';
import { useDetail } from './read';
import { Splitting, splitKey } from './Splitting';
import { Values } from './Values';
import { DW } from './words';
import '../review/review.css';
import './detail.css';

type Props = ScreenProps & { charge: string; from: ScreenId; back: () => void };

/** One page for each payment: another payment's page starts afresh. */
export const Detail = (props: Props) => <One key={props.charge} {...props} />;

type Dialog = 'change' | 'split' | null;
const typedAny = (typed: Record<string, string> | undefined) => !!typed && Object.values(typed).some(Boolean);

/** What the note says after an answer was taken back: an answer about two payments changes the other too. */
function undone(entry: Told1, earlier?: string): string {
  if (entry.kind === 'same_money' || entry.kind === 'same_file_payment' || entry.kind === 'not_same') {
    return entry.other ? DW.undoneOther(otherText(entry.other)) : TEXT.click.undone;
  }
  if (entry.kind === 'paid_from') return TEXT.click.undone;
  return [TEXT.detail.undoneHere, earlier].filter(Boolean).join(' ');
}

function One({ charge, from, back, open, go, system }: Props) {
  const { view, code, again } = useDetail(charge);
  const books = useBooks();
  const { data: year } = useBook('year');
  const { busy, send } = useClick();
  const names = useMemo(() => namesOf(books.year, year), [books.year, year]);
  const row = useMemo(() => (view ? rowsOf([view], names)[0] : null), [view, names]);
  const [dialog, setDialog] = useState<Dialog>(null);
  const opener = useRef<HTMLElement | null>(null);
  const heading = useRef<HTMLHeadingElement>(null);
  const loaded = !!view;
  useEffect(() => {
    if (loaded) heading.current?.focus();
  }, [loaded]);

  const show = (which: Dialog) => {
    opener.current = document.activeElement as HTMLElement | null;
    setDialog(which);
  };
  const close = () => {
    setDialog(null);
    opener.current?.focus();
  };

  // What he has typed here is kept, and "Update now" asks before it goes. The dialogs of Needs review
  // register under its name: this is registered first, in the same pass, so that the screen he came
  // from is the one named.
  const held = useKept((k) => typedAny(draftOf(k, mendKey(charge))?.typed) || typedAny(draftOf(k, splitKey(charge))?.typed));
  useLayoutEffect(() => (held ? unsaved(TEXT.screens[from]) : undefined), [held, from]);

  const reviewForm = `detail:${charge}:review`;
  const undoForm = `detail:${charge}:history`;
  /** What the payment's page says again, to tell by looking whether a click was stored. */
  const stands = (check: (v: DetailView) => boolean) => async () => {
    const now = await detail(charge);
    return !('code' in now) && check(now);
  };

  function sendBack() {
    void send({
      form: reviewForm,
      what: DW.sendWhat(row!.shop),
      line: TEXT.detail.sentBack,
      saved: stands((v) => v.pieces.every((p) => p.place.kind === 'held' || p.place.kind === 'not_filed')),
      send: (on) => ipc.file([charge], { used: 'review' }, on),
    });
  }

  function takeBack(entry: Told1) {
    const what = describe(entry, names);
    // The answer that counted before this one: the latest earlier filing still in force.
    const older = view!.history.slice(view!.history.indexOf(entry) + 1);
    const earlier = entry.holds && entry.kind === 'filed' ? older.find((h) => h.kind === 'filed' && h.gone === undefined && h.filed) : undefined;
    void send({
      form: undoForm,
      what: DW.takeBackWhat(what),
      line: undone(entry, earlier?.filed ? TEXT.detail.earlierCounts(filingName(earlier.filed, names)) : undefined),
      saved: stands((v) => v.history.some((h) => h.answer === entry.answer && h.gone !== undefined)),
      send: (on) => ipc.takeBack([entry.answer], on),
    });
  }

  const said = (file: DetailView['files'][number], page: number) =>
    TEXT.detail.lineText(page, shortDay(file.date ?? view!.date, books.year), row!.shop, dollars(Math.abs(cents(file.amount))).slice(1));

  return (
    <div className="screen detail">
      <header className="screen-head">
        <div>
          <div className="crumbs">
            <button type="button" className="link" onClick={back}>
              {TEXT.detail.back(TEXT.screens[from])}
            </button>
            <span className="note">/ {DW.screen}</span>
          </div>
          {view && row ? (
            <>
              <h1 ref={heading} tabIndex={-1}>
                {row.shop}, <Money amount={view.amount} />{' '}
                <span className="when">{`${isoDate(view.date)}, ${row.accountName}`}</span>
              </h1>
              <p className="muted">{DW.lead}</p>
            </>
          ) : (
            <h1>{DW.screen}</h1>
          )}
        </div>
      </header>
      {!view && !code && (
        <p className="muted" role="status">
          {DW.reading}
        </p>
      )}
      {!view && code === 'not_there' && <p className="notice">{DW.gone}</p>}
      {code && code !== 'not_there' && (
        <>
          <p className="error" role="alert">
            {DW.cannot}{' '}
            <button type="button" className="button small" onClick={again}>
              {DW.tryAgain}
            </button>
          </p>
          <ReportLink code={code} />
        </>
      )}
      {view && row && (
        <div className="detail-grid">
          <Page view={view} said={said} />
          <div className="detail-side">
            <Values
              view={view}
              row={row}
              names={names}
              system={system}
              busy={busy}
              onChange={() => show('change')}
              onSplit={() => show('split')}
              onReview={sendBack}
              onSettings={() => go('settings')}
              onPartner={open}
            />
            <Outcome form={reviewForm} />
            <History view={view} names={names} busy={busy} onUndo={takeBack} onSettings={() => go('settings')} />
            <Outcome form={undoForm} />
          </div>
        </div>
      )}
      {view && row && dialog === 'change' && <Mend view={view} row={row} names={names} year={year} close={close} open={open} go={go} split={() => show('split')} />}
      {view && row && dialog === 'split' && <Splitting view={view} row={row} year={year} close={close} />}
    </div>
  );
}
