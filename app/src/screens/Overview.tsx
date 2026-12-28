// Overview (W3 section 8.1): where he stands, in one next step; the core's figures, placed; what is
// missing, said plainly. Every figure is the core's. Every read goes through `books`, every click
// through `Click`, every draft and dismissal through the keeper.
import { useEffect, useRef, type ReactNode } from 'react';
import { leftOf, useBook, useBooks, usePastAsks } from '../books';
import { AlsoChanged, Outcome, StoreButton, useClick, useStored } from '../Click';
import { isoDate, money, periodText } from '../format';
import * as ipc from '../ipc';
import type { Coverage, Status, YearView } from '../ipc';
import { useKeeper, useKept } from '../kept';
import { TEXT } from '../messages';
import { useAsk } from '../poll';
import { Icon } from '../shell/Emblem';
import { Heading } from '../shell/Frame';
import type { ScreenId } from '../shell/Rail';
import { needs } from './Documents';
import { assumedUntil, categoriesOf, dayAfter, ENOUGH, lacking, marksOf, missingOf, monthsHere, namedAccounts, outsideOf, type CategoryRow, type Mark, type Missing } from './overviewFigures';
import { filesOf, type Files } from './overviewFiles';
import { WORDS } from './overviewWords';
import { accountName } from './review/order';
import { FILTER, filterFor, type Where } from './transactions/filters';
import './overview.css';

const T = TEXT.overview;
const R = TEXT.review;
const W = WORDS;

function Panel({ title, note, children, heading }: { title: string; note?: string; children: ReactNode; heading?: string }) {
  return (
    <section className="panel" aria-label={title}>
      <div className="panel-head">
        <h2 id={heading} tabIndex={heading ? -1 : undefined}>
          {title}
        </h2>
        {note && <span>{note}</span>}
      </div>
      {children}
    </section>
  );
}

type Go = (to: ScreenId, document?: string) => void;
/** Where the focus goes after a click that stored: the list it came from, not the top of the page. */
const ATTENTION = 'overview-attention';
/** A look: not asked yet, answered, or failed. What is not answered is never said to be nothing. */
type Known = 'known' | 'pending' | 'failed';
const known = (look: { data: unknown; code: unknown }): Known => (look.data ? 'known' : look.code ? 'failed' : 'pending');

