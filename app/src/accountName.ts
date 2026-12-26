// The name of an account wherever a person reads it (a sentence, a table, a button): one function, so
// that no screen words it its own way. What he has called it comes first, then what kind of paper it
// is, in the words the Export screen uses ("Card", "Bank account", "Payment app"), then its ending.
import { TEXT } from './messages';

export type AccountOf = { id: string; name?: string | null; ending?: string | null; layout?: string | null };

/** For an account the year does not list, or one that has nothing to tell it by. */
export const UNNAMED = 'Unnamed account';

/** The name of one account, before two of one name are told apart. */
export function nameOf(a: Omit<AccountOf, 'id'>): string {
  const kind = a.layout ? TEXT.documents.accountKinds[a.layout] : undefined;
  const first = a.name || kind;
  // A name that already ends with the ending is not given it twice.
  if (first) return a.ending && !first.endsWith(a.ending) ? `${first} ${a.ending}` : first;
  return a.ending ? TEXT.click.accountEnding(a.ending) : UNNAMED;
}

/** The names of all the accounts of a year, by id. Two with the same name are told apart by their
    number in the list: "Payment app (1)" and "Payment app (2)". */
export function accountNames(accounts: readonly AccountOf[] | null | undefined): Map<string, string> {
  const named = (accounts ?? []).map((a) => [a.id, nameOf(a)] as const);
  const twice = new Set(named.map(([, n]) => n).filter((n, i, all) => all.indexOf(n) !== i));
  const next = new Map<string, number>();
  return new Map(
    named.map(([id, name]) => {
      if (!twice.has(name)) return [id, name];
      const n = (next.get(name) ?? 0) + 1;
      next.set(name, n);
      return [id, `${name} (${n})`];
    }),
  );
}

/** The name of the account `id` among `accounts`. */
export const accountNamed = (accounts: readonly AccountOf[] | null | undefined, id: string | undefined): string => (id && accountNames(accounts).get(id)) || UNNAMED;
