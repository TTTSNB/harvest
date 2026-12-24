// Dates and figures as he reads them.
import { longDate } from './messages';

const day = (d: Date) => ({ year: d.getFullYear(), month: d.getMonth() + 1, day: d.getDate() });

/** A day, and with `time` the time of day, from seconds since 1970, in this computer's time. */
export function printed(seconds: number, time = false): string {
  const at = new Date(seconds * 1000);
  if (!time) return longDate(day(at));
  return `${longDate(day(at))} at ${at.getHours() % 12 || 12}:${String(at.getMinutes()).padStart(2, '0')} ${at.getHours() < 12 ? 'AM' : 'PM'}`;
}

export const dateOf = (seconds: number) => printed(seconds);
export const moment = (seconds: number) => printed(seconds, true);

export const daysSince = (seconds: number) => Math.floor((Date.now() / 1000 - seconds) / 86_400);

const parts = (iso: string) => {
  const [year, month, date] = iso.split('-').map(Number);
  return { year, month, day: date };
};
export const isoDate = (iso: string) => longDate(parts(iso));

export function periodText([from, to]: [string, string]): string {
  const [a, b] = [parts(from), parts(to)];
  return a.year === b.year ? `${longDate(a).replace(`, ${a.year}`, '')} to ${longDate(b)}` : `${longDate(a)} to ${longDate(b)}`;
}

/** An amount as the records give it, `-1234.50`. */
export function money(amount: string): string {
  const [whole, cents = '00'] = amount.replace('-', '').split('.');
  // Never minus nothing.
  return `${amount.startsWith('-') && /[1-9]/.test(amount) ? '-' : ''}$${whole.replace(/\B(?=(\d{3})+$)/g, ',')}.${cents}`;
}

// Sums are made in whole cents: a fraction of a dollar has no exact binary number.
export function cents(amount: string): number {
  const [whole, part = ''] = amount.replace('-', '').split('.');
  return (amount.startsWith('-') ? -1 : 1) * (Number(whole) * 100 + Number(part.padEnd(2, '0').slice(0, 2)));
}

export function dollars(total: number): string {
  const left = Math.abs(total);
  return money(`${total < 0 ? '-' : ''}${Math.floor(left / 100)}.${String(left % 100).padStart(2, '0')}`);
}

export const sum = (amounts: string[]) => amounts.reduce((total, amount) => total + cents(amount), 0);

/** The business part of an amount in cents, the percent in hundredths, as the app works it out:
    half away from zero, on the amount without its sign. For the preview of a split only. */
export const share = (amount: number, hundredths: number) => Math.sign(amount) * Math.floor((Math.abs(amount) * hundredths + 5_000) / 10_000);

/** A payment's amount as he thinks of it. The records give money received a minus; he reads a plus,
    or nothing where the heading already says income. */
export function shownAmount(amount: string, income = false): { text: string; spoken: string } {
  const value = cents(amount);
  const plain = dollars(Math.abs(value));
  if (value >= 0) return { text: plain, spoken: plain };
  return { text: income ? plain : `+${plain}`, spoken: `${plain} received` };
}
