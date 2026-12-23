// @vitest-environment node
// U5: what `npm run build` wrote loads nothing from outside and carries its own fonts.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';

const dist = join(__dirname, '..', 'dist');
const files = (dir: string): string[] =>
  !existsSync(dir) ? [] : readdirSync(dir, { withFileTypes: true }).flatMap((e) => (e.isDirectory() ? files(join(dir, e.name)) : [join(dir, e.name)]));

describe('U5: the built front end', () => {
  const all = files(dist);
  const pages = all.filter((f) => /\.(html|css)$/.test(f));

  it('was built', () => {
    expect(pages.some((f) => f.endsWith('index.html'))).toBe(true);
    expect(pages.some((f) => f.endsWith('.css'))).toBe(true);
  });

  it('loads nothing from an outside address and nothing as a data address', () => {
    let checked = 0;
    for (const file of pages) {
      const text = readFileSync(file, 'utf8');
      const addresses = [...text.matchAll(/(?:src|href)\s*=\s*["']?([^"'\s>]+)|url\(\s*["']?([^"')]+)|@import\s+["']([^"']+)/g)].map((m) => m[1] ?? m[2] ?? m[3]);
      for (const address of addresses) expect(address, file).not.toMatch(/^([a-z][a-z0-9+.-]*:|\/\/)/i);
      checked += addresses.length;
    }
    // The fonts and panels at the least: a check that saw nothing proves nothing.
    expect(checked).toBeGreaterThan(8);
  });

  it('has the woff2 files of all three fonts and the four panels', () => {
    for (const font of ['federo', 'inter', 'ibm-plex-mono']) {
      expect(all.some((f) => f.includes(`${font}-latin`) && f.endsWith('.woff2')), font).toBe(true);
    }
    for (const season of ['spring', 'summer', 'autumn', 'winter']) {
      expect(all.some((f) => new RegExp(`${season}-[\\w-]+\\.jpg$`).test(f)), season).toBe(true);
    }
  });
});
