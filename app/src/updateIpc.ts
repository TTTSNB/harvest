// The typed calls of an update. No answer holds a path or an error's text.
import { invoke } from '@tauri-apps/api/core';
import type { Code, Refusal } from './ipc';

export type UpdateCode =
  | 'offline' | 'not_genuine' | 'by_hand' | 'gave_up' | 'disk_full' | 'no_way_back' | 'still_busy' | 'backup_needed'
  | 'installer_blocked' | 'not_installed' | 'went_back' | 'back_missing' | 'could_not_prepare' | 'copy_failed';
export type Updates = {
  state: 'off' | 'idle' | 'checking' | 'ready' | 'downloading' | 'backing_up' | 'installing';
  running: string;
  last_check: number | null;
  late: boolean;
  offer: { version: string; made: string; megabytes: number; notes: string[] } | null;
  percent: number | null;
  code: UpdateCode | null;
  /** Why the backup did not work. */
  reason: Code | null;
  note: { version: string; notes: string[] } | null;
  /** The version there is a way back to, while this one is unproved. */
  back: string | null;
  /** What is being installed is the version before. */
  going_back: boolean;
};

export const updateState = () => invoke<Updates>('update_state');
export const updateCheck = () => invoke<Updates | Refusal>('update_check');
export const updateInstall = (version: string, copyOnly: boolean) => invoke<Updates | Refusal>('update_install', { version, copy_only: copyOnly });
export const updateGoBack = () => invoke<Updates | Refusal>('update_go_back');
export const updateNoteRead = () => invoke<Updates>('update_note_read');
export const appDrawn = () => invoke<Updates>('app_drawn');
