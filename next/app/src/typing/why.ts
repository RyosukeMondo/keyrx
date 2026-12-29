// From the decisions of the engine about each key to what is said about it.
// No words here: a sentence is named, and what it speaks of goes with it;
// `words/ja-why.ts` has the texts. Names and order are those of
// `next/journal/src/explain.rs`; `tests/unit/reason.test.ts` compares the two.
import type { Because, Fact, RuleRef } from '../backend/facts.ts';
import { isChord, pressed, type Keymap, type KeyName } from '../model/keymap.ts';
import type { jaWhy } from '../words/ja-why.ts';

/** What fills a blank of a sentence. */
export type Filling =
  | { key: KeyName }
  /** Pressed together. */
  | { keys: KeyName[] }
  | { chords: RuleRef[] }
  /** Microseconds. */
  | { ms: number }
  | { rule: RuleRef }
  /** The condition of a rule, as it was instead. */
  | { not: RuleRef; term: number; unknown: boolean }
  | { layer: string }
  /** The keyboard whose rules were asked. */
  | { here: true };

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
  kind: string;
  facts: Fact[];
}

export interface Why {
  because: Said[];
  steps: Step[];
  /** The rule that applied. */
  rule: RuleRef | null;
}

type FactOf<W extends Fact['what']> = Extract<Fact, { what: W }>;
type Name = Said['say'];

const HIDDEN = '•';
/** A key that comes this long after the time for a chord was hardly meant for
 * it: then only a step says so, not the answer. */
const NEARLY = 300_000;

const say = (name: Name, fill: Said['with'] = {}): Said => ({ say: name, with: fill });
const key = (name: KeyName | null): Filling => ({ key: name ?? HIDDEN });
const ms = (micros: number | null): Filling => ({ ms: micros ?? 0 });

/** What is left, of the numbers as they are written, so that they add up. */
const less = (more: number, few: number): Filling => {
  const written = (micros: number) => (micros < 10_000 ? Math.floor(micros / 100) * 100 : Math.floor(micros / 1000) * 1000);
  return ms(Math.max(0, written(more) - written(few)));
};

const skipped = (name: 'skipped' | 'unchanged', { rule, term, unknown = false }: { rule: RuleRef; term: number; unknown?: boolean }) =>
  say(name, { rule: { rule }, but: { not: rule, term, unknown } });

const SOONER = { same_hand: 'was_tap_hand', just_typed: 'was_tap_soon' } as const;
const sooner = (why: Because): Name => (why === 'same_hand' || why === 'just_typed' ? SOONER[why] : 'was_tap_early');

/** Whether the key is part of a chord on its keyboard. Where no other fact
 * tells which rules those are, any will do: "alone" is true all the same. */
function inChord(me: Told, all: Told[], keymap: Keymap): boolean {
  const places = all.filter((t) => t.keyboard === me.keyboard).flatMap((t) => t.facts.flatMap((f) => ('rule' in f && f.rule ? [f.rule.block] : [])));
  const block = places[0] === undefined ? undefined : keymap.keyboards[places[0]];
  return (block ? [block] : keymap.keyboards).some((b) => b.rules.some((r) => isChord(r) && pressed(r).includes(me.key)));
}

/** Why no rule applied. If the key for the missing layer was down but not
 * decided when this one was pressed, and then became a tap, that is why. */
function unchanged(fact: FactOf<'passed_through'>, me: Told, all: Told[], keymap: Keymap): Said[] {
  if (fact.key === HIDDEN) return [say('hidden')];
  const tap = fact.was_tap;
  if (tap) return [skipped('unchanged', tap), say(sooner(tap.why), { first: key(tap.key), other: key(tap.other) })];
  const last = me.facts.findLast((f) => f.what === 'skipped' && f.n < fact.n);
  if (last?.what === 'skipped') return [skipped('unchanged', last)];
  return [say(inChord(me, all, keymap) ? 'no_rule_alone' : 'no_rule', { here: { here: true } })];
}

