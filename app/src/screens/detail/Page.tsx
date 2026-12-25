// The statement page beside a payment (W3 section 7.1): the picture of the page with the printed
// line marked, the way to turn the pages and to make them larger, and the files that show the payment.
// The marks are elements laid over the canvas, never drawn into it, so that they follow high contrast
// and carry their own words.
import { useEffect, useId, useLayoutEffect, useRef, useState, type CSSProperties } from 'react';
import type { DetailView, OnFile } from '../../detailIpc';
import { dateOf } from '../../format';
import { CODES, TEXT } from '../../messages';
import type { Picture } from '../../pageIpc';
import { ReportLink } from '../help/Report';
import { paint } from './paint';
import { Pictures } from './pictures';
import { rowOf, Sheet } from './Sheet';
import { askedWidth, FACTOR, markOf, pageOf, POINTER, reachOf, startPage, ZOOMS, type Mark, type Zoom } from './spots';
import { DW } from './words';

/** Until the frame has been measured; jsdom measures nothing. */
const FIRST_WIDTH = 600;
/** A letter page in hundredths of a point, until a picture says what the pages are. */
const LETTER = { w: 61200, h: 79200 };
const SLOW = 1000;

/** How long the window must keep its width before a picture of the new one is asked for. */
const SETTLE = 150;

/** How wide the frame is: `null` until it has been measured, then at once for the first time and
    150 ms after the last change of the window. */
function useWidth() {
  const box = useRef<HTMLDivElement>(null);
  const [width, setWidth] = useState<number | null>(null);
  useLayoutEffect(() => {
    const element = box.current!;
    const read = () => element.clientWidth || FIRST_WIDTH;
    setWidth(read());
    if (typeof ResizeObserver === 'undefined') return;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const watch = new ResizeObserver(() => {
      clearTimeout(timer);
      timer = setTimeout(() => setWidth(read()), SETTLE);
    });
    watch.observe(element);
    return () => {
      clearTimeout(timer);
      watch.disconnect();
    };
  }, []);
  return { box, width };
}

type PagesProps = { pictures: Pictures; file: OnFile; page: number; zoom: Zoom; said: string };

function Pages({ pictures, file, page, zoom, said }: PagesProps) {
  const { box, width } = useWidth();
  const asked = width === null ? 0 : askedWidth(width, zoom, window.devicePixelRatio || 1);
  const key = `${file.document} ${page} ${asked}`;
  const [got, setGot] = useState<{ key: string; of: string; picture: Picture } | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const [again, setAgain] = useState(0);
  const [slow, setSlow] = useState(false);
  const [shape, setShape] = useState(LETTER);
  const canvas = useRef<HTMLCanvasElement>(null);
  const marked = useId();
  // The picture of this page at another width stays until the right one is there, stretched.
  const here = `${file.document} ${page}`;
  const picture = got?.of === here ? got.picture : null;

  // A page that was drawn a moment ago stands at once: nothing is hidden for a frame.
  useLayoutEffect(() => {
    const kept = asked ? pictures.cached(file.document, page, asked) : undefined;
    if (kept) setGot({ key, of: here, picture: kept });
  }, [pictures, file.document, page, asked, key, here]);

  useEffect(() => {
    if (!asked) return;
    let current = true;
    setFailed(null);
    void pictures.load(file.document, page, asked).then((look) => {
      if (!current) return;
      if ('code' in look) return setFailed(key);
      setGot({ key, of: here, picture: look });
      // The next page is asked for while this one is read.
      if (page < (file.pages ?? 0)) void pictures.load(file.document, page + 1, asked);
    });
    return () => {
      current = false;
    };
  }, [pictures, file.document, file.pages, page, asked, key, here, again]);

  useEffect(() => {
    if (!picture || !canvas.current) return;
    paint(canvas.current, picture);
    setShape({ w: picture.pageWidth, h: picture.pageHeight });
  }, [picture]);

  // After a second without a picture he is told that it is coming.
  const waiting = !picture && failed !== key && asked > 0;
  useEffect(() => {
    setSlow(false);
    if (!waiting) return;
    const timer = setTimeout(() => setSlow(true), SLOW);
    return () => clearTimeout(timer);
  }, [waiting, key]);

  const on = (spot: OnFile['whole']) => (spot && 'page' in spot && spot.page === page && picture ? markOf(spot.box, picture) : null);
  const line = on(file.whole);
  const amount = on(file.amount_at);
  const leftOf = (mark: Mark | null) => (mark ? ({ ...mark, '--reach': reachOf(mark) } as CSSProperties) : undefined);
  // The pointer stands left of the page, level with the line, and a hairline leads from it to the line.
  const pointer = (
    <>
      <span className="pointer" style={{ left: `calc(var(--reach) * -100cqw - ${POINTER.gap + POINTER.width}px)`, top: `calc(50% - ${POINTER.height / 2}px)`, width: POINTER.width, height: POINTER.height }}>
        {TEXT.detail.thisLine}
      </span>
      <span className="sr" id={marked}>
        {said}
      </span>
    </>
  );
  const frame = { width: `${FACTOR[zoom] * 100}%`, '--aspect': `${shape.w} / ${shape.h}` } as CSSProperties;
  return (
    <>
      <div className={line || amount ? 'page-scroll marked' : 'page-scroll'} ref={box}>
        <div className="page-frame" style={frame} onContextMenu={(e) => e.preventDefault()} onDragStart={(e) => e.preventDefault()}>
          <canvas
            ref={canvas}
            role="img"
            aria-label={TEXT.detail.pictureName(page, file.name)}
            aria-describedby={line || amount ? marked : undefined}
            draggable={false}
            style={{ visibility: picture ? 'visible' : 'hidden' }}
          />
          {line && (
            <div className="mark line" data-mark="line" style={leftOf(line)}>
              <span className="tint" />
              <span className="leader" style={{ left: 'calc(var(--reach) * -100cqw)', width: 'calc(var(--reach) * 100cqw)' }} />
              {pointer}
            </div>
          )}
          {amount && (
            <div className="mark amount" data-mark="amount" style={leftOf(amount)}>
              {!line && pointer}
            </div>
          )}
          {waiting && slow && (
            <p className="page-wait" role="status">
              {TEXT.detail.comes}
            </p>
          )}
        </div>
      </div>
      {failed === key && (
        <div role="alert" className="error">
          {DW.pageFailed}{' '}
          <button type="button" className="button small" onClick={() => setAgain((n) => n + 1)}>
            {DW.tryAgain}
          </button>{' '}
          <ReportLink />
        </div>
      )}
    </>
  );
}

