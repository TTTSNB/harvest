// Every file he added, what became of it, and what he is asked to do.
import { useCallback, useEffect, useRef, useState } from 'react';
import { dateOf, periodText } from '../format';
import * as ipc from '../ipc';
import type { Code, DocumentRow, Done, Question, Status, System } from '../ipc';
import { TEXT, codeText } from '../messages';
import { useAsk } from '../poll';
import { Icon } from '../shell/Emblem';
import { Heading } from '../shell/Frame';
import { QuestionForm } from './Questions';

const T = TEXT.documents;
/** Files that wait for a step from him. */
const STEP: Code[] = ['does_not_add_up', 'rule', 'locked', 'damaged_file', 'reader_stopped', 'document_missing'];
const ASKED: Code[] = ['which_account', 'may_repeat', 'report_disagrees', 'replaces', 'overlaps'];
/** Statuses that are in order, waiting, or want him. */
const TONE: Partial<Record<Code, string>> = { filed: 'good', to_read: 'plain', later: 'plain', export: 'plain', not_readable: 'plain', out: 'plain' };

function kind(media: string): string {
  if (media === 'application/pdf') return T.kinds.pdf;
  if (media === 'text/csv') return T.kinds.csv;
  if (media.startsWith('image/')) return T.kinds.photo;
  if (media.includes('spreadsheet') || media.includes('excel')) return T.kinds.sheet;
  return media.startsWith('text/') ? T.kinds.text : T.kinds.other;
}

function Badge({ code }: { code: Code }) {
  return <span className={`badge ${TONE[code] ?? 'wants'}`}>{T.status[code] ?? T.kinds.other}</span>;
}

type Note = { text: string; click: string | null };
type Props = { system: System; status: Status | null; refresh: () => void };

