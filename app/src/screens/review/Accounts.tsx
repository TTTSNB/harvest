// The questions about accounts (W3 section 4.4) and about the rental's own tax return. An answer
// about an account decides about every payment on it, so before he clicks he reads how many
// payments, and which years, it reaches. A wrong one files a whole account wrongly: the note reads
// every answer back.
import { useId, useState } from 'react';
import { useBook, useBooks } from '../../books';
import { formOf, Outcome, StoreButton, useClick, useForm, type Request } from '../../Click';
import * as ipc from '../../ipc';
import type { Item, Owns, Said, TxView, YearCount, YearView } from '../../ipc';
import { TEXT, codeText } from '../../messages';
import { ACCOUNT } from './accountWords';
import { useDraft, useUnsaved } from './draft';
import { settledBy } from './gone';
import { accountName } from './order';
import { PaneHead } from './Pane';
import type { Props as UseProps } from './useAnswer';
import { WORDS } from './words';

const T = TEXT.review;
type Choice = Owns['choice'];
const CHOICES: Choice[] = ['business', 'personal', 'both', 'other'];

/** An account, or a card used on one: what the question is about. */
type Subject = { account: string; card?: string; perYear?: YearCount[] };
const keyOf = ({ account, card }: Subject) => (card ? `${account}|${card}` : account);
const subjectOf = (item: Item): Subject => ({
  account: item.account!,
  ...(item.code === 'whose_card' ? { card: item.ending } : {}),
  ...(item.per_year ? { perYear: item.per_year } : {}),
});
const nameOfSubject = (year: YearView | null, s: Subject) => (s.card ? T.card(s.card) : accountName(year, s.account));

/** The payments of this year that an answer about it reaches. A card has its own answer, given or
    asked about now; the account's covers the rest. `cards`: `keyOf` of those cards. */
function reachOf(all: TxView[], s: Subject, cards: Set<string>): number {
  return all.filter((t) => t.account === s.account && (s.card ? t.card === s.card : !t.card || !cards.has(keyOf({ account: t.account, card: t.card })))).length;
}

/** What he answers, in words he reads back. */
function readBack(year: YearView | null, s: Subject, choice: Choice, whose: string): string {
  const name = nameOfSubject(year, s);
  return choice === 'other' ? ACCOUNT.said.other(name, whose) : ACCOUNT.said[choice](name);
}

type RowProps = {
  subject: Subject;
  year: YearView | null;
  choice: string;
  whose: string;
  /** Under the name: what the answer reaches; it describes the group. */
  reach: string;
  indent?: boolean;
  /** `false`: the name stands above already. */
  named?: boolean;
  pick: (choice: string) => void;
  type: (text: string) => void;
  /** More under the choices: the name of the account. */
  children?: React.ReactNode;
};

/** The four choices for one account or card: one group of radio buttons named after it, described
    by what the answer reaches. */
function Used({ subject, year, choice, whose, reach, indent, named = true, pick, type, children }: RowProps) {
  const [label, field, name, note] = [useId(), useId(), useId(), useId()];
  const title = nameOfSubject(year, subject);
  return (
    <div className={indent ? 'account card-of' : 'account'}>
      <div className="account-head">
        {named && (
          <p id={label} className="account-name">
            {title}
          </p>
        )}
        {children}
      </div>
      {reach && (
        <p id={note} className="note">
          {reach}
        </p>
      )}
      <div
        role="radiogroup"
        aria-labelledby={named ? label : undefined}
        aria-label={named ? undefined : title}
        aria-describedby={reach ? note : undefined}
        className="account-choices"
      >
        {CHOICES.map((value) => (
          <label key={value} className="choice">
            <input type="radio" name={name} checked={choice === value} onChange={() => pick(value)} />
            {TEXT.filing.answers.whose_account[value]}
          </label>
        ))}
      </div>
      {choice === 'other' && (
        <div className="field">
          <label htmlFor={field}>{T.whose}</label>
          <input id={field} type="text" value={whose} onChange={(e) => type(e.target.value)} />
        </div>
      )}
    </div>
  );
}

