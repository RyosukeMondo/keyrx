// Puts names into the texts: keys as they are printed on this keyboard, layers
// as the keys that switch to them. A layer's own name is never shown.
import type { Address, Action, Keymap, KeyName, Modifier, Term } from '../model/keymap.ts';
import { EVERY_KEYBOARD, pressed, switchers } from '../model/keymap.ts';
import { isApple, LAYOUTS, type Layout } from '../model/keys.ts';
import { onApple } from './apple.ts';
import { en } from './en.ts';
import { ja, type Texts } from './ja.ts';
import { problemInJapanese } from './ja-problems.ts';
import { serviceInJapanese } from './ja-service.ts';
import type { Reason } from '../backend/reason.ts';
import { sentence, type Part, type SlotName, type Value } from './sentence.ts';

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
  /** The keyboards a block is for, as a name; `split`: others have their own. */
  keyboards: (match: string, split: boolean) => string;
  modifierName: (modifier: Modifier) => string;
  value: (keymap: Keymap, value: Value | null, about?: KeyName) => string;
  /** What stands in a blank: the same number says other things in others. */
  slot: (keymap: Keymap, slot: SlotName, value: Value | null, about?: KeyName) => string;
  text: (keymap: Keymap, parts: Part[], about?: KeyName) => string;
  /** A rule in one line, with the conditions it has. */
  rule: (keymap: Keymap, at: Omit<Address, 'match'>, action: Action | null) => string;
  /** What the reader of a file or the service says, by its kind if it has one;
   * `null`: only as it is, in English. */
  mistake: (message: string, reason?: Reason | null) => string | null;
}

export function createWords(language: Language, layout: Layout, labels: Record<string, string> = {}, short?: Record<string, string>): Words {
  const usual = isApple(layout) ? onApple(TEXTS[language], language) : TEXTS[language];
  const t = short ? { ...usual, shortModifier: { ...usual.shortModifier, ...short } } : usual;
  const printed = new Map(LAYOUTS[layout].flat().map((c) => [c.key, c.print]));

  const key = (name: KeyName) => labels[name] ?? ARROWS[name] ?? t.key[name] ?? printed.get(name) ?? name.replace(/^Num(?=\d$)/, '');
  const spokenKey = (name: KeyName) => labels[name] ?? (layout === 'jis' ? t.spokenJis[name] : undefined) ?? t.spoken[name] ?? key(name);
  const chord = (keys: KeyName[]) =>
    keys.map((k) => (keys.length > 1 && t.shortModifier[k]) || key(k)).join(' + ');

  function layerPhrase(keymap: Keymap, layer: string, on: boolean): string {
    const by = switchers(keymap, layer);
    if (!by.length) return t.view.nobody(layer);
    const held = by.filter((s) => s.how === 'held').map((s) => chord(pressed(s)));
    const toggled = by.filter((s) => s.how === 'toggled').map((s) => chord(pressed(s)));
    const say = (keys: string[], text: (k: string) => string) => (keys.length ? [text(keys.join(t.view.or))] : []);
    return on
      ? [...say(held, t.view.held), ...say(toggled, t.view.toggled)].join(t.view.or)
      : [...say(held, t.view.notHeld), ...say(toggled, t.view.notToggled)].join(t.view.and);
  }

  /** Shift, Ctrl and so on, as this computer calls them. */
  const modifierName = (modifier: Modifier) => t.shortModifier[`L${modifier}`] ?? modifier;

  function term(keymap: Keymap, one: Term): string {
    switch (one.is) {
      case 'layer': return layerPhrase(keymap, one.layer, one.on);
      case 'ime': return t.view.ime(one.on);
      case 'language': return t.view.language(one.language, one.on);
      case 'device': return t.view.device(one.device);
      case 'app': return t.view.app(one.apps.map(t.view.quote).join(t.view.orNamed), one.on);
      case 'held': return t.view.modifier(modifierName(one.modifier), one.on);
    }
  }

  const phrase = (keymap: Keymap, when: Term[]) => when.map((one) => term(keymap, one)).join(t.view.and);
  const set = (keymap: Keymap, when: Term[]) => (when.length ? t.view.set(phrase(keymap, when)) : t.view.usual);

  function keyboards(match: string, split: boolean): string {
    if (match !== EVERY_KEYBOARD) return t.view.quote(match);
    return split ? t.keyboards.rest : t.keyboards.every;
  }

  function value(keymap: Keymap, v: Value | null, about?: KeyName): string {
    if (!v) return t.blank;
    if ('keys' in v) return v.inTurn ? v.keys.map(key).join(t.inTurn) : chord(v.keys);
    if ('ms' in v) return v.ms === null ? t.never : String(v.ms);
    if ('typing' in v) return t.typing[v.typing];
    if ('nothing' in v) return t.nothing;
    // In a sentence about Space, "while Space is held" would say it twice.
    const by = switchers(keymap, v.layer);
    if (by.length <= 1 && (by[0]?.key ?? about) === about) return t.otherSet;
    return set(keymap, [{ is: 'layer', layer: v.layer, on: true }]);
  }

  function slot(keymap: Keymap, name: SlotName, v: Value | null, about?: KeyName): string {
    const ms = v && 'ms' in v ? (v.ms ?? 0) : 0;
    if (name === 'within') return t.within(ms);
    return name === 'pause' ? t.pause(ms) : value(keymap, v, about);
  }

  const text = (keymap: Keymap, parts: Part[], about?: KeyName) =>
    parts.map((p) => ('text' in p ? p.text : slot(keymap, p.slot, p.value, about))).join('');

  return {
    t, language, layout, key, spokenKey, chord, phrase, set, keyboards, modifierName, value, slot, text,
    mistake: (message, reason) => (language !== 'ja' ? null : reason ? serviceInJapanese(reason, problemInJapanese) : problemInJapanese(message)),
    rule: (keymap, at, action) => {
      const parts = sentence(t, at, action);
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
