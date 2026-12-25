// "Export for accountant" (W3-export section 9): what will be made, what is still open, one button.
// The page works out no figure and is never given a path: it places what `export_look` gives.
import { useEffect, useId, useRef, useState, type ReactNode } from 'react';
import { useBook, useBooks } from '../../books';
import { useClick } from '../../Click';
import { dollars, isoDate } from '../../format';
import * as ipc from '../../ipc';
import type { Code, System } from '../../ipc';
import { exportFolder, exportLook, exportStart, type Earlier, type ExportFailed, type OpenLine, type ExportStarted, type ExportView } from '../../exportIpc';
import { EXPORT_WORDS, TEXT, codeText } from '../../messages';
import { useAsk } from '../../poll';
import { ReportLink } from '../help/Report';
import { Heading } from '../../shell/Frame';
import type { ScreenProps } from '../props';
import { Done } from './Done';
import type { Run } from './run';
import { Running } from './Running';
import { LEADS, XW, failure, hasPapers, megabytes } from './words';
import './export.css';

type Props = { run: Run; system: System; go: ScreenProps['go']; add: () => void };
/** Why it did not begin, or did not end; `service` is for the question about a folder that is copied. */
type Said = ExportFailed & { service?: string };

function Panel({ title, note, children }: { title: string; note?: string; children: ReactNode }) {
  const id = useId();
  return (
    <section className="panel" aria-labelledby={id}>
      <div className="panel-head">
        <h2 id={id}>{title}</h2>
        {note && <span>{note}</span>}
      </div>
      {children}
    </section>
  );
}