/** What he is about to say, as the note will read it back: one sentence for each answer. */
export function Saying({ lines }: { lines: string[] }) {
  const id = useId();
  if (!lines.length) return null;
  return (
    <>
      <div className="saying-row">
        <p id={id} className="asks">
          {ACCOUNT.saying}
        </p>
        <ul aria-labelledby={id} className="saying">
          {lines.map((line) => (
            <li key={line}>{line}.</li>
          ))}
        </ul>
      </div>
    </>
  );
}

/** Changing the name of an account: saved by itself, with no Undo (it is no click of the records). */
function Rename({ account, year, name, type }: { account: string; year: YearView | null; name: string; type: (text: string) => void }) {
  const { busy, send } = useClick();
  const [open, setOpen] = useState(false);
  const [field, form] = [useId(), `rename:${account}`];
  const { asking } = useForm(form);
  const now = year?.accounts.find((a) => a.id === account)?.name ?? '';
  function save() {
    const title = name.trim();
    void send({
      form,
      what: ACCOUNT.renameWhat(title),
      saved: async () => {
        const found = await ipc.year(year?.year ?? 0);
        return 'accounts' in found && found.accounts.some((a) => a.id === account && a.name === title);
      },
      effect: false,
      undo: false,
      line: ACCOUNT.renamed(title),
      after: () => {
        type('');
        setOpen(false);
      },
      send: (on) => ipc.rename(account, title, on),
    });
  }
  return (
    <div className="rename">
      {open ? (
        <div className="field">
          <label htmlFor={field}>{T.accountName}</label>
          <input id={field} type="text" value={name} placeholder={now} onChange={(e) => type(e.target.value)} />
          {!asking && (
            <StoreButton of="rename" className="button small" disabled={busy || !name.trim()} onClick={save}>
              {ACCOUNT.saveName}
            </StoreButton>
          )}
          <Outcome form={form} />
        </div>
      ) : (
        <button type="button" className="link" onClick={() => setOpen(true)}>
          {ACCOUNT.changeName}
        </button>
      )}
    </div>
  );
}

/** What each answer reaches, from the payments of this year and the years there are papers for. A
    card he answered on an earlier evening has its own answer, so the account's count needs his
    answers: without them it would count the card's payments too, and says no number. */
function useReach(year: YearView | null, subjects: Subject[]) {
  const { data } = useBook('transactions');
  const answered = useBook('answers').data;
  const { year: at, papers } = useBooks();
  const cards = new Set([
    ...subjects.filter((s) => s.card).map(keyOf),
    ...(answered ?? []).filter((a) => a.kind === 'owner' && a.account && a.card).map((a) => keyOf({ account: a.account!, card: a.card })),
  ]);
  const others = papers.filter((y) => y !== at).sort((a, b) => a - b);
  return (s: Subject) => {
    const name = nameOfSubject(year, s);
    if (s.perYear) return ACCOUNT.reachCounted(name, s.perYear);
    return data && (s.card || answered) ? ACCOUNT.reach(name, reachOf(data, s, cards), at, others) : ACCOUNT.reachUnknown(name);
  };
}

type Props = Pick<UseProps, 'row' | 'tools' | 'gone'>;

