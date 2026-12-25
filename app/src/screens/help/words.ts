// The words of "Report a problem" and "How it works" (docs/specs/W3-help.md sections 3, 7 and 8). The answers of
// "How it works" are in how.json, which the app's own tests tie to the code (app/src-tauri/src/how_tests.rs).
export const HW = {
  /** The block in Settings. */
  help: {
    title: 'Help',
    lead: 'If something is wrong or unclear, you can write to the person who looks after HARVEST. You see the whole email first.',
    report: 'Report a problem',
    how: 'How it works',
  },
  /** The small link after a refusal. */
  link: 'Report this',
  dialog: {
    title: 'Report a problem',
    withAddress:
      'This is the whole email. Change it as you like. Your email program or email website gets this text when it opens. It goes to the person who looks after HARVEST only when you press Send there.',
    noAddress: 'This is the whole report. This copy of HARVEST has no address to send it to. Copy it and give it to the person who looks after HARVEST.',
    to: 'To',
    subject: 'Subject',
    field: 'The email',
    caution: 'Please do not add recovery words or whole account numbers. An email can be read by others on its way.',
    ifNone: (address: string) => `If no email window opens, press Copy the text, and paste it into an email to ${address}.`,
    open: 'Open my email program',
    copy: 'Copy the text',
    close: 'Close',
    making: 'HARVEST is making the text.',
    failed: 'HARVEST could not make the text of this report. Close this and try again. If it comes again, tell the person who looks after HARVEST.',
    opened: 'Your email program should be open now. Look at the email there and press Send. If nothing opened, press Copy the text and paste it into an email.',
    noProgram: (address: string) => `Windows found no email program. Press Copy the text, and paste it into an email to ${address}.`,
    tooLong: (address: string) => `This is too long to open that way. Press Copy the text, and paste it into an email to ${address}.`,
    copied: 'Copied.',
    press: (mac: boolean) => `Press ${mac ? 'Command+C' : 'Ctrl+C'} to copy it.`,
  },
  how: {
    lead: 'What HARVEST does with your papers, in plain words.',
    questions: 'The questions',
  },
  /** The picture under the first answer: three steps, with an invented statement. */
  picture: {
    steps: ['1. Read', '2. Check', '3. Sort or ask'],
    statement: 'Your card statement',
    lines: [
      ['Dec 05', 'FIELDWAY MARKET', '91.37'],
      ['Dec 05', 'CITY PARKING', '8.96'],
      ['Dec 12', 'SIGNPOST ADS', '44.17'],
    ],
    more: 'and 9 more lines',
    check: '12 lines = $823.01. The bank printed $823.01.',
    match: 'They match. It can be counted.',
    filed: 'Fieldway Market: you said always. Filed.',
    asks: 'SignPost Ads: no rule yet. HARVEST asks you.',
    label: (check: string, filed: string, asks: string) =>
      `How HARVEST reads a statement, in three steps. Read: the lines of a card statement are copied from the page. Check: ${check} They match, so it can be counted. Sort or ask: ${filed} ${asks}`,
  },
};
