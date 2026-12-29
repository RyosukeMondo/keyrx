// Changes over a file instead of a whole new one: `next/web/src/edit.rs`, with
// types. What is on the screen is "this file, with these changes"; a file that
// was saved elsewhere moves the base, and the changes are made in that.
import { apply, changes, edit, rebase, take_back } from '../engine/keyrx_web.js';
import { viewOf, type Action, type Block, type Keymap, type KeyName, type Term } from '../model/keymap.ts';
import { readFile } from './engine.ts';

export type Hand = Block['hands'][number]['hand'];
type Spot = { before: string | null } | null;

export type EditChange =
  | { what: 'rule'; match: string; key: KeyName; with: KeyName[]; when: Term[]; was: Action | null; now: Action | null }
  | { what: 'chord_within'; match: string; was: number; now: number }
  | { what: 'exact_modifiers'; match: string; was: boolean; now: boolean }
  | { what: 'hand'; match: string; key: KeyName; was: Hand | null; now: Hand | null }
  | { what: 'keyboard'; match: string; was: Spot; now: Spot };

/** What a file says now where a change was meant to be made. */
export type There = { rule: Action | null } | { chord_within: number } | { exact_modifiers: boolean } | { hand: Hand | null } | { keyboard: boolean } | { more_rules: number }
  /** Rules that would go along, and that this window did not know. */
  | { unknown: (EditChange & { what: 'rule' })[] };

export interface Conflict {
  change: EditChange;
  there: There;
  /** The change for what is there now; null: it cannot be made any more. */
  mine: EditChange | null;
  /** What then goes with it. */
  goes?: EditChange[];
}

export interface Rebased {
  applies: EditChange[];
  already_there: EditChange[];
  conflicts: Conflict[];
}

/** A comment that goes with what it belonged to; `line` is that of the file
 * before. */
export interface Comment {
  line: number;
  text: string;
}

/** `not_in_place`, `cannot_say` and `would_not_read`: it would take more than
 * the lines concerned. `not_read` and `unfit`: the file is another one. */
export type Refused = 'not_read' | 'would_not_read' | 'unfit' | 'cannot_say' | 'not_in_place';

export type Written = { good: true; text: string; keymap: Keymap; removed: Comment[] } | { good: false; why: Refused; message: string };

const parse = <T>(json: string): T => JSON.parse(json) as T;
const json = (value: unknown): string => JSON.stringify(value);

export const changesOf = (from: Keymap, to: Keymap): EditChange[] => parse(changes(json(from), json(to)));

export const rebaseOn = (mine: EditChange[], base: Keymap): Rebased => parse(rebase(json(mine), json(base)));

/** `now` without what `wrote` changed in `was`; null: both wrote the same. */
export const takenBack = (now: string, wrote: string, was: string): string | null => take_back(now, wrote, was) ?? null;

/** `keymap` with `mine` made in it. They have to fit: see `rebaseOn`. */
export const withChanges = (keymap: Keymap, mine: EditChange[]): Keymap => (mine.length ? parse(apply(json(keymap), json(mine))) : keymap);

/** Where a change is: the same for two that cannot both be made. */
export function spotOf(change: EditChange): string {
  const { what, match } = change;
  switch (what) {
    case 'rule': return json([what, match, viewOf(change.when), [change.key, ...change.with].sort()]);
    case 'hand': return json([what, match, change.key]);
    default: return json([what, match]);
  }
}

/** `mine` as far as it can be made in `keymap`; it wins where both differ. */
export function forced(mine: EditChange[], keymap: Keymap): Keymap {
  const { applies, conflicts } = rebaseOn(mine, keymap);
  return withChanges(keymap, [...applies, ...conflicts.flatMap((c) => (c.mine ? [c.mine] : []))]);
}

/** The text of a file with changes in it. Only the lines concerned change; if
 * that cannot be done, nothing is written, and never the whole file anew. */
export function write(text: string, mine: EditChange[]): Written {
  try {
    const { text: now, removed } = parse<{ text: string; removed: Comment[] }>(edit(text, json(mine)));
    const read = readFile(now);
    if (read.good) return { good: true, text: now, keymap: read.keymap, removed: removed.map((r) => ({ line: r.line, text: r.text })) };
    return { good: false, why: 'would_not_read', message: read.problems[0]?.message ?? '' };
  } catch (error) {
    if (typeof error !== 'string' || !error.startsWith('{')) throw error;
    const { why, message } = parse<{ why: Refused; message: string }>(error);
    return { good: false, why, message };
  }
}

