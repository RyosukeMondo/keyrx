// What would be gone if this window closed now. Rules on trial belong to the
// window: they end with it, so what is only there counts, too.
import { pendingBetween } from './pending.ts';
import { unreturnedOf } from './doc.ts';
import { idleOf, type State } from './state.ts';

/** The profiles with changes, or something of before a trial, that are nowhere else. */
export const unsavedIn = (s: State): string[] =>
  Object.values(s.docs).filter((doc) => doc.loaded.form === 'toml' && (doc.conflicts.length > 0 || idleOf(doc).length > 0 || unreturnedOf(doc) !== null || pendingBetween(doc.applied, doc.draft).count > 0)).map((doc) => doc.loaded.name);

export const wouldLose = (s: State): boolean => unsavedIn(s).length > 0;
