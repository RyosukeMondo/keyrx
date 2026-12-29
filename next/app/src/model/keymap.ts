// The configuration as the screens edit it. The shapes are those of
// `next/web/src/shape.rs`; nothing here knows the form of the file.

import type { RuleRef } from '../backend/facts.ts';

export type KeyName = string;

export type Hold = { key: KeyName } | { layer: string };

export type Action =
  | { do: 'keys'; keys: KeyName[] }
  /** Like `keys`, but with every Shift up that is held. */
  | { do: 'unshifted'; keys: KeyName[] }
  | { do: 'type'; keys: KeyName[] }
  | { do: 'layer'; layer: string }
  | { do: 'toggle'; layer: string }
  /** `tap`: typed together, empty is nothing. `after`: null if no time makes it a hold. */
  | { do: 'tap_hold'; tap: KeyName[]; hold: Hold; after: number | null; typing: Typing; /** No hold this soon after typing. */ pause: number }
  | { do: 'once'; modifier: KeyName; within: number; /** Held this long, it is an ordinary modifier. */ after: number };

export type Typing = 'decides' | 'at_once' | 'ignored' | 'other_hand';

/** A modifier whichever side of the keyboard it is on. */
export type Modifier = 'Shift' | 'Ctrl' | 'Alt' | 'Meta';

export type Term =
  | { is: 'layer'; layer: string; on: boolean }
  | { is: 'ime'; on: boolean }
  | { is: 'language'; language: string; on: boolean }
  | { is: 'device'; device: string }
  | { is: 'app'; apps: string[]; on: boolean }
  /** The user holds it, or does not. */
  | { is: 'held'; modifier: Modifier; on: boolean };

export interface Rule {
  key: KeyName;
  /** The other keys of a chord. */
  with: KeyName[];
  when: Term[];
  action: Action;
  line: number;
}

/** The rules for the keyboards whose name fits `match`. */
export interface Block {
  match: string;
  rules: Rule[];
  /** Milliseconds in which all keys of a chord go down. */
  chord_within: number;
  /** Each key has only its own modifiers and those the user holds. */
  exact_modifiers: boolean;
  /** Keys not typed with the usual hand. */
  hands: { key: KeyName; hand: 'left' | 'right' | 'either' }[];
}

export interface Keymap {
  keyboards: Block[];
}

/** Where a rule is: which keyboards, under which conditions, for which key or
 * chord. `J+K` is not a rule of J. */
export interface Address {
  match: string;
  when: Term[];
  key: KeyName;
  with: KeyName[];
}

export interface Change extends Address {
  was: Action | null;
  now: Action | null;
}

export const EVERY_KEYBOARD = '*';
export const DEFAULT_AFTER = 200;
export const USUAL_CHORD_WITHIN = 50;
/** Keys of one chord, at most: `next/config/src/limits.rs`. */
export const MOST_TOGETHER = 10;

export const emptyKeymap = (): Keymap => ({
  keyboards: [{ match: EVERY_KEYBOARD, rules: [], chord_within: USUAL_CHORD_WITHIN, exact_modifiers: false, hands: [] }],
});

/** No rules; what else is set for "all keyboards" stays. */
export function withoutRules(keymap: Keymap): Keymap {
  const every = blockOf(keymap, EVERY_KEYBOARD);
  return every ? { keyboards: [{ ...every, rules: [] }] } : emptyKeymap();
}

/** The same for the same conditions, in whatever order they are written. */
export const viewOf = (when: readonly Term[]): string =>
  when
    .map(canonical)
    .sort()
    .join('&');

/** The keys of a rule, the same for J+K and K+J. */
const pressedId = (of: Pick<Address, 'key' | 'with'>): string => [of.key, ...of.with].sort().join('+');

export const sameKeys = (a: Pick<Address, 'key' | 'with'>, b: Pick<Address, 'key' | 'with'>): boolean => pressedId(a) === pressedId(b);

export const addressId = (at: Address): string => JSON.stringify([at.match, viewOf(at.when), pressedId(at)]);

export const isChord = (of: Pick<Address, 'with'>): boolean => of.with.length > 0;

/** Every key of a rule, the first one first. */
export const pressed = (of: Pick<Address, 'key' | 'with'>): KeyName[] => [of.key, ...of.with];

export const sameAction = (a: Action | null, b: Action | null): boolean => canonical(a) === canonical(b);

/** Whatever fields there are, in one order: a new field is compared, too. */
function canonical(value: unknown): string {
  if (Array.isArray(value)) return `[${value.map(canonical).join()}]`;
  if (typeof value !== 'object' || value === null) return JSON.stringify(value);
  const fields = Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1));
  return `{${fields.map(([name, of]) => `${name}:${canonical(of)}`).join()}}`;
}

/** The same rules in the same places, whatever lines they are in. */
export const sameKeymap = (a: Keymap, b: Keymap): boolean =>
  a === b || canonical(withoutLines(a)) === canonical(withoutLines(b));