export function Accounts({ row, tools, gone }: Props) {
  const { year } = tools;
  const items = row.items ?? [];
  const subjects = items.map(subjectOf);
  const { busy, send } = useClick();
  const form = formOf(row);
  const { asking } = useForm(form);
  const { typed, chose, type, pick } = useDraft(row);
  const reach = useReach(year, subjects);
  const why = useId();

  const answered = subjects.filter((s) => chose[`own ${keyOf(s)}`]);
  const nameless = answered.some((s) => chose[`own ${keyOf(s)}`] === 'other' && !(typed[`whose ${keyOf(s)}`] ?? '').trim());
  const reason = !answered.length ? ACCOUNT.chooseOne : nameless ? T.whoseEmpty : '';
  useUnsaved(answered.length > 0 || Object.values(typed).some(Boolean));

  const saying = answered.map((s) => readBack(year, s, chose[`own ${keyOf(s)}`] as Choice, (typed[`whose ${keyOf(s)}`] ?? '').trim()));

  function saveAll() {
    const owns: Owns[] = answered.map((s) => {
      const choice = chose[`own ${keyOf(s)}`] as Choice;
      return { account: s.account, ...(s.card ? { card: s.card } : {}), choice, ...(choice === 'other' ? { name: typed[`whose ${keyOf(s)}`].trim() } : {}) };
    });
    const each = saying;
    const all = answered.length === subjects.length;
    // The core keeps the name of someone else's account before it knows that the whole Save goes
    // through, and no Undo takes it back. It changes no figure; he is told.
    const names = answered.filter((s) => chose[`own ${keyOf(s)}`] === 'other').map((s) => typed[`whose ${keyOf(s)}`].trim());
    const move = tools.advance();
    void send({
      form,
      what: ACCOUNT.what(each.join('; ')),
      keys: all ? [{ code: row.code, first: row.first }] : [],
      refused: settledBy(gone, form),
      partly: names.length ? ACCOUNT.nameMayStay(names) : undefined,
      holds: (said: Said[]) =>
        owns.every((o) => said.some((s) => s.kind === 'owner' && s.account === o.account && s.card === o.card && s.choice === o.choice && (o.choice !== 'other' || s.name === o.name))),
      line: T.savedAccounts(...each),
      then: () => all && move(),
      after: (undone) => {
        if (undone) return;
        pick(Object.fromEntries(answered.map((s) => [`own ${keyOf(s)}`, ''])));
        for (const s of answered) type(`whose ${keyOf(s)}`, '');
      },
      send: (on) => ipc.own(owns, on),
    });
  }

  const left = subjects.length - answered.length;
  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        <p>{T.accountsAbove}</p>
        {subjects.map((s) => (
          <Used
            key={keyOf(s)}
            subject={s}
            year={year}
            indent={!!s.card}
            choice={chose[`own ${keyOf(s)}`] ?? ''}
            whose={typed[`whose ${keyOf(s)}`] ?? ''}
            reach={reach(s)}
            pick={(choice) => pick({ [`own ${keyOf(s)}`]: choice })}
            type={(text) => type(`whose ${keyOf(s)}`, text)}
          >
            {!s.card && <Rename account={s.account} year={year} name={typed[`name ${s.account}`] ?? ''} type={(text) => type(`name ${s.account}`, text)} />}
          </Used>
        ))}
        <p className="note">{T.accountsBelow}</p>
        <Saying lines={saying} />
        <Outcome form={form} />
        {!asking && (
          <div className="buttons">
            <StoreButton of="accounts" className="button primary" disabled={busy || !!reason} aria-describedby={reason ? why : undefined} onClick={saveAll}>
              {T.save}
            </StoreButton>
          </div>
        )}
        {reason && (
          <p id={why} className="note">
            {reason}
          </p>
        )}
        {answered.length > 0 && left > 0 && <p className="note">{T.accountsLeft(left)}</p>}
      </div>
    </>
  );
}

/** The owner's question: does the rental file its own tax return, or go on his. Nothing waits for it.
    Each button says what is stored; "Not sure yet" stores nothing and leaves the question. */
