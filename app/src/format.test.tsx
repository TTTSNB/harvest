// W3 6a: money as he reads it, sums in whole cents, the preview of a split, and days and times.
import { afterAll, beforeAll, describe, expect, it } from 'vitest';
import { cents, dateOf, dollars, money, moment, printed, share, shownAmount, sum } from './format';

describe('money', () => {
  it('is added in whole cents only', () => {
    expect([cents('1234.50'), cents('-0.07'), cents('3'), cents('0.5')]).toEqual([123450, -7, 300, 50]);
    expect(sum(['0.10', '0.20'])).toBe(30);
    expect(sum(Array(1000).fill('0.01'))).toBe(1000);
    expect(sum([])).toBe(0);
    expect([dollars(123456789), dollars(-5), dollars(0)]).toEqual(['$1,234,567.89', '-$0.05', '$0.00']);
  });

  it('is never minus nothing', () => {
    expect([money('-0.00'), money('-0'), money('-0.05')]).toEqual(['$0.00', '$0.00', '-$0.05']);
  });

  it('is shown paid out plain and received with a plus, the other way round than the records', () => {
    expect(shownAmount('12.50')).toEqual({ text: '$12.50', spoken: '$12.50' });
    expect(shownAmount('-1012.50')).toEqual({ text: '+$1,012.50', spoken: '$1,012.50 received' });
    expect(shownAmount('-12.50', true)).toEqual({ text: '$12.50', spoken: '$12.50 received' });
    expect(shownAmount('0.00')).toEqual({ text: '$0.00', spoken: '$0.00' });
  });

  // The same arithmetic as `share` of `filing/change.rs`: half away from zero, on the amount without
  // its sign.
  it.each([
    [61240, 5000, 30620], [1, 5000, 1], [-1, 5000, -1], [101, 5000, 51], [-101, 5000, -51],
    [1234, 1, 0], [10000, 9999, 9999], [333, 3333, 111], [0, 5000, 0],
  ])('takes of %i cents the share %i', (amount, hundredths, part) => {
    expect(share(amount, hundredths)).toBe(part);
  });
});

describe('days and times from seconds', () => {
  const zone = process.env.TZ;
  beforeAll(() => {
    process.env.TZ = 'UTC';
  });
  afterAll(() => {
    process.env.TZ = zone;
  });

  it('are printed by one function', () => {
    const at = Date.UTC(2031, 2, 9, 0, 5) / 1000;
    expect(printed(at)).toBe('Mar 9, 2031');
    expect(printed(at, true)).toBe('Mar 9, 2031 at 12:05 AM');
    expect([dateOf(at), moment(at)]).toEqual([printed(at), printed(at, true)]);
    expect(printed(Date.UTC(2031, 11, 1, 15, 30) / 1000, true)).toBe('Dec 1, 2031 at 3:30 PM');
  });
});
