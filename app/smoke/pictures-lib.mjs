// What `pictures.mjs` takes pictures with: the rules that do not need Windows, so that a test can hold them.
// All data in the pictures is invented (`synth --family`).
import { mkdirSync, statSync } from 'node:fs';
import { join } from 'node:path';

/** One window: 1280 by 800 CSS pixels, twice as many in the file. */
export const WINDOW = { width: 1280, height: 800, scale: 2 };

/** The pictures of the download page, and the four of the guide, each with the name it is saved under. */
export const SITE = ['overview', 'documents', 'review', 'detail', 'export', 'settings-backup', 'how-it-works'];
export const GUIDE = ['documents', 'backup', 'review', 'export'];

/** The day the pages believe it is: after 1 January, so that the tax year offered is the one of the household. In the evening of the
    day `pictures.ps1` sets for the machine, so that what the program stamped that morning is never in the future of the page. */
export const FIXED = new Date(2026, 0, 20, 23, 0);

/** The widest share of money that is sorted before the pictures, and the least. */
export const SORTED = { least: 70, most: 85 };

const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const LONG = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];

/** Every way the program writes a day that it took a picture on: `Dec 5, 2026`, an export's `Dec 5 2026`, `2026-12-05`. */
export function dayWords(day) {
  const [y, m, d] = [day.getFullYear(), day.getMonth(), day.getDate()];
  const padded = String(d).padStart(2, '0');
  return [...new Set([
    `${MONTHS[m]} ${d}, ${y}`, `${MONTHS[m]} ${d} ${y}`, `${LONG[m]} ${d}, ${y}`, `${MONTHS[m]} ${padded}, ${y}`,
    `${y}-${String(m + 1).padStart(2, '0')}-${padded}`,
  ])];
}

/** The days that name when a picture was taken: the day the run began, and the one before it (a run across midnight). */
export function realDays(began = new Date()) {
  return [...dayWords(began), ...dayWords(new Date(began.getTime() - 86_400_000))];
}

/** Which of `words` stand in `text`. */
export const findIn = (text, words) => words.filter((word) => word && text.toLowerCase().includes(word.toLowerCase()));

/** What the user name of this machine would show: it is never in a picture. */
export function userWords(env = process.env) {
  const home = (env.USERPROFILE ?? env.HOME ?? '').split(/[\\/]/).filter(Boolean).at(-1);
  return [...new Set([env.USERNAME, env.USER, home].filter((name) => name && name.length > 2))];
}

/**
 * The only thing that takes a picture. It refuses until Overview has shown (`shown()`), so that nothing of the set-up,
 * the recovery sheet and its words above all, is ever in a file. `page` gives `shoot(file, clip)` and `textIn(clip)`.
 */
export class Camera {
  constructor({ page, out, days = realDays(), users = userWords() }) {
    Object.assign(this, { page, out, days, users, seen: false, made: [] });
    mkdirSync(out, { recursive: true });
  }

  /** Overview is on the screen: pictures may be taken from here on. */
  shown() {
    this.seen = true;
  }

  /** One picture of `clip` (CSS pixels of the window), saved as `<group>/<name>.png`, with what its text says of the day. */
  async shoot(group, name, clip) {
    if (!this.seen) throw new Error(`no picture may be taken before Overview shows (${group}/${name})`);
    const folder = join(this.out, group);
    mkdirSync(folder, { recursive: true });
    const file = join(folder, `${name}.png`);
    // Looked at first: the text of what is cut, as the window holds it now.
    const text = await this.page.textIn(clip);
    await this.page.shoot(file, clip);
    const entry = {
      group,
      name,
      file: `${group}/${name}.png`,
      bytes: statSync(file).size,
      clip,
      // What of the picture names the day it was taken, or the person whose machine it was: the picture is then no use.
      named_day: findIn(text, this.days),
      named_user: findIn(text, this.users),
    };
    this.made.push(entry);
    return entry;
  }

  /** The pictures that cannot be used, and why. */
  faults() {
    return this.made.flatMap((p) => [
      ...p.named_day.map((word) => `${p.file} names the day it was taken: "${word}"`),
      ...p.named_user.map((word) => `${p.file} names the user of the machine: "${word}"`),
    ]);
  }

  manifest() {
    return { window: WINDOW, fixed: FIXED.toISOString(), pictures: this.made, faults: this.faults() };
  }
}

/** Which category each shop goes under; a shop that is not here goes under Supplies. A cost unless it is in `INCOME`. */
export const FILING = {
  'PRAIRIE GAS': 'Fuel',
  'GREENFIELD POWER AND LIGHT': 'Utilities',
  'CLEARWATER WATER DEPT': 'Utilities',
  'KESTREL INTERNET': 'Utilities',
  'DUNMORE CLEANING': 'Cleaning',
  'BRIGHT PINE CLEANING SUPPLY': 'Cleaning',
  'MARTA QUILL LINEN SERVICE': 'Cleaning',
  'TOMAS RIDLEY': 'Repairs',
  'EASTSIDE ELECTRIC': 'Repairs',
  'TIDEWATER PLUMBING SUPPLY': 'Repairs',
  'SUNNYBROOK PAINT': 'Repairs',
  'PEARL HOME INSURANCE': 'Insurance and taxes',
  'COUNTY PROPERTY TAX': 'Insurance and taxes',
  'EVERGREEN LAWN CO': 'Grounds',
  'MEADOWVIEW GARDEN CENTER': 'Grounds',
  'SIGNPOST ADS': 'Advertising',
  'STAYWELL BOOKINGS': 'Rent received',
  'LAKESIDE GUEST RENTAL': 'Rent received',
};
export const INCOME = new Set(['Rent received']);
/** Shops that are the house's, not the rental's. */
export const PERSONAL = new Set(['WILLOW AND WREN COFFEE', 'OAKMONT PHARMACY', 'BIRCH LANE BAKERY']);
/** Shops left open on purpose: the question of the review picture is about the first, and a few small ones are what a middle of a year has. */
export const OPEN = new Set(['FIELDWAY MARKET', 'COTTAGE LINENS', 'CITY PARKING', 'CORNERSTONE PRINT SHOP', 'STONEBRIDGE BOOKS']);
/** The shop whose filing becomes a rule, and the one payment that is split. */
export const RULE = 'PRAIRIE GAS';
export const SPLIT = { shop: 'PIERCE ROOFING', share: '60', why: 'The roof covers the rental and the house' };

/** How one shop is answered. `null` for one that stays open. */
export function answerFor(shop) {
  if (OPEN.has(shop)) return null;
  if (shop === SPLIT.shop) return { how: 'split', ...SPLIT };
  if (PERSONAL.has(shop)) return { how: 'personal' };
  const category = FILING[shop] ?? 'Supplies';
  return { how: 'file', category, income: INCOME.has(category), rule: shop === RULE };
}

/** The first shop of the list, in the order the page gives them, that this run is to answer, or null. */
export function nextShop(shops, done) {
  return shops.find((shop) => !done.has(shop) && answerFor(shop) !== null) ?? null;
}
