// What really happened to each key when it was typed. The engine judges all
// typing again after every change of the rules, so the first verdict is kept.
import type { Card } from '../backend/types.ts';
import type { Keymap } from '../model/keymap.ts';

/** What a key was judged by. */
export interface Setting {
  /** The name of the profile; null: there was none. */
  profile: string | null;
  /** Which of its keyboards; null: not known, as in a recording. */
  match: string | null;
  /** Others had rules of their own. */
  split: boolean;
  /** With changes that were not applied then. */
  changed: boolean;
}

export interface Entry {
  id: number;
  /** What happened. */
  card: Card;
  /** The same key under today's rules. */
  now: Card;
  /** What it happened under: a profile, and its rules at that time. */
  setting: Setting;
  keymap: Keymap;
  /** When the first key of its try went down. */
  start: number;
}

type Kept = Pick<Entry, 'card' | 'keymap' | 'setting'>;

/** For each card, when the first key of its try went down. */
export function startsOf(cards: Card[]): number[] {
  let start = 0;
  let until = -1;
  return cards.map((card) => {
    if (card.pressed >= until) start = card.pressed;
    until = Math.max(until, card.released ?? Number.POSITIVE_INFINITY);
    return start;
  });
}

export interface Log {
  see: (cards: Card[], keymap: Keymap, setting: Setting) => Entry[];
  clear: () => void;
}

export function createLog(): Log {
  const kept = new Map<number, Kept>();
  return {
    see(cards, keymap, setting) {
      const starts = startsOf(cards);
      return cards.map((now, id) => {
        const before = kept.get(id);
        const entry: Kept = before ?? { card: now, keymap, setting };
        if (!before && now.released !== null && now.kind !== 'undecided') kept.set(id, entry);
        return { id, now, start: starts[id] ?? 0, ...entry };
      });
    },
    clear: () => kept.clear(),
  };
}
