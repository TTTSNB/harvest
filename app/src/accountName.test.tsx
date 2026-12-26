// The name of an account wherever a person reads it: one function (accountName.ts). Every name is invented.
import { describe, expect, it } from 'vitest';
import { accountNamed, accountNames, nameOf, UNNAMED } from './accountName';

describe('the name of an account', () => {
  it('is what he called it, with its ending, once', () => {
    expect(nameOf({ name: 'Checking', ending: '4417' })).toBe('Checking 4417');
    expect(nameOf({ name: 'Checking 4417', ending: '4417' })).toBe('Checking 4417');
    expect(nameOf({ name: 'Savings', ending: null })).toBe('Savings');
  });

  it('is the kind of paper in the words of the Export screen where he has not named it', () => {
    expect(nameOf({ name: null, ending: '5521', layout: 'two-date-card' })).toBe('Card 5521');
    expect(nameOf({ name: null, ending: '4417', layout: 'bank-list' })).toBe('Bank account 4417');
    expect(nameOf({ name: null, ending: null, layout: 'app-month' })).toBe('Payment app');
  });

  it('is its ending, or in the last place says plainly that it is unnamed, never "An account"', () => {
    expect(nameOf({ name: null, ending: '8820', layout: null })).toBe('account ending 8820');
    expect(nameOf({ name: null, ending: null, layout: null })).toBe(UNNAMED);
    expect(UNNAMED).not.toMatch(/^An account$/i);
    expect(accountNamed([], 'urn:x')).toBe(UNNAMED);
    expect(accountNamed(null, undefined)).toBe(UNNAMED);
  });

  it('tells two accounts of one name apart by their number in the list, and only then', () => {
    const accounts = [
      { id: 'a', name: null, ending: null, layout: 'app-list' },
      { id: 'b', name: null, ending: null, layout: 'app-month' },
      { id: 'c', name: 'Checking', ending: '4417', layout: null },
    ];
    expect([...accountNames(accounts).values()]).toEqual(['Payment app (1)', 'Payment app (2)', 'Checking 4417']);
    expect(accountNamed(accounts, 'b')).toBe('Payment app (2)');
    expect(accountNamed(accounts.slice(1), 'b')).toBe('Payment app');
  });
});
