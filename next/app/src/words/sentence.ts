// A rule as a sentence with blanks, and a sentence with its blanks filled as a
// rule. The words are templates in `ja.ts` and `en.ts`. A new kind of action
// needs a line in FORM_OF and one in FORMS; both are checked by the compiler.
import type { Action, Hold, KeyName } from '../model/keymap.ts';
import type { Texts } from './ja.ts';

/** What a user can choose between. `keys` is one key or a combination. */
export type Kind = 'swap' | 'shortcut' | 'tap_hold' | 'once' | 'type' | 'layer' | 'toggle';

export type SlotName = 'key' | 'out' | 'list' | 'tap' | 'hold' | 'after' | 'typing' | 'modifier' | 'within' | 'layer';

export type Value =
  | { keys: KeyName[]; inTurn?: boolean }
  | { ms: number }
  | { layer: string }
  | { typing: 'decides' | 'ignored' }
  | { nothing: true };

export type Values = Partial<Record<SlotName, Value>>;

/** `value` is null while the blank is still to be filled. */
export type Part = { text: string } | { slot: SlotName; value: Value | null };

interface Form {
  /** The names of its templates, one per line of the editor. */
  lines: (keyof Texts['sentence'])[];
  /** Blanks filled from the start, for the key it is for. */
  begin: (key: KeyName) => Values;
  read: (action: Action) => Values | null;
  build: (v: Values) => Action | null;
}

const keysOf = (value: Value | undefined): KeyName[] => (value && 'keys' in value ? value.keys : []);
const one = (value: Value | undefined): KeyName | undefined => keysOf(value)[0];
const ms = (value: Value | undefined, usual: number): number => (value && 'ms' in value ? value.ms : usual);
const layerOf = (value: Value | undefined): string | undefined => (value && 'layer' in value ? value.layer : undefined);

function holdOf(value: Value | undefined): Hold | null {
  const layer = layerOf(value);
  if (layer !== undefined) return { layer };
  const key = one(value);
  return key === undefined ? null : { key };
}

const layerForm = (kind: 'layer' | 'toggle'): Form => ({
  lines: [kind],
  begin: () => ({}),
  read: (a) => (a.do === kind ? { layer: { layer: a.layer } } : null),
  build: (v) => {
    const layer = layerOf(v.layer);
    return layer === undefined ? null : { do: kind, layer };
  },
});

export const FORMS: Record<Kind, Form> = {
  swap: {
    lines: ['swap'],
    begin: () => ({}),
    read: (a) => (a.do === 'keys' ? { out: { keys: a.keys } } : null),
    build: (v) => {
      const key = one(v.out);
      return key === undefined ? null : { do: 'keys', keys: [key] };
    },
  },
  shortcut: {
    lines: ['shortcut'],
    begin: () => ({}),
    read: (a) => (a.do === 'keys' ? { out: { keys: a.keys } } : null),
    build: (v) => (keysOf(v.out).length ? { do: 'keys', keys: keysOf(v.out) } : null),
  },
  tap_hold: {
    lines: ['tap_hold', 'tap_hold_typing'],
    begin: (key) => ({ tap: { keys: [key] }, after: { ms: 200 }, typing: { typing: 'decides' } }),
    read: (a) =>
      a.do === 'tap_hold'
        ? {
            tap: a.tap === null ? { nothing: true } : { keys: [a.tap] },
            hold: 'key' in a.hold ? { keys: [a.hold.key] } : { layer: a.hold.layer },
            after: { ms: a.after },
            typing: { typing: a.typing },
          }
        : null,
    build: (v) => {
      const hold = holdOf(v.hold);
      if (!hold || !v.tap) return null;
      const typing = v.typing && 'typing' in v.typing ? v.typing.typing : 'decides';
      return { do: 'tap_hold', tap: one(v.tap) ?? null, hold, after: ms(v.after, 200), typing };
    },
  },
  once: {
    lines: ['once'],
    begin: () => ({ within: { ms: 0 } }),
    read: (a) => (a.do === 'once' ? { modifier: { keys: [a.modifier] }, within: { ms: a.within } } : null),
    build: (v) => {
      const modifier = one(v.modifier);
      return modifier === undefined ? null : { do: 'once', modifier, within: ms(v.within, 0) };
    },
  },
  type: {
    lines: ['type'],
    begin: () => ({}),
    read: (a) => (a.do === 'type' ? { list: { keys: a.keys, inTurn: true } } : null),
    build: (v) => (keysOf(v.list).length ? { do: 'type', keys: keysOf(v.list) } : null),
  },
  layer: layerForm('layer'),
  toggle: layerForm('toggle'),
};

const FORM_OF: { [D in Action['do']]: (action: Extract<Action, { do: D }>) => Kind } = {
  keys: (a) => (a.keys.length === 1 ? 'swap' : 'shortcut'),
  type: () => 'type',
  layer: () => 'layer',
  toggle: () => 'toggle',
  tap_hold: () => 'tap_hold',
  once: () => 'once',
};

export const ACTION_KINDS = Object.keys(FORM_OF);

export const kindOf = (action: Action): Kind => (FORM_OF[action.do] as (a: Action) => Kind)(action);

export const valuesOf = (action: Action): Values => FORMS[kindOf(action)].read(action) ?? {};

export const actionFrom = (kind: Kind, values: Values): Action | null => FORMS[kind].build(values);

/** Splits a template at its blanks and puts in the values. */
export function fill(template: string, values: Values): Part[] {
  const pieces = template.split(/\{(\w+)\}/);
  return pieces.flatMap((piece, i): Part[] => {
    if (i % 2 === 0) return piece ? [{ text: piece }] : [];
    const slot = piece as SlotName;
    return [{ slot, value: values[slot] ?? null }];
  });
}

/** The lines of a sentence about `key` with some blanks filled. */
export const linesFor = (t: Texts, key: KeyName, kind: Kind, values: Values): Part[][] =>
  FORMS[kind].lines.map((line) => fill(t.sentence[line], { ...values, key: { keys: [key] } }));

/** The sentence for reading: what is as usual is left out. */
export function sentence(t: Texts, key: KeyName, action: Action | null): Part[] {
  if (!action) return fill(t.sentence.none, { key: { keys: [key] } });
  const lines = linesFor(t, key, kindOf(action), valuesOf(action));
  const usual = action.do === 'tap_hold' && action.typing === 'decides';
  const read = usual ? lines.slice(0, 1) : lines;
  return read.flatMap((line, i) => (i ? [{ text: t.andThen }, ...line] : line));
}
