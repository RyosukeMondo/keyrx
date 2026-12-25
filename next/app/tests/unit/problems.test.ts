// The reader of the files speaks English. Whatever a person breaks in a file,
// the Japanese screen has its own words for it.
import { readFileSync } from 'node:fs';
import { beforeAll, expect, test } from 'vitest';
import { readFile } from '../../src/backend/engine.ts';
import { problemInJapanese } from '../../src/words/ja-problems.ts';
import { engineFromDisk } from './engine.ts';

beforeAll(engineFromDisk);

const HEAD = 'version = 1\n[[keyboard]]\n[keyboard.keys]\n';

/** Everything a file can say, from the test of the reader itself. */
const ALL = (() => {
  const source = readFileSync(new URL('../../../config/tests/broken.rs', import.meta.url), 'utf8');
  return /const ALL: &str = r#"([^]*?)"#;/.exec(source)?.[1] ?? '';
})();

const said = (text: string): string[] => {
  const read = readFile(text);
  return (read.good ? read.notes : read.problems).map((p) => p.message);
};

const block = (when: string) => `${HEAD}A = { layer = "x" }\n[[keyboard.when]]\n${when}\n[keyboard.when.keys]\nB = "C"\n`;

/** One mistake of each kind that the reader knows. */
const EACH: [string, string][] = [
  ['A = "Esc"', '「Esc」というキーはありません。ここでは「Escape」と書きます'],
  ['A = "Entr"', '「Entr」というキーはありません。「Enter」のことですか？'],
  ['A = "1"', '「1」というキーはありません。「Num1」のことですか？'],
  ['A = "Zzzzzzzz"', '「Zzzzzzzz」というキーはありません'],
  ['A = { tap = "A+B", hold = "C" }', '「A+B」は組み合わせです。ここに書けるキーはひとつだけです'],
  ['A = 5', '「=」の右に書けるのは、'],
  ['A = "B+B"', '「B」が2回あります'],
  ['A = { layer = "!x" }', '「!x」は layer の名前にできません'],
  ['A = { once = "B" }', '"once" に書けるのは、修飾キー（LCtrl, '],
  ['A = { type = "B" }', '"type" には、'],
  ['A = { tap = "A", hold = "B", typing = "no" }', '"typing" に書けるのは'],
  ['A = { tap = "A", hold = "B", aftre = 5 }', '「aftre」は「hold」と一緒に書けません。「after」のことですか？'],
  ['A = { tap = "A", hold = "B", xxxxxxxx = 5 }', '書けるのは tap, after, typing, pause です'],
  ['A = { layer = "x", xxxxxxx = 5 }', '「xxxxxxx」は「layer」と一緒に書けません'],
  ['A = { tap = 5, hold = "B" }', '"tap" には、" " で囲んだ名前を書きます'],
  ['A = { tap = "A", hold = "B", after = "long" }', '"after" には、0 から 65535 までのミリ秒'],
  ['"J+K" = "A"\n"K+J" = "B"', '4行目にもう書いてあります'],
  ['"J+J" = "A"', '「J」が2回あります'],
  ['"A+B+C+D+E+F+G+H+I+J+K" = "Z"', '10個までです'],
  ['"J+K" = { tap = "A", hold = "B" }', '「J+K」のように一緒に押すキーには'],
  ['A.tap = "B"', '1行で「A = { ... }」と書きます'],
  ['A = { layer = "x" }', 'layer「x」にはルールがない'],
  ['A = { tap = "A", hold = "B", after = 0 }', 'after = 0 では、押してすぐ'],
  ['A = { hold = "B", pause = 5 }', '軽く押した時のキー（tap）がない'],
  ['A = { once = "LCtrl", after = 0 }', 'after = 0 では、軽く押したことにならない'],
  ['"J+K" = "A"\n"J+K+L" = "B"', '「J+K」は「J+K+L」（5行目）の一部でもある'],
  ['A = "B"\nA = "C"', '同じ名前が、前にもあります'],
  ['A = "B', '終わりの「"」がありません'],
];

