// What the panel says of a payment (W3 section 6, "Where it stands"): one sentence for each piece,
// and the notes the core made. The page only words what the core sent.
import { dollars, cents } from '../../format';
import type { Code, Suggest, System } from '../../ipc';
import { CODES, TEXT, codeText } from '../../messages';
import { accountName, shortDay, type Names, type Row } from './rows';
import { WORDS } from './words';

/** `amount`: of one piece of a split, as the core signs it. `partner`: the payment that counts it, for a twin. */
export type Stand = { text: string; amount?: string; partner?: string };

const REVIEW = TEXT.review;
const WHY = TEXT.transactions.why;

const filing = (names: Names, used: string, category?: string) =>
  used === 'personal' ? REVIEW.personal : used === 'set_aside' ? REVIEW.notAgain : used === 'split' ? REVIEW.split : ((category && names.categories.get(category)?.name) ?? WORDS.thatCategory);

/** Why the shop stands where it does, from what he filed it as before (section 4.3). */
export function suggestionText(s: Suggest, names: Names): string {
  const name = filing(names, s.used ?? 'business', s.category);
  if (s.kind === 'usual') return REVIEW.usual(name, s.times ?? 0);
  if (s.kind === 'once') return REVIEW.once(name);
  if (s.kind === 'mixed') return s.ways?.length ? REVIEW.mixed(...s.ways.map((w) => REVIEW.way(filing(names, w.used, w.category), w.times))) : REVIEW.differs;
  return REVIEW.newShop;
}

/** The words of a question, for a payment that waits. */
function heldText(why: string | undefined, account: string, system: System): string {
  if (why === 'sources_disagree') return REVIEW.twoAmounts;
  if (why === 'split_differs') return REVIEW.splitAgain;
  return why && why in CODES ? codeText(why as Code, system, { account }) : CODES.held;
}

export function stands(row: Row, names: Names, system: System): Stand[] {
  const many = row.view.pieces.length > 1;
  return row.view.pieces.map((piece): Stand => {
    const { place, partner } = piece;
    const where = partner ? accountName(names, partner.account) : '';
    let text: string;
    switch (place.kind) {
      case 'business':
        text = WHY.business(place.name ?? (place.id && names.categories.get(place.id)?.name) ?? TEXT.documents.places.business);
        break;
      case 'personal':
      case 'set_aside':
        text = WHY[place.kind];
        break;
      case 'moved':
        text = partner ? WHY.movedTo(where) : WHY.moved;
        break;
      case 'twin':
        text = partner ? WHY.twin(`${shortDay(partner.date, names.year)}, ${partner.text ?? WORDS.noName}, ${dollars(Math.abs(cents(partner.amount)))}`, where) : WHY.moved;
        break;
      case 'other_books':
        text = WHY.other_books(place.name ?? WORDS.someoneElse);
        break;
      case 'not_final':
        text = WHY.not_final;
        break;
      case 'waiting':
        text = codeText('waiting_paper', system, { account: place.name ?? (place.id ? accountName(names, place.id) : row.accountName) });
        break;
      case 'held':
        text = heldText(place.why, place.name ?? row.accountName, system);
        break;
      case 'not_filed':
        text = [piece.step === 'filed' ? `${WHY.sentBack}.` : '', suggestionText(row.view.suggestion, names)].filter(Boolean).join(' ');
        break;
      default:
        text = (TEXT.documents.places as Record<string, string>)[place.kind] ?? CODES.held;
    }
    return { text, amount: many ? piece.amount : undefined, partner: place.kind === 'twin' ? partner?.id : undefined };
  });
}

export function notesOf(row: Row, names: Names, system: System): string[] {
  const notes: string[] = [];
  for (const note of row.view.notes) {
    const account = accountName(names, note.account);
    const category = (note.category && names.categories.get(note.category)?.name) ?? WORDS.thatCategory;
    if (note.kind === 'above_limit') notes.push(TEXT.transactions.notes.above_limit);
    else if (note.kind === 'rule_on_twin') notes.push(TEXT.transactions.notes.rule_on_twin(account));
    else if (note.kind === 'card_is_personal') notes.push(TEXT.transactions.notes.card_is_personal(category));
    else if (note.kind === 'other_party') notes.push(note.code === 'other_party_perhaps' ? codeText('other_party_perhaps', system, { other: account }) : TEXT.transactions.notes.other_party(account));
    else if (note.kind === 'rules_differ') notes.push(codeText('rules_differ', system));
  }
  return notes;
}
