// What he is asked about one file: one form for each kind. He chooses, then saves; nothing is
// chosen for him.
import { useId, useState, type FormEvent, type ReactNode } from 'react';
import { isoDate, money, periodText } from '../format';
import type * as ipc from '../ipc';
import type { Asked, Code, DocumentRow, Question, System } from '../ipc';
import { TEXT, codeText } from '../messages';

const T = TEXT.documents;
/** Refusals that mean the file now asks something else. */
const ASKS: Code[] = ['which_account', 'may_repeat', 'report_disagrees', 'replaces', 'overlaps'];

type Props = {
  question: Question;
  rows: DocumentRow[];
  system: System;
  busy: boolean;
  refused: Code | null;
  reply: (reply: ipc.Reply) => void;
};

export function QuestionForm(props: Props) {
  const { question, refused, system } = props;
  return (
    <div className="question">
      {question.code === 'which_account' ? (
        <Account {...props} />
      ) : question.code === 'replaces' || question.code === 'overlaps' ? (
        <Replace {...props} />
      ) : (
        <Lines {...props} />
      )}
      <p className="error" role="alert">
        {refused && (ASKS.includes(refused) ? T.another : codeText(refused, system))}
      </p>
    </div>
  );
}

function Choice({ name, checked, pick, label, detail }: { name: string; checked: boolean; pick: () => void; label: string; detail?: string }) {
  return (
    <label className="choice">
      <input type="radio" name={name} checked={checked} onChange={pick} />
      <span>
        {label}
        {detail && <span className="note">{detail}</span>}
      </span>
    </label>
  );
}

function Form({ ready, busy, button, note, send, children }: { ready: boolean; busy: boolean; button: string; note?: string; send: () => void; children: ReactNode }) {
  const id = useId();
  const submit = (event: FormEvent) => {
    event.preventDefault();
    if (ready) send();
  };
  return (
    <form onSubmit={submit}>
      {children}
      <div className="save">
        <button type="submit" className="button primary" disabled={busy || !ready} aria-describedby={ready ? undefined : id}>
          {button}
        </button>
        {!ready && (
          <span id={id} className="note">
            {T.chooseFirst}
          </span>
        )}
      </div>
      {note && <p className="note">{note}</p>}
    </form>
  );
}

/** What is known of an account: what the engine says of it, and the days its papers cover. */
function known(account: ipc.AccountChoice, rows: DocumentRow[]): string {
  const periods = rows.filter((r) => r.account === account.id && r.period).map((r) => r.period!);
  const from = periods.map((p) => p[0]).sort()[0];
  const to = periods.map((p) => p[1]).sort().at(-1);
  return [account.kind, account.name, from && to && T.accountPapers(periodText([from, to]))].filter(Boolean).join(' · ');
}

function Account({ question, rows, busy, reply }: Props) {
  const [chosen, setChosen] = useState<string | null>(null);
  const label = (ending: string | null) => {
    if (!ending) return T.accountPlain;
    return question.ending ? T.accountEnding(ending) : T.accountSame(ending);
  };
  const choice = (value: string, text: string, detail?: string) => (
    <Choice key={value} name={question.id} checked={chosen === value} pick={() => setChosen(value)} label={text} detail={detail} />
  );
  return (
    <Form ready={chosen !== null} busy={busy} button={T.save} note={T.undoAfter} send={() => reply({ account: chosen! })}>
      <fieldset>
        <legend>{T.account}</legend>
        {question.accounts?.map((a) => choice(a.id, label(a.ending), known(a, rows)))}
        {choice('new', T.accountNew)}
      </fieldset>
    </Form>
  );
}

function Replace({ question, busy, reply }: Props) {
  const [chosen, setChosen] = useState<boolean | null>(null);
  const other = question.other ?? T.theOther;
  // A corrected statement often has the name of the one it corrects.
  const same = other === question.name;
  const choices: [boolean, string][] = [
    [true, same ? T.countNew(question.name) : T.countFile(question.name)],
    [false, same ? T.countEarlier(other) : T.countFile(other)],
  ];
  return (
    <Form ready={chosen !== null} busy={busy} button={T.save} note={T.otherStays} send={() => reply({ replace: chosen! })}>
      <fieldset>
        <legend>{T.which}</legend>
        {choices.map(([value, label]) => (
          <Choice key={String(value)} name={question.id} checked={chosen === value} pick={() => setChosen(value)} label={label} />
        ))}
      </fieldset>
    </Form>
  );
}

const said = (c: { date: string; amount: string; text?: string }) => T.charge(isoDate(c.date), money(c.amount), c.text);

function Lines({ question, busy, reply }: Props) {
  // For each line by its place in the list: the charge it is one with, or none for two charges.
  const [chosen, setChosen] = useState<Record<number, string | null>>({});
  const lines: Asked[] = question.lines ?? [];
  // A charge on a paper already in force has one answer: it is its own.
  const complete = lines.every((l, i) => l.line === null || chosen[i] !== undefined);
  const onlyHeld = lines.every((l) => l.line === null);
  const send = () => {
    if (question.id.startsWith('urn:harvest:txn/')) reply({ one: null });
    else reply({ lines: lines.map((l, i) => ({ line: l.line, charge: l.charge, one: chosen[i] ?? null })) });
  };
  return (
    <Form ready={complete} busy={busy} button={onlyHeld ? T.own : T.save} note={T.undoAfter} send={send}>
      {lines.map((l, i) =>
        l.line === null ? (
          <p key={i}>{T.held(said(l))}</p>
        ) : (
          <fieldset key={i}>
            <legend>{said(l)}</legend>
            {[...l.may_be.map((c) => [c.id, T.one(said(c))] as const), [null, T.two] as const].map(([value, label]) => (
              <Choice key={value ?? 'two'} name={`${question.id} ${i}`} checked={chosen[i] === value} pick={() => setChosen({ ...chosen, [i]: value })} label={label} />
            ))}
          </fieldset>
        ),
      )}
    </Form>
  );
}
