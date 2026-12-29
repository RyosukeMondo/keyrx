// A rule as a sentence with blanks, and a sentence with its blanks filled as a
// rule. The words are templates in `ja.ts` and `en.ts`. A new kind of action
// needs a line in FORM_OF and one in FORMS; both are checked by the compiler.
import { DEFAULT_AFTER, isChord, pressed, type Action, type Address, type Hold, type KeyName, type Typing } from '../model/keymap.ts';
import type { Texts } from './ja.ts';

/** What a user can choose between. `keys` is one key or a combination. */
export type Kind = 'swap' | 'shortcut' | 'unshifted' | 'tap_hold' | 'once' | 'type' | 'layer' | 'toggle';

/** Blanks that a key on the keyboard can fill. */
export const PRESSABLE: SlotName[] = ['out', 'tap', 'hold', 'list', 'modifier'];

export type SlotName = 'key' | 'out' | 'list' | 'tap' | 'hold' | 'after' | 'typing' | 'pause' | 'modifier' | 'within' | 'layer';

export type Value =
  | { keys: KeyName[]; inTurn?: boolean }
  /** null: no time does it. */
  | { ms: number | null }
  | { layer: string }
  | { typing: Typing }
  | { nothing: true };

export type Values = Partial<Record<SlotName, Value>>;

/** `value` is null while the blank is still to be filled. */
export type Part = { text: string } | { slot: SlotName; value: Value | null };

type Template = keyof Texts['sentence'];

interface Line {
  /** Some are said otherwise for some values. */
  say: Template | ((v: Values) => Template);
  /** As it is unless somebody changes it: not worth reading in a list. */
  usual?: (v: Values) => boolean;
}

/** What a sentence is about: a key or a chord. */
export type Subject = Pick<Address, 'key' | 'with'>;

interface Form {
  /** The names of its templates, one per line of the editor. */
  lines: Line[];
  /** The same said of a chord, where the engine allows one. */
  chord?: Template;
  /** Blanks filled from the start, for the key it is for. */
  begin: (key: KeyName) => Values;
  read: (action: Action) => Values | null;
  build: (v: Values) => Action | null;
}

const keysOf = (value: Value | undefined): KeyName[] => (value && 'keys' in value ? value.keys : []);
const one = (value: Value | undefined): KeyName | undefined => keysOf(value)[0];
const ms = (value: Value | undefined, usual: number): number => (value && 'ms' in value ? (value.ms ?? usual) : usual);
/** The time of a tap-hold key, which may be none at all. */
const limitOf = (value: Value | undefined): number | null => (value && 'ms' in value ? value.ms : DEFAULT_AFTER);
const isShift = (key: KeyName): boolean => key === 'LShift' || key === 'RShift';
const typingOf = (value: Value | undefined): Typing => (value && 'typing' in value ? value.typing : 'decides');
const layerOf = (value: Value | undefined): string | undefined => (value && 'layer' in value ? value.layer : undefined);

function holdOf(value: Value | undefined): Hold | null {
  const layer = layerOf(value);
  if (layer !== undefined) return { layer };
  const key = one(value);
  return key === undefined ? null : { key };
}

const layerForm = (kind: 'layer' | 'toggle'): Form => ({
  lines: [{ say: kind }],
  chord: `chord_${kind}`,
  begin: () => ({}),
  read: (a) => (a.do === kind ? { layer: { layer: a.layer } } : null),
  build: (v) => {
    const layer = layerOf(v.layer);
    return layer === undefined ? null : { do: kind, layer };
  },
});

