// The pane of a shop (W3 section 4.3): what is asked, what HARVEST suggests and why, and what his
// answer will change, all before he clicks.
import { useEffect, useId, useRef, useState } from 'react';
import { useBook, useBooks, type Row } from '../../books';
import { formOf, Outcome, StoreButton, useClick, useForm, useStored } from '../../Click';
import { cents as moneyOfText, dollars } from '../../format';
import * as ipc from '../../ipc';
import type { CategoryKind, Code, Split as Sent, Used, Would } from '../../ipc';
import { TEXT } from '../../messages';
import { useDraft, useUnsaved, type Ticks } from './draft';
import { asked, figures, gained } from './filed';
import { filingName, moneyOf, nameOf, read } from './order';
import { OtherParty } from './OtherParty';
import { DecideLater, PaneHead, Payments, type Tools } from './Pane';
import { ruleWord } from './Papers';
import { PAIRS } from './pairsWords';
import { Split } from './Split';
import { Suggested } from './Suggested';
import { NewCategory, Use, usedOf } from './Use';
import { SHOP } from './words';

const T = TEXT.review;
const PERSONAL: Used = { used: 'personal' };
const NONE: Would = { offered: false, same_shop: [], years: [] };

/** What "Always" would do; asked again after a click. Where it cannot be had, no rule is offered. */
function useWould(charge: string, used: Used, year: number): Would | null {
  const stored = useStored();
  const [found, setFound] = useState<{ of: string; would: Would } | null>(null);
  const of = JSON.stringify([charge, used, year, stored]);
  useEffect(() => {
    let here = true;
    const [at, how, when] = JSON.parse(of) as [string, Used, number];
    ipc.would(at, how, when).then(
      (would) => {
        if (here) setFound({ of, would: 'offered' in would ? would : NONE });
      },
      () => here && setFound({ of, would: NONE }),
    );
    return () => {
      here = false;
    };
  }, [of]);
  // The tick stays while the figures of a new choice are on their way.
  return found && found.of.startsWith(JSON.stringify([charge]).slice(0, -1)) ? found.would : null;
}

type Props = {
  row: Row;
  tools: Tools;
  ticks: Ticks;
  /** A refusal because the question is gone. */
  gone: (form: string) => void;
};

