// The keys as they are drawn, what a browser calls them, and which are offered.
import type { KeyName } from './keymap.ts';

/** `mac` and `macus` are the keyboards of Apple. */
export type Layout = 'jis' | 'us' | 'mac' | 'macus';

export const isApple = (layout: Layout): boolean => layout === 'mac' || layout === 'macus';

/** The page runs on a Mac, whatever keyboard is on it. */
export const onMac = (): boolean => navigator.userAgent.includes('Macintosh');

/** Android says Linux, too. */
export const onLinux = (): boolean => /Linux(?!; Android)/.test(navigator.userAgent);

/** A drawn key: its name, what is printed on it, its width in letter keys. */
export interface Cap {
  key: KeyName | null;
  print: string;
  width: number;
}

const cap = (key: KeyName, print = key, width = 1): Cap => ({ key, print, width });
const gap = (width: number): Cap => ({ key: null, print: '', width });
const letters = (text: string) => [...text].map((c) => cap(c));
const digits = [...'1234567890'].map((d) => cap(`Num${d}`, d));
const functions = [
  cap('Escape', 'Esc'),
  gap(0.5),
  ...Array.from({ length: 12 }, (_, i) => cap(`F${i + 1}`)),
  cap('Delete', 'Del', 1.5),
];
const comma = [cap('Comma', ','), cap('Period', '.'), cap('Slash', '/')];

const arrows = [cap('Left', '←', 0.95), cap('Down', '↓', 0.95), cap('Up', '↑', 0.95), cap('Right', '→', 0.95)];
const appleFunctions = functions.map((c) => (c.key === 'Delete' ? cap('Delete', '⌦', 1.5) : c));