export function Overview({ go, update }: { go: Go; update?: string }) {
  const books = useBooks();
  const year = useBook('year');
  const todo = useBook('todo');
  const coverage = useBook('coverage');
  const answers = useBook('answers');
  const asks = usePastAsks();
  const keeper = useKeeper();
  const later = useKept((k) => k.later);
  // What Documents says needs him, and whether files are being read: asked once the figures are
  // here and again whenever they are read anew, which a file that was read causes.
  const [asked_, askStatus] = useAsk<Status | 'failed'>(() => ipc.intakeStatus().catch(() => 'failed' as const));
  const status = asked_ === 'failed' ? null : asked_;
  const [rows, askRows] = useAsk(ipc.documents);
  const [asked, askQuestions] = useAsk(ipc.questions);
  const seen = useRef<unknown>(null);
  // Also with nothing yet: a first start with files being read is not a first start.
  const figures = year.data ?? (year.code === 'empty_year' ? 'empty' : null);
  useEffect(() => {
    if (!figures || seen.current === figures) return;
    seen.current = figures;
    askStatus();
    askRows();
    askQuestions();
  }, [figures, askStatus, askRows, askQuestions]);

  // Adding is what the button of the frame does: the file window, and Documents behind it.
  const add = () => {
    go('documents');
    ipc.addFiles().catch(() => {});
  };
  /** Transactions, with this list and nothing he searched for before. */
  const show = (where: Where) => {
    const clear = Object.fromEntries([FILTER.words, FILTER.type, FILTER.category, FILTER.account, FILTER.by, FILTER.scroll, FILTER.row].map((k) => [k, '']));
    keeper.go({ filter: { ...clear, ...filterFor(where) } });
    go('transactions');
  };

  const data = year.data;
  const top = (
    <header>
      <Heading>{T.title(books.year)}</Heading>
      <p className="muted">{T.about(books.year)}</p>
    </header>
  );

  if (!data) {
    const empty = year.code === 'empty_year';
    const other = books.papers.find((y) => y !== books.year);
    const files = status && (status.adding || status.to_read > 0) ? status.to_read : null;
    const failed = (again: () => void) => (
      <Here>
        <p>{W.failed}</p>
        <div className="buttons">
          <button type="button" className="button" onClick={again}>
            {W.tryAgain}
          </button>
        </div>
      </Here>
    );
    return (
      <div className="screen overview-screen">
        {top}
        {/* No welcome until the years are known and are none: and not while files are being read. */}
        {empty && books.yearsAre === 'failed' && failed(books.askYears)}
        {empty && books.yearsAre === 'known' && other === undefined && asked_ !== null && (
          <Here welcome>
            <h2>{W.welcome.title}</h2>
            <p>{files === null ? W.welcome.text : W.welcomeReading(files)}</p>
            <div className="buttons">
              <button type="button" className="button primary" onClick={files === null ? add : () => go('documents')}>
                {files === null ? W.addDocuments : W.openDocuments}
              </button>
            </div>
          </Here>
        )}
        {empty && books.yearsAre === 'known' && other !== undefined && (
          <Here>
            <p>{R.empty(books.year)}</p>
            <div className="buttons">
              <button type="button" className="button primary" onClick={add}>
                {R.addDocuments}
              </button>
              <button type="button" className="button" onClick={() => books.choose(other)}>
                {R.openYear(other)}
              </button>
            </div>
          </Here>
        )}
        {year.code && !empty && (
          <>
            {failed(year.again)}
            {/* Where to go does not depend on the figures; nor does an update. */}
            <Steps year={null} cover={{ state: 'pending', data: null }} todo="pending" checks={0} left={0} off={0} go={go} />
            {update && (
              <Panel title={T.attention}>
                <ul className="needs-list">
                  <UpdateLine update={update} go={go} />
                </ul>
              </Panel>
            )}
          </>
        )}
      </div>
    );
  }

  const todoIs = known(todo);
  const covIs = known(coverage);
  const { left, off } = todo.data ? leftOf(todo.data, later, asks) : { left: 0, off: 0 };
  const names = (account: string) => accountName(data, account);
  const cov = coverage.data;
  const said = Array.isArray(answers.data) ? answers.data : [];
  const waiting = needs('windows', status, rows ?? [], asked ?? []).total;
  const missing = missingOf(data, cov, said);
  const lacks = lacking(cov, names, T.months, namedAccounts(data));
  // A statement that is missing is added; a file that is only kept, or that asks him, is looked at.
  const needsFile = data.open.some((r) => r.kind === 'days' || r.kind === 'break');
  const files = filesOf(data.open, rows);
  const incomplete = !data.papers && (lacks.length > 0 || data.open.some((r) => r.kind === 'days' || r.kind === 'break'));
  // What he is asked about the statements: a list that ends near the year's end, an account called closed.
  const checks = missing.main.filter((m) => m.kind === 'list_ends' || m.kind === 'closed').length;
  const reading = status && (status.adding || status.to_read > 0) ? status.to_read : null;
  const cover = { state: covIs, data: cov };

  return (
    <div className="screen overview-screen">
      {top}
      <Here>
        <Standing
          year={data}
          todo={todoIs}
          left={left}
          off={off}
          go={go}
          add={add}
          reading={reading}
          again={todo.again}
          covered={covIs === 'known'}
          checks={checks}
          needsFile={needsFile}
          files={files}
        />
        {incomplete && <p className="lacks">{lacks.length > 0 ? W.missingMonths(lacks, books.year) : W.missingSome(books.year)}</p>}
      </Here>
      <Steps year={data} cover={cover} todo={todoIs} checks={checks} left={left} off={off} go={go} reading={reading !== null} files={files} />
      <Totals year={data} />
      <div className="columns">
        {/* First in the markup, so that Tab meets it first in a small window, where it stands first. */}
        <div className="column side">
          <Attention
            update={update}
            left={left}
            waiting={waiting}
            missing={missing}
            names={names}
            year={data}
            go={go}
            add={add}
            show={show}
            unknown={todoIs !== 'known' || covIs !== 'known' || reading !== null}
            files={files}
          />
          <Panel title={T.forms}>
            <p className="empty">{W.forms}</p>
            <div className="buttons">
              <button type="button" className="button small" onClick={() => go('documents')}>
                {W.openDocuments}
              </button>
            </div>
          </Panel>
        </div>
        <div className="column wide">
          <Coverage_ year={data} cover={cover} names={names} again={coverage.again} />
          <Categories year={data} show={show} />
          <Outside year={data} show={show} />
        </div>
      </div>
    </div>
  );
}

