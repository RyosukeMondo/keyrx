import { beforeAll, describe, expect, it } from 'vitest';
import { allKeyNames, typeWith } from '../../src/backend/engine.ts';
import type { Keymap } from '../../src/model/keymap.ts';
import { rulesByNumber, startsOf } from '../../src/typing/log.ts';
import { reasonText } from '../../src/ui/Reason.tsx';
import { reasonParts } from '../../src/words/reason.ts';
import { createWords, type Language } from '../../src/words/words.ts';
import { engineFromDisk } from './engine.ts';

beforeAll(engineFromDisk);

const on = [{ is: 'layer' as const, layer: 'md_00', on: true }];
const KEYMAP: Keymap = {
  keyboards: [{ match: '*', rules: [
    { key: 'Space', with: [], when: [], action: { do: 'tap_hold', tap: 'Space', hold: { layer: 'md_00' }, after: 200, typing: 'decides', pause: 0 }, line: 0 },
    { key: 'H', with: [], when: on, action: { do: 'keys', keys: ['Left'] }, line: 0 },
    { key: 'F12', with: [], when: [], action: { do: 'toggle', layer: 'numbers' }, line: 0 },
    { key: 'U', with: [], when: [{ is: 'layer', layer: 'numbers', on: false }], action: { do: 'type', keys: ['A', 'B'] }, line: 0 },
    { key: 'RShift', with: [], when: [], action: { do: 'once', modifier: 'LShift', within: 500, after: 200 }, line: 0 },
    { key: 'J', with: ['K'], when: [], action: { do: 'keys', keys: ['Escape'] }, line: 0 },
    { key: 'D', with: [], when: [{ is: 'app', apps: ['code*'], on: true }], action: { do: 'keys', keys: ['E'] }, line: 0 },
  ], chord_within: 50, hands: [] }],
};

/** Types and gives all reasons and steps, as the screen would say them. */
function typed(language: Language, keys: [number, string, boolean][]): string[] {
  const words = createWords(language, 'jis');
  const engine = typeWith(KEYMAP, 'k', language);
  for (const [at, key, press] of keys) engine.key(at * 1000, key, press);
  engine.advance(9_000_000);
  const cards = engine.cards();
  const starts = startsOf(cards);
  return cards.flatMap((card, id) => {
    const entry = { id, card, now: card, keymap: KEYMAP, rules: rulesByNumber(KEYMAP), start: starts[id] ?? 0, setting: { profile: 'p', match: '*', split: false, changed: false } };
    return [card.because, ...card.steps.map((s) => s.text)].map((text) => reasonText(text, entry, words));
  });
}

const EVERYTHING: [number, string, boolean][] = [
  [0, 'Space', true], [50, 'H', true], [150, 'Space', false], [160, 'H', false],
  [1000, 'Space', true], [1300, 'H', true], [1350, 'H', false], [1400, 'Space', false],
  [2000, 'F12', true], [2050, 'F12', false], [2100, 'U', true], [2150, 'U', false], [2200, 'F12', true], [2250, 'F12', false], [2300, 'U', true], [2350, 'U', false],
  [3000, 'RShift', true], [3050, 'RShift', false], [3100, 'A', true], [3150, 'A', false], [3200, 'RShift', true], [3250, 'RShift', false],
  [4000, 'J', true], [4020, 'K', true], [4100, 'K', false], [4110, 'J', false], [5000, 'J', true], [5020, 'J', false], [6000, 'D', true], [6020, 'D', false],
];

describe('reasons of the engine in the words of the screen', () => {
  it('names the key to hold and the rule, not the layer', () => {
    const said = typed('ja', EVERYTHING);
    expect(said).toContain('そのまま送りました。使わなかったルール: 「Space を押している間、H を押すと ← になる」 — 「Space を押している間の割り当て」に切り替わっていなかったため。押した時に Space も押されていましたが、早く離されたので、割り当ては切り替わりませんでした。');
    expect(said).toContain('「Space を押している間の割り当て」に切り替わった。');
  });

  it.each(['ja', 'en'] as Language[])('leaves no name or number of a layer, rule or line in %s', (language) => {
    const said = typed(language, EVERYTHING);
    expect(said.length).toBeGreaterThan(40);
    for (const text of said) {
      expect(text).not.toMatch(/md_00|numbers|レイヤー|規則|行目|\[|\blayer\b|\bline \d/i);
      expect(text).not.toMatch(/\bLeft\b|LShift|undefined/);
    }
  });

  it('gives a chord as the rule of both its keys', () => {
    const said = typed('ja', EVERYTHING);
    expect(said).toContain('J との同時押し。働いたルール: 「J + K を一緒に押すと Esc になる」。');
    expect(said).toContain('ルールどおり: 「J + K を一緒に押すと Esc になる」。');
    expect(typed('en', EVERYTHING)).toContain('Part of a chord with J, which did the work: “Pressing J + K together gives Esc”.');
  });

  it('keeps every other word of the engine', () => {
    const names = new Set(allKeyNames());
    const text = '軽く押した扱い: 155 ミリ秒で離しました。あと 45 ミリ秒長ければ「押し続けた」扱いでした（境目は 200 ミリ秒）。';
    expect(reasonParts(text, (n) => names.has(n))).toEqual([{ text }]);
  });
});
