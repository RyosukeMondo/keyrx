// What really happened to each key when it was typed. The engine judges all
// typing again after every change of the rules, so the first verdict is kept.
import type { Card } from '../backend/types.ts';
import type { Address, Keymap } from '../model/keymap.ts';
import { numbered } from '../model/keymap.ts';

/** What a key was judged by. */
export interface Setting {
  /** The name of the profile. */
  profile: string;
  /** Which of its keyboards; null: not known. */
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
  rules: Record<number, Address>;
  /** When the first key of its try went down. */
  start: number;
}

type Kept = Pick<Entry, 'card' | 'keymap' | 'rules' | 'setting'>;

export const rulesByNumber = (keymap: Keymap): Record<number, Address> =>
  Object.fromEntries(numbered(keymap).map((at, i) => [i + 1, at]));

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
  /** The same verdicts with their reasons in another language. */
  retell: (judge: (keymap: Keymap) => Card[]) => void;
  clear: () => void;
}

export function createLog(): Log {
  const kept = new Map<number, Kept>();
  return {
    see(cards, keymap, setting) {
      const rules = rulesByNumber(keymap);
      const starts = startsOf(cards);
      return cards.map((now, id) => {
        const before = kept.get(id);
        const entry: Kept = before ?? { card: now, keymap, rules, setting };
        if (!before && now.released !== null && now.kind !== 'undecided') kept.set(id, entry);
        return { id, now, start: starts[id] ?? 0, ...entry };
      });
    },
    retell(judge) {
      const told = new Map<Keymap, Card[]>();
      kept.forEach((entry, id) => {
        const cards = told.get(entry.keymap) ?? judge(entry.keymap);
        told.set(entry.keymap, cards);
        const again = cards[id];
        // A condition about the keyboard may judge differently by now.
        const same = again?.kind === entry.card.kind && again.sent.join() === entry.card.sent.join();
        if (same) kept.set(id, { ...entry, card: again });
      });
    },
    clear: () => kept.clear(),
  };
}
