// Keys tapped together, no time at all, "at once", a key without Shift, a held
// modifier and exact modifiers: kept in the file, said in both languages,
// explained, and advised about without a time that nobody chose.
import { beforeAll, describe, expect, it } from 'vitest';
import { readFile, typeWith, writeFile } from '../../src/backend/engine.ts';
import { changesOf, withChanges, write } from '../../src/backend/changes.ts';
import { sameBlock, viewsOf, withOwnBlock, withRule, type Action, type Block, type Keymap, type Term } from '../../src/model/keymap.ts';
import { adviceFor, type TapHold } from '../../src/typing/advice.ts';
import { startsOf, type Entry } from '../../src/typing/log.ts';
import { reasonText } from '../../src/ui/Reason.tsx';
import { problemInJapanese } from '../../src/words/ja-problems.ts';
import { actionFrom, kindOf, valuesOf } from '../../src/words/sentence.ts';
import { createWords, type Language } from '../../src/words/words.ts';
import { engineFromDisk } from './engine.ts';

beforeAll(engineFromDisk);

const FILE = `version = 1

[[keyboard]]
match = "*"
exact_modifiers = true

[keyboard.keys]
B = { tap = "LCtrl+M", hold_layer = "one", after = "never", typing = "at_once" }
V = { tap = "V", hold_layer = "one", after = "never", typing = "at_once" }
S = "!Shift+Quote"

[[keyboard.when]]
layer = "one"
held = ["Ctrl", "!Shift"]
[keyboard.when.keys]
W = "Num1"
`;

const read = (text: string): Keymap => {
  const result = readFile(text);
  if (!result.good) throw new Error(result.problems.map((p) => p.message).join());
  return result.keymap;
};
const keymap = () => read(FILE);
const block = (of: Keymap) => of.keyboards[0] as Block;
const at = (key: string) => ({ match: '*', when: [], key, with: [] });
const actionOf = (of: Keymap, key: string) => block(of).rules.find((r) => r.key === key)?.action as Action;

describe('the new shapes of a file', () => {
  it('are read as the screen knows them', () => {
    expect(block(keymap()).exact_modifiers).toBe(true);
    expect(actionOf(keymap(), 'B')).toEqual({ do: 'tap_hold', tap: ['LCtrl', 'M'], hold: { layer: 'one' }, after: null, typing: 'at_once', pause: 0 });
    expect(actionOf(keymap(), 'S')).toEqual({ do: 'unshifted', keys: ['Quote'] });
    expect(block(keymap()).rules.find((r) => r.key === 'W')?.when).toContainEqual({ is: 'held', modifier: 'Shift', on: false });
  });

  it('are written back the same', () => {
    expect(read(writeFile(keymap()))).toEqual(keymap());
  });

  it('stay through a change of another rule, in the file', () => {
    const next = withRule(keymap(), at('A'), { do: 'keys', keys: ['M'] });
    const written = write(FILE, changesOf(keymap(), next));
    if (!written.good) throw new Error(written.message);
    expect(written.text).toContain('exact_modifiers = true');
    expect(written.text).toContain('after = "never"');
    expect(block(withChanges(keymap(), changesOf(keymap(), next))).exact_modifiers).toBe(true);
    // In the picture a keyboard of its own copies it; see the report about the file.
    expect(withOwnBlock(keymap(), 'Travel', '*').keyboards.map((b) => b.exact_modifiers)).toEqual([true, true]);
  });

  it('do not lose the tapped keys when another blank is filled', () => {
    const action = actionOf(keymap(), 'B');
    expect(actionFrom(kindOf(action), { ...valuesOf(action), typing: { typing: 'decides' } })).toEqual({ ...action, typing: 'decides' });
    expect(actionFrom(kindOf(action), { ...valuesOf(action), after: { ms: 300 } })).toEqual({ ...action, after: 300 });
  });

  it('leave Shift out of what is sent without it', () => {
    expect(actionFrom('unshifted', { out: { keys: ['LShift', 'Quote'] } })).toEqual({ do: 'unshifted', keys: ['Quote'] });
    expect(actionFrom('unshifted', { out: { keys: ['RShift'] } })).toBeNull();
  });

  it('count when two keyboards are compared', () => {
    expect(sameBlock(block(keymap()), { ...block(keymap()), exact_modifiers: false })).toBe(false);
  });
});

