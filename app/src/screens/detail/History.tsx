// What was done about this payment, as a diary (W3 section 7.3): what, when, what holds now, and what
// was taken back. Each answer of his that is in force has an Undo that takes back that answer alone.
import { dateOf, isoDate, moment, shownAmount } from '../../format';
import type { DetailView, Told1 } from '../../detailIpc';
import { TEXT } from '../../messages';
import { accountName, type Names } from '../transactions/rows';
import { filingSentence, otherText } from './filing';
import { DW } from './words';
import { pageOf } from './spots';
import { rowOf } from './Sheet';

/** What an answer of his says, as a sentence. */
export function describe(entry: Told1, names: Names): string {
  switch (entry.kind) {
    case 'filed':
      return filingSentence(entry.filed ?? { used: 'business' }, names);
    case 'amount':
      return entry.amount ? DW.amountTo(shownAmount(entry.amount).text) : TEXT.detail.answers.amount;
    case 'date':
      return entry.date ? DW.dayTo(isoDate(entry.date)) : TEXT.detail.answers.date;
    case 'same_money':
    case 'same_file_payment':
      return DW.same(otherText(entry.other));
    case 'not_same':
      return DW.notSame(otherText(entry.other));
    case 'paid_from':
      return DW.paidAnotherWay;
    default:
      return entry.kind satisfies never;
  }
}

type Props = {
  view: DetailView;
  names: Names;
  busy: boolean;
  onUndo: (entry: Told1) => void;
  onSettings: () => void;
};

/** A rule or an answer about the account holds: undoing it changes more than this payment. */
const BIGGER = ['always', 'route', 'account'];
/** HARVEST filed it: said in the diary, with nothing to undo. */
const OWN = ['learned', 'paper', 'pair'];

export function History({ view, names, busy, onUndo, onSettings }: Props) {
  const step = view.pieces[0]?.step ?? 'nothing';
  const decided = TEXT.detail.decided[step as keyof typeof TEXT.detail.decided];
  return (
    <section className="panel history">
      <div className="panel-head">
        <h2>{TEXT.detail.history}</h2>
      </div>
      <ul aria-label={TEXT.detail.history}>
        {view.history.map((entry) => {
          const what = describe(entry, names);
          const taken = entry.gone !== undefined;
          return (
            <li key={entry.answer}>
              <div className="what">
                <strong>{what}</strong>
                {entry.at !== undefined && <span className="note">{moment(entry.at)}</span>}
              </div>
              {entry.reason && <p className="note">{entry.reason}</p>}
              <div className="acts">
                {entry.holds && <span className="badge ok">{DW.countsNow}</span>}
                {taken && <span className="badge">{entry.gone != null ? TEXT.detail.takenBack(dateOf(entry.gone)) : DW.takenBack}</span>}
                {!taken && !entry.holds && <span className="badge">{DW.noLonger}</span>}
                {entry.holds && (
                  <button type="button" className="button small" aria-label={DW.undoOf(what)} disabled={busy} onClick={() => onUndo(entry)}>
                    {TEXT.click.undo}
                  </button>
                )}
              </div>
            </li>
          );
        })}
        {OWN.includes(step) && decided && (
          <li>
            <div className="what">
              <strong>{typeof decided === 'function' ? decided(accountName(names, view.pieces[0]?.partner?.account)) : decided}</strong>
            </div>
          </li>
        )}
        {BIGGER.includes(step) && typeof decided === 'string' && (
          <li>
            <div className="what">
              <strong>{decided}</strong>
            </div>
            <div className="acts">
              <button type="button" className="button small" onClick={onSettings}>
                {TEXT.detail.openSettings}
              </button>
            </div>
          </li>
        )}
        {view.files.map((file) => {
          const page = pageOf(file.whole) ?? pageOf(file.amount_at);
          const row = rowOf(file);
          const where = row !== null ? DW.row(row) : page !== null ? DW.page(page) : '';
          return (
            <li key={file.document}>
              <div className="what">
                <span>{DW.readFrom(file.name, where, file.read !== undefined ? dateOf(file.read) : undefined)}</span>
              </div>
            </li>
          );
        })}
      </ul>
    </section>
  );
}
