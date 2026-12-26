// "You nearly had it", for keys pressed together: one that came a moment too
// late, or two letters typed one after the other that became a chord. Another
// time is offered only if the engine reads the same typing the other way by it.
import type { Card } from '../backend/types.ts';
import type { RuleRef } from '../backend/facts.ts';
import { differs, effectOn, FLOW, RECENT, sinceLast, type Effect, type Press } from './advice.ts';

/** Slower than this nobody means to press keys at once. */
const LONGEST = 200;
/** Quicker than this nobody can. */
const SHORTEST = 20;

export interface ChordOffer {
  id: number;
  want: 'together' | 'apart';
  rule: RuleRef;
  /** Milliseconds from the first key to this one. */
  gap: number;
  /** The time as it is, and as it would be. */
  within: number;
  to: number;
  effect: Effect;
  /** Other tries that would come out differently, too. */
  others: Effect[];
}

export interface AskedChord {
  /** The time of the rules that are judged by. */
  withinOf: (rule: RuleRef) => number;
  /** All presses with another time, by their id. */
  judge: (rule: RuleRef, ms: number) => Card[];
}

type Slip = Pick<ChordOffer, 'want' | 'rule' | 'gap' | 'within' | 'to'>;

export const joined = (card: Card | undefined): boolean => card?.facts.some((f) => f.what === 'joins') ?? false;

function slipOf(presses: Press[], press: Press, withinOf: AskedChord['withinOf']): Slip | null {
  const { card } = press;
  const fact = card.facts.find((f) => f.what === 'joins' || f.what === 'too_late');
  if (fact?.what !== 'joins' && fact?.what !== 'too_late') return null;
  const first = presses.findLast((p) => p.card.key === fact.first && p.card.pressed < card.pressed);
  if (!first) return null;
  // In the middle of text letters follow each other; alone they are meant.
  const flows = (sinceLast(presses, first) ?? FLOW) < FLOW;
  const gap = Math.ceil((card.pressed - first.card.pressed) / 1000);
  const [rule, within] = [fact.rule, withinOf(fact.rule)];
  if (fact.what === 'too_late') return flows ? null : { want: 'together', rule, gap, within, to: Math.ceil((gap + 10) / 10) * 10 };
  return flows && gap * 2 >= within ? { want: 'apart', rule, gap, within, to: Math.floor((gap - 5) / 10) * 10 } : null;
}

export function chordAdviceFor(presses: Press[], { withinOf, judge }: AskedChord): ChordOffer | null {
  for (const press of presses.slice(-RECENT).reverse()) {
    const slip = slipOf(presses, press, withinOf);
    if (!slip || slip.to < SHORTEST || slip.to > LONGEST) continue;
    const then = judge(slip.rule, slip.to);
    if (joined(then[press.id]) !== (slip.want === 'together')) continue;
    const starts = new Set(presses.filter((p) => p.start !== press.start && differs(p.card, then[p.id])).map((p) => p.start));
    const effect = (start: number) => effectOn(presses, then, start, null);
    return { id: press.id, ...slip, effect: effect(press.start), others: [...starts].map(effect) };
  }
  return null;
}
