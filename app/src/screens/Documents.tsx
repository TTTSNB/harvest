// Every file he added, what became of it, and what he is asked to do.
import { useEffect, useRef, useState } from 'react';
import { dateOf, daysSince, isoDate, money, periodText } from '../format';
import { Outcome, useClick, type Answered, type Line } from '../Click';
import * as ipc from '../ipc';
import type { Code, DocumentRow, Question, Status, System, Which } from '../ipc';
import { TEXT, codeText, listed, refusalText } from '../messages';
import { Icon } from '../shell/Emblem';
import { Heading } from '../shell/Frame';
import { ReportLink } from './help/Report';
import { QuestionForm } from './Questions';
import { CloudQuestion } from './settings/CloudQuestion';
import { WB } from './workbooks/words';

const T = TEXT.documents;
/** Files that wait for a step from him. */
export const STEP: Code[] = ['resaved', 'cut_short', 'bad_row', 'unknown_word', 'table_sum', 'statement_not_read', 'does_not_add_up', 'rule', 'locked', 'damaged_file', 'reader_stopped', 'document_missing', 'old_workbook'];
/** Files that do not count and can be left out: the year then no longer waits for them. Not a photo, a receipt or a form
    HARVEST does not know, which are kept for the packet and are no statement it has failed to read. */
export const LEAVE: Code[] = [...STEP, 'table_too_large', 'no_rows', 'export', 'other_spreadsheet', 'workbook_too_large'];
export const ASKED: Code[] = ['not_proven', 'which_account', 'may_repeat', 'report_disagrees', 'replaces', 'overlaps'];
/** Statuses that are in order, waiting, or want him. */
const TONE: Partial<Record<Code, string>> = {
  filed: 'good', to_read: 'plain', later: 'plain', export: 'plain', no_rows: 'plain', table_too_large: 'plain', not_readable: 'plain', out: 'plain',
  past_workbook: 'good', blank_workbook: 'plain', other_spreadsheet: 'plain', workbook_too_large: 'plain', own_export: 'plain',
};

function kind(media: string): string {
  if (media === 'application/pdf') return T.kinds.pdf;
  if (media === 'text/csv') return T.kinds.csv;
  if (media.startsWith('image/')) return T.kinds.photo;
  if (media.includes('spreadsheet') || media.includes('excel')) return T.kinds.sheet;
  return media.startsWith('text/') ? T.kinds.text : T.kinds.other;
}

type Act = 'backup' | 'check' | 'settings' | { choose: Which };
export type Problem = { about?: string; text: string; button?: { label: string; act: Act } };

const button = (label: string, act: Act) => ({ label, act });

/** What is wrong with the backup or a folder, each with the one button that works on it. */
function problems(system: System, status: Status): Problem[] {
  const out: Problem[] = [];
  const { pause, backup: b, inbox, watched } = status;
  // Those that only closing and opening HARVEST can mend say so, and have no button.
  if (pause && ['disk_full', 'reader_stuck', 'list_unread', 'list_lost', 'part_stopped'].includes(pause)) out.push({ text: codeText(pause, system) });
  if (pause === 'settings_lost') out.push({ text: codeText(pause, system), button: button(T.openSettings, 'settings') });
  // Windows has moved Documents into OneDrive: this says why the inbox is not where it was, so the plain "cannot find" is left out.
  const moved = pause === 'inbox_moved';
  if (moved) out.push({ text: codeText(pause, system), button: button(T.inboxFolder, { choose: 'inbox' }) });
  // "Everything else is backed up" is said only when it is.
  if (b.missing && b.code === 'backup_good') out.push({ text: codeText('documents_missing', system, { n: b.missing }) });
  const text = () => codeText(b.code, system, { days: b.at === null ? undefined : daysSince(b.at) });
  // A drive that is away for a day is not yet trouble (section 6 says when it is).
  const overdue = b.late || b.at === null;
  if (b.code === 'backup_none' && !b.label) out.push({ text: text(), button: button(T.choosePlace, { choose: 'backup' }) });
  if (b.code === 'backup_late' || b.code === 'backup_no_sheet') out.push({ text: text(), button: button(T.backUp, 'backup') });
  if (overdue && (b.code === 'backup_place_missing' || b.code === 'backup_failed')) out.push({ text: text(), button: button(T.backUp, 'backup') });
  if (overdue && b.code === 'backup_full') out.push({ text: text(), button: button(T.anotherPlace, { choose: 'backup' }) });
  if (b.code === 'records_fault') out.push({ text: TEXT.settings.fault, button: button(T.checkBackup, 'check') });
  if ((inbox.state === 'folder_missing' && !moved) || inbox.state === 'too_many_files') {
    const lost = inbox.state === 'folder_missing' ? T.inboxLost : T.inboxMany;
    out.push({ text: lost, button: button(T.inboxFolder, { choose: 'inbox' }) });
  }
  if (watched && (watched.state === 'folder_missing' || watched.state === 'too_many_files')) {
    out.push({ about: TEXT.settings.drive, text: codeText(watched.state, system), button: button(T.driveFolder, { choose: 'watched' }) });
  }
  return out;
}

