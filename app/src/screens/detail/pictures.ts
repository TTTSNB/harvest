// Where the pictures of pages come from (W3 section 11): asked once each, however often the screen
// asks, and the last few kept. A failed look is not kept.
import { pageImage, type Picture } from '../../pageIpc';
import type { Refusal } from '../../ipc';
import { PictureCache } from './spots';

export type Look = Picture | Refusal;

export class Pictures {
  private kept = new PictureCache();
  private pending = new Map<string, Promise<Look>>();

  private key = (document: string, page: number, width: number) => `${document} ${page} ${width}`;

  /** What is kept already, and so is shown at once. */
  cached(document: string, page: number, width: number): Picture | undefined {
    return this.kept.get(this.key(document, page, width));
  }

  /** The picture, from what is kept, from the look that is under way, or from a new one. */
  load(document: string, page: number, width: number): Promise<Look> {
    const key = this.key(document, page, width);
    const kept = this.kept.get(key);
    if (kept) return Promise.resolve(kept);
    const going = this.pending.get(key);
    if (going) return going;
    const look = pageImage(document, page, width).catch((): Refusal => ({ code: 'fault' })).then((got) => {
      this.pending.delete(key);
      if (!('code' in got)) this.kept.put(key, got);
      return got;
    });
    this.pending.set(key, look);
    return look;
  }
}
