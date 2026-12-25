// From the decisions of the engine about each key to what is said about it.
// No words here: a sentence is named, and what it speaks of goes with it;
// `words/ja-why.ts` has the texts. The order of the sentences follows
// `next/journal/src/explain.rs`; `tests/unit/reason.test.ts` compares the two.
import type { Fact, RuleRef } from '../backend/facts.ts';
import { ruleRef, type Keymap, type KeyName, type Rule } from '../model/keymap.ts';
import { isModifier } from '../model/keys.ts';
import type { jaWhy } from '../words/ja-why.ts';

/** What fills a blank of a sentence. */
export type Filling =
  | { key: KeyName }
  /** Microseconds. */
  | { ms: number }
  | { rule: RuleRef }
  /** The condition of a rule, as it was instead. */
  | { not: RuleRef; term: number }
  | { layer: string }
  /** The keyboard whose rules were asked. */
  | { here: true }
  | { said: Said };

export interface Said {
  say: keyof typeof jaWhy.said;
  with: Record<string, Filling>;
}

export interface Step {
  at: number;
  said: Said;
}

/** What is needed of a card, from the page or from the service. */
export interface Told {
  key: KeyName;
  keyboard: number;
  pressed: number;
  released: number | null;
  kind: string;
  facts: Fact[];
}

export interface Why {
  because: Said[];
  steps: Step[];
  /** The rule that applied. */
  rule: RuleRef | null;
}

const say = (name: Said['say'], fill: Said['with'] = {}): Said => ({ say: name, with: fill });
const HIDDEN = '•';

type FactOf<W extends Fact['what']> = Extract<Fact, { what: W }>;
const isA = <W extends Fact['what']>(what: W) => (fact: Fact): fact is FactOf<W> => fact.what === what;

const handled = ({ facts }: Told, at: number) => facts.some((f) => f.what === 'input' && f.press && f.at <= at);

/** The press that another key waited for, or that a one-shot key still counts for. */
const downAt = (all: Told[], key: KeyName, keyboard: number, at: number, not: Told) =>
  all.findLast((t) => t !== not && t.key === key && t.keyboard === keyboard && handled(t, at) && (t.released === null || t.released >= at));

/** It may still begin a chord: no rule was looked for yet. In the moment in
 * which that ends, another key only waits for a key that is to be decided. */
function gathers({ facts }: Told, at: number): boolean {
  const decides = facts.some((f) => f.what === 'decided');
  const over = facts.some((f) => (f.what === 'alone' || f.what === 'chord') && (f.at < at || (f.at === at && decides)));
  return !over && facts.some((f) => f.what === 'gathers' && f.at <= at);
}

function skippedText(keymap: Keymap, { rule, term }: FactOf<'skipped'>): Said {
  const layer = ruleRef(keymap, rule)?.when[term]?.is === 'layer';
  return say(layer ? 'skippedLayer' : 'skipped', { rule: { rule }, but: { not: rule, term } });
}

/** Why no rule applied. If the key for the missing layer was down but not
 * decided when this one was pressed, and then became a tap, that is why. */
function unchanged(me: Told, all: Told[], keymap: Keymap): Said[] {
  const skipped = me.facts.filter(isA('skipped'));
  const waited = me.facts.filter(isA('waits')).findLast((f) => f.press);
  const first = waited && downAt(all, waited.behind, waited.keyboard, waited.at, me);
  const decided = first?.facts.find(isA('decided'));
  const action = decided && decided.outcome !== 'hold' ? ruleRef(keymap, decided.rule)?.action : undefined;
  const would = action?.do === 'tap_hold' && 'layer' in action.hold ? action.hold.layer : null;
  const needs = (f: FactOf<'skipped'>, rule: Rule | undefined) => {
    const term = rule?.when[f.term];
    return term?.is === 'layer' && term.on && term.layer === would;
  };
  const missed = first && skipped.findLast((f) => needs(f, ruleRef(keymap, f.rule)));
  if (missed) return [say('unchangedFor', { why: { said: skippedText(keymap, missed) } }), say('tooEarly', { key: { key: first.key } })];
  const last = skipped.at(-1);
  return [last ? say('unchangedFor', { why: { said: skippedText(keymap, last) } }) : say('unchanged', { here: { here: true } })];
}

