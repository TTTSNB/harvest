// "Your categories" (W3 section 8.2): each with its name, its kind and its payments in the year at
// the top. A kind that is changed moves the whole category to another total in every year, so
// `Click` asks about a year he has begun, and the note names what it is now. A category cannot be
// removed.
import { useId, useRef, useState } from 'react';
import { useBook, useBooks } from '../../books';
import { Outcome, StoreButton, useClick, useForm } from '../../Click';
import * as ipc from '../../ipc';
import type { CategoryKind, YearView } from '../../ipc';
import { TEXT } from '../../messages';
import { useDraft, useUnsaved } from '../review/draft';
import { Block, Ready } from './Block';
import { SET } from './words';

type Category = YearView['categories'][number];
type Editing = { id: string; how: 'name' | 'kind' } | null;
const KINDS: CategoryKind[] = ['expense', 'income', 'not_counted'];

/** How many payments are filed under each category in the year; the records' places say it. */
const countsOf = (year: YearView) => new Map(year.places.filter((p) => p.place.kind === 'business' && p.place.id).map((p) => [p.place.id!, p.count]));

function Row({ category, count, year, shops, editing, edit, close }: { category: Category; count: number; year: number; shops: string[]; editing: Editing; edit: (how: 'name' | 'kind') => void; close: () => void }) {
  const { busy, send } = useClick();
  const [field, group] = [useId(), useId()];
  const nameForm = `category-name:${category.id}`;
  const kindForm = `category-kind:${category.id}`;
  const key = { code: 'category', first: category.id };
  const { typed, chose, type, pick } = useDraft(key);
  const naming = editing?.id === category.id && editing.how === 'name';
  const kinding = editing?.id === category.id && editing.how === 'kind';
  const name = (typed.name ?? '').trim();
  const kind = chose.kind as CategoryKind | undefined;
  useUnsaved(naming && !!typed.name, TEXT.screens.settings);
  const { asking: askingKind } = useForm(kindForm);
  const { asking: askingName } = useForm(nameForm);

  function rename() {
    void send({
      form: nameForm,
      what: SET.renameWhat(category.name, name),
      saved: async () => {
        const found = await ipc.year(year);
        return 'categories' in found && found.categories.some((c) => c.id === category.id && c.name === name);
      },
      effect: false,
      undo: false,
      line: SET.renamed(name),
      after: () => {
        type('name', '');
        close();
      },
      send: (on) => ipc.rename(category.id, name, on),
    });
  }
  function change() {
    if (!kind) return;
    void send({
      form: kindForm,
      what: SET.kindWhat(category.name, kind),
      saved: async () => {
        const found = await ipc.year(year);
        return 'categories' in found && found.categories.some((c) => c.id === category.id && c.kind === kind);
      },
      effect: false,
      undo: false,
      line: SET.kindNow(category.name, kind, category.kind),
      buttons: () => [{ label: SET.change, run: () => edit('kind') }],
      after: () => {
        pick({ kind: '' });
        close();
      },
      send: (on) => ipc.categoryKind(category.id, kind, on),
    });
  }

  return (
    <li className="category">
      <div className="category-head">
        <p className="account-name">{category.name}</p>
        <p>{SET.kinds[category.kind]}</p>
        <p className="note">{SET.payments(count, year)}</p>
      </div>
      <div className="buttons">
        {!naming && (
          <button type="button" className="button small" aria-label={SET.changeNameOf(category.name)} onClick={() => edit('name')}>
            {SET.changeName}
          </button>
        )}
        {!kinding && (
          <button type="button" className="button small" aria-label={SET.changeKindOf(category.name)} onClick={() => edit('kind')}>
            {SET.changeKind}
          </button>
        )}
      </div>
      {naming && (
        <div className="field">
          <label htmlFor={field}>{SET.name}</label>
          <input id={field} type="text" value={typed.name ?? ''} placeholder={category.name} onChange={(e) => type('name', e.target.value)} />
          {!askingName && (
            <div className="buttons">
              <StoreButton of="name" className="button small" disabled={busy || !name || name === category.name} onClick={rename}>
                {SET.saveName}
              </StoreButton>
              <button type="button" className="button small" onClick={close}>
                {TEXT.review.cancel}
              </button>
            </div>
          )}
        </div>
      )}
      <Outcome form={nameForm} />
      {kinding && (
        <fieldset className="kind-form">
          <legend>{SET.kindField}</legend>
          <div role="radiogroup" aria-labelledby={group} className="account-choices">
            <span id={group} className="away">
              {SET.changeKindOf(category.name)}
            </span>
            {KINDS.map((value) => (
              <label key={value} className="choice">
                <input type="radio" name={group} checked={kind === value} disabled={value === category.kind} onChange={() => pick({ kind: value })} />
                {SET.kinds[value]}
              </label>
            ))}
          </div>
          {kind && <p className="effect">{SET.moves(category.name, kind, count, year)}</p>}
          {kind && shops.length > 0 && <p className="note">{SET.ruleInto(shops)}</p>}
          {!askingKind && (
            <div className="buttons">
              <StoreButton of={`kind ${kind ?? ''}`} className="button small primary" disabled={busy || !kind} onClick={change}>
                {SET.saveKind}
              </StoreButton>
              <button type="button" className="button small" onClick={close}>
                {TEXT.review.cancel}
              </button>
            </div>
          )}
        </fieldset>
      )}
      <Outcome form={kindForm} />
    </li>
  );
}

export function Categories() {
  const year = useBook('year');
  const rules = useBook('rules');
  const { year: at } = useBooks();
  const head = useRef<HTMLHeadingElement>(null);
  const [editing, setEditing] = useState<Editing>(null);
  return (
    <Block title={SET.categories} note={SET.categoriesNote} head={head}>
      <Ready of={[year]}>
        {() => {
          const counts = countsOf(year.data!);
          const all = year.data!.categories;
          return (
            <>
              {all.length ? (
                <ul className="category-list">
                  {all.map((c) => (
                    <Row
                      key={c.id}
                      category={c}
                      count={counts.get(c.id) ?? 0}
                      shops={[...new Set((rules.data ?? []).filter((r) => r.category === c.id).map((r) => r.text ?? SET.aShop))]}
                      year={at}
                      editing={editing}
                      edit={(how) => setEditing({ id: c.id, how })}
                      close={() => {
                        setEditing(null);
                        head.current?.focus();
                      }}
                    />
                  ))}
                </ul>
              ) : (
                <p>{SET.noCategories}</p>
              )}
              <p className="note">{SET.cannotRemove}</p>
            </>
          );
        }}
      </Ready>
    </Block>
  );
}
