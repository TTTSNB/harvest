// The typed calls into the app. No answer holds the key, a path or a raw error.
import { invoke } from '@tauri-apps/api/core';
export type Code =
  | 'missing' | 'mismatch' | 'unavailable'
  | 'busy' | 'newer' | 'damaged' | 'no_key_possible' | 'io'
  | 'sheet_wrong' | 'code_count' | 'code_word' | 'code_checksum' | 'wrong_code' | 'store_unavailable' | 'wrong_state'
  | 'sheet_damaged' | 'key_not_saved'
  | 'records_gone' | 'restored_live' | 'restored_missing' | 'records_fault' | 'restored_unread';
export type System = 'windows' | 'macos';
export type AppState = {
  screen: 'first_run' | 'needs_code' | 'open' | 'problem';
  code?: Code;
  sheet?: string;
  notices: Code[];
  version: string;
  system: System;
  updates: 'off';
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
