// What the app says it is doing decides the screen.
import { Fragment, useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react';
import * as ipc from './ipc';
import * as first from './firstIpc';
import { BooksProvider, leftOf, useBook, useBooks, usePastAsks } from './books';
import { ClickProvider, createFlight, Note, type Flight } from './Click';
import { KeptProvider, useKeeper, useKept } from './kept';
import { useAsk, usePoll } from './poll';
import type { AppState, Code, Refusal } from './ipc';
import { Drive } from './screens/first/Drive';
import { Documents, needs } from './screens/Documents';
import { Export } from './screens/export/Export';
import { useRun } from './screens/export/run';
import { XW } from './screens/export/words';
import { Overview } from './screens/Overview';
import { Settings } from './screens/Settings';
import { PuttingInOrder } from './screens/settings/Again';
import { How } from './screens/help/How';
import { Here, ReportLink, ReportProvider } from './screens/help/Report';
import { Workbooks } from './screens/workbooks/Workbooks';
import { NotReady } from './screens/NotReady';
import { Opening, useSlow } from './screens/Opening';
import { Problem } from './screens/Problem';
import { Recover } from './screens/Recover';
import { Setup } from './screens/Setup';
import { Detail } from './screens/detail/Detail';
import type { ScreenProps } from './screens/props';
import { Review } from './screens/review/Review';
import { Transactions } from './screens/transactions/Transactions';
import { UpdateNote, UpdatesProvider, useAttention } from './screens/Updates';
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
  // Above the screens: a command that is still out holds back the next one, also over a problem.
  const [flight] = useState(createFlight);
  // Where the first steps stand once the records are open: step 3 or finished. Where he went when he left step 3.
  const [step, setStep] = useState<number | null>(null);
  const [left, setLeft] = useState<ScreenId | null>(null);

  // A call that does not come back at all shows the same screen as a failed read or write.
  const lost = useCallback(() => {
    setState((last) => ({ screen: 'problem', code: 'io', notices: [], version: last?.version ?? '', system: last?.system ?? 'windows' }));
  }, []);
  const load = useCallback(() => {
    ipc.appState().then(setState, lost);
  }, [lost]);
  useEffect(load, [load]);
  // The records are put in order at a start where he asked for it: until the app answers, the screen says so.
  const [waiting, setWaiting] = useState(false);
  useEffect(() => {
    if (state) return;
    const look = () => void ipc.againWaiting().then(setWaiting, () => {});
    const timer = setInterval(look, 700);
    return () => clearInterval(timer);
  }, [state]);

  // Asked once the records are open, and again if they close and open once more.
  const opening = state?.screen === 'open';
  useEffect(() => {
    if (!opening) {
      setStep(null);
      return;
    }
    first.firstView().then(({ step }) => setStep(step), () => setStep(0));
  }, [opening]);

  // A start that waits for a held file takes seconds: after a second without an answer, one line says so.
  const slow = useSlow(!state);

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
      <ReportProvider system={state?.system ?? 'windows'}>{view()}</ReportProvider>
    </UpdatesProvider>
  );

  function view() {
    if (!state) return waiting ? <PuttingInOrder /> : slow ? <Opening /> : null;
    switch (state.screen) {
      case 'first_run':
        return (
          <Here value="setup">
            <Setup system={state.system} printed={printed} onPrint={() => setPrinted(true)} apply={apply} lost={lost} />
          </Here>
        );
      case 'needs_code':
        return (
          <Here value="recover">
            <Recover state={state} apply={apply} lost={lost} />
          </Here>
        );
      case 'problem':
        return (
          <Here value="problem">
            <Problem state={state} apply={apply} lost={lost} />
          </Here>
        );
      case 'open':
        if (step === null) return null;
        if (step === 3 && left === null) {
          return (
            <Here value="setup">
              <Drive system={state.system} lost={lost} leave={(to) => setLeft(to)} />
            </Here>
          );
        }
        // Once, and only while the records are open: the app gives what was kept only then.
        return (
          <KeptProvider>
            <Records state={state} recheck={load} flight={flight} initial={left ?? 'overview'} />
          </KeptProvider>
        );
    }
  }
}

type RecordsProps = { state: AppState; recheck: () => void; flight: Flight; initial: ScreenId };