export const LAYOUTS: Record<Layout, Cap[][]> = {
  jis: [
    functions,
    [cap('Zenkaku', '半/全'), ...digits, cap('Minus', '-'), cap('Equal', '^'), cap('Yen', '¥'), cap('Backspace', '⌫')],
    [cap('Tab', 'Tab', 1.5), ...letters('QWERTYUIOP'), cap('LeftBracket', '@'), cap('RightBracket', '['), cap('Enter', 'Enter', 1.5)],
    [cap('CapsLock', 'Caps', 1.8), ...letters('ASDFGHJKL'), cap('Semicolon', ';'), cap('Quote', ':'), cap('Backslash', ']'), gap(1.2)],
    [cap('LShift', 'Shift', 2.3), ...letters('ZXCVBNM'), ...comma, cap('Ro', '\\'), cap('RShift', 'Shift', 1.7)],
    [
      cap('LCtrl', 'Ctrl', 1.3), cap('LMeta', '⊞', 1.1), cap('LAlt', 'Alt', 1.2), cap('Muhenkan', '無変換', 1.2), cap('Space', 'Space', 3),
      cap('Henkan', '変換', 1.2), cap('KatakanaHiragana', 'かな', 1.2), cap('RCtrl', 'Ctrl', 1),
      ...arrows,
    ],
  ],
  us: [
    functions,
    [cap('Grave', '`'), ...digits, cap('Minus', '-'), cap('Equal', '='), cap('Backspace', '⌫', 2)],
    [cap('Tab', 'Tab', 1.5), ...letters('QWERTYUIOP'), cap('LeftBracket', '['), cap('RightBracket', ']'), cap('Backslash', '\\', 1.5)],
    [cap('CapsLock', 'Caps', 1.8), ...letters('ASDFGHJKL'), cap('Semicolon', ';'), cap('Quote', "'"), cap('Enter', 'Enter', 2.2)],
    [cap('LShift', 'Shift', 2.3), ...letters('ZXCVBNM'), ...comma, cap('RShift', 'Shift', 2.7)],
    [
      cap('LCtrl', 'Ctrl', 1.3), cap('LMeta', '⊞', 1.1), cap('LAlt', 'Alt', 1.2), cap('Space', 'Space', 5.4), cap('RAlt', 'Alt', 1.2), cap('RCtrl', 'Ctrl', 1),
      ...arrows,
    ],
  ],  mac: [
    appleFunctions,
    [...digits, cap('Minus', '-'), cap('Equal', '^'), cap('Yen', '¥'), cap('Backspace', '⌫', 2)],
    [cap('Tab', 'tab', 1.5), ...letters('QWERTYUIOP'), cap('LeftBracket', '@'), cap('RightBracket', '['), cap('Enter', 'return', 1.5)],
    [cap('LCtrl', 'control', 1.8), ...letters('ASDFGHJKL'), cap('Semicolon', ';'), cap('Quote', ':'), cap('Backslash', ']'), gap(1.2)],
    [cap('LShift', 'shift', 2.3), ...letters('ZXCVBNM'), ...comma, cap('Ro', '_'), cap('RShift', 'shift', 1.7)],
    [cap('CapsLock', 'caps', 1), cap('LAlt', '⌥', 1.2), cap('LMeta', '⌘', 1.3), cap('Hanja', '英数', 1.2), cap('Space', 'space', 4), cap('Hangeul', 'かな', 1.2), cap('RMeta', '⌘', 1.3), ...arrows],
  ],
  macus: [
    appleFunctions,
    [cap('Grave', '`'), ...digits, cap('Minus', '-'), cap('Equal', '='), cap('Backspace', '⌫', 2)],
    [cap('Tab', 'tab', 1.5), ...letters('QWERTYUIOP'), cap('LeftBracket', '['), cap('RightBracket', ']'), cap('Backslash', '\\', 1.5)],
    [cap('CapsLock', 'caps', 1.8), ...letters('ASDFGHJKL'), cap('Semicolon', ';'), cap('Quote', "'"), cap('Enter', 'return', 2.2)],
    [cap('LShift', 'shift', 2.3), ...letters('ZXCVBNM'), ...comma, cap('RShift', 'shift', 2.7)],
    [cap('LCtrl', '⌃', 1.2), cap('LAlt', '⌥', 1.2), cap('LMeta', '⌘', 1.3), cap('Space', 'space', 5), cap('RMeta', '⌘', 1.3), cap('RAlt', '⌥', 1.2), ...arrows],
  ],
};

const CODES: Record<string, KeyName | Record<Layout, KeyName>> = {
  Backquote: { jis: 'Zenkaku', us: 'Grave', mac: 'Grave', macus: 'Grave' },
  Lang1: 'Hangeul', Lang2: 'Hanja',
  // WebKit calls かな of Apple so, too.
  KanaMode: { jis: 'KatakanaHiragana', us: 'KatakanaHiragana', mac: 'Hangeul', macus: 'Hangeul' },
  IntlYen: 'Yen', IntlRo: 'Ro', NonConvert: 'Muhenkan', Convert: 'Henkan',
  ShiftLeft: 'LShift', ShiftRight: 'RShift', ControlLeft: 'LCtrl', ControlRight: 'RCtrl',
  AltLeft: 'LAlt', AltRight: 'RAlt', MetaLeft: 'LMeta', MetaRight: 'RMeta',
  BracketLeft: 'LeftBracket', BracketRight: 'RightBracket',
  ArrowLeft: 'Left', ArrowRight: 'Right', ArrowUp: 'Up', ArrowDown: 'Down',
  IntlBackslash: 'Iso102nd', ContextMenu: 'Menu', AudioVolumeMute: 'Mute', AudioVolumeDown: 'VolumeDown', AudioVolumeUp: 'VolumeUp',
};

const SAME = /^(F\d+|Escape|Enter|Backspace|Tab|Space|CapsLock|NumLock|ScrollLock|PrintScreen|Pause|Delete|Insert|Home|End|PageUp|PageDown|Minus|Equal|Backslash|Semicolon|Quote|Comma|Period|Slash|Numpad\w+)$/;

