// What he sees of an update. The app decides and does everything; the page shows and asks.
import { createContext, useCallback, useContext, useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { dateOf, isoDate, moment } from '../format';
import { unsavedScreen, type System } from '../ipc';
import { codeText, say } from '../messages';
import { usePoll } from '../poll';
import { Frame, Heading } from '../shell/Frame';
import * as ipc from '../updateIpc';
import type { Updates } from '../updateIpc';
import { UPDATE_CODES, UPDATE_TEXT as T } from '../updateMessages';

type Value = { updates: Updates | null; system: System; send: (call: () => Promise<object>) => void };
const Context = createContext<Value>({ updates: null, system: 'windows', send: () => {} });
export const useUpdates = () => useContext(Context);

const installing = (u: Updates | null) => u?.state === 'backing_up' || u?.state === 'installing';

/** Asks once a second how an update stands, and says when a new screen has been drawn. */
export function UpdatesProvider({ screen, system, children }: { screen: string | undefined; system: System; children: ReactNode }) {
  const [polled, ask] = usePoll(ipc.updateState);
  // What a command answered stands until the next poll.
  const [answered, setAnswered] = useState<Updates | null>(null);
  useEffect(() => setAnswered(null), [polled]);
  const updates = answered ?? polled;
  const flight = useRef(false);
  const send = useCallback(
    (call: () => Promise<object>) => {
      // Two clicks start one thing.
      if (flight.current) return;
      flight.current = true;
      const done = () => {
        flight.current = false;
      };
      call().then(
        (answer) => {
          done();
          if ('state' in answer) setAnswered(answer as Updates);
          ask();
        },
        done,
      );
    },
    [ask],
  );
  useEffect(() => {
    if (screen) ipc.appDrawn().then(ask, () => {});
  }, [screen, ask]);

  const away = installing(updates);
  return (
    <Context.Provider value={{ updates, system, send }}>
      {away && (
        <Frame season="winter">
          <div>
            <Heading>{T.installingTitle}</Heading>
            <p className="lead" role="status">
              {T.installing}
            </p>
          </div>
        </Frame>
      )}
      {/* Kept, so that an update that stops leaves him where he was. */}
      <div className="update-keep" hidden={away}>
        {children}
      </div>
    </Context.Provider>
  );
}

function text(u: Updates, system: System): string {
  if (!u.code) return '';
  // Of an offer it is the offered version; otherwise the one that runs.
  const version = u.code === 'gave_up' ? (u.offer?.version ?? '') : u.running;
  return say(UPDATE_CODES[u.code], system)
    .replace('{version}', version)
    .replace('{reason}', u.reason ? codeText(u.reason, system) : '');
}

function WayBack() {
  const { updates, send } = useUpdates();
  if (!updates?.back) return null;
  return (
    <div className="buttons">
      <button type="button" className="button" onClick={() => send(ipc.updateGoBack)}>
        {T.goBack(updates.back)}
      </button>
    </div>
  );
}

function Offer({ updates, offer }: { updates: Updates; offer: NonNullable<Updates['offer']> }) {
  const { system, send } = useUpdates();
  const [asked, setAsked] = useState<{ screen: string; copyOnly: boolean } | null>(null);
  const install = (copyOnly: boolean) => send(() => ipc.updateInstall(offer.version, copyOnly));
  const click = (copyOnly: boolean) => {
    const screen = unsavedScreen();
    if (screen) setAsked({ screen, copyOnly });
    else install(copyOnly);
  };
  return (
    <>
      <p className="state">{T.offer(offer.version, isoDate(offer.made))}</p>
      <ul>
        {offer.notes.map((note) => (
          <li key={note}>{note}</li>
        ))}
      </ul>
      {updates.state === 'ready' && !asked && (
        <>
          <p className="note">
            {T.size(offer.megabytes)} {T.what}
          </p>
          <div className="buttons">
            <button type="button" className="button primary" onClick={() => click(false)}>
              {T.now}
            </button>
            {updates.code === 'backup_needed' && (
              <button type="button" className="button" onClick={() => click(true)}>
                {say(T.copyOnly, system)}
              </button>
            )}
          </div>
        </>
      )}
      {asked && (
        <>
          <p className="note warn">{T.unfinished(asked.screen)}</p>
          <div className="buttons">
            <button type="button" className="button primary" onClick={() => setAsked(null)}>
              {T.cancel}
            </button>
            <button
              type="button"
              className="button"
              onClick={() => {
                setAsked(null);
                install(asked.copyOnly);
              }}
            >
              {T.anyway}
            </button>
          </div>
        </>
      )}
    </>
  );
}

/** "Updates", on Settings and below the text of the problem and recovery screens. */
export function UpdateBlock() {
  const { updates, system, send } = useUpdates();
  const id = useId();
  if (!updates || updates.state === 'off') return null;
  const busy = updates.state !== 'idle' && updates.state !== 'ready';
  return (
    <section className="panel" aria-labelledby={id}>
      <div className="panel-head">
        <h2 id={id}>{T.title}</h2>
      </div>
      <div className="panel-body">
        <p>
          {T.running(updates.running)} {updates.last_check === null ? T.never : T.checked(moment(updates.last_check))}
        </p>
        <p className="error" role="alert">
          {text(updates, system)}
        </p>
        {updates.state === 'checking' && <p role="status">{T.checking}</p>}
        {updates.state === 'downloading' && <p role="status">{T.downloading(updates.percent ?? 0)}</p>}
        {updates.offer && <Offer updates={updates} offer={updates.offer} />}
        <div className="buttons">
          <button type="button" className="button" disabled={busy} onClick={() => send(ipc.updateCheck)}>
            {T.checkNow}
          </button>
        </div>
        <WayBack />
      </div>
    </section>
  );
}

/** Above Overview: what an update did, and the way back while it is unproved. */
export function UpdateNote() {
  const { updates, system, send } = useUpdates();
  if (!updates) return null;
  const { note, code } = updates;
  const said = code === 'not_installed' || code === 'went_back';
  return (
    <>
      {(note || said) && (
        <div className="notice" role="status">
          {note && <p>{T.updated(note.version)}</p>}
          {note && (
            <ul>
              {note.notes.map((line) => (
                <li key={line}>{line}</li>
              ))}
            </ul>
          )}
          {said && <p>{text(updates, system)}</p>}
          <button type="button" className="button" onClick={() => send(ipc.updateNoteRead)}>
            {T.ok}
          </button>
        </div>
      )}
      <WayBack />
    </>
  );
}

/** The part of the status bar, and what it says for those who cannot see it all. */
export function barText(u: Updates | null): string {
  if (!u || u.state === 'off') return T.barOff;
  if (u.state === 'ready') return T.barReady;
  if (u.late) return u.last_check === null ? T.barNever : T.barLate(dateOf(u.last_check));
  return T.barNone;
}