/** How long ago the key before was pressed that typed something. */
function agoOf(me: Told, all: Told[], at: number): number {
  const typed = all.filter((t) => t !== me && t.pressed < me.pressed && t.facts.some((f) => f.what === 'sent' && f.press && !isModifier(f.key) && f.at <= at));
  return me.pressed - Math.max(...typed.map((t) => t.pressed));
}

const whole = (micros: number) => (micros < 10_000 ? micros : Math.floor(micros / 1000) * 1000);

function decidedText(fact: FactOf<'decided'>, me: Told, all: Told[], keymap: Keymap): Said {
  const { outcome, why, other, after, limit } = fact;
  const action = ruleRef(keymap, fact.rule)?.action;
  const pause = action?.do === 'tap_hold' ? action.pause * 1000 : 0;
  const fill: Said['with'] = {
    after: { ms: after }, limit: { ms: limit }, short: { ms: Math.max(0, limit - whole(after)) },
    ago: { ms: why === 'just_typed' ? agoOf(me, all, fact.at) : 0 }, pause: { ms: pause }, other: { key: other ?? HIDDEN },
  };
  if (outcome === 'hold') return say(why === 'other_key_typed' ? 'holdOtherKey' : why === 'too_many_waiting' ? 'holdTooMany' : 'hold', fill);
  if (why === 'same_hand') return say(outcome === 'tap' ? 'tapSameHand' : 'nothingSameHand', fill);
  if (why === 'just_typed') return say(outcome === 'tap' ? 'tapJustTyped' : 'nothingJustTyped', fill);
  return say(outcome, fill);
}

function waitsText(fact: FactOf<'waits'>, me: Told, all: Told[]): Said {
  const behind: Said['with'] = { key: { key: fact.behind } };
  if (!fact.press) return say(handled(me, fact.at) ? 'releaseCountsLater' : 'releaseWaits', behind);
  const first = downAt(all, fact.behind, fact.keyboard, fact.at, me);
  if (first && gathers(first, fact.at)) return say('waitsForChord', behind);
  return say(fact.keyboard === me.keyboard ? 'waits' : 'waitsForOther', behind);
}

/** A tap is shorter than this. */
function onceLimit(me: Told, keymap: Keymap): number {
  const found = me.facts.findLast(isA('matched'));
  const action = found && ruleRef(keymap, found.rule)?.action;
  return action?.do === 'once' ? action.after * 1000 : 0;
}

function notLatched(fact: FactOf<'not_latched'>, me: Told, keymap: Keymap): Said {
  const fill: Said['with'] = { key: { key: fact.modifier }, after: { ms: (me.released ?? fact.at) - me.pressed }, limit: { ms: onceLimit(me, keymap) } };
  const names = { used: 'onceUsed', used_elsewhere: 'onceUsedElsewhere', held: 'onceHeld', pressed_again: 'oncePressedAgain' } as const;
  return say(names[fact.why], fill);
}

const UNLATCHED = { used: 'latchUsed', cancelled: 'latchCancelled', pressed_again: 'latchPressedAgain', time_up: 'latchTimeUp' } as const;
const ALONE = { time_up: 'aloneTime', released: 'aloneReleased', other_key: 'aloneOtherKey' } as const;

