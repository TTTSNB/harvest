// The page of one payment, read from the core (W3 section 7, A4). Read again after each click that
// was stored, whoever sent it; an older answer never lands on a newer one.
import { useCallback, useEffect, useState } from 'react';
import { useStored } from '../../Click';
import { detail, type DetailView } from '../../detailIpc';
import type { Code } from '../../ipc';

export type Seen = { view: DetailView | null; code: Code | null; again: () => void };

export function useDetail(charge: string): Seen {
  const stored = useStored();
  const [seen, setSeen] = useState<{ view: DetailView | null; code: Code | null }>({ view: null, code: null });
  const [attempt, setAttempt] = useState(0);
  useEffect(() => {
    let current = true;
    detail(charge).then(
      (answer) => answer,
      () => ({ code: 'fault' as const }),
    ).then((answer) => {
      if (!current) return;
      // A look that fails does not blank what he is reading, but a payment that is gone is gone.
      setSeen((was) => ('code' in answer ? { view: answer.code === 'not_there' ? null : was.view, code: answer.code } : { view: answer, code: null }));
    });
    return () => {
      current = false;
    };
  }, [charge, stored, attempt]);
  const again = useCallback(() => setAttempt((n) => n + 1), []);
  return { ...seen, again };
}
