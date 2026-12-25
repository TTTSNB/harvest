// Words of the page "Your past workbooks". He reads "workbook", "year", "category", "payment",
// "shop" and "card"; no amount of a workbook is ever said.
import { joined } from './ask';

const many = (n: number, one: string, more = `${one}s`) => `${n.toLocaleString('en-US')} ${n === 1 ? one : more}`;

export const WB = {
  title: 'Your past workbooks',
  lead: 'HARVEST has read the workbooks you kept your books in. Nothing is stored until you press a button, and every answer can be changed afterwards.',
  back: (screen: string) => `Back to ${screen}`,
  look: 'Look at your workbooks',
  toldBooks: 'Which year each of your past workbooks is, what their headings mean, and what to do with costs on a personal card.',
  reading: (n: number) => `HARVEST is still reading ${n === 1 ? '1 of your workbooks' : `${n} of your workbooks`}. You can start with these.`,
  newLines: 'There is more to ask than when you started.',
  showThem: 'Show it',
  change: 'Change',
  fold: 'Fold',
  /** The row of Needs review, and what its pane says is waiting. */
  row: 'Your past workbooks',
  waiting: (books: number, headings: number, again: boolean) => {
    const parts = [
      books > 0 ? `which year ${books === 1 ? 'a workbook is' : `${books} workbooks are`} of` : '',
      headings > 0 ? `what ${headings === 1 ? 'a heading in them means' : `${headings} headings in them mean`} today` : '',
      again ? 'what to do with payments that they list as costs on a card you called only personal' : '',
    ].filter(Boolean);
    return `HARVEST has read your past workbooks and would like to know ${joined(parts)}.`;
  },

  nothing: 'Nothing is waiting for your answer.',
  nothingYet: 'Nothing is waiting for your answer so far.',
  noBooks: 'No past workbook has been added yet. When you add one in Documents, HARVEST asks here what it needs to know.',
  openDocuments: 'Open Documents',
  learned: (books: number, rows: number, years: number[]) =>
    `HARVEST has learned from ${many(books, 'workbook')}: ${many(rows, 'row')}${years.length ? ` of ${joined(years)}` : ''}.`,

  // Part one
  yearTitle: 'Which year is it?',
  yearWhy: 'Each workbook is of one year. HARVEST suggests a year where it can: please look it over.',
  year: 'Year',
  chooseYear: 'Choose a year',
  fromName: 'Suggested from its name.',
  fromDates: 'Suggested from the dates in it.',
  rows: (n: number) => many(n, 'row'),
  sheetsNotUsed: (n: number) => `${many(n, 'sheet')} not used`,
  notMine: 'This is not mine',
  notMineOf: (name: string) => `${name} is not a workbook of mine`,
  yearOf: (name: string) => `Year of ${name}`,
  twoNote: (year: number) => `Two workbooks have ${year}. HARVEST will ask which is the last one.`,
  twoAsk: (year: number) => `You have two workbooks for ${year}. Which is the last one?`,
  lastOf: (year: number) => `The last workbook of ${year}`,
  added: (day: string) => `Added ${day}`,
  onlyIn: (n: number) => `${many(n, 'row')} only this one has`,
  doneYears: (n: number, years: number[], not: number) => `${many(n, 'workbook')}${years.length ? `, of ${joined(years)}` : ''}${not ? `; ${not} not yours` : ''}.`,
  storedYears: (n: number) => `Saved: the year of ${many(n, 'workbook')}.`,
  storeYearsWhat: (n: number) => `Save the year of ${many(n, 'workbook')}`,
  storeYears: (n: number, all: number) => (n === all ? `Save ${n} ${n === 1 ? 'year' : 'years'}` : `Save ${n} of ${all} ${all === 1 ? 'year' : 'years'}`),
  needYear: 'A workbook without a year is not stored until you choose one.',

  // Part two
  headTitle: 'Your categories',
  headWhy: 'Your workbooks have a heading over each column of costs. Say what each one means today, so that HARVEST can use how you filed then. Where it can guess, the answer is filled in and marked.',
  means: 'Today this is',
  headingColumn: 'Heading',
  pleaseChoose: 'Please choose',
  suggests: 'HARVEST suggests',
  answered: (n: number) => `${n} answered`,
  answeredAre: 'Your answers',
  meansOf: (name: string) => `${name}, today this is`,
  choose: 'Choose…',
  later: 'Leave for now',
  newCategory: (name: string) => `A new category: ${name}`,
  noCost: 'No cost of the business',
  another: 'Another category',
  proposed: 'Suggested',
  years: (years: number[]) => `Years: ${joined(years)}`,
  payments: (n: number) => many(n, 'payment'),
  shops: (shops: string[]) => `Often at ${joined(shops)}`,
  together: (names: string[]) => `Becomes one category with ${joined(names.map((n) => `“${n}”`))}.`,
  storeHeadings: (n: number, all: number) =>
    n === all ? `Save ${n} ${n === 1 ? 'category' : 'categories'}` : `Save ${n} of ${all} ${all === 1 ? 'category' : 'categories'}`,
  storeHeadingsWhat: (n: number) => `Save what ${many(n, 'heading')} ${n === 1 ? 'means' : 'mean'}`,
  storedHeadings: (n: number) => `Saved: what ${many(n, 'heading')} ${n === 1 ? 'means' : 'mean'}.`,
  needMeaning: 'A heading without an answer is not stored until you choose one.',

  // Part three
  cardTitle: 'Costs on a personal card',
  cardWhy: 'You said a card is only personal. Your workbooks list some of its payments as costs.',
  seeYear: (year: number) => `See what changes in ${year}`,
  working: (year: number) => `Working out what changes in ${year}…`,
  gone: (year: number) => `Nothing is asked about ${year} any more.`,
  put: 'Put them under “To sort”',
  personal: 'They are personal',
  noChange: (year: number) => `No figure of ${year} changes.`,
  putWhat: (n: number, year: number) => `Put ${many(n, 'payment')} of ${year} under “To sort”`,
  personalWhat: (n: number, year: number) => `Say ${many(n, 'payment')} of ${year} ${n === 1 ? 'is' : 'are'} personal`,
  putLine: (n: number, year: number) => `${many(n, 'payment')} of ${year} ${n === 1 ? 'is' : 'are'} now under “To sort”.`,
  personalLine: (n: number, year: number) =>
    `${many(n, 'payment')} of ${year} ${n === 1 ? 'is' : 'are'} personal. HARVEST will not ask about ${n === 1 ? 'it' : 'them'} again.`,
};
