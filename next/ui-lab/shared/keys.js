// Two physical keyboards: what is drawn, and which browser `code` is which key.
// A key is [name, label, width]; width 1 is a letter key. null is a gap.
const row = (names, labels = names) => names.map((name, i) => [name, labels[i], 1]);
const letters = (text) => row([...text]);
const digits = row(['Num1', 'Num2', 'Num3', 'Num4', 'Num5', 'Num6', 'Num7', 'Num8', 'Num9', 'Num0'], [...'1234567890']);
const functions = [['Escape', 'Esc', 1], [null, '', 0.5], ...Array.from({ length: 12 }, (_, i) => [`F${i + 1}`, `F${i + 1}`, 1]), ['Delete', 'Del', 1]];

export const LAYOUTS = {
  jis: [
    functions,
    [['Zenkaku', '半/全', 1], ...digits, ['Minus', '-', 1], ['Equal', '^', 1], ['Yen', '¥', 1], ['Backspace', '⌫', 1]],
    [['Tab', 'Tab', 1.5], ...letters('QWERTYUIOP'), ['LeftBracket', '@', 1], ['RightBracket', '[', 1], ['Enter', 'Enter', 1.5]],
    [['CapsLock', 'Caps', 1.8], ...letters('ASDFGHJKL'), ['Semicolon', ';', 1], ['Quote', ':', 1], ['Backslash', ']', 1], [null, '', 1.2]],
    [['LShift', 'Shift', 2.3], ...letters('ZXCVBNM'), ['Comma', ',', 1], ['Period', '.', 1], ['Slash', '/', 1], ['Ro', '\\', 1], ['RShift', 'Shift', 1.7]],
    [['LCtrl', 'Ctrl', 1.3], ['LMeta', '⊞', 1.1], ['LAlt', 'Alt', 1.2], ['Muhenkan', '無変換', 1.2], ['Space', '空白', 3], ['Henkan', '変換', 1.2], ['KatakanaHiragana', 'かな', 1.2], ['RCtrl', 'Ctrl', 1], ['Left', '←', 0.95], ['Down', '↓', 0.95], ['Up', '↑', 0.95], ['Right', '→', 0.95]],
  ],
  us: [
    functions,
    [['Grave', '`', 1], ...digits, ['Minus', '-', 1], ['Equal', '=', 1], ['Backspace', '⌫', 2]],
    [['Tab', 'Tab', 1.5], ...letters('QWERTYUIOP'), ['LeftBracket', '[', 1], ['RightBracket', ']', 1], ['Backslash', '\\', 1.5]],
    [['CapsLock', 'Caps', 1.8], ...letters('ASDFGHJKL'), ['Semicolon', ';', 1], ['Quote', "'", 1], ['Enter', 'Enter', 2.2]],
    [['LShift', 'Shift', 2.3], ...letters('ZXCVBNM'), ['Comma', ',', 1], ['Period', '.', 1], ['Slash', '/', 1], ['RShift', 'Shift', 2.7]],
    [['LCtrl', 'Ctrl', 1.3], ['LMeta', '⊞', 1.1], ['LAlt', 'Alt', 1.2], ['Space', 'Space', 5.6], ['RAlt', 'Alt', 1], ['RCtrl', 'Ctrl', 1], ['Left', '←', 0.95], ['Down', '↓', 0.95], ['Up', '↑', 0.95], ['Right', '→', 0.95]],
  ],
};

const CODES = {
  Backquote: { jis: 'Zenkaku', us: 'Grave' }, IntlYen: 'Yen', IntlRo: 'Ro', NonConvert: 'Muhenkan', Convert: 'Henkan', KanaMode: 'KatakanaHiragana',
  ShiftLeft: 'LShift', ShiftRight: 'RShift', ControlLeft: 'LCtrl', ControlRight: 'RCtrl', AltLeft: 'LAlt', AltRight: 'RAlt', MetaLeft: 'LMeta', MetaRight: 'RMeta',
  BracketLeft: 'LeftBracket', BracketRight: 'RightBracket', ArrowLeft: 'Left', ArrowRight: 'Right', ArrowUp: 'Up', ArrowDown: 'Down',
};

/** The key name for a browser keyboard event, or null. */
export function keyFromCode(code, layout) {
  const known = CODES[code];
  if (known) return typeof known === 'string' ? known : known[layout];
  if (/^Key[A-Z]$/.test(code)) return code.slice(3);
  if (/^Digit\d$/.test(code)) return `Num${code.slice(5)}`;
  if (/^Numpad\d$/.test(code)) return code;
  return /^(F\d+|Escape|Enter|Backspace|Tab|Space|CapsLock|Delete|Insert|Home|End|PageUp|PageDown|Minus|Equal|Backslash|Semicolon|Quote|Comma|Period|Slash)$/.test(code) ? code : null;
}

const extra = { LShift: '左Shift', RShift: '右Shift', LCtrl: '左Ctrl', RCtrl: '右Ctrl', LAlt: '左Alt', RAlt: '右Alt', LMeta: '左Win', RMeta: '右Win', Escape: 'Esc', Space: '空白', CapsLock: 'Caps', Home: 'Home', End: 'End', PageUp: 'PgUp', PageDown: 'PgDn', Mute: '消音', VolumeUp: '音量＋', VolumeDown: '音量－' };

/** What a key is called on this keyboard, for a person. */
export function keyLabel(name, layout) {
  if (extra[name]) return extra[name];
  const key = LAYOUTS[layout].flat().find(([n]) => n === name);
  return key ? key[1] : name;
}

/** Outputs worth offering, by group. */
export const OUTPUTS = [
  ['よく使う', ['Escape', 'LCtrl', 'LShift', 'LAlt', 'LMeta', 'Enter', 'Backspace', 'Delete', 'Tab', 'Space', 'CapsLock']],
  ['移動', ['Left', 'Down', 'Up', 'Right', 'Home', 'End', 'PageUp', 'PageDown']],
  ['文字', [...'ABCDEFGHIJKLMNOPQRSTUVWXYZ']],
  ['数字と記号', ['Num1', 'Num2', 'Num3', 'Num4', 'Num5', 'Num6', 'Num7', 'Num8', 'Num9', 'Num0', 'Minus', 'Equal', 'LeftBracket', 'RightBracket', 'Semicolon', 'Quote', 'Comma', 'Period', 'Slash', 'Backslash', 'Grave']],
  ['F と音', [...Array.from({ length: 12 }, (_, i) => `F${i + 1}`), 'Mute', 'VolumeDown', 'VolumeUp', 'MediaPlayPause']],
  ['日本語', ['Zenkaku', 'Henkan', 'Muhenkan', 'KatakanaHiragana']],
];
