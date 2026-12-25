// What he has typed, chosen and unticked for the questions (W3 section 9): all of it is in the
// keeper, so that it is there when he comes back.
import { useCallback, useEffect, useMemo } from 'react';
import type { Row } from '../../books';
import { draftOf, useKeeper, useKept } from '../../kept';
import { unsaved } from '../../ipc';
import { TEXT } from '../../messages';
import type { KeptKey } from '../../keptIpc';

export function useDraft({ code, first }: KeptKey) {
  const keeper = useKeeper();
  const draft = useKept((k) => draftOf(k, { code, first }));
  const type = useCallback((field: string, text: string) => keeper.setTyped({ code, first }, field, text), [keeper, code, first]);
  const pick = useCallback(
    (fields: Record<string, string>) => {
      const chose = { ...draftOf(keeper.get(), { code, first })?.chose, ...fields };
      keeper.setDraft({ code, first }, { chose: Object.fromEntries(Object.entries(chose).filter(([, v]) => v !== '')) });
    },
    [keeper, code, first],
  );
  return { typed: draft?.typed ?? {}, chose: draft?.chose ?? {}, type, pick };
}

/** "Update now" asks first while something typed is on the screen. `screen`: the one the form stands
    on, where it is not Needs review (the form of an account is also opened from Settings). */
export function useUnsaved(on: boolean, screen: string = TEXT.screens.review) {
  useEffect(() => (on ? unsaved(screen) : undefined), [on, screen]);
}

/** The payments he unticked, of whatever question they were then: a shop is still the same payments
    when its code or its first one has changed. */
export function useTicks(rows: Row[]) {
  const keeper = useKeeper();
  const drafts = useKept((k) => k.drafts);
  const off = useMemo(() => new Set(drafts.flatMap((d) => d.unticked)), [drafts]);

  // A draft whose question is now another one moves there, or it would be dropped as gone.
  useEffect(() => {
    for (const draft of drafts.filter((d) => d.gone !== undefined && d.unticked.length)) {
      const row = rows.find((r) => r.group && r.charges.some((c) => draft.unticked.includes(c)));
      if (!row) continue;
      const moved = draft.unticked.filter((c) => row.charges.includes(c));
      keeper.setDraft(draft, { unticked: draft.unticked.filter((c) => !moved.includes(c)) });
      keeper.setDraft(row, { unticked: [...new Set([...(draftOf(keeper.get(), row)?.unticked ?? []), ...moved])] });
    }
  }, [drafts, rows, keeper]);

  const tick = useCallback(
    (key: KeptKey, charges: string[], on: boolean) => {
      const { code, first } = key;
      if (!on) {
        const old = draftOf(keeper.get(), { code, first })?.unticked ?? [];
        keeper.setDraft({ code, first }, { unticked: [...new Set([...old, ...charges])] });
        return;
      }
      for (const d of keeper.get().drafts.filter((d) => d.unticked.some((c) => charges.includes(c))))
        keeper.setDraft({ code: d.code, first: d.first }, { unticked: d.unticked.filter((c) => !charges.includes(c)) });
    },
    [keeper],
  );

  /** After a click that filed a part: what he chose went with it, what he left out stays unticked. */
  const spent = useCallback(
    (left: string[]) => {
      for (const d of keeper.get().drafts.filter((d) => d.unticked.some((c) => left.includes(c))))
        keeper.setDraft({ code: d.code, first: d.first }, { typed: {}, chose: {} });
    },
    [keeper],
  );
  return { off, tick, spent };
}
export type Ticks = ReturnType<typeof useTicks>;
