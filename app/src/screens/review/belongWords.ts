// Words of the questions about payments that belong together (W3 section 4.2) that `messages.ts`
// does not have. Nothing here sounds as if a payment were lost: a pair that is the same payment is
// counted once, one that is not stays as two.
const names = (all: string[]) => (all.length > 1 ? `${all.slice(0, -1).join(', ')} and ${all.at(-1)}` : (all[0] ?? ''));

export const BELONG = {
  chooseSource: 'Choose one of the accounts, or None of these.',
  whichOfYours: 'Which of yours is that?',
  sourceWhat: (app: string, account: string) => `Say that payments of ${app} were paid from ${account}`,
  noSourceWhat: (app: string) => `Say that payments of ${app} were paid from none of these`,
  paidFrom: (app: string, account: string) => `Saved: payments of ${app} were paid from ${account}.`,
  paidFromNone: (app: string) => `Saved: payments of ${app} were paid from none of these.`,
  none: 'None of these',
  sourceSaying: (app: string, account: string) => `Payments of ${app} were paid from ${account}`,
  sourceSayingNone: (app: string) => `Payments of ${app} were paid from none of the accounts above`,
  sourceDecides: (app: string) => `This decides about every payment of ${app}, in every year.`,

  // The same payment on two papers.
  seeAll: (n: number) => `See all ${n} pairs`,
  pairLine: (left: string, right: string) => `${left} and ${right}`,
  pairHead: (shop: string, day: string, amount: string) => `${[shop, day, amount].filter(Boolean).join(', ')}, on two lists`,
  onlyPair: 'If you say yes, only this pair is matched.',
  yesWhat: 'Say that these two rows are the same payment',
  noWhat: 'Say that these two rows are different payments',
  noneWhat: (n: number) => `Say that none of these ${n} pairs is the same payment`,
  yes: 'Saved: these two are the same payment. HARVEST counts it once.',
  no: 'Saved: these are two different payments. Both stay in your records.',
  noneSaid: 'Saved: none of these pairs is the same payment. All of them stay in your records.',

  // Money between his accounts.
  routeOn: (account: string, text: string) => `On ${account}, some payments are named “${text}”.`,
  noAccount: 'Tick at least one account.',
  rule: (from: string, text: string, account: string, to: string[]) =>
    `Yes, always makes a rule from ${from}: payments named “${text}” on ${account} are filed as money moved to ${names(to)}, and later ones too. Earlier years stay as they are. No leaves them as they are.`,
  alwaysWhat: (text: string, to: string[]) => `Always file payments named “${text}” as moved to ${names(to)}`,
  noRouteWhat: (to: string[]) => `Say that these payments are not payments to ${names(to)}`,
  always: (from: string, text: string, account: string, to: string[]) =>
    `Saved: payments named “${text}” on ${account} are always filed as moved to ${names(to)}, from ${from}.`,
  notTo: (to: string[]) => `Saved: these payments are not payments to ${names(to)}.`,
};
