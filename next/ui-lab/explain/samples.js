// Made-up typing that shows the usual complaints. Times are milliseconds.
const NAV = `version = 1

[[keyboard]]
match = "*"

[keyboard.keys]
CapsLock = "Escape"
Space = { tap = "Space", hold_layer = "nav" }

[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
H = "Left"
J = "Down"
`;
const HOME_ROW = `version = 1

[[keyboard]]
match = "*"

[keyboard.keys]
F = { tap = "F", hold = "LShift" }
J = { tap = "J", hold = "RShift" }
`;

const tap = (key, down, up) => [[down, key, 1], [up, key, 0]];

function recording(name, presses) {
  const events = presses.flat().sort((a, b) => a[0] - b[0]);
  const head = { keyrx_recording: 2, masked: false, keyboards: [[name]] };
  const lines = events.map(([ms, key, press]) => JSON.stringify([ms * 1000, 0, key, press]));
  return `${[JSON.stringify(head), ...lines].join('\n')}\n`;
}

export const SAMPLES = [
  {
    name: '← を打ったのに、空白と H が出た',
    config: NAV,
    recording: recording('例のキーボード', [
      tap('Space', 0, 162), tap('H', 90, 214),
      tap('Space', 1400, 1790), tap('H', 1510, 1590), tap('J', 1640, 1705),
      tap('CapsLock', 3100, 3180),
    ]),
  },
  {
    name: '速く打つと大文字になる',
    config: HOME_ROW,
    recording: recording('例のキーボード', [
      tap('F', 0, 150), tap('O', 60, 130), tap('R', 210, 280),
      tap('F', 1500, 1590), tap('O', 1610, 1680), tap('R', 1720, 1790),
    ]),
  },
  {
    name: '空白のつもりが、何も出なかった',
    config: NAV,
    recording: recording('例のキーボード', [tap('Space', 0, 120), tap('A', 300, 370), tap('Space', 1500, 1713), tap('B', 1900, 1975)]),
  },
];
