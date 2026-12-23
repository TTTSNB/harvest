// What he is asked about one file: one form for each kind. Nothing is chosen for him.
import { useState, type FormEvent } from 'react';
import { isoDate, money } from '../format';
import type * as ipc from '../ipc';
import type { Asked, Code, Question, System } from '../ipc';
import { TEXT, codeText } from '../messages';

const T = TEXT.documents;
const ASKS: Code[] = ['which_account', 'may_repeat', 'report_disagrees', 'replaces', 'overlaps'];

type Props = { question: Question; system: System; busy: boolean; refused: Code | null; reply: (reply: ipc.Reply) => void };

export function QuestionForm(props: Props) {
  const { question, refused, system } = props;
  return (
    <div className="question">
      {/* Another kind of question starts with nothing chosen. */}
      {question.code === 'which_account' ? (
        <Account key={question.code} {...props} />
      ) : question.code === 'replaces' || question.code === 'overlaps' ? (
        <Replace {...props} />
      ) : (
        <Lines key={question.code} {...props} />
      )}
      <p className="error" role="alert">
        {refused && (ASKS.includes(refused) ? T.another : codeText(refused, system))}
      </p>
    </div>
  );
}

function Choice({ name, checked, pick, children }: { name: string; checked: boolean; pick: () => void; children: string }) {
  return (
    <label className="choice">
      <input type="radio" name={name} checked={checked} onChange={pick} />
      <span>{children}</span>
    </label>
  );
}

function Account({ question, busy, reply }: Props) {
  const [chosen, setChosen] = useState<string | null>(null);
  const send = (event: FormEvent) => {
    event.preventDefault();
    if (chosen) reply({ account: chosen });
  };
  const choice = (value: string, label: string) => (
    <Choice key={value} name={question.id} checked={chosen === value} pick={() => setChosen(value)}>
      {label}
    </Choice>
  );
  return (
    <form onSubmit={send}>
      <fieldset>
        <legend>{T.account}</legend>
        {question.accounts?.map((a) => choice(a.id, a.ending ? T.accountEnding(a.ending) : T.accountPlain))}
        {choice('new', T.accountNew)}
      </fieldset>
      <button type="submit" className="button primary" disabled={busy || !chosen}>
        {T.save}
      </button>
    </form>
  );
}

function Replace({ question, busy, reply }: Props) {
  return (
    <>
      <p className="file">{T.thisFile(question.name)}</p>
      <div className="details-actions">
        <button type="button" className="button" disabled={busy} onClick={() => reply({ replace: true })}>
          {T.replace}
        </button>
        <button type="button" className="button" disabled={busy} onClick={() => reply({ replace: false })}>
          {T.leave}
        </button>
      </div>
    </>
  );
}

const said = (charge: { date: string; amount: string }) => [isoDate(charge.date), money(charge.amount)] as const;

function Lines({ question, busy, reply }: Props) {
  // For each line by its place in the list: the charge it is one with, or none for two charges.
  const [chosen, setChosen] = useState<Record<number, string | null>>({});
  const lines: Asked[] = question.lines ?? [];
  // A charge on a paper already in force has one answer: it is its own.
  const complete = lines.every((l, i) => l.line === null || chosen[i] !== undefined);
  const onlyHeld = lines.every((l) => l.line === null);
  const send = (event: FormEvent) => {
    event.preventDefault();
    if (!complete) return;
    if (question.id.startsWith('urn:harvest:txn/')) reply({ one: null });
    else reply({ lines: lines.map((l, i) => ({ line: l.line, charge: l.charge, one: chosen[i] ?? null })) });
  };
  return (
    <form onSubmit={send}>
      {lines.map((l, i) =>
        l.line === null ? (
          <p key={i}>{T.held(...said(l))}</p>
        ) : (
          <fieldset key={i}>
            <legend>{T.charge(...said(l))}</legend>
            {[...l.may_be.map((c) => [c.id, T.one(...said(c))] as const), [null, T.two] as const].map(([value, label]) => (
              <Choice key={value ?? 'two'} name={`${question.id} ${i}`} checked={chosen[i] === value} pick={() => setChosen({ ...chosen, [i]: value })}>
                {label}
              </Choice>
            ))}
          </fieldset>
        ),
      )}
      <button type="submit" className="button primary" disabled={busy || !complete}>
        {onlyHeld ? T.own : T.save}
      </button>
    </form>
  );
}