function Here({ children, welcome }: { children: ReactNode; welcome?: boolean }) {
  return (
    <section className={welcome ? 'panel here welcome' : 'panel here'} aria-label={W.here}>
      {children}
    </section>
  );
}

type StandingProps = {
  year: YearView;
  todo: Known;
  left: number;
  off: number;
  go: Go;
  add: () => void;
  reading: number | null;
  again: () => void;
  /** The coverage is known, so that "all statements are here" can be said. */
  covered: boolean;
  checks: number;
  /** A statement is missing: adding one is the next step. */
  needsFile: boolean;
  files: Files;
};

/** The one step he takes next, and the button for it. */
function Standing({ year, todo, left, off, go, add, reading, again, covered, checks, needsFile, files }: StandingProps) {
  const keeper = useKeeper();
  const stopped = useKept((k) => Boolean(k.filter[`row ${year.year}`]));
  const button = (label: string, run: () => void, primary = true) => (
    <button type="button" className={primary ? 'button primary' : 'button'} onClick={run}>
      {label}
    </button>
  );
  const body = () => {
    if (todo === 'failed')
      return (
        <>
          <p>{W.failed}</p>
          {button(W.tryAgain, again, false)}
        </>
      );
    if (todo === 'pending') return <p>{W.readingQuestions}</p>;
    if (left > off)
      return (
        <>
          <h2>{W.next}</h2>
          <p>{R.left(left, off)}</p>
          {year.share !== null && <p className="note">{R.sorted(year.share)}</p>}
          {button(stopped ? R.goOn : R.start, () => go('review'))}
        </>
      );
    if (left > 0)
      return (
        <>
          <p>{R.onlyLater(left)}</p>
          {button(R.showThem, () => {
            keeper.go({ filter: { show: 'later' } });
            go('review');
          })}
        </>
      );
    // While files are read, nothing is said to be done or left.
    if (reading !== null) return null;
    // Left-out files are always said: a year with one is never "all its statements are here".
    if (year.sorted && year.papers)
      return <h2>{!covered || !files.ready ? W.doneOnly(year.year) : checks > 0 ? W.doneChecks(year.year, checks) : files.left > 0 ? W.doneOnly(year.year) : W.done(year.year)}</h2>;
    const notOver = year.open.some((r) => r.kind === 'not_over');
    // Only files hold the year: what the files are decides what is said, never "nothing to do".
    const onlyFiles = year.sorted && year.open.some((r) => r.kind === 'document') && year.open.every((r) => r.kind === 'document' || r.kind === 'not_over');
    if (onlyFiles) {
      if (!files.ready) return <p>{W.readingQuestions}</p>;
      const F = W.files;
      const parts = [
        files.asked > 0 ? F.noPaymentQuestion : F.sorted(year.year),
        files.asked > 0 ? F.asked(files.asked) : '',
        files.steps > 0 ? F.steps(files.steps) : '',
        files.unread > 0 ? F.unread(files.unread) : '',
        notOver ? W.attention.notOver(year.year) : '',
        checks > 0 ? F.check(checks) : '',
      ];
      return (
        <>
          <p>{parts.filter(Boolean).join(' ')}</p>
          {button(files.asked > 0 ? W.openDocuments : F.look, () => go('documents'))}
        </>
      );
    }
    if (!year.papers && notOver && !needsFile) return <p>{W.notOverOnly(year.year)}</p>;
    return (
      <>
        <p>{W.noQuestion(year.year)}</p>
        {needsFile && button(W.addDocuments, add)}
      </>
    );
  };
  return (
    <div className="here-body">
      {reading !== null && <p className="notice flush calm">{W.reading(reading)}</p>}
      {body()}
    </div>
  );
}

/** Without the figures a step is only the way to its screen. */
type Step = { badge?: string; now?: string; note: string };

type Cover = { state: Known; data: Coverage | null };

