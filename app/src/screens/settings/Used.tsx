// "Your accounts" (W3 section 8.2): each account and card he answered, what it is used for and since
// when, and how much the answer decides about. Change opens the form of section 4.4, which first
// asks whether the answer was wrong from the start.
import { useMemo, useRef, useState } from 'react';
import { useBook } from '../../books';
import { formOf, useClick, useForm } from '../../Click';
import type { Said, YearView } from '../../ipc';
import { TEXT } from '../../messages';
import { isoDate } from '../../format';
import { ACCOUNT } from '../review/accountWords';
import { ChangeAccount } from '../review/Accounts';
import { accountName } from '../review/order';
import { Block, Ready, useLedger } from './Block';
import { SET } from './words';

type Subject = { key: string; account: string; card?: string; answers: Said[] };

const keyOf = (account: string, card?: string) => (card ? `${account}|${card}` : account);

/** Every account of the year, each with the cards he answered under it, in the order of the records. */
function subjectsOf(answers: Said[], year: YearView): Subject[] {
  const owners = answers.filter((s) => s.kind === 'owner' && s.account);
  const out: Subject[] = [];
  const add = (account: string, card?: string) => {
    const key = keyOf(account, card);
    let found = out.find((s) => s.key === key);
    if (!found) out.push((found = { key, account, ...(card ? { card } : {}), answers: [] }));
    return found;
  };
  for (const a of year.accounts) {
    add(a.id);
    for (const s of owners.filter((o) => o.account === a.id && o.card)) add(a.id, s.card);
  }
  // An account the year does not list, answered earlier.
  for (const s of owners) add(s.account!, s.card).answers.push(s);
  for (const s of out) {
    s.answers.sort((a, b) => (a.from ?? '').localeCompare(b.from ?? ''));
    // Changed twice in one year: two answers begin the same day, and only the later holds.
    s.answers = s.answers.filter((a, i, all) => i === all.length - 1 || (all[i + 1].from ?? null) !== (a.from ?? null));
  }
  return out;
}

function Lines({ subject, year }: { subject: Subject; year: YearView }) {
  const name = subject.card ? TEXT.review.card(subject.card) : accountName(year, subject.account);
  return (
    <>
      {subject.answers.map((s, i) => {
        // An answer that changed in a year leaves two: the older holds until the day the newer begins.
        const next = subject.answers[i + 1]?.from;
        const use = s.choice === 'other' ? SET.other(s.name ?? '') : TEXT.filing.answers.whose_account[s.choice as 'business' | 'personal' | 'both'];
        const holds = s.from ? (next ? SET.holdsBetween(isoDate(s.from), isoDate(next)) : SET.holdsFrom(isoDate(s.from))) : next ? SET.holdsBefore(isoDate(next)) : SET.allYears;
        return (
          <div key={s.answer} className="used-answer">
            <p>
              <b>{use}.</b> {holds}
            </p>
            <p className="note">{ACCOUNT.reachCounted(name, s.per_year ?? [])}</p>
          </div>
        );
      })}
    </>
  );
}

/** Not while the form asks about another year or saves: it would leave a half-done change unseen. */
function Cancel({ form, close }: { form: string; close: () => void }) {
  const { busy } = useClick();
  const { asking } = useForm(form);
  if (asking || busy) return null;
  return (
    <button type="button" className="button small" onClick={close}>
      {SET.cancel}
    </button>
  );
}

function Rows({ subjects, year, close }: { subjects: Subject[]; year: YearView; close: () => void }) {
  const [open, setOpen] = useState<string | null>(null);
  if (!subjects.length) return <p>{SET.noAccounts}</p>;
  return (
    <ul className="used-list">
      {subjects.map((s) => {
        const name = s.card ? TEXT.review.card(s.card) : accountName(year, s.account);
        const answered = s.answers.length > 0;
        return (
          <li key={s.key} className={s.card ? 'used card-of' : 'used'}>
            <div className="used-head">
              <p className="account-name">{name}</p>
              {open !== s.key && (
                <button type="button" className="button small" onClick={() => setOpen(s.key)} aria-label={answered ? SET.changeAccount(name) : SET.answerAccount(name)}>
                  {answered ? SET.change : SET.sayUse}
                </button>
              )}
            </div>
            {!answered && <p>{SET.notAnswered}</p>}
            <Lines subject={s} year={year} />
            {open === s.key && (
              <div className="used-change">
                <ChangeAccount
                  account={s.account}
                  card={s.card}
                  screen={TEXT.screens.settings}
                  done={() => {
                    setOpen(null);
                    close();
                  }}
                />
                <Cancel form={formOf({ code: 'change_account', first: s.key })} close={() => setOpen(null)} />
              </div>
            )}
          </li>
        );
      })}
    </ul>
  );
}

export function Used() {
  const answers = useBook('answers');
  const year = useLedger();
  const head = useRef<HTMLHeadingElement>(null);
  const subjects = useMemo(() => (answers.data && year.data ? subjectsOf(answers.data, year.data) : []), [answers.data, year.data]);
  return (
    <Block title={SET.accounts} note={SET.accountsNote} head={head}>
      <Ready of={[answers, year]}>{() => <Rows subjects={subjects} year={year.data!} close={() => head.current?.focus()} />}</Ready>
    </Block>
  );
}