function decidedText(fact: FactOf<'decided'>): Said {
  const { outcome, why, after, limit } = fact;
  const fill = { after: ms(after), limit: ms(limit), short: less(limit ?? 0, after), ago: ms(fact.ago), pause: ms(fact.pause), other: key(fact.other) };
  if (outcome === 'hold') return say(holdName(why, limit === null), fill);
  if (why === 'same_hand') return say(outcome === 'tap' ? 'tap_hand' : 'nothing_hand', fill);
  if (why === 'just_typed') return say(outcome === 'tap' ? 'tap_soon' : 'nothing_soon', fill);
  if (limit === null) return say(outcome === 'tap' ? 'tap_never' : 'nothing_never', fill);
  return say(outcome, fill);
}

/** `never`: no time makes this key a hold, so no limit is spoken of. */
function holdName(why: Because, never: boolean): Name {
  if (why === 'other_key_pressed') return 'hold_pressed';
  if (why === 'other_key_rolled') return 'hold_rolled';
  if (why === 'other_key_typed') return never ? 'hold_other_never' : 'hold_other';
  if (why === 'too_many_waiting') return never ? 'hold_many_never' : 'hold_many';
  return 'hold';
}

function waitsText(fact: FactOf<'waits'>, me: Told): Said {
  const behind = { behind: key(fact.behind) };
  const handled = me.facts.some((f) => ((f.what === 'input' && f.press) || f.what === 'joins') && f.n < fact.n);
  if (!fact.press) return say(handled ? 'release_waits' : 'up_waits', behind);
  if (fact.chord) return say('waits_chord', behind);
  return say(fact.keyboard === me.keyboard ? 'waits' : 'waits_other', behind);
}

function aloneText(fact: FactOf<'alone'>, me: Told, keymap: Keymap): Said[] {
  const is = (a: RuleRef) => (b: RuleRef) => a.block === b.block && a.rule === b.rule;
  const chords = fact.chords.filter((c) => !fact.taken.some(is(c)));
  const taken = fact.taken.length ? [say('alone_taken', { chords: { chords: fact.taken } })] : [];
  if (taken.length && !chords.length) return taken;
  const other = key(fact.other);
  const why = (): Said => {
    switch (fact.why) {
      case 'released': return say('alone_released', { other });
      case 'too_many_waiting': return say('alone_many');
      case 'other_key': return fact.keyboard === me.keyboard ? say('alone_other', { other, with: { keys: fact.with } }) : say('alone_elsewhere', { other });
      case 'time_up': {
        const [first] = chords;
        if (!first) return say('alone_unfit');
        return say('alone_time', { within: ms((keymap.keyboards[first.block]?.chord_within ?? 0) * 1000), chords: { chords } });
      }
    }
  };
  return [why(), ...taken];
}

const NOT_LATCHED = { used: 'once_used', used_elsewhere: 'once_elsewhere', held: 'once_held', pressed_again: 'once_again' } as const;
const UNLATCHED = { used: 'latch_used', cancelled: 'latch_cancelled', pressed_again: 'latch_again', time_up: 'latch_time' } as const;

const notLatched = (fact: FactOf<'not_latched'>) => say(NOT_LATCHED[fact.why], { modifier: key(fact.modifier), after: ms(fact.after), limit: ms(fact.limit) });

const tooLate = ({ key: late, first, rule, after, within }: FactOf<'too_late'>) =>
  say('too_late', { late: key(late), first: key(first), rule: { rule }, after: ms(after), short: less(after, within), within: ms(within) });

const stillCounts = (fact: FactOf<'still_counts'>) =>
  fact.chord_of === null ? say('still', { other: key(fact.key) }) : say('still_chord', { other: key(fact.key), first: key(fact.chord_of) });