/** What waits for him: the one list behind "Needs you" and the number on the rail. */
export function needs(system: System, status: Status | null, rows: DocumentRow[], questions: Question[]) {
  const wrong = status ? problems(system, status) : [];
  const steps = rows.filter((r) => STEP.includes(r.code));
  const left = status?.not_taken ?? [];
  return { wrong, questions, steps, left, total: wrong.length + questions.length + steps.length + left.length };
}

/** What is to be done about a file; for a kind not read yet, what comes later. */
function todo(row: DocumentRow): string {
  if (row.code !== 'later') return T.todo[row.code];
  return kind(row.kind) === T.kinds.photo ? T.comes.photo : T.comes.other;
}

function Badge({ code }: { code: Code }) {
  return <span className={`badge ${TONE[code] ?? 'wants'}`}>{T.status[code] ?? T.kinds.other}</span>;
}

type Props = {
  system: System;
  status: Status | null;
  refresh: () => void;
  rows: DocumentRow[] | null;
  asked: Question[] | null;
  reload: () => void;
  openSettings: () => void;
  /** The page of his past workbooks. */
  workbooks: () => void;
  /** The file whose question is to be open. */
  wanted?: string;
};

export function Documents({ system, status, refresh, rows, asked, reload, openSettings, wanted, workbooks }: Props) {
  // What he is asked before "Count again" takes another file out.
  const [rival, setRival] = useState<Question | null>(null);
  const root = useRef<HTMLDivElement>(null);
  // The question just answered, until the list without it is here.
  const answered = useRef<string | null>(null);
  const [failed, setFailed] = useState<{ text: string; code: Code; service?: string } | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [open, setOpen] = useState<string | null>(wanted ?? null);
  const [refused, setRefused] = useState<Code | null>(null);
  // The files a refusal is about.
  const [named, setNamed] = useState<{ file?: string; other?: string }>({});
  // Every change of his goes through `Click`: one at a time, and a year he has begun is asked about.
  const click = useClick();
  const busy = click.busy;
  const opener = useRef<string | null>(null);
  const names = useRef(new Map<string, HTMLButtonElement>());

  // A file still being read is asked about again shortly.
  useEffect(() => {
    if (!asked?.some((q) => q.code === 'still_reading')) return;
    const timer = setTimeout(reload, 1500);
    return () => clearTimeout(timer);
  }, [asked, reload]);

  const select = (id: string) => {
    opener.current = id;
    setRival(null);
    setRefused(null);
    setSelected(id);
  };
  const close = () => {
    setSelected(null);
    // After the list is back on the screen.
    requestAnimationFrame(() => names.current.get(opener.current ?? '')?.focus());
    names.current.get(opener.current ?? '')?.focus();
  };

  // After an answer: the next question, else a heading. Never Undo, where a second press of Enter
  // would take the answer back.
  useEffect(() => {
    const done = answered.current;
    if (done === null) return;
    answered.current = null;
    const next =
      root.current?.querySelector<HTMLElement>(`[data-answer]:not([data-answer="${done}"])`) ??
      root.current?.querySelector<HTMLElement>('#needs-title') ??
      root.current?.querySelector<HTMLElement>('h1');
    next?.focus();
  }, [asked]);

  /** A change of his: what was refused stays on the screen, what was done can be undone. */
  const act = (what: string, saved: () => Promise<boolean>, call: (on: ipc.Sorting) => Promise<object>, done: string, question?: string) => {
    if (busy) return;
    setRefused(null);
    const read = () => {
      reload();
      refresh();
    };
    void click.send({
      form: 'documents',
      what,
      saved,
      send: call,
      effect: false,
      // Some of it may be done and the rest not: both are said, and Undo takes back what was.
      line: (_, answer) => (answer.only ? TEXT.documents.joined(answer.count as number) : done),
      rows: joinedRows,
      after: (undone) => {
        // After an answer the focus goes past its question, after its Undo to any.
        answered.current = question && !undone ? question : '';
        setRival(null);
        setOpen(null);
      },
      refused: (answer) => {
        const said = answer as unknown as { code: Code; question?: Question; file?: string; other?: string };
        // From "Count again": the question itself, to be shown beside the file.
        if (said.question && !question) setRival(said.question);
        setNamed({ file: said.file, other: said.other });
        setRefused(said.code === 'replaces' && !question ? null : said.code);
        read();
      },
    });
  };
  /** Runs what a problem's button does, or his answer to the question it led to. */
  const run = (text: string, call: Promise<object>) => {
    setFailed(null);
    call.then(
      (answer) => {
        if ('code' in answer && answer.code === 'place_synced' && 'service' in answer) setFailed({ text, code: 'place_synced', service: String(answer.service) });
        else if ('code' in answer && answer.code !== 'nothing_chosen') setFailed({ text, code: answer.code as Code });
        refresh();
      },
      () => setFailed({ text, code: 'io' }),
    );
  };
  /** The one button of a problem. */
  const solve = ({ text, button: b }: Problem) => {
    const todo = b!.act;
    if (todo === 'settings') return openSettings();
    run(text, todo === 'backup' ? ipc.backupNow() : todo === 'check' ? ipc.checkBackup() : ipc.choosePlace(todo.choose));
  };
  const choose = () => {
    ipc.addFiles().then(refresh, () => {});
  };

  const all = rows ?? [];
  const questions = asked ?? [];
  const row = all.find((r) => r.id === selected) ?? null;

  return (
    <div ref={root} className={row ? 'screen documents picked' : 'screen documents'}>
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
          <div className="note hint">{T.drop}</div>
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
        named={named}
        reply={(question, reply) =>
          act(TEXT.click.answerAbout(question.name), async () => !(await ipc.questions()).some((q) => q.id === question.id), () => ipc.answer(question.id, question.ask, reply), T.answered, question.id)
        }
        solve={solve}
        failed={failed}
        answer={(text, yes) => run(text, yes ? ipc.usePlaceAnyway() : ipc.choosePlace('inbox'))}
        dismiss={(token) => {
          ipc.dismissDropped(token).then(refresh, () => {});
        }}
      />
      <Outcome form="documents" refusals={false} />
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
            workbooks={workbooks}
            system={system}
            row={row}
            question={questions.find((q) => q.id === row.id || q.batch?.some((f) => f.id === row.id)) ?? null}
            answer={(id) => {
              setRefused(null);
              setOpen(id);
              setSelected(null);
            }}
            remove={() => act(TEXT.click.stopCounting(row.name), () => counts(row.id, false), (on) => ipc.removeDocument(row.id, on), T.removed(row.name))}
            leave={() => act(TEXT.click.leaveOut(row.name), () => counts(row.id, false), (on) => ipc.removeDocument(row.id, on), T.leftOut(row.name))}
            add={choose}
            countAgain={() => act(TEXT.click.countAgain(row.name), () => counts(row.id, true), (on) => ipc.countAgain(row.id, undefined, on), T.takenBackIn(row.name))}
            onePayment={(charge, other) =>
              act(
                TEXT.click.onePayment(money(other.amount)),
                async () => !(await ipc.onlyHere(row.id))?.only.some((o) => o.charge === charge),
                (on) => ipc.thatPayment(charge, other.id, on),
                T.countedOnce(money(other.amount)),
              )
            }
            rival={rival?.id === row.id ? rival : null}
            choose={(one) => {
              if (one) return act(TEXT.click.countAgain(row.name), () => counts(row.id, true), (on) => ipc.countAgain(row.id, rival!.ask, on), T.takenBackIn(row.name));
              setRival(null);
              click.say(T.unchanged);
            }}
            refused={open ? null : refused}
            busy={busy}
            close={close}
          />
        )}
      </div>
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
  // A lost or overfull folder is under "Needs you".
  if (watched && !['watching', 'folder_missing', 'too_many_files', 'part_stopped'].includes(watched.state)) {
    lines.push(codeText(watched.state, system, { n: watched.waiting }));
  }
  if (inbox.waiting > 0 || (watched?.state === 'watching' && watched.waiting > 0)) lines.push(T.settling);
  const folders = inbox.state === 'watching' && (!watched || watched.state === 'watching');
  // Nothing was added is not "everything was added".
  const quiet = !lines.length && folders && !status.pause && !status.not_taken.length && !!rows?.length && !rows.some((r) => r.code === 'to_read');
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
  named: { file?: string; other?: string };
  reply: (question: Question, reply: ipc.Reply) => void;
  dismiss: (token: string) => void;
  solve: (problem: Problem) => void;
  failed: { text: string; code: Code; service?: string } | null;
  /** His answer to the question about a folder that is copied: yes, or another folder. */
  answer: (text: string, yes: boolean) => void;
};

