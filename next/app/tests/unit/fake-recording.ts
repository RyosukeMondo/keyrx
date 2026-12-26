// What the made-up service tells of a recording: a part for each set of rules,
// each explained by its own, as `next/host/src/explained.rs` does it.
import { readableKeys } from '../../src/backend/engine.ts';
import type { Part } from '../../src/backend/parts.ts';
import type { RawCard } from '../../src/backend/types.ts';
import type { Answer, HostPart } from '../../src/backend/wire.ts';
import { Lab } from '../../src/engine/keyrx_web.js';

/** The rules of a part, as a settings file. */
export interface Ran {
  text: string;
  profile: string | null;
}

/** Two equal ones mean the same rules; empty: there are none. */
export const printOf = (text: string) => (text === '' ? '' : String([...text].reduce((sum, c) => (sum * 31 + (c.codePointAt(0) ?? 0)) >>> 0, 7)));

function told({ keymap, of, recording, inTheMiddle, began, until, over }: Part<Ran>, since: number): HostPart {
  const lab = Lab.of(JSON.stringify(keymap), 'Desk Keyboard', true);
  lab.look_at(recording(false), until - began);
  const cards = JSON.parse(lab.cards()) as RawCard[];
  lab.free();
  if (over) for (const card of cards) if (card.released === null || card.kind === 'undecided') card.facts.push({ what: 'rules_changed', at: until - began } as RawCard['facts'][number]);
  return { begins: began - since, profile: of.profile, fingerprint: printOf(of.text), cards, facts: cards.map((c) => c.facts), in_the_middle: inTheMiddle };
}

export function whyIn(parts: Part<Ran>[]): Answer {
  const all = parts.map((part) => told(part, parts[0]?.began ?? 0));
  const now = all.pop();
  if (!now) throw new Error('a recording has a part');
  return { is: 'why', ...now, ...(all.length ? { before: all } : {}) };
}

export function saveIn(parts: Part<Ran>[], confirmed: boolean): Answer {
  const readable = [...new Set(parts.flatMap(({ keymap }) => readableKeys(keymap)))];
  if (readable.length && !confirmed) return { is: 'confirm', readable };
  const all = parts.map(({ recording }) => ({ recording: recording(true) }));
  const empty = (text = '') => text.split('\n').filter(Boolean).length < 2;
  while (all.length > 1 && empty(all.at(-1)?.recording)) all.pop();
  const { recording } = all.pop() ?? { recording: '' };
  return { is: 'saved', recording, masked: true, readable, ...(all.length ? { before: all } : {}) };
}