export function Shop({ row, tools, ticks, gone }: Props) {
  const group = row.group!;
  const { charges, suggestion } = group;
  const { year } = tools;
  const books = useBooks();
  const todo = useBook('todo').data;
  const { busy, send } = useClick();
  const form = formOf(row);
  const catForm = `category:${form}`;
  const { asking, refused } = useForm(form);
  const together = useForm('accept').refused;
  const catAsking = useForm(catForm).asking;
  const { typed, chose, type, pick } = useDraft(row);
  const [splitting, setSplitting] = useState(false);
  const main = useRef<HTMLButtonElement>(null);
  const splitButton = useRef<HTMLButtonElement>(null);
  const why = useId();

  // Chosen in the list where his past answers name one category; never filed by that.
  const offer =
    (suggestion.kind === 'usual' || suggestion.kind === 'once') && year?.categories.some((c) => c.id === suggestion.category)
      ? `cat:${suggestion.category}`
      : '';
  // "none": he set the list back to nothing, which the offer must not fill again.
  const use = chose.use === 'none' ? '' : (chose.use ?? offer);
  const used = usedOf(year, use, chose.to ?? '');
  const would = useWould(row.charges[0], used ?? PERSONAL, books.year);
  const offered = !!would?.offered;
  const always = offered && chose.always === '1';
  // He asked for a rule and it is not yet known whether one is offered: nothing is filed meanwhile.
  const pending = chose.always === '1' && !would;

  const ticked = always ? charges : charges.filter((c) => !ticks.off.has(c.id));
  const left = charges.filter((c) => !ticked.includes(c)).map((c) => c.id);
  const ids = ticked.map((c) => c.id);
  const money = moneyOf(ticked);
  const amount = dollars(Math.abs(money.total));
  const filing = (how: Used) => (how.used === 'transfer' ? T.moved : filingName(year, how.used, how.category));
  const name = nameOf(row);
  useUnsaved(!!typed.name && use === 'add');

  /** The note has a way to the list where the pane covers it. */
  const lastAnswers = () => (window.innerWidth <= 1150 ? [{ label: T.lastAnswers, run: tools.showAnswers }] : []);
  /** What every filing of these payments shares. */
  const common = () => ({
    form,
    keys: left.length ? [] : [{ code: row.code, first: row.first }],
    stands: asked(ids),
    then: tools.advance(),
    after: (undone: boolean) => {
      if (!undone && left.length) ticks.spent(left);
    },
    refused: (answer: { code?: Code }) => gone(answer.code === 'not_there' || answer.code === 'wrong_state' || answer.code === 'suggestion_changed' ? form : ''),
  });

  /** Taking what is offered proves less than a choice of his own, and is said to the app. */
  const accepts = (how: Used) =>
    chose.use === undefined &&
    (suggestion.kind === 'usual' || suggestion.kind === 'once') &&
    suggestion.used === how.used &&
    (how.used !== 'business' || suggestion.category === how.category);

  function fileAs(how: Used) {
    const offeredUse = accepts(how);
    void send({
      ...common(),
      what: SHOP.fileAs(T.fileN(ticked.length), filing(how)),
      line: (changed) => {
        const done = figures(changed, books.year, [how], ticked);
        return T.filedUnder(done.count, done.amount, filing(how));
      },
      buttons: lastAnswers,
      send: (on) => ipc.file(ids, how, on, undefined, offeredUse),
    });
  }

  function makeRule(how: Used) {
    const other = would?.same_shop[0]?.others?.[0];
    const a = row.charges[0];
    const answer = (same: boolean) => () =>
      void send({
        form: 'note',
        what: SHOP.treat(other!.text ?? name),
        holds: (said) => said.some((s) => (s.kind === 'join' || s.kind === 'not_joined') && !!s.charges?.some((c) => c.id === other!.id)),
        line: same ? SHOP.oneNow : SHOP.twoStill,
        effect: false,
        send: (on) => ipc.join(a, other!.id, same, on),
      });
    void send({
      ...common(),
      keys: [{ code: row.code, first: row.first }],
      what: SHOP.makeRuleOf(name, filing(how)),
      line: (changed) => {
        const told = gained(changed, books.year, [how]);
        const before = would?.years.find((y) => y.year === books.year);
        const [n, sum] = told.count > 0 ? [told.count, dollars(told.total)] : [before?.count ?? ticked.length, before ? dollars(Math.abs(moneyOfText(before.amount))) : amount];
        const done = T.newRule(filing(how), n, sum);
        return other ? `${done} ${T.isSameShop(other.text ?? name)}` : done;
      },
      buttons: () => [
        ...(other ? [{ label: T.sameShopYes, run: answer(true) }, { label: T.sameShopNo, run: answer(false) }] : []),
        ...lastAnswers(),
      ],
      send: (on) => ipc.always(a, how, on),
    });
  }

  function split(parts: Sent, reason: string) {
    const uses: Used[] = 'percent' in parts ? [{ used: 'business', category: parts.percent.category }] : parts.parts.filter((p) => p.used === 'business');
    const after = common();
    void send({
      ...after,
      what: SHOP.splitOf(T.fileN(ticked.length)),
      line: (changed) => {
        const business = gained(changed, books.year, uses);
        const personal = gained(changed, books.year, [PERSONAL]);
        return business.count || personal.count ? SHOP.splitDone(dollars(business.total), dollars(personal.total)) : SHOP.splitSaved;
      },
      buttons: lastAnswers,
      // The dialog goes with its question; the row may stay for what was left out.
      then: () => {
        setSplitting(false);
        after.then();
      },
      send: (on) => ipc.split(ids, parts, reason, on),
    });
  }

  function addCategory(title: string, kind: CategoryKind) {
    let made = '';
    void send({
      form: catForm,
      what: SHOP.addCategoryOf(title),
      saved: async () => {
        const now = await ipc.year(books.year);
        return 'categories' in now && now.categories.some((c) => c.name === title);
      },
      effect: false,
      undo: false,
      line: T.newCategory(title, kind),
      buttons: () => [{ label: T.change, run: tools.settings }],
      after: () => {
        type('name', '');
        pick({ kind: '', ...(made ? { use: `cat:${made}` } : {}) });
      },
      send: async (on) => {
        const answer = await ipc.category(title, kind, on);
        if ('id' in answer) made = answer.id ?? '';
        return answer;
      },
    });
  }

  const thisYear = would?.years.find((y) => y.year === books.year);
  const account = charges[0].account;
  const unanswered = todo?.first.some((i) => (i.code === 'whose_account' || i.code === 'whose_card') && i.account === account);
  const yearAmount = (text: string) => dollars(Math.abs(moneyOfText(text)));

  const missing = !ticked.length ? SHOP.tickOne : !used ? SHOP.chooseFirst : '';
  const reason = always ? (used ? '' : SHOP.chooseFirst) : missing;

  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        <Suggested year={year} suggestion={suggestion} />
        <p className="asks">{SHOP.howFiled}</p>
        <Payments
          charges={charges}
          year={year}
          off={ticks.off}
          tick={(id, on) => ticks.tick(row, [id], on)}
          locked={always ? T.lockedForRule : undefined}
          marked={(refused ?? together)?.charge}
          open={tools.open}
        />
        {group.card && <p className="note">{T.card(group.card)}</p>}
        {year && !year.categories.length && <p className="note">{T.noCategories}</p>}
        <OtherParty charges={charges} year={year} />
        <Use year={year} received={moneyOf(charges).total < 0} use={use} to={chose.to ?? ''} pick={pick} />
        {use && <p className="note">{chose.use ? SHOP.yourChoice : SHOP.ourChoice}</p>}
        {use === 'add' && (
          <>
            <NewCategory
              name={typed.name ?? ''}
              kind={chose.kind ?? ''}
              type={(text) => type('name', text)}
              pickKind={(kind) => pick({ kind })}
              busy={busy || !!catAsking}
              add={addCategory}
            />
            <Outcome form={catForm} />
          </>
        )}
        {offered && (
          <label className="choice">
            <input type="checkbox" checked={always} onChange={(e) => pick({ always: e.target.checked ? '1' : '' })} />
            {T.always}
          </label>
        )}
        {always && (
          <div className="effect">
            <p>
              {T.wouldFile(
                T.yearFiled(thisYear?.count ?? 0, books.year, yearAmount(thisYear?.amount ?? '0.00')),
                ...would!.years.filter((y) => y.year !== books.year).map((y) => T.moreFiled(y.count, y.year, yearAmount(y.amount))),
              )}
            </p>
            {would!.replaces && <p>{would!.replaces.used === 'review' ? PAIRS.replacesAsk : T.replacesRule(ruleWord(year, would!.replaces))}</p>}
            {!thisYear?.count && unanswered && <p>{T.rulesWait}</p>}
            <p>{T.lockedForRule}</p>
          </div>
        )}
        {!always && used && ticked.length > 0 && <p className="effect">{SHOP.willFile(SHOP.payments(ticked.length), read(money.total), filing(used))}</p>}
        {!splitting && <Outcome form={form} back={main} />}
        {!asking && (
          <>
            <div className="buttons">
              <StoreButton
                ref={main}
                of={always ? 'rule' : 'file'}
                held={pending}
                className="button primary"
                disabled={busy || !!reason}
                aria-describedby={reason ? why : undefined}
                onClick={() => (always ? makeRule(used!) : fileAs(used!))}
              >
                {always ? T.makeRule : T.fileN(ticked.length)}
              </StoreButton>
              {always ? (
                <StoreButton of="rule" className="button" disabled={busy} onClick={() => makeRule(PERSONAL)}>
                  {SHOP.alwaysPersonal}
                </StoreButton>
              ) : (
                <>
                  <StoreButton of="file" held={pending} className="button" disabled={busy || !ticked.length} onClick={() => fileAs(PERSONAL)}>
                    {T.personal}
                  </StoreButton>
                  <button ref={splitButton} type="button" className="button" disabled={busy || !ticked.length} onClick={() => setSplitting(true)}>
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
          </>
        )}
        <p className="note">{SHOP.dates}</p>
      </div>
      {splitting && (
        <Split
          charges={ticked}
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
