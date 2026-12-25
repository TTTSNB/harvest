// The split of one payment (W3 section 4.3 and 7.2): the dialog of Needs review, with this payment in
// it. A check is split with its name, which the core may ask for.
import { Outcome, useClick, useForm } from '../../Click';
import { detail, type DetailView } from '../../detailIpc';
import * as ipc from '../../ipc';
import type { Shown, Split as Sent, YearView } from '../../ipc';
import { TEXT } from '../../messages';
import { useDraft } from '../review/draft';
import { Split } from '../review/Split';
import { SHOP } from '../review/words';
import type { Row } from '../transactions/rows';
import { DW } from './words';

export const splitKey = (charge: string) => ({ code: 'detail-split', first: charge });

type Props = { view: DetailView; row: Row; year: YearView | null; close: () => void };

export function Splitting({ view, row, year, close }: Props) {
  const key = splitKey(view.id);
  const form = `detail:${view.id}:split`;
  const { typed, chose, type, pick } = useDraft(key);
  const { busy, send } = useClick();
  const { asking, refused } = useForm(form);
  const charge: Shown = { id: view.id, date: view.date, amount: view.amount, account: view.account, text: view.text };
  const category = view.pieces.find((p) => p.place.kind === 'business')?.place.id ?? '';

  function save(split: Sent, reason: string) {
    const payee = (typed.payee ?? '').trim() || view.payee;
    void send({
      form,
      what: DW.splitWhat(row.shop),
      line: SHOP.splitSaved,
      // A split has at least two pieces.
      saved: async () => {
        const now = await detail(view.id);
        return !('code' in now) && now.pieces.length > 1;
      },
      keys: [key],
      then: close,
      send: (on) => ipc.split([view.id], split, reason, on, payee),
    });
  }

  return (
    <Split charges={[charge]} year={year} typed={typed} chose={chose} type={type} pick={pick} category={category} busy={busy} asking={!!asking} save={save} close={close}>
      {refused?.code === 'payee' && (
        <label className="field">
          <span>{TEXT.review.payeeField}</span>
          <input type="text" value={typed.payee ?? ''} onChange={(e) => type('payee', e.target.value)} />
        </label>
      )}
      <Outcome form={form} />
    </Split>
  );
}
