// What the app says it is doing decides the screen.
import { useCallback, useEffect, useState } from 'react';
import * as ipc from './ipc';
import type { AppState, Refusal } from './ipc';
import { Overview } from './screens/Overview';
import { NotReady } from './screens/NotReady';
import { Problem } from './screens/Problem';
import { Recover } from './screens/Recover';
import { Setup } from './screens/Setup';
import { AppBar } from './shell/AppBar';
import { Rail, type ScreenId } from './shell/Rail';
import { StatusBar } from './shell/StatusBar';
import { codeText } from './messages';

/** Takes what a command answered. Returns the refusal the form has to show, if it is one. */
export type Apply = (answer: AppState | Refusal) => Refusal | null;

export default function App() {
  const [state, setState] = useState<AppState | null>(null);
  // Since the page loaded: only then is it fair to ask for a single pair of the printed sheet.
  const [printed, setPrinted] = useState(false);

  // A call that does not come back at all shows the same screen as a failed read or write.
  const lost = useCallback(() => {
    setState((last) => ({ screen: 'problem', code: 'io', notices: [], version: last?.version ?? '', system: last?.system ?? 'windows', updates: 'off' }));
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

  if (!state) return null;
  switch (state.screen) {
    case 'first_run':
      return <Setup system={state.system} printed={printed} onPrint={() => setPrinted(true)} apply={apply} lost={lost} />;
    case 'needs_code':
      return <Recover state={state} apply={apply} lost={lost} />;
    case 'problem':
      return <Problem state={state} apply={apply} lost={lost} />;
    case 'open':
      return <Open state={state} />;
  }
}

function Open({ state }: { state: AppState }) {
  const [screen, setScreen] = useState<ScreenId>('overview');
  return (
    <div className="app">
      <AppBar />
      <Rail screen={screen} go={setScreen} />
      <main>
        {state.notices.map((code) => (
          <p key={code} className="notice" role="status">
            {codeText(code, state.system)}
          </p>
        ))}
        {screen === 'overview' ? <Overview go={setScreen} /> : <NotReady screen={screen} />}
      </main>
      <StatusBar state={state} />
    </div>
  );
}
