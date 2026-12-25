// The engine in WebAssembly, with types: configurations and typing.
import init, { action_kinds, fits as fits_, keymap_of, key_names, Keeper, Lab, notes, readable_keys, text_of } from '../engine/keyrx_web.js';
import type { Keymap, KeyName } from '../model/keymap.ts';
import { isModifier } from '../model/keys.ts';
import { whyOf, type Why } from '../typing/why.ts';
import type { Card, RawCard } from './types.ts';
import type { Part } from './parts.ts';

interface LineProblem {
  line: number;
  message: string;
}

export type Read = { good: true; keymap: Keymap; notes: LineProblem[] } | { good: false; problems: LineProblem[] };

/** Loads the engine; needed once before anything else here. */
export const loadEngine = async (): Promise<void> => {
  await init();
};

/** The page sees no application, so rules that ask for one never apply here.
 * The engine alone takes "in none of these" for true then. */
const blind = (keymap: Keymap): string => JSON.stringify({
  keyboards: keymap.keyboards.map((b) => ({ ...b, rules: b.rules.map((r) => ({ ...r, when: r.when.map((t) => (t.is === 'app' && !t.on ? { ...t, on: true, apps: t.apps.map((name) => `!${name}`) } : t)) })) })),
});

const parse = <T>(json: string): T => JSON.parse(json) as T;

export function readFile(text: string): Read {
  try {
    const keymap = parse<Keymap>(keymap_of(text));
    return { good: true, keymap, notes: parse(notes(text)) };
  } catch (error) {
    if (typeof error !== 'string' || !error.startsWith('[')) throw error;
    return { good: false, problems: parse(error) };
  }
}

export const writeFile = (keymap: Keymap): string => text_of(JSON.stringify(keymap));

export const readableKeys = (keymap: Keymap): KeyName[] => parse(readable_keys(JSON.stringify(keymap)));

export const allKeyNames = (): KeyName[] => parse(key_names());

/** Whether rules for the keyboards `pattern` are for one called `name`. */
export const fits = (name: string, pattern: string): boolean => fits_(name, pattern);

export const engineActionKinds = (): string[] => parse(action_kinds());

export interface Typed {
  key: (at: number, key: KeyName, press: boolean) => void;
  advance: (at: number) => void;
  /** When `advance` has to be called next, in microseconds. */
  due: () => number | undefined;
  cards: () => Card[];
  cardsWith: (keymap: Keymap) => Card[];
  recording: (masked: boolean) => string;
  load: (recording: string, at: number) => void;
  /** Like `load`, as if it had been typed on this keyboard. */
  goOn: (recording: string, at: number) => void;
  forget: () => void;
  free: () => void;
}

/** Tells each card which modifiers were down when its keys were sent. The same
 * key is sent in the order in which it was typed. */
function withModifiers(cards: RawCard[], sent: [KeyName, boolean][]): Omit<Card, keyof Why>[] {
  const down = new Set<KeyName>();
  const times = new Map<KeyName, KeyName[][]>();
  for (const [key, press] of sent) {
    if (!isModifier(key)) {
      if (press) times.set(key, [...(times.get(key) ?? []), [...down]]);
    } else if (press) down.add(key);
    else down.delete(key);
  }
  return cards.map((card) => {
    const under = card.sent.filter((k) => !isModifier(k)).flatMap((k) => times.get(k)?.shift() ?? []);
    return { ...card, under: [...new Set(under)] };
  });
}

/** The cards with their reasons under these rules. */
export function withWhy<C extends RawCard>(cards: C[], keymap: Keymap): (C & Why)[] {
  const why = whyOf(cards, keymap);
  return cards.map((card, i) => ({ ...card, ...(why[i] ?? { because: [], steps: [], rule: null }) }));
}

export interface Kept {
  key: (at: number, key: KeyName, press: boolean) => void;
  /** Forgets what is too old by now. */
  passes: (at: number) => void;
  count: () => number;
  inTheMiddle: () => boolean;
  recording: (masked: boolean) => string;
  free: () => void;
}

/** The recorder of the service, for a keyboard called `name`. */
export function keepTyping(keymap: Keymap, name: string, at: number): Kept {
  const keeper = Keeper.start(blind(keymap), name, at);
  return {
    key: (time, key, press) => keeper.key(time, key, press),
    passes: (time) => keeper.passes(time),
    count: () => keeper.count(),
    inTheMiddle: () => keeper.in_the_middle(),
    recording: (masked) => keeper.recording(masked),
    free: () => keeper.free(),
  };
}

/** The same some microseconds later. */
export const laterBy = <C extends RawCard>(card: C, by: number): C => ({
  ...card, pressed: card.pressed + by, released: card.released === null ? null : card.released + by, facts: card.facts.map((f) => ({ ...f, at: f.at + by })),
});

/** The keys of a part of a recording, whose first key was at `since`. */
export function cardsIn({ recording, keymap, began, until, over }: Part<unknown>, name: string, since: number): Card[] {
  const lab = Lab.of(blind(keymap), name, false);
  lab.look_at(recording(false), until - began);
  const cards = withModifiers(parse(lab.cards()), parse(lab.sent()));
  lab.free();
  // Down when the rules changed: the engine knows nothing of that.
  const cut = <C extends RawCard>(card: C): C =>
    over && (card.released === null || card.kind === 'undecided') ? { ...card, facts: [...card.facts, { what: 'rules_changed', at: until - began, n: Number.MAX_SAFE_INTEGER }] } : card;
  return withWhy(cards.map((card) => laterBy(cut(card), began - since)), keymap);
}

/** A keyboard called `name` with this keymap; times are microseconds. */
export function typeWith(keymap: Keymap, name: string): Typed {
  // The words of the engine's own cards are not used.
  const lab = Lab.of(blind(keymap), name, false);
  const explained = (cards: string, sent: string, by: Keymap) => withWhy(withModifiers(parse(cards), parse(sent)), by);
  return {
    key: (at, key, press) => void lab.key(at, key, press),
    advance: (at) => void lab.advance(at),
    due: () => lab.next_deadline(),
    cards: () => explained(lab.cards(), lab.sent(), keymap),
    cardsWith: (other) => {
      const json = blind(other);
      return explained(lab.cards_of(json), lab.sent_of(json), other);
    },
    recording: (masked) => lab.recording(masked),
    load: (recording, at) => lab.load(recording, at),
    goOn: (recording, at) => lab.go_on(recording, at),
    forget: () => lab.forget(),
    free: () => lab.free(),
  };
}
