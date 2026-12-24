// The typed calls into the app. No answer holds the key, a path or a raw error.
import { invoke } from '@tauri-apps/api/core';
export type Code =
  // Tables that were not read, and what is asked about exports.
  | 'resaved' | 'cut_short' | 'bad_row' | 'unknown_word' | 'table_sum' | 'no_rows' | 'table_too_large'
  | 'not_proven' | 'same_account' | 'not_joined' | 'same_days' | 'reads_anew' | 'read_newer'
  // Opening the records, and restore.
  | 'missing' | 'mismatch' | 'unavailable'
  | 'busy' | 'newer' | 'damaged' | 'no_key_possible' | 'io'
  | 'sheet_wrong' | 'code_count' | 'code_word' | 'code_checksum' | 'wrong_code' | 'store_unavailable' | 'wrong_state'
  | 'sheet_damaged' | 'key_not_saved' | 'question_changed' | 'still_reading'
  | 'records_gone' | 'restored_live' | 'restored_missing' | 'records_fault' | 'restored_unread'
  | 'backup_not_found' | 'backup_place_missing' | 'nothing_chosen' | 'parted' | 'live_unread' | 'file_unread' | 'records_unread'
  // Files and folders.
  | 'empty' | 'too_big' | 'program' | 'archive' | 'shortcut' | 'google_link' | 'in_use' | 'disk_full' | 'folder_missing'
  | 'too_many_files' | 'place_overlap' | 'place_unusable' | 'settings_lost' | 'reader_stuck' | 'bad_name'
  | 'watching' | 'paused' | 'drive_waiting' | 'drive_slow' | 'bin_refused' | 'started'
  | 'not_found' | 'unreadable' | 'list_unread' | 'list_lost' | 'part_stopped'
  // A stored file.
  | 'filed' | 'to_read' | 'later' | 'export' | 'not_readable' | 'does_not_add_up' | 'rule' | 'locked' | 'damaged_file'
  | 'reader_stopped' | 'document_missing' | 'which_account' | 'may_repeat' | 'report_disagrees' | 'replaces' | 'overlaps' | 'out'
  // The backup.
  | 'backup_none' | 'backup_good' | 'backup_running' | 'backup_late' | 'backup_full' | 'backup_no_sheet' | 'backup_failed'
  | 'documents_missing';
export type System = 'windows' | 'macos';
export type AppState = {
  screen: 'first_run' | 'needs_code' | 'open' | 'problem';
  code?: Code;
  sheet?: string;
  notices: Code[];
  version: string;
  system: System;
  /** What a restore did, on the answer that opens the records it brought back. */
  restored?: Report;
};
export type Report = {
  used: number | null;
  missing: number;
  unread: number;
  passed_over: { made: number; why: 'damaged' | 'newer' | 'faulty' }[];
};
export type Setup = { words: string[]; sheet: string; ask: number };
export type Refusal = { code: Code; at?: number };

export const appState = () => invoke<AppState>('app_state');
export const retry = () => invoke<AppState>('retry');
export const setupBegin = () => invoke<Setup | AppState | Refusal>('setup_begin');
export const setupFinish = (typed: string, printed: boolean) => invoke<AppState | Refusal>('setup_finish', { typed, printed });
export const recover = (typed: string) => invoke<AppState | Refusal>('recover', { typed });

export const isState = (answer: object): answer is AppState => 'screen' in answer;
export const isSetup = (answer: object): answer is Setup => 'words' in answer;

// Files, folders, questions and backups.
export type Place = { label: string; state: Code; waiting: number };
export type BackupState = { label: string | null; code: Code; at: number | null; late: boolean; missing: number };
export type Status = {
  found: number;
  stored: number;
  to_read: number;
  read: number;
  repeated: number;
  adding: boolean;
  now: string | null;
  /** `dismiss`: what "Dismiss" sends back, where the line can be dismissed. */
  not_taken: { name: string; code: Code; dismiss?: string; folder?: string }[];
  questions: number;
  inbox: Place;
  watched: Place | null;
  backup: BackupState;
  pause: Code | null;
};
export type DocumentRow = {
  id: string;
  name: string;
  added: number;
  kind: string;
  code: Code;
  period: [string, string] | null;
  lines: number;
  account: string | null;
  /** He put its file back into the inbox; the inbox held it under more than one name. */
  put_back: boolean;
  copy: boolean;
  /** The row of a table that keeps it out. */
  row?: number;
  /** Rows of a counted table that another file shows too, and rows not counted. */
  known?: number;
  aside?: number;
  /** Payments that were not final when the file was made. */
  pending?: number;
  /** What was checked, for a file that is counted. */
  checked?: 'balanced' | 'running' | 'total' | 'listed';
};
export type Charge = { id: string; date: string; amount: string; text?: string };
/** `text`: the words the paper has for the charge. */
export type Asked = { line: number | null; charge: string | null; date: string; amount: string; may_be: Charge[]; text?: string };
export type Question = {
  id: string;
  code: Code;
  name: string;
  other: string | null;
  ending: string | null;
  files: number;
  accounts: AccountChoice[] | null;
  lines: Asked[] | null;
  /** The exports it is about. */
  batch?: ListFile[];
  /** Two accounts that look like one. */
  twin?: Alike;
  /** The question as shown, which goes back with the answer. */
  ask: string;
};
type End = { date: string; text: string; amount: string };
/** The figures and both ends of a list that prints no total. No amount has a sign. */
export type Complete = { rows: number; out: string; into: string; first: End; last: End };
export type ListFile = { id: string; name: string; ask: string; complete?: Complete };
export type Alike = { files: string[]; from: AccountChoice; to: AccountChoice; same: number; rows: number; examples: [Charge, Charge][]; others: string[]; moved: number };
export type FileReply = { id: string; ask: string; count: boolean | null };
/** `kind`: a layout's id, to be worded. `from`, `to`: the days of its papers. */
export type AccountChoice = { id: string; ending: string | null; kind?: string; name?: string; from?: string; to?: string };
export type LineReply = { line: number | null; charge: string | null; one: string | null };
export type Reply =
  | { account: string }
  | { replace: boolean }
  | { lines: LineReply[] }
  | { one: string | null }
  | { files: { account: string | null; files: FileReply[] } }
  | { same: boolean };
