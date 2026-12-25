import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { daysSince, moment } from '../format';
import type { AppState, BackupState, Place, Status } from '../ipc';
import { TEXT, say } from '../messages';
import { barText, useUpdates } from '../screens/Updates';
import { Icon } from './Emblem';

const T = TEXT.status;

function place(p: Place): string {
  switch (p.state) {
    case 'paused': return T.paused;
    case 'folder_missing': return T.lost;
    case 'drive_waiting': return T.waiting(p.waiting);
    case 'drive_slow': return T.slow;
    case 'too_many_files': return T.many;
    case 'part_stopped': return T.stopped;
    default: return T.watching;
  }
}

function backup(b: BackupState): string {
  switch (b.code) {
    case 'backup_running': return T.running;
    case 'backup_late': return T.late(daysSince(b.at ?? 0));
    case 'backup_place_missing': return T.noDrive;
    case 'backup_full': return T.full;
    case 'backup_no_sheet': return T.noSheet;
    case 'backup_failed': return T.failed;
    case 'records_fault': return T.fault;
    case 'documents_missing': return T.missing;
    default: return b.at === null ? T.none : T.last(moment(b.at));
  }
}

// What is not in order is marked, so that it does not read like "watching".
const placeWarns = (p: Place) => !['watching', 'paused', 'drive_waiting'].includes(p.state);
const backupWarns = (b: BackupState) => !(b.code === 'backup_good' || b.code === 'backup_running' || (b.code === 'backup_none' && b.label));
const warn = (is: boolean) => (is ? 'warn' : undefined);

/** What intake is busy with, or why it cannot be. */
export function progress(s: Status): string | null {
  if (s.pause === 'disk_full') return T.diskFull;
  if (s.pause === 'reader_stuck') return T.stuck;
  if (s.pause === 'part_stopped') return T.partStopped;
  if (s.adding) return T.adding(s.stored, s.found);
  if (s.workbooks > 0) return T.workbooks;
  return s.to_read > 0 ? T.reading(s.read, s.read + s.to_read) : null;
}

/** One line: what does not fit is given up in this order, and is all there on focus and as a title. */
export function StatusBar({ state, status, openUpdates }: { state: AppState; status: Status | null; openUpdates: () => void }) {
  const { updates } = useUpdates();
  const update = barText(updates);
  const busy = status && progress(status);
  const encrypted = say(T.encrypted, state.system);
  const inbox = status && `${T.inboxPart}${status.inbox.label}, ${place(status.inbox)}`;
  const drive = status?.watched && T.drive(place(status.watched));
  const saved = status && backup(status.backup);
  const version = T.version(state.version);
  const full = [encrypted, inbox, drive, saved, busy, version, update].filter(Boolean).join('\n');

  const bar = useRef<HTMLElement>(null);
  const [width, setWidth] = useState(window.innerWidth);
  const [focused, setFocused] = useState(false);
  const fits = `${width} ${full}`;
  const [fitted, setFitted] = useState({ for: fits, level: 0 });
  // 1: no updates line; 2: no version; 3: no inbox name; 4: still too long, so a second line.
  const level = fitted.for === fits ? fitted.level : 0;
  useEffect(() => {
    const resized = () => setWidth(window.innerWidth);
    window.addEventListener('resize', resized);
    return () => window.removeEventListener('resize', resized);
  }, []);
  useLayoutEffect(() => {
    const el = bar.current!;
    if (!focused && level < 4 && el.scrollWidth > el.clientWidth) setFitted({ for: fits, level: level + 1 });
  }, [fits, level, focused]);

  return (
    <footer
      ref={bar}
      className={level > 3 ? 'status-bar wraps' : 'status-bar'}
      title={full}
      tabIndex={0}
      role="group"
      aria-label={T.label}
      onFocus={() => setFocused(true)}
      onBlur={() => setFocused(false)}
    >
      <span className="lock">
        <Icon name="lock" size={14} />
        {encrypted}
      </span>
      {status && (
        <>
          <span className={warn(placeWarns(status.inbox))}>
            <Icon name="folder" size={14} />
            {level > 2 ? (
              // One run of words, so no gap opens where the name was.
              <span>
                {T.inboxPart}
                <span className="away">{status.inbox.label}, </span>
                {place(status.inbox)}
              </span>
            ) : (
              inbox
            )}
          </span>
          {drive && (
            <span className={warn(placeWarns(status.watched!))}>
              <Icon name="folder" size={14} />
              {drive}
            </span>
          )}
          <span className={warn(backupWarns(status.backup))}>
            <Icon name="drive" size={14} />
            {saved}
          </span>
          {busy && <span className="busy">{busy}</span>}
        </>
      )}
      <span className={level > 1 ? 'end away' : 'end'}>{version}</span>
      <span className={level > 0 ? 'away' : undefined}>
        {updates?.state === 'ready' || updates?.code === 'by_hand' || updates?.code === 'gave_up' ? (
          <button type="button" className="link" onClick={openUpdates}>
            {update}
          </button>
        ) : (
          update
        )}
      </span>
    </footer>
  );
}
