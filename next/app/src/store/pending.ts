// What is not on the keyboard yet: the picture against the rules it began
// with. While the rules of a profile are on trial, those are the beginning:
// what is being tried is no longer "not applied".
import { blockOf, blocksChanged, changesBetween, EVERY_KEYBOARD, USUAL_CHORD_WITHIN, withOwnBlock, type Change, type Keymap } from '../model/keymap.ts';
import { blockFor } from './inforce.ts';
import { baseOf, type State } from './state.ts';

export interface Pending {
  changes: Change[];
  /** Keyboards that get rules of their own, or lose them. */
  added: string[];
  removed: string[];
  /** Another time in which keys count as pressed together. */
  within: { match: string; was: number; now: number }[];
  count: number;
}

const NOTHING: Pending = { changes: [], added: [], removed: [], within: [], count: 0 };

/** As if these keyboards had rules of their own already: the ones they get. */
const apart = (keymap: Keymap, names: string[]): Keymap =>
  names.reduce((now, name) => withOwnBlock(now, name, blockFor(now, name)?.match ?? EVERY_KEYBOARD), keymap);

export function pendingBetween(was: Keymap, now: Keymap): Pending {
  const { added, removed } = blocksChanged(was, now);
  const changes = changesBetween(apart(was, added), apart(now, removed));
  const within = now.keyboards.flatMap(({ match, chord_within: ms }) => {
    // One of its own begins with the time that this keyboard had.
    const before = (blockOf(was, match) ?? blockFor(was, match) ?? blockOf(was, EVERY_KEYBOARD))?.chord_within ?? USUAL_CHORD_WITHIN;
    return before === ms ? [] : [{ match, was: before, now: ms }];
  });
  return { changes, added, removed, within, count: changes.length + added.length + removed.length + within.length };
}

/** The changes of a profile, the open one by default. */
export function pendingOf(s: State, name = s.open): Pending {
  const doc = name === null ? undefined : s.docs[name];
  const base = name === null ? null : baseOf(s, name);
  return doc && base ? pendingBetween(base, doc.draft) : NOTHING;
}
