// Mending a value (W3 section 7.2): what it was, what it will be and what it is, before he stores it.
// An amount and a day are one correction; a category is a filing of its own, so a change of both
// kinds is two steps, each with its click. A sign that would turn is asked about first, in words.
import { useEffect, useId, useRef, useState, type KeyboardEvent } from 'react';
import { useBooks, useHold } from '../../books';
import { Outcome, StoreButton, useClick, useForm, type Request } from '../../Click';
import { cents, isoDate, shownAmount } from '../../format';
import { correct, detail, type DetailView } from '../../detailIpc';
import * as ipc from '../../ipc';
import type { CategoryKind } from '../../ipc';
import { CODES, TEXT } from '../../messages';
import { useDraft } from '../review/draft';
import { NewCategory, Use, usedOf } from '../review/Use';
import { plain, type Names, type Row } from '../transactions/rows';
import { DW, type Way } from './words';

const T = TEXT.detail;
const ISO = /^\d{4}-\d{2}-\d{2}$/;

/** `'sign'`: typed with a sign, which is asked about in words instead. */
function parse(text: string): number | 'sign' | null {
  const plainText = text.trim().replace(/^\$\s*/, '');
  if (/^[-+\u2212]/.test(plainText)) return 'sign';
  // Over 12 digits a number loses its exactness before the core sees it.
  const fits = /^(\d{1,3}(,\d{3})+|\d+)(\.\d{1,2})?$/.test(plainText) && plainText.replace(/[^\d.].*|\..*|,/g, '').length <= 12;
  return fits ? cents(plainText.replaceAll(',', '')) : null;
}

export const formOf = (charge: string) => `detail:${charge}:change`;
/** Where what he typed here is kept. */
export const mendKey = (charge: string) => ({ code: 'detail', first: charge });

type Props = {
  view: DetailView;
  row: Row;
  names: Names;
  year: ipc.YearView | null;
  close: () => void;
  /** To another payment's page, as the core names it. */
  open: (charge: string) => void;
  go: (to: 'settings') => void;
  /** Opens the split dialog, as the note after a new amount on a split payment offers. */
  split: () => void;
};