/** Whether `a` holds whenever `b` does, and not the other way round. */
function moreGeneral(a: Rule, b: Rule): boolean {
  const [some, all] = [a.when.map(canonical), b.when.map(canonical)];
  return some.every((t) => all.includes(t)) && !all.every((t) => some.includes(t));
}

/** Without lines, and in one order: that of the keys, and for the same key that
 * in which the engine tries the rules (`next/engine/src/keymap.rs`). */
function inOrder(rules: Rule[]): Rule[] {
  const tried: Rule[] = [];
  for (const rule of rules.map((r) => ({ ...r, line: 0 }))) {
    const at = tried.findIndex((other) => pressedId(other) === pressedId(rule) && moreGeneral(other, rule));
    tried.splice(at < 0 ? tried.length : at, 0, rule);
  }
  return tried.sort((a, b) => (pressedId(a) < pressedId(b) ? -1 : pressedId(a) > pressedId(b) ? 1 : 0));
}

const withoutLines = (keymap: Keymap): Keymap => ({ keyboards: keymap.keyboards.map((k) => ({ ...k, rules: inOrder(k.rules) })) });

/** Whether two blocks do the same, whichever keyboards they are for. Without
 * rules every key is as printed, and nothing else in a block matters. */
export function sameBlock(a: Block | undefined, b: Block | undefined): boolean {
  if (!a?.rules.length || !b?.rules.length) return !a?.rules.length && !b?.rules.length;
  // The time for keys together matters only where there are such rules.
  const plain = (of: Block) => canonical({ ...of, match: '', rules: inOrder(of.rules), chord_within: of.rules.some(isChord) ? of.chord_within : 0 });
  return a === b || plain(a) === plain(b);
}

export const blockOf = (keymap: Keymap, match: string): Block | undefined =>
  keymap.keyboards.find((b) => b.match === match);

const isAt = (at: Address): ((r: Rule) => boolean) => {
  const [view, keys] = [viewOf(at.when), pressedId(at)];
  return (r) => pressedId(r) === keys && viewOf(r.when) === view;
};

/** The chords that `key` belongs to under these conditions. */
export function chordsOf(keymap: Keymap, match: string, when: Term[], key: KeyName): Rule[] {
  const view = viewOf(when);
  return (blockOf(keymap, match)?.rules ?? []).filter((r) => isChord(r) && pressed(r).includes(key) && viewOf(r.when) === view);
}

/** The chords that go on where this one is complete: it waits for them, too. */
export const longerThan = (keymap: Keymap, at: Address): Rule[] =>
  chordsOf(keymap, at.match, at.when, at.key).filter((r) => r.with.length > at.with.length && pressed(at).every((key) => pressed(r).includes(key)));

export function ruleAt(keymap: Keymap, at: Address): Rule | undefined {
  return blockOf(keymap, at.match)?.rules.find(isAt(at));
}

/** A new keymap in which `at` does `action`, or nothing special. */
export function withRule(keymap: Keymap, at: Address, action: Action | null): Keymap {
  const isIt = isAt(at);
  const edit = (of: Block): Block => {
    if (of.match !== at.match) return of;
    // Without any time no chord would ever be complete, and the file be wrong.
    const block = action && isChord(at) && of.chord_within === 0 ? { ...of, chord_within: USUAL_CHORD_WITHIN } : of;
    if (!action) return { ...block, rules: block.rules.filter((r) => !isIt(r)) };
    if (block.rules.some(isIt)) return { ...block, rules: block.rules.map((r) => (isIt(r) ? { ...r, action } : r)) };
    return { ...block, rules: [...block.rules, { key: at.key, with: at.with, when: at.when, action, line: 0 }] };
  };
  return { keyboards: keymap.keyboards.map(edit) };
}

/** The rule `at`, for other keys. */
export const withKeys = (keymap: Keymap, at: Address, { key, with: others }: Pick<Address, 'key' | 'with'>): Keymap => ({
  keyboards: keymap.keyboards.map((b) => (b.match === at.match ? { ...b, rules: b.rules.map((r) => (isAt(at)(r) ? { ...r, key, with: others, line: 0 } : r)) } : b)),
});

/** Another time in which the keys of each chord of a block go down. */
export const withWithin = (keymap: Keymap, match: string, ms: number): Keymap => ({
  keyboards: keymap.keyboards.map((b) => (b.match === match ? { ...b, chord_within: ms } : b)),
});

/** Gives the keyboards called `match` rules of their own, copied from `from`. */
export function withOwnBlock(keymap: Keymap, match: string, from: string): Keymap {
  if (blockOf(keymap, match)) return keymap;
  const like = blockOf(keymap, from) ?? emptyKeymap().keyboards[0];
  // The first block that fits a keyboard is the one it gets.
  return like ? { keyboards: [{ ...structuredClone(like), match }, ...keymap.keyboards] } : keymap;
}

