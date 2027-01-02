import { LAYOUTS } from '../model/keys.ts';
import { modifierLabel, windowsKey, words } from './model.ts';
import { mac } from './system.ts';

// Pitch includes the gutter. The stepped return extends into the next row.
export type Position = [key: string, width: number, gap: number, stepped: boolean];
export interface Physical { kind: string; id: string; rows: Position[][] }
export interface Device { label: string; id: string; handle: string }
export interface Inventory { devices: Device[]; saved: Physical | null; native: boolean; confirmed?: boolean; corrupt?: boolean }
export const cap = (key: string, w = 1, gap = 0, stepped = false): Position => [key, w, gap, stepped];
const letters = (s: string) => [...s].map(k => cap(k));
const compact = [
  ['Escape', ...Array.from({ length: 12 }, (_, i) => 'F' + (i + 1)), 'PrintScreen', 'NumLock', 'Pause', 'Delete'].map(k => cap(k, 15.5 / 17)),
  [cap('Grave', 1.1), ...[...'1234567890'].map(n => cap('Num' + n)), cap('Minus'), cap('Equal'), cap('Yen'), cap('Backspace', 1.4)],
  [cap('Tab', 1.5), ...letters('QWERTYUIOP'), cap('LeftBracket'), cap('RightBracket'), cap('Enter', 2, 0, true)],
  [cap('CapsLock', 1.75), ...letters('ASDFGHJKL'), cap('Semicolon'), cap('Quote'), cap('Backslash')],
  [cap('LShift', 2.25), ...letters('ZXCVBNM'), cap('Comma'), cap('Period'), cap('Slash'), cap('Ro'), cap('Up'), cap('RShift', 1.25)],
  [cap('LCtrl', 1.25), cap('Fn'), cap('LMeta', .95), cap('LAlt'), cap('Muhenkan'), cap('Space', 3.25), cap('Henkan'), cap('KatakanaHiragana'),
    cap('RAlt', .9), cap('Menu', .9), cap('Left'), cap('Down'), cap('Right', 1.25)],
];
function standard(kind: 'jis' | 'us') {
  return LAYOUTS[kind].map(row => row.map(c => cap(windowsKey(c.key) ?? 'gap', c.width, 0, kind === 'jis' && c.key === 'Enter')));
}
export const presets: Record<string, Position[][]> = { compact, jis: standard('jis'), us: standard('us') };
export const kinds: Record<string, string> = { compact: 'コンパクト JIS', jis: '標準 JIS', us: '標準 US', custom: '手作り配列' };
export const fallback: Physical = { kind: 'jis', rows: presets.jis!, id: '' };
// Manufacturer's 86-key photo: https://www.sanwa.co.jp/product/syohin?code=SKB-KG3BKN2
export function recognized(devices: Device[]) {
  if (devices.length !== 1) return false;
  return /^SANWA(?: SUPPLY)? SKB-KG3BKN2(?: VID_[0-9A-F]{4} PID_[0-9A-F]{4})?$/i.test(devices[0]!.label);
}
// A picture is never a target for input. A snapshot can describe a match,
// but cannot authorize registration, even when there is only one keyboard.
export function restored({ devices, saved, corrupt }: Inventory): Physical {
  if (corrupt) return fallback;
  if (saved) return { ...saved, id: '' };
  return recognized(devices) ? { kind: 'compact', rows: compact, id: '' } : fallback;
}