export function Mend({ view, row, names, year, close, open, go, split }: Props) {
  const key = mendKey(view.id);
  const form = formOf(view.id);
  const { typed, chose, type, pick } = useDraft(key);
  const { busy, send } = useClick();
  const { asking, refused } = useForm(form);
  const { year: at } = useBooks();
  const latest = useRef(year);
  latest.current = year;
  const box = useRef<HTMLFormElement>(null);
  const title = useId();
  useHold(true);
  useEffect(() => box.current?.querySelector<HTMLElement>('input[type=text]')?.focus(), []);

  const received = cents(view.amount) < 0;
  const was: Way = received ? 'received' : 'paid';
  const now: Way = received ? 'paid' : 'received';
  const shop = row.shop;

  // Held here as well: an emptied field must stay empty, and the keeper drops an empty draft.
  const [amountText, setAmount] = useState(typed.amount || plain(Math.abs(cents(view.amount))));
  const [reasonText, setReason] = useState(typed.why ?? '');
  const day = typed.day || view.date;
  // Money counted at another row has its amount there: nothing of it is offered here.
  const partner = view.pieces.length > 0 && view.pieces.every((p) => p.place.kind === 'twin' && p.partner) ? view.pieces[0].partner : undefined;
  const parsed = partner ? Math.abs(cents(view.amount)) : parse(amountText);
  // The direction he chose is kept as what he chose, never as a turn of whatever the payment is now:
  // once it is stored the payment is that way, and nothing is left to turn.
  const way: Way = !partner && (chose.way === 'paid' || chose.way === 'received') ? chose.way : was;
  const turned = way !== was;
  const asked = chose.ask === '1';
  const money = typeof parsed === 'number' ? parsed : null;
  // The records sign money paid positive and money received negative.
  const signed = money === null ? null : (way === 'received' ? -1 : 1) * money;
  const amountChanged = signed !== null && signed !== cents(view.amount);
  const dayChanged = ISO.test(day) && day !== view.date;
  const piece = view.pieces.length === 1 && view.pieces[0].place.kind === 'business' ? view.pieces[0] : null;
  const first = piece?.place.id ? `cat:${piece.place.id}` : '';
  const use = chose.use && chose.use !== 'none' ? chose.use : first;
  const to = chose.to ?? '';
  const used = usedOf(year, use, to);
  const categoryChanged = use !== '' && use !== 'add' && use !== first;
  const unfinished = categoryChanged && used === null;
  const reason = reasonText.trim();
  const needsReason = amountChanged || dayChanged;
  const changed = amountChanged || dayChanged || categoryChanged;
  const ready = !busy && !asking && !asked && parsed !== 'sign' && money !== null && changed && !unfinished && (!needsReason || !!reason);

  // The button he pressed is gone once the question stands in its place: focus goes to what replaced
  // it, or Escape and Tab would be lost outside the dialog.
  const turnArea = useRef<HTMLDivElement>(null);
  const opened = useRef(true);
  useEffect(() => {
    if (opened.current) opened.current = false;
    else turnArea.current?.querySelector<HTMLElement>('button')?.focus();
  }, [chose.way, chose.ask]);

  // A direction kept by an earlier version of this page was a turn of whatever the payment then was:
  // it is dropped, not read.
  useEffect(() => {
    if (chose.turn) pick({ turn: '' });
  }, [chose.turn, pick]);

  // A turned sign the core refused is asked about once, as one the page saw itself.
  const askedFor = useRef<unknown>(null);
  useEffect(() => {
    if (refused?.code !== 'turned' || askedFor.current === refused) return;
    askedFor.current = refused;
    if (!turned) pick({ ask: '1' });
  }, [refused, turned, pick]);

  const categoryName = (value: string) =>
    value.startsWith('cat:') ? (names.categories.get(value.slice(4))?.name ?? DW.thatCategory) : value === 'transfer' ? TEXT.review.moved : TEXT.review.notAgain;
  const sum = (cents_: number) => shownAmount(plain(cents_)).text;
  const lines: string[] = [];
  if (amountChanged) lines.push(DW.was(T.amount, shownAmount(view.amount).text, sum(signed)));
  if (turned) lines.push(DW.was(DW.direction, DW.money(was), DW.money(way)));
  if (dayChanged) lines.push(DW.was(T.day, isoDate(view.date), isoDate(day)));
  if (dayChanged && day.slice(0, 4) !== view.date.slice(0, 4)) lines.push(DW.leavesYear(Number(view.date.slice(0, 4)), Number(day.slice(0, 4))));
  if (categoryChanged && !unfinished) lines.push(DW.was(T.category, row.category, categoryName(use)));
  const many = view.pieces.length > 1;
  if (categoryChanged && !unfinished && many) lines.push(DW.splitEnds);
  if (amountChanged && !categoryChanged) {
    // Only his own filing is certain to hold after a new amount; the rest is filed again by the core.
    if (many) lines.push(DW.splitGone);
    else if (piece?.step === 'filed') lines.push(DW.was(DW.counted(piece.place.name ?? row.category), shownAmount(piece.amount).text, sum(signed)));
    else if (piece) lines.push(DW.refiles);
  }
  const printed = cents(view.printed.amount);

  /** What is saved is told by looking at the payment again, when the answer did not come. */
  const stands = (check: (v: DetailView) => boolean) => async () => {
    const v = await detail(view.id);
    return !('code' in v) && check(v);
  };

  function save() {
    if (!ready) return;
    const mend = { ...(amountChanged ? { amount: plain(signed) } : {}), ...(dayChanged ? { date: day } : {}) };
    const payee = (typed.payee ?? '').trim() || view.payee;
    const after = amountChanged && many && !categoryChanged ? { buttons: () => [{ label: T.split, run: split }] } : {};
    const parts = [amountChanged && DW.theAmount, dayChanged && DW.theDay].filter((p): p is string => !!p);
    const fileStep: Request | null =
      categoryChanged && used
        ? {
            form,
            what: DW.changeWhat(shop),
            line: DW.filedLine(shop, categoryName(use)),
            saved: stands((v) => v.pieces.length > 0 && v.pieces.every((p) => (used.used === 'business' ? p.place.id === used.category : p.place.kind === ({ transfer: 'moved', set_aside: 'set_aside' } as Record<string, string>)[used.used]))),
            keys: [key],
            then: close,
            // What the first step stored is said where this one is stopped or refused.
            ...(parts.length ? { partly: DW.partly(parts) } : {}),
            send: (on) => ipc.file([view.id], used, on, payee),
          }
        : null;
    const mendStep: Request | null =
      Object.keys(mend).length > 0
        ? {
            form,
            what: DW.changeWhat(shop),
            line: DW.changedLine(shop, ...(amountChanged ? [sum(signed)] : []), ...(dayChanged ? [isoDate(day)] : [])),
            saved: stands((v) => (!mend.amount || cents(v.amount) === cents(mend.amount)) && (!mend.date || v.date === mend.date)),
            ...(fileStep
              ? {
                  next: fileStep,
                  // What is stored leaves the draft at once: only the category is left to try again.
                  then: () => {
                    setReason('');
                    setAmount(plain(Math.abs(signed ?? 0)));
                    for (const field of ['amount', 'day', 'why']) type(field, '');
                    pick({ way: '', ask: '' });
                  },
                }
              : { keys: [key], then: close, ...after }),
            send: (on) => correct(view.id, mend, reason, on, turned ? true : undefined),
          }
        : null;
    void send((mendStep ?? fileStep)!);
  }

  function keys(event: KeyboardEvent) {
    if (event.key === 'Escape') {
      event.preventDefault();
      event.stopPropagation();
      close();
    }
    if (event.key !== 'Tab') return;
    const all = [...box.current!.querySelectorAll<HTMLElement>('input:not(:disabled), select:not(:disabled), button:not(:disabled)')];
    const end = event.shiftKey ? all[0] : all[all.length - 1];
    if (document.activeElement !== end) return;
    event.preventDefault();
    all[event.shiftKey ? all.length - 1 : 0].focus();
  }

  function add(name: string, kind: CategoryKind) {
    let made = '';
    void send({
      form,
      what: DW.changeWhat(shop),
      undo: false,
      line: (_, answer) => ((made = String(answer.id ?? '')), DW.newCategory(name, TEXT.review.kinds[kind].toLowerCase())),
      buttons: () => [{ label: T.change, run: () => go('settings') }],
      saved: async () => {
        const now = await ipc.year(at);
        return !('code' in now) && now.categories.some((c) => c.name === name);
      },
      then: () => {
        // After a fault the click did not say which it is made: it is found by its name.
        const found = made || latest.current?.categories.find((c) => c.name === name)?.id;
        pick({ use: found ? `cat:${found}` : 'none' });
        type('catName', '');
      },
      send: (on) => ipc.category(name, kind, on),
    });
  }

  const wrong = parsed === 'sign' ? DW.noSign : money === null ? DW.notAmount : null;
  return (
    <div className="shade">
      <form
        ref={box}
        className="split mend"
        role="dialog"
        aria-modal="true"
        aria-labelledby={title}
        onKeyDown={keys}
        onSubmit={(e) => {
          e.preventDefault();
          save();
        }}
      >
        <h3 id={title}>{DW.changeTitle}</h3>
        <p className="note">{DW.changeSub(shop, isoDate(view.date), shownAmount(view.printed.amount).text)}</p>
        {partner && (
          <div className="turn">
            <p>{CODES.counted_elsewhere}</p>
            <button type="button" className="button small" onClick={() => open(partner.id)}>
              {DW.goRow}
            </button>
          </div>
        )}
        {!partner && (
          <>
          <label className="field">
            <span>{T.amount}</span>
            <input
              type="text"
              inputMode="decimal"
              value={amountText}
              onChange={(e) => {
                setAmount(e.target.value);
                type('amount', e.target.value);
              }}
            />
          </label>
          {wrong && <p className="error">{wrong}</p>}
          <div ref={turnArea}>
            {asked ? (
              <div className="turn">
                <p>
                  <strong>{DW.turnAsk(was, now)}</strong>
                </p>
                <div className="buttons">
                  <button type="button" className="button small" onClick={() => pick({ way: now, ask: '' })}>
                    {DW.turnYes(now)}
                  </button>
                  <button type="button" className="button small" onClick={() => pick({ ask: '' })}>
                    {DW.turnNo(was)}
                  </button>
                </div>
              </div>
            ) : turned ? (
              <p className="turn">
                {DW.turnWill(way)}{' '}
                <button type="button" className="link" onClick={() => pick({ way: '' })}>
                  {DW.turnBack(was)}
                </button>
              </p>
            ) : (
              <button type="button" className="link" onClick={() => pick({ ask: '1' })}>
                {DW.turnTo(now)}
              </button>
            )}
          </div>
          </>
        )}
        <label className="field">
          <span>{T.day}</span>
          <input type="date" min="2000-01-01" value={day} onChange={(e) => type('day', e.target.value)} />
        </label>
        <Use year={year} received={received} use={use} to={to} pick={pick} />
        {use === 'add' && (
          <NewCategory
            name={typed.catName ?? ''}
            kind={chose.catKind ?? ''}
            type={(text) => type('catName', text)}
            pickKind={(kind) => pick({ catKind: kind })}
            busy={busy}
            add={add}
          />
        )}
        {changed && (
          <section aria-labelledby={`${title}-changes`} className="changes">
            <h4 id={`${title}-changes`}>{DW.changes}</h4>
            {lines.map((text) => (
              <p key={text}>{text}</p>
            ))}
          </section>
        )}
        <label className="field">
          <span>{T.reason}</span>
          <input
            type="text"
            value={reasonText}
            onChange={(e) => {
              setReason(e.target.value);
              type('why', e.target.value);
            }}
          />
        </label>
        <p className="note">{T.keptBeside}</p>
        {money !== null && signed !== null && signed !== printed && (
          <p className="differs">{T.differs(shownAmount(view.printed.amount).text, sum(signed))}</p>
        )}
        {needsReason && !reason && <p className="note">{DW.sayWhy}</p>}
        {needsReason && categoryChanged && <p className="note">{T.twoSteps}</p>}
        {!changed && !unfinished && wrong === null && <p className="note">{DW.nothingChanged}</p>}
        {unfinished && <p className="note">{DW.chooseAccount}</p>}
        {refused?.code === 'payee' && (
          <label className="field">
            <span>{TEXT.review.payeeField}</span>
            <input type="text" value={typed.payee ?? ''} onChange={(e) => type('payee', e.target.value)} />
          </label>
        )}
        <Outcome form={form} />
        {refused?.code === 'counted_elsewhere' && refused.charge && (
          <button type="button" className="button small" onClick={() => open(refused.charge!)}>
            {DW.goRow}
          </button>
        )}
        {!asking && (
          <div className="buttons end">
            <button type="button" className="button" onClick={close}>
              {T.cancel}
            </button>
            <StoreButton of="mend" type="submit" className="button primary" disabled={!ready}>
              {T.save}
            </StoreButton>
          </div>
        )}
      </form>
    </div>
  );
}
