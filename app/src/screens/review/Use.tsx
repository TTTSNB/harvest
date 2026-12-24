// The list of what a payment can be filed under (W3 section 4.3), and the form for a new category.
import { useId } from 'react';
import { StoreButton } from '../../Click';
import type { CategoryKind, Used, YearView } from '../../ipc';
import { TEXT } from '../../messages';
import { accountName } from './order';
import { SHOP } from './words';

const T = TEXT.review;

/** Costs first, or income for money that came in; his own overview last. */
export function categories(year: YearView | null, received: boolean) {
  const order: CategoryKind[] = received ? ['income', 'expense', 'not_counted'] : ['expense', 'income', 'not_counted'];
  return [...(year?.categories ?? [])].sort((a, b) => order.indexOf(a.kind) - order.indexOf(b.kind));
}

/** What the list and "Which account?" say together; nothing until both are said. */
export function usedOf(year: YearView | null, use: string, to: string): Used | null {
  if (use.startsWith('cat:')) {
    const category = use.slice(4);
    return year?.categories.some((c) => c.id === category) ? { used: 'business', category } : null;
  }
  if (use === 'transfer') return to ? { used: 'transfer', to: to === 'unknown' ? [] : [to] } : null;
  return use === 'set_aside' ? { used: 'set_aside' } : null;
}

type Props = {
  year: YearView | null;
  received: boolean;
  use: string;
  to: string;
  pick: (fields: Record<string, string>) => void;
};

export function Use({ year, received, use, to, pick }: Props) {
  const [under, which] = [useId(), useId()];
  return (
    <>
      <div className="field">
        <label htmlFor={under}>{T.fileUnder}</label>
        <select id={under} value={use} onChange={(e) => pick({ use: e.target.value || 'none', to: '' })}>
          <option value="">{SHOP.chooseOne}</option>
          {categories(year, received).map((c) => (
            <option key={c.id} value={`cat:${c.id}`}>
              {c.name}
            </option>
          ))}
          <option value="add">{T.addCategory}</option>
          <option disabled>{SHOP.line}</option>
          <option value="transfer">{T.moved}</option>
          <option value="set_aside">{T.notAgain}</option>
        </select>
      </div>
      {use === 'transfer' && (
        <div className="field">
          <label htmlFor={which}>{T.whichAccount}</label>
          <select id={which} value={to} onChange={(e) => pick({ to: e.target.value })}>
            <option value="">{SHOP.chooseOne}</option>
            {year?.accounts.map((a) => (
              <option key={a.id} value={a.id}>
                {accountName(year, a.id)}
              </option>
            ))}
            <option value="unknown">{T.unknownAccount}</option>
          </select>
        </div>
      )}
      {use === 'set_aside' && <p className="note">{T.notAgainNote}</p>}
    </>
  );
}

type NewProps = {
  name: string;
  kind: string;
  type: (name: string) => void;
  pickKind: (kind: string) => void;
  busy: boolean;
  add: (name: string, kind: CategoryKind) => void;
};

export function NewCategory({ name, kind, type, pickKind, busy, add }: NewProps) {
  const [field, group] = [useId(), useId()];
  const ready = name.trim() !== '' && kind !== '';
  return (
    <form
      className="new-category"
      onSubmit={(e) => {
        e.preventDefault();
        if (ready && !busy) add(name.trim(), kind as CategoryKind);
      }}
    >
      <div className="field">
        <label htmlFor={field}>{T.name}</label>
        <input id={field} type="text" value={name} onChange={(e) => type(e.target.value)} />
      </div>
      <fieldset>
        <legend>{T.whatIsIt}</legend>
        {(Object.keys(T.kinds) as CategoryKind[]).map((value) => (
          <label key={value} className="choice">
            <input type="radio" name={group} checked={kind === value} onChange={() => pickKind(value)} />
            {T.kinds[value]}
          </label>
        ))}
      </fieldset>
      <StoreButton of="add" type="submit" className="button" disabled={busy || !ready}>
        {T.add}
      </StoreButton>
    </form>
  );
}
