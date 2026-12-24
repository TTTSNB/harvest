// The questions about accounts (W3 section 4.4) and about the rental's own tax return. An answer
// about an account decides about every payment on it, so before he clicks he reads how many
// payments, and which years, it reaches. A wrong one files a whole account wrongly: the note reads
// every answer back.
import { useId, useState } from 'react';
import { useBook, useBooks } from '../../books';
import { formOf, Outcome, StoreButton, useClick, useForm, type Request } from '../../Click';
import * as ipc from '../../ipc';
import type { Item, Owns, Said, TxView, YearView } from '../../ipc';
import { TEXT, codeText } from '../../messages';
import { ACCOUNT } from './accountWords';
import { useDraft, useUnsaved } from './draft';
import { settledBy } from './gone';
import { accountName } from './order';
import { DecideLater, PaneHead } from './Pane';
import type { Props as UseProps } from './useAnswer';

const T = TEXT.review;
type Choice = Owns['choice'];
const CHOICES: Choice[] = ['business', 'personal', 'both', 'other'];

/** An account, or a card used on one: what the question is about. */
type Subject = { account: string; card?: string };
const keyOf = ({ account, card }: Subject) => (card ? `${account}|${card}` : account);
const subjectOf = (item: Item): Subject => ({ account: item.account!, ...(item.code === 'whose_card' ? { card: item.ending } : {}) });
const nameOfSubject = (year: YearView | null, s: Subject) => (s.card ? T.card(s.card) : accountName(year, s.account));

/** The payments of this year that an answer about it reaches. A card has its own answer where it is
    asked about; the account's covers the rest. */
function reachOf(all: TxView[], s: Subject, cards: Set<string>): number {
  return all.filter((t) => t.account === s.account && (s.card ? t.card === s.card : !t.card || !cards.has(t.card))).length;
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
  /** Under the name: what the answer reaches. */
  reach: string;
  indent?: boolean;
  pick: (choice: string) => void;
  type: (text: string) => void;
  /** More under the choices: the name of the account. */
  children?: React.ReactNode;
};

