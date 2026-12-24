// The split dialog (W3 section 4.3): in percent for any number of payments, in dollars for one.
// The preview rounds as the app does; the note prints the app's own figures.
import { useEffect, useId, useRef, useState, type KeyboardEvent, type ReactNode } from 'react';
import { useHold } from '../../books';
import { StoreButton } from '../../Click';
import { cents, dollars, share } from '../../format';
import type { Shown, Split as Sent, UseWord, YearView } from '../../ipc';
import { TEXT } from '../../messages';
import { useUnsaved } from './draft';
import { accountName, moneyOf } from './order';
import { categories } from './Use';
import { SHOP } from './words';

const T = TEXT.review;
const MOST = 8;

/** "33.33" in hundredths of a percent; `null` outside 0.01 to 99.99. */
function percent(text: string): number | null {
  if (!/^\d{1,2}(\.\d{1,2})?$/.test(text.trim())) return null;
  const hundredths = Math.round(Number(text) * 100);
  return hundredths > 0 ? hundredths : null;
}

/** "$1,234.50" in cents, without a sign. */
function typedCents(text: string): number | null {
  const plain = text.trim().replace(/^\$\s*/, '');
  return /^(\d{1,3}(,\d{3})+|\d+)(\.\d{1,2})?$/.test(plain) ? cents(plain.replaceAll(',', '')) : null;
}

type Props = {
  charges: Shown[];
  year: YearView | null;
  typed: Record<string, string>;
  chose: Record<string, string>;
  type: (field: string, text: string) => void;
  pick: (fields: Record<string, string>) => void;
  /** The category chosen in the pane, to start with. */
  category: string;
  busy: boolean;
  /** While the other year is asked about, the form has no buttons of its own. */
  asking: boolean;
  save: (split: Sent, reason: string) => void;
  close: () => void;
  /** What became of the click. */
  children: ReactNode;
};