export function Documents({ system, status, refresh }: Props) {
  const [rows, askRows] = useAsk(ipc.documents);
  const [asked, askQuestions] = useAsk(ipc.questions);
  const [selected, setSelected] = useState<string | null>(null);
  const [open, setOpen] = useState<string | null>(null);
  const [note, setNote] = useState<Note | null>(null);
  const [refused, setRefused] = useState<Code | null>(null);
  const [busy, setBusy] = useState(false);
  const opener = useRef<string | null>(null);
  const names = useRef(new Map<string, HTMLButtonElement>());

  const reload = useCallback(() => {
    askRows();
    askQuestions();
  }, [askRows, askQuestions]);
  // The list is read again only when something has happened to a file.
  const happened = status
    ? [status.stored, status.read, status.to_read, status.repeated, status.questions, status.backup.missing, status.not_taken.length].join()
    : '';
  useEffect(reload, [reload, happened]);

  const select = (id: string) => {
    opener.current = id;
    setRefused(null);
    setSelected(id);
  };
  const close = () => {
    setSelected(null);
    // After the list is back on the screen.
    requestAnimationFrame(() => names.current.get(opener.current ?? '')?.focus());
    names.current.get(opener.current ?? '')?.focus();
  };

  /** A change of his: what was refused stays on the screen, what was done can be undone. */
  const act = (call: () => Promise<Done>, done: string) => {
    if (busy) return;
    setBusy(true);
    setRefused(null);
    call().then(
      (answer) => {
        setBusy(false);
        if ('code' in answer) setRefused(answer.code);
        else {
          setOpen(null);
          setNote({ text: done, click: answer.click });
        }
        reload();
        refresh();
      },
      () => {
        setBusy(false);
        setRefused('io');
      },
    );
  };
  const undo = (click: string) =>
    ipc.undo(click).then((answer) => {
      setNote({ text: 'code' in answer ? codeText(answer.code, system) : T.undone, click: null });
      reload();
      refresh();
    }, () => setNote({ text: codeText('io', system), click: null }));
  const choose = () => {
    ipc.addFiles().then(refresh, () => {});
  };

  const all = rows ?? [];
  const questions = asked ?? [];
  const row = all.find((r) => r.id === selected) ?? null;

  return (
    <div className={row ? 'screen documents picked' : 'screen documents'}>
      <header className="screen-head">
        <div>
          <Heading>{TEXT.screens.documents}</Heading>
          <p className="muted">{T.about}</p>
        </div>
        {rows && <span className="note">{T.count(all.length)}</span>}
      </header>
      <section className="drop" aria-label={T.add}>
        <Icon name="documents" size={22} />
        <div className="drop-text">
          <div className="drop-title">{T.add}</div>
          <div className="note">{T.drop}</div>
          <Progress system={system} status={status} rows={rows} />
        </div>
        <button type="button" className="button primary" onClick={choose}>
          {T.choose}
        </button>
      </section>
      <NeedsYou
        system={system}
        status={status}
        rows={all}
        questions={questions}
        open={open}
        setOpen={(id) => {
          setRefused(null);
          setOpen(id);
        }}
        select={select}
        busy={busy}
        refused={open ? refused : null}
        reply={(question, reply) => act(() => ipc.answer(question.id, reply), T.answered)}
      />
      <div className="docs">
        <section className="panel list" aria-label={T.table}>
          <table className="files" aria-label={T.table}>
            <thead>
              <tr>
                {T.columns.map((column) => (
                  <th key={column} scope="col">
                    {column}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {all.map((r) => (
                <tr key={r.id} className={r.id === selected ? 'current' : undefined} onClick={() => select(r.id)}>
                  <th scope="row">
                    <button
                      type="button"
                      className="name"
                      title={r.name}
                      aria-expanded={r.id === selected}
                      ref={(button) => {
                        if (button) names.current.set(r.id, button);
                        else names.current.delete(r.id);
                      }}
                    >
                      {r.name}
                    </button>
                  </th>
                  <td>{kind(r.kind)}</td>
                  <td>{r.period && periodText(r.period)}</td>
                  <td>{dateOf(r.added)}</td>
                  <td>{r.lines || ''}</td>
                  <td>
                    <Badge code={r.code} />
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          {rows && !all.length && (
            <div className="empty">
              <p className="empty-title">{T.none}</p>
              <p>{T.noneText}</p>
            </div>
          )}
        </section>
        {row && (
          <Details
            key={row.id}
            system={system}
            row={row}
            question={questions.find((q) => q.id === row.id) ?? null}
            answer={(id) => {
              setRefused(null);
              setOpen(id);
              setSelected(null);
            }}
            remove={() => act(() => ipc.removeDocument(row.id), T.removed(row.name))}
            refused={open ? null : refused}
            busy={busy}
            close={close}
          />
        )}
      </div>
      {note && <Toast key={note.text + note.click} note={note} undo={undo} dismiss={() => setNote(null)} />}
    </div>
  );
}

function Toast({ note, undo, dismiss }: { note: Note; undo: (click: string) => void; dismiss: () => void }) {
  const button = useRef<HTMLButtonElement>(null);
  // What he answered has left the screen, and focus with it.
  useEffect(() => button.current?.focus(), []);
  return (
    <div className="toast" role="status">
      <span>{note.text}</span>
      {note.click && (
        <button type="button" className="button small" ref={button} onClick={() => undo(note.click!)}>
          {T.undo}
        </button>
      )}
      <button type="button" className="button small" ref={note.click ? undefined : button} onClick={dismiss}>
        {T.dismiss}
      </button>
    </div>
  );
}

/** One line on how far it is. That all is in is said only when nothing is left out, waiting or lost. */
function Progress({ system, status, rows }: { system: System; status: Status | null; rows: DocumentRow[] | null }) {
  if (!status) return null;
  const { watched, inbox } = status;
  const lines: string[] = [];
  let bar: [number, number] | null = null;
  const stopped = status.pause === 'disk_full' || status.pause === 'reader_stuck';
  if (!stopped && status.adding) {
    bar = [status.stored, status.found];
    lines.push(T.adding(...bar));
  } else if (!stopped && status.to_read > 0) {
    bar = [status.read, status.read + status.to_read];
    lines.push(T.reading(...bar));
  }
  if (inbox.state === 'folder_missing') lines.push(T.inboxLost);
  else if (inbox.state === 'too_many_files') lines.push(codeText('too_many_files', system));
  if (watched && watched.state !== 'watching') lines.push(codeText(watched.state, system, { n: watched.waiting }));
  if (inbox.waiting > 0 || (watched?.state === 'watching' && watched.waiting > 0)) lines.push(T.settling);
  const quiet = !lines.length && !status.pause && !status.not_taken.length && rows !== null && !rows.some((r) => r.code === 'to_read');
  if (quiet) lines.push(T.done);
  return (
    <div className="progress" role="status">
      {bar && <progress aria-label={T.progress} value={bar[0]} max={bar[1]} />}
      {lines.map((line) => (
        <div key={line}>{line}</div>
      ))}
    </div>
  );
}

type NeedsProps = {
  system: System;
  status: Status | null;
  rows: DocumentRow[];
  questions: Question[];
  open: string | null;
  setOpen: (id: string | null) => void;
  select: (id: string) => void;
  busy: boolean;
  refused: Code | null;
  reply: (question: Question, reply: ipc.Reply) => void;
};

function NeedsYou({ system, status, rows, questions, open, setOpen, select, busy, refused, reply }: NeedsProps) {
  const notices: string[] = [];
  const pause = status?.pause;
  if (pause === 'disk_full' || pause === 'reader_stuck' || pause === 'settings_lost') notices.push(codeText(pause, system));
  // "Everything else is backed up" is said only when it is.
  const backup = status?.backup;
  if (backup?.missing && backup.code === 'backup_good') notices.push(codeText('documents_missing', system, { n: backup.missing }));
  const steps = rows.filter((r) => STEP.includes(r.code));
  const left = status?.not_taken ?? [];
  const total = notices.length + questions.length + steps.length + left.length;
  if (!total) return null;
  return (
    <section className="panel needs" aria-labelledby="needs-title">
      <div className="panel-head">
        <h2 id="needs-title">{T.needs}</h2>
        <span>{T.needsCount(total)}</span>
      </div>
      <ul>
        {notices.map((text) => (
          <li key={text} className="need">
            <p className="need-what">{text}</p>
          </li>
        ))}
        {questions.map((q) => (
          <li key={q.id} className="need">
            <div className="need-row">
              <div>
                <p className="need-what">{codeText(q.code, system, { ending: q.ending, other: q.other })}</p>
                <p className="note">
                  <span className="file">{q.name}</span>
                  {q.files > 1 && ` · ${T.asksFiles(q.files)}`}
                </p>
              </div>
              <button type="button" className="button" aria-expanded={open === q.id} onClick={() => setOpen(open === q.id ? null : q.id)}>
                {open === q.id ? T.later : T.answer}
              </button>
            </div>
            {open === q.id && <QuestionForm question={q} system={system} busy={busy} refused={refused} reply={(r) => reply(q, r)} />}
          </li>
        ))}
        {steps.map((r) => (
          <li key={r.id} className="need">
            <div className="need-row">
              <div>
                <p className="need-what file">{r.name}</p>
                <p className="note">{codeText(r.code, system)}</p>
              </div>
              <button type="button" className="button" onClick={() => select(r.id)}>
                {T.details}
              </button>
            </div>
          </li>
        ))}
        {left.map((file, i) => (
          <li key={`${i} ${file.name}`} className="need">
            <p className="need-what file">{file.name}</p>
            <p className="note">{codeText(file.code, system)}</p>
          </li>
        ))}
      </ul>
    </section>
  );
}

type DetailsProps = {
  system: System;
  row: DocumentRow;
  question: Question | null;
  answer: (id: string) => void;
  remove: () => void;
  refused: Code | null;
  busy: boolean;
  close: () => void;
};

function Details({ system, row, question, answer, remove, refused, busy, close }: DetailsProps) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), []);
  const asks = ASKED.includes(row.code);
  // In force: its figures are counted.
  const inForce = row.code === 'filed' || (row.code === 'document_missing' && row.lines > 0);
  return (
    <aside className="panel details" aria-label={T.panel} onKeyDown={(e) => e.key === 'Escape' && close()}>
      <div className="details-head">
        <h2 ref={heading} tabIndex={-1}>
          {row.name}
        </h2>
        <Badge code={row.code} />
      </div>
      <div className="details-body">
        <div>
          <h3>{T.means}</h3>
          <p>{asks ? T.asks : codeText(row.code, system)}</p>
        </div>
        <div>
          <h3>{T.toDo}</h3>
          <p>{asks ? T.askedAbove : T.todo[row.code]}</p>
        </div>
        <p className="error" role="alert">
          {refused && codeText(refused, system)}
        </p>
        <div className="details-actions">
          {question && (
            <button type="button" className="button primary" onClick={() => answer(question.id)}>
              {T.answerThis}
            </button>
          )}
          {inForce && (
            <button type="button" className="button" disabled={busy} onClick={remove}>
              {T.remove}
            </button>
          )}
          <button type="button" className="button" onClick={close}>
            {T.close}
          </button>
        </div>
      </div>
      <dl>
        <div>
          <dt>{T.type}</dt>
          <dd>{kind(row.kind)}</dd>
        </div>
        <div>
          <dt>{T.added}</dt>
          <dd>{dateOf(row.added)}</dd>
        </div>
        {row.period && (
          <div>
            <dt>{T.period}</dt>
            <dd>{periodText(row.period)}</dd>
          </div>
        )}
        {row.lines > 0 && (
          <div>
            <dt>{T.lines}</dt>
            <dd>{row.lines}</dd>
          </div>
        )}
      </dl>
    </aside>
  );
}