export function OwnReturn({ row, tools, gone }: Props) {
  const { busy, send } = useClick();
  const form = formOf(row);
  const { asking } = useForm(form);
  const [no, yes, wait] = [useId(), useId(), useId()];

  function say(own: boolean) {
    const move = tools.advance();
    void send({
      form,
      what: ACCOUNT.ownWhat(own),
      keys: [{ code: row.code, first: row.first }],
      refused: settledBy(gone, form),
      holds: (said) => said.some((s) => s.kind === 'own_return' && s.choice === (own ? 'yes' : 'no')),
      line: own ? ACCOUNT.ownYes : ACCOUNT.ownNo,
      then: move,
      send: (on) => ipc.ownReturn(own, on),
    });
  }
  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        <p>{codeText('own_return', 'windows')}</p>
        <Outcome form={form} />
        {!asking && (
          <div className="buttons">
            <StoreButton of="own" className="button primary" disabled={busy} aria-describedby={no} onClick={() => say(false)}>
              {ACCOUNT.ownNoLabel}
            </StoreButton>
            <StoreButton of="own" className="button" disabled={busy} aria-describedby={yes} onClick={() => say(true)}>
              {ACCOUNT.ownYesLabel}
            </StoreButton>
            <StoreButton of="later" className="button" aria-describedby={wait} onClick={() => tools.later(!tools.off)}>
              {tools.off ? WORDS.bringBack : ACCOUNT.notSure}
            </StoreButton>
          </div>
        )}
        <p className="note">
          <b>{ACCOUNT.ownNoLabel}:</b> <span id={no}>{ACCOUNT.ownNoDoes}</span>
        </p>
        <p className="note">
          <b>{ACCOUNT.ownYesLabel}:</b> <span id={yes}>{ACCOUNT.ownYesDoes}</span>
        </p>
        <p className="note">
          <b>{ACCOUNT.notSure}:</b> <span id={wait}>{ACCOUNT.notSureDoes}</span>
        </p>
      </div>
    </>
  );
}

type AgainProps = {
  account: string;
  card?: string;
  /** Once the new answer is stored. */
  done?: () => void;
  /** The screen it stands on, for "Update now". */
  screen?: string;
};

/** An account he answered before (from "Filed, on an account that is not yours", or Settings): first
    what was wrong, since the answer holds for years. Wrong from the start is two steps, each with
    its own Undo; a change in a year is one. Nothing is stored while his old answers are not read: the
    take-back must never be skipped by mistake. With no old answer the account is asked like a new
    one, for all years. */