export function Export({ run, system, go, add }: Props) {
  const { year } = useBooks();
  // The records of the year changing is what makes the look old.
  const records = useBook('year').data;
  const [got, look] = useAsk(() => exportLook(year));
  useEffect(look, [look, year, records]);
  const step = run.status?.step;
  useEffect(() => {
    if (step === 'done' || step === 'stopped' || step === 'failed') look();
  }, [step, look]);

  const view = got && 'seen' in got && got.year === year ? got : null;
  const trouble = got && 'code' in got ? got.code : null;
  // The first second says nothing: a look that is quick needs no words.
  const [late, setLate] = useState(false);
  useEffect(() => {
    setLate(false);
    if (view || trouble) return;
    const timer = setTimeout(() => setLate(true), 1000);
    return () => clearTimeout(timer);
  }, [view, trouble, year]);

  const [sums, setSums] = useState<boolean | null>(null);
  const [refused, setRefused] = useState<Said | null>(null);
  const [allowed, setAllowed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [folderTold, setFolderTold] = useState('');
  // Who copies the folder, as the app said when it asked; where the files went, once this page began it.
  const [service, setService] = useState<string | undefined>(undefined);
  const [where, setWhere] = useState<{ service?: string } | null>(null);
  const start = useRef<HTMLButtonElement>(null);
  const folder = view?.folder ?? '';

  async function begin(ok = allowed) {
    if (!view) return;
    setRefused(null);
    setBusy(true);
    const answer = await exportStart(year, view.seen, sums ?? view.only_sums, ok).catch((): ExportStarted => ({ code: 'fault' }));
    setBusy(false);
    if (!answer.code) {
      setWhere(ok && service ? { service } : {});
      run.begin();
    } else {
      if (answer.code === 'export_synced') setService(answer.service);
      setRefused({ ...answer, code: answer.code });
      // What he saw has moved, or one is going on: how it stands is read again.
      if (answer.code === 'export_moved') look();
      if (answer.code === 'wrong_state') run.ask();
    }
  }
  async function choose() {
    setRefused(null);
    setAllowed(false);
    setService(undefined);
    setFolderTold('');
    const answer = await ipc.choosePlace('exports').catch((): { code: Code } => ({ code: 'fault' }));
    if (!('empty_inbox' in answer) && answer.code !== 'nothing_chosen') setFolderTold(answer.code === 'fault' ? EXPORT_WORDS.fault : codeText(answer.code, system));
    look();
  }

  const asking = refused?.code === 'export_synced';
  const failed: Said | null = refused && !asking ? refused : step === 'failed' && !run.starting ? ((run.status?.result as ExportFailed | undefined) ?? { code: 'fault' }) : null;
  const running = run.active || run.starting;
  // While the strip says how many are not sorted, "Still open" leaves that line to it.
  const strip = !!view && hasPapers(view) && !running && view.unsorted.count > 0;
  const unsortedLine = view?.open.find((line) => line.about === 'unsorted');
  const stopped = step === 'stopped' && !running;

  // The question stands where the button was.
  const question = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (asking) question.current?.querySelector('button')?.focus();
  }, [asking]);

  return (
    <div className="screen export">
      <div className="export-head">
        <div>
          <Heading>{TEXT.screens.export}</Heading>
          <p className="muted">{XW.about(year)}</p>
        </div>
        {view && <Last earlier={view.earlier} />}
      </div>
      {!view && (trouble ? <Trouble code={trouble} look={look} /> : late && <p role="status">{XW.reading}</p>)}
      {view && (
        <>
          <States view={view} year={year} go={go} add={add} />
          {running ? (
            <Running status={run.status} stop={run.stop} />
          ) : (
            hasPapers(view) && (
              <div className="export-ready" role="group" aria-label={TEXT.screens.export}>
                <div className="export-ask">
                  {view.unsorted.count > 0 && <p>{XW.unsorted(view.unsorted.count)}</p>}
                  {view.unsorted.count > 0 && unsortedLine && <Sums line={unsortedLine} go={go} />}
                  {view.unsorted.count > 0 && (
                    <label className="choice">
                      <input type="checkbox" checked={sums ?? view.only_sums} onChange={(e) => setSums(e.target.checked)} />
                      <span>{XW.onlySums}</span>
                    </label>
                  )}
                </div>
                <button
                  ref={start}
                  type="button"
                  className={view.reading > 0 || nothingSorted(view) ? 'button' : 'button primary'}
                  disabled={busy || asking}
                  onClick={() => begin()}
                >
                  {view.reading > 0 || nothingSorted(view) ? XW.anyway : XW.button(year)}
                </button>
              </div>
            )
          )}
          {asking && (
            <div ref={question} className="notice flush export-question" role="alertdialog" aria-label={XW.syncedTitle} aria-describedby="export-synced">
              <p id="export-synced">{failure(refused!, year, folder, refused!.service)}</p>
              <div className="buttons">
                <button
                  type="button"
                  className="button small"
                  onClick={() => {
                    setAllowed(true);
                    void begin(true);
                  }}
                >
                  {XW.useAnyway}
                </button>
                <button type="button" className="button small" onClick={choose}>
                  {XW.choose}
                </button>
              </div>
            </div>
          )}
          {failed && <Failed failed={failed} year={year} folder={folder} choose={choose} again={() => begin()} />}
          {stopped && (
            <p className="note" role="status">
              {XW.stopped}
            </p>
          )}
          <div className="export-columns">
            <aside className="export-side" aria-label="Before you export">
              <Open view={view} go={go} without={strip ? unsortedLine : undefined} />
              <Panel title={XW.options} note={XW.optionsNote}>
                <div className="panel-body">
                  <p className="note">{XW.saved}</p>
                  <div className="folder">
                    <span className="folder-name">{view.folder}</span>
                    <button type="button" className="button" onClick={choose}>
                      {XW.change}
                    </button>
                  </div>
                  {folderTold && (
                    <>
                      <p role="alert" className="error">
                        {folderTold}
                      </p>
                      <ReportLink />
                    </>
                  )}
                  <p className="note">{XW.layout}</p>
                  <p className="note">{XW.laterPacket}</p>
                  {view.unnamed > 0 && <p className="note">{XW.unnamed(view.unnamed)}</p>}
                </div>
              </Panel>
              <Since view={view} year={year} look={look} />
            </aside>
            <div className="export-main">
              <Panel title={XW.workbook} note={XW.workbookNote}>
                <div className="export-sheets">
                  <table>
                    <thead>
                      <tr>
                        {XW.sheetColumns.map((name, i) => (
                          <th key={name} scope="col" className={i > 1 ? 'number' : undefined}>
                            {name}
                          </th>
                        ))}
                      </tr>
                    </thead>
                    <tbody>
                      {view.sheets.map((sheet) => (
                        <tr key={`${sheet.kind} ${sheet.name}`}>
                          <th scope="row">{sheet.name}</th>
                          <td>{XW.holdsKind[sheet.kind]}</td>
                          <td className="number">{sheet.count}</td>
                          <td className="number">{dollars(sheet.cents)}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                </div>
              </Panel>
              <Panel title={XW.papers} note={XW.papersNote(megabytes(view.bytes))}>
                <dl className="export-papers">
                  {(Object.keys(XW.paperKinds) as (keyof typeof XW.paperKinds)[]).map((kind) => (
                    <div key={kind}>
                      <dt>{XW.paperKinds[kind]}</dt>
                      <dd>{view.papers[kind]}</dd>
                    </div>
                  ))}
                </dl>
              </Panel>
            </div>
          </div>
        </>
      )}
      {run.ready && (
        <Done
          done={run.ready}
          copied={where}
          close={() => {
            run.close();
            start.current?.focus();
          }}
          documents={() => {
            run.close();
            go('documents');
          }}
        />
      )}
    </div>
  );
}

const nothingSorted = (view: ExportView) => view.unsorted.count > 0 && view.sheets.every((s) => s.count === 0);

function Trouble({ code, look }: { code: string; look: () => void }) {
  return (
    <>
      <div className="look-failed" role="alert">
        <p>{EXPORT_WORDS[code as keyof typeof EXPORT_WORDS] ?? EXPORT_WORDS.fault}</p>
        <button type="button" className="button small" onClick={look}>
          {XW.tryAgain}
        </button>
      </div>
      <ReportLink code={code} />
    </>
  );
}

/** The last export, in a line. */
function Last({ earlier }: { earlier: Earlier[] }) {
  const last = latest(earlier);
  return last ? <p className="note export-last">{XW.last(last.day && isoDate(last.day), last.number)}</p> : null;
}
const latest = (earlier: Earlier[]) => earlier.reduce<Earlier | null>((best, e) => (!best || e.number > best.number ? e : best), null);

/** What stands in the way of a button, before it. */
function States({ view, year, go, add }: { view: ExportView; year: number; go: Props['go']; add: () => void }) {
  if (!hasPapers(view))
    return (
      <div className="notice flush export-state">
        <p>{XW.noPapers(year)}</p>
        <button type="button" className="button primary small" onClick={add}>
          {XW.addDocuments}
        </button>
      </div>
    );
  return (
    <>
      {nothingSorted(view) && (
        <div className="notice flush export-state">
          <p>{XW.noneSorted(year)}</p>
          <button type="button" className="button primary small" onClick={() => go('review')}>
            {XW.startSorting}
          </button>
        </div>
      )}
      {view.reading > 0 && (
        <div className="notice flush export-state">
          <p>{XW.stillReading(view.reading)}</p>
        </div>
      )}
    </>
  );
}

function Failed({ failed, year, folder, choose, again }: { failed: Said; year: number; folder: string; choose: () => void; again: () => void }) {
  return (
    <div className="export-failed">
      <p className="error" role="alert">
        {failure(failed, year, folder)}
      </p>
      {(failed.code === 'export_place' || failed.code === 'export_overlap') && (
        <button type="button" className="button small" onClick={choose}>
          {XW.choose}
        </button>
      )}
      {failed.code === 'export_check' && (
        <button type="button" className="button small" onClick={again}>
          {XW.tryAgain}
        </button>
      )}
      <ReportLink code={failed.code} />
    </div>
  );
}

/** The quiet second line of the strip: what the unsorted payments come to, and the way to them. */
function Sums({ line, go }: { line: OpenLine; go: Props['go'] }) {
  // The core's sentence is "139 payments are not sorted: $8,210.00 paid out, …": the strip has the count.
  const sums = line.says.includes(': ') ? line.says.slice(line.says.indexOf(': ') + 2) : line.says;
  return (
    <>
      <p className="note">{sums}</p>
      <button type="button" className="button small" onClick={() => go('review')}>
        {`Open ${TEXT.screens.review}`}
      </button>
    </>
  );
}

function Open({ view, go, without }: { view: ExportView; go: Props['go']; without?: OpenLine }) {
  const lines = view.open.filter((line) => line !== without);
  const open = view.open.some((line) => line.about !== 'nothing');
  return (
    <Panel title={XW.open}>
      <div className="panel-body">
        {open && <p className="note">{XW.canExport}</p>}
        {!open && <p>{XW.nothingOpen}</p>}
        <ul className="export-open">
          {lines.map((line, i) => {
            const to = LEADS[line.about];
            return (
              <li key={i}>
                <div>
                  <p>{line.says}</p>
                  {line.touches && <p className="note">{line.touches}</p>}
                </div>
                {to && (
                  <button type="button" className="button small" onClick={() => go(to)}>
                    {`Open ${TEXT.screens[to]}`}
                  </button>
                )}
              </li>
            );
          })}
        </ul>
      </div>
    </Panel>
  );
}

/** What changed since the last export, and the earlier exports to open or to take back. */
function Since({ view, year, look }: { view: ExportView; year: number; look: () => void }) {
  const { busy, undo } = useClick();
  const [shown, setShown] = useState(false);
  const [told, setTold] = useState<Record<number, string>>({});
  const toggle = useRef<HTMLButtonElement>(null);
  if (view.earlier.length === 0) return null;
  const open = (e: Earlier) =>
    exportFolder(year, e.number).then(
      (answer) => answer.code && setTold((all) => ({ ...all, [e.number]: EXPORT_WORDS[answer.code!] ?? EXPORT_WORDS.fault })),
      () => setTold((all) => ({ ...all, [e.number]: EXPORT_WORDS.fault })),
    );
  const back = (e: Earlier) =>
    undo(e.answer).then(() => {
      look();
      toggle.current?.focus();
    });
  return (
    <Panel title={XW.since}>
      <div className="panel-body">
        {view.changed.map((sentence) => (
          <p key={sentence}>{sentence}</p>
        ))}
        <button ref={toggle} type="button" className="link" aria-expanded={shown} onClick={() => setShown(!shown)}>
          {XW.earlier}
        </button>
        {shown && (
          <ul className="export-earlier" aria-label={XW.earlier}>
            {view.earlier.map((e) => (
              <li key={e.number}>
                <span className="told-what">{XW.earlierItem(e.number, e.day && isoDate(e.day))}</span>
                {e.files_there && !told[e.number]?.length ? (
                  <button type="button" className="button small" onClick={() => open(e)}>
                    {XW.openFolder}
                  </button>
                ) : (
                  <span className="note">{told[e.number] ?? EXPORT_WORDS.export_gone}</span>
                )}
                <button type="button" className="button small" disabled={busy} onClick={() => back(e)}>
                  {XW.onlyATry}
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
    </Panel>
  );
}
