// Bringing the records back from a backup: the folder, the eight words, and what only he can
// decide. The folder is chosen in the system's own window; the words leave the page on success.
import { useState, type FormEvent } from 'react';
import type { Apply } from '../App';
import { dateOf, moment } from '../format';
import * as ipc from '../ipc';
import type { Refusal, RestoreAnswer, System } from '../ipc';
import { TEXT, codeText, say } from '../messages';
import { usePoll } from '../poll';
import { Frame, Heading } from '../shell/Frame';
import { Phone } from './first/Step';
import { ReportLink } from './help/Report';
import { QUIET } from './quiet';

const T = TEXT.restore;

type Look = { sheet: string; made: number[]; kept: number[] };
type Choose = Extract<RestoreAnswer, { backup: ipc.Figures }>;
type File = Extract<RestoreAnswer, { code: 'file_unread' }>;
type Props = { system: System; apply: Apply; lost: () => void; back: () => void };

export function Restore({ system, apply, lost, back }: Props) {
  const [look, setLook] = useState<Look | null>(null);
  const [made, setMade] = useState(0);
  const [typed, setTyped] = useState('');
  const [choose, setChoose] = useState<Choose | null>(null);
  const [file, setFile] = useState<File | null>(null);
  const [refusal, setRefusal] = useState<Refusal | null>(null);
  const [busy, setBusy] = useState<'look' | 'restore' | null>(null);
  // The side he chose, until he has said so twice.
  const [picked, setPicked] = useState<ipc.Side | null>(null);

  const send = (kind: 'look' | 'restore', call: () => Promise<RestoreAnswer>) => {
    if (busy) return;
    setBusy(kind);
    setRefusal(null);
    call().then((answer) => {
      setBusy(null);
      take(answer);
    }, lost);
  };

  const take = (answer: RestoreAnswer) => {
    if (ipc.isState(answer)) {
      setTyped('');
      apply(answer);
    } else if ('sheet' in answer) {
      setLook(answer);
      setMade(answer.made[0]);
    } else if ('backup' in answer) {
      setTyped('');
      setPicked(null);
      setFile(null);
      setChoose(answer);
    } else if ('made' in answer) {
      setTyped('');
      setChoose(null);
      setFile(answer);
    } else if (answer.code === 'wrong_state') {
      apply(answer);
    } else if (answer.code !== 'nothing_chosen') {
      setRefusal(answer);
      setPicked(null);
      // The question is still open only when the records here could not be read.
      if (answer.code !== 'records_unread') {
        setChoose(null);
        setFile(null);
      }
    }
  };

  const error = (
    <p className="error" role="alert">
      {refusal && codeText(refusal.code, system, { at: refusal.at, sheet: look?.sheet })}
    </p>
  );
  // report-exempt here: the link stands at the end of the screen, below the buttons.
  const goBack = (
    <button type="button" className="button" disabled={busy !== null} onClick={back}>
      {T.back}
    </button>
  );
  const folder = (label: string, primary: boolean) => (
    <button type="button" className={primary ? 'button primary push' : 'button push'} disabled={busy !== null} onClick={() => send('look', ipc.restoreLook)}>
      {label}
    </button>
  );
  const open = (event: FormEvent) => {
    event.preventDefault();
    send('restore', () => ipc.restore(made, typed));
  };

  // The records here could not be read: choosing them means trying once more.
  const again = choose?.code === 'live_unread';
  let title: string = T.title;
  if (choose && picked) title = picked === 'backup' ? T.confirmBackup : say(again ? T.confirmTry : T.confirmHere, system);
  else if (choose) title = T.choose;
  else if (file) title = T.fileTitle;
  // The number he says on the phone: R.1 the folder, R.2 the words, R.3 two versions, R.4 a file, R.5 working.
  const number = busy === 'restore' ? 'R.5' : choose ? 'R.3' : file ? 'R.4' : look ? 'R.2' : 'R.1';

  return (
    <Frame season="winter">
      <div className="restore">
      <Heading>{title}</Heading>
      {busy === 'restore' ? (
        <Steps />
      ) : choose && picked ? (
        <>
          <p className="lead">{say(picked === 'backup' ? T.thenBackup : again ? T.thenTry : T.thenHere, system)}</p>
          <div className="actions">
            <button type="button" className="button push" onClick={() => setPicked(null)}>
              {T.notYet}
            </button>
            <button type="button" className="button" onClick={() => send('restore', () => ipc.restoreSide(picked))}>
              {picked === 'here' && again ? T.yesTry : T.yes}
            </button>
          </div>
        </>
      ) : choose ? (
        <>
          <p className="lead">{codeText(choose.code, system)}</p>
          <div className="sides">
            <Side title={say(T.here, system)} figures={choose.here} then={say(T.ifHere, system)} />
            <Side title={T.backup(dateOf(choose.backup.made ?? made))} figures={choose.backup} then={say(T.ifBackup, system)} />
          </div>
          <p className="look">{T.kept}</p>
          <p>{T.noWayBack}</p>
          {error}
          <div className="actions">
            {goBack}
            {/* Two equal buttons: neither is chosen for him. */}
            <button type="button" className="button push" onClick={() => setPicked('here')}>
              {say(again ? T.tryHere : T.keepHere, system)}
            </button>
            <button type="button" className="button" onClick={() => setPicked('backup')}>
              {T.useBackup}
            </button>
          </div>
        </>
      ) : file ? (
        <>
          <p className="lead">{codeText(file.code, system)}</p>
          <p className="look">{T.fileOf(moment(file.made))}</p>
          {error}
          <div className="actions">
            {goBack}
            <button type="button" className="button push" onClick={() => send('restore', () => ipc.restoreAgain(false))}>
              {T.again}
            </button>
            <button type="button" className="button" onClick={() => send('restore', () => ipc.restoreAgain(true))}>
              {T.without}
            </button>
          </div>
        </>
      ) : look ? (
        <form className="step-form" onSubmit={open}>
          <p className="lead">{say(T.wordsLead, system)}</p>
          <p className="look">{T.look(look.sheet)}</p>
          {look.made.length > 1 ? (
            <div className="field">
              <label htmlFor="which">{T.which}</label>
              <select id="which" value={made} onChange={(e) => setMade(Number(e.target.value))}>
                {look.made.map((at, i) => {
                  const when = look.kept.includes(at) ? T.keptNote(moment(at)) : moment(at);
                  return (
                    <option key={at} value={at}>
                      {i === 0 ? T.latest(when) : when}
                    </option>
                  );
                })}
              </select>
            </div>
          ) : (
            <p>{T.found(look.kept.includes(look.made[0]) ? T.keptNote(moment(look.made[0])) : moment(look.made[0]))}</p>
          )}
          <div className="field">
            <label htmlFor="words">{T.field}</label>
            <input id="words" type="text" {...QUIET} value={typed} onChange={(e) => setTyped(e.target.value)} />
          </div>
          {error}
          <div className="actions">
            {goBack}
            {folder(T.other, false)}
            <button type="submit" className="button primary" disabled={busy !== null}>
              {T.go}
            </button>
          </div>
        </form>
      ) : (
        <>
          <p className="lead">{T.lead}</p>
          {error}
          <div className="actions">
            {goBack}
            {folder(T.folder, true)}
          </div>
        </>
      )}
      <Phone number={number} screen="restore" />
      {refusal && busy !== 'restore' && <ReportLink code={refusal.code} screen="restore" />}
      </div>
    </Frame>
  );
}

function Side({ title, figures, then }: { title: string; figures: ipc.Figures | undefined; then: string }) {
  return (
    <section className="side" aria-label={title}>
      <h2>{title}</h2>
      {figures ? (
        <>
          <p className="figure">{T.entries(figures.rows)}</p>
          {figures.documents !== undefined && <p>{T.documents(figures.documents)}</p>}
          <p>{figures.last === undefined ? T.noDay : T.lastDay(moment(figures.last))}</p>
        </>
      ) : (
        <p>{T.unread}</p>
      )}
      <p className="note">{then}</p>
    </section>
  );
}

function Steps() {
  const [step] = usePoll(ipc.restoreStep);
  return (
    <div className="progress" role="status">
      <p>{T.working}</p>
      {step && step.of > 0 && (
        <>
          <progress aria-label={TEXT.documents.progress} value={step.done} max={step.of} />
          <p>{T.steps(step.done, step.of)}</p>
        </>
      )}
    </div>
  );
}