/** The line that says what is asked, before its form is opened. */
function title(system: System, q: Question): string {
  if (q.batch && q.code === 'which_account') return q.files > 1 ? T.whichFiles(q.files) : T.whichFile;
  // Only charges with nothing to compare: nothing is said to look like anything.
  if (q.lines?.length && q.lines.every((l) => l.line === null)) return T.aloneTitle;
  return codeText(q.code, system, { ending: q.ending, other: q.other, name: q.name });
}

/** More than this and the rest waits behind a button. */
const SHOWN = 8;

/** Whether a file counts, or is left out, as the click was to have it. */
const counts = async (id: string, wanted: boolean) => (await ipc.documents()).some((row) => row.id === id && (row.code !== 'out') === wanted);

/** A payment's name and amount. */
const said = (o: Pick<ipc.OnlyOne, 'text' | 'amount'>) => [o.text, TEXT.documents.moved(money(o.amount))].filter(Boolean).join(', ');

/** The payments only one of two joined lists shows, else what changed, a line for each figure. */
function joinedRows(answer: Answered, line: Line): string[] | undefined {
  const only = answer.only as ipc.OnlyOne[] | undefined;
  if (!only) return answer.changed?.map(line);
  const rows = only.map((o) => TEXT.documents.onlyOne(isoDate(o.date), said(o), o.file));
  const count = answer.count as number;
  if (count > rows.length) rows.push(TEXT.documents.andMore(count - rows.length));
  return rows;
}