const WHOLE: [string, string][] = [
  ['', 'version = 1 と書きます'],
  ['version = 1', '[[keyboard]] がありません'],
  ['version = 1\n[keyboard]', '括弧を2つずつ'],
  ['version = 1\n[[keyboard]]\n[[keyboard]]\nmatch = "a"', '2行目のものが、同じキーボードに先に当てはまります'],
  ['version = 1\n[[keyboard]]\nmatch = 5', '"match" には'],
  ['version = 1\n[[keyboard]]\nmacth = "a"', '「match」のことですか？'],
  ['version = 1\n[[keyboard]]\nzzzzzzzzz = "a"', '書けるのは match, '],
  ['version = 1\n[[keyboard]]\nkeys = 5', '"keys" には'],
  ['version = 1\n[[keyboard]]\nwhen = 5', '条件は [[keyboard.when]]'],
  ['version = 1\n[[keyboard]]\nhands = 5', '"hands" は'],
  ['version = 1\n[[keyboard]]\nhands = { left = ["A", "A"] }', '「A」を打つ手が、2回'],
  ['version = 1\n[[keyboard]]\nhands = { left = ["A"] }', '"other_hand" を使うキーがない'],
  ['version = 1\n[[keyboard]]\nhands = { either = ["A"] }\n[keyboard.keys]\nA = { tap = "A", hold = "B", typing = "other_hand" }', 'どちらの手のキーでもない'],
  ['version = 1\n[[keyboard]]\nchord_within = 0\n[keyboard.keys]\n"J+K" = "A"', '「J+K」を一緒に押す時間がありません'],
  ['version = 1\n[[keyboard]]\nchord_within = "a"', '"chord_within" には'],
  ['version = 1\n[[keyboard]]\n[[keyboard.when]]\nime = true', '[keyboard.when.keys] がありません'],
  [block('ime = 5'), '"ime" に書けるのは'],
  [block('language = "Japanese"'), '「Japanese」は言語の印ではありません'],
  [block('device = ["a", "b"]'), '"device" に書ける名前はひとつです'],
  [block(''), 'には条件が要ります'],
  [block('app = "!"'), 'アプリの名前が要ります'],
  [block('app = 5'), '"app" には、名前か'],
  [block(`app = [${'"a", '.repeat(101)}]`), '100個までです'],
  [block('layer = "xy"'), 'layer「xy」に切り替えるキーがありません'],
  [block('layer = "!y"'), 'layer「y」に切り替えるキーがないので、いつもオフ'],
  [block('language = ["ja", "!ja"]'), 'この条件がそろうことはありません'],
  [`${HEAD}[[keyboard.when]]\nlayer = "z"\n[keyboard.when.keys]\nB = { layer = "z" }`, 'その layer の中にしかない'],
];

test.each([...EACH.map(([text, words]) => [HEAD + text, words] as const), ...WHOLE])('%j', (text, words) => {
  const all = said(text).map(problemInJapanese);
  expect(all).not.toContain(null);
  expect(all.join('\n')).toContain(words);
});

/** The strings of a source file of the service, in one line each. */
const strings = (path: string) => [...readFileSync(new URL(path, import.meta.url), 'utf8').matchAll(/"((?:[^"\\]|\\[^])*)"/g)].map((m) => (m[1] ?? '').replace(/\\\n\s*/g, ''));

test('a desktop that could not be asked is named', () => {
  expect(problemInJapanese('Wayland (wayland-0): GNOME on Wayland tells it to no program without an extension; a session with X11 does')).toContain('拡張機能');
  expect(problemInJapanese('X11 (:0): a strange greeting')).toBe('X11（:0）に聞けませんでした: a strange greeting');
});

test.each([
  ['../../../os-windows/src/drivers.rs', 'Windows does not say which keyboard'],
  ['../../../os-windows/src/drivers.rs', 'the driver that says which keyboard'],
  ['../../../os-windows/src/os.rs', 'two keyboards have the same number'],
  ['../../../os-windows/src/windows/mod.rs', 'keyrx does not ask Windows'],
  ['../../../host/src/in_front.rs', '`keyrx apps` does not run'],
  ['../../../host/src/in_front.rs', 'the desktop was not asked'],
  ['../../../host/src/service/in_front.rs', 'the program that '],
  ['../../../os-linux/src/eye.rs', 'this is no desktop session'],
  ['../../../os-linux/src/eye/wayland.rs', 'GNOME on Wayland'],
  ['../../../os-linux/src/eye/wayland.rs', 'KDE tells it'],
  ['../../../os-linux/src/eye/wayland.rs', 'this desktop does not tell'],
  ['../../../os-linux/src/eye/x11.rs', 'no window manager runs'],
  ['../../../os-linux/src/eye/x11.rs', 'the window manager does not tell'],
])('why something is off, as %s says it: %s', (path, begins) => {
  const all = strings(path).filter((text) => text.startsWith(begins));
  expect(all.length).toBeGreaterThan(0);
  expect(all.map(problemInJapanese)).not.toContain(null);
});

/** What the reader says of thousands of slips, once each. */
function ofSlips(): Set<string> {
  const parts = ALL.match(/[\p{L}\p{N}_]+| +|[^]/gu) ?? [];
  const signs = ['=', ',', '"', "'", '{', '}', '[', ']', '.', '#', '\n', 'x', '\\', '\r', '\0', '-', '+', '0', '_'];
  const all = new Set<string>();
  const take = (texts: string[]) => said(texts.join('')).forEach((m) => all.add(m));
  parts.forEach((part, i) => {
    const [before, after] = [parts.slice(0, i), parts.slice(i + 1)];
    take([...before, ...after]);
    take([...before, part, part, ...after]);
    take(before);
    for (const sign of signs) {
      take([...before, sign, part, ...after]);
      take([...before, sign, ...after]);
    }
  });
  return all;
}

test('whatever slip is made in a file, it is told in Japanese', () => {
  const all = ofSlips();
  expect(all.size).toBeGreaterThan(200);
  expect([...all].filter((message) => problemInJapanese(message) === null)).toEqual([]);
}, 120_000);