export const FORMS: Record<Kind, Form> = {
  swap: {
    lines: [{ say: 'swap' }],
    chord: 'chord_swap',
    begin: () => ({}),
    read: (a) => (a.do === 'keys' ? { out: { keys: a.keys } } : null),
    build: (v) => {
      const key = one(v.out);
      return key === undefined ? null : { do: 'keys', keys: [key] };
    },
  },
  shortcut: {
    lines: [{ say: 'shortcut' }],
    chord: 'chord_shortcut',
    begin: () => ({}),
    read: (a) => (a.do === 'keys' ? { out: { keys: a.keys } } : null),
    build: (v) => (keysOf(v.out).length ? { do: 'keys', keys: keysOf(v.out) } : null),
  },
  unshifted: {
    lines: [{ say: 'unshifted' }],
    chord: 'chord_unshifted',
    begin: () => ({}),
    read: (a) => (a.do === 'unshifted' ? { out: { keys: a.keys } } : null),
    build: (v) => {
      // The file refuses Shift where every Shift is let go.
      const keys = keysOf(v.out).filter((k) => !isShift(k));
      return keys.length ? { do: 'unshifted', keys } : null;
    },
  },
  tap_hold: {
    lines: [
      { say: (v) => (limitOf(v.after) === null ? 'tap_hold_never' : 'tap_hold') },
      { say: 'tap_hold_typing', usual: (v) => typingOf(v.typing) === 'decides' },
      { say: 'tap_hold_pause', usual: (v) => ms(v.pause, 0) === 0 },
    ],
    begin: (key) => ({ tap: { keys: [key] }, after: { ms: DEFAULT_AFTER }, typing: { typing: 'decides' }, pause: { ms: 0 } }),
    read: (a) =>
      a.do === 'tap_hold'
        ? {
            tap: a.tap.length ? { keys: a.tap } : { nothing: true },
            hold: 'key' in a.hold ? { keys: [a.hold.key] } : { layer: a.hold.layer },
            after: { ms: a.after },
            typing: { typing: a.typing },
            pause: { ms: a.pause },
          }
        : null,
    build: (v) => {
      const hold = holdOf(v.hold);
      if (!hold || !v.tap) return null;
      return { do: 'tap_hold', tap: keysOf(v.tap), hold, after: limitOf(v.after), typing: typingOf(v.typing), pause: ms(v.pause, 0) };
    },
  },
  once: {
    lines: [{ say: 'once' }, { say: 'once_after', usual: (v) => ms(v.after, DEFAULT_AFTER) === DEFAULT_AFTER }],
    begin: () => ({ within: { ms: 0 }, after: { ms: DEFAULT_AFTER } }),
    read: (a) => (a.do === 'once' ? { modifier: { keys: [a.modifier] }, within: { ms: a.within }, after: { ms: a.after } } : null),
    build: (v) => {
      const modifier = one(v.modifier);
      return modifier === undefined ? null : { do: 'once', modifier, within: ms(v.within, 0), after: ms(v.after, DEFAULT_AFTER) };
    },
  },
  type: {
    lines: [{ say: 'type' }],
    chord: 'chord_type',
    begin: () => ({}),
    read: (a) => (a.do === 'type' ? { list: { keys: a.keys, inTurn: true } } : null),
    build: (v) => (keysOf(v.list).length ? { do: 'type', keys: keysOf(v.list) } : null),
  },
  layer: layerForm('layer'),
  toggle: layerForm('toggle'),
};

const FORM_OF: { [D in Action['do']]: (action: Extract<Action, { do: D }>) => Kind } = {
  keys: (a) => (a.keys.length === 1 ? 'swap' : 'shortcut'),
  unshifted: () => 'unshifted',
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

const said = (t: Texts, of: Subject, lines: Line[], values: Values): Part[][] =>
  lines.map((line) => fill(t.sentence[typeof line.say === 'function' ? line.say(values) : line.say], { ...values, key: { keys: pressed(of) } }));

const wholeOf = (of: Subject, form: Form): Line[] => (isChord(of) && form.chord ? [{ say: form.chord }] : form.lines);

/** The lines of a sentence about a key or a chord with some blanks filled. */
export const linesFor = (t: Texts, of: Subject, kind: Kind, values: Values): Part[][] => said(t, of, wholeOf(of, FORMS[kind]), values);

/** The sentence for reading: what is as usual is left out. */
export function sentence(t: Texts, of: Subject, action: Action | null): Part[] {
  if (!action) return fill(t.sentence.none, { key: { keys: pressed(of) } });
  const [form, values] = [FORMS[kindOf(action)], valuesOf(action)];
  const lines = said(t, of, wholeOf(of, form).filter((line) => !line.usual?.(values)), values);
  return lines.flatMap((line, i) => (i ? [{ text: t.andThen }, ...line] : line));
}