export const withoutBlock = (keymap: Keymap, match: string): Keymap => ({
  keyboards: keymap.keyboards.filter((b) => b.match !== match),
});

/** The layer an action switches, and how. */
export function switches(action: Action): { layer: string; how: 'held' | 'toggled' } | null {
  if (action.do === 'layer') return { layer: action.layer, how: 'held' };
  if (action.do === 'toggle') return { layer: action.layer, how: 'toggled' };
  if (action.do === 'tap_hold' && 'layer' in action.hold) return { layer: action.hold.layer, how: 'held' };
  return null;
}

/** A key or a chord that switches a layer. */
export interface Switcher {
  key: KeyName;
  with: KeyName[];
  how: 'held' | 'toggled';
}

/** Every key that switches `layer`. */
export function switchers(keymap: Keymap, layer: string): Switcher[] {
  const found = new Map<string, Switcher>();
  for (const rule of keymap.keyboards.flatMap((b) => b.rules)) {
    const switched = switches(rule.action);
    if (switched?.layer === layer) found.set(`${pressedId(rule)} ${switched.how}`, { key: rule.key, with: rule.with, how: switched.how });
  }
  return [...found.values()];
}

/** Without the rules of layers that no key switches on (any more). */
export function effective(keymap: Keymap): Keymap {
  let now = keymap;
  for (;;) {
    const on = new Set(now.keyboards.flatMap((b) => b.rules).map((r) => switches(r.action)?.layer));
    const lives = (r: Rule) => r.when.every((t) => t.is !== 'layer' || !t.on || on.has(t.layer));
    const next = { keyboards: now.keyboards.map((b) => ({ ...b, rules: b.rules.filter(lives) })) };
    const count = (k: Keymap) => k.keyboards.reduce((n, b) => n + b.rules.length, 0);
    if (count(next) === count(now)) return next;
    now = next;
  }
}

/** Each set of conditions that has rules or a key that switches to it. */
export function viewsOf(keymap: Keymap, match: string): Term[][] {
  const views = new Map<string, Term[]>([['', []]]);
  const add = (when: Term[]) => {
    const id = viewOf(when);
    if (!views.has(id)) views.set(id, when);
  };
  const rules = blockOf(keymap, match)?.rules ?? [];
  for (const rule of rules) {
    const switched = switches(rule.action);
    if (switched) add([{ is: 'layer', layer: switched.layer, on: true }]);
  }
  rules.forEach((r) => add(r.when));
  return [...views.values()];
}

/** A name for the layer that a key or a chord will switch, the same one each time. */
export function layerNameFor(keymap: Keymap, of: Pick<Address, 'key' | 'with'>): string {
  const own = `hold_${pressed(of).join('_')}`;
  for (let n = 1; ; n += 1) {
    const name = n === 1 ? own : `${own}_${n}`;
    if (switchers(keymap, name).every((s) => sameKeys(s, of))) return name;
  }
}

/** What `now` does differently from `was`, rules of unused layers aside. */
export function changesBetween(was: Keymap, now: Keymap): Change[] {
  const [before, after] = [effective(was), effective(now)];
  const matches = [...new Set([...after.keyboards, ...before.keyboards].map((b) => b.match))];
  return matches.flatMap((match) => {
    const seen = new Map<string, Address>();
    for (const keymap of [after, before]) {
      for (const rule of blockOf(keymap, match)?.rules ?? []) {
        const at = addressIn(match, rule);
        if (!seen.has(addressId(at))) seen.set(addressId(at), at);
      }
    }
    return [...seen.values()]
      .map((at) => ({ ...at, was: ruleAt(before, at)?.action ?? null, now: ruleAt(after, at)?.action ?? null }))
      .filter((c) => !sameAction(c.was, c.now));
  });
}

/** Keyboards with rules of their own that were added or taken away. */
export function blocksChanged(was: Keymap, now: Keymap): { added: string[]; removed: string[] } {
  const names = (k: Keymap) => k.keyboards.map((b) => b.match);
  return {
    added: names(now).filter((m) => !names(was).includes(m)),
    removed: names(was).filter((m) => !names(now).includes(m)),
  };
}

export const addressIn = (match: string, rule: Rule): Address => ({ match, when: rule.when, key: rule.key, with: rule.with });

/** The rule that the engine means, and where it is. */
export const ruleRef = (keymap: Keymap, at: RuleRef): Rule | undefined => keymap.keyboards[at.block]?.rules[at.rule];

export function addressAt(keymap: Keymap, at: RuleRef | null): Address | undefined {
  const [block, rule] = at ? [keymap.keyboards[at.block], ruleRef(keymap, at)] : [];
  return block && rule && addressIn(block.match, rule);
}

/** Every rule in the order the engine numbers them (from 1). */
export const numbered = (keymap: Keymap): Address[] =>
  keymap.keyboards.flatMap((b) => b.rules.map((r) => addressIn(b.match, r)));

export const countRules = (keymap: Keymap): number => numbered(keymap).length;