function Steps({ year, cover, todo, checks, left, off, go, reading = false, files }: { year: YearView | null; cover: Cover; todo: Known; checks: number; left: number; off: number; go: Go; reading?: boolean; files?: Files }) {
  const S = W.steps;
  const { here, of } = monthsHere(cover.data);
  const share = year?.share ?? null;
  // Nothing is said of what is not known: no badge, no count, no "none".
  const first: Step =
    year && cover.state === 'known' && !reading
      ? {
          badge: year.papers && checks === 0 ? S.done : of > 0 || year.papers || files?.unread ? S.progress : S.notStarted,
          now: [of > 0 ? S.monthsHere(here, of) : S.noStatements, files?.unread ? S.filesNotRead(files.unread) : ''].filter(Boolean).join(' · '),
          note: T.steps[0].note,
        }
      : { note: T.steps[0].note };
  // While files are read, what is done is not known: only questions that are open are said.
  const settled = !reading || left > 0;
  const second: Step = year
    ? {
        badge: !settled ? undefined : year.sorted ? S.done : share !== null && share >= ENOUGH ? S.enough : share !== null && (share > 0 || (todo === 'known' && left > 0)) ? S.progress : S.notStarted,
        now:
          todo === 'failed' ? W.failed : todo === 'pending' || !settled ? undefined : left > 0 ? R.left(left, off) : share === null ? S.noMoney : year.sorted ? S.allSorted : S.noQuestion,
        note: share === null ? W.nothingToSort : S.sorted(share),
      }
    : { note: T.steps[1].note };
  const open = [
    { ...first, title: T.steps[0].title, button: T.steps[0].open, to: 'documents' as const },
    { ...second, title: T.steps[1].title, button: T.steps[1].open, to: 'review' as const },
  ];
  return (
    <section className="strip" aria-label={T.process}>
      {open.map((step, i) => (
        <div key={step.title} className="cell step">
          <div className="step-head">
            <span className="step-number">{i + 1}</span>
            <b>{step.title}</b>
            {step.badge && <span className="badge">{step.badge}</span>}
          </div>
          {step.now && <div className="step-now">{step.now}</div>}
          <div className="note">{step.note}</div>
          <button type="button" className="link" onClick={() => go(step.to)}>
            {step.button}
          </button>
        </div>
      ))}
      {T.steps.slice(2).map((step, i) =>
        step.to === 'export' && year?.exported ? (
          <div key={step.title} className="cell step">
            <div className="step-head">
              <span className="step-number">{i + 3}</span>
              <b>{step.title}</b>
              <span className="badge">{S.done}</span>
            </div>
            <div className="step-now">{S.exported(isoDate(year.exported))}</div>
            <div className="note">{step.note}</div>
            <button type="button" className="link" onClick={() => go('export')}>
              {step.open}
            </button>
          </div>
        ) : step.to === 'export' ? (
          // The export is built: it is not "later", whether or not a year has had one yet.
          <div key={step.title} className="cell step">
            <div className="step-head">
              <span className="step-number">{i + 3}</span>
              <b>{step.title}</b>
              {year && <span className="badge">{S.toDo}</span>}
            </div>
            {year && <div className="step-now">{S.noExport}</div>}
            <div className="note">{step.note}</div>
            <button type="button" className="link" onClick={() => go('export')}>
              {step.open}
            </button>
          </div>
        ) : (
        <div key={step.title} className="cell step">
          <div className="step-head">
            <span className="step-number">{i + 3}</span>
            <b>{step.title}</b>
            <span className="badge">{S.later}</span>
          </div>
          <div className="step-now">{S.comesLater}</div>
          <div className="note">{step.note}</div>
        </div>
        ),
      )}
    </section>
  );
}

/** The core's figures, as they came. */
function Totals({ year }: { year: YearView }) {
  const F = W.figures;
  const { count, out, into } = year.open_sum;
  return (
    <section className="strip" aria-label={T.totals}>
      <div className="cell">
        <div className="figure-title">{F.income.title}</div>
        <div className="figure">{money(year.income)}</div>
        <div className="note">{F.income.note}</div>
      </div>
      <div className="cell">
        <div className="figure-title">{F.expenses.title}</div>
        <div className="figure">{money(year.expenses)}</div>
        <div className="note">{F.expenses.note}</div>
      </div>
      <div className="cell">
        <div className="figure-title">{F.open.title}</div>
        <div className={count > 0 ? 'figure pair' : 'figure'}>{count > 0 ? F.both(money(out), money(into)) : F.open.none}</div>
        <div className="note">{count > 0 ? F.open.note(count) : ''}</div>
      </div>
      <div className="cell">
        <div className="figure-title">{F.reviewed.title}</div>
        <div className="figure">{year.share === null ? W.nothingToSort : `${year.share}%`}</div>
        <div className="note">{F.reviewed.note}</div>
      </div>
    </section>
  );
}

