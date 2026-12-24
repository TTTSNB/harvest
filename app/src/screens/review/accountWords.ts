// Words of the accounts and of the questions that belong with them (W3 sections 4.2 and 4.4) that
// `messages.ts` does not have.
const years = (all: number[]) => (all.length > 1 ? `${all.slice(0, -1).join(', ')} and ${all.at(-1)}` : `${all[0]}`);

export const ACCOUNT = {
  chooseOne: 'Choose what at least one account is used for.',
  /** Under each account, before he clicks: what the answer reaches. `n`: its payments of this year. */
  reach: (name: string, n: number, year: number, others: number[]) => {
    const also = others.length ? ` It also holds for ${years(others)}.` : '';
    if (n === 0) return `It holds for every year. No payment of ${year} is on ${name}.${also}`;
    return `This decides about every payment on ${name}: ${n.toLocaleString('en-US')} in ${year}.${also}`;
  },
  reachUnknown: (name: string) => `This decides about every payment on ${name}, in every year.`,
  what: (each: string) => `Your answers about ${each}`,
  changeName: 'Change the name',
  saveName: 'Save name',
  renamed: (name: string) => `Renamed: ${name}.`,
  renameWhat: (name: string) => `Change the name of an account to ${name}`,
  /** After a name: what became of what he said, as the note reads it back. */
  said: {
    business: (name: string) => `${name} only for the business`,
    personal: (name: string) => `${name} only personal`,
    both: (name: string) => `${name} both`,
    other: (name: string, whose: string) => `${name} someone else’s (${whose})`,
  },
  oldGone: (name: string) => `Your old answer about ${name} is taken back.`,
  takeBackWhat: (name: string) => `Take back your old answer about ${name}`,
  again: (name: string) => `Change what ${name} is used for`,
  // The rental and its tax return.
  ownNo: 'Saved: the rental is run in your own name.',
  ownYes: 'Saved: the rental has its own company and tax return.',
  ownWhat: (yes: boolean) => (yes ? 'Say the rental has its own company and tax return' : 'Say the rental is run in your own name'),
};
