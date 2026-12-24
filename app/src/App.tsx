// What the app says it is doing decides the screen.
import { useCallback, useEffect, useState } from 'react';
import * as ipc from './ipc';
import { useAsk, usePoll } from './poll';
import type { AppState, Refusal } from './ipc';
import { Documents, needs } from './screens/Documents';
import { Overview } from './screens/Overview';
import { Settings } from './screens/Settings';
import { NotReady } from './screens/NotReady';
import { Problem } from './screens/Problem';
import { Recover } from './screens/Recover';
import { Setup } from './screens/Setup';
import { UpdateNote, UpdatesProvider, useUpdates } from './screens/Updates';
import { AppBar } from './shell/AppBar';
import { Rail, type ScreenId } from './shell/Rail';
import { StatusBar } from './shell/StatusBar';
import { moment } from './format';
import { TEXT, codeText, say } from './messages';

/** Takes what a command answered. Returns the refusal the form has to show, if it is one. */
export type Apply = (answer: AppState | Refusal) => Refusal | null;

export default function App() {
  const [state, setState] = useState<AppState | null>(null);
  // Since the page loaded: only then is it fair to ask for a single pair of the printed sheet.
  const [printed, setPrinted] = useState(false);

  // A call that does not come back at all shows the same screen as a failed read or write.
  const lost = useCallback(() => {
    setState((last) => ({ screen: 'problem', code: 'io', notices: [], version: last?.version ?? '', system: last?.system ?? 'windows' }));
  }, []);
  const load = useCallback(() => {
    ipc.appState().then(setState, lost);
  }, [lost]);
  useEffect(load, [load]);

  useEffect(() => {
    const cancel = (event: Event) => event.preventDefault();
    document.addEventListener('contextmenu', cancel);
    return () => document.removeEventListener('contextmenu', cancel);
  }, []);

  // The window stays out of screen captures until the page asks where things stand. After a form
  // has opened the records, that waits until its words are off the screen.
  const [answered, setAnswered] = useState(0);
  useEffect(() => {
    if (!answered) return;
    let frame = requestAnimationFrame(() => {
      frame = requestAnimationFrame(() => void ipc.appState().catch(() => {}));
    });
    return () => cancelAnimationFrame(frame);
  }, [answered]);

  const apply = useCallback<Apply>(
    (answer) => {
      if (ipc.isState(answer)) {
        setState(answer);
        setAnswered((n) => n + 1);
      } else if (answer.code === 'wrong_state') load();
      else return answer;
      return null;
    },
    [load],
  );

  return (
    <UpdatesProvider screen={state?.screen} system={state?.system ?? 'windows'}>
      {view()}
    </UpdatesProvider>
  );

  function view() {
    if (!state) return null;
    switch (state.screen) {
      case 'first_run':
        return <Setup system={state.system} printed={printed} onPrint={() => setPrinted(true)} apply={apply} lost={lost} />;
      case 'needs_code':
        return <Recover state={state} apply={apply} lost={lost} />;
      case 'problem':
        return <Problem state={state} apply={apply} lost={lost} />;
      case 'open':
        return <Open state={state} recheck={load} />;
    }
  }
}

function Open({ state, recheck }: { state: AppState; recheck: () => void }) {
  const [screen, setScreen] = useState<ScreenId>('overview');
  const [status, refresh] = usePoll(ipc.intakeStatus);
  const { updates } = useUpdates();
  const offered = updates?.state === 'ready' ? updates.offer?.version : undefined;
  // The records can no longer be written: the app has the problem screen ready.
  const broken = status?.pause === 'io';
  useEffect(() => {
    if (broken) recheck();
  }, [broken, recheck]);
  const [rows, askRows] = useAsk(ipc.documents);
  const [asked, askQuestions] = useAsk(ipc.questions);
  const reload = useCallback(() => {
    askRows();
    askQuestions();
  }, [askRows, askQuestions]);
  // The lists are read again only when something has happened to a file. Away from Documents only
  // the number on the rail rests on them, so a long intake does not have them read at every file.
  const coarse = status && [status.questions, status.backup.missing, status.not_taken.length, status.adding, status.to_read === 0, Math.floor(status.read / 40)];
  const happened = !status ? '' : screen === 'documents' ? [coarse, status.stored, status.read, status.to_read, status.repeated].join() : coarse!.join();
  useEffect(reload, [reload, happened]);
  const waiting = needs(state.system, status, rows ?? [], asked ?? []).total;
  const add = () => {
    setScreen('documents');
    ipc.addFiles().then(refresh, () => {});
  };
  return (
    <div className="app">
      <AppBar add={add} />
      <Rail screen={screen} go={setScreen} waiting={waiting} />
      <main>
        {state.notices.map((code) => (
          <p key={code} className="notice" role="status">
            {codeText(code, state.system, { n: code === 'restored_missing' ? state.restored?.missing : undefined })}
          </p>
        ))}
        {state.restored && <Restored report={state.restored} system={state.system} />}
        {screen === 'overview' && <UpdateNote />}
        {screen === 'overview' ? (
          <Overview go={setScreen} update={offered} />
        ) : screen === 'documents' ? (
          <Documents system={state.system} status={status} refresh={refresh} rows={rows} asked={asked} reload={reload} openSettings={() => setScreen('settings')} />
        ) : screen === 'settings' ? (
          <Settings system={state.system} status={status} refresh={refresh} />
        ) : (
          <NotReady screen={screen} />
        )}
      </main>
      <StatusBar state={state} status={status} openUpdates={() => setScreen('settings')} />
    </div>
  );
}

/** What a restore used, and which newer backups it could not. */
function Restored({ report, system }: { report: ipc.Report; system: ipc.System }) {
  const T = TEXT.restore;
  return (
    <div className="notice" role="status">
      <p>{report.used === null ? say(T.keptHere, system) : T.used(moment(report.used))}</p>
      {report.passed_over.map((p) => (
        <p key={p.made}>{T.passed(moment(p.made), T.why[p.why])}</p>
      ))}
    </div>
  );
}
