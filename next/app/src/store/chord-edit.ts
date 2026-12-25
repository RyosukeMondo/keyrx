// Rules for keys pressed together: which keys they are, and the time in which
// all of them go down. What such a rule does is changed like any other.
import { blockOf, MOST_TOGETHER, pressed, ruleAt, withKeys, withWithin, type Address, type KeyName } from '../model/keymap.ts';
import { editingFor, lookAt, withDraft, type Step } from './edit.ts';
import { canEdit, draftOf, subjectAction, subjectOf, type State } from './state.ts';

/** Begins to choose the keys: of a new rule, or others for the one on view. */
export function gather(s: State): Step {
  if (!canEdit(s)) return {};
  const at = subjectOf(s);
  return { gathering: at ? pressed(at) : [], note: null };
}

const room = (keys: KeyName[]) => keys.slice(0, MOST_TOGETHER);

/** Real keys: pressing one again changes nothing. */
export const gatherAll = (s: State, keys: KeyName[]): Step => ({ gathering: room([...new Set([...(s.gathering ?? []), ...keys])]) });

/** A key of the picture: chosen, or no longer. */
export function gatherKey(s: State, key: KeyName): Step {
  const keys = s.gathering ?? [];
  return { gathering: keys.includes(key) ? keys.filter((k) => k !== key) : room([...keys, key]) };
}

/** The rule that these keys would be, or are. */
export function gatheredAt(s: State): Address | null {
  const [key, ...others] = s.gathering ?? [];
  return key === undefined || !others.length ? null : { match: s.match, when: s.when, key, with: others };
}

/** These are the keys. If they have a rule already, that one is opened. */
export function gathered(s: State): Step {
  const to = gatheredAt(s);
  if (!to || !canEdit(s)) return {};
  const from = subjectOf(s);
  if (!from?.with.length || ruleAt(draftOf(s), to)) return lookAt(s, to);
  const there = { selected: to.key, mates: to.with, gathering: null, lit: [] };
  // A rule that is not complete goes on with other keys.
  if (!subjectAction(s)) return { ...there, editing: s.editing };
  return { ...withDraft(s, withKeys(draftOf(s), from, to)), ...there, editing: editingFor(subjectAction(s)) };
}

export function setWithin(s: State, match: string, ms: number): Step {
  const now = blockOf(draftOf(s), match)?.chord_within;
  return now === undefined || now === ms ? {} : withDraft(s, withWithin(draftOf(s), match, ms));
}