type Props = {
  view: DetailView;
  /** What the mark says for a screen reader: the printed line, as one sentence. */
  said: (file: OnFile, page: number) => string;
};

export function Page({ view, said }: Props) {
  const [pictures] = useState(() => new Pictures());
  const [which, setWhich] = useState(0);
  const file = view.files[which] ?? view.files[0];
  const [page, setPage] = useState(() => (file ? startPage(file) : 1));
  const [zoom, setZoom] = useState<Zoom>('fit');
  if (!file) {
    return (
      <section className="panel page" aria-label={DW.source}>
        <p className="note page-note">{DW.noFile}</p>
      </section>
    );
  }
  const choose = (n: number) => {
    setWhich(n);
    setPage(startPage(view.files[n]));
  };
  const table = rowOf(file);
  const pages = file.pages ?? 0;
  const known = !!(file.whole ?? file.amount_at);
  const lineAt = pageOf(file.whole) ?? pageOf(file.amount_at);
  const at = ZOOMS.indexOf(zoom);
  const turn = (by: number) => setPage((p) => Math.min(pages, Math.max(1, p + by)));
  return (
    <section className="panel page" aria-label={DW.source}>
      <div className="panel-head page-head">
        <h2>{DW.source}</h2>
        <span className="page-file">{file.name}</span>
        {file.read !== undefined && <span className="note">{DW.readOn(dateOf(file.read))}</span>}
        {file.there && table === null && (
          <span className="page-tools">
            {pages > 0 && (
              <button type="button" className="button small" aria-label={TEXT.detail.previous} disabled={page <= 1} onClick={() => turn(-1)}>
                ‹
              </button>
            )}
            <span role="status" aria-label={DW.pageOf}>
              {pages > 0 ? TEXT.detail.page(page, pages) : DW.pageNo(page)}
            </span>
            {pages > 0 && (
              <button type="button" className="button small" aria-label={TEXT.detail.next} disabled={page >= pages} onClick={() => turn(1)}>
                ›
              </button>
            )}
            <button type="button" className="button small" disabled={at === 0} onClick={() => setZoom(ZOOMS[at - 1])}>
              {TEXT.detail.smaller}
            </button>
            <span className="note" role="status">
              {DW.fitted[at]}
            </span>
            <button type="button" className="button small" disabled={at === ZOOMS.length - 1} onClick={() => setZoom(ZOOMS[at + 1])}>
              {TEXT.detail.larger}
            </button>
          </span>
        )}
      </div>
      {view.files.length > 1 && (
        <div className="page-also">
          <span>{DW.alsoOn}</span>
          {view.files.map((other, n) =>
            n === which ? null : (
              <button key={other.document} type="button" className="link" onClick={() => choose(n)}>
                {other.name}
              </button>
            ),
          )}
        </div>
      )}
      {!known && <p className="note page-note">{DW.noPlace}</p>}
      {known && file.there && table === null && lineAt !== null && lineAt !== page && (
        <p className="note page-note">
          {DW.lineOn(lineAt)}{' '}
          <button type="button" className="link" onClick={() => setPage(lineAt)}>
            {DW.goToLine}
          </button>
        </p>
      )}
      <div className="page-body">
        {!file.there ? (
          <p className="note page-note">{CODES.document_missing}</p>
        ) : table !== null ? (
          <Sheet file={file} row={table} />
        ) : (
          <Pages pictures={pictures} file={file} page={page} zoom={zoom} said={said(file, page)} />
        )}
      </div>
    </section>
  );
}
