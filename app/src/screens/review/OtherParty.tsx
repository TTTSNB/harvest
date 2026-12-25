// What the core notes of a payment that may be to another company's or person's account (W3 section
// 4.2). It stands above the choices of a payment, in every pane that answers about payments. The core
// sends two shapes: sure, with no account; and "perhaps", with its code and the account an equal
// amount says. Its own words are used for the second.
import type { Shown, YearView } from '../../ipc';
import { codeText } from '../../messages';
import { accountName } from './order';
import { PAIRS } from './pairsWords';

export function OtherParty({ charges, year }: { charges: Shown[]; year: YearView | null }) {
  const found = new Map<string, { account?: string; perhaps: boolean; count: number }>();
  for (const charge of charges)
    for (const note of charge.notes ?? []) {
      if (note.kind !== 'other_party') continue;
      const perhaps = note.code === 'other_party_perhaps';
      const key = `${perhaps ? note.account : ''} ${perhaps}`;
      found.set(key, { account: note.account, perhaps, count: (found.get(key)?.count ?? 0) + 1 });
    }
  if (!found.size) return null;
  return (
    <ul className="other-party">
      {[...found.entries()].map(([key, { account, perhaps, count }]) => (
        <li key={key}>
          {perhaps ? codeText('other_party_perhaps', 'windows', { other: account ? accountName(year, account) : undefined }) : PAIRS.otherParty}
          {charges.length > 1 && ` (${PAIRS.ofThese(count, charges.length)})`}
        </li>
      ))}
    </ul>
  );
}