function Mark_({ mark }: { mark: Mark }) {
  const M = W.coverage;
  if (mark === 'covered')
    return (
      <span role="img" aria-label={M.received}>
        <Icon name="check" size={14} />
      </span>
    );
  if (mark === 'not_needed') return <span role="img" aria-label={M.notNeeded} />;
  return <span className={mark === 'none' ? undefined : mark === 'later' ? 'late' : mark === 'gap' ? 'bad gap' : 'bad'}>{M.mark[mark]}</span>;
}

function Coverage_({ year, cover, names, again }: { year: YearView; cover: Cover; names: (account: string) => string; again: () => void }) {
  const coverage = cover.data;
  const accounts = coverage?.accounts ?? [];
  // Not answered: nothing stands where the table would. Failed: it says so, with a way to try again.
  if (!coverage)
    return (
      <Panel title={T.coverage} note={T.coverageNote(year.year)}>
        {cover.state === 'failed' && (
          <div className="panel-body">
            <p>{W.failed}</p>
            <div className="buttons">
              <button type="button" className="button small" onClick={again}>
                {W.tryAgain}
              </button>
            </div>
          </div>
        )}
      </Panel>
    );
  return (
    <Panel title={T.coverage} note={T.coverageNote(year.year)}>
      <table className="coverage">
        <thead>
          <tr className="seasons">
            <th className="first" />
            {T.quarters.map((q) => (
              <th key={q.season} scope="colgroup" colSpan={3}>
                <div className={`quarter ${q.season}`}>
                  <span>{q.months}</span>
                </div>
              </th>
            ))}
          </tr>
          <tr>
            <th scope="col" className="first">
              {T.account}
            </th>
            {T.months.map((m) => (
              <th key={m} scope="col" className="month">
                {m}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {accounts.length === 0 && (
            <tr>
              <td className="empty" colSpan={13}>
                {T.noAccounts}
              </td>
            </tr>
          )}
          {accounts.map((a) => (
            <tr key={a.account}>
              <th scope="row" className="first">
                {names(a.account)}
              </th>
              {marksOf(coverage, a.account, a.months).map((mark, i) => (
                <td key={i} className="month" data-month={T.months[i]}>
                  <Mark_ mark={mark} />
                </td>
              ))}
            </tr>
          ))}
        </tbody>
      </table>
      <div className="legend">
        {W.coverage.legend.map(([mark, meaning]) => (
          <span key={meaning}>
            {mark === '✓' && <Icon name="check" size={14} />}
            <span>
              {mark !== '✓' && (
                <>
                  <b className={mark === 'Missing' ? 'bad gap' : undefined}>{mark}</b>:{' '}
                </>
              )}
              {meaning}
            </span>
          </span>
        ))}
      </div>
    </Panel>
  );
}

function CategoryTable({ title, columns, rows, empty, show }: { title: string; columns: string[]; rows: CategoryRow[]; empty?: string; show: (where: Where) => void }) {
  return (
    <Panel title={title} note={title === T.categories ? T.categoriesNote : undefined}>
      <table className="categories">
        <thead>
          <tr>
            {columns.map((c) => (
              <th key={c} scope="col">
                {c}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.length === 0 && (
            <tr>
              <td className="empty" colSpan={columns.length}>
                {empty}
              </td>
            </tr>
          )}
          {rows.map((row) => (
            <tr key={row.id} data-pieces={row.count}>
              <th scope="row">
                <button type="button" className="link" onClick={() => show({ category: row.id })}>
                  {row.name}
                </button>
              </th>
              <td>{row.count}</td>
              <td>{row.amount}</td>
              <td>{row.share}%</td>
            </tr>
          ))}
        </tbody>
      </table>
    </Panel>
  );
}

function Categories({ year, show }: { year: YearView; show: (where: Where) => void }) {
  const { costs, income } = categoriesOf(year);
  return (
    <>
      <CategoryTable title={T.categories} columns={W.categories.columns} rows={costs} empty={T.noCategories} show={show} />
      {income.length > 0 && <CategoryTable title={W.categories.income} columns={W.categories.incomeColumns} rows={income} show={show} />}
    </>
  );
}

/** What stands outside the two figures: nothing here is hidden from him. */
function Outside({ year, show }: { year: YearView; show: (where: Where) => void }) {
  const lines = outsideOf(year);
  const O = W.outside;
  return (
    <Panel title={O.title} note={O.note}>
      {lines.length === 0 ? (
        <p className="empty">{O.none}</p>
      ) : (
        <ul className="outside">
          {lines.map((line) => (
            <li key={line.key} data-pieces={line.pieces}>
              {line.where ? (
                <button type="button" className="link" onClick={() => show(line.where!)}>
                  {line.label}
                </button>
              ) : (
                <b>{line.label}</b>
              )}
              <span className="count">{[line.pieces ? O.payments(line.pieces) : '', line.amount].filter(Boolean).join(', ')}</span>
              <span className="note">{line.why}</span>
            </li>
          ))}
        </ul>
      )}
    </Panel>
  );
}

function UpdateLine({ update, go }: { update: string; go: Go }) {
  return (
    <li className="need">
      <button type="button" className="link update-line" onClick={() => go('settings')}>
        {update}
      </button>
    </li>
  );
}

type AttentionProps = {
  update?: string;
  left: number;
  waiting: number;
  missing: { main: Missing[]; side: Missing[] };
  names: (account: string) => string;
  year: YearView;
  go: Go;
  add: () => void;
  show: (where: Where) => void;
  /** A look has not answered, or files are being read: "nothing needs you" cannot be said. */
  unknown: boolean;
  files: Files;
};

function Attention({ update, left, waiting, missing, names, year, go, add, show, unknown, files }: AttentionProps) {
  const A = W.attention;
  const lines = useKept((k) => k.lines.length);
  // A file with no question of its own is not named twice: once Documents has answered, each file is
  // said in its own words, in the quiet lines below.
  // Before it has, once, however many files are open.
  const rest = missing.main.filter((m, i, all) => !(m.kind === 'document' && (waiting > 0 || files.ready || all.findIndex((x) => x.kind === 'document') !== i)));
  // The count of questions stands once, above; it is not said again here.
  const before = update ? [<UpdateLine key="update" update={update} go={go} />] : [];
  const after = [
    ...(waiting > 0
      ? [
          <li key="documents" className="need">
            <p className="need-what">{A.documents(waiting)}</p>
            <div className="buttons">
              <button type="button" className="button small" onClick={() => go('documents')}>
                {A.openDocuments}
              </button>
            </div>
          </li>,
        ]
      : []),
    ...rest.map((m) => <MissingLine key={JSON.stringify(m)} missing={m} names={names} year={year} go={go} add={add} show={show} />),
    // They close nothing: what HARVEST kept without reading, and what he left out.
    ...(files.unread > 0
      ? [
          <li key="unread" className="need quiet">
            <p className="need-what">{A.unread(files.unread)}</p>
          </li>,
        ]
      : []),
    ...(files.left > 0
      ? [
          <li key="left" className="need quiet">
            <p className="need-what">{A.left(files.left)}</p>
            <div className="buttons">
              <button type="button" className="button small" onClick={() => go('documents')}>
                {A.lookAtThem}
              </button>
            </div>
          </li>,
        ]
      : []),
  ];
  const nothing = before.length + after.length === 0 && lines === 0 && missing.side.length === 0;
  return (
    <Panel title={T.attention} heading={ATTENTION}>
      {before.length > 0 && <ul className="needs-list">{before}</ul>}
      <AlsoChanged />
      {after.length > 0 && <ul className="needs-list">{after}</ul>}
      {nothing && !unknown && <p className="empty">{left > 0 ? A.onlyQuestions : A.nothing}</p>}
      {missing.side.length > 0 && (
        <details className="side">
          <summary>{A.side}</summary>
          <ul className="needs-list">
            {missing.side.map((m) => (
              <MissingLine key={JSON.stringify(m)} missing={m} names={names} year={year} go={go} add={add} show={show} />
            ))}
          </ul>
        </details>
      )}
    </Panel>
  );
}

type LineProps = { missing: Missing; names: (account: string) => string; year: YearView; go: Go; add: () => void; show: (where: Where) => void };

/** One thing that is missing, with the buttons that settle it. */
function MissingLine({ missing, names, year, go, add, show }: LineProps) {
  const A = W.attention;
  const S = W.said;
  const keeper = useKeeper();
  const { busy, send } = useClick();
  // After each stored click the next line stands under the pointer: all buttons wait again.
  const stored = useStored();
  const form = `overview ${JSON.stringify(missing)}`;
  /** Every button of a line: a double click, or a click after the line has gone and the next has
      moved under the pointer, does nothing more. */
  const store = (label: string, run: () => void) => (
    <StoreButton key={label} of={`${form} ${label} ${stored}`} className="button small" disabled={busy} onClick={run}>
      {label}
    </StoreButton>
  );
  /** "No statement" for these days: after it the account is not asked about them again. */
  const none = (account: string, from: string, to: string | null, line: string, what?: string) =>
    void send({
      form,
      what: what ?? S.noStatement(names(account), periodText([from, to ?? from])),
      after: (undone) => {
        if (!undone) document.getElementById(ATTENTION)?.focus();
      },
      send: (on) => ipc.noStatement(account, from, to, on),
      line,
      effect: false,
      saved: async () => {
        const said = await ipc.answers();
        return Array.isArray(said) && said.some((s) => s.kind === 'no_statement' && s.account === account && s.from === from);
      },
    });

  let text = '';
  let buttons: ReactNode[] = [];
  let after: ReactNode = null;
  switch (missing.kind) {
    case 'days': {
      const period = periodText([missing.from, missing.to]);
      text = A.days(names(missing.account), period);
      buttons = [store(A.addStatement, add), store(A.none, () => none(missing.account, missing.from, missing.to, S.noStatementDone(names(missing.account), period)))];
      break;
    }
    case 'break':
      text = A.break(names(missing.account), isoDate(missing.from), isoDate(missing.to));
      buttons = [store(A.addStatement, add)];
      break;
    case 'list_ends': {
      const from = dayAfter(missing.day);
      const name = names(missing.account);
      const end = assumedUntil(year.year, missing.day);
      text = A.listEnds(name, isoDate(missing.day));
      // Days that have not happened are not answered for.
      const over = !year.open.some((r) => r.kind === 'not_over');
      buttons = [
        ...(over ? [store(A.notIn(year.year), () => none(missing.account, from, end, S.noStatementDone(name, periodText([from, end]))))] : []),
        store(A.newerList, add),
        store(A.closed, () => none(missing.account, from, null, S.closed(name, isoDate(from)), S.closedWhat(name, isoDate(from)))),
      ];
      after = <p className="note">{A.closedNote}</p>;
      break;
    }
    case 'whose':
      text = A.whose(names(missing.account));
      buttons = [
        store(A.answer, () => {
          // The accounts are the first row of the queue: open it, and show all of the queue.
          keeper.go({ row: { code: 'whose_account', first: '' }, filter: { [`row ${year.year}`]: 'whose_account ', show: '', find: '' } });
          go('review');
        }),
      ];
      break;
    case 'document':
      text = A.document;
      buttons = [store(A.openDocuments, () => go('documents'))];
      break;
    case 'place': {
      const kind = missing.place.kind as 'waiting' | 'not_final';
      text = A.place(W.outside[kind].label, missing.count, missing.sum, missing.account ? names(missing.account) : undefined);
      buttons = [store(A.show[kind], () => show({ place: kind, account: missing.account }))];
      break;
    }
    case 'not_over':
      text = A.notOver(year.year);
      break;
    case 'closed': {
      const name = names(missing.account);
      text = A.closedLater(name, isoDate(missing.from));
      const answer = missing.answer;
      if (answer)
        buttons = [
          store(A.takeBack, () =>
            void send({
              form,
              after: (undone) => {
                if (!undone) document.getElementById(ATTENTION)?.focus();
              },
              what: S.takeBack(name),
              send: (on) => ipc.takeBack([answer], on),
              line: S.takenBack(name),
              effect: false,
              saved: async () => {
                const said = await ipc.answers();
                return Array.isArray(said) && !said.some((s) => s.answer === answer);
              },
            }),
          ),
        ];
      break;
    }
  }
  return (
    <li className="need">
      <p className="need-what">{text}</p>
      {buttons.length > 0 && <div className="buttons">{buttons}</div>}
      {after}
      <Outcome form={form} />
    </li>
  );
}
