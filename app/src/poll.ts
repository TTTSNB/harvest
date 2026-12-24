// Asking the app: never a second request of one kind before the first is answered. How things stand
// is asked once a second while the window can be seen.
import { useCallback, useEffect, useRef, useState } from 'react';

/** An answer, asked for when told to; told again meanwhile, it asks once more afterwards. */
export function useAsk<T>(ask: () => Promise<T>): [T | null, () => void, (value: T) => void] {
  const [value, setValue] = useState<T | null>(null);
  const flight = useRef(false);
  const again = useRef(false);
  const latest = useRef(ask);
  latest.current = ask;

  const now = useCallback(() => {
    if (flight.current) {
      again.current = true;
      return;
    }
    flight.current = true;
    const done = () => {
      flight.current = false;
      if (again.current) {
        again.current = false;
        now();
      }
    };
    latest.current().then(
      (got) => {
        setValue(got);
        done();
      },
      // Nothing is known just now; what was known stays on the screen.
      done,
    );
  }, []);

  return [value, now, setValue];
}

export function usePoll<T>(ask: () => Promise<T>, every = 1000): [T | null, () => void] {
  const busy = useRef(false);
  // A tick that finds the last one unanswered is let go, not queued.
  const [value, now] = useAsk(() => {
    busy.current = true;
    return ask().finally(() => {
      busy.current = false;
    });
  });

  useEffect(() => {
    const tick = () => {
      if (document.visibilityState === 'visible' && !busy.current) now();
    };
    tick();
    const timer = setInterval(tick, every);
    document.addEventListener('visibilitychange', tick);
    return () => {
      clearInterval(timer);
      document.removeEventListener('visibilitychange', tick);
    };
  }, [every, now]);

  return [value, now];
}
