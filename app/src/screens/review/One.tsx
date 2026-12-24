// One payment to file by hand (W3 section 4.2): a check with its payee, a payment the statement
// gives no name for, and one that no paper will show. The choices are those of a shop; there is
// never an "Always", because one payment is no shop.
import { invoke } from '@tauri-apps/api/core';
import { useId, useRef, useState } from 'react';
import { useBooks } from '../../books';
import { Outcome, StoreButton } from '../../Click';
import { cents } from '../../format';
import * as ipc from '../../ipc';
import type { CategoryKind, Filed, Sorting, Split as Sent, Used } from '../../ipc';
import { TEXT, codeText } from '../../messages';
import { useUnsaved } from './draft';
import { figures, gained } from './filed';
import { filingName, read } from './order';
import { DecideLater, PaneHead, Payments } from './Pane';
import { SINGLE } from './singleWords';
import { Split } from './Split';
import { useAnswer, type Props } from './useAnswer';
import { NewCategory, Use, usedOf } from './Use';
import { SHOP, WORDS } from './words';

const T = TEXT.review;
const PERSONAL: Used = { used: 'personal' };
const MOVED: Used = { used: 'transfer', to: [] };

/** `split` takes the payee of a check, which a part that is a cost needs. The field is new in the core
    (branch w3/core-more); `ipc.split` does not carry it yet. */
const splitOf = (charges: string[], split: Sent, reason: string, payee: string | undefined, on: Sorting) =>
  invoke<Filed>('split', { charges, split, reason, ...(payee ? { payee } : {}), on });

type Mode = 'payee' | 'no_name' | 'no_paper';

