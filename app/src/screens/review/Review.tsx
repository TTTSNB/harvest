// Needs review (W3 sections 3 to 5): not built yet.
import { NotReady } from '../NotReady';
import type { ScreenProps } from '../props';

export function Review(_: ScreenProps) {
  return <NotReady screen="review" />;
}
