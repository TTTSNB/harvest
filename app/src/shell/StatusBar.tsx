import type { AppState } from '../ipc';
import { TEXT, say } from '../messages';
import { Icon } from './Emblem';

export function StatusBar({ state }: { state: AppState }) {
  return (
    <footer className="status-bar">
      <span>
        <Icon name="lock" size={14} />
        {say(TEXT.status.encrypted, state.system)}
      </span>
      <span>
        <Icon name="folder" size={14} />
        {TEXT.status.inbox}
      </span>
      <span>
        <Icon name="drive" size={14} />
        {TEXT.status.backup}
      </span>
      <span className="end">{TEXT.status.version(state.version)}</span>
      <span>{TEXT.status.updates}</span>
    </footer>
  );
}
