// Prints guide.html to HARVEST-guide.pdf (US Letter) with the Chrome of this Mac:
//   node docs/guide/print.mjs
// Says FAULT and ends with 1 if a page is too full, a word stands outside its page or drawing, a picture is
// missing, something is loaded from elsewhere, or there are more than ten pages.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { chromium } from '../../app/node_modules/playwright-core/index.mjs';

const HERE = import.meta.dirname;
const PDF = join(HERE, 'HARVEST-guide.pdf');
const browser = await chromium.launch({ executablePath: '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome' });
const faults = [];
try {
  const page = await browser.newPage({ viewport: { width: 1000, height: 1200 } });
  page.on('request', (r) => /^(file|data):/.test(r.url()) || faults.push(`loads ${r.url()}`));
  page.on('requestfailed', (r) => faults.push(`missing ${r.url().split('/').at(-1)}`));
  await page.emulateMedia({ media: 'print' });
  await page.goto(pathToFileURL(join(HERE, 'guide.html')).href);
  await page.evaluate(() => document.fonts.ready);
  const pages = await page.evaluate(() =>
    [...document.querySelectorAll('.page')].map((el, n) => {
      const found = [];
      const box = el.getBoundingClientRect();
      const body = el.querySelector('.body');
      // What is left between the parts of a page, in points: too little is crowded, too much is empty.
      let gap = null;
      if (body) {
        const used = [...body.children].reduce((sum, child) => sum + child.getBoundingClientRect().height, 0);
        gap = Math.round((((body.clientHeight - used) / (body.children.length - 1)) * 3) / 4);
        if (gap < 10 || gap > 38) found.push(`${gap} pt between its parts (10 to 38)`);
      }
      for (const img of el.querySelectorAll('img')) if (!img.naturalWidth) found.push(`no picture ${img.getAttribute('src')}`);
      for (const text of el.querySelectorAll('svg text')) {
        const [t, s] = [text.getBoundingClientRect(), text.closest('svg').getBoundingClientRect()];
        if (t.left < s.left - 1 || t.right > s.right + 1 || t.top < s.top - 1 || t.bottom > s.bottom + 1) found.push(`outside its drawing: ${text.textContent}`);
      }
      for (const child of el.querySelectorAll('p, li, td, th, h1, h2, img')) {
        const c = child.getBoundingClientRect();
        if (c.right > box.right - 40 || c.left < box.left + 40) found.push(`near the edge: ${child.textContent.slice(0, 30)}`);
      }
      return { n: n + 1, gap, found };
    }),
  );
  for (const p of pages) {
    console.log(`page ${p.n}${p.gap === null ? '' : `: ${p.gap} pt between its parts`}`);
    faults.push(...p.found.map((f) => `page ${p.n}: ${f}`));
  }
  await page.pdf({ path: PDF, width: '8.5in', height: '11in', printBackground: true, preferCSSPageSize: true, tagged: true, outline: true });
  const sheets = (readFileSync(PDF, 'latin1').match(/\/Type\s*\/Page\b/g) ?? []).length;
  if (sheets !== pages.length || sheets > 10) faults.push(`${sheets} pages printed, ${pages.length} written`);
  console.log(`${sheets} pages, HARVEST-guide.pdf`);
} finally {
  await browser.close();
}
for (const fault of faults) console.log(`FAULT ${fault}`);
process.exitCode = faults.length ? 1 : 0;
