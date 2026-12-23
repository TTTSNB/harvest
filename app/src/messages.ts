// All wording. Written for Windows; `say` turns it into the Mac's.
import type { Day } from './clock';
import type { Code, System } from './ipc';

export const CODES: Record<Code, string> = {
  missing: 'Windows no longer has the key to these records. Your recovery sheet will open them.',
  mismatch: 'The key stored in Windows does not fit these records. Your recovery sheet will open them.',
  unavailable: 'Windows did not give HARVEST its key. Try again first. If that does not help, your recovery sheet will open the records.',
  busy: 'HARVEST is already open, perhaps under another sign-in. Close it there, then try again. Nothing has been deleted.',
  newer: 'These records were saved by a newer HARVEST. Install the newest version to open them. Nothing has been deleted.',
  damaged: 'The records file is damaged, so HARVEST has left it as it is. If you have a backup, it and your recovery sheet can still open your records. Nothing has been deleted.',
  no_key_possible: 'These records cannot be opened on this PC. If you have a backup, it and your recovery sheet can still open them. Nothing has been deleted.',
  io: 'HARVEST could not read or write its records. Check that the disk is not full, then try again. Nothing has been deleted.',
  sheet_wrong: 'That does not match. Compare your paper with the words on the screen.',
  code_count: 'The code is eight words, letters only. Look for a missing or extra word, or a number inside a word.',
  code_word: 'Word {at} is not one HARVEST uses. Check its spelling.',
  code_checksum: 'One of the words is not right. Check each one against your sheet.',
  wrong_code: 'This sheet does not open these records. Check that its number is {sheet}. If it is, the file may be damaged: try a backup if you have one.',
  store_unavailable: 'Windows could not save the key. Try again. Your sheet is still good.',
  wrong_state: 'This step is already done.',
  sheet_damaged: 'Your recovery sheet can no longer open these records. They still open normally on this PC. Do not reset Windows or remove your Windows account.',
  key_not_saved: 'HARVEST will ask for the sheet next time.',
  records_gone: 'HARVEST cannot find its records file, but your stored documents are here. Restore the records from a backup. Nothing has been deleted.',
  restored_live: 'Your records were still here and are open again, with everything in them.',
  restored_missing: 'Your records are back. Some documents were not in the backup.',
  records_fault: 'Your records are back, but one check failed. Please tell the person who looks after HARVEST.',
  restored_unread: 'Some documents could not be read just now. Restoring again may bring them back.',
};

export function say(text: string, system: System): string {
  return system === 'macos' ? text.replaceAll('Windows', 'macOS').replaceAll('this PC', 'this Mac') : text;
}

export function codeText(code: Code, system: System, values: { at?: number; sheet?: string } = {}): string {
  return say(CODES[code], system).replace('{at}', String(values.at ?? '')).replace('{sheet}', values.sheet ?? '');
}

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
export const longDate = (d: Day) => `${MONTHS[d.month - 1]} ${d.day}, ${d.year}`;

export type Season = 'spring' | 'summer' | 'autumn' | 'winter';
const SEASON_NAMES: Record<Season, string> = { spring: 'Spring', summer: 'Summer', autumn: 'Autumn', winter: 'Winter' };

