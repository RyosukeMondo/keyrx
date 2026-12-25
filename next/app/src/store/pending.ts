// What is not on the keyboard yet: the picture against the rules it began
// with. While the rules of a profile are on trial, those are the beginning:
// what is being tried is no longer "not applied".
import { blocksChanged, changesBetween, EVERY_KEYBOARD, withOwnBlock, type Change, type Keymap } from '../model/keymap.ts';
import { blockFor } from './inforce.ts';
import { baseOf, type State } from './state.ts';

export interface Pending {
  changes: Change[];
  /** Keyboards that get rules of their own, or lose them. */
  added: string[];
  removed: string[];
  count: number;
}

const NOTHING: Pending = { changes: [], added: [], removed: [], count: 0 };

/** As if these keyboards had rules of their own already: the ones they get. */
const apart = (keymap: Keymap, names: string[]): Keymap =>
  names.reduce((now, name) => withOwnBlock(now, name, blockFor(now, name)?.match ?? EVERY_KEYBOARD), keymap);

export function pendingBetween(was: Keymap, now: Keymap): Pending {
  const { added, removed } = blocksChanged(was, now);
  const changes = changesBetween(apart(was, added), apart(now, removed));
  return { changes, added, removed, count: changes.length + added.length + removed.length };
}

/** The changes of a profile, the open one by default. */
export function pendingOf(s: State, name = s.open): Pending {
  const doc = name === null ? undefined : s.docs[name];
  const base = name === null ? null : baseOf(s, name);
  return doc && base ? pendingBetween(base, doc.draft) : NOTHING;
}
