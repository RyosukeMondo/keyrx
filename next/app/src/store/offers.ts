// "You nearly had it", for the try-it field and for what was recorded. The
// engine judges the same typing again under each other setting.
import { typeWith } from '../backend/engine.ts';
import type { Card } from '../backend/types.ts';
import { addressAt, blockOf, isChord, ruleAt, sameAction, withRule, withWithin, type Address, type Keymap } from '../model/keymap.ts';
import { adviceFor, type Offer, type TapHold } from '../typing/advice.ts';
import { chordAdviceFor, joined, type ChordOffer } from '../typing/chord-advice.ts';
import type { Entry } from '../typing/log.ts';
import { docOf, draftOf, type State } from './state.ts';

/** With the rule that it would change. */
export interface OfferAt extends Offer {
  at: Address;
}

/** The same about keys pressed together. */
export interface ChordOfferAt extends ChordOffer {
  at: Address;
}

export type AnyOffer = OfferAt | ChordOfferAt;

export const isOfChord = (offer: AnyOffer): offer is ChordOfferAt => offer.want === 'together' || offer.want === 'apart';

/** The offer about a single key, if it is one. */
export const keyOffer = (offer: AnyOffer | null): OfferAt | null => (offer && !isOfChord(offer) ? offer : null);

type CardsWith = (keymap: Keymap) => Card[];

const pressesOf = (entries: Entry[]) => entries.map((e) => ({ id: e.id, card: e.now, start: e.start }));

function chordOffer(entries: Entry[], keymap: Keymap, cardsWith: CardsWith): ChordOfferAt | null {
  if (!keymap.keyboards.some((b) => b.rules.some(isChord))) return null;
  const offer = chordAdviceFor(pressesOf(entries), {
    withinOf: ({ block }) => keymap.keyboards[block]?.chord_within ?? 0,
    judge: ({ block }, ms) => cardsWith(withWithin(keymap, keymap.keyboards[block]?.match ?? '', ms)),
  });
  const at = offer && addressAt(keymap, offer.rule);
  const about = entries.find((e) => e.id === offer?.id);
  return offer && at && joined(about?.card) === joined(about?.now) ? { ...offer, at } : null;
}

/** The one about the later key. */
function latest(entries: Entry[], keymap: Keymap, cardsWith: CardsWith): AnyOffer | null {
  const [alone, chord] = [offerAbout(entries, keymap, cardsWith), chordOffer(entries, keymap, cardsWith)];
  return alone && chord ? (chord.id > alone.id ? chord : alone) : alone ?? chord;
}

/** About the latest tap-hold key, if other settings had read it otherwise. */
function offerAbout(entries: Entry[], keymap: Keymap, cardsWith: CardsWith): OfferAt | null {
  const last = entries.findLast((e) => e.now.kind === 'tap' || e.now.kind === 'hold');
  const at = last && addressAt(keymap, last.now.rule);
  const rule = at && ruleAt(keymap, at);
  if (!last || !at || rule?.action.do !== 'tap_hold') return null;
  const { action } = rule;
  const judge = (other: TapHold) => cardsWith(withRule(keymap, at, other));
  const offer = adviceFor(pressesOf(entries), { key: at.key, action, judge });
  // An old verdict that has changed since is no news.
  const about = entries.find((e) => e.id === offer?.id);
  return offer && about?.card.kind === about?.now.kind ? { ...offer, at } : null;
}

/** For the try-it field. What was typed under another profile or for another
 * keyboard says nothing about this one. */
export function offerForTry(entries: Entry[], { keymap, setting }: Pick<Entry, 'keymap' | 'setting'>, cardsWith: CardsWith): AnyOffer | null {
  return latest(entries.filter((e) => e.setting.profile === setting.profile && e.setting.match === setting.match), keymap, cardsWith);
}

/** The same presses under other rules; times are as they were. */
function again(cards: Card[], keymap: Keymap, keyboard: string): Card[] {
  const typed = typeWith(keymap, keyboard);
  const events = cards.flatMap((c) => [{ at: c.pressed, key: c.key, press: true }, ...(c.released === null ? [] : [{ at: c.released, key: c.key, press: false }])]);
  events.sort((a, b) => a.at - b.at).forEach(({ at, key, press }) => typed.key(at, key, press));
  const judged = typed.cards();
  typed.free();
  return judged;
}

/** For what was recorded, if the rule is still what the picture says: only
 * then would the offer change what was typed with. */
export function offerForRecorded(s: State): AnyOffer | null {
  const last = s.recorded.at(-1);
  if (!last || !docOf(s) || last.setting.profile !== s.open || s.status.profile !== s.open || s.inTheMiddle) return null;
  const { keymap } = last;
  // Only what was typed since the rules changed last.
  const recorded = s.recorded.slice(s.recorded.findLastIndex((e) => e.keymap !== keymap) + 1);
  // Its keyboard is known by number only; so only where all have the same rules.
  const [block] = keymap.keyboards;
  if (!block || keymap.keyboards.length > 1) return null;
  const offer = latest(recorded, keymap, (other) => again(recorded.map((e) => e.card), other, s.status.keyboards?.find((k) => k.is === 'used')?.name ?? block.match));
  if (!offer) return null;
  const draft = draftOf(s);
  const now = ruleAt(draft, offer.at);
  const same = isOfChord(offer) ? blockOf(draft, offer.at.match)?.chord_within === offer.within : now && sameAction(now.action, offer.action);
  return now && same ? offer : null;
}

