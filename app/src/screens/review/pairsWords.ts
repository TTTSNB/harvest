// Words of the questions about payments that may be one, or that disagree (W3 sections 4.2 and 4.6)
// that `messages.ts` does not have. Each answer says which payment counts and that the other row
// stays in his records: nothing here sounds as if a payment were lost or counted twice.
const list = (items: string[]) => (items.length > 1 ? `${items.slice(0, -1).join(', ')} and ${items.at(-1)}` : (items[0] ?? ''));

export const PAIRS = {
  // Before he clicks.
  decides: (payments: string, years: number[]) => `This decides about ${payments}, in ${list(years.map(String))}.`,
  thisPayment: 'this payment',
  noOther: 'HARVEST has no other row to compare this with right now, so it cannot be answered here yet. It asks again when a newer statement comes.',
  thePayment: 'This payment',
  mayBe: 'It may be one of these:',
  otherParty: 'This was paid to an account that is not yours.',
  ofThese: (n: number, all: number) => `${n} of ${all} payments`,

  // How each paper has it, and what differs.
  notFiled: 'Not filed yet',
  business: 'Business',
  sentBack: 'Sent back, to be asked again',
  split: (parts: string[]) => `Split: ${parts.join(' + ')}`,
  theSplit: 'the split',
  filedOn: 'Filed',
  sameAmount: 'The amounts are the same.',
  amountsDiffer: (a: string, b: string) => `The amounts differ: ${a} and ${b}.`,
  sameDay: 'The day is the same.',
  daysDiffer: (a: string, b: string) => `The days differ: ${a} and ${b}.`,
  filedSame: 'Both are filed the same way.',
  filedDiffer: 'They are filed differently.',
  onlyFiled: (account: string) => `Only the row on ${account} is filed.`,
  twice: (a: string, af: string, b: string, bf: string) => `On ${a} you filed this as ${af}, and on ${b} as ${bf}. Only one can count, so it is not counted yet.`,
  missingFiling: 'HARVEST cannot show how one of these rows is filed, so it cannot settle this one here yet. You can decide later.',
  splitYourself: (app: string) => `To keep this split, split the payment on ${app} yourself.`,
  seeRow: (account: string) => `See the row on ${account}`,
  names: (a: string, b: string) => `The names differ: ${a} and ${b}.`,
  direction: 'One is money out, the other money in.',

  // After he clicks.
  once: (account: string, other: string) => `Saved: these two are the same payment. It counts once, on ${account}. The row on ${other} stays in your records.`,
  willCount: (account: string) => `Saved: these two are the same payment. It will count once, on ${account}, as soon as you file it. It is in your list.`,
  oneMore: 'Saved: these two are the same payment. HARVEST counts it once. It has one more question about it.',
  keptMoved: 'Saved: these two are the same payment. This is money moved between your accounts, kept once.',
  onceUnknown: 'Saved: these two are the same payment. HARVEST counts it once, and both rows stay in your records.',
  oncePart: (account: string, other: string) =>
    `Saved: the row on ${other} is the bank’s part of this payment. The payment counts once, on ${account}. The row on ${other} stays in your records.`,
  onceWhat: 'Say that these two rows are the same payment',
  partWhat: 'Say that this smaller row is the bank’s part of the payment',
  separate: 'Saved: these are two different payments. Each is kept as its own payment. What is not filed yet stays in your list.',
  separateWhat: 'Say that these two rows are different payments',
  noneWhat: 'Say that none of these rows is this payment',
  none: 'Saved: none of these rows is this payment. Each is kept as its own payment. What is not filed yet stays in your list.',
  kept: (filing: string, keptOn: string, countsOn: string, other: string) =>
    `Saved: you kept ${filing} (as on ${keptOn}). It counts once, on ${countsOn}. The row on ${other} stays in your records and is not counted again.`,
  keepWhat: (filing: string, account: string) => `Keep ${filing} as on ${account}, and not the other filing`,
  movedHere: (app: string) =>
    `Saved: this is money moved to ${app}, not a cost. What ${app} paid for is counted on ${app}’s own list, so nothing is counted twice. This row stays in your records.`,
  movedInAsk: (amount: string, place: string, app: string) =>
    `You filed this ${amount} under ${place}. But it was not income: it came from ${app}. What ${app} took in is counted on ${app}’s own list, so counting this too would count it twice.`,
  movedInHere: (app: string) =>
    `Saved: this is money moved from ${app}, not income. What ${app} took in is counted on ${app}’s own list, so nothing is counted twice. This row stays in your records.`,
  movedInWhat: (app: string) => `Say that this is money moved from ${app}, not counted here`,
  movedWhat: (app: string) => `Say that this is money moved to ${app}, not counted here`,
  payMoved: (n: string, many: boolean) =>
    many
      ? `Saved: ${n} are money moved between your accounts, not pay. They are in no total, and they stay in your records.`
      : 'Saved: this payment is money moved between your accounts, not pay. It is in no total, and it stays in your records.',
  between: (a: string, b: string) => `This is money between ${a} and ${b}.`,
  otherSide: 'The other side',
  payMovedWhat: (n: string) => `Say that ${n} only moved between accounts`,
  pay: 'It paid me',
  payUnder: 'Which category is it?',
  payFileWhat: (n: string, filing: string) => `File ${n} as pay under ${filing}`,
  chooseCategory: 'Choose a category first.',
  takenBack: 'Saved: your filing is taken back. The account is not yours, so this payment stays in your records and is counted nowhere in your totals.',
  takeBackWhat: 'Take my filing back: the account is not mine',
  backToQuestion: 'Back to the question',
  anotherWay: 'Saved: this payment was paid another way. It is not asked about this account again. If it is not filed yet, it stays in your list.',
  noneAtEnd: 'If it is none of these, the buttons for that are at the end.',
  replacesAsk: 'This replaces your rule: ask me each time.',
  anotherWayWhat: (account: string) => `Say that this payment was not paid from ${account}`,
  movedToAccount: (account: string) => `Saved: this is money moved to ${account}, not a cost. It stays in your records.`,
  movedToWhat: (account: string) => `Say that this is money moved to ${account}`,
  whichRow: 'Which row is it?',
  rowOf: (account: string, day: string, shop: string, amount: string) => [account, day, shop, amount].filter(Boolean).join(', '),

  // A payment held.
  reading: 'HARVEST is reading what the files say.',
  cannotCount: 'HARVEST cannot count this payment yet.',
  firstSource: (app: string) => `HARVEST first needs your answer to another question: which of your accounts ${app} takes its money from. It is at the top of this list.`,
  firstOther: 'HARVEST first needs your answer to another question. It is at the top of this list.',
  whatYouCanDo: 'Look at it on the statement. HARVEST looks at it again with each new statement.',
  rightAmount: 'Which amount is right?',
  typeAmount: 'Another amount',
  amountField: 'Amount, without a sign',
  reasonField: 'Why? Your accountant will see it.',
  chooseAmount: 'Type the amount first, in dollars and cents.',
  giveReason: 'Please say why, in a few words.',
  rightAmountSaved: (amount: string, file: string) => `Saved: this payment is ${amount}, as in ${file}. The other file’s amount stays in your records.`,
  rightAmountOwn: (amount: string) => `Saved: this payment is ${amount}. The amount on the statement stays in your records.`,
  rightAmountWhat: (amount: string) => `Record this payment as ${amount}`,
  saveAmount: 'Save this amount',
};
