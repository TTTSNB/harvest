// The question about an inbox folder that a cloud copies (W3-export 6.1, in words for the inbox). The app
// kept the folder he picked, since the page holds no path: "Use it anyway" only says yes to it.
import type { System } from '../../ipc';
import { TEXT, codeText } from '../../messages';

const T = TEXT.settings;

export function CloudQuestion({ service, system, yes, another }: { service: string; system: System; yes: () => void; another: () => void }) {
  return (
    <div className="notice flush" role="alertdialog" aria-label={T.askedTitle}>
      <p>{codeText('place_synced', system).replace('{service}', service)}</p>
      <div className="buttons">
        <button type="button" className="button small" onClick={yes}>
          {T.useAnyway}
        </button>
        <button type="button" className="button small" onClick={another}>
          {T.chooseAnother}
        </button>
      </div>
    </div>
  );
}