function Records(props: RecordsProps) {
  return (
    <BooksProvider broken={props.recheck}>
      <Open {...props} />
    </BooksProvider>
  );
}

/** The notices at the top that tell of something that went wrong: they carry the link to report it. */
const TROUBLE: Code[] = ['sheet_damaged', 'key_not_saved', 'records_fault', 'restored_unread', 'again_failed', 'again_full', 'earlier_gone'];

/** Where he can be and go back to (W3 section 3.5). */
const WORKING: ScreenId[] = ['review', 'transactions'];

function Open({ state, recheck, flight, initial }: RecordsProps) {
  // The app opens on Overview; where he stopped is one button further. Out of step 3 it opens where he chose.
  const [screen, setScreen] = useState<ScreenId>(initial);
  const [detail, setDetail] = useState<string | null>(null);
  // The page of his past workbooks, and the screen he came from.
  const [workbooks, setWorkbooks] = useState<ScreenId | null>(null);
  const asks = usePastAsks();
  // The file whose question Documents is to have open.
  const [asking, setAsking] = useState<string | undefined>(undefined);
  const keeper = useKeeper();
  const books = useBooks();
  const todo = useBook('todo').data;
  const later = useKept((k) => k.later);
  const words = useKept((k) => k.filter.words ?? '');
  // Each place keeps how far it was scrolled.
  const main = useRef<HTMLElement>(null);
  const scrolled = useRef(new Map<string, number>());
  const place = workbooks ? 'workbooks' : detail === null ? screen : `detail ${screen}`;
  const leave = () => scrolled.current.set(place, main.current!.scrollTop);
  useLayoutEffect(() => {
    main.current!.scrollTop = scrolled.current.get(place) ?? 0;
  }, [place]);
  const go = useCallback(
    (to: ScreenId, document?: string) => {
      if (main.current) scrolled.current.set(place, main.current.scrollTop);
      scrolled.current.delete(`detail ${to}`);
      setAsking(document);
      setDetail(null);
      setWorkbooks(null);
      setScreen(to);
    },
    [place],
  );
  useEffect(() => {
    if (WORKING.includes(screen)) keeper.go({ screen });
  }, [screen, keeper]);
  // What was held back while a form was open is read once he is elsewhere: no other screen may
  // show figures from before a file was read.
  const { waiting: held, show } = books;
  const was = useRef(place);
  useEffect(() => {
    if (was.current === place) return;
    was.current = place;
    if (held) show();
  }, [place, held, show]);
  const [status, refresh] = usePoll(ipc.intakeStatus);
  // An export goes on whatever he looks at.
  const run = useRun();
  const attention = useAttention();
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
  // With nothing left to read, `changes` says it: a single paper is often read between two looks.
  const coarse = status && [status.questions, status.backup.missing, status.not_taken.length, status.adding, status.to_read === 0 && status.changes, Math.floor(status.read / 40)];
  const happened = !status ? '' : screen === 'documents' ? [coarse, status.stored, status.read, status.to_read, status.repeated].join() : coarse!.join();
  useEffect(reload, [reload, happened]);
  // A file that was read changes the year and the list of work too; the first look changes nothing.
  const seen = useRef('');
  const { filesChanged } = books;
  useEffect(() => {
    const now = coarse ? coarse.join() : '';
    if (seen.current && now !== seen.current) filesChanged();
    seen.current = now;
  }, [coarse, filesChanged]);
  const waiting = needs(state.system, status, rows ?? [], asked ?? []).total;
  const add = () => {
    go('documents');
    ipc.addFiles().then(refresh, () => {});
  };
  const stored = useCallback(() => {
    reload();
    refresh();
  }, [reload, refresh]);
  const search = (text: string) => {
    keeper.go({ filter: { ...keeper.get().filter, words: text } });
    go('transactions');
  };
  const open = (charge: string) => {
    leave();
    // Another payment's page starts at its top.
    scrolled.current.delete(`detail ${screen}`);
    setDetail(charge);
  };
  const look = () => {
    leave();
    setWorkbooks(screen);
  };
  const props: ScreenProps = { system: state.system, status, go, open, add, workbooks: look };
  return (
    <ClickProvider flight={flight} screen={place} system={state.system} recheck={recheck} onStored={stored} go={go} files={rows}>
    <Here value={detail !== null ? 'detail' : workbooks ? 'workbooks' : screen}>
    <div className="app">
      <AppBar add={add} years={books.years} year={books.year} choose={books.choose} words={words} search={search} />
      <Rail screen={screen} go={go} waiting={waiting} questions={todo ? leftOf(todo, later, asks).left : 0} />
      <main ref={main}>
        {state.notices.map((code) => (
          <Fragment key={code}>
            <p className="notice" role="status">
              {codeText(code, state.system, { n: code === 'restored_missing' ? state.restored?.missing : undefined })}
            </p>
            {TROUBLE.includes(code) && <ReportLink code={code} />}
          </Fragment>
        ))}
        {state.restored && <Restored report={state.restored} system={state.system} />}
        {screen === 'overview' && <UpdateNote />}
        {books.arrived.length > 0 && (
          <p className="notice arrived" role="status">
            {TEXT.click.arrived(books.arrived)}
            <button type="button" className="link" onClick={books.dismissArrived}>
              {TEXT.click.dismiss}
            </button>
          </p>
        )}
        {screen !== 'export' && run.ready && (
          <p className="notice arrived" role="status">
            {XW.noteReady(run.ready.year)}
            <button type="button" className="link" onClick={() => go('export')}>
              {XW.show}
            </button>
          </p>
        )}
        <ShareNote shown={detail === null && (screen === 'overview' || screen === 'review')} />
        {workbooks ? (
          <Workbooks from={workbooks} back={() => setWorkbooks(null)} go={go} />
        ) : detail !== null ? (
          <Detail {...props} charge={detail} from={screen} back={() => (leave(), setDetail(null))} />
        ) : screen === 'overview' ? (
          <Overview go={go} update={attention} />
        ) : screen === 'documents' ? (
          <Documents system={state.system} status={status} refresh={refresh} rows={rows} asked={asked} reload={reload} openSettings={() => go('settings')} wanted={asking} workbooks={look} />
        ) : screen === 'review' ? (
          <Review {...props} />
        ) : screen === 'transactions' ? (
          <Transactions {...props} />
        ) : screen === 'export' ? (
          <Export run={run} system={state.system} go={go} add={add} />
        ) : screen === 'settings' ? (
          <Settings system={state.system} status={status} refresh={refresh} workbooks={look} how={() => go('help')} />
        ) : screen === 'help' ? (
          <How />
        ) : (
          <NotReady screen={screen} go={go} />
        )}
        <Note />
      </main>
      <StatusBar state={state} status={status} openUpdates={() => go('settings')} />
    </div>
    </Here>
    </ClickProvider>
  );
}

