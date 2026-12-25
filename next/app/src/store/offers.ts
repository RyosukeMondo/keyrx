// "You nearly had it", for the try-it field and for what was recorded. The
// engine judges the same typing again under each other setting.
import { typeWith } from '../backend/engine.ts';
import type { Card } from '../backend/types.ts';
import { addressAt, ruleAt, sameAction, withRule, type Address, type Keymap } from '../model/keymap.ts';
import { adviceFor, type Offer, type TapHold } from '../typing/advice.ts';
import type { Entry } from '../typing/log.ts';
import { docOf, draftOf, type State } from './state.ts';

/** With the rule that it would change. */
export interface OfferAt extends Offer {
  at: Address;
}

/** About the latest tap-hold key, if other settings had read it otherwise. */
function offerAbout(entries: Entry[], keymap: Keymap, cardsWith: (keymap: Keymap) => Card[]): OfferAt | null {
  const last = entries.findLast((e) => e.now.kind === 'tap' || e.now.kind === 'hold');
  const at = last && addressAt(keymap, last.now.rule);
  const rule = at && ruleAt(keymap, at);
  if (!last || !at || rule?.action.do !== 'tap_hold') return null;
  const { action } = rule;
  const judge = (other: TapHold) => cardsWith(withRule(keymap, at, other));
  const presses = entries.map((e) => ({ id: e.id, card: e.now, start: e.start }));
  const offer = adviceFor(presses, { key: at.key, action, judge });
  // An old verdict that has changed since is no news.
  const about = entries.find((e) => e.id === offer?.id);
  return offer && about?.card.kind === about?.now.kind ? { ...offer, at } : null;
}

/** For the try-it field. What was typed under another profile or for another
 * keyboard says nothing about this one. */
export function offerForTry(entries: Entry[], { keymap, setting }: Pick<Entry, 'keymap' | 'setting'>, cardsWith: (keymap: Keymap) => Card[]): OfferAt | null {
  return offerAbout(entries.filter((e) => e.setting.profile === setting.profile && e.setting.match === setting.match), keymap, cardsWith);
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
export function offerForRecorded(s: State): OfferAt | null {
  const [first] = s.recorded;
  if (!first || !docOf(s) || s.status.profile !== s.open || s.inTheMiddle) return null;
  const { keymap } = first;
  // Its keyboard is known by number only; so only where all have the same rules.
  const [block] = keymap.keyboards;
  if (!block || keymap.keyboards.length > 1) return null;
  const offer = offerAbout(s.recorded, keymap, (other) => again(s.recorded.map((e) => e.card), other, s.status.keyboards?.find((k) => k.is === 'used')?.name ?? block.match));
  const now = offer && ruleAt(draftOf(s), offer.at);
  return offer && now && sameAction(now.action, offer.action) ? offer : null;
}

