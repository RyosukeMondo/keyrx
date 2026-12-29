// A change of a file as a sentence: what it makes of a place, and what was, or
// is, there.
import type { EditChange, Hand, There } from '../backend/changes.ts';
import { EVERY_KEYBOARD, type Keymap } from '../model/keymap.ts';
import type { Words } from '../words/words.ts';

/** Whose rules, where some keyboards have their own. */
export const whoseText = ({ t }: Words, split: boolean, match: string): string =>
  (split ? t.bar.inBlock(match === EVERY_KEYBOARD ? t.keyboards.rest : t.keyboards.only(match)) : '');

function handText({ t, key }: Words, name: string, hand: Hand | null): string {
  return t.elsewhere.hand(key(name), hand && t.panel.hand[hand]);
}

/** `now`: with the change; else the state before it. `keymap` names the layers. */
export function changeText(words: Words, keymap: Keymap, change: EditChange, now: boolean): string {
  const { t } = words;
  switch (change.what) {
    case 'rule': return words.rule(keymap, change, now ? change.now : change.was);
    case 'chord_within': return t.chords.changed(now ? change.now : change.was);
    case 'exact_modifiers': return t.elsewhere.exact(now ? change.now : change.was);
    case 'hand': return handText(words, change.key, now ? change.now : change.was);
    case 'keyboard': return (now ? change.now : change.was) ? t.elsewhere.added(change.match) : t.elsewhere.removed(change.match);
  }
}

/** What a file says at the place of `change`. */
export function thereText(words: Words, keymap: Keymap, change: EditChange, there: There): string {
  const { t } = words;
  if ('chord_within' in there) return t.chords.changed(there.chord_within);
  if ('exact_modifiers' in there) return t.elsewhere.exact(there.exact_modifiers);
  if ('hand' in there) return change.what === 'hand' ? handText(words, change.key, there.hand) : '';
  if ('keyboard' in there) return there.keyboard ? t.elsewhere.added(change.match) : t.elsewhere.removed(change.match);
  if ('more_rules' in there) return t.elsewhere.more(there.more_rules);
  if ('unknown' in there) return t.elsewhere.unknown(there.unknown.map((c) => words.rule(keymap, c, c.was)).join(' / '));
  return change.what === 'rule' ? words.rule(keymap, change, there.rule) : '';
}
