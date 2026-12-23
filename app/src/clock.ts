// The only file that asks the machine for the date. Tests put their own in the provider.
import { createContext, useContext } from 'react';

export type Day = { year: number; month: number; day: number };

export function today(): Day {
  const now = new Date();
  return { year: now.getFullYear(), month: now.getMonth() + 1, day: now.getDate() };
}

export const Clock = createContext<() => Day>(today);
export const useToday = (): Day => useContext(Clock)();
