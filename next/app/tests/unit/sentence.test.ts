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
  { do: 'tap_hold', tap: 'Space', hold: { layer: 'x' }, after: 180, typing: 'decides' },
  { do: 'tap_hold', tap: null, hold: { key: 'LCtrl' }, after: 250, typing: 'ignored' },
  { do: 'once', modifier: 'LShift', within: 0 },
  { do: 'once', modifier: 'RAlt', within: 900 },
];
const keymap: Keymap = { keyboards: [{ match: '*', rules: [{ key: 'Space', when: [], action: ACTIONS[5] as Action, line: 1 }] }] };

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
    const shown = linesFor(t, 'Space', kindOf(action), valuesOf(action)).flat();
    const blanks = Object.fromEntries(shown.flatMap((p) => ('slot' in p && p.slot !== 'key' ? [[p.slot, p.value ?? undefined]] : [])));
    expect(actionFrom(kindOf(action), blanks)).toEqual(action);
  });

  it.each(['ja', 'en'] as Language[])('says something different for each in %s, with every blank filled', (language) => {
    const words = createWords(language, 'jis');
    const said = ACTIONS.map((a) => words.text(keymap, sentence(words.t, 'F', a), 'F'));
    expect(new Set(said).size).toBe(said.length);
    for (const text of said) {
      expect(text).not.toMatch(/[{}]|undefined/);
      expect(text).not.toContain(words.t.blank === '?' ? ' ? ' : words.t.blank);
    }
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
    expect(words.rule(keymap, { key: 'H', when: held }, { do: 'keys', keys: ['Left'] })).toBe('Space を押している間、H を押すと ← になる');
    expect(words.rule(keymap, { key: 'Space', when: [] }, ACTIONS[5] ?? null)).toBe('Space を軽く押すと Space、180 ミリ秒より長く押し続けると 別の割り当て');
  });
  it('knows every other condition', () => {
    const when: Term[] = [{ is: 'layer', layer: 'x', on: false }, { is: 'ime', on: true }, { is: 'language', language: 'ja', on: false }, { is: 'device', device: 'HHKB' }];
    expect(words.phrase(keymap, when)).toBe('Space を押していない間、しかも日本語入力がオンの間、しかも入力の言語が ja 以外の間、しかもキーボードが「HHKB」の間');
  });
  it('prints keys as they are on the keyboard', () => {
    expect(words.key('Quote')).toBe(':');
    expect(createWords('ja', 'us').key('Quote')).toBe("'");
    expect(words.key('Num1')).toBe('1');
    expect(words.key('Numpad1')).toBe('Numpad1');
  });
});
