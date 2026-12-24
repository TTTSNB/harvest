// The words of Transactions that `messages.ts` does not have (W3 sections 6 and 10). The rest of
// the screen's words, the places, the steps and the notes, are `TEXT.transactions`.
export const WORDS = {
  reading: 'HARVEST is reading your payments.',
  tryAgain: 'Try again',
  searchGroup: 'Search the payments of this year',
  /** After "8 payments shown": what was searched for. */
  searched: (words: string) => ` for “${words}”`,
  nothingFound: (words: string) => `Nothing found for “${words}”.`,
  noName: 'No name on the statement',
  /** An account the records name only by its ending, or not at all. */
  account: (ending: string | null) => (ending ? `Account ${ending}` : 'Another account'),
  thatCategory: 'that category',
  someoneElse: 'someone else',
  panel: 'Payment details',
  notes: 'Notes',
  filedBy: 'Filed by',
  anyone: 'Anyone',
  allCategories: 'All categories',
  allAccounts: 'All accounts',
  ownOnly: 'Only for my own overview',
  by: {
    you: 'You',
    rule: 'Your rule',
    account: 'Your answer about the account',
    pair: 'Matched with another list',
    paper: 'The statement',
    learned: 'HARVEST, from history',
    nothing: 'Not filed',
  },
  rows: 'Payments',
};