export function Split(props: Props) {
  const { charges, year, typed, chose, type, pick, busy, asking, save, close, children } = props;
  const title = useId();
  const box = useRef<HTMLFormElement>(null);
  useHold(true);
  useUnsaved(Object.values(typed).some(Boolean));
  useEffect(() => box.current?.querySelector<HTMLElement>('input[type=text]')?.focus(), []);

  const one = charges.length === 1;
  const dollarsMode = one && chose.mode === 'dollars';
  const total = moneyOf(charges).total;
  const reason = (typed.why ?? '').trim();
  const list = categories(year, total < 0);
  const known = (id: string) => (list.some((c) => c.id === id) ? id : '');

  // Held here as well: an emptied field must stay empty, and the keeper drops an empty draft.
  const [shareText, setShare] = useState(typed.share ?? '50');
  const hundredths = percent(shareText);
  const cat = known(chose.splitCat ?? props.category);
  const business = hundredths === null ? 0 : charges.reduce((n, c) => n + share(cents(c.amount), hundredths), 0);
  const plain = (n: number) => dollars(Math.abs(n));

  const count = Math.min(MOST, Number(chose.parts) || 2);
  const parts = Array.from({ length: count }, (_, i) => ({
    used: (chose[`use${i}`] ?? '') as UseWord | '',
    category: known(chose[`cat${i}`] ?? ''),
    to: chose[`to${i}`] ?? '',
    cents: typedCents(typed[`amount${i}`] ?? ''),
  }));
  const left = Math.abs(total) - parts.reduce((n, p) => n + (p.cents ?? 0), 0);
  const whole = parts.every((p) => p.cents && p.used && (p.used !== 'business' || p.category) && (p.used !== 'transfer' || p.to));

  const ready = !!reason && (dollarsMode ? whole && left === 0 : hundredths !== null && !!cat);
  function send() {
    if (!ready || busy) return;
    if (!dollarsMode) return save({ percent: { percent: hundredths!, category: cat } }, reason);
    const sign = total < 0 ? '-' : '';
    save(
      {
        parts: parts.map((p) => ({
          used: p.used as UseWord,
          ...(p.used === 'business' ? { category: p.category } : {}),
          ...(p.used === 'transfer' ? { to: p.to === 'unknown' ? [] : [p.to] } : {}),
          amount: `${sign}${Math.floor(p.cents! / 100)}.${String(p.cents! % 100).padStart(2, '0')}`,
        })),
      },
      reason,
    );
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

  const select = (label: string, value: string, field: string, options: [string, string][]) => (
    <select aria-label={label} value={value} onChange={(e) => pick({ [field]: e.target.value })}>
      <option value="">{SHOP.chooseOne}</option>
      {options.map(([id, name]) => (
        <option key={id} value={id}>
          {name}
        </option>
      ))}
    </select>
  );
  const catOptions = list.map((c): [string, string] => [c.id, c.name]);
  const text = (label: string, field: string, value: string, also?: (text: string) => void) => (
    <label className="field">
      <span>{label}</span>
      <input
        type="text"
        value={value}
        onChange={(e) => {
          also?.(e.target.value);
          type(field, e.target.value);
        }}
      />
    </label>
  );

  return (
    <div className="shade">
      <form
        ref={box}
        className="split"
        role="dialog"
        aria-modal="true"
        aria-labelledby={title}
        onKeyDown={keys}
        onSubmit={(e) => {
          e.preventDefault();
          send();
        }}
      >
        <h3 id={title}>{T.splitTitle}</h3>
        {one && (
          <div className="buttons">
            {[
              ['percent', T.inPercent],
              ['dollars', T.inDollars],
            ].map(([mode, label]) => (
              <label key={mode} className="choice">
                <input type="radio" name={`${title} mode`} checked={dollarsMode === (mode === 'dollars')} onChange={() => pick({ mode })} />
                {label}
              </label>
            ))}
          </div>
        )}
        {dollarsMode ? (
          <>
            {parts.map((p, i) => (
              <fieldset key={i}>
                <legend>{T.part(i + 1)}</legend>
                {select(SHOP.partUse(i + 1), p.used, `use${i}`, Object.entries(SHOP.uses))}
                {p.used === 'business' && select(SHOP.partCategory(i + 1), p.category, `cat${i}`, catOptions)}
                {p.used === 'transfer' &&
                  select(SHOP.partAccount(i + 1), p.to, `to${i}`, [
                    ...(year?.accounts ?? []).map((a): [string, string] => [a.id, accountName(year, a.id)]),
                    ['unknown', T.unknownAccount],
                  ])}
                <input type="text" inputMode="decimal" aria-label={SHOP.partAmount(i + 1)} value={typed[`amount${i}`] ?? ''} onChange={(e) => type(`amount${i}`, e.target.value)} />
              </fieldset>
            ))}
            {count < MOST && (
              <button type="button" className="link" onClick={() => pick({ parts: String(count + 1) })}>
                {T.addPart}
              </button>
            )}
            <p className="sum">{left < 0 ? SHOP.tooMuch(plain(left)) : T.leftToGive(plain(left))}</p>
          </>
        ) : (
          <>
            {text(T.businessShare, 'share', shareText, setShare)}
            {hundredths === null ? (
              <p className="sum">{T.shareRange}</p>
            ) : (
              <p className="sum">{T.splitSum(plain(business), plain(total - business), plain(total))}</p>
            )}
            {!one && <p className="note">{T.eachThisWay}</p>}
            <label className="field">
              <span>{T.category}</span>
              {select(T.category, cat, 'splitCat', catOptions)}
            </label>
          </>
        )}
        {text(T.why, 'why', typed.why ?? '')}
        {children}
        {!asking && (
          <div className="buttons end">
            <button type="button" className="button" onClick={close}>
              {T.cancel}
            </button>
            <StoreButton of="split" type="submit" className="button primary" disabled={busy || !ready}>
              {T.saveSplit}
            </StoreButton>
          </div>
        )}
      </form>
    </div>
  );
}
