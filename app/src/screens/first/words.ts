// The words of the first steps that are built so far (docs/specs/W5-first-start.md section 3), written for Windows;
// `say` makes the Mac's. Step 3 follows with its own screen.
export const FW = {
  steps: 'First steps',
  heading: 'FIRST STEPS',
  names: ['Welcome', 'Recovery sheet', 'Google Drive'],
  done: 'Done',
  current: 'Current',
  /** The number a screen has; he says it on the phone. */
  phone: (number: string) => `On the phone? Say: step ${number}.`,
  welcome: {
    number: '1.1',
    title: 'Welcome to HARVEST',
    text: 'HARVEST keeps your tax records on this PC. Setting it up takes a few steps. You can stop after step 2 and go on another day.',
    start: 'Start',
    note: 'For a new PC, or if HARVEST was here before. Have your recovery sheet ready.',
  },
  sheet: {
    number: '2.1',
    title: 'Print your recovery sheet',
    text: 'If this PC breaks, your backup and this sheet open your records on a new one. Nobody can replace the sheet, and HARVEST cannot print it again later. HARVEST prints it twice. Keep both away from the PC, one of them in another building.',
    print: 'Print two sheets',
    noPrinter: 'I have no printer',
    next: 'Go on',
    note: 'If you close HARVEST during this step, it shows new words next time. Then destroy the sheets you printed before.',
    copy: (n: number) => `Copy ${n} of 2`,
  },
  look: {
    number: '2.2',
    title: 'Look at your two sheets',
    text: 'Are all eight words on both? Then type two of them here, so that HARVEST knows you have the sheet.',
    field: (pair: number) => `The ${['first', 'second', 'third', 'fourth'][pair - 1]} pair of words`,
    next: 'Go on',
    again: 'Print again',
    show: 'Show the words again',
  },
  paper: {
    number: '2.3',
    title: 'Write the words on paper',
    text: 'Write all eight words and the sheet number on paper, twice. The words stay here until you press the button.',
    written: 'I have written them',
    print: 'Print two sheets',
  },
  type: {
    number: '2.4',
    title: 'Type the words from your paper',
    field: 'All eight words from your paper',
    next: 'Go on',
    show: 'Show the words again',
  },
};
