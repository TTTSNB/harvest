// A question that was settled before his click reached it: its pane says so (W3 section 5.2).
import type { Code } from '../../ipc';

const GONE: Code[] = ['not_there', 'wrong_state', 'suggestion_changed', 'rule_there'];

/** For `refused` of a request: the form of a question the records no longer ask. */
export const settledBy = (gone: (form: string) => void, form: string) => (answer: { code?: Code }) =>
  gone(answer.code && GONE.includes(answer.code) ? form : '');