/** The steps of the reasoning that are in one fact, mostly one. */
function stepsOf(fact: Fact, me: Told, keymap: Keymap): Said[] {
  switch (fact.what) {
    case 'input': return fact.press ? [] : [say('released')];
    case 'resumes': return fact.press ? [say('resumes')] : [];
    case 'repeat': return [say('repeat')];
    case 'waits': return [waitsText(fact, me)];
    case 'still_counts': return [stillCounts(fact)];
    case 'in_time_for': return [say('in_time', { modifier: key(fact.modifier) })];
    case 'skipped': return [skipped('skipped', fact)];
    case 'matched':
    case 'joins': return [say('matched', { rule: { rule: fact.rule } })];
    case 'gathers': return [say('gathers', { within: ms(fact.within) })];
    case 'alone': return aloneText(fact, me, keymap);
    case 'too_late': return [tooLate(fact)];
    case 'decided': return [decidedText(fact)];
    case 'rolled': return [say('rolled', { over: key(fact.over) })];
    case 'layer': return [say(fact.on ? 'layer_on' : 'layer_off', { layer: { layer: fact.layer } })];
    case 'layer_shared': return [say('layer_stays', { layer: { layer: fact.layer } })];
    case 'latched': return [say('latched', { modifier: key(fact.modifier) })];
    case 'not_latched': return [notLatched(fact)];
    case 'outlasts': return [say('outlasts', { modifier: key(fact.modifier), behind: key(fact.behind) })];
    case 'unlatched': return [say(UNLATCHED[fact.why], { modifier: key(fact.modifier) })];
    case 'sent': return [say(fact.press ? 'sent_down' : 'sent_up', { key: key(fact.key) })];
    case 'shared': return [say(fact.press ? 'shared_down' : 'shared_up', { key: key(fact.key) })];
    case 'again': return [say('again', { key: key(fact.key) })];
    case 'rules_changed': return [say('rules_changed')];
    case 'chord':
    case 'passed_through':
    case 'released_as_pressed':
    case 'unplugged': return [];
  }
}

/** The answer in a sentence or two: what the last deciding fact says. */
function becauseOf(me: Told, all: Told[], keymap: Keymap): Said[] {
  let because: Said[] = [];
  let still: Said[] = [];
  let remark: Said[] = [];
  let plain = false;
  for (const fact of me.facts) {
    switch (fact.what) {
      case 'matched': because = [say('by_rule', { rule: { rule: fact.rule } })]; break;
      case 'joins': because = [say('joins', { first: key(fact.first), rule: { rule: fact.rule } })]; break;
      case 'passed_through': [plain, because] = [true, unchanged(fact, me, all, keymap)]; break;
      case 'still_counts': still.push(stillCounts(fact)); break;
      case 'decided': [because, still] = [[decidedText(fact), ...still], []]; break;
      case 'rolled': because = [say('rolled', { over: key(fact.over) })]; break;
      case 'not_latched': because = [notLatched(fact)]; break;
      case 'shared': if (fact.press) because = [...(plain ? [] : because), say('shared_down', { key: key(fact.key) })]; break;
      case 'too_late': if (fact.after <= fact.within + NEARLY) remark = [tooLate(fact)]; break;
      default:
    }
  }
  if (me.kind === 'undecided') {
    const had = (what: Fact['what']) => me.facts.some((f) => f.what === what);
    because = [say(had('unplugged') ? 'unplugged' : had('rules_changed') ? 'never_rules' : 'undecided')];
  }
  return [...because, ...remark];
}

/** Why each of these keys, typed one after the other, came out as it did. */
export function whyOf(all: Told[], keymap: Keymap): Why[] {
  return all.map((me) => {
    const steps = me.facts.flatMap((fact) => stepsOf(fact, me, keymap).map((said): Step => ({ at: fact.at, said })));
    const used = me.facts.findLast((f) => f.what === 'matched' || f.what === 'joins');
    return { because: becauseOf(me, all, keymap), steps, rule: used?.rule ?? null };
  });
}
