// Step 3, Google Drive (docs/specs/W5-first-start.md sections 3 to 6): one press makes the two folders and the first
// backup. The press holds: if Google's app is missing or not ready, the page looks every three seconds and goes on by
// itself. Without a press it looks at nothing, and it stops when the step is left.
import { useCallback, useEffect, useRef, useState } from 'react';
import * as first from '../../firstIpc';
import { moment } from '../../format';
import * as ipc from '../../ipc';
import type { Checked, Code, Status, System } from '../../ipc';
import { TEXT, codeText, say } from '../../messages';
import { usePoll } from '../../poll';
import { ReportLink } from '../help/Report';
import { backupText } from '../Settings';
import { Step } from './Step';
import { FW } from './words';

const D = FW.drive;
/** How often Google's app is looked at while he waits for it. */
const LOOK = 3_000;
const STILL = 120_000;
const MINUTE = 60_000;
/** What a backup that did not work can say; the next turn of the backup tries again by itself. */
const FAILED: Code[] = ['backup_failed', 'backup_full', 'backup_place_missing', 'backup_no_sheet', 'records_fault', 'documents_missing'];
/** Refusals that leave him with the choice of the folders in Settings, besides trying again. */
const FOLDERS: Code[] = ['place_overlap', 'place_unusable', 'disk_full', 'io'];

type Phase =
  /** 3.1 */
  | { at: 'start' }
  /** The press is out. */
  | { at: 'using' }
  /** 3.2, 3.3, and 3.6 while another press is at work: the page looks until Google is ready. */
  | { at: 'waiting'; state: 'missing' | 'not_ready' | 'working' }
  /** 3.8: the app could not tell which drive is his. */
  | { at: 'unclear' }
  /** 3.8 */
  | { at: 'refused'; code: Code; about?: string }
  /** The places are set: 3.6, 3.7 or 3.8 by what the backup says. */
  | { at: 'made' };

type Props = { system: System; lost: () => void; leave: (to: 'overview' | 'settings') => void };

/** True once `ms` have passed since `on` turned true. */
function useAfter(ms: number, on: boolean): boolean {
  const [over, setOver] = useState(false);
  useEffect(() => {
    setOver(false);
    if (!on) return;
    const timer = setTimeout(() => setOver(true), ms);
    return () => clearTimeout(timer);
  }, [ms, on]);
  return over;
}

function checkedText(c: Checked): string {
  const when = moment(c.at);
  if (c.damaged) return D.done.damaged(when);
  return c.mended > 0 ? TEXT.settings.checked.mended(when, c.mended) : TEXT.settings.checked.none(when);
}