function NeedsYou({ system, status, rows, questions, open, setOpen, select, busy, refused, named, reply, dismiss, solve, failed, answer }: NeedsProps) {
  const [all, setAll] = useState(false);
  const { wrong, steps, left, total } = needs(system, status, rows, questions);
  // The changed question may now be asked of another file: say so all the same.
  const moved = refused === 'question_changed' && !questions.some((q) => q.id === open);
  if (!total && !moved) return null;
  const items = [
    ...wrong.map((p) => (
      <li key={p.text} className="need wrong">
        <div className="need-row">
          <div>
            <p className="need-what">{p.text}</p>
            {p.about && <p className="note">{p.about}</p>}
            {failed?.text === p.text && failed.service && (
              <CloudQuestion service={failed.service} system={system} yes={() => answer(p.text, true)} another={() => answer(p.text, false)} />
            )}
            {failed?.text === p.text && !failed.service && (
              <>
                <p className="error" role="alert">
                  {codeText(failed.code, system)}
                </p>
                <ReportLink code={failed.code} />
              </>
            )}
          </div>
          {p.button && (
            <button type="button" className="button" onClick={() => solve(p)}>
              {p.button.label}
            </button>
          )}
        </div>
      </li>
    )),
    ...questions.map((q) => (
      <li key={q.id} className="need">
        <div className="need-row">
          <div>
            <p className="need-what">{title(system, q)}</p>
            <p className="note">
              {!(q.batch && q.files > 1) && <span className="file">{q.name}</span>}
              {q.files > 1 && !q.batch && !q.twin && ` · ${T.asksFiles(q.files)}`}
            </p>
          </div>
          {q.code !== 'still_reading' && <button type="button" className={open === q.id ? 'button' : 'button primary'} data-answer={q.id} aria-expanded={open === q.id} onClick={() => setOpen(open === q.id ? null : q.id)}>
            {open === q.id ? T.later : T.answer}
          </button>}
        </div>
        {/* A question that has changed starts with nothing chosen. */}
        {open === q.id && <QuestionForm key={q.ask ?? q.code} question={q} system={system} busy={busy} refused={refused} named={named} reply={(r) => reply(q, r)} later={() => setOpen(null)} />}
      </li>
    )),
    ...steps.map((r) => (
      <li key={r.id} className="need">
        <div className="need-row">
          <div>
            <p className="need-what file">{r.name}</p>
            <p className="note">{codeText(r.code, system, { at: r.row })}</p>
          </div>
          <button type="button" className="button" onClick={() => select(r.id)}>
            {T.details}
          </button>
        </div>
      </li>
    )),
    ...left.map((file, i) => (
      <li key={`${i} ${file.name}`} className="need">
        <div className="need-row">
          <div>
            <p className="need-what file">{file.name}</p>
            <p className="note">{file.code === 'io' ? T.notCopied : codeText(file.code, system)}</p>
          </div>
          {file.dismiss && (
            <button type="button" className="link" aria-label={file.folder ? undefined : T.dismissOf(file.name)} onClick={() => dismiss(file.dismiss!)}>
              {file.folder ? T.dismissFolder(file.folder) : T.dismiss}
            </button>
          )}
        </div>
      </li>
    )),
  ];
  return (
    <section className="panel needs" aria-labelledby="needs-title">
      <div className="panel-head">
        <h2 id="needs-title" tabIndex={-1}>
          {T.needs}
        </h2>
        <span>{T.needsCount(total)}</span>
      </div>
      {moved && (
        <>
          <p className="need error" role="alert">
            {codeText('question_changed', system)}
          </p>
          <ReportLink code="question_changed" />
        </>
      )}
      <ul>{all ? items : items.slice(0, SHOWN)}</ul>
      {!all && items.length > SHOWN && (
        <button type="button" className="link more" onClick={() => setAll(true)}>
          {T.showAll(items.length)}
        </button>
      )}
    </section>
  );
}

