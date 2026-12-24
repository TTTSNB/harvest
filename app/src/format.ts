// Dates and figures as he reads them.
import { longDate } from './messages';

const day = (d: Date) => ({ year: d.getFullYear(), month: d.getMonth() + 1, day: d.getDate() });

/** A moment given in seconds since 1970, in this computer's time. */
export const dateOf = (seconds: number) => longDate(day(new Date(seconds * 1000)));

export function moment(seconds: number): string {
  const at = new Date(seconds * 1000);
  const hour = at.getHours() % 12 || 12;
  return `${longDate(day(at))} at ${hour}:${String(at.getMinutes()).padStart(2, '0')} ${at.getHours() < 12 ? 'AM' : 'PM'}`;
}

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
  return `${amount.startsWith('-') ? '-' : ''}$${whole.replace(/\B(?=(\d{3})+$)/g, ',')}.${cents}`;
}
