// What the page reads and sends about an export (W3-export section 10, task A8). The words of each
// code are in messages.ts (`EXPORT_WORDS`); the page works out no figure, and is never given a path.
import { invoke } from '@tauri-apps/api/core';

/** What a refusal or a failure is called. `export_synced` is a question: he is asked once. */
export type ExportCode =
  | 'export_full' | 'export_place' | 'export_overlap' | 'export_too_large' | 'export_check' | 'export_fault'
  | 'export_moved' | 'export_synced' | 'export_gone' | 'wrong_state' | 'fault' | 'updating';

/** A line of "Still open", with what it is about: the account or the files, by id. */
export type OpenLine = { about: 'unsorted' | 'account' | 'documents' | 'year' | 'pending' | 'nothing'; ids: string[]; says: string; touches?: string };
/** An export that is in force. `answer` takes it back ("It was only a try"). `day` is `YYYY-MM-DD`. */
export type Earlier = { answer: string; day?: string; files_there: boolean; number: number };
export type SheetLine = { cents: number; count: number; kind: 'income' | 'cost' | 'own'; name: string };
/** How many papers go to each folder of the packet. */
export type PaperCounts = { left_out: number; not_counted: number; not_read: number; personal_only: number; statements: number };

/** What the screen reads of a year. `seen` goes back with `export_start`. `bytes` is at most what the
    packet can come to. `folder` is the last two names of where the files go. */
export type ExportView = {
  bytes: number;
  /** The sentences of "What changed since the last export", as the first sheet has them; none before a first export. */
  changed: string[];
  earlier: Earlier[];
  folder: string;
  only_sums: boolean;
  open: OpenLine[];
  papers: PaperCounts;
  /** Files still being read. */
  reading: number;
  seen: string;
  sheets: SheetLine[];
  /** Files that a crash left, and that could not be given their names. */
  unnamed: number;
  unsorted: { count: number; into: number; out: number };
  year: number;
};

/** What a finished export says, from what was written and read back. */
export type ExportDone = {
  /** File names of papers that could not be put in. */
  missing: string[];
  /** Papers HARVEST did not read, in the packet. */
  not_read: number;
  number: number;
  open: number;
  packet: string;
  papers: number;
  sheets: number;
  workbook: string;
  year: number;
};
/** Why it failed. `mb` is for `export_full`, `folder` for `export_place`. */
export type ExportFailed = { code: ExportCode; folder?: string; mb?: number };

export type ExportStep = 'idle' | 'workbook' | 'papers' | 'checking' | 'stopping' | 'stopped' | 'done' | 'failed';
/** Asked once a second. `stopped` has no result: "Stopped. No file was made." */
export type ExportStatus = { done: number; of: number; result?: ExportDone | ExportFailed; step: ExportStep };
/** Nothing: it began. Else why not; `service` names who copies the folder in `export_synced`, `mb` and
    `folder` fill `export_full` and `export_place` as in `ExportFailed` (the contract has not shown them yet). */
export type ExportStarted = { code?: ExportCode; service?: string; mb?: number; folder?: string };

export const exportLook = (year: number) => invoke<ExportView | { code: ExportCode }>('export_look', { year });
/** `seen` is what `export_look` gave; `open_ok` says he has been told that the folder is copied to the internet. */
export const exportStart = (year: number, seen: string, only_sums: boolean, open_ok: boolean) =>
  invoke<ExportStarted>('export_start', { year, seen, only_sums, open_ok });
export const exportStatus = () => invoke<ExportStatus>('export_status', {});
export const exportStop = () => invoke<ExportStatus>('export_stop', {});
/** Opens the folder in the file manager. */
export const exportFolder = (year: number, number: number) => invoke<ExportStarted>('export_folder', { year, number });
