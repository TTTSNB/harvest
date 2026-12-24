// Words of the single questions (W3 section 4.2) that `messages.ts` does not have.
export const SINGLE = {
  payeeMissing: 'Please say who the check was written to.',
  ruleUnknown: 'A rule of yours',
  askEachTime: 'Ask me each time',
  ruleUsed: (rule: string) => `Saved: your rule ${rule} is used. The other rule is removed.`,
  useRuleWhat: (rule: string) => `Use the rule ${rule}, and remove the other`,
  noStatement: (account: string, days: string) => `Saved: ${account} has no statement for ${days}.`,
  noStatementWhat: (account: string) => `Say there is no statement of ${account} for these days`,
  movedWhat: 'File it as money moved between my accounts',
};
