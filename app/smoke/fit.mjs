// E10: nothing scrolls sideways at 1024 by 700 and at 512 by 700, and Tab reaches every button.
// Shared by `walk.mjs` and `standin.mjs`.
import assert from 'node:assert/strict';
import { setTimeout as sleep } from 'node:timers/promises';

// Every element that is wider than the window, or scrolls sideways itself.
export const overflowing = (page) =>
  page.evaluate(() => {
    const all = [document.documentElement, ...document.querySelectorAll('body, body *')];
    return all
      .filter((el) => {
        const { overflowX } = getComputedStyle(el);
        const scrolls = el === document.documentElement || overflowX === 'auto' || overflowX === 'scroll';
        const outside = el.getClientRects().length > 0 && el.getBoundingClientRect().right > window.innerWidth + 0.5;
        return (scrolls && el.scrollWidth > el.clientWidth) || outside;
      })
      .map((el) => `${el.tagName}.${el.getAttribute('class')}`);
  });

// Table cells whose text is wider than the cell, so that it lies over the text beside it (seen on 2026-12-28: eleven
// times "Missing" in a row of twelve months, at the size in which HARVEST opens).
export const squeezed = (page) =>
  page.evaluate(() =>
    [...document.querySelectorAll('td, th')]
      .filter((cell) => {
        if (!cell.getClientRects().length) return false;
        // Cut off with three dots: that lies over nothing.
        const cut = (el) => getComputedStyle(el).overflowX !== 'visible';
        if (cut(cell) || [...cell.querySelectorAll('*')].some(cut)) return false;
        const text = document.createRange();
        text.selectNodeContents(cell);
        const box = cell.getBoundingClientRect();
        return [...text.getClientRects()].some((r) => r.width > 0 && (r.right > box.right + 0.5 || r.left < box.left - 0.5));
      })
      .map((cell) => `${cell.textContent.trim().slice(0, 40)} (${cell.getAttribute('class')})`),
  );

async function cells(page, what, width) {
  const found = await squeezed(page);
  assert.deepEqual(found, [], `${what}: text lies over the next cell at ${width} wide: ${found.slice(0, 5).join('; ')}`);
}

async function tabs(page) {
  await page.evaluate(() => {
    document.activeElement?.blur();
    const dialog = document.querySelector('[role=dialog][aria-modal=true]');
    // A button in a part that is folded shut has a place, and is not to be reached.
    const folded = (el) => !!el.closest('details:not([open])') && !el.closest('summary');
    const shown = (el) => el.getClientRects().length > 0 && !folded(el) && getComputedStyle(el).visibility !== 'hidden' && !el.closest('[aria-hidden=true], [inert]');
    window.wanted = [...(dialog ?? document).querySelectorAll('button')].filter((b) => !b.disabled && shown(b));
    window.wanted.forEach((b, i) => b.setAttribute('data-smoke-tab', String(i)));
  });
  const names = await page.evaluate(() => window.wanted.map((b) => (b.getAttribute('aria-label') || b.textContent).trim().slice(0, 40)));
  const reached = new Set();
  for (let i = 0; i < names.length + 40 && reached.size < names.length; i += 1) {
    await page.keyboard.press('Tab');
    const at = await page.evaluate(() => document.activeElement?.getAttribute('data-smoke-tab') ?? null);
    if (at !== null) reached.add(Number(at));
  }
  await page.evaluate(() => document.querySelectorAll('[data-smoke-tab]').forEach((b) => b.removeAttribute('data-smoke-tab')));
  const missed = names.filter((_, i) => !reached.has(i));
  assert.deepEqual(missed, [], `Tab does not reach: ${missed.join('; ')}`);
  return names.length;
}

export async function sizes(page, what) {
  const buttons = [];
  for (const width of [1920, 1440, 1280, 1241, 1100, 900, 761]) {
    await page.setViewportSize({ width, height: 720 });
    await sleep(100);
    await cells(page, what, width);
  }
  for (const width of [1024, 512]) {
    await page.setViewportSize({ width, height: 700 });
    await sleep(300);
    assert.deepEqual(await overflowing(page), [], `${what} is too wide at ${width} by 700`);
    await cells(page, what, width);
    buttons.push(await tabs(page));
  }
  await page.setViewportSize({ width: 1280, height: 720 });
  return `${what}: no sideways scroll at 1024 and 512 wide, Tab reaches all ${buttons[0]} and ${buttons[1]} buttons`;
}

