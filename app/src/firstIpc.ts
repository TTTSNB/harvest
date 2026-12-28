// The calls of the first steps (docs/specs/W5-first-start.md 5.5). The state is all the page learns of Google's drive:
// no path, letter or name of a drive or an account.
import { invoke } from '@tauri-apps/api/core';
import type { Code } from './ipc';

export type Looked = 'missing' | 'not_ready' | 'several' | 'not_recognised' | 'ready' | 'working';
/** `about`: a sheet number, or the name of one of the two folders. */
export type Used = { result: 'done' } | { result: 'state'; state: Looked } | { result: 'refused'; code: Code; about?: string };

/** `step`: 3, or 0 for finished. */
export const firstView = () => invoke<{ step: number }>('first_view');
export const firstAt = (step: 0 | 3) => invoke<{ step: number } | { code: Code }>('first_at', { step });
export const driveLook = () => invoke<Looked>('drive_look');
export const driveUse = (anyway: boolean) => invoke<Used>('drive_use', { anyway });
/** Opens the one page of Google; `opened` is false when the browser did not. */
export const googlePage = () => invoke<{ opened: boolean }>('google_page');
