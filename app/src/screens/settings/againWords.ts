// The words of "Start over" (W3-help section 6). He reads "payment", "file" and "answers"; the dialog says how many of
// each in his own numbers, so that what goes and what stays is not a guess.
import type { AgainLook, Code, System } from '../../ipc';
import { CODES, codeText } from '../../messages';

const n = (count: number, one: string, more = `${one}s`) => `${count.toLocaleString('en-US')} ${count === 1 ? one : more}`;
const joined = (all: string[]) => (all.length > 2 ? `${all.slice(0, -1).join(', ')}, and ${all.at(-1)}` : all.join(' and '));

/** What a start over clears, as a list; what he never answered is left out. The last item is what no number counts. */
export function clears(look: AgainLook): string {
  const parts = [
    look.sorted > 0 && n(look.sorted, 'payment you sorted yourself', 'payments you sorted yourself'),
    look.rules > 0 && n(look.rules, 'rule'),
    look.categories > 0 && n(look.categories, 'category', 'categories'),
    look.accounts > 0 && `what you said about ${n(look.accounts, 'account')}`,
    look.other > 0 && 'your other answers',
  ].filter((part): part is string => part !== false);
  return joined(parts);
}

/** Whether only what no number counts is there: the list then cannot name anything. */
export const onlyOther = (look: AgainLook) => look.other > 0 && look.sorted + look.rules + look.categories + look.accounts === 0;

export const AGAIN = {
  title: 'Start over',
  block: 'Clear all your answers and begin again. Your files stay, and HARVEST reads them again.',
  start: 'Start over',
  nothing: 'You have not answered anything yet, so there is nothing to clear.',
  noPlace: 'HARVEST makes a backup first. Choose a place for backups, then come back here.',
  choosePlace: 'Choose a place',
  before: 'Your records from before are kept on this PC:',
  asOf: (when: string) => `As they were on ${when}`,
  goBack: 'Go back to these',
  goBackTo: (when: string) => `Go back to the records of ${when}`,
  reading: 'HARVEST is reading this.',
  tryAgain: 'Try again',

  startDialog: {
    title: 'Start over?',
    clears: 'This clears',
    clearsAfter: (list: string) => `all your answers: ${list}. HARVEST will ask you again.`,
    clearsNothing: 'all your answers. HARVEST will ask you again.',
    clearsOther: 'all your answers: the ones that are not counted here, such as how you answered about your company, a changed amount, shops you joined, or a file you took out. HARVEST will ask you again.',
    stays: 'This stays:',
    staysAfter: (files: number) => `your ${n(files, 'stored file')}, your folders and backups, your recovery sheet, and how sure HARVEST must be before it files by itself. Files in Google Drive are not touched.`,
    backup: 'HARVEST makes a backup first. You can go back later in Settings. A copy of your records stays on this PC, so this does not delete them.',
    takenOut: (count: number) => `${n(count, 'file')} you had taken out will be read and counted again.`,
    exported: (years: number[]) => `Your accountant may have your ${years.length === 1 ? 'workbook' : 'workbooks'} of ${joined(years.map(String))}. A new one will show other figures until everything is sorted again.`,
    missing: (count: number) =>
      count === 1
        ? '1 stored file is missing. Its payments will be gone until you add that file again.'
        : `${count.toLocaleString('en-US')} stored files are missing. Their payments will be gone until you add those files again.`,
    word: 'To go on, type CLEAR.',
    wordLabel: 'The word CLEAR',
    go: 'Make a backup and start over',
  },
  backDialog: {
    title: 'Go back to these records?',
    text: (when: string) =>
      `HARVEST opens your records as they were on ${when}. Files you added since then stay. The answers you gave since then will not be in them; they are kept as a set of their own. Half-typed answers are not kept.`,
    go: 'Make a backup and go back',
  },
  cancel: 'Cancel',
  making: 'Making a backup.',
  closingTitle: 'HARVEST is closing',
  closing: 'HARVEST now closes and opens again by itself. If it is not back after two minutes, open it yourself.',
  waitingTitle: 'Putting your records in order',
  waiting: 'HARVEST is putting your records in order. This takes about a minute. Please leave it open.',
  lookFailed: 'HARVEST could not read your records just now.',
};

const NOTHING_CHANGED = 'Nothing has changed.';
/** Why nothing happened, in his words. A code of the backup says its own words first. */
export function failure(code: string, system: System): { text: string } {
  const known = (c: string): c is Code => c in CODES;
  switch (code) {
    case 'backup_place_missing':
    case 'backup_full':
    case 'backup_failed':
    case 'backup_no_sheet':
      return { text: `${codeText(code, system)} ${NOTHING_CHANGED}` };
    case 'backup_none':
      return { text: AGAIN.noPlace };
    case 'still_busy':
      return { text: `HARVEST is still reading a file. Try again in a few minutes. ${NOTHING_CHANGED}` };
    case 'disk_full':
      return { text: `There is not enough room on this disk. ${NOTHING_CHANGED}` };
    case 'again_not_now':
      return { text: codeText('again_not_now', system) };
    case 'earlier_gone':
      return { text: codeText('earlier_gone', system) };
    default:
      return { text: known('again_failed') ? codeText('again_failed', system) : '' };
  }
}
