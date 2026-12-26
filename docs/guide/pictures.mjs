// Makes the pictures of the page, the email and the guide from those of the installed program (W4-release, T9):
//   npm ci --prefix docs/guide && node docs/guide/pictures.mjs <folder with site/ and guide/>
// The one place that knows the cuts. A number is a pixel of the picture as taken, two for each pixel of the screen.
// After it: python3 tools/test_site.py (sizes and names), node docs/guide/print.mjs, and look at each picture.
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { chromium } from 'playwright-core';

const FROM = resolve(process.argv[2] ?? '');
const ROOT = join(import.meta.dirname, '..', '..');
// 0.88 and not 0.9: at 0.9 the packed bytes of one picture held a private word by chance, and the privacy guard stops such a file.
const PAGE = { type: 'image/webp', quality: 0.88, wide: 1952 };
const MAIL = { type: 'image/jpeg', quality: 0.9, wide: 1036 };
const GUIDE = { type: 'image/png' };
// from, to, the cut [left, top, right, bottom] (0 at the right or bottom: to the edge), how
const MADE = [
  ['site/overview.png', 'site/pictures/overview.webp', [0, 0, 0, 0], PAGE],
  ['site/review.png', 'site/pictures/review.webp', [0, 0, 0, 0], PAGE],
  ['site/detail.png', 'site/pictures/detail.webp', [0, 0, 0, 0], PAGE],
  // An email shows them half as wide: without the menu.
  ['site/overview.png', 'site/pictures/email/overview.jpg', [464, 104, 2510, 1110], MAIL],
  ['site/detail.png', 'site/pictures/email/detail.jpg', [488, 840, 1756, 1260], MAIL],
  ['site/export.png', 'site/pictures/email/export.jpg', [464, 104, 2510, 1016], MAIL],
  // Without the menu, so that its words print large enough; the menu is a picture of its own.
  ['guide/documents.png', 'docs/guide/pictures/documents.png', [464, 0, 2266, 808], GUIDE],
  ['guide/documents.png', 'docs/guide/pictures/menu.png', [0, 160, 440, 422], GUIDE],
  ['guide/backup.png', 'docs/guide/pictures/backup.png', [0, 0, 0, 0], GUIDE],
  ['guide/review.png', 'docs/guide/pictures/review.png', [0, 72, 0, 0], GUIDE],
  ['guide/export.png', 'docs/guide/pictures/export.png', [6, 6, 768, 434], GUIDE],
  ['site/detail.png', 'docs/guide/pictures/line.png', [516, 1108, 1540, 1232], GUIDE],
];

// The run that took them says what is wrong with them (a day or a name, a shortened word, a cut row): then none is made.
const { faults } = JSON.parse(readFileSync(join(FROM, 'pictures.json'), 'utf8'));
if (!Array.isArray(faults) || faults.length) {
  console.error(`FAULT the pictures in ${FROM} have faults:\n${(faults ?? ['no list of faults']).join('\n')}`);
  process.exit(1);
}

const browser = await chromium.launch({ channel: 'chrome' });
try {
  const page = await browser.newPage();
  for (const [from, to, cut, how] of MADE) {
    const source = `data:image/png;base64,${readFileSync(join(FROM, from)).toString('base64')}`;
    const { data, w, h } = await page.evaluate(
      async ([source, [left, top, right, bottom], how]) => {
        const image = new Image();
        image.src = source;
        await image.decode();
        const [cw, ch] = [(right || image.width) - left, (bottom || image.height) - top];
        const canvas = document.createElement('canvas');
        canvas.width = how.wide ?? cw;
        canvas.height = Math.round((ch * canvas.width) / cw);
        const ink = canvas.getContext('2d');
        ink.imageSmoothingQuality = 'high';
        ink.drawImage(image, left, top, cw, ch, 0, 0, canvas.width, canvas.height);
        return { data: canvas.toDataURL(how.type, how.quality).split(',')[1], w: canvas.width, h: canvas.height };
      },
      [source, cut, how],
    );
    const bytes = Buffer.from(data, 'base64');
    mkdirSync(dirname(join(ROOT, to)), { recursive: true });
    writeFileSync(join(ROOT, to), bytes);
    console.log(`${to}  ${w} by ${h}, ${Math.round(bytes.length / 1024)} KB`);
  }
} finally {
  await browser.close();
}
