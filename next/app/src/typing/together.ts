// What a row can say about other keys that were down with it: modifiers that
// held, and a chord that was meant but came too late.
import type { Card } from '../backend/types.ts';
import { isChord, pressed, ruleRef, type KeyName, type Rule } from '../model/keymap.ts';
import type { Entry } from './log.ts';

type Judged = 'card' | 'now';

const holds = (of: Card, at: number) => of.pressed < at && (of.released === null || of.released > at);

/** The modifiers that programs saw as held when this key came. */
export const modifiersWith = (entry: Entry, which: Judged = 'card'): KeyName[] => entry[which].under.filter((k) => !entry[which].sent.includes(k));

/** A chord whose keys were down together, only not soon enough. */
export interface Late {
  rule: Rule;
  first: KeyName;
  late: KeyName;
  /** Milliseconds between the first key and the last, and those allowed. */
  gap: number;
  within: number;
}

/** Longer apart than this, nobody meant them together. */
const MEANT = 500;

/** The latest press of `key` that was still down at `at`. */
const pressAt = (entries: Entry[], key: KeyName, at: number) =>
  entries.findLast(({ card }) => card.key === key && (card.pressed === at || holds(card, at)));

function lateIn(rule: Rule, within: number, last: Entry, entries: Entry[]): Late | null {
  const all = pressed(rule).map((key) => pressAt(entries, key, last.card.pressed));
  const found = all.filter((e) => e !== undefined);
  const [first] = found.toSorted((a, b) => a.card.pressed - b.card.pressed);
  if (found.length !== all.length || !first) return null;
  const gap = Math.round((last.card.pressed - first.card.pressed) / 1000);
  if (gap <= within || gap > MEANT) return null;
  return { rule, first: first.card.key, late: last.card.key, gap, within };
}

const workedAsChord = ({ card, keymap }: Entry) => {
  const rule = card.rule && ruleRef(keymap, card.rule);
  return rule ? isChord(rule) : false;
};

/** Which rows belong to a chord that came too late. Only chords that need no
 * condition: whether one held then, a card does not tell. */
export function lateChords(entries: Entry[]): Map<number, Late> {
  const late = new Map<number, Late>();
  for (const last of entries) {
    const block = last.keymap.keyboards.length === 1 ? last.keymap.keyboards[0] : undefined;
    const chords = block?.rules.filter((r) => isChord(r) && !r.when.length && pressed(r).includes(last.card.key)) ?? [];
    if (!block || workedAsChord(last)) continue;
    const found = chords.map((rule) => lateIn(rule, block.chord_within, last, entries)).find((l) => l !== null);
    if (!found) continue;
    for (const key of pressed(found.rule)) {
      const part = pressAt(entries, key, last.card.pressed);
      if (part && !workedAsChord(part)) late.set(part.id, found);
    }
  }
  return late;
}
