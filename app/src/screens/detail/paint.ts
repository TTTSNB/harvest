// The one place that draws into a canvas, so that the screens' tests can stand something else there.
import type { Picture } from '../../pageIpc';

/** The picture goes on as it is: the canvas is sized in CSS apart from its pixels, so the digits stay sharp. */
export function paint(canvas: HTMLCanvasElement, picture: Picture): void {
  canvas.width = picture.width;
  canvas.height = picture.height;
  canvas.getContext('2d')?.putImageData(new ImageData(picture.pixels, picture.width, picture.height), 0, 0);
}
