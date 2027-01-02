// The only source for the picture is a snapshot from the running service.
// 'disk' is allowed into the comparison and diagnostics, never the picture.
import { onMac } from '../model/keys.ts';
import { Inspector, keymap_of } from '../engine/keyrx_web.js';
import { pressed, type Keymap, type Rule, type Action, type Modifier } from '../model/keymap.ts';
import { createWords } from '../words/words.ts';
import type { HostProblem } from '../backend/wire.ts';
import type { Place } from '../backend/types.ts';

export const mac = typeof navigator !== 'undefined' && onMac();
export const words = createWords('ja', mac ? 'mac' : 'jis', { Grave: '半角/全角' });
export const modifierLabel = (key: string) => (mac ? ({ Meta: '⌘', Alt: '⌥', Ctrl: '⌃' } as Record<string, string>)[key] : key === 'Meta' ? 'Win' : undefined) ?? key;
// The Windows hook names scan code 0x29 Grave on both JIS and US.
export const windowsKey = (key: string | null) => key === 'Zenkaku' ? 'Grave' : key;
export interface Reading {
  profile: string;
  form: string;
  path: string;
  loaded_ms: number;
  from_backup: boolean;
  notes: HostProblem[];
  fingerprint: string;
  text: string;
  layers: string[];
  blocks: { match: string; rules: { keys: string[]; place: Place | null }[] }[];
}
export interface Fault { message: string; offline?: boolean; reason?: { kind: string }; problems?: HostProblem[] }
export interface State {
  revision: number;
  mode: string;
  recoverable: boolean;
  version: string;
  folder: string;
  held: number;
  raised: boolean;
  present: boolean;
  trial: boolean;
  recording: boolean;
  reload_error: Fault | null;
  rules_off: { match: string; because: string; rules: number; places: Place[] }[];
  app_rules_off: { rules: number; because: string; places: Place[] } | null;
  live: Reading | null;
  disk?: Reading;
  path?: string;
  problem?: Fault;
}
export interface Context {
  block: number;
  layers: string[];
  ime: boolean;
  language: string;
  app: string | null;
  held: Modifier[];
  device: string;
}
export const initial: Context = { block: 0, layers: [], ime: false, language: 'ja', app: null, device: '', held: [] };

export interface Choice { rule: number | null; candidates: { rule: number; failed: number | null }[] }
export interface Board { layers: string[]; chords: number[][]; active_chords: number[]; keys: Record<string, Choice> }
export interface Decision { active_chords: number[] | null; choice?: Choice | null | undefined; key: string | null; rule: number | null; sent: string[]; outcome: string | null }
export interface Sample { board: Board; decision: Decision | null }
export interface Loaded extends Reading { map: Keymap }

export function decode(read: Reading): Loaded {
  const map = JSON.parse(keymap_of(read.text)) as Keymap;
  const fits = read.blocks.every((b, i) => {
    const actual = map.keyboards[i];
    return actual?.match === b.match && actual.rules.length === b.rules.length &&
      actual.rules.every((r, j) => pressed(r).join('+') === b.rules[j]?.keys.join('+'));
  });
  if (!fits || map.keyboards.length !== read.blocks.length) throw Error('規則と行番号を照合できません。');
  return { ...read, map };
}

export function picture(read: Pick<Loaded, "text">, context: Context): Board {
  const engine = new Inspector(read.text, context.block, JSON.stringify(context));
  try {
    return JSON.parse(engine.board()) as Board;
  } finally {
    engine.free();
  }
}

export function layerOf(a?: Action): string | undefined {
  if (a?.do === 'toggle' || a?.do === 'layer') return a.layer;
  if (a?.do === 'tap_hold' && 'layer' in a.hold) return a.hold.layer;
}

export function output(a: Action, compact = false): string {
  const keys = (names: string[]) => {
    if (!compact) return words.chord(names);
    const short: Record<string, string> = {
      LCtrl: 'Ctrl', RCtrl: 'Ctrl', LAlt: 'Alt', RAlt: 'Alt', LShift: 'Shift', RShift: 'Shift',
      LMeta: 'Win', RMeta: 'Win', Backspace: '⌫', Delete: 'Del', Escape: 'Esc', Enter: '↵',
      Left: '←', Right: '→', Up: '↑', Down: '↓', PageUp: 'PgUp', PageDown: 'PgDn',
    };
    const mods: Record<string, string> = { Ctrl: '⌃', Shift: '⇧', Alt: 'Alt', Win: '⊞' };
    return names.map((name) => {
      if (mac && /^(L|R)(Meta|Alt|Ctrl)$/.test(name)) return modifierLabel(name.slice(1));
      const cap = short[name] ?? words.key(name);
      return names.length > 1 ? mods[cap] ?? cap : cap;
    }).join(names.length > 2 ? '' : '+');
  };
  switch (a.do) {
    case 'keys': return keys(a.keys) || 'なし';
    case 'unshifted': return (compact ? '' : 'Shift を外して ') + keys(a.keys);
    case 'type': return a.keys.map(words.key).join(compact ? ' ' : ' → ');
    case 'once': return keys([a.modifier]);
    case 'toggle': case 'layer': return a.layer;
    case 'tap_hold': return a.tap.length ? keys(a.tap) : 'なし';
  }
}

export function front(rule?: Rule) {
  const a = rule?.action;
  switch (a?.do) {
    case 'tap_hold': return 'layer' in a.hold ? a.hold.layer : words.key(a.hold.key);
    case 'layer': return '押す間';
    case 'toggle': return '切替';
    case 'once': return '次だけ';
    case 'type': return '順番に';
    case 'unshifted': return '⇧ なし';
    default: return '';
  }
}

export function placeText(place?: Place | null) {
  return place ? `${place.file} ${place.line} 行目` : '元の行番号は不明';
}
export function switchKey(rules: Rule[], name: string) {
  const valid = rules.filter((r) => layerOf(r.action) === name && !pressed(r).includes('Zenkaku'));
  return valid.find((r) => !r.when.length) ?? valid[0];
}

export function toggle<T>(list: T[], value: T) {
  return list.includes(value) ? list.filter((v) => v !== value) : [...list, value];
}
