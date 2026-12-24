// What Settings reads and sends about how sure HARVEST must be before it files by itself (W3 section 8.2, A7, D22).
import { invoke } from '@tauri-apps/api/core';
import type { Filed, Read, Sorting } from './ipc';

/** The four choices: 100 is "Never: only suggest". */
export type AtLeast = 90 | 95 | 99 | 100;
/** `may_start` is false in this version: HARVEST files nothing from his history, whatever he chooses. */
export type Certainty = { at_least: AtLeast; may_start: boolean };

export const certainty = () => invoke<Read<Certainty>>('certainty', {});
/** One click, one undo; a year he has begun is asked first, as with every click. */
export const setCertainty = (at_least: AtLeast, on: Sorting) => invoke<Filed>('set_certainty', { at_least, on });
