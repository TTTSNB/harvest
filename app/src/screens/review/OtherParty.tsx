// "This may be the other party" (W3 section 4.2): the core notes that a payment may be to another
// company's or person's account, and which. It stands above the choices of a payment, in every pane
// that answers about payments, once for each account it says.
import type { Shown, YearView } from '../../ipc';
import { PAIRS } from './pairsWords';
import { accountName } from './order';

/** Only the notes of this kind; the page words what the core sent and works out nothing. */
export function OtherParty({ charges, year }: { charges: Shown[]; year: YearView | null }) {
  const found = new Map<string, { account?: string; perhaps: boolean; count: number }>();
  for (const charge of charges)
    for (const note of charge.notes ?? []) {
      if (note.kind !== 'other_party') continue;
      const perhaps = note.code === 'other_party_perhaps';
      const key = `${note.account ?? ''} ${perhaps}`;
      found.set(key, { account: note.account, perhaps, count: (found.get(key)?.count ?? 0) + 1 });
    }
  if (!found.size) return null;
  return (
    <ul className="other-party">
      {[...found.values()].map(({ account, perhaps, count }) => (
        <li key={`${account} ${perhaps}`}>
          {account ? PAIRS.otherPartyOf(accountName(year, account)) : PAIRS.otherParty}
          {charges.length > 1 && ` (${PAIRS.ofThese(count, charges.length)})`}.{perhaps && ` ${PAIRS.notSure}`}
        </li>
      ))}
    </ul>
  );
}
