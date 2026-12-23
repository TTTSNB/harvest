import { TEXT } from '../messages';
import { Heading } from '../shell/Frame';
import type { ScreenId } from '../shell/Rail';

export function NotReady({ screen }: { screen: ScreenId }) {
  return (
    <div className="screen">
      <Heading>{TEXT.screens[screen]}</Heading>
      <p className="muted">{TEXT.notReady}</p>
    </div>
  );
}
