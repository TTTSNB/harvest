// Transaction detail (W3 section 7): not built yet. `back` returns to the screen it was opened from.
import { NotReady } from '../NotReady';
import type { ScreenId } from '../../shell/Rail';
import type { ScreenProps } from '../props';

export function Detail({ from }: ScreenProps & { charge: string; from: ScreenId; back: () => void }) {
  return <NotReady screen={from} />;
}