const family = (label: string) => label.match(/VID_[0-9A-F]{4} PID_[0-9A-F]{4}/i)?.[0].toUpperCase();
export function layoutStatus({ devices, saved, confirmed, corrupt }: Inventory) {
  if (corrupt) return '保存済みの配列を読めません。仮表示中です。元ファイルを保護しています。';
  if (!saved) return recognized(devices) ? '機種名から仮表示' :
    devices.length > 1 ? '複数台 · 仮表示' : '機種未確定 · 仮表示';
  if (!saved.id) return '共通の図 · 登録先は未選択';
  const matches = devices.filter(d => d.id === saved.id);
  const match = matches[0];
  const reason = !match ? '保存時の機器が見つかりません' :
    matches.length !== 1 || devices.some(d => d !== match && d.handle === match.handle) ? '識別子が重複しています' :
    devices.some(d => d !== match && (d.label === match.label || (family(match.label) && family(match.label) === family(d.label)))) ?
      '同型の機器が複数あります' :
    !confirmed ? '再接続や画面の開き直しで接続の継続を確認できません' : '';
  return reason ? '保存済みの図のみ · ' + reason + '。登録先を選び直してください。' :
    '保存済みの図 · 識別子末尾 ' + saved.id.slice(-5) + ' と一致';
}
const jis = Object.fromEntries(LAYOUTS.jis.flat().map(c => [windowsKey(c.key) ?? "", c.print] as const));
const us = Object.fromEntries(LAYOUTS.us.flat().map(c => [c.key ?? "", c.print] as const));
export const legend = (key: string, kind: string): string =>
  mac && /^(L|R)(Meta|Alt|Ctrl)$/.test(key) ? modifierLabel(key.slice(1)) :
  (kind === 'us' ? us : jis)[key] ?? ({ gap: '·', Fn: 'Fn', Menu: '☰', NumLock: 'NumLk', PrintScreen: 'PrtSc', RAlt: 'Alt', Delete: 'Del' } as Record<string, string>)[key] ?? words.key(key);
export const secondary: Record<string, string> = { Up: 'PgUp', Left: 'Home', Down: 'PgDn', Right: 'End', Delete: 'Ins', PrintScreen: 'SysRq', NumLock: 'ScrLk', Pause: 'Break',
  Num7: '7', Num8: '8', Num9: '9', Num0: '*', U: '4', I: '5', O: '6', P: '−', J: '1', K: '2', L: '3', Semicolon: '+', M: '0', Period: '.', Slash: '/' };
export const units = (rows: Position[][]) => Math.max(15, ...rows.map(row => row.reduce((s, c) => s + c[1] + c[2], 0)));

export function adjacent(rows: Position[][], key: string, direction: string) {
  const positions = rows.map(row => {
    let x = 0;
    return row.map(([name, width, gap]) => {
      x += width + gap;
      return { name, x: x - width / 2 };
    }).filter(p => p.name !== 'gap' && p.name !== 'Fn');
  });
  const i = positions.findIndex(row => row.some(c => c.name === key));
  const row = positions[i] ?? [];
  const j = row.findIndex(c => c.name === key);
  const x = row[j]?.x ?? 0;
  if (direction === 'Left' || direction === 'Right') return row[j + (direction === 'Left' ? -1 : 1)]?.name;
  return positions[i + (direction === 'Up' ? -1 : 1)]?.sort((a, b) => Math.abs(a.x - x) - Math.abs(b.x - x))[0]?.name;
}

// Secondary JIS legends are printed markings. They do not define engine keys.
const marks = [
  ['Num1 Num2 Num3 Num4 Num5 Num6 Num7 Num8 Num9 Num0 Minus Equal Yen', 'ぬふあうえおやゆよわほへー'],
  ['Q W E R T Y U I O P LeftBracket RightBracket', 'たていすかんなにらせ゛゜'],
  ['A S D F G H J K L Semicolon Quote Backslash', 'ちとしはきくまのりれけむ'],
  ['Z X C V B N M Comma Period Slash Ro', 'つさそひこみもねるめろ'],
] as const;
export const kana = new Map(marks.flatMap(([keys, labels]) => keys.split(' ').map((key, i) => [key, labels[i]] as const)));

export const shifted: Record<string, string> = {
  Num1: '!', Num2: '"', Num3: '#', Num4: '$', Num5: '%', Num6: '&', Num7: "'", Num8: '(', Num9: ')',
  Minus: '=', Equal: '~', Yen: '|', LeftBracket: '`', RightBracket: '{', Semicolon: '+', Quote: '*',
  Backslash: '}', Comma: '<', Period: '>', Slash: '?', Ro: '_',
};