/** With `question`: nothing was written, and this is what is asked now. */
export type Done = { click: string | null }
  /** `file`, and `other` where two are the cause: why "Yes" could not be carried out. */
  | { code: Code; question?: Question; file?: string; other?: string }
  /** Some of it was done, as one click, and then `code` stood in the way. */
  | { click: string; code: Code }
  /** "Yes" was carried out, and these payments stand on one of the two lists only. */
  | { click: string; count: number; only: OnlyOne[] };
export type OnlyOne = { date: string; amount: string; text?: string; file: string };
/** Payments that only this file shows, and the files that cover the same days without them. */
export type OnlyHere = { only: OnlyOne[]; others: string[] };
export type Settings = {
  inbox: string;
  watched: string | null;
  paused: boolean;
  backup: string | null;
  empty_inbox: boolean;
  code: Code | null;
};
export type Which = 'inbox' | 'watched' | 'backup';
export type Side = 'backup' | 'here';
/** What is not known is absent. `made`: when a backup's file was made. */
export type Figures = { rows: number; documents?: number; last?: number; made?: number };
export type RestoreAnswer =
  | AppState
  | { sheet: string; made: number[] }
  | { code: 'parted' | 'live_unread'; here?: Figures; backup: Figures }
  | { code: 'file_unread'; made: number }
  | Refusal;

export const intakeStatus = () => invoke<Status>('intake_status');
export const documents = () => invoke<DocumentRow[]>('documents');
export const addFiles = () => invoke<{ code: Code }>('add_files');
export const lookNow = () => invoke<Status>('look_now');
export const setPaused = (paused: boolean) => invoke<Status | { code: Code }>('set_paused', { paused });
export const settings = () => invoke<Settings>('settings');
export const choosePlace = (which: Which) => invoke<Settings | { code: Code }>('choose_place', { which });
export const forgetPlace = (which: Which) => invoke<Settings | { code: Code }>('forget_place', { which });
export const setEmptyInbox = (on: boolean) => invoke<Settings | { code: Code }>('set_empty_inbox', { on });
export const questions = () => invoke<Question[]>('questions');
export const answer = (id: string, ask: string, reply: Reply) => invoke<Done>('answer', { id, ask, answer: reply });
/** `ask`: of the question he was shown, when counting it takes another file out. */
export const countAgain = (id: string, ask?: string) => invoke<Done>('count_again', { id, ask });
export const onlyHere = (id: string) => invoke<OnlyHere | null>('only_here', { id });
export const removeDocument = (id: string) => invoke<Done>('remove_document', { id });
export const undo = (click: string) => invoke<Done>('undo', { click });
export const backupNow = () => invoke<Status>('backup_now');
export const checkBackup = () => invoke<Status>('check_backup');
export const dismissDropped = (dismiss: string) => invoke<Status>('dismiss_dropped', { dismiss });
export const restoreLook = () => invoke<RestoreAnswer>('restore_look');
export const restore = (made: number, typed: string) => invoke<RestoreAnswer>('restore', { made, typed });
export const restoreSide = (side: Side) => invoke<RestoreAnswer>('restore_side', { side });
export const restoreAgain = (without: boolean) => invoke<RestoreAnswer>('restore_again', { without });
export const restoreStep = () => invoke<{ done: number; of: number }>('restore_step');

/** A screen with something typed and not saved says so; "Update now" asks before it goes. */
const unfinished = new Map<symbol, string>();
export function unsaved(screen: string): () => void {
  const at = Symbol();
  unfinished.set(at, screen);
  return () => void unfinished.delete(at);
}
export const unsavedScreen = (): string | undefined => unfinished.values().next().value;
