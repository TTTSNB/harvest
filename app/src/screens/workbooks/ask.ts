// What his past workbooks ask, worked out from `past()` alone. No amount of a workbook is here.
import type { BookLine, HeadingLine, PastView } from '../../ipc';

/** A workbook that is still waiting for a year of his: it is his own word, and he has none yet. */
export const unsettled = (book: BookLine) => book.year === undefined && !book.not_mine;

/** A heading he has not answered: only these are a question. */
export const unanswered = (line: HeadingLine) => line.said === undefined;

/** Whether there is anything to ask. */
export const asksOf = (past: PastView): boolean => past.books.some(unsettled) || past.headings.some(unanswered) || past.again.length > 0;

/** "2019, 2020 and 2021". */
export const joined = (all: (string | number)[]): string => (all.length > 1 ? `${all.slice(0, -1).join(', ')} and ${all.at(-1)}` : String(all[0] ?? ''));

/** What a workbook's year is when he has said nothing: the proposal, and where the app says it comes from. */
export type Proposal = { year: number; from?: 'name' | 'dates' } | null;
export function proposalOf(book: BookLine): Proposal {
  if (book.proposed === undefined) return null;
  return { year: book.proposed, from: book.proposed_from };
}

/** What a heading is to mean, as one text that a choice can hold. */
export const OWN = (id: string) => `category:${id}`;
export const NEW = (name: string) => `new:${name}`;
export const NONE = 'none';
/** Left for now: nothing is stored for it. */
export const LATER = 'later';

/** The choice that his answer stands for. */
export const saidChoice = (line: HeadingLine): string => (!line.said ? '' : 'category' in line.said ? OWN(line.said.category) : NONE);

/** The choice a proposal stands for. `as`: the choice of another heading of the same screen. */
export function proposedChoice(line: HeadingLine, lines: HeadingLine[], seen: string[] = []): string {
  const p = line.proposed;
  if (!p) return '';
  if ('category' in p) return OWN(p.category);
  if ('new' in p) return NEW(p.new);
  // Two headings that point at each other, or a long chain: no proposal.
  if (seen.includes(line.heading)) return '';
  const other = lines.find((l) => l.heading === p.as);
  return other ? proposedChoice(other, lines, [...seen, line.heading]) : '';
}

/** What a choice sends: one of his categories, a new one, or no cost of the business. `undefined`: nothing. */
export function meaningOf(choice: string): { category: string } | { new: string } | null | undefined {
  if (!choice || choice === LATER) return undefined;
  if (choice === NONE) return null;
  return choice.startsWith('new:') ? { new: choice.slice(4) } : { category: choice.slice(9) };
}

/** For each heading that becomes one category with others: the names of the others. */
export function together(lines: HeadingLine[], choiceOf: (line: HeadingLine) => string): Map<string, string[]> {
  const by = new Map<string, HeadingLine[]>();
  for (const line of lines) {
    const choice = choiceOf(line);
    if (meaningOf(choice)) by.set(choice, [...(by.get(choice) ?? []), line]);
  }
  const out = new Map<string, string[]>();
  for (const group of by.values()) if (group.length > 1) for (const line of group) out.set(line.heading, group.filter((l) => l !== line).map((l) => l.name));
  return out;
}
