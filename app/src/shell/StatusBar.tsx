import { daysSince, moment } from '../format';
import type { AppState, BackupState, Place, Status } from '../ipc';
import { TEXT, say } from '../messages';
import { Icon } from './Emblem';

const T = TEXT.status;

function place(p: Place): string {
  switch (p.state) {
    case 'paused': return T.paused;
    case 'folder_missing': return T.lost;
    case 'drive_waiting': return T.waiting(p.waiting);
    case 'drive_slow': return T.slow;
    case 'too_many_files': return T.many;
    default: return T.watching;
  }
}

function backup(b: BackupState): string {
  switch (b.code) {
    case 'backup_running': return T.running;
    case 'backup_late': return T.late(daysSince(b.at ?? 0));
    case 'backup_place_missing': return T.noDrive;
    case 'backup_full': return T.full;
    case 'backup_failed':
    case 'backup_no_sheet': return T.failed;
    case 'records_fault': return T.fault;
    case 'documents_missing': return T.missing;
    default: return b.at === null ? T.none : T.last(moment(b.at));
  }
}

/** What intake is busy with, or why it cannot be. */
export function progress(s: Status): string | null {
  if (s.pause === 'disk_full') return T.diskFull;
  if (s.pause === 'reader_stuck') return T.stuck;
  if (s.adding) return T.adding(s.stored, s.found);
  return s.to_read > 0 ? T.reading(s.read, s.read + s.to_read) : null;
}

export function StatusBar({ state, status }: { state: AppState; status: Status | null }) {
  const busy = status && progress(status);
  return (
    <footer className="status-bar">
      <span>
        <Icon name="lock" size={14} />
        {say(T.encrypted, state.system)}
      </span>
      {status && (
        <>
          <span>
            <Icon name="folder" size={14} />
            {T.inbox(status.inbox.label, place(status.inbox))}
          </span>
          {status.watched && (
            <span>
              <Icon name="folder" size={14} />
              {T.drive(place(status.watched))}
            </span>
          )}
          <span>
            <Icon name="drive" size={14} />
            {backup(status.backup)}
          </span>
          {busy && <span className="busy">{busy}</span>}
        </>
      )}
      <span className="end">{T.version(state.version)}</span>
      <span>{T.updates}</span>
    </footer>
  );
}
