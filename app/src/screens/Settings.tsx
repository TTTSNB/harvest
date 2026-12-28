// Where his files come from and where the backup goes. A folder is chosen in the system's own
// window, so the page never holds a path.
import { useEffect, useId, useState, type ReactNode } from 'react';
import { daysSince, moment } from '../format';
import * as ipc from '../ipc';
import type { BackupState, Checked, Code, Status, System, Which } from '../ipc';
import { TEXT, codeText, say } from '../messages';
import { useAsk } from '../poll';
import { Heading } from '../shell/Frame';
import { Categories } from './settings/Categories';
import { Certainty } from './settings/Certainty';
import { CloudQuestion } from './settings/CloudQuestion';
import { Rules } from './settings/Rules';
import { Again } from './settings/Again';
import { HelpBlock } from './help/Block';
import { ReportLink } from './help/Report';
import { Told } from './settings/Told';
import { Used } from './settings/Used';
import { UpdateBlock } from './Updates';
import './settings/settings.css';

const T = TEXT.settings;
const TROUBLE: Code[] = ['backup_none', 'backup_late', 'backup_place_missing', 'backup_full', 'backup_failed', 'backup_no_sheet', 'records_fault'];
const FOLDER_TROUBLE: Code[] = ['folder_missing', 'too_many_files', 'drive_slow', 'part_stopped'];

type Props = { system: System; status: Status | null; refresh: () => void; workbooks: () => void; how: () => void };