type DetailsProps = {
  workbooks: () => void;
  system: System;
  row: DocumentRow;
  question: Question | null;
  answer: (id: string) => void;
  remove: () => void;
  /** Leaves out a file that does not count. */
  leave: () => void;
  /** The file window, for a better copy. */
  add: () => void;
  /** A row only this file shows is the payment `other`. */
  onePayment: (charge: string, other: ipc.Charge) => void;
  countAgain: () => void;
  rival: Question | null;
  choose: (this_one: boolean) => void;
  refused: Code | null;
  busy: boolean;
  close: () => void;
};

function Details({ workbooks, system, row, question, answer, remove, leave, add, countAgain, onePayment, rival, choose, refused, busy, close }: DetailsProps) {
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => heading.current?.focus(), []);
  // The button he pressed has gone with the status it changed.
  useEffect(() => {
    if (document.activeElement === document.body) heading.current?.focus();
  }, [row.code]);
  const asks = ASKED.includes(row.code);
  // Payments of this file that another file of its account should show and does not.
  const [only, setOnly] = useState<ipc.OnlyHere | null>(null);
  // The file whose whole list he asked to see.
  const [whole, setWhole] = useState<string | null>(null);
  useEffect(() => {
    let gone = false;
    const show = (found: ipc.OnlyHere | null) => !gone && setOnly(found);
    if (row.code !== 'filed') show(null);
    else ipc.onlyHere(row.id).then(show, () => show(null));
    return () => {
      gone = true;
    };
  }, [row]);
  // In force: its figures are counted.
  const inForce = row.code === 'filed' || (row.code === 'document_missing' && row.lines > 0);
  // Not counted, and not a file the packet needs: the way out of a year that waits for it.
  const canLeave = LEAVE.includes(row.code) && !inForce;
  return (
    <aside className="panel details" aria-label={T.panel} onKeyDown={(e) => e.key === 'Escape' && close()}>
      <div className="details-head">
        <div className="details-title">
          <h2 ref={heading} tabIndex={-1}>
            {row.name}
          </h2>
          <button type="button" className="button small" onClick={close}>
            {T.close}
          </button>
        </div>
        <Badge code={row.code} />
      </div>
      <div className="details-body">
        <div>
          <h3>{T.means}</h3>
          <p>{asks ? T.asks : codeText(row.code, system, { at: row.row })}</p>
        </div>
        <div>
          <h3>{T.toDo}</h3>
          {!(asks && question) && <p>{asks ? T.askedAbove : todo(row)}</p>}
        </div>
        {(T.status[row.code] === 'Not counted' || row.code === 'damaged_file' || row.code === 'reader_stopped') && <ReportLink code={row.code} />}
        {only && (
          <div className="note">
            <p>{T.onlyHere(only.only.length, listed(only.others), only.others.length > 1)}</p>
            <ul>
              {(whole === row.id ? only.only : only.only.slice(0, SHOWN)).map((o, i) => (
                <li key={i}>
                  {`${isoDate(o.date)}, ${said(o)}`}
                  {o.may_be?.map((c) => (
                    <button key={c.id} type="button" className="link" disabled={busy} onClick={() => onePayment(o.charge, c)}>
                      {T.samePayment(`${isoDate(c.date)}, ${said(c)}`, money(c.amount))}
                    </button>
                  ))}
                </li>
              ))}
            </ul>
            {whole !== row.id && only.only.length > SHOWN && (
              <button type="button" className="link more" onClick={() => setWhole(row.id)}>
                {T.showAll(only.only.length)}
              </button>
            )}
          </div>
        )}
        {row.checked && (
          <div>
            <h3>{T.checkedTitle}</h3>
            {row.known !== undefined && <p>{T.rows(row.lines + (row.aside ?? 0), row.known, row.aside ?? 0)}</p>}
            {row.pending !== undefined && <p>{T.notFinal(row.pending)}</p>}
            <p>{T.checked[row.checked](row.period ? isoDate(row.period[0]) : '', row.period ? isoDate(row.period[1]) : '')}</p>
          </div>
        )}
        {row.put_back && <p className="note">{T.putBack}</p>}
        {row.copy && <p className="note">{T.copyThere}</p>}
        <p className="error" role="alert">
          {refused && refusalText(refused, system)}
        </p>
        {refused && <ReportLink code={refused} />}
        {rival && (
          <div className="rival">
            <p>{T.countsNow(rival.other ?? '', rival.name)}</p>
            <QuestionForm
              key={rival.ask}
              question={rival}
              labels={rival.other === rival.name ? [T.countOut(rival.name), T.countNow(rival.name)] : undefined}
              system={system}
              busy={busy}
              refused={null}
              reply={(r) => 'replace' in r && choose(r.replace)}
            />
          </div>
        )}
        <div className="details-actions">
          {question && (
            <button type="button" className="button primary" onClick={() => answer(question.id)}>
              {T.answerThis}
            </button>
          )}
          {row.code === 'past_workbook' && (
            <button type="button" className="button" onClick={workbooks}>
              {WB.look}
            </button>
          )}
          {canLeave && (
            <button type="button" className="button primary" disabled={busy} onClick={add}>
              {T.addCopy}
            </button>
          )}
          {inForce && (
            <button type="button" className="button" disabled={busy} onClick={remove}>
              {T.remove}
            </button>
          )}
          {row.code === 'out' && !rival && (
            <button type="button" className="button" disabled={busy} onClick={countAgain}>
              {T.countAgain}
            </button>
          )}
        </div>
        {canLeave && (
          <div className="leave">
            <p className="note">{T.leaveNote}</p>
            <button type="button" className="button" disabled={busy} onClick={leave}>
              {T.leave}
            </button>
          </div>
        )}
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
