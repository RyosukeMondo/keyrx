// Cuts the texts of `next/journal` into parts, to compare them with what the
// app makes of the decisions (`reason.test.ts`).
import type { KeyName } from '../../src/model/keymap.ts';

export type LayerState = 'notSwitched' | 'wasSwitched' | 'switchedOn' | 'switchedOff' | 'staysOn';

export type ReasonPart =
  | { text: string }
  | { key: KeyName }
  /** One or more chords, as `J+K, J+L`. */
  | { chords: KeyName[][] }
  /** The number the engine knows the rule by: its line. */
  | { rule: number }
  | { layer: string; state: LayerState }
  /** "on this keyboard": whose rules were asked. */
  | { here: true };

const RULE = /(使わなかった規則: |使った規則: |規則どおり: |働いた規則: |Not used: |Used: |Did what the rule says: |which did the work: |同時押し |for the chord )(.+?) \[(?:line )?(\d+)(?:行目)?\]/;

const LAYER_JA = /レイヤー (.+?) (が|は)(オンになった|オフになった|オンのまま|オンだった|オフだった)/;
const LAYER_EN = /[Ll]ayer (.+?) (stays on: something else keeps it on|on|off)(?=[.,]|$)/;

const HERE = /このキーボード(?=では)|on this keyboard/;

const PLAIN: [RegExp, string][] = [
  [/規則/g, 'ルール'],
  [/レイヤー/g, '割り当て'],
  [/switch the layer on/g, 'switch the keys'],
];

function stateJa(verb: string): LayerState {
  if (verb === 'オンになった') return 'switchedOn';
  if (verb === 'オフになった') return 'switchedOff';
  if (verb === 'オンのまま') return 'staysOn';
  return verb === 'オンだった' ? 'wasSwitched' : 'notSwitched';
}

function stateEn(whole: string, verb: string): LayerState {
  if (verb.startsWith('stays')) return 'staysOn';
  // "Layer nav on." is a step; "layer nav off" is why a rule was not used.
  if (whole.startsWith('L')) return verb === 'on' ? 'switchedOn' : 'switchedOff';
  return verb === 'on' ? 'wasSwitched' : 'notSwitched';
}

/** Cuts `text` at the first `pattern`; the rest is cut by `next`. */
function cut(text: string, pattern: RegExp, make: (m: RegExpExecArray) => ReasonPart[], next: (rest: string) => ReasonPart[]): ReasonPart[] {
  const found = pattern.exec(text);
  if (!found) return next(text);
  return [
    ...next(text.slice(0, found.index)),
    ...make(found),
    ...cut(text.slice(found.index + found[0].length), pattern, make, next),
  ];
}

export function reasonParts(text: string, isKey: (name: string) => boolean): ReasonPart[] {
  const words = (piece: string): ReasonPart[] => {
    const plain = PLAIN.reduce((all, [from, to]) => all.replace(from, to), piece);
    return plain.split(/([A-Z][A-Za-z0-9]*(?:\+[A-Z][A-Za-z0-9]*)+(?:, [A-Z][A-Za-z0-9]*(?:\+[A-Z][A-Za-z0-9]*)+)*|[A-Z][A-Za-z0-9]*)/).flatMap((word): ReasonPart[] => {
      if (!word) return [];
      if (word.includes('+')) return [{ chords: word.split(', ').map((chord) => chord.split('+')) }];
      return isKey(word) ? [{ key: word }] : [{ text: word }];
    });
  };
  const here = (piece: string) => cut(piece, HERE, () => [{ here: true }], words);
  const layersEn = (piece: string) => cut(piece, LAYER_EN, (m) => [{ layer: m[1] ?? '', state: stateEn(m[0], m[2] ?? '') }], here);
  const layers = (piece: string) => cut(piece, LAYER_JA, (m) => [{ layer: m[1] ?? '', state: stateJa(m[3] ?? '') }], layersEn);
  const all = cut(text, RULE, (m) => [...words(m[1] ?? ''), { rule: Number(m[3]) }], layers);
  // Neighbouring texts become one again.
  return all.reduce<ReasonPart[]>((parts, part) => {
    const last = parts.at(-1);
    if (last && 'text' in last && 'text' in part) parts[parts.length - 1] = { text: last.text + part.text };
    else parts.push(part);
    return parts;
  }, []);
}
