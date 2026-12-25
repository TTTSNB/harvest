// E18 (docs/specs/W3-help.md section 10, task H6): "How it works" at the smallest window, 1024 by 700. Nothing is cut
// off, nothing scrolls sideways, and every question in the list opens: its answer is under it, its heading is where
// the keyboard stands and in the window. Shared by `walk.mjs` (the installed app) and `standin.mjs` (a Mac).
import assert from 'node:assert/strict';
import { setTimeout as sleep } from 'node:timers/promises';
import { overflowing } from './fit.mjs';

/** What of the page is cut off by its own box or stands outside the window. Names of elements only. */
const cutOff = (page) =>
  page.evaluate(() => {
    const root = document.querySelector('.screen.help');
    if (!root) return ['no .screen.help'];
    const bad = [];
    for (const el of root.querySelectorAll('*')) {
      const box = el.getBoundingClientRect();
      if (!box.width && !box.height) continue;
      const label = `${el.tagName}.${el.getAttribute('class') ?? ''}`;
      if (box.left < -0.5 || box.right > window.innerWidth + 0.5) bad.push(`${label} stands outside the window`);
      if (!(el instanceof HTMLElement)) continue;
      const style = getComputedStyle(el);
      const clips = ['hidden', 'clip'].some((v) => style.overflowX === v || style.overflowY === v);
      if ((clips || style.textOverflow === 'ellipsis') && (el.scrollWidth > el.clientWidth + 1 || (clips && el.scrollHeight > el.clientHeight + 1))) bad.push(`${label} is cut off`);
    }
    return bad;
  });

export async function howItWorks(page) {
  await page.setViewportSize({ width: 1024, height: 700 });
  await page.getByRole('navigation', { name: 'Main' }).getByRole('button', { name: /^How it works/ }).click();
  await page.getByRole('heading', { level: 1, name: 'How it works' }).waitFor();
  await sleep(300);
  assert.deepEqual(await overflowing(page), [], 'How it works is too wide at 1024 by 700');
  assert.deepEqual(await cutOff(page), [], 'something of How it works is cut off at 1024 by 700');
  const asked = await page.locator('nav.how-index button').allInnerTexts();
  const ids = await page.locator('section[data-how]').evaluateAll((all) => all.map((s) => s.getAttribute('data-how')));
  assert.ok(asked.length > 0, 'the list of questions is empty');
  assert.equal(asked.length, ids.length, `${asked.length} questions in the list, ${ids.length} answers on the page`);
  for (const [i, id] of ids.entries()) {
    await page.locator('nav.how-index button').nth(i).click();
    const section = page.locator(`section[data-how="${id}"]`);
    await sleep(150);
    const seen = await section.evaluate((s) => {
      const head = s.querySelector('h2');
      const top = head.getBoundingClientRect().top;
      const main = document.querySelector('main');
      return {
        focused: document.activeElement === head,
        inWindow: top >= 0 && top < window.innerHeight,
        question: head.textContent.trim(),
        answer: [...s.children].filter((c) => c !== head).map((c) => c.textContent.trim()).join(' ').length,
        sideways: (main?.scrollLeft ?? 0) + document.documentElement.scrollLeft,
      };
    });
    assert.ok(seen.focused, `question ${i + 1} does not take the focus to its answer`);
    assert.ok(seen.inWindow, `question ${i + 1} does not bring its answer into the window`);
    assert.ok(seen.answer > 0, `question ${i + 1} has no answer under it`);
    assert.equal(seen.sideways, 0, `question ${i + 1} scrolled the page sideways`);
    assert.equal(seen.question, asked[i].trim(), `question ${i + 1} is not the one the list names`);
  }
  assert.deepEqual(await overflowing(page), [], 'How it works is too wide after the questions were opened');
  await page.setViewportSize({ width: 1280, height: 720 });
  return `${ids.length} questions: no sideways scroll, nothing cut off at 1024 by 700; each opens its own answer with the focus on it`;
}
