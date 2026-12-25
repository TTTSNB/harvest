// Words of the accounts and of the questions that belong with them (W3 sections 4.2 and 4.4) that
// `messages.ts` does not have.
const years = (all: (number | string)[]) => (all.length > 1 ? `${all.slice(0, -1).join(', ')} and ${all.at(-1)}` : `${all[0]}`);

export const ACCOUNT = {
  chooseOne: 'Choose what at least one account is used for.',
  /** Under each account, before he clicks: what the answer decides. `n`: its payments of this year;
      `others`: the years with papers, whose payments are not counted here. */
  reach: (name: string, n: number, year: number, others: number[]) => {
    const later = 'It also holds for papers you add later.';
    const base = `This decides about every payment on ${name} in every year`;
    const rest = others.length ? `, and all of them in ${years(others)}, which are not counted here` : '';
    if (n === 0) return `${base}. None of ${year} is on it${others.length ? `; the payments of ${years(others)} are not counted here` : ''}. ${later}`;
    return `${base}: ${n.toLocaleString('en-US')} in ${year}${rest}. ${later}`;
  },
  /** The app counted the payments of each year: "5 payments in 2025, 212 in 2024". */
  reachCounted: (name: string, perYear: { year: number; count: number }[]) => {
    const some = [...perYear].filter((p) => p.count > 0).sort((a, b) => b.year - a.year);
    const base = `This decides about every payment on ${name} in every year`;
    const later = 'It also holds for papers you add later.';
    if (!some.length) return `${base}. None is on it yet. ${later}`;
    const each = some.map((p, i) => `${p.count.toLocaleString('en-US')}${i === 0 ? (p.count === 1 ? ' payment' : ' payments') : ''} in ${p.year}`);
    return `${base}: ${each.join(', ')}. ${later}`;
  },
  reachUnknown: (name: string) => `This decides about every payment on ${name}, in every year.`,
  saying: 'You are saying:',
  reading: 'HARVEST is still reading your answers.',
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
  /** Said after a Save that stored nothing: the core keeps the name of someone else's account first. */
  nameMayStay: (names: string[]) => `Nothing was changed, except that HARVEST may keep the ${names.length > 1 ? 'names' : 'name'} ${years(names)}. It changes no figure.`,
  /** After a step that stopped when the old answer was already taken back. */
  nameKept: (names: string[]) => `HARVEST may keep the ${names.length > 1 ? 'names' : 'name'} ${years(names)}. It changes no figure.`,
  oldGone: (name: string) => `Your old answer about ${name} is taken back.`,
  takeBackWhat: (name: string) => `Take back your old answer about ${name}`,
  again: (name: string) => `Change what ${name} is used for`,
  // The rental and its tax return: each button says what is stored.
  ownNoLabel: 'It goes on my own tax return',
  ownYesLabel: 'The rental files its own tax return',
  notSure: 'Not sure yet',
  ownNoDoes: 'Money between you and the business stays money moved, as it is now. Nothing new is asked.',
  ownYesDoes: 'HARVEST then asks you about each payment between you and the business: was it pay or rent, or only moved?',
  notSureDoes: 'Nothing is stored. Until you answer, HARVEST lists money between you and the business apart and counts it nowhere.',
  ownNo: 'Saved: the rental goes on your own tax return.',
  ownYes: 'Saved: the rental files its own tax return.',
  ownWhat: (yes: boolean) => (yes ? 'Say the rental files its own tax return' : 'Say the rental goes on your own tax return'),
};
