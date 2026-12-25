// What the page "Export for accountant" says (W3-export section 9). The sentences of a refusal and
// of a step are in messages.ts (`EXPORT_WORDS`, `EXPORT_STEPS`); these are the rest. The page works
// out no figure: it places what the app gives.
import type { ExportCode, ExportFailed, ExportView, OpenLine, PaperCounts, SheetLine } from '../../exportIpc';
import { EXPORT_STEPS, EXPORT_WORDS } from '../../messages';
import type { ScreenId } from '../../shell/Rail';

type Lead = Extract<ScreenId, 'overview' | 'documents' | 'review' | 'transactions'>;

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

export const XW = {
  about: (year: number) => `Makes the ${year} workbook for your accountant and a packet of all your papers for you to keep. Check what is still open, then export.`,
  last: (day?: string, number?: number) => (day ? `Last export: ${day}.` : `Last export: number ${number}.`),
  button: (year: number) => `Export ${year} for accountant`,
  anyway: 'Export anyway',
  reading: 'HARVEST is putting the list together.',
  stillReading: (n: number) => `HARVEST is still reading ${plural(n, 'file', 'files')}. Export when it is done, or their payments will be missing.`,
  noPapers: (year: number) => `There is nothing of ${year} yet. Add your statements first.`,
  addDocuments: 'Add documents',
  noneSorted: (year: number) => `No payment of ${year} is sorted yet. The workbook would have no figures.`,
  startSorting: 'Start sorting',
  unsorted: (n: number) => `${plural(n, 'payment is', 'payments are')} not sorted. Your accountant will get a list of ${n === 1 ? 'it' : 'them'}, with day, shop and amount.`,
  onlySums: 'Send only their number and sum',
  starting: 'Getting ready.',
  exporting: 'Exporting',
  goOn: 'You can go on working. What you change now is not in this export.',
  stop: 'Stop',
  stopped: EXPORT_STEPS.stopped,
  ready: 'Your export is ready',
  forAccountant: 'For your accountant:',
  forYou: 'For you to keep:',
  holds: (notRead: number) =>
    `It holds everything, also ${notRead > 0 ? `${plural(notRead, 'file', 'files')} HARVEST has not read and ` : ''}your personal statements. Do not send it as it is.`,
  laterPacket: 'A packet made for sending comes with a later update.',
  takeOut: 'If your accountant asks for a paper, take that one out of the packet.',
  stays: 'Nothing has left this PC.',
  copiedBy: (service: string) => `This folder is copied to the internet by ${service}.`,
  stillOpen: (n: number) => (n === 1 ? '1 thing is still open. It is listed on the sheet Start here.' : `${n} things are still open. They are listed on the sheet Start here.`),
  missing: (names: string[]) => {
    const shown = names.length > 5 ? `${names.slice(0, 5).join(', ')} and ${names.length - 5} more` : names.join(', ');
    return `${plural(names.length, 'paper', 'papers')} could not be put in: ${shown}. HARVEST's ${names.length === 1 ? 'copy cannot' : 'copies cannot'} be opened.`;
  },
  openFolder: 'Open folder',
  openDocuments: 'Open Documents',
  done: 'Done',
  noteReady: (year: number) => `Your ${year} export is ready.`,
  show: 'Show',
  choose: 'Choose another folder',
  useAnyway: 'Use it anyway',
  syncedTitle: 'Use this folder?',
  tryAgain: 'Try again',
  workbook: '1. Workbook',
  workbookNote: 'The sheets of the workbook. Totals are formulas.',
  sheetColumns: ['Sheet', 'What it holds', 'Rows', 'Total'],
  holdsKind: { income: 'Income', cost: 'Costs', own: 'Kept apart' } satisfies Record<SheetLine['kind'], string>,
  papers: '2. Papers',
  papersNote: (mb: number) => `The packet comes to up to ${mb} MB.`,
  paperKinds: {
    statements: 'Statements',
    not_counted: 'Not counted',
    not_read: 'Not read by HARVEST',
    personal_only: 'Your personal statements',
    left_out: 'Left out',
  } satisfies Record<keyof PaperCounts, string>,
  open: 'Still open',
  canExport: 'You can export now. Your accountant will see this list on the first sheet.',
  nothingOpen: 'Nothing is open for the accounts HARVEST knows of.',
  options: 'Options',
  optionsNote: 'Where it is saved, and how.',
  saved: 'Saved on this PC',
  change: 'Change',
  layout: "In HARVEST's own layout. The layout of your earlier workbook comes with a later update.",
  unnamed: (n: number) =>
    `${plural(n, 'file', 'files')} from an export that was interrupted ${n === 1 ? 'is' : 'are'} in your export folder. HARVEST could not tell which export ${n === 1 ? 'it belongs' : 'they belong'} to, and has left ${n === 1 ? 'it' : 'them'} alone.`,
  since: 'Since your last export',
  earlier: 'Earlier exports',
  earlierItem: (number: number, day?: string) => (day ? `Export ${number}, ${day}` : `Export ${number}`),
  onlyATry: 'It was only a try',
};

/** The screen a line of "Still open" leads to. A line that is only a word has none. */
export const LEADS: Record<OpenLine['about'], Lead | null> = {
  unsorted: 'review',
  account: 'documents',
  documents: 'documents',
  year: 'overview',
  pending: 'transactions',
  nothing: null,
};

/** A sentence of `EXPORT_WORDS` with what it is about. `folder` is where the page says the files go. */
export function failure(failed: ExportFailed, year: number, folder: string, service = ''): string {
  const words: string = EXPORT_WORDS[failed.code as ExportCode] ?? EXPORT_WORDS.fault;
  // The app may refuse before it has worked out the size: the sentence then stands without it.
  const sentence = failed.code === 'export_full' && failed.mb === undefined ? words.replace(' The export needs about {mb} MB.', '') : words;
  return sentence.replace('{mb}', String(failed.mb)).replace('{folder}', failed.folder ?? folder).replace('{year}', String(year)).replace('{service}', service);
}

/** What the two figures of the look say, without a figure of his own: the packet's size in MB. */
export const megabytes = (bytes: number) => Math.max(1, Math.ceil(bytes / 1_048_576));

/** Whether the year has any paper at all. */
export const hasPapers = (view: ExportView) => Object.values(view.papers).some((n) => n > 0);
