// Where a printed line lies on its page, how wide a picture is asked for, and which pictures are
// kept (W3 sections 7.1 and 11). All of it is plain arithmetic, so that it is tested without a screen.
import type { OnFile, Spot } from '../../detailIpc';
import type { Picture } from '../../pageIpc';

export type Zoom = 'fit' | 'large' | 'larger';
export const ZOOMS: Zoom[] = ['fit', 'large', 'larger'];
/** Of the width that fits the frame. */
export const FACTOR: Record<Zoom, number> = { fit: 1, large: 1.5, larger: 2 };

/** The core draws no page wider than this, whatever is asked. */
const WIDEST = 2000;

/** Widths are asked for in steps, so that a window being dragged does not ask for a picture at every pixel. */
const STEP = 100;

/** The width to ask for: what is shown, in CSS pixels, times the pixels the screen has for each,
    rounded up to the next step. */
export const askedWidth = (shown: number, zoom: Zoom, ratio: number) =>
  Math.min(WIDEST, Math.max(STEP, Math.ceil((shown * FACTOR[zoom] * ratio) / STEP) * STEP));

export type Mark = { left: string; top: string; width: string; height: string };

const percent = (part: number, whole: number) => `${Number(((part / whole) * 100).toFixed(3))}%`;

/** A box in hundredths of a point as a share of the page, which is what lets it lie in the same
    place at any size. A box that reaches past the page is cut at its edge. `null`: the page has no size. */
export function markOf([left, top, right, bottom]: [number, number, number, number], { pageWidth, pageHeight }: Pick<Picture, 'pageWidth' | 'pageHeight'>): Mark | null {
  if (pageWidth <= 0 || pageHeight <= 0) return null;
  const within = (n: number, most: number) => Math.min(most, Math.max(0, n));
  const [l, r] = [within(left, pageWidth), within(right, pageWidth)];
  const [t, b] = [within(top, pageHeight), within(bottom, pageHeight)];
  return { left: percent(l, pageWidth), top: percent(t, pageHeight), width: percent(Math.max(0, r - l), pageWidth), height: percent(Math.max(0, b - t), pageHeight) };
}

/** The rings drawn round a marked box, in CSS pixels. They are outlines, so they lie outside the box
    (a border would lie over the print): `offset` is the clear space between print and ring. */
export const RING = { line: { width: 2, offset: 1 }, amount: { width: 2, offset: 1 } } as const;

/** The pointer stands left of the page, in the gutter that the frame keeps for it, level with the line:
    there is no print there at any zoom. All in CSS pixels. */
export const POINTER = { width: 64, height: 18, gap: 6 } as const;
export const GUTTER = POINTER.width + POINTER.gap + 4;

export type Rect = { left: number; top: number; right: number; bottom: number };

/** A mark as a box in CSS pixels on a frame of this size. */
export function rectOf(mark: Mark, frame: { width: number; height: number }): Rect {
  const of = (share: string, whole: number) => (parseFloat(share) / 100) * whole;
  const left = of(mark.left, frame.width);
  const top = of(mark.top, frame.height);
  return { left, top, right: left + of(mark.width, frame.width), bottom: top + of(mark.height, frame.height) };
}

/** Where the pointer of a mark stands on a frame of this size: left of the page, level with the box's middle. */
export function pointerRect(mark: Mark, frame: { width: number; height: number }): Rect {
  const box = rectOf(mark, frame);
  const middle = (box.top + box.bottom) / 2;
  const right = -POINTER.gap;
  return { left: right - POINTER.width, top: middle - POINTER.height / 2, right, bottom: middle + POINTER.height / 2 };
}

/** The mark's left edge as a share of the frame, which the style turns into pixels with container units. */
export const reachOf = (mark: Mark) => Number((parseFloat(mark.left) / 100).toFixed(5));

export const pageOf = (spot: Spot | undefined): number | null => (spot && 'page' in spot ? spot.page : null);

/** The page with the printed line, else with the amount, else the first. */
export const startPage = (file: OnFile): number => pageOf(file.whole) ?? pageOf(file.amount_at) ?? 1;

const MB = 1024 * 1024;

/** The pictures of pages that were drawn: at most three, or 48 MB, whichever is less. What was used
    longest ago goes first, and a picture that alone is over the limit stays while it is the one in view. */
export class PictureCache {
  private pictures = new Map<string, Picture>();
  constructor(
    private count = 3,
    private bytes = 48 * MB,
  ) {}

  get(key: string): Picture | undefined {
    const found = this.pictures.get(key);
    if (found) {
      this.pictures.delete(key);
      this.pictures.set(key, found);
    }
    return found;
  }

  put(key: string, picture: Picture): void {
    this.pictures.delete(key);
    this.pictures.set(key, picture);
    const size = () => [...this.pictures.values()].reduce((n, p) => n + p.pixels.byteLength, 0);
    while (this.pictures.size > 1 && (this.pictures.size > this.count || size() > this.bytes)) {
      this.pictures.delete(this.pictures.keys().next().value!);
    }
  }

  keys(): string[] {
    return [...this.pictures.keys()];
  }
}
