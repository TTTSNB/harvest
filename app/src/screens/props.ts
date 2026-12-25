// What the frame hands each screen of the records (W3-screens). Reading, clicking and what is kept
// the screens take from `books.tsx`, `Click.tsx` and `kept.ts`.
import type { Status, System } from '../ipc';
import type { ScreenId } from '../shell/Rail';

export type ScreenProps = {
  system: System;
  /** How far the reading of files is. */
  status: Status | null;
  /** To another screen; to Documents also with the file whose question is to be open. */
  go: (to: ScreenId, document?: string) => void;
  /** A payment's detail page, in place of this screen. */
  open: (charge: string) => void;
  /** The file window, as "Add documents" does. */
  add: () => void;
  /** The page of his past workbooks, and back to this screen from it. */
  workbooks: () => void;
};
