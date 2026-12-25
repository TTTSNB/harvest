// What he is asked about one file: one form for each kind. He chooses, then saves; nothing is
// chosen for him.
import { useId, useState, type FormEvent, type ReactNode } from 'react';
import { isoDate, money, periodText } from '../format';
import type * as ipc from '../ipc';
import type { Asked, Code, Question, System } from '../ipc';
import { TEXT, refusalText } from '../messages';
import { ReportLink } from './help/Report';

const T = TEXT.documents;
/** Refusals that mean the file now asks something else. */
const ASKS: Code[] = ['which_account', 'may_repeat', 'report_disagrees', 'replaces', 'overlaps'];

type Props = {
  question: Question;
  /** The two choices, where they are not those of a newer copy. */
  labels?: [string, string];
  system: System;
  busy: boolean;
  refused: Code | null;
  /** The files a refusal is about. */
  named?: { file?: string; other?: string };
  reply: (reply: ipc.Reply) => void;
  /** Closes the question, with nothing sent. */
  later?: () => void;
};

export function QuestionForm(props: Props) {
  const { question, refused, named, system } = props;
  return (
    <div className="question">
      {question.twin ? (
        <Same {...props} />
      ) : question.batch ? (
        <Files {...props} />
      ) : question.code === 'which_account' ? (
        <Account {...props} />
      ) : question.code === 'replaces' || question.code === 'overlaps' ? (
        <Replace {...props} />
      ) : (
        <Lines {...props} />
      )}
      <p className="error" role="alert">
        {refused && (ASKS.includes(refused) ? T.another : refusalText(refused, system, named))}
      </p>
      {refused && !ASKS.includes(refused) && <ReportLink code={refused} />}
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

/** What is known of an account. No name is sent yet. */
function known(a: ipc.AccountChoice): string {
  const papers = a.from && a.to && T.accountPapers(periodText([a.from, a.to]));
  return [T.accountKinds[a.kind ?? ''], a.name, papers].filter(Boolean).join(' · ');
}

function Account({ question, busy, reply }: Props) {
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
        {question.accounts?.map((a) => choice(a.id, label(a.ending), known(a)))}
        {choice('new', T.accountNew)}
      </fieldset>
    </Form>
  );
}

function Replace({ question, labels, busy, reply }: Props) {
  const [chosen, setChosen] = useState<boolean | null>(null);
  const other = question.other ?? T.theOther;
  // A corrected statement often has the name of the one it corrects.
  const same = other === question.name;
  const [first, second] = labels ?? (same ? [T.countNew(question.name), T.countEarlier(other)] : [T.countFile(question.name), T.countFile(other)]);
  const choices: [boolean, string][] = [[true, first], [false, second]];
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

/** An account in words, with no account ever shown by its number in the records. */
function named(a: ipc.AccountChoice): string {
  const kind = T.accountKinds[a.kind ?? ''] ?? T.account;
  return a.ending ? `${kind}, ${T.accountEnds(a.ending)}` : kind;
}

function Files({ question, busy, reply, later }: Props) {
  const files = question.batch ?? [];
  const [account, setAccount] = useState<string | null>(null);
  const [unticked, setUnticked] = useState<Record<string, boolean>>({});
  const [word, setWord] = useState<Record<string, 'yes' | 'no' | 'later'>>({});
  const asksAccount = question.code === 'which_account';
  const ticked = files.filter((f) => !unticked[f.id]);
  const ready = ticked.length > 0 && ticked.every((f) => !f.complete || word[f.id] !== undefined);
  const answered = ticked.filter((f) => word[f.id] !== 'later');
  // Nothing to say of any file needs no account either.
  const complete = ready && (!asksAccount || account !== null || answered.length === 0);
  const send = () => {
    if (!answered.length) return later?.();
    const sent = answered.map((f) => ({ id: f.id, ask: f.ask, count: f.complete ? word[f.id] === 'yes' : null }));
    reply({ files: { account: asksAccount ? account : null, files: sent } });
  };
  const radio = (name: string, value: string, checked: boolean, pick: () => void, label: string, detail?: string) => (
    <Choice key={value} name={name} checked={checked} pick={pick} label={label} detail={detail} />
  );
  const end = (e: ipc.Complete['first']) => [isoDate(e.date), e.text, money(e.amount)].filter(Boolean).join(', ');
  return (
    <Form ready={complete} busy={busy} button={T.save} note={T.undoAfter} send={send}>
      {asksAccount && (
        <fieldset>
          <legend>{T.account}</legend>
          {question.accounts?.map((a) => radio(question.id, a.id, account === a.id, () => setAccount(a.id), named(a), known(a)))}
          {radio(question.id, 'new', account === 'new', () => setAccount('new'), T.newAccount)}
        </fieldset>
      )}
      {files.map((f) => (
        <fieldset key={f.id}>
          <legend>
            {files.length > 1 ? (
              <label className="choice">
                <input type="checkbox" checked={!unticked[f.id]} onChange={() => setUnticked({ ...unticked, [f.id]: !unticked[f.id] })} />
                <span className="file">{f.name}</span>
              </label>
            ) : (
              <span className="file">{f.name}</span>
            )}
          </legend>
          {f.complete && !unticked[f.id] && (
            <>
              <p>{T.complete(f.complete.rows, money(f.complete.out), money(f.complete.into), end(f.complete.first), end(f.complete.last))}</p>
              {(['yes', 'no', 'later'] as const).map((value) =>
                radio(`${question.id} ${f.id}`, value, word[f.id] === value, () => setWord({ ...word, [f.id]: value }),
                  { yes: T.countIt, no: T.leaveIt, later: T.askLater }[value]),
              )}
            </>
          )}
        </fieldset>
      ))}
    </Form>
  );
}

function Same({ question, busy, reply }: Props) {
  const [chosen, setChosen] = useState<boolean | null>(null);
  const twin = question.twin!;
  const [from, to] = [named(twin.from), named(twin.to)];
  const choices: [boolean, string][] = [[true, T.twinYes], [false, T.twinNo(from, to, twin.files.length, twin.others)]];
  return (
    <Form ready={chosen !== null} busy={busy} button={T.save} note={T.undoAfter} send={() => reply({ same: chosen! })}>
      <p>{T.twin(twin.same, twin.rows, twin.files, from, to, twin.others, twin.moved)}</p>
      <table className="alike">
        <thead>
          <tr>
            {T.twinSides(from, to, twin.files, twin.others).map((side, i) => (
              <th key={i} scope="col">
                {side}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {twin.examples.map(([a, b]) => (
            <tr key={`${a.id} ${b.id}`}>
              <td>{said(a)}</td>
              <td>{said(b)}</td>
            </tr>
          ))}
        </tbody>
      </table>
      <fieldset>
        <legend>{T.account}</legend>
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
  // A held charge that a row of this file is offered beside has its answer there.
  const offered = new Set(lines.flatMap((l) => (l.line === null ? [] : l.may_be.map((c) => c.id))));
  const send = () => {
    if (question.id.startsWith('urn:harvest:txn/')) reply({ one: null });
    else reply({ lines: lines.map((l, i) => ({ line: l.line, charge: l.charge, one: chosen[i] ?? null })) });
  };
  return (
    <Form ready={complete} busy={busy} button={onlyHeld ? T.own : T.save} note={T.undoAfter} send={send}>
      {lines.map((l, i) =>
        l.line === null ? (
          offered.has(l.charge ?? '') ? null : <p key={i}>{onlyHeld ? T.alone(said(l)) : T.held(said(l))}</p>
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
