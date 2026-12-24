// What the demo page finds "on disk". The script is not run: `keyrx-script`
// is another package, so its result is prepared here, with the line that made
// each rule.
import type { Keymap, Rule } from '../model/keymap.ts';
import type { Form } from './types.ts';

export interface DemoFile {
  form: Form;
  file: string;
  text: string;
  /** Only for the script: what it results in. */
  result?: Keymap;
}

const SCRIPT = `// Vim-like arrows for everybody who sits at this desk.
let limit = 180;
let arrows = [["H", "Left"], ["J", "Down"], ["K", "Up"], ["L", "Right"]];

device_start("*");

map("CapsLock", "Escape");

// Space alone is a space; held it is the arrow layer.
tap_hold("Space", "Space", "MD_00", limit);

when_start("MD_00");
for pair in arrows {
    map(pair[0], pair[1]);
}
map("U", "PageUp");
map("D", "PageDown");
when_end();

device_end();
`;

const nav = (key: string, out: string, line: number): Rule => ({
  key, when: [{ is: 'layer', layer: 'md_00', on: true }], action: { do: 'keys', keys: [out] }, line,
});

const SCRIPT_RESULT: Keymap = {
  keyboards: [
    {
      match: '*',
      rules: [
        { key: 'CapsLock', when: [], action: { do: 'keys', keys: ['Escape'] }, line: 7 },
        { key: 'Space', when: [], action: { do: 'tap_hold', tap: 'Space', hold: { layer: 'md_00' }, after: 180, typing: 'decides' }, line: 10 },
        nav('H', 'Left', 14), nav('J', 'Down', 14), nav('K', 'Up', 14), nav('L', 'Right', 14),
        nav('U', 'PageUp', 16), nav('D', 'PageDown', 17),
      ],
    },
  ],
};

const FRESH = 'version = 1\n\n[[keyboard]]\nmatch = "*"\n\n[keyboard.keys]\n';

const WORK = `version = 1

# Written by hand: both thumbs lead to the arrows.
[[keyboard]]
match = "*"

[keyboard.keys]
CapsLock = "LCtrl"
Muhenkan = { tap = "Muhenkan", hold_layer = "nav" }
Henkan = { tap = "Henkan", hold_layer = "nav" }
RShift = { once = "LShift", within = 1000 }
F = { tap = "F", hold = "LCtrl", after = 220 }
J = { tap = "J", hold = "RCtrl", after = 220 }
F12 = { toggle = "numbers" }
Yen = { type = ["Num0", "Num0", "Num0"] }

[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
H = "Left"
J = "Down"
K = "Up"
L = "Right"
C = "LCtrl+C"
V = "LCtrl+V"

[[keyboard.when]]
layer = "numbers"
[keyboard.when.keys]
U = "Num7"
I = "Num8"
O = "Num9"
`;

const BROKEN = `version = 1

[[keyboard]]
match = "*"

[keyboard.keys]
CapsLock = "Escpae"
Space = { tap = "Space", hold_layer = "nav", befor = 180 }
`;

export const demoFiles = (): Map<string, DemoFile> =>
  new Map([
    ['はじめて', { form: 'toml', file: 'はじめて.toml', text: FRESH }],
    ['仕事', { form: 'toml', file: '仕事.toml', text: WORK }],
    ['vim', { form: 'script', file: 'vim.rhai', text: SCRIPT, result: SCRIPT_RESULT }],
    ['書きかけ', { form: 'toml', file: '書きかけ.toml', text: BROKEN }],
  ]);
