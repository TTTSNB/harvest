// The typed calls into the app. No answer holds the key, a path or a raw error.
import { invoke } from '@tauri-apps/api/core';
// The filing questions, and why a filing command did nothing (W2 section 11).
export type FilingCode =
  | 'whose_account' | 'whose_card' | 'own_return' | 'pay_or_moved' | 'which_source' | 'route' | 'which_payment' | 'filed_twice'
  | 'filed_but_moved' | 'not_mine' | 'not_shown' | 'waiting_paper' | 'no_paper' | 'rules_differ' | 'same_shop' | 'payee'
  | 'split_zero' | 'list_ends' | 'no_more_papers' | 'closed' | 'also_changes' | 'also_changed' | 'held' | 'not_there'
  | 'name_taken' | 'not_equal' | 'same_one' | 'two_payments' | 'days_reversed' | 'reason_needed' | 'split_sum' | 'out_of_range' | 'not_offered'
  | 'counted_elsewhere' | 'zero_amount' | 'turned' | 'day_not_possible'
  | 'rule_there' | 'empty_year' | 'not_stored' | 'name_blank' | 'name_long' | 'payee_long' | 'reason_long' | 'not_one_payment'
  | 'suggestion_changed' | 'not_possible' | 'fault' | 'app_name' | 'no_name' | 'other_party_perhaps'
  | 'file_question' | 'waiting_answer' | 'updating'
  | 'two_of_a_year' | 'year_out_of_range' | 'reading_books';
