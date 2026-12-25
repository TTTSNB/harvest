// What every pane of these questions shares: its form, its draft, and what every answer sends along.
import type { Row } from '../../books';
import { formOf, useClick, useForm } from '../../Click';
import type { ScreenId } from '../../shell/Rail';
import { useDraft } from './draft';
import { asked } from './filed';
import { settledBy } from './gone';
import type { Tools } from './Pane';

export type Props = {
  row: Row;
  tools: Tools;
  /** A refusal because the question is gone. */
  gone: (form: string) => void;
  /** To another screen; to Documents also with the file whose question is to be open. */
  go: (to: ScreenId, document?: string) => void;
  /** The file window. */
  add: () => void;
  /** The page of his past workbooks. */
  workbooks: () => void;
};

/** `together`: a question that belongs to the payments that belong together, whose note says when
    nothing could be settled by it yet. */
export function useAnswer({ row, tools, gone }: Props, together: boolean) {
  const form = formOf(row);
  return {
    form,
    ...useClick(),
    ...useForm(form),
    ...useDraft(row),
    common: () => ({
      form,
      keys: [{ code: row.code, first: row.first }],
      stands: asked(row.charges),
      together,
      then: tools.advance(),
      refused: settledBy(gone, form),
    }),
  };
}
