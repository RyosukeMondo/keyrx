import { beforeAll, describe, expect, it } from 'vitest';
import { engineActionKinds } from '../../src/backend/engine.ts';
import type { Action, Keymap, Term } from '../../src/model/keymap.ts';
import { ACTION_KINDS, actionFrom, FORMS, kindOf, linesFor, sentence, valuesOf, type Kind } from '../../src/words/sentence.ts';
import { createWords, type Language } from '../../src/words/words.ts';
import { engineFromDisk } from './engine.ts';

beforeAll(engineFromDisk);

const ACTIONS: Action[] = [
  { do: 'keys', keys: ['Escape'] },
  { do: 'keys', keys: ['LCtrl', 'LShift', 'C'] },
  { do: 'type', keys: ['Num0', 'Num0', 'A'] },
  { do: 'layer', layer: 'x' },
  { do: 'toggle', layer: 'x' },
  { do: 'tap_hold', tap: ['Space'], hold: { layer: 'x' }, after: 180, typing: 'decides', pause: 0 },
  { do: 'tap_hold', tap: [], hold: { key: 'LCtrl' }, after: 250, typing: 'ignored', pause: 0 },
  { do: 'tap_hold', tap: ['F'], hold: { key: 'LCtrl' }, after: 250, typing: 'other_hand', pause: 150 },
  { do: 'once', modifier: 'LShift', within: 0, after: 200 },
  { do: 'once', modifier: 'RAlt', within: 900, after: 400 },
  { do: 'unshifted', keys: ['Quote'] },
  { do: 'tap_hold', tap: ['LCtrl', 'M'], hold: { layer: 'x' }, after: null, typing: 'at_once', pause: 0 },
];
const keymap: Keymap = { keyboards: [{ match: '*', rules: [{ key: 'Space', with: [], when: [], action: ACTIONS[5] as Action, line: 1 }], chord_within: 50, exact_modifiers: false, hands: [] }] };

describe('a sentence for every kind of action', () => {
  it('covers what the engine knows, and the examples here cover all of it', () => {
    expect([...ACTION_KINDS].sort()).toEqual(engineActionKinds().sort());
    expect(new Set(ACTIONS.map((a) => a.do))).toEqual(new Set(engineActionKinds()));
    expect(new Set(ACTIONS.map(kindOf))).toEqual(new Set(Object.keys(FORMS) as Kind[]));
  });

  it.each(ACTIONS)('can be read and written back: $do', (action) => {
    expect(actionFrom(kindOf(action), valuesOf(action))).toEqual(action);
  });

  it.each(ACTIONS)('is made again from the blanks on the screen: $do', (action) => {
    const { t } = createWords('ja', 'jis');
    const shown = linesFor(t, { key: 'Space', with: [] }, kindOf(action), valuesOf(action)).flat();
    const blanks = Object.fromEntries(shown.flatMap((p) => ('slot' in p && p.slot !== 'key' ? [[p.slot, p.value ?? undefined]] : [])));
    expect(actionFrom(kindOf(action), blanks)).toEqual(action);
  });

  it.each(['ja', 'en'] as Language[])('says something different for each in %s, with every blank filled', (language) => {
    const words = createWords(language, 'jis');
    const said = ACTIONS.map((a) => words.text(keymap, sentence(words.t, { key: 'F', with: [] }, a), 'F'));
    expect(new Set(said).size).toBe(said.length);
    for (const text of said) {
      expect(text).not.toMatch(/[{}]|undefined/);
      expect(text).not.toContain(words.t.blank === '?' ? ' ? ' : words.t.blank);
    }
  });

  it.each(['ja', 'en'] as Language[])('says of a chord that its keys go together, for all a chord can do, in %s', (language) => {
    const words = createWords(language, 'jis');
    const can = ACTIONS.filter((a) => a.do !== 'tap_hold' && a.do !== 'once');
    for (const action of can) {
      const said = words.rule(keymap, { key: 'J', with: ['K'], when: [] }, action);
      expect(said).toMatch(language === 'ja' ? /^J \+ K を一緒に押/ : /J \+ K (are held )?together/);
      expect(said).not.toMatch(/[{}]|undefined/);
    }
  });

  it('leaves out in a list what is as usual, and nothing else', () => {
    const { rule } = createWords('ja', 'jis');
    const f = { key: 'F', with: [], when: [] };
    const usual: Action = { do: 'tap_hold', tap: ['F'], hold: { key: 'LCtrl' }, after: 200, typing: 'decides', pause: 0 };
    expect(rule(keymap, f, usual)).toBe('F を軽く押すと F、200 ミリ秒より長く押し続けると 左Ctrl');
    expect(rule(keymap, f, { ...usual, pause: 150 })).toContain('前のキーから 150 ミリ秒以内');
    expect(rule(keymap, f, { ...usual, typing: 'other_hand' })).toContain('反対の手のキー');
    expect(rule(keymap, f, { do: 'once', modifier: 'LShift', within: 0, after: 400 })).toContain('400 ミリ秒より長く');
  });

  it('is unfinished while a blank is empty', () => {
    expect(actionFrom('tap_hold', FORMS.tap_hold.begin('Space'))).toBeNull();
    expect(actionFrom('swap', {})).toBeNull();
    expect(actionFrom('type', { list: { keys: [], inTurn: true } })).toBeNull();
  });
});

describe('names', () => {
  const words = createWords('ja', 'jis');
  const held: Term[] = [{ is: 'layer', layer: 'x', on: true }];
  it('calls a layer by the key that switches it, never by its own name', () => {
    expect(words.phrase(keymap, held)).toBe('Space を押している間');
    expect(words.rule(keymap, { key: 'H', with: [], when: held }, { do: 'keys', keys: ['Left'] })).toBe('Space を押している間、H を押すと ← になる');
    expect(words.rule(keymap, { key: 'Space', with: [], when: [] }, ACTIONS[5] ?? null)).toBe('Space を軽く押すと Space、180 ミリ秒より長く押し続けると 別の割り当て');
  });
  it('knows every other condition', () => {
    const when: Term[] = [{ is: 'layer', layer: 'x', on: false }, { is: 'ime', on: true }, { is: 'language', language: 'ja', on: false }, { is: 'device', device: 'HHKB' }, { is: 'app', apps: ['code*', 'x'], on: true }, { is: 'app', apps: ['y'], on: false }];
    expect(words.phrase(keymap, when)).toBe('Space を押していない間、しかも日本語入力がオンの間、しかも入力の言語が ja 以外の間、しかもキーボードが「HHKB」の間、しかも「code*」か「x」のアプリを使っている間、しかも「y」以外のアプリを使っている間');
  });
  it('prints keys as they are on the keyboard', () => {
    expect(words.key('Quote')).toBe(':');
    expect(createWords('ja', 'us').key('Quote')).toBe("'");
    expect(createWords('ja', 'mac').key('Hanja')).toBe('英数');
    expect(createWords('ja', 'macus').chord(['LMeta', 'C'])).toBe('command + C');
    expect(words.key('Num1')).toBe('1');
    expect(words.key('Numpad1')).toBe('Numpad1');
  });
});
