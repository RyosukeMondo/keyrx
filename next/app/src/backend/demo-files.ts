// What the demo page finds "on disk".
import type { Form } from './types.ts';

export interface DemoFile {
  form: Form;
  file: string;
  text: string;
}

const SCRIPT = `// Vim-like arrows for everybody who sits at this desk.
let limit = 180;
let arrows = [["H", "Left"], ["J", "Down"], ["K", "Up"], ["L", "Right"]];

device_start("*");

map("CapsLock", "VK_Escape");

// Space alone is a space; held it is the arrow layer.
tap_hold("Space", "VK_Space", "MD_00", limit);

when_start("MD_00");
for pair in arrows {
    map(pair[0], "VK_" + pair[1]);
}
map("U", "VK_PageUp");
map("D", "VK_PageDown");
when_end();

device_end();
`;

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
F12 = { toggle = "numbers" } # a number pad under the right hand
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

const TOGETHER = `version = 1

# Written by hand: two keys at once, hands, pauses and applications.
[[keyboard]]
match = "*"
chord_within = 60

[keyboard.keys]
"J+K" = "Escape"
"D+F" = { layer = "nav" }
A = { tap = "A", hold = "LShift", typing = "other_hand" }
F = { tap = "F", hold = "LCtrl", after = 220, pause = 150 }
RShift = { once = "LShift", after = 400 }

[keyboard.hands]
left = ["B"]
right = ["Y"]

[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
H = "Left"
L = "Right"

[[keyboard.when]]
app = ["code*", "chromium"]
[keyboard.when.keys]
F1 = "LCtrl+P"
"U+I" = "LCtrl+Z"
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
    ['vim', { form: 'script', file: 'vim.rhai', text: SCRIPT }],
    ['同時押し', { form: 'toml', file: '同時押し.toml', text: TOGETHER }],
    ['書きかけ', { form: 'toml', file: '書きかけ.toml', text: BROKEN }],
  ]);