export function Settings({ system, status, refresh, workbooks, how }: Props) {
  const [settings, ask, set] = useAsk(ipc.settings);
  const [refused, setRefused] = useState<{ at: Which; code: Code } | null>(null);
  // The inbox he picked is copied to the internet: the app kept the folder and waits for his word.
  const [asked, setAsked] = useState<string | null>(null);
  useEffect(ask, [ask]);

  /** Runs a change. What it gives is the new settings, or why there is none. */
  const change = (at: Which, call: () => Promise<object>) => {
    setRefused(null);
    setAsked(null);
    call().then(
      (answer) => {
        if ('empty_inbox' in answer) set(answer as ipc.Settings);
        else if ('code' in answer && answer.code === 'place_synced' && 'service' in answer) setAsked(String(answer.service));
        else {
          if ('code' in answer && answer.code !== 'nothing_chosen') setRefused({ at, code: answer.code as Code });
          ask();
        }
        refresh();
      },
      () => setRefused({ at, code: 'io' }),
    );
  };
  const error = (at: Which) => (
    <>
      <p className="error" role="alert">
        {refused?.at === at && codeText(refused.code, system)}
      </p>
      {refused?.at === at && <ReportLink code={refused.code} />}
    </>
  );
  const choose = (which: Which, label: string, primary = false) => (
    <button type="button" className={primary ? 'button primary' : 'button'} onClick={() => change(which, () => ipc.choosePlace(which))}>
      {label}
    </button>
  );

  const backup = status?.backup;
  const inbox = status?.inbox.state;
  return (
    <div className="screen">
      <div>
        <Heading>{TEXT.screens.settings}</Heading>
        <p className="muted">{T.about}</p>
      </div>
      {settings?.code && (
        <p className="notice flush" role="status">
          {codeText(settings.code, system)}
        </p>
      )}
      {settings && (
        <div className="columns">
          <div className="column">
            <Panel title={T.backup} note={T.backupNote}>
              <p className={backup && TROUBLE.includes(backup.code) && !(backup.code === 'backup_none' && backup.label) ? 'state warn' : 'state'} role="status">
                {backup && backupText(backup, system)}
              </p>
              {backup?.checked && (
                <p className="state check-line" role="status">
                  {checkedText(backup.checked)}
                </p>
              )}
              <dl>
                <Row name={T.place}>{settings.backup ?? T.notChosen}</Row>
              </dl>
              <p className="note">{say(T.advice, system)}</p>
              {settings.backup && /\bMy Drive\b|Google Drive/.test(settings.backup) && <p className="note">{T.inDrive}</p>}
              <div className="buttons">
                <button type="button" className="button primary" disabled={!settings.backup} onClick={() => change('backup', ipc.backupNow)}>
                  {T.now}
                </button>
                <button type="button" className="button" disabled={!settings.backup} onClick={() => change('backup', ipc.checkBackup)}>
                  {T.check}
                </button>
                {choose('backup', settings.backup ? T.change : T.choosePlace, !settings.backup)}
              </div>
              {error('backup')}
            </Panel>
          </div>
          <div className="column">
            <Panel title={T.inbox} note={T.inboxNote}>
              <div className="folder">
                <span className="folder-name">{settings.inbox || T.notChosen}</span>
                {choose('inbox', T.change)}
              </div>
              {settings.inbox_cloud && (
                <div className="folder">
                  <span className="note warn">{T.inboxCloud(settings.inbox_cloud)}</span>
                  {choose('inbox', T.chooseAnother)}
                </div>
              )}
              {asked && (
                <CloudQuestion service={asked} system={system} yes={() => change('inbox', ipc.usePlaceAnyway)} another={() => change('inbox', () => ipc.choosePlace('inbox'))} />
              )}
              <p className={inbox && FOLDER_TROUBLE.includes(inbox) ? 'note warn' : 'note'}>
                {inbox === 'folder_missing' ? TEXT.documents.inboxLost : inbox && codeText(inbox, system, { n: status!.inbox.waiting })}
              </p>
              <label className="choice">
                <input
                  type="checkbox"
                  checked={settings.empty_inbox}
                  onChange={(e) => {
                    const on = e.target.checked;
                    change('inbox', () => ipc.setEmptyInbox(on));
                  }}
                />
                <span>{say(T.bin, system)}</span>
              </label>
              <p className="note">{T.binNote}</p>
              {error('inbox')}
            </Panel>
            <Panel title={T.drive} note={T.driveNote}>
              {settings.watched ? (
                <>
                  <div className="folder">
                    <span className="folder-name">{settings.watched}</span>
                    {choose('watched', T.change)}
                  </div>
                  <p className={status?.watched && FOLDER_TROUBLE.includes(status.watched.state) ? 'note warn' : 'note'}>
                    {status?.watched ? codeText(status.watched.state, system, { n: status.watched.waiting }) : settings.paused && codeText('paused', system)}
                  </p>
                  <p className="note">{T.stopNote}</p>
                  <div className="buttons">
                    <button type="button" className="button" onClick={() => change('watched', () => ipc.setPaused(!settings.paused))}>
                      {settings.paused ? T.resume : T.pause}
                    </button>
                    <button type="button" className="button" onClick={() => change('watched', () => ipc.forgetPlace('watched'))}>
                      {T.stop}
                    </button>
                  </div>
                </>
              ) : (
                <>
                  <p>{T.noDrive}</p>
                  <div className="buttons">{choose('watched', T.choose)}</div>
                </>
              )}
              {error('watched')}
            </Panel>
          </div>
        </div>
      )}
      <UpdateBlock />
      {/* What he told HARVEST: it reads its own looks, and does not wait for the places above. */}
      <Rules />
      <div className="columns settings-answers">
        <div className="column">
          <Used />
          <Categories />
          <Certainty />
        </div>
        <div className="column">
          <Told workbooks={workbooks} />
        </div>
      </div>
      <HelpBlock how={how} />
      <Again system={system} />
    </div>
  );
}

export function backupText(b: BackupState, system: System): string {
  // Said here of a check, not of a restore.
  if (b.code === 'records_fault') return T.fault;
  // A place is chosen already: there is just no backup yet.
  if (b.code === 'backup_none') return b.label ? T.noneYet : T.noPlace;
  return codeText(b.code, system, {
    when: b.at === null ? '' : moment(b.at),
    days: b.at === null ? undefined : daysSince(b.at),
    n: b.missing,
  });
}

function checkedText(c: Checked): string {
  const when = moment(c.at);
  if (c.damaged) return T.checked.damaged(when);
  return c.mended > 0 ? T.checked.mended(when, c.mended) : T.checked.none(when);
}

function Panel({ title, note, children }: { title: string; note: string; children: ReactNode }) {
  const id = useId();
  return (
    <section className="panel" aria-labelledby={id}>
      <div className="panel-head">
        <h2 id={id}>{title}</h2>
        <span>{note}</span>
      </div>
      <div className="panel-body">{children}</div>
    </section>
  );
}

function Row({ name, children }: { name: string; children: string }) {
  return (
    <div>
      <dt>{name}</dt>
      <dd>{children}</dd>
    </div>
  );
}
