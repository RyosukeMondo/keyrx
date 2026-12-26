// What is said of keys pressed together, and the engine as its judge.
import { chordsOf, isChord, pressed, withWithin, type Keymap, type KeyName } from '../../src/model/keymap.ts';
import { draftOf } from '../../src/store/state.ts';
import type { Card } from '../../src/backend/types.ts';
import type { Case, Judge } from './claims.ts';
import { hit } from './world.ts';

/** The rules of the picture, for a keyboard that surely gets them. */
function shown({ s }: Case, within?: number): Keymap {
  const block = draftOf(s).keyboards.find((b) => b.match === s.match);
  const keymap = { keyboards: block ? [{ ...block, match: '*' }] : [] };
  return within === undefined ? keymap : withWithin(keymap, '*', within);
}

const subject = ({ s }: Case): KeyName[] => (s.selected === null ? [] : [s.selected, ...s.mates]);
const waits = (cards: Card[]) => cards[0]?.kind === 'undecided';
/** All of them became one chord. */
const joined = (cards: Card[]) => cards.length > 1 && cards.filter((c) => c.facts.some((f) => f.what === 'joins')).length === cards.length - 1;

/** Pressed alone the key waits so long for others, and not longer; it is over
 * when the key is released. */
function alone(keymap: Keymap, key: KeyName, ms: number): boolean {
  const over = (at: number) => hit(keymap, 'k', [key], [], at).held.some((c) => c.facts.some((f) => f.what === 'alone'));
  const early = hit(keymap, 'k', [key], [], 1).cards[0];
  return !over(ms - 1) && over(ms + 1) && early !== undefined && early.waited <= 1000;
}

/** Complete, and still waiting for a longer chord. */
const waitsOn = (keymap: Keymap, keys: KeyName[], ms: number) => {
  const held = (at: number) => waits(hit(keymap, 'k', keys, keys.map(() => 1), at - keys.length + 1).held);
  return held(ms - 1) && !held(ms + 1);
};

/** The last key comes just in time, and just too late. */
const limit = (keymap: Keymap, keys: KeyName[], ms: number) => {
  const last = (at: number) => joined(hit(keymap, 'k', keys, keys.slice(1).map((_, i) => (i === keys.length - 2 ? at - i : 1))).cards);
  return last(ms - 1) && !last(ms + 1);
};

/** The keys that a text names, in any order. */
const naming = (text: string, keys: KeyName[]) => text.split(' + ').sort().join() === keys.map((k) => (k === 'CapsLock' ? 'Caps' : k)).sort().join();
const ruleNamed = (c: Case, text: string) => (shown(c).keyboards[0]?.rules ?? []).filter(isChord).map(pressed).find((keys) => naming(text, keys)) ?? [];
const withinOf = (c: Case) => shown(c).keyboards[0]?.chord_within ?? 0;
/** Somebody pressed these keys, perhaps with others, so long after each other. */
const typed = (c: Case, text: string, gap: number) => c.log.hits.some(({ keys, step }) => {
  const at = keys.flatMap((k, i) => (naming(text, ruleNamed(c, text)) && ruleNamed(c, text).includes(k) ? [i] : []));
  return at.length === text.split(' + ').length && (Math.max(...at) - Math.min(...at)) * step === gap;
});

export const CHORD_CLAIMS: Record<string, Judge> = {
  'chords.within': (c, [ms]: [number]) => {
    const keys = c.s.selected === null ? [] : c.s.mates.length ? subject(c) : pressed(chordsOf(shown(c), '*', c.s.when, c.s.selected)[0] ?? { key: '', with: [] });
    // Under conditions the engine would want them to be so.
    return withinOf(c) === ms && (c.s.when.length > 0 || limit(shown(c), keys, ms));
  },
  'chords.price': (c, [names, ms]: [string[], number]) => names.length === subject(c).length && subject(c).every((key) => alone(shown(c), key, ms)),
  'chords.longer': (c, [, , ms]: [string, string[], number]) => waitsOn(shown(c), subject(c), ms),
  'chords.all': (c, [n]: [number]) => n === shown(c).keyboards[0]?.rules.filter(isChord).length,
  'chords.exists': (c) => joined(hit(shown(c), 'k', c.s.gathering ?? [], (c.s.gathering ?? []).map(() => 1)).cards),
  'chords.tooFew': (c) => c.html.split('data-mate=').length - 1 < 2,
  'chords.late': (c, [keys, gap, within]: [string, number, number]) => typed(c, keys, gap) && gap > within && within === withinOf(c),
  'chords.rolled': (c, [keys, gap]: [string, number]) => typed(c, keys, gap) && gap <= withinOf(c),
  'chords.priceMore': (c, [keys, ms]: [string, number]) => limit(shown(c, ms), ruleNamed(c, keys), ms) && ruleNamed(c, keys).every((key) => alone(shown(c, ms), key, ms)),
  'chords.priceLess': (c, [keys, ms]: [string, number]) => limit(shown(c, ms), ruleNamed(c, keys), ms),
};

/** What has to be said about the chord on the panel, and is not. */
export function missingOfChord(c: Case): string[] {
  if (!c.s.mates.length || c.s.gathering || c.s.when.length || !joined(hit(shown(c), 'k', subject(c), subject(c).map(() => 1)).cards)) return [];
  return [
    ...(c.html.includes('data-price') ? [] : ['NOT SAID: what keys together cost']),
    ...(waitsOn(shown(c), subject(c), withinOf(c)) === c.html.includes('続きのキーを待ちます') ? [] : ['NOT SAID, or wrong: that it waits for more keys']),
  ];
}