export type Code =
  | FilingCode
  // Tables that were not read, and what is asked about exports.
  | 'resaved' | 'cut_short' | 'bad_row' | 'unknown_word' | 'table_sum' | 'no_rows' | 'table_too_large'
  | 'not_proven' | 'same_account' | 'not_joined' | 'same_days' | 'reads_anew' | 'read_newer'
  // Opening the records, and restore.
  | 'missing' | 'mismatch' | 'unavailable'
  | 'busy' | 'newer' | 'damaged' | 'no_key_possible' | 'io'
  | 'sheet_wrong' | 'code_count' | 'code_word' | 'code_checksum' | 'wrong_code' | 'store_unavailable' | 'wrong_state'
  | 'sheet_damaged' | 'key_not_saved' | 'question_changed' | 'still_reading'
  | 'records_gone' | 'records_held' | 'restored_live' | 'restored_missing' | 'records_fault' | 'restored_unread'
  | 'backup_not_found' | 'backup_place_missing' | 'nothing_chosen' | 'parted' | 'live_unread' | 'file_unread' | 'records_unread'
  // Files and folders.
  | 'empty' | 'too_big' | 'program' | 'archive' | 'own_packet' | 'shortcut' | 'google_link' | 'in_use' | 'disk_full' | 'folder_missing'
  | 'too_many_files' | 'place_overlap' | 'place_unusable' | 'place_synced' | 'inbox_moved' | 'settings_lost' | 'reader_stuck' | 'bad_name'
  | 'watching' | 'paused' | 'drive_waiting' | 'drive_slow' | 'drive_other_backup' | 'drive_name_taken' | 'drive_no_folder' | 'drive_no_answer' | 'bin_refused' | 'started'
  | 'not_found' | 'unreadable' | 'list_unread' | 'list_lost' | 'part_stopped'
  // A stored file.
  | 'filed' | 'to_read' | 'later' | 'export' | 'not_readable' | 'statement_not_read' | 'does_not_add_up' | 'rule' | 'locked' | 'damaged_file'
  | 'reader_stopped' | 'document_missing' | 'which_account' | 'may_repeat' | 'report_disagrees' | 'replaces' | 'overlaps' | 'out'
  // What a spreadsheet turned out to be.
  | 'past_workbook' | 'blank_workbook' | 'other_spreadsheet' | 'old_workbook' | 'workbook_too_large' | 'own_export'
  // The backup.
  // Start over and go back.
  | 'started_over' | 'gone_back' | 'again_failed' | 'again_full' | 'again_room' | 'again_not_now' | 'again_waits' | 'earlier_gone'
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
  /** The number the next new paper gets, when the numbers leapt. */
  leapt?: number;
  /** What is on again, named as Settings names the places; a place that could not be set is absent. */
  places?: { backup?: string; papers?: string };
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
/** What the last check found, when it ended without a fault: when, how many documents it copied again, whether a newer copy of the records did not open. */
export type Checked = { at: number; mended: number; damaged: boolean };
export type BackupState = { label: string | null; code: Code; at: number | null; late: boolean; missing: number; checked?: Checked };
export type Status = {
  found: number;
  stored: number;
  to_read: number;
  read: number;
  repeated: number;
  /** Goes up when a paper was read or its accounts were compared; the counts above start again with each batch. */
  changes: number;
  adding: boolean;
  now: string | null;
  /** `dismiss`: what "Dismiss" sends back, where the line can be dismissed. */
  not_taken: { name: string; code: Code; dismiss?: string; folder?: string }[];
  questions: number;
  /** Past workbooks still to be read. */
  workbooks: number;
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
  /** It is out because another file took its place, not because he left it out. */
  replaced?: boolean;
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
export type Done = { click: string | null; changed?: Change[] }
  /** `file`, and `other` where two are the cause: why "Yes" could not be carried out. */
  | { code: Code; question?: Question; file?: string; other?: string }
  /** Some of it was done, as one click, and then `code` stood in the way. */
  | { click: string; code: Code }
  /** "Yes" was carried out, and these payments stand on one of the two lists only. */
  | { click: string; count: number; only: OnlyOne[] };
/** `charge`: the row's; `may_be`: the rows of the other list it may be. */
export type OnlyOne = { date: string; amount: string; text?: string; file: string; charge: string; may_be?: Charge[] };
/** Payments that only this file shows, and the files that cover the same days without them. */
export type OnlyHere = { only: OnlyOne[]; others: string[] };
export type Settings = {
  inbox: string;
  watched: string | null;
  paused: boolean;
  backup: string | null;
  empty_inbox: boolean;
  /** Who copies the inbox to the internet, if anyone. */
  inbox_cloud: string | null;
  code: Code | null;
};
/** `exports`: where the export for his accountant is saved. */
export type Which = 'inbox' | 'watched' | 'backup' | 'exports';
export type Side = 'backup' | 'here';
/** What is not known is absent. `made`: when a backup's file was made. */
export type Figures = { rows: number; documents?: number; last?: number; made?: number };
export type RestoreAnswer =
  | AppState
  /** `kept`: the days of `made` marked to stay, made before he started over or went back. */
  | { sheet: string; made: number[]; kept: number[] }
  | { code: 'parted' | 'live_unread'; here?: Figures; backup: Figures }
  | { code: 'file_unread'; made: number }
  | Refusal;

export const intakeStatus = () => invoke<Status>('intake_status');
export const documents = () => invoke<DocumentRow[]>('documents');
export const addFiles = () => invoke<{ code: Code }>('add_files');
export const lookNow = () => invoke<Status>('look_now');
export const setPaused = (paused: boolean) => invoke<Status | { code: Code }>('set_paused', { paused });
export const settings = () => invoke<Settings>('settings');
/** `place_synced` (the inbox only): the folder is copied by `service`, and he is asked; `usePlaceAnyway` is his yes. */
export type PlaceAsked = { code: 'place_synced'; service: string };
export const choosePlace = (which: Which) => invoke<Settings | { code: Code } | PlaceAsked>('choose_place', { which });
export const usePlaceAnyway = () => invoke<Settings | { code: Code }>('use_place_anyway');
export const forgetPlace = (which: Which) => invoke<Settings | { code: Code }>('forget_place', { which });
export const setEmptyInbox = (on: boolean) => invoke<Settings | { code: Code }>('set_empty_inbox', { on });
export const questions = () => invoke<Question[]>('questions');
export const answer = (id: string, ask: string, reply: Reply) => invoke<Done>('answer', { id, ask, answer: reply });
/** `ask`: of the question he was shown, when counting it takes another file out. */
export const countAgain = (id: string, ask?: string, on?: Sorting) => invoke<Done>('count_again', { id, ask, ...on });
export const onlyHere = (id: string) => invoke<OnlyHere | null>('only_here', { id });
/** `on`: the year he is sorting, and what he has read; without it every begun year is asked about. */
export const removeDocument = (id: string, on?: Sorting) => invoke<Done>('remove_document', { id, ...on });
export const undo = (click: string, on?: Sorting) => invoke<Done>('undo', { click, ...on });
export const backupNow = () => invoke<Status>('backup_now');
export const checkBackup = () => invoke<Status>('check_backup');
export const dismissDropped = (dismiss: string) => invoke<Status>('dismiss_dropped', { dismiss });
export const restoreLook = () => invoke<RestoreAnswer>('restore_look');
export const restore = (made: number, typed: string) => invoke<RestoreAnswer>('restore', { made, typed });
export const restoreSide = (side: Side) => invoke<RestoreAnswer>('restore_side', { side });
export const restoreAgain = (without: boolean) => invoke<RestoreAnswer>('restore_again', { without });
export const restoreStep = () => invoke<{ done: number; of: number }>('restore_step');

// "Report a problem" (W3-help H1). `about` is only looked up in the app's own lists; what it names that is not in
// them leaves no trace. The text is the whole email; no address is ever chosen or held by the page.
export type ReportText = { address: string | null; subject: string; text: string };
export type ReportOpened = { code?: 'report_long' | 'report_no_program' };
export const reportText = (about: { screen: string; code?: string }) => invoke<ReportText>('report_text', { about });
export const reportOpen = (text: string) => invoke<ReportOpened>('report_open', { text });

// Filing (W2 part D). Amounts are text with two decimals, days `YYYY-MM-DD`.
/** In `places`, the sign is the ledger's: money paid is positive, money received negative, so a
 *  category of income stands negative there while `YearView.income` is positive. */
export type Sum = { count: number; amount: string };
export type PlaceRef = {
  kind: 'business' | 'personal' | 'set_aside' | 'moved' | 'twin' | 'other_books' | 'not_final' | 'waiting' | 'held' | 'not_filed' | 'you_and_business' | 'on_the_way'
    /** Headline figures, only in what a change of a category's kind asks or tells. */
    | 'income' | 'expenses' | 'own_only';
  id?: string;
  name?: string;
  why?: string;
};
/** Money out and money in, never netted. No signs. `count` is of pieces, not of payments: a
 *  payment split into two of them counts twice. */
export type OutIn = { count: number; out: string; into: string };
export type OpenRef = { kind: 'not_over' | 'days' | 'break' | 'whose' | 'document' | 'place'; account?: string; from?: string; to?: string; document?: string; place?: PlaceRef };
export type CategoryKind = 'income' | 'expense' | 'not_counted';
export type YearView = {
  year: number;
  places: ({ place: PlaceRef } & Sum)[];
  you_and_business: string;
  on_the_way: string;
  /** What is not filed, held or waiting. */
  open_sum: OutIn;
  /** The business places by the kind of their category, refunds taken off. */
  income: string;
  expenses: string;
  /** The day (`YYYY-MM-DD`) of the last export of the year that is in force; `null`: none, or it was taken back. */
  exported: string | null;
  own_only: OutIn;
  share: number | null;
  papers: boolean;
  sorted: boolean;
  open: OpenRef[];
  categories: { id: string; name: string; kind: CategoryKind }[];
  accounts: { id: string; name: string | null; ending: string | null; layout: string | null }[];
};
type Way = 'business' | 'personal' | 'transfer' | 'set_aside';
export type FiledAs = { used: Way | 'review' | 'split'; category?: string; parts?: { used: Way; category?: string; amount: string }[] };
/** A note beside a payment. `other_party` without `code`: the account paid is another's; with
    `other_party_perhaps`: only an equal amount on `account` says so. */
export type NoteRef = { kind: string; rules?: string[]; category?: string; code?: Code; account?: string };
/** Payments of one year. */
export type YearCount = { year: number; count: number };
/** `notes`: of the lists of work only, the notes of kind `other_party` ("This may be the other party"). */
export type Shown = { id: string; date: string; amount: string; account: string; text?: string; filed?: FiledAs; notes?: NoteRef[] };
/** One question. What it has not is absent. */
export type Item = { code: FilingCode; account?: string; ending?: string; accounts?: string[]; charges?: Shown[]; others?: Shown[]; rules?: string[]; parts?: Shown[];
  /** Of a route: each open pair, for "No". */
  pairs?: Shown[][];
  /** Of `not_shown`: his rule says the account was paid. */
  by_rule?: boolean;
  /** Of `held`: the word of `PlaceRef.why`. */
  why?: string;
  /** Of `whose_account` and `whose_card`: the payments the answer decides about in each year, oldest
      first; a card's are not counted again under its account. */
  per_year?: YearCount[];
  /** Of `file_question`: the file whose question is open under Documents. */
  document?: string;
  /** Of `waiting_answer`: the year that asks it. */
  year?: number;
};
export type UseWord = 'business' | 'personal' | 'set_aside' | 'transfer' | 'review';
export type Used = { used: UseWord; category?: string; to?: string[] };
export type Suggest = {
  kind: 'usual' | 'once' | 'mixed' | 'new';
  used?: 'business' | 'personal';
  category?: string;
  times?: number;
  ways?: { used: 'business' | 'personal' | 'set_aside' | 'split'; category?: string; times: number }[];
};
export type Group = { charges: Shown[]; card?: string; suggestion: Suggest };
export type Change = { year: number; place: PlaceRef; before: Sum; after: Sum };
/** Figures that moved without a click of his. `document` is there for `file`, `because` for
    `account`: the two accounts he is asked about, and how many payments wait. */
export type Told = {
  code: 'also_changed'; why: 'file' | 'account' | 'workbook'; document?: string; click: string | null; changes: Change[];
  because?: { account: string; other: string; count: number };
  /** Of `workbook`: how many payments of a year his workbooks put under "To sort". `document` is the workbook that gave most of them. */
  moved?: { year: number; count: number };
};
/** `frees`: at most so many; a payment near the end of the papers waits for the next one. */
export type AppName = { code: 'app_name'; app: string; account: string; carrier: string; example: Shown[]; pairs: Shown[][]; frees: number };
export type TodoView = { year: number; app_names: AppName[]; first: Item[]; suggested: Group[]; groups: Group[]; then: Item[]; also_changed: Told[] };
export type Piece = { place: PlaceRef; amount: string; step: string; partner?: Shown; answer?: string; times?: number };
export type TxView = Shown & {
  card?: string;
  payee?: string;
  pieces: Piece[];
  notes: NoteRef[];
  suggestion: Suggest;
  offers_always: boolean;
};
export type Month = 'covered' | 'part' | 'gap' | 'not_expected' | 'later';
export type Coverage = {
  year: number;
  accounts: { account: string; months: Month[] }[];
  missing: OpenRef[];
  list_ends: { code: 'list_ends'; account: string; day: string }[];
  said: { code: 'no_more_papers' | 'closed'; account: string; from: string; to: string | null }[];
};
export type YearSum = { year: number } & Sum;
export type RuleView = {
  answer: string;
  charge: string;
  text: string | null;
  used: UseWord;
  category: string | null;
  up_to: string | null;
  since: string;
  to: string[];
  filed: YearSum[];
  /** Charges of its shop that he filed himself from its first day, however he filed them. */
  otherwise: number;
  /** The earlier rule of the same shop that files its charges again once this one is removed. */
  then?: { used: UseWord; category: string | null; since: string; to?: string[]; up_to?: string };
};
/** `replaces`: the rule of his that an "Always" would replace, as the core knows the shop. */
export type Would = { years: YearSum[]; offered: boolean; same_shop: Item[]; replaces?: { used: Way | 'review'; category?: string } };
/** Stored; or nothing is, until it is sent again with `seen`; or why not. */
export type Filed =
  | { click: string | null; changed: Change[]; id?: string }
  | { code: 'also_changes'; changes: Change[]; seen: string }
  /** Two workbooks of one year and no word which is the last: `only_in` names each workbook of each such year, with the rows it alone has. */
  | { code: 'two_of_a_year'; only_in: { document: string; year: number; rows: number }[] }
  | { code: Code; charge?: string };
export type Read<T> = T | { code: Code };
/** A workbook of a past year. `year` is his word; `proposed` is what HARVEST suggests where he has given none, and
    `dates_say` the year most of its days are in where the name says another. `why` of `not_used`: `no_totals`, `summary`, `no_amounts` or `hidden`. */
export type BookLine = {
  document: string; name: string; added: number; year?: number; proposed?: number; dates_say?: number; proposed_from?: 'name' | 'dates'; rows: number;
  not_used: { sheet: string; why: 'no_totals' | 'summary' | 'no_amounts' | 'hidden' }[]; in_use: boolean; not_mine: boolean;
};
/** `heading` is what `set_headings` sends back. `as` is another heading on the same screen. */
export type HeadingLine = {
  heading: string; name: string; years: number[]; rows: number; shops: string[];
  proposed?: { category: string } | { as: string } | { new: string };
  /** His word, where he has given one: one of his categories, or no cost of the business. Those he has answered follow the questions, each newest workbook first; only the unanswered are questions. */
  said?: { category: string } | { no_cost: boolean };
};
/** A year with payments his workbooks list as costs, on a card he said is only personal, which he has begun or looked at.
    No figures: `past` is read after every click. `pastYear` has them. */
export type Again = { year: number; count: number };
/** The question of one year: what it would change, and the `seen` that `sayAgain` sends back. */
export type AgainYear = { year: number; charges: string[]; changes: Change[]; seen: string };
/** `reading`: workbooks still to be read; nothing is asked about payments while there are any. */
export type PastView = { reading: number; books: BookLine[]; headings: HeadingLine[]; again: Again[] };
/** What a heading is said to mean: one of his categories, a new one, or (`null`) no cost of the business. */
export type Meaning = { category: string } | { new: string } | null;
/** The year he is sorting, and the other years' figures he has read. */
export type Sorting = { year: number; seen?: string };
export type Owns = { account: string; card?: string; choice: 'business' | 'personal' | 'both' | 'other'; name?: string };
export type Split = { percent: { percent: number; category: string } } | { parts: (Used & { amount: string })[] };

export type Said = {
  answer: string;
  kind: 'own_return' | 'owner' | 'paid_from' | 'rule' | 'join' | 'not_joined' | 'same_money' | 'not_same' | 'no_statement';
  account?: string;
  card?: string;
  choice?: 'business' | 'personal' | 'both' | 'other' | 'yes' | 'no';
  name?: string;
  charges?: Shown[];
  to?: string[];
  not_from?: string[];
  from?: string;
  until?: string;
  /** The click that stored it. */
  click?: string;
  /** Of an `owner`: the payments it decides about in each year, oldest first. */
  per_year?: YearCount[];
};

export const year = (year: number) => invoke<Read<YearView>>('year', { year });
export const todo = (year: number) => invoke<Read<TodoView>>('todo', { year });
export const transactions = (year: number) => invoke<Read<TxView[]>>('transactions', { year });
export const coverage = (year: number) => invoke<Read<Coverage>>('coverage', { year });
export const rules = () => invoke<Read<RuleView[]>>('rules');
export const would = (charge: string, used: Used, year: number) => invoke<Read<Would>>('would', { charge, used, year });
export const file = (charges: string[], used: Used, on: Sorting, payee?: string, offered = false) =>
  invoke<Filed>('file', { charges, used, payee, offered, on });
/** `payee`: who a check was written to; a business part of a check is refused without it, as with `file`. */
export const split = (charges: string[], split: Split, reason: string, on: Sorting, payee?: string) =>
  invoke<Filed>('split', { charges, split, reason, payee, on });
export const own = (accounts: Owns[], on: Sorting) => invoke<Filed>('own', { accounts, on });
export const ownReturn = (says: boolean, on: Sorting) => invoke<Filed>('own_return', { says, on });
export const paidFrom = (source: { charge: string; only_this: boolean; to: string[]; not_from: string[] }, on: Sorting) =>
  invoke<Filed>('paid_from', { source, on });
export const always = (charge: string, used: Used, on: Sorting) => invoke<Filed>('always', { charge, used, on });
export const join = (a: string, b: string, same: boolean, on: Sorting) => invoke<Filed>('join', { a, b, same, on });
export const sameMoney = (a: string, b: string, on: Sorting) => invoke<Filed>('same_money', { a, b, on });
export const notSame = (pairs: [string, string][], on: Sorting) => invoke<Filed>('not_same', { pairs, on });
export const noStatement = (account: string, from: string, to: string | null, on: Sorting) =>
  invoke<Filed>('no_statement', { account, from, to, on });
export const rename = (id: string, name: string, on: Sorting) => invoke<Filed>('rename', { id, name, on });
export const category = (name: string, kind: CategoryKind, on: Sorting) => invoke<Filed>('category', { name, kind, on });
export const answers = () => invoke<Read<Said[]>>('answers');
export const years = () => invoke<number[] | { code: Code }>('years');
export const past = () => invoke<Read<PastView>>('past');
/** `null`: none is asked of that year (or a workbook still waits to be read). Read when he looks at the question. */
export const pastYear = (year: number) => invoke<Read<AgainYear | null>>('past_year', { year });
/** `year: null` is "not a workbook of mine". `last`: the one he picked of each year that has two; without it a year of two is refused. */
export const chooseBooks = (books: { document: string; year: number | null }[], last: string[]) =>
  invoke<Filed>('choose_books', { books, last });
/** All or none: the new categories are made with the answers. */
export const setHeadings = (headings: { heading: string; to: Meaning }[]) => invoke<Filed>('set_headings', { headings });
/** `ask`: put them under "To sort" (needs the `seen` of what he read), or say they are personal. */
export const sayAgain = (year: number, charges: string[], ask: boolean, seen?: string) =>
  invoke<Filed>('say_again', { year, charges, ask, seen });
/** Takes back answers by their own ids, also ones given long ago. */
export const takeBack = (answers: string[], on: Sorting) => invoke<Filed>('take_back', { answers, on });
/** A row that only one of two joined lists shows is the payment `with`. */
export const thatPayment = (charge: string, other: string, on?: Sorting) =>
  invoke<Filed>('that_payment', { charge, with: other, ...on });
/** Stores suggestions he accepts, several uses in one click; one that has changed refuses all. */
export const accept = (groups: { charges: string[]; used: Used }[], on: Sorting) => invoke<Filed>('accept', { groups, on });
export const categoryKind = (category: string, kind: CategoryKind, on: Sorting) => invoke<Filed>('category_kind', { category, kind, on });
/** A screen with something typed and not saved says so; "Update now" asks before it goes. */
const unfinished = new Map<symbol, string>();
export function unsaved(screen: string): () => void {
  const at = Symbol();
  unfinished.set(at, screen);
  return () => void unfinished.delete(at);
}
export const unsavedScreen = (): string | undefined => unfinished.values().next().value;

// Start over and go back (W3-help sections 4 and 6). The counts are what the dialog says; no name or path.
export type Earlier = { at: number; head: string };
export type AgainLook = {
  sorted: number;
  rules: number;
  categories: number;
  accounts: number;
  /** What else he said that is cleared and no number above counts. */
  other: number;
  files: number;
  taken_out: number;
  missing: number;
  exported: number[];
  /** Why there is no backup to make first. */
  backup?: Code;
  earlier: Earlier[];
};
/** `started`: HARVEST closes now. Anything else says why nothing has changed. */
export type AgainSaid = { code: string };
export const againLook = () => invoke<AgainLook | { code: Code }>('again_look');
export const againStart = (word: string) => invoke<AgainSaid>('again_start', { word });
export const againBack = (head: string) => invoke<AgainSaid>('again_back', { head });
export const againWaiting = () => invoke<boolean>('again_waiting');
