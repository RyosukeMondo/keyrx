// The configuration as the screens edit it. The shapes are those of
// `next/web/src/shape.rs`; nothing here knows the form of the file.

export type KeyName = string;

export type Hold = { key: KeyName } | { layer: string };

export type Action =
  | { do: 'keys'; keys: KeyName[] }
  | { do: 'type'; keys: KeyName[] }
  | { do: 'layer'; layer: string }
  | { do: 'toggle'; layer: string }
  | { do: 'tap_hold'; tap: KeyName | null; hold: Hold; after: number; typing: 'decides' | 'ignored' }
  | { do: 'once'; modifier: KeyName; within: number };

export type Term =
  | { is: 'layer'; layer: string; on: boolean }
  | { is: 'ime'; on: boolean }
  | { is: 'language'; language: string; on: boolean }
  | { is: 'device'; device: string };

export interface Rule {
  key: KeyName;
  when: Term[];
  action: Action;
  line: number;
}

/** The rules for the keyboards whose name fits `match`. */
export interface Block {
  match: string;
  rules: Rule[];
}

export interface Keymap {
  keyboards: Block[];
}

/** Where a rule is: which keyboards, under which conditions, for which key. */
export interface Address {
  match: string;
  when: Term[];
  key: KeyName;
}

export interface Change extends Address {
  was: Action | null;
  now: Action | null;
}

export const EVERY_KEYBOARD = '*';
export const DEFAULT_AFTER = 200;

export const emptyKeymap = (): Keymap => ({ keyboards: [{ match: EVERY_KEYBOARD, rules: [] }] });

/** The same for the same conditions, in whatever order they are written. */
export const viewOf = (when: readonly Term[]): string =>
  when
    .map((term) => JSON.stringify(term, Object.keys(term).sort()))
    .sort()
    .join('&');

export const addressId = (at: Address): string => JSON.stringify([at.match, viewOf(at.when), at.key]);

export const sameAction = (a: Action | null, b: Action | null): boolean => canonical(a) === canonical(b);

function canonical(action: Action | null): string {
  if (!action) return '';
  if (action.do !== 'tap_hold') return JSON.stringify(Object.entries(action).sort(([a], [b]) => a.localeCompare(b)));
  const hold = 'key' in action.hold ? `key ${action.hold.key}` : `layer ${action.hold.layer}`;
  return JSON.stringify([action.do, action.tap, hold, action.after, action.typing]);
}

export const blockOf = (keymap: Keymap, match: string): Block | undefined =>
  keymap.keyboards.find((b) => b.match === match);

export function ruleAt(keymap: Keymap, at: Address): Rule | undefined {
  const view = viewOf(at.when);
  return blockOf(keymap, at.match)?.rules.find((r) => r.key === at.key && viewOf(r.when) === view);
}

/** A new keymap in which `at` does `action`, or nothing special. */
export function withRule(keymap: Keymap, at: Address, action: Action | null): Keymap {
  const view = viewOf(at.when);
  const isIt = (r: Rule) => r.key === at.key && viewOf(r.when) === view;
  const edit = (block: Block): Block => {
    if (block.match !== at.match) return block;
    if (!action) return { ...block, rules: block.rules.filter((r) => !isIt(r)) };
    if (block.rules.some(isIt)) return { ...block, rules: block.rules.map((r) => (isIt(r) ? { ...r, action } : r)) };
    return { ...block, rules: [...block.rules, { key: at.key, when: at.when, action, line: 0 }] };
  };
  return { keyboards: keymap.keyboards.map(edit) };
}

/** Gives the keyboards called `match` rules of their own, copied from `from`. */
export function withOwnBlock(keymap: Keymap, match: string, from: string): Keymap {
  if (blockOf(keymap, match)) return keymap;
  const rules = structuredClone(blockOf(keymap, from)?.rules ?? []);
  // The first block that fits a keyboard is the one it gets.
  return { keyboards: [{ match, rules }, ...keymap.keyboards] };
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

/** Every key that switches `layer`. */
export function switchers(keymap: Keymap, layer: string): { key: KeyName; how: 'held' | 'toggled' }[] {
  const found = new Map<string, { key: KeyName; how: 'held' | 'toggled' }>();
  for (const rule of keymap.keyboards.flatMap((b) => b.rules)) {
    const switched = switches(rule.action);
    if (switched?.layer === layer) found.set(`${rule.key} ${switched.how}`, { key: rule.key, how: switched.how });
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

/** A name for the layer that `key` will switch, the same one each time. */
export function layerNameFor(keymap: Keymap, key: KeyName): string {
  for (let n = 1; ; n += 1) {
    const name = n === 1 ? `hold_${key}` : `hold_${key}_${n}`;
    if (switchers(keymap, name).every((s) => s.key === key)) return name;
  }
}

/** What `now` does differently from `was`, rules of unused layers aside. */
export function changesBetween(was: Keymap, now: Keymap): Change[] {
  const [before, after] = [effective(was), effective(now)];
  const matches = [...new Set([...after.keyboards, ...before.keyboards].map((b) => b.match))];
  return matches.flatMap((match) => {
    const seen = new Map<string, Address>();
    for (const keymap of [after, before]) {
      for (const { key, when } of blockOf(keymap, match)?.rules ?? []) {
        const at = { match, when, key };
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

/** Every rule in the order the engine numbers them (from 1). */
export const numbered = (keymap: Keymap): Address[] =>
  keymap.keyboards.flatMap((b) => b.rules.map(({ key, when }) => ({ match: b.match, when, key })));

export const countRules = (keymap: Keymap): number => numbered(keymap).length;
