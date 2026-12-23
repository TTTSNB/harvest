/** A field for recovery words: nothing checks, completes or corrects what is typed there. */
export const QUIET = { spellCheck: false, autoComplete: 'off', autoCorrect: 'off', autoCapitalize: 'off' } as const;