export const TEXT = {
  product: 'HARVEST',
  notReady: 'This screen is not ready yet.',
  tryAgain: 'Try again',
  art: (season: Season) => `${SEASON_NAMES[season]}, from The Seasons by Alphonse Mucha, 1896`,
  caption: (season: Season) => `${SEASON_NAMES[season]}. Alphonse Mucha, 1896`,
  bar: {
    year: 'Tax year',
    search: 'Search all records',
    placeholder: 'Search merchant, amount or file name',
    add: 'Add documents',
  },
  rail: { label: 'Main', records: 'RECORDS', yearEnd: 'YEAR END', application: 'APPLICATION' },
  screens: {
    overview: 'Overview',
    documents: 'Documents',
    review: 'Needs review',
    transactions: 'Transactions',
    taxForms: 'Tax forms',
    reports: 'Reports',
    export: 'Export for accountant',
    settings: 'Settings',
  },
  status: {
    encrypted: 'Records encrypted on this PC',
    inbox: 'Inbox folder: not set up',
    backup: 'Last backup: none yet',
    version: (v: string) => `Version ${v}`,
    updates: 'Updates: off',
  },
  setup: {
    bar: 'First-time setup',
    steps: 'Setup steps',
    heading: 'SETUP',
    step: 'Recovery sheet',
    current: 'Current',
    where: 'Everything is read and stored on this PC. Records are encrypted and open with your Windows sign-in.',
    title: 'Print your recovery sheet',
    text: 'If this PC breaks, a backup plus this sheet opens your records on a new one. Print it and keep it away from the PC. Nobody can replace it for you.',
    made: (date: string) => `Recovery sheet for HARVEST, made ${date}`,
    number: (sheet: string) => `Sheet number ${sheet}`,
    only: 'Only this sheet will work. Destroy any earlier one. Do not save it as a file on this PC.',
    keep: 'Keep this sheet away from the PC. HARVEST asks for these eight words if this PC can no longer open your records.',
    print: 'Print recovery sheet',
    continue: 'Continue',
    typeAll: 'Type all eight words from your paper',
    typePair: (pair: number) => `To confirm you have the printed sheet, type the ${['first', 'second', 'third', 'fourth'][pair - 1]} pair`,
    again: 'Show the words again',
    finish: 'Finish and open Overview',
  },
  recover: {
    title: 'Open your records',
    look: (sheet: string) => `Look for sheet number ${sheet}.`,
    field: 'Type the eight words from your sheet',
    open: 'Open my records',
  },
  problem: { title: 'HARVEST could not open' },
  overview: {
    title: (year: number) => `Overview, tax year ${year}`,
    about: (year: number) => `Where the ${year} records stand: documents received, transactions filed, and what still needs you before export.`,
    process: 'Year-end process',
    notStarted: 'Not started',
    steps: [
      { title: 'Add documents', now: 'No documents yet', note: 'Statements, receipts and tax forms', open: 'Open Documents', to: 'documents' },
      { title: 'Review transactions', now: 'No transactions yet', note: 'Charges that wait for your answer', open: 'Open Needs review', to: 'review' },
      { title: 'Confirm tax forms', now: 'No tax forms yet', note: 'Each box, checked against the page', open: 'Open Tax forms', to: 'taxForms' },
      { title: 'Export for accountant', now: 'No export made', note: 'Workbook and document packet', open: 'Open Export', to: 'export' },
    ] as const,
    totals: 'Totals to date',
    nothing: 'Nothing yet',
    figures: [
      { title: 'Income received', note: 'Deposits found on your statements.' },
      { title: 'Business expenses filed', note: 'Excludes personal spending and transfers.' },
      { title: 'Not yet filed', note: 'Not counted in any total.' },
      { title: 'Reviewed so far', note: "Share of the year's expense amount that is filed." },
    ],
    coverage: 'Statement coverage',
    coverageNote: (year: number) => `Tax year ${year}`,
    account: 'Account',
    quarters: [
      { season: 'winter', months: 'Jan to Mar' },
      { season: 'spring', months: 'Apr to Jun' },
      { season: 'summer', months: 'Jul to Sep' },
      { season: 'autumn', months: 'Oct to Dec' },
    ] as const,
    months: MONTHS,
    noAccounts: 'No accounts yet',
    legend: [
      ['✓', 'Received and adds up to its printed totals'],
      ['Missing', 'expected, not received'],
      ['Error', 'does not add up, nothing counted'],
      ['None', 'you confirmed there is no statement'],
    ] as const,
    categories: 'Expenses by category',
    categoriesNote: 'Filed transactions only. Business share of split bills.',
    categoryColumns: ['Category', 'Transactions', 'Amount filed', 'Share of filed expenses'],
    noCategories: 'No expenses filed yet',
    attention: 'Needs your attention',
    noAttention: 'Nothing needs your attention yet.',
    forms: 'Tax forms and schedules',
    formColumns: ['Form or schedule', 'From', 'Status', 'Detail'],
    noForms: 'No tax forms yet',
  },
};