/** The key a browser means by `code`, if keyrx knows it. */
export function keyFromCode(code: string, layout: Layout): KeyName | null {
  const known = CODES[code];
  if (known) return typeof known === 'string' ? known : known[layout];
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit\d$/.test(code)) return `Num${code.slice(5)}`;
  return SAME.test(code) ? code : null;
}

export const MODIFIERS: KeyName[] = ['LCtrl', 'LShift', 'LAlt', 'LMeta', 'RCtrl', 'RShift', 'RAlt', 'RMeta'];
export const COMMON_MODIFIERS = MODIFIERS.slice(0, 4);
export const isModifier = (key: KeyName): boolean => MODIFIERS.includes(key);

export type OutputGroup = 'common' | 'moving' | 'letters' | 'symbols' | 'functions' | 'japanese';

/** Keys worth offering as the result of another, by group. */
export const OUTPUTS: Record<OutputGroup, KeyName[]> = {
  common: ['Escape', 'LCtrl', 'LShift', 'LAlt', 'LMeta', 'Enter', 'Backspace', 'Delete', 'Tab', 'Space', 'CapsLock'],
  moving: ['Left', 'Down', 'Up', 'Right', 'Home', 'End', 'PageUp', 'PageDown'],
  letters: [...'ABCDEFGHIJKLMNOPQRSTUVWXYZ'],
  symbols: [
    ...[...'1234567890'].map((d) => `Num${d}`),
    'Minus', 'Equal', 'LeftBracket', 'RightBracket', 'Semicolon', 'Quote', 'Comma', 'Period', 'Slash', 'Backslash', 'Grave', 'Yen', 'Ro',
  ],
  functions: [
    ...Array.from({ length: 24 }, (_, i) => `F${i + 1}`),
    'Insert', 'PrintScreen', 'Mute', 'VolumeDown', 'VolumeUp', 'MediaPrevious', 'MediaPlayPause', 'MediaNext',
  ],
  japanese: ['Zenkaku', 'Henkan', 'Muhenkan', 'KatakanaHiragana'],
};

/** The same, without what macOS cannot type. */
const ON_A_MAC: typeof OUTPUTS = { ...OUTPUTS, functions: OUTPUTS.functions.filter((k) => !/^F2[1-4]$/.test(k)), japanese: ['Hanja', 'Hangeul'] };

export const outputsFor = (layout: Layout): typeof OUTPUTS => (isApple(layout) ? ON_A_MAC : OUTPUTS);

/** Where a key is drawn: row and place in the row, gaps not counted. */
export function placeOf(layout: Layout, key: KeyName): { row: number; at: number } | null {
  for (const [row, caps] of LAYOUTS[layout].entries()) {
    const at = caps.filter((c) => c.key).findIndex((c) => c.key === key);
    if (at >= 0) return { row, at };
  }
  return null;
}

/** The key above, below, left or right of `key` in the picture. */
export function neighbour(layout: Layout, key: KeyName, way: 'Left' | 'Right' | 'Up' | 'Down'): KeyName {
  const from = placeOf(layout, key);
  if (!from) return 'Escape';
  const keysIn = (row: number) => {
    let x = 0;
    return (LAYOUTS[layout][row] ?? []).flatMap((c) => {
      const middle = x + c.width / 2;
      x += c.width;
      return c.key ? [{ key: c.key, middle }] : [];
    });
  };
  const here = keysIn(from.row);
  if (way === 'Left' || way === 'Right') return here[from.at + (way === 'Left' ? -1 : 1)]?.key ?? key;
  const middle = here[from.at]?.middle ?? 0;
  const there = keysIn(from.row + (way === 'Up' ? -1 : 1));
  const off = (k: { middle: number }) => Math.abs(k.middle - middle);
  return there.reduce<{ key: KeyName; middle: number } | null>((best, k) => (!best || off(k) < off(best) ? k : best), null)?.key ?? key;
}
