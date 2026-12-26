import { useEffect, useState } from 'react';
import { TEXT } from '../messages';
import { Frame } from '../shell/Frame';

/** True once `on` has been true for a second: a normal start answers sooner and shows nothing. */
export function useSlow(on: boolean): boolean {
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    if (!on) {
      setSlow(false);
      return;
    }
    const timer = setTimeout(() => setSlow(true), 1000);
    return () => clearTimeout(timer);
  }, [on]);
  return slow;
}

/** The screen at a start that has not answered for a second. */
export function Opening() {
  return (
    <Frame season="winter">
      <div>
        <p className="lead" role="status">
          {TEXT.opening}
        </p>
      </div>
    </Frame>
  );
}
