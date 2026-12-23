// @vitest-environment node
// U1: every code the app can answer has wording, and no other wording exists.
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { describe, expect, it } from 'vitest';
import { CODES, TEXT, codeText, say } from './messages';

const variants = (file: string) => {
  const source = readFileSync(join(__dirname, '..', 'src-tauri', 'src', file), 'utf8');
  const body = source.match(/pub enum Code \{([\s\S]*?)\n\}/)![1].replace(/\/\/.*$/gm, '');
  return [...body.matchAll(/\b[A-Z][A-Za-z]*\b/g)].map(([name]) => name.replace(/(?<=[a-z])[A-Z]/g, '_$&').toLowerCase());
};

const strings = (value: unknown): string[] =>
  typeof value === 'string' ? [value]
  : typeof value === 'function' ? strings((value as (...a: unknown[]) => unknown)('1', '2', '3', '4'))
  : value && typeof value === 'object' ? Object.values(value).flatMap(strings) : [];

describe('the wording', () => {
  // `question_changed` comes with the question's token, which the engine does not have yet.
  const real = new Set([...variants('worker.rs'), ...variants('intake/mod.rs'), 'question_changed']);

  it('has one text for every code of the app and no other', () => {
    expect(real.size).toBeGreaterThan(70);
    expect(Object.keys(CODES).sort()).toEqual([...real].sort());
  });

  it('never says sync, hash or format', () => {
    for (const text of [...strings(CODES), ...strings(TEXT)]) expect(text).not.toMatch(/\b(sync|synchroni[sz]\w*|hash\w*|format\w*)\b/i);
  });

  it('says what the specification says', () => {
    expect(CODES.export).toBe('Stored safely. HARVEST will add it after an update.');
    expect(CODES.bin_refused).toBe('This file is stored in HARVEST, but the copy in your inbox folder could not be moved to the Recycle Bin. You can delete that copy yourself.');
  });

  it('puts the numbers and names in, and speaks of one in the singular', () => {
    expect(codeText('restored_missing', 'windows', { n: 3 })).toBe('Your records are back. 3 documents were not in the backup.');
    expect(codeText('restored_missing', 'windows', { n: 1 })).toBe('Your records are back. 1 document was not in the backup.');
    expect(codeText('restored_missing', 'windows')).toBe('Your records are back. Some documents were not in the backup.');
    expect(codeText('documents_missing', 'windows', { n: 1 })).toMatch(/^1 stored document is missing\. It is marked in Documents\./);
    expect(codeText('drive_waiting', 'windows', { n: 1 })).toBe('Waiting for Google Drive to download 1 file.');
    expect(codeText('which_account', 'windows', { ending: '4417' })).toBe('This statement shows a number ending 4417 that HARVEST has not seen before. Is it one of your accounts?');
    expect(codeText('which_account', 'windows')).toBe('HARVEST cannot tell which account this statement is for. Is it one of these?');
    expect(codeText('replaces', 'windows', { name: 'b.pdf', other: 'a.pdf' })).toBe('b.pdf looks like a newer copy of a.pdf. Only one of them can count.');
    expect(codeText('overlaps', 'windows')).toBe('This file covers some of the same days as another file. Only one of them can count.');
  });

  it('speaks of the Trash on a Mac', () => {
    expect(say('moved to the Recycle Bin on this PC', 'macos')).toBe('moved to the Trash on this Mac');
  });
});