export function Drive({ system, lost, leave }: Props) {
  const [status, refresh] = usePoll(ipc.intakeStatus);
  const [phase, setPhase] = useState<Phase | null>(null);
  const [checking, setChecking] = useState(false);
  const [shut, setShut] = useState(false);
  // The papers folder he had chosen before the press: it stays, and 3.7 says so.
  const kept = useRef<string | null>(null);
  const flight = useRef(false);
  const live = useRef(true);
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);

  // A start with the places set (closed in between) goes on from where the backup stands.
  useEffect(() => {
    if (phase === null && status) setPhase(status.backup.label === null ? { at: 'start' } : { at: 'made' });
  }, [phase, status]);

  const use = useCallback(
    (anyway: boolean) => {
      if (flight.current) return;
      flight.current = true;
      setPhase({ at: 'using' });
      first.driveUse(anyway).then(
        (answer) => {
          flight.current = false;
          if (!live.current) return;
          if (answer.result === 'done') {
            setPhase({ at: 'made' });
            refresh();
          } else if (answer.result === 'refused') {
            // The places are set already: the backup says where things stand.
            if (answer.code === 'wrong_state') setPhase({ at: 'made' });
            else setPhase({ at: 'refused', code: answer.code, about: answer.about });
          } else setPhase(seen(answer.state));
        },
        () => {
          flight.current = false;
          if (live.current) lost();
        },
      );
    },
    [lost, refresh],
  );
  const press = () => {
    kept.current = status?.watched?.label ?? null;
    use(false);
  };

  // While the press waits for Google, and only then.
  const waiting = phase?.at === 'waiting';
  useEffect(() => {
    if (!waiting) return;
    let out = false;
    const timer = setInterval(() => {
      if (out) return;
      out = true;
      first.driveLook().then(
        (state) => {
          out = false;
          if (!live.current) return;
          if (state === 'ready') use(false);
          else setPhase(seen(state));
        },
        () => {
          out = false;
        },
      );
    }, LOOK);
    return () => clearInterval(timer);
  }, [waiting, use]);

  const go = (step: 0 | 3, to: 'overview' | 'settings') => {
    first.firstAt(step).then(() => leave(to), lost);
  };
  const check = () => {
    setChecking(true);
    ipc.checkBackup().then(
      () => {
        setChecking(false);
        refresh();
      },
      () => setChecking(false),
    );
  };
  const backUp = () => void ipc.backupNow().then(refresh, () => {});
  const browser = () => {
    first.googlePage().then(({ opened }) => setShut(!opened), () => setShut(true));
  };

  const view = phase && screenOf(phase, status, checking);
  const stillWaiting = useAfter(STILL, view === 'not_ready');
  const goesOn = useAfter(MINUTE, view === 'making' && phase?.at === 'made');
  if (!phase || !view) return null;

  const button = (label: string, onClick: () => void, primary = false, disabled = false) => (
    <button type="button" className={primary ? 'button primary' : 'button'} onClick={onClick} disabled={disabled}>
      {label}
    </button>
  );
  const notNow = button(D.start.notNow, () => go(3, 'overview'));
  const settings = (primary = false) => button(D.failed.settings, () => go(3, 'settings'), primary);
  const again = (primary = false) => button(D.failed.again, () => use(false), primary);
  const sentence = (text: string, code?: string) => (
    <div className="stack">
      <p className="error" role="alert">
        {text}
      </p>
      <ReportLink code={code} />
    </div>
  );

  if (view === 'start') {
    const S = D.start;
    return (
      <Step system={system} number={S.number} title={S.title} step={3} lead={S.text}>
        <div className="step-form">
          <p>{S.papers}</p>
          <p>{S.backup}</p>
        </div>
        <div className="actions">
          {button(S.use, press, true)}
          {notNow}
        </div>
      </Step>
    );
  }
  if (view === 'missing') {
    const S = D.missing;
    return (
      <Step system={system} number={S.number} title={S.title} step={3} lead={S.text}>
        {shut && (
          <p className="error" role="alert">
            {S.noBrowser}
          </p>
        )}
        {/* report-exempt: the sentence gives the address, and a browser that does not open is not HARVEST's fault. */}
        <div className="actions">
          {button(S.open, browser, true)}
          {notNow}
        </div>
      </Step>
    );
  }
  if (view === 'not_ready') {
    const S = D.notReady;
    return (
      <Step system={system} number={S.number} title={S.title} step={3} lead={S.text}>
        {stillWaiting && <p className="note">{S.still}</p>}
        <div className="actions">
          {stillWaiting && button(S.settings, () => go(3, 'settings'), true)}
          {notNow}
        </div>
      </Step>
    );
  }
  if (view === 'making') {
    const S = D.working;
    return (
      <Step system={system} number={S.number} title={S.title} step={3}>
        <div className="step-form" role="status">
          <p>{S.folders}</p>
          {phase.at === 'made' && <p>{S.backup}</p>}
          {goesOn && <p>{S.byItself}</p>}
        </div>
        {goesOn && <div className="actions">{button(S.next, () => go(0, 'overview'), true)}</div>}
      </Step>
    );
  }
  if (view === 'done') {
    const S = D.done;
    const c = status?.backup.checked;
    return (
      <Step system={system} number={S.number} title={S.title} step={3}>
        <div className="step-form">
          <p>{say(kept.current === null ? S.text : S.kept(kept.current), system)}</p>
          <div role="status">
            {checking && <p className="state">{S.checking}</p>}
            {!checking && c && <p className="state check-line">{checkedText(c)}</p>}
          </div>
        </div>
        <div className="actions">
          {button(S.next, () => go(0, 'overview'), true)}
          {button(S.check, check, false, checking)}
          {!checking && c?.damaged && button(S.backUp, backUp)}
        </div>
      </Step>
    );
  }
  // 3.8
  const S = D.failed;
  const sheet = phase.at === 'refused' ? phase.about : undefined;
  if (view === 'unclear') {
    return (
      <Step system={system} number={S.number} title={S.title} step={3}>
        {sentence(S.unclear)}
        <div className="actions">
          {settings(true)}
          {again()}
          {notNow}
        </div>
      </Step>
    );
  }
  if (view === 'folders') {
    const b = status!.backup;
    return (
      <Step system={system} number={S.number} title={S.folders} step={3}>
        {sentence(backupText(b, system), b.code)}
        <div className="actions">
          {button(S.again, backUp, true)}
          {notNow}
        </div>
      </Step>
    );
  }
  const code = (phase as Extract<Phase, { at: 'refused' }>).code;
  return (
    <Step system={system} number={S.number} title={S.title} step={3}>
      {sentence(codeText(code, system, { sheet, name: sheet }), code)}
      <div className="actions">
        {code === 'drive_other_backup' ? (
          <>
            {button(S.back, () => setPhase({ at: 'start' }))}
            {button(S.anyway, () => use(true))}
          </>
        ) : (
          <>
            {again(true)}
            {FOLDERS.includes(code) && settings()}
          </>
        )}
        {notNow}
      </div>
    </Step>
  );
}

/** What a look or a press that made nothing says of Google's app. */
function seen(state: first.Looked): Phase {
  if (state === 'several' || state === 'not_recognised') return { at: 'unclear' };
  return { at: 'waiting', state: state === 'ready' || state === 'working' ? 'working' : state };
}

type View = 'start' | 'missing' | 'not_ready' | 'making' | 'done' | 'unclear' | 'folders' | 'refused';

function screenOf(phase: Phase, status: Status | null, checking: boolean): View {
  switch (phase.at) {
    case 'start':
      return 'start';
    case 'using':
      return 'making';
    case 'unclear':
      return 'unclear';
    case 'refused':
      return 'refused';
    case 'waiting':
      return phase.state === 'working' ? 'making' : phase.state;
    case 'made': {
      const code = status?.backup.code;
      if (checking || code === 'backup_good') return 'done';
      return code && FAILED.includes(code) ? 'folders' : 'making';
    }
  }
}