describe('said on the screen', () => {
  const held: Term[] = [{ is: 'held', modifier: 'Shift', on: true }];

  it.each([
    ['ja', 'B を軽く押すと Ctrl + M、押したままほかのキーを使うと 別の割り当て（時間では決めない）、別のキーを押した瞬間に「押し続けた」扱い（離すのを待たない）', 'S を押すと、Shift を外して : を押したことになる', 'Shift を押している間'],
    ['en', 'Tap B for Ctrl + M, use another key while it is down for another set of keys (never by time), Pressing another key makes it a hold at once, without waiting for its release', 'Pressing S presses : with Shift let go', 'while Shift is held'],
  ])('in %s', (language, tapHold, unshifted, phrase) => {
    const words = createWords(language as Language, 'jis');
    const one = keymap();
    const alone = withRule(one, at('V'), null);
    expect(words.rule(alone, at('B'), actionOf(one, 'B'))).toBe(tapHold);
    expect(words.rule(one, at('S'), actionOf(one, 'S'))).toBe(unshifted);
    expect(words.phrase(one, held)).toBe(phrase);
  });

  it('gives a held modifier a set of its own', () => {
    expect(viewsOf(keymap(), '*').map((when) => createWords('en', 'jis').phrase(keymap(), when))).toContainEqual(expect.stringContaining('while Ctrl is held'));
  });

  it.each([
    'A = "!Ctrl+B"', 'A = "!Shift+RShift+B"', 'A = { hold = "B", after = "no" }', 'A = { hold = "B", typing = "x" }',
  ])('has Japanese for the mistake in %s', (line) => {
    const result = readFile(`version = 1\n[[keyboard]]\n[keyboard.keys]\n${line}\n`);
    if (result.good) throw new Error('no mistake');
    expect(problemInJapanese(result.problems[0]?.message ?? '')).toMatch(line.includes('typing') ? /at_once/ : line.includes('after') ? /"never"/ : /Shift/);
  });

  it.each([
    'exact_modifiers = 1', '[[keyboard.when]]\nheld = "LCtrl"\n[keyboard.when.keys]\nA = "B"',
  ])('has Japanese for the mistake in %s', (lines) => {
    const result = readFile(`version = 1\n[[keyboard]]\n${lines}\n`);
    if (result.good) throw new Error('no mistake');
    expect(problemInJapanese(result.problems[0]?.message ?? '')).toMatch(/true か false|Shift、Ctrl/);
  });
});

type Typing = [number, string, boolean][];

function cardsOf(of: Keymap, typing: Typing) {
  const engine = typeWith(of, 'k');
  for (const [ms, key, press] of typing) engine.key(ms * 1000, key, press);
  engine.advance(9_000_000);
  return engine.cards();
}

function reasons(language: Language, of: Keymap, typing: Typing): string[] {
  const cards = cardsOf(of, typing);
  const starts = startsOf(cards);
  return cards.map((card, id) => {
    const entry: Entry = { id, card, now: card, keymap: of, start: starts[id] ?? 0, setting: { profile: 'p', match: '*', split: false, changed: false } };
    return reasonText(card.because, entry, createWords(language, 'jis'));
  });
}

describe('the modifiers a rolled tap was typed under', () => {
  it('are known although it is sent after a later card sent the same key', () => {
    const of = withRule(keymap(), at('U'), { do: 'keys', keys: ['M'] });
    // B held and a hold, U types an M, then Shift, V, and B let go: tapped only now.
    const [b, , u] = cardsOf(of, [[0, 'B', true], [50, 'A', true], [60, 'A', false], [100, 'U', true], [140, 'U', false], [200, 'LShift', true], [300, 'V', true], [340, 'B', false], [400, 'V', false], [420, 'LShift', false]]);
    expect([b?.under, u?.under]).toEqual([['LShift', 'LCtrl'], []]);
  });
});

describe('why', () => {
  /** B held, V pressed, B let go first. */
  const ROLL: Typing = [[0, 'B', true], [50, 'V', true], [90, 'B', false], [130, 'V', false]];

  it.each([
    ['ja', '軽く押した扱いに変更: 後から押された V より先に離されました。', '押し続けた扱い: 先に押された B が先に離され、そちらが軽く押した扱いになりました。'],
    ['en', 'Tap after all: released before V, which was pressed after it.', 'Hold: B, pressed before it, was released first and is the one tapped.'],
  ])('tells of two keys rolled over, in %s', (language, first, second) => {
    expect(reasons(language as Language, keymap(), ROLL)).toEqual([first, second]);
  });

  it('tells of a key pressed meanwhile, which decides at once', () => {
    const [said] = reasons('en', keymap(), [[0, 'B', true], [50, 'A', true], [90, 'A', false], [130, 'B', false]]);
    expect(said).toBe('Hold: A was pressed while it was down, after 50 ms, which decides at once.');
  });

  it('speaks of no limit where there is none', () => {
    const [said] = reasons('ja', keymap(), [[0, 'B', true], [900, 'B', false]]);
    expect(said).toBe('軽く押した扱い: 900 ミリ秒で離すまで、ほかのキーは押されませんでした。');
  });
});

describe('advice where no time decides', () => {
  const rule: TapHold = { do: 'tap_hold', tap: ['V'], hold: { layer: 'one' }, after: null, typing: 'decides', pause: 0 };

  /** All settings that are asked of the engine about V. */
  function asked(action: TapHold, typing: Typing): TapHold[] {
    const of = withRule(keymap(), at('V'), action);
    const cards = cardsOf(of, typing);
    const starts = startsOf(cards);
    const all: TapHold[] = [];
    adviceFor(cards.map((card, id) => ({ id, card, start: starts[id] ?? 0 })), {
      key: 'V', action, judge: (other) => (all.push(other), cardsOf(withRule(of, at('V'), other), typing)),
    });
    return all;
  }

  it('never offers a time, nor to let only the time decide; "at once" for keys rolled over', () => {
    const all = asked(rule, [[0, 'V', true], [50, 'H', true], [90, 'V', false], [120, 'H', false]]);
    expect(all.map((a) => a.typing)).toContain('at_once');
    expect(all.map((a) => a.after)).toEqual(all.map(() => null));
    expect(all.map((a) => a.typing)).not.toContain('ignored');
  });

  it('asks nothing about a hold that was meant: held alone with a key', () => {
    expect(asked(rule, [[0, 'V', true], [300, 'H', true], [350, 'H', false], [500, 'V', false]])).toEqual([]);
  });
});