/** One step of the reasoning, where the decision is one. */
function stepOf(fact: Fact, me: Told, all: Told[], keymap: Keymap): Said | null {
  switch (fact.what) {
    case 'input': return fact.press ? null : say('released');
    case 'resumes': return fact.press ? say('resumes') : null;
    case 'repeat': return say('repeat');
    case 'waits': return waitsText(fact, me, all);
    case 'skipped': return skippedText(keymap, fact);
    case 'matched':
    case 'joins': return say('matched', { rule: { rule: fact.rule } });
    case 'gathers': return say('gathers', { within: { ms: fact.within } });
    case 'alone': {
      const within = me.facts.find(isA('gathers'))?.within ?? 0;
      return say(ALONE[fact.why], { within: { ms: within }, other: { key: fact.other ?? HIDDEN } });
    }
    case 'decided': return decidedText(fact, me, all, keymap);
    case 'layer': return say(fact.on ? 'layerOn' : 'layerOff', { set: { layer: fact.layer } });
    case 'layer_shared': return say('layerStays', { set: { layer: fact.layer } });
    case 'latched': return say('latched', { key: { key: fact.modifier } });
    case 'not_latched': return notLatched(fact, me, keymap);
    case 'outlasts': return say('outlasts', { key: { key: fact.modifier }, behind: { key: fact.behind } });
    case 'unlatched': return say(UNLATCHED[fact.why], { key: { key: fact.modifier } });
    case 'sent': return say(fact.press ? 'sentDown' : 'sentUp', { key: { key: fact.key } });
    case 'shared': return say(fact.press ? 'sharedDown' : 'sharedUp', { key: { key: fact.key } });
    case 'again': return say('again', { key: { key: fact.key } });
    case 'chord':
    case 'passed_through':
    case 'released_as_pressed': return null;
  }
}

/** What the decisions about other keys say of this one. */
function fromOthers(me: Told, all: Told[]): Step[] {
  return all.filter((t) => t !== me).flatMap((other) => other.facts.flatMap((fact): Step[] => {
    if (fact.what === 'waits' && !fact.press && handled(other, fact.at) && downAt(all, fact.behind, fact.keyboard, fact.at, other) === me) {
      return [{ at: fact.at, said: say('stillCounts', { key: { key: fact.key } }) }];
    }
    if (fact.what === 'outlasts' && downAt(all, fact.behind, fact.keyboard, fact.at, other) === me) {
      return [{ at: fact.at, said: say('inTimeFor', { key: { key: fact.modifier } }) }];
    }
    return [];
  })).sort((a, b) => a.at - b.at);
}

/** The answer in a sentence or two: what the last deciding fact says. */
function becauseOf(me: Told, all: Told[], keymap: Keymap, still: Step[]): Said[] {
  if (me.kind === 'undecided') return [say('undecided')];
  let because: Said[] = [];
  let plain = false;
  for (const fact of me.facts) {
    if (fact.what === 'matched') because = [say('byRule', { rule: { rule: fact.rule } })];
    else if (fact.what === 'joins') because = [say('joins', { key: { key: fact.first }, rule: { rule: fact.rule } })];
    else if (fact.what === 'passed_through') [plain, because] = [true, fact.key === HIDDEN ? [say('hidden')] : unchanged(me, all, keymap)];
    else if (fact.what === 'decided') because = [decidedText(fact, me, all, keymap), ...still.filter((s) => s.at <= fact.at).map((s) => s.said)];
    else if (fact.what === 'not_latched') because = [notLatched(fact, me, keymap)];
    else if (fact.what === 'shared' && fact.press) because = [...(plain ? [] : because), say('sharedDown', { key: { key: fact.key } })];
  }
  return because;
}

/** In one moment these come first: the key only begins to be judged. */
const BEGINS: Said['say'][] = ['waits', 'waitsForChord', 'waitsForOther', 'releaseWaits', 'resumes', 'skipped', 'skippedLayer', 'matched', 'gathers'];

/** Why each of these keys, typed one after the other, came out as it did. */
export function whyOf(all: Told[], keymap: Keymap): Why[] {
  return all.map((me) => {
    const others = fromOthers(me, all);
    const steps = me.facts.flatMap((fact): Step[] => {
      const said = stepOf(fact, me, all, keymap);
      return said ? [{ at: fact.at, said }] : [];
    });
    for (const step of others) {
      const at = steps.findIndex((s) => s.at > step.at || (s.at === step.at && !BEGINS.includes(s.said.say)));
      steps.splice(at < 0 ? steps.length : at, 0, step);
    }
    const still = others.filter((s) => s.said.say === 'stillCounts');
    const used = me.facts.findLast((f) => f.what === 'matched' || f.what === 'joins');
    return { because: becauseOf(me, all, keymap, still), steps, rule: used?.rule ?? null };
  });
}
