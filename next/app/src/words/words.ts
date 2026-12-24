// Puts names into the texts: keys as they are printed on this keyboard, layers
// as the keys that switch to them. A layer's own name is never shown.
import type { Address, Action, Keymap, KeyName, Term } from '../model/keymap.ts';
import { switchers } from '../model/keymap.ts';
import { LAYOUTS, type Layout } from '../model/keys.ts';
import { en } from './en.ts';
import { ja, type Texts } from './ja.ts';
import { sentence, type Part, type Value } from './sentence.ts';

export type Language = 'ja' | 'en';

export const TEXTS: Record<Language, Texts> = { ja, en };

const ARROWS: Record<string, string> = { Left: '←', Right: '→', Up: '↑', Down: '↓' };

export interface Words {
  t: Texts;
  language: Language;
  layout: Layout;
  key: (key: KeyName) => string;
  /** For a screen reader, which would skip or misread a sign. */
  spokenKey: (key: KeyName) => string;
  chord: (keys: KeyName[]) => string;
  /** "while Space is held" */
  phrase: (keymap: Keymap, when: Term[]) => string;
  /** "Keys while Space is held" */
  set: (keymap: Keymap, when: Term[]) => string;
  value: (keymap: Keymap, value: Value | null, about?: KeyName) => string;
  text: (keymap: Keymap, parts: Part[], about?: KeyName) => string;
  /** A rule in one line, with the conditions it has. */
  rule: (keymap: Keymap, at: Pick<Address, 'key' | 'when'>, action: Action | null) => string;
}

export function createWords(language: Language, layout: Layout): Words {
  const t = TEXTS[language];
  const printed = new Map(LAYOUTS[layout].flat().map((c) => [c.key, c.print]));

  const key = (name: KeyName) => ARROWS[name] ?? t.key[name] ?? printed.get(name) ?? name.replace(/^Num(?=\d$)/, '');
  const spokenKey = (name: KeyName) => t.spoken[name] ?? key(name);
  const chord = (keys: KeyName[]) =>
    keys.map((k) => (keys.length > 1 && t.shortModifier[k]) || key(k)).join(' + ');

  function layerPhrase(keymap: Keymap, layer: string, on: boolean): string {
    const by = switchers(keymap, layer);
    if (!by.length) return t.view.nobody(layer);
    const held = by.filter((s) => s.how === 'held').map((s) => key(s.key));
    const toggled = by.filter((s) => s.how === 'toggled').map((s) => key(s.key));
    const say = (keys: string[], text: (k: string) => string) => (keys.length ? [text(keys.join(t.view.or))] : []);
    return on
      ? [...say(held, t.view.held), ...say(toggled, t.view.toggled)].join(t.view.or)
      : [...say(held, t.view.notHeld), ...say(toggled, t.view.notToggled)].join(t.view.and);
  }

  function term(keymap: Keymap, one: Term): string {
    switch (one.is) {
      case 'layer': return layerPhrase(keymap, one.layer, one.on);
      case 'ime': return t.view.ime(one.on);
      case 'language': return t.view.language(one.language, one.on);
      case 'device': return t.view.device(one.device);
    }
  }

  const phrase = (keymap: Keymap, when: Term[]) => when.map((one) => term(keymap, one)).join(t.view.and);
  const set = (keymap: Keymap, when: Term[]) => (when.length ? t.view.set(phrase(keymap, when)) : t.view.usual);

  function value(keymap: Keymap, v: Value | null, about?: KeyName): string {
    if (!v) return t.blank;
    if ('keys' in v) return v.inTurn ? v.keys.map(key).join(t.inTurn) : chord(v.keys);
    if ('ms' in v) return String(v.ms);
    if ('typing' in v) return t.typing[v.typing];
    if ('nothing' in v) return t.nothing;
    // In a sentence about Space, "while Space is held" would say it twice.
    const by = switchers(keymap, v.layer);
    if (by.length <= 1 && (by[0]?.key ?? about) === about) return t.otherSet;
    return set(keymap, [{ is: 'layer', layer: v.layer, on: true }]);
  }

  const text = (keymap: Keymap, parts: Part[], about?: KeyName) =>
    parts.map((p) => ('text' in p ? p.text : p.slot === 'within' ? withinText(p.value) : value(keymap, p.value, about))).join('');
  const withinText = (v: Value | null) => t.within(v && 'ms' in v ? v.ms : 0);

  return {
    t, language, layout, key, spokenKey, chord, phrase, set, value, text,
    rule: (keymap, at, action) => {
      const parts = sentence(t, at.key, action);
      const said = text(keymap, parts, at.key);
      if (!at.when.length) return said;
      const first = parts[0];
      return t.whileThen(phrase(keymap, at.when), said, first !== undefined && 'text' in first && first.text !== '');
    },
  };
}

/** A name for a screen reader that has in it what the eye reads: who speaks to
 * the computer says what is printed. */
export const named = (printed: string, sentence: string): string =>
  sentence.toLowerCase().includes(printed.toLowerCase()) ? sentence : `${printed} – ${sentence}`;
