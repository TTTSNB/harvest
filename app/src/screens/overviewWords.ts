// Words of Overview that `messages.ts` does not have (W3 section 8.1). Money and days come printed.
const many = (n: number, one: string, more = `${one}s`) => `${n.toLocaleString('en-US')} ${n === 1 ? one : more}`;

export const WORDS = {
  here: 'Where you stand',
  welcome: {
    title: 'Welcome to HARVEST',
    text: 'HARVEST reads your bank and card statements, asks you what it cannot tell by itself, and gets your year ready for your accountant. You can stop at any time: everything you answer is saved at once. Begin by adding your statements.',
  },
  addDocuments: 'Add documents',
  failed: 'HARVEST cannot show this right now.',
  tryAgain: 'Try again',
  next: 'Next: sort your payments.',
  nothingToSort: 'Nothing to sort yet',
  done: (year: number) => `Everything of ${year} is sorted. All its statements are here.`,
  /** Sorted, and what is still to check about the statements is not known or is open. */
  doneOnly: (year: number) => `Everything of ${year} is sorted.`,
  doneChecks: (year: number, n: number) => `Everything of ${year} is sorted. ${n === 1 ? 'One thing is' : `${n} things are`} left to check below.`,
  notOverOnly: (year: number) => `No question is left. ${year} is not over yet: come back when its last statements are here.`,
  readingQuestions: 'HARVEST is reading your questions.',
  /** Files are being read: this screen is not the list. */
  reading: (n: number) => (n > 0 ? `HARVEST is still reading ${many(n, 'file')}. This screen fills in as they are read.` : 'HARVEST is still reading your files. This screen fills in as they are read.'),
  welcomeReading: (n: number) => (n > 0 ? `HARVEST is reading your ${many(n, 'file')}. This screen fills in when they are read.` : 'HARVEST is reading your files. This screen fills in when they are read.'),
  openDocuments: 'Open Documents',
  noQuestion: (year: number) => `No question is left. What ${year} still waits for is under Needs your attention.`,
  /** `lacks`: the statements by account and month, said plainly. */
  missingMonths: (lacks: { account: string; months: string[] }[], year: number) =>
    `Missing: ${lacks.map((l) => `${l.account}: ${l.months.join(', ')}`).join('; ')}. ${year} is not complete without them.`,
  missingSome: (year: number) => `Some statements are still missing. ${year} is not complete without them.`,

  steps: {
    done: 'Done',
    progress: 'In progress',
    notStarted: 'Not started',
    enough: 'Enough',
    later: 'Later',
    comesLater: 'Comes with a later update',
    monthsHere: (here: number, of: number) => `${here} of ${of} months here`,
    noStatements: 'No statements yet',
    sorted: (share: number) => `${share}% of the money is sorted`,
    noMoney: 'No money to sort yet',
    allSorted: 'Everything is sorted',
    noQuestion: 'No question is left',
    exported: (day: string) => `Last export: ${day}.`,
  },

  figures: {
    income: { title: 'Income received', note: 'Filed as income.' },
    expenses: { title: 'Business expenses filed', note: 'Filed as a cost, refunds taken off.' },
    open: { title: 'Not sorted yet', none: 'Nothing is open', note: (count: number) => `${many(count, 'payment')}. In no total.` },
    reviewed: { title: 'Reviewed so far', note: 'Share of the money that has been sorted.' },
    out: (amount: string) => `${amount} out`,
    into: (amount: string) => `${amount} in`,
    both: (out: string, into: string) => `${out} out, ${into} in`,
  },

  coverage: {
    legend: [
      ['✓', 'Received and adds up to its printed totals'],
      ['Part', 'only some days of the month'],
      ['Missing', 'expected, not received'],
      ['Later', 'not due yet'],
      ['None', 'you confirmed there is no statement'],
    ] as const,
    mark: { part: 'Part', gap: 'Missing', later: 'Later', none: 'None' },
    received: 'Received and adds up to its printed totals',
    notNeeded: 'not needed',
  },

  categories: {
    columns: ['Category', 'Payments', 'Amount filed', 'Share of filed expenses'],
    income: 'Income by category',
    incomeColumns: ['Category', 'Payments', 'Amount received', 'Share of income'],
  },

  outside: {
    title: 'Not in these totals',
    note: 'Payments HARVEST holds out of the two figures above, and why.',
    none: 'Nothing stands outside the totals.',
    payments: (n: number) => many(n, 'payment'),
    own: { label: 'In your own categories, not counted', why: 'These are in categories you made only for your own overview.' },
    personal: { label: 'Personal', why: 'You said these are personal, so they are in no business total.' },
    set_aside: { label: 'Not counted again', why: 'You said these are counted somewhere else.' },
    moved: { label: 'Moved between accounts', why: 'Money that moved between your own accounts. It was not spent.' },
    not_final: { label: 'Not final yet', why: 'The bank had not finished these payments. They count when a statement shows them.' },
    waiting: { label: 'Waiting for a statement', why: 'These count when the statement that shows them is here.' },
    review: { label: 'Needs an answer', why: 'HARVEST asks you about these in Needs review.' },
    twin: { label: 'Counted on another list', why: 'The same payment is on two lists. It counts once, on the other one.' },
    other_books: { label: 'Another company’s', why: 'These are on an account you said belongs to someone else.' },
    you_and_business: { label: 'Between you and the business', why: 'Money between you and the business. HARVEST counts it nowhere.' },
    on_the_way: { label: 'On the way at the end of the year', why: 'Money that had left but not yet arrived at the end of the year.' },
  },

  attention: {
    review: 'Open Needs review',
    nothing: 'Nothing needs your attention.',
    onlyQuestions: 'Your questions are above.',
    documents: (n: number) => `${many(n, 'thing')} ${n === 1 ? 'waits' : 'wait'} for you in Documents.`,
    openDocuments: 'Open Documents',
    days: (account: string, period: string) => `${account}: no statement for ${period}.`,
    break: (account: string, from: string, to: string) => `${account}: the balance does not carry over between ${from} and ${to}. A statement may be missing.`,
    addStatement: 'Add the statement',
    none: 'There is none',
    listEnds: (account: string, day: string) => `The payments of ${account} end on ${day}. Was the account used after that day?`,
    notIn: (year: number) => `No, not in ${year}`,
    newerList: 'Yes: add newer statements',
    closed: 'No, the account was closed',
    closedNote: 'If the account was closed, HARVEST then asks for no statement after that day, in later years too.',
    whose: (account: string) => `HARVEST does not know what ${account} is used for.`,
    answer: 'Answer',
    document: 'A file has not been read yet, or could not be.',
    place: (label: string, count: number, amount: string, account?: string) => `${label}${account ? ` of ${account}` : ''}: ${many(count, 'payment')}, ${amount}`,
    show: { waiting: 'Show the waiting payments', not_final: 'Show the payments not final yet' },
    closedLater: (account: string, day: string) => `You said ${account} was closed on ${day}, but a statement shows later days.`,
    takeBack: 'Take back that answer',
    notOver: (year: number) => `${year} is not over yet.`,
    side: 'Not needed for the business',
  },
  /** The note after a click, and the question for another year. */
  said: {
    noStatement: (account: string, period: string) => `Say there is no statement of ${account} for ${period}`,
    noStatementDone: (account: string, period: string) => `${account} has no statement for ${period}.`,
    closed: (account: string, day: string) => `${account} counts as closed from ${day}. HARVEST will not ask for its statements after that day.`,
    closedWhat: (account: string, day: string) => `Count ${account} as closed from ${day}`,
    takeBack: (account: string) => `Take back what you said about ${account}`,
    takenBack: (account: string) => `What you said about ${account} is taken back.`,
  },
};