/** The four choices for one account or card: one group of radio buttons named after it. */
function Used({ subject, year, choice, whose, reach, indent, pick, type, children }: RowProps) {
  const [label, field, name] = [useId(), useId(), useId()];
  return (
    <div className={indent ? 'account card-of' : 'account'}>
      <p id={label} className="account-name">
        {nameOfSubject(year, subject)}
      </p>
      <p className="note">{reach}</p>
      <div role="radiogroup" aria-labelledby={label} className="account-choices">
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
      {children}
    </div>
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

/** What each answer reaches, from the payments of this year and the years there are papers for. */
function useReach(year: YearView | null, subjects: Subject[]) {
  const { data } = useBook('transactions');
  const { year: at, papers } = useBooks();
  const cards = new Set(subjects.filter((s) => s.card).map((s) => s.card!));
  const others = papers.filter((y) => y !== at).sort((a, b) => a - b);
  return (s: Subject) => {
    const name = nameOfSubject(year, s);
    return data ? ACCOUNT.reach(name, reachOf(data, s, cards), at, others) : ACCOUNT.reachUnknown(name);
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

  function saveAll() {
    const owns: Owns[] = answered.map((s) => {
      const choice = chose[`own ${keyOf(s)}`] as Choice;
      return { account: s.account, ...(s.card ? { card: s.card } : {}), choice, ...(choice === 'other' ? { name: typed[`whose ${keyOf(s)}`].trim() } : {}) };
    });
    const each = answered.map((s) => readBack(year, s, chose[`own ${keyOf(s)}`] as Choice, (typed[`whose ${keyOf(s)}`] ?? '').trim()));
    const all = answered.length === subjects.length;
    const move = tools.advance();
    void send({
      form,
      what: ACCOUNT.what(each.join('; ')),
      keys: all ? [{ code: row.code, first: row.first }] : [],
      refused: settledBy(gone, form),
      holds: (said: Said[]) => owns.every((o) => said.some((s) => s.kind === 'owner' && s.account === o.account && s.card === o.card)),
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
        <Outcome form={form} />
        {!asking && (
          <div className="buttons stays">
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

/** The owner's question: the rental in his own name, or with its own company. Nothing waits for it. */
export function OwnReturn({ row, tools, gone }: Props) {
  const { busy, send } = useClick();
  const form = formOf(row);
  const { asking } = useForm(form);

  function say(yes: boolean) {
    const move = tools.advance();
    void send({
      form,
      what: ACCOUNT.ownWhat(yes),
      keys: [{ code: row.code, first: row.first }],
      refused: settledBy(gone, form),
      holds: (said) => said.some((s) => s.kind === 'own_return' && s.choice === (yes ? 'yes' : 'no')),
      line: yes ? ACCOUNT.ownYes : ACCOUNT.ownNo,
      then: move,
      send: (on) => ipc.ownReturn(yes, on),
    });
  }
  return (
    <>
      <PaneHead row={row} />
      <div className="pane-body">
        <p>{codeText('own_return', 'windows')}</p>
        <p className="note">{T.notSure}</p>
        <Outcome form={form} />
        {!asking && (
          <div className="buttons">
            <StoreButton of="own" className="button primary" disabled={busy} onClick={() => say(false)}>
              {TEXT.filing.answers.own_return.no}
            </StoreButton>
            <StoreButton of="own" className="button" disabled={busy} onClick={() => say(true)}>
              {TEXT.filing.answers.own_return.yes}
            </StoreButton>
            <DecideLater tools={tools} />
          </div>
        )}
      </div>
    </>
  );
}

type AgainProps = {
  account: string;
  card?: string;
  /** Once the new answer is stored. */
  done?: () => void;
};

/** An account he answered before (from "Filed, on an account that is not yours", or Settings): first
    what was wrong, since the answer holds for years. Wrong from the start is two steps, each with
    its own Undo; a change in a year is one. */
export function ChangeAccount({ account, card, done }: AgainProps) {
  const subject: Subject = { account, ...(card ? { card } : {}) };
  const { year } = useBooks();
  const view = useBook('year').data;
  const old = useBook('answers').data;
  const { busy, send } = useClick();
  const key = { code: 'change_account', first: keyOf(subject) };
  const form = formOf(key);
  const { asking } = useForm(form);
  const { typed, chose, type, pick } = useDraft(key);
  const reach = useReach(view, [subject]);
  const [why, group] = [useId(), useId()];
  const name = nameOfSubject(view, subject);
  useUnsaved(!!chose.why || !!chose.use || !!typed.whose);

  const use = chose.use as Choice | undefined;
  const mine = (s: Said) => s.kind === 'owner' && s.account === account && (s.card ?? undefined) === card;
  const reason = !chose.why ? T.whatWasWrong : !use ? ACCOUNT.chooseOne : use === 'other' && !(typed.whose ?? '').trim() ? T.whoseEmpty : '';

  function save() {
    const whose = (typed.whose ?? '').trim();
    const each = readBack(view, subject, use!, whose);
    const owns: Owns = { account, ...(card ? { card } : {}), choice: use!, ...(use === 'other' ? { name: whose } : {}) };
    const settle = () => {
      pick({ why: '', use: '' });
      type('whose', '');
      done?.();
    };
    const second: Request = {
      form,
      what: ACCOUNT.again(name),
      keys: [],
      holds: (said) => said.some((s) => mine(s) && s.choice === use),
      line: T.savedAccounts(each),
      after: (undone) => !undone && settle(),
      partly: T.noAnswerNow,
      send: (on) => ipc.own([owns], on),
    };
    const gone = (old ?? []).filter(mine).map((s) => s.answer);
    // Nothing to take back: the records hold no answer.
    if (chose.why === 'start' && gone.length) {
      void send({
        form,
        what: ACCOUNT.takeBackWhat(name),
        holds: (said) => gone.every((id) => !said.some((s) => s.answer === id)),
        effect: false,
        line: ACCOUNT.oldGone(name),
        next: second,
        send: (on) => ipc.takeBack(gone, on),
      });
    } else void send(second);
  }

  return (
    <div className="change-account">
      <p className="account-name">{name}</p>
      <p className="note">{reach(subject)}</p>
      <div role="radiogroup" aria-label={T.whatWasWrong}>
        {(['start', 'changed'] as const).map((value) => (
          <label key={value} className="choice">
            <input type="radio" name={why} checked={chose.why === value} onChange={() => pick({ why: value })} />
            {value === 'start' ? T.wrongFromStart : T.changedIn(year)}
          </label>
        ))}
      </div>
      {chose.why === 'start' && <p className="note">{T.allYears}</p>}
      {chose.why === 'start' && <p className="note">{T.twoSteps}</p>}
      {chose.why === 'changed' && <p className="note">{T.fromYear(year)}</p>}
      {chose.why && (
        <Used
          subject={subject}
          year={view}
          choice={chose.use ?? ''}
          whose={typed.whose ?? ''}
          reach=""
          pick={(value) => pick({ use: value })}
          type={(text) => type('whose', text)}
        />
      )}
      <Outcome form={form} />
      {!asking && (
        <div className="buttons">
          <StoreButton of="again" className="button primary" disabled={busy || !!reason} aria-describedby={reason ? group : undefined} onClick={save}>
            {T.save}
          </StoreButton>
        </div>
      )}
      {reason && (
        <p id={group} className="note">
          {reason}
        </p>
      )}
    </div>
  );
}