/** Says why the share is lower (W3 section 3.3): once at a start, against the one shown last time,
    and in a session after new files. It is always told, so that the share is kept also while the
    line is elsewhere. */
function ShareNote({ shown }: { shown: boolean }) {
  const keeper = useKeeper();
  const { year, cause } = useBooks();
  const { data } = useBook('year');
  const [fell, setFell] = useState<{ year: number; text: string } | null>(null);
  const looked = useRef(new Set<number>());
  useEffect(() => {
    if (!data || data.share === null) return;
    const share = data.share;
    const first = !looked.current.has(year);
    looked.current.add(year);
    const before = (first ? keeper.atStart() : keeper.get()).shares[year];
    if (before !== undefined && share < before) {
      if (first) setFell({ year, text: TEXT.review.moreSinceLast });
      else if (cause === 'files') setFell({ year, text: TEXT.review.newFiles });
    }
    keeper.share(year, share);
  }, [data, year, cause, keeper]);
  // Said until he has been somewhere the share does not stand.
  const [said, setSaid] = useState(false);
  useEffect(() => {
    if (shown && fell) setSaid(true);
    if (!shown && said) {
      setFell(null);
      setSaid(false);
    }
  }, [shown, fell, said]);
  if (!shown || fell?.year !== year) return null;
  return (
    <p className="notice" role="status">
      {fell.text}
    </p>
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
      {report.leapt !== undefined && <p>{T.leapt(report.leapt)}</p>}
      {report.places && (
        <>
          <p>{report.places.backup !== undefined ? T.backupOn(report.places.backup) : T.backupOff}</p>
          {report.places.papers !== undefined && <p>{T.papersOn(report.places.papers)}</p>}
        </>
      )}
    </div>
  );
}
