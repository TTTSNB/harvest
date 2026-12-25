// Words of the blocks of Settings that hold his answers (W3 section 8.2) that `messages.ts` does not
// have. He reads "payment", "shop", "statement" and "file".
import type { CategoryKind } from '../../ipc';
import { ACCOUNT } from '../review/accountWords';

const many = (n: number, one: string, more = `${one}s`) => `${n.toLocaleString('en-US')} ${n === 1 ? one : more}`;
const joined = (all: string[]) => (all.length > 1 ? `${all.slice(0, -1).join(', ')} and ${all.at(-1)}` : (all[0] ?? ''));

/** `a cost`, `income`: as the note of a new category says them. */
const KIND_AS: Record<CategoryKind, string> = { expense: 'a cost', income: 'income', not_counted: 'only for your own overview' };
/** What the whole category would be, before he clicks. */
const KIND_WOULD: Record<CategoryKind, string> = { expense: 'count as a cost', income: 'count as income', not_counted: 'be only for your own overview, and counted in no total' };

export const SET = {
  reading: 'HARVEST is reading this.',
  nothingYet: (year: number) => `Nothing is recorded for ${year} yet. Choose another year at the top.`,

  // Your accounts
  accounts: 'Your accounts',
  accountsNote: 'What each one is used for, and since when',
  noAccounts: 'No account is known yet. Add your statements first.',
  notAnswered: 'Not answered yet.',
  sayUse: 'Say what it is used for',
  change: 'Change',
  changeAccount: (name: string) => `Change what ${name} is used for`,
  answerAccount: (name: string) => `Say what ${name} is used for`,
  cancel: 'Cancel',
  other: (whose: string) => (whose ? `Belongs to ${whose}` : 'Belongs to someone else or another company'),
  allYears: 'Holds for all years.',
  holdsFrom: (day: string) => `Holds from ${day}.`,
  holdsBetween: (from: string, until: string) => `Holds from ${from}, until ${until}.`,
  holdsBefore: (day: string) => `Holds for the years before ${day}.`,

  // Your categories
  categories: 'Your categories',
  categoriesNote: 'What each one counts as',
  noCategories: 'No category yet. You add one when Needs review asks where a shop is filed.',
  cannotRemove: 'A category cannot be removed. One without payments counts nothing, and can be renamed and used for something else.',
  kinds: { expense: 'A cost', income: 'Income', not_counted: 'Only for my own overview' } as Record<CategoryKind, string>,
  payments: (n: number, year: number) => (n === 0 ? `No payment in ${year}` : `${many(n, 'payment')} in ${year}`),
  changeName: 'Change',
  changeNameOf: (name: string) => `Change the name of ${name}`,
  changeKind: 'Change the kind',
  changeKindOf: (name: string) => `Change the kind of ${name}`,
  name: 'Name',
  saveName: 'Save name',
  renamed: (name: string) => `Renamed: ${name}.`,
  renameWhat: (old: string, name: string) => `Rename the category ${old} to ${name}`,
  kindField: 'What is it?',
  saveKind: 'Save kind',
  moves: (name: string, kind: CategoryKind, n: number, year: number) =>
    `Every payment filed under ${name}, in every year, would ${KIND_WOULD[kind]}: ${many(n, 'payment')} in ${year}, and all of them in the other years.`,
  ruleInto: (shops: string[]) => `Your ${shops.length > 1 ? 'rules' : 'rule'} for ${joined(shops)} ${shops.length > 1 ? 'file' : 'files'} into it, and go${shops.length > 1 ? '' : 'es'} on filing into it under the new kind.`,
  kindNow: (name: string, kind: CategoryKind, was: CategoryKind) => `${name} is now ${KIND_AS[kind]}, no longer ${KIND_AS[was]}.`,
  kindWhat: (name: string, kind: CategoryKind) => `Count ${name} as ${KIND_AS[kind]}`,

  // Automatic filing rules
  rules: 'Automatic filing rules',
  rulesNote: (n: number) => many(n, 'rule'),
  noRules: 'You have no rules. A rule is made when you tick “Always file this shop this way” in Needs review.',
  ruleColumns: { shop: 'Shop', filed: 'Always filed under', from: 'From', count: (year: number) => `Filed in ${year}`, amount: 'Amount', action: 'Action' },
  aShop: 'A shop',
  askEachTime: 'Ask me each time',
  paymentTo: (accounts: string[]) => `Payment to ${joined(accounts)}`,
  from: (day: string) => `From ${day}`,
  none: 'None',
  /** All the years it has filed, before he clicks: what stops being filed, and what then files it. */
  ruleReach: (years: { year: number; count: number; amount: string }[], then: { since: string; as: string; asks: boolean; upTo?: string } | null, byAnswer = 0) => {
    const without = !then
      ? 'they are asked about again in Needs review.'
      : then.asks
        ? `they are asked about again in Needs review: your rule from ${then.since} says to ask each time.`
        : `your rule from ${then.since} files them again, as ${then.as}.${then.upTo ? ` It asks about a payment above ${then.upTo}.` : ''}`;
    // His answer filed the payments it was made on, and that is his, not the rule's: the words must not make it sound as if the rule does not work.
    if (!years.length && byAnswer > 0) return `The rule files later payments of this shop by itself. Without it, ${without}`;
    if (!years.length) return `It has filed no payment yet. It files later ones of this shop by itself. Without it, ${without}`;
    const each = years.map((y) => `${many(y.count, 'payment')} in ${y.year} (${y.amount})`);
    return `It files ${joined(each)}, and later ones by itself. Without it, ${without}`;
  },
  upTo: (amount: string) => `A payment above ${amount} is still asked about.`,
  otherwise: (n: number) => `You filed ${many(n, 'payment')} of this shop yourself. They stay as you filed them when the rule goes.`,
  /** Where the rule itself has filed nothing: all that he filed of the shop he filed with the answer that made it. */
  withAnswer: (n: number) => `You filed ${many(n, 'payment')} of this shop yourself with this answer. ${n === 1 ? 'It stays as you filed it' : 'They stay as you filed them'} when the rule goes.`,
  remove: 'Remove',
  removeOf: (shop: string, since: string) => `Remove the rule for ${shop} from ${since}`,
  removeWhat: (shop: string, filing: string) => `Remove your rule: always ${filing}, for ${shop}`,
  /** The note: how many of the year at the top it had filed, and where each part went. */
  removed: (shop: string, filing: string, year: number, filed: number | null, went: string[]) =>
    `Rule removed: always ${filing}, for ${shop}. ${
      filed === null
        ? `It had filed no payment of ${year}.`
        : `${many(filed, 'payment')} of ${year} ${filed === 1 ? 'was' : 'were'} filed by it${went.length ? `: ${joined(went)}.` : '.'}`
    }`,
  /** Where a part of them went, from the places the core says grew. */
  wentTo: (kind: string, name: string | undefined, n: number) => {
    const is = n === 1 ? 'is' : 'are';
    const them = many(n, 'payment');
    if (kind === 'business') return `${them} ${is} now filed ${name ? `under ${name}` : 'for the business'}`;
    if (kind === 'personal') return `${them} ${is} now filed as Personal`;
    if (kind === 'not_filed') return `${them} now wait${n === 1 ? 's' : ''} in Needs review`;
    if (kind === 'waiting') return `${them} now wait${n === 1 ? 's' : ''} for a statement`;
    if (kind === 'held') return `${them} cannot be counted yet`;
    if (kind === 'moved') return `${them} ${is} now money moved between your accounts`;
    if (kind === 'set_aside') return `${them} ${is} now not counted again`;
    return `${them} now stand${n === 1 ? 's' : ''} under “${kind.replace(/_/g, ' ')}”`;
  },

  // What you told HARVEST
  told: 'What you told HARVEST',
  toldNote: 'Every answer you gave, and how to take it back',
  nothingTold: 'You have told HARVEST nothing else yet.',
  groups: {
    business: 'Your business',
    paid_from: 'Which account an app paid from',
    same_money: 'Payments that are the same',
    not_same: 'Payments that are not the same',
    shops: 'Shops',
    no_statement: 'Statements that do not exist',
  },
  takeBack: 'Take back',
  takeBackOf: (what: string) => `Take back: ${what}`,
  takeBackAll: (n: number) => `Take back all ${n}`,
  takeBackAllOf: (what: string, n: number) => `Take back all ${n}: ${what}`,
  showAll: (n: number) => `Show all ${n}`,
  showFewer: 'Show fewer',
  seeEach: (n: number) => `See the ${n}`,
  hideEach: 'Hide them',
  goneFile: 'About a payment whose file is no longer counted.',
  takenBack: (what: string) => `Taken back: ${what}`,
  /** The words of a payment inside a sentence. */
  payment: (day: string, shop: string, amount: string, account: string) => `${[day, shop || 'a payment'].join(', ')}, ${amount}, on ${account}`,
  sentence: {
    // The sentences of the question's own buttons, so that he reads what he pressed.
    own_return_no: `${ACCOUNT.ownNoLabel}.`,
    own_return_yes: `${ACCOUNT.ownYesLabel}.`,
    paid_from: (app: string, to: string[]) => `Payments of ${app} were paid from ${joined(to)}.`,
    paid_from_one: (payment: string, to: string[]) => `The payment ${payment} was paid from ${joined(to)}.`,
    paid_from_none: (app: string, not: string[]) => `Payments of ${app} were paid from none of these: ${joined(not)}.`,
    paid_from_one_none: (payment: string, not: string[]) => `The payment ${payment} was paid from none of these: ${joined(not)}.`,
    same_money: (a: string, b: string) => `${a} and ${b} are the same payment.`,
    not_same: (a: string, b: string) => `${a} and ${b} are two different payments.`,
    join: (a: string, b: string) => `${a} and ${b} are one shop.`,
    not_joined: (a: string, b: string) => `${a} and ${b} are two shops.`,
    no_statement: (account: string, from: string, until: string) => `${account} has no statement for ${from} to ${until}.`,
    closed: (account: string, from: string) => `${account} was closed on ${from}.`,
  },
  /** What stops holding, in one sentence. */
  stops: {
    own_return_no: 'Nothing is counted differently. Needs review asks this again.',
    own_return_yes: 'What you filed as pay between you and the rental is no longer counted as a cost, and waits in Needs review. Needs review asks this again.',
    paid_from: 'HARVEST asks again which account paid.',
    paid_from_one: 'HARVEST asks again which account paid it.',
    same_money: 'HARVEST no longer counts them as one payment, may ask about them again, and may ask again about other payments of the same app that this answer matched.',
    not_same: 'They stay two payments, and HARVEST may ask again whether they are the same.',
    join: 'HARVEST treats them as two shops again, and may ask again. Payments a rule filed because of it wait in Needs review again.',
    not_joined: 'HARVEST may ask again whether they are one shop.',
    no_statement: 'HARVEST asks again for the statement of those days.',
    closed: 'HARVEST asks again for the statements of that account after that day.',
  },
  stopsLead: 'If you take it back: ',
  /** A click stored these together: one sentence for all, with the number in it. */
  together: {
    same_money: (n: number, account: string) => `${account ? `${account}: ` : ''}${n} pairs are the same payment.`,
    not_same: (n: number, account: string) => `${account ? `${account}: ` : ''}${n} pairs are different payments.`,
    join: (n: number, account: string) => `${account ? `${account}: ` : ''}${n} pairs of shops are one shop.`,
    not_joined: (n: number, account: string) => `${account ? `${account}: ` : ''}${n} pairs of shops are two shops.`,
    paid_from: (n: number, account: string) => `${account ? `${account}: ` : ''}${n} answers about which account an app paid from.`,
    no_statement: (n: number, account: string) => `${account ? `${account}: ` : ''}${n} periods without a statement.`,
  },

  // Filing by itself
  certainty: 'Filing by itself',
  certaintyNote: 'How sure HARVEST must be',
  notYet: 'HARVEST does not file from your history yet. It only suggests. Your choice is kept for the day it may.',
  mayFile: (at: number) =>
    at === 100 ? 'HARVEST only suggests, and never files a payment by itself.' : `HARVEST files a payment by itself only when it is at least ${at}% sure. Each filing can be undone.`,
  question: 'How sure must HARVEST be before it files by itself?',
  choices: { 90: '90% (as set up)', 95: '95%', 99: '99%', 100: 'Never: only suggest' } as Record<number, string>,
  save: 'Save',
  unchanged: 'This is what is saved now.',
  notSaved: (now: string) => `Not saved yet. Saved now: ${now}.`,
  certaintyWhat: (at: number) => (at === 100 ? 'Set filing by itself to never: only suggest' : `Set filing by itself to at least ${at}% sure`),
  certaintySaved: (at: number, may: boolean) =>
    `${at === 100 ? 'Saved: HARVEST only suggests.' : `Saved: HARVEST must be at least ${at}% sure.`}${may ? '' : ' It files nothing by itself yet.'}`,
};