export function FileOne(props: Props & { mode: Mode }) {
  const { row, tools, mode } = props;
  const { year } = tools;
  const charge = row.items![0].charges![0];
  const books = useBooks();
  const { form, busy, send, asking, typed, chose, type, pick, common } = useAnswer(props, false);
  const catForm = `category:${form}`;
  const [splitting, setSplitting] = useState(false);
  const [main, splitButton, why, splitWhy] = [useRef<HTMLButtonElement>(null), useRef<HTMLButtonElement>(null), useId(), useId()];

  const use = chose.use ?? '';
  const used = usedOf(year, use, chose.to ?? '');
  const payee = (typed.payee ?? '').trim();
  const reason = mode === 'payee' && !payee ? SINGLE.payeeMissing : !used ? SHOP.chooseFirst : '';
  useUnsaved(!!typed.payee || (use === 'add' && !!typed.name));
  const filing = (how: Used) => (how.used === 'transfer' ? T.moved : filingName(year, how.used, how.category));
  // A part that is a cost needs the name, and the core refuses without it.
  const splitReason = mode === 'payee' && !payee ? SINGLE.payeeMissing : '';
  const mainLabel = mode === 'payee' ? T.fileCheck : mode === 'no_paper' ? T.fileIt : T.fileN(1);
  const lastAnswers = () => (window.innerWidth <= 1150 ? [{ label: T.lastAnswers, run: tools.showAnswers }] : []);

  function fileAs(how: Used, what = SHOP.fileAs(T.fileN(1), filing(how))) {
    void send({
      ...common(),
      what,
      line: (changed) => {
        const done = figures(changed, books.year, [how], [charge]);
        return T.filedUnder(done.count, done.amount, filing(how));
      },
      buttons: lastAnswers,
      send: (on) => ipc.file([charge.id], how, on, payee || undefined),
    });
  }

  function split(parts: Sent, reasonGiven: string) {
    const uses: Used[] = 'percent' in parts ? [{ used: 'business', category: parts.percent.category }] : parts.parts.filter((p) => p.used === 'business');
    const after = common();
    void send({
      ...after,
      what: SHOP.splitOf(T.fileN(1)),
      line: (changed) => {
        const business = gained(changed, books.year, uses);
        const personal = gained(changed, books.year, [PERSONAL]);
        return business.count || personal.count ? SHOP.splitDone(read(business.total), read(personal.total)) : SHOP.splitSaved;
      },
      buttons: lastAnswers,
      then: () => {
        setSplitting(false);
        after.then();
      },
      send: (on) => splitOf([charge.id], parts, reasonGiven, payee || undefined, on),
    });
  }

  function addCategory(name: string, kind: CategoryKind) {
    let made = '';
    void send({
      form: catForm,
      what: SHOP.addCategoryOf(name),
      saved: async () => {
        const now = await ipc.year(books.year);
        return 'categories' in now && now.categories.some((c) => c.name === name);
      },
      effect: false,
      undo: false,
      line: T.newCategory(name, kind),
      buttons: () => [{ label: T.change, run: tools.settings }],
      after: () => {
        type('name', '');
        pick({ kind: '', ...(made ? { use: `cat:${made}` } : {}) });
      },
      send: async (on) => {
        const answer = await ipc.category(name, kind, on);
        if ('id' in answer) made = answer.id ?? '';
        return answer;
      },
    });
  }

  /** The two parts of a payment that was partly a cost and partly moved: filled in, to be completed. */
  function partly() {
    pick({ mode: 'dollars', use0: 'business', use1: 'transfer' });
    setSplitting(true);
  }

  const received = cents(charge.amount) < 0;
  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        <p className="asks">{WORDS.titles[row.code]}</p>
        <p>{codeText(mode, 'windows')}</p>
        <Payments charges={[charge]} year={year} open={tools.open} />
        {mode === 'payee' && (
          <label className="field">
            <span>{T.payeeField}</span>
            <input type="text" value={typed.payee ?? ''} onChange={(e) => type('payee', e.target.value)} />
          </label>
        )}
        {year && !year.categories.length && <p className="note">{T.noCategories}</p>}
        <Use year={year} received={received} use={use} to={chose.to ?? ''} pick={pick} />
        {use === 'add' && (
          <>
            <NewCategory name={typed.name ?? ''} kind={chose.kind ?? ''} type={(text) => type('name', text)} pickKind={(kind) => pick({ kind })} busy={busy} add={addCategory} />
            <Outcome form={catForm} />
          </>
        )}
        {!splitting && <Outcome form={form} back={main} />}
        {!asking && (
          <>
            <div className="buttons">
              <StoreButton ref={main} of="file" className="button primary" disabled={busy || !!reason} aria-describedby={reason ? why : undefined} onClick={() => fileAs(used!)}>
                {mainLabel}
              </StoreButton>
              {mode === 'no_paper' ? (
                <>
                  <StoreButton of="moved" className="button" disabled={busy} onClick={() => fileAs(MOVED, SINGLE.movedWhat)}>
                    {TEXT.filing.answers.no_paper.moved}
                  </StoreButton>
                  <button ref={splitButton} type="button" className="button" disabled={busy} onClick={partly}>
                    {TEXT.filing.answers.no_paper.split}
                  </button>
                </>
              ) : (
                <>
                  <StoreButton of="personal" className="button" disabled={busy} onClick={() => fileAs(PERSONAL)}>
                    {T.personal}
                  </StoreButton>
                  <button
                    ref={splitButton}
                    type="button"
                    className="button"
                    disabled={busy || !!splitReason}
                    aria-describedby={splitReason ? (reason === splitReason ? why : splitWhy) : undefined}
                    onClick={() => setSplitting(true)}
                  >
                    {T.split}
                  </button>
                </>
              )}
              <DecideLater tools={tools} />
            </div>
            {reason && (
              <p id={why} className="note">
                {reason}
              </p>
            )}
            {splitReason && reason !== splitReason && (
              <p id={splitWhy} className="note">
                {splitReason}
              </p>
            )}
          </>
        )}
      </div>
      {splitting && (
        <Split
          charges={[charge]}
          year={year}
          typed={typed}
          chose={chose}
          type={type}
          pick={pick}
          category={use.startsWith('cat:') ? use.slice(4) : ''}
          busy={busy}
          asking={!!asking}
          save={split}
          close={() => {
            setSplitting(false);
            queueMicrotask(() => splitButton.current?.focus());
          }}
        >
          <Outcome form={form} />
        </Split>
      )}
    </>
  );
}