export function ChangeAccount({ account, card, done, screen }: AgainProps) {
  const { year } = useBooks();
  const view = useBook('year').data;
  const book = useBook('answers');
  const old = book.data;
  // An answer that changed in a year leaves two, each with the years it decides about.
  const counts = (old ?? []).filter((s) => s.kind === 'owner' && s.account === account && (s.card ?? undefined) === card).flatMap((s) => s.per_year ?? []);
  const counted = [...new Set(counts.map((c) => c.year))].map((y) => ({ year: y, count: counts.reduce((n, c) => (c.year === y ? n + c.count : n), 0) }));
  const subject: Subject = { account, ...(card ? { card } : {}), ...(counted.length ? { perYear: counted } : {}) };
  const { busy, send } = useClick();
  const key = { code: 'change_account', first: keyOf(subject) };
  const form = formOf(key);
  const { asking } = useForm(form);
  const { typed, chose, type, pick } = useDraft(key);
  const reach = useReach(view, [subject]);
  const [why, group, years, steps] = [useId(), useId(), useId(), useId()];
  const name = nameOfSubject(view, subject);
  useUnsaved(!!chose.why || !!chose.use || !!typed.whose, screen);

  const use = chose.use as Choice | undefined;
  const mine = (s: Said) => s.kind === 'owner' && s.account === account && (s.card ?? undefined) === card;
  const held = old ? old.filter(mine) : null;
  // Nothing to take back, and nothing to say about the years before.
  const fresh = held !== null && held.length === 0;
  const whose = (typed.whose ?? '').trim();
  const reason =
    old === null ? (book.code ? TEXT.click.lookFailed : ACCOUNT.reading)
    : !fresh && !chose.why ? T.whatWasWrong
    : !use ? ACCOUNT.chooseOne
    : use === 'other' && !whose ? T.whoseEmpty
    : '';

  function save() {
    const each = readBack(view, subject, use!, whose);
    const owns: Owns = { account, ...(card ? { card } : {}), choice: use!, ...(use === 'other' ? { name: whose } : {}) };
    const before = (held ?? []).map((s) => s.answer);
    const settle = () => {
      pick({ why: '', use: '' });
      type('whose', '');
      done?.();
    };
    const second: Request = {
      form,
      what: ACCOUNT.again(name),
      keys: [],
      // An answer that was there before does not show that this one was stored.
      holds: (said) => said.some((s) => mine(s) && !before.includes(s.answer) && s.choice === use && (use !== 'other' || s.name === whose)),
      line: T.savedAccounts(each),
      after: (undone) => !undone && settle(),
      // The core keeps the name of someone else's account before it asks about another year.
      partly: [before.length && chose.why === 'start' ? T.noAnswerNow : '', use === 'other' ? (before.length && chose.why === 'start' ? ACCOUNT.nameKept([whose]) : ACCOUNT.nameMayStay([whose])) : ''].filter(Boolean).join(' ') || undefined,
      send: (on) => ipc.own([owns], on),
    };
    if (chose.why === 'start' && before.length) {
      void send({
        form,
        what: ACCOUNT.takeBackWhat(name),
        holds: (said) => before.every((id) => !said.some((s) => s.answer === id)),
        effect: false,
        line: ACCOUNT.oldGone(name),
        next: second,
        send: (on) => ipc.takeBack(before, on),
      });
    } else void send(second);
  }

  return (
    <div className="change-account">
      <p className="account-name">{name}</p>
      <p className="note">{reach(subject)}</p>
      {old === null && (
        <>
          <p id={group} className={book.code ? 'error' : 'note'} role="status">
            {reason}
          </p>
          {book.code && (
            <button type="button" className="button small" onClick={book.again}>
              {TEXT.tryAgain}
            </button>
          )}
        </>
      )}
      {old !== null && !fresh && (
        <div
          role="radiogroup"
          aria-label={T.whatWasWrong}
          aria-describedby={chose.why === 'start' ? `${years} ${steps}` : chose.why === 'changed' ? years : undefined}
        >
          {(['start', 'changed'] as const).map((value) => (
            <label key={value} className="choice">
              <input type="radio" name={why} checked={chose.why === value} onChange={() => pick({ why: value })} />
              {value === 'start' ? T.wrongFromStart : T.changedIn(year)}
            </label>
          ))}
        </div>
      )}
      {(fresh || chose.why === 'start') && (
        <p id={years} className="note">
          {T.allYears}
        </p>
      )}
      {!fresh && chose.why === 'start' && (
        <p id={steps} className="note">
          {T.twoSteps}
        </p>
      )}
      {!fresh && chose.why === 'changed' && (
        <p id={years} className="note">
          {T.fromYear(year)}
        </p>
      )}
      {old !== null && (fresh || chose.why) && (
        <Used subject={subject} year={view} named={false} choice={chose.use ?? ''} whose={typed.whose ?? ''} reach="" pick={(value) => pick({ use: value })} type={(text) => type('whose', text)} />
      )}
      <Saying lines={use && !(use === 'other' && !whose) ? [readBack(view, subject, use, whose)] : []} />
      <Outcome form={form} />
      {!asking && (
        <div className="buttons">
          <StoreButton of="again" className="button primary" disabled={busy || !!reason} aria-describedby={reason ? group : undefined} onClick={save}>
            {T.save}
          </StoreButton>
        </div>
      )}
      {reason && old !== null && (
        <p id={group} className="note">
          {reason}
        </p>
      )}
    </div>
  );
}
