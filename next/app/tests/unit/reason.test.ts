// Two judges that did not write the sentences of this app: the engine's own
// texts (`next/journal`) for the reasons, and the order in which it sent keys.
import { beforeAll, describe, expect, it } from 'vitest';
import { allKeyNames, typeWith, type Typed } from '../../src/backend/engine.ts';
import type { Card } from '../../src/backend/types.ts';
import { Lab } from '../../src/engine/keyrx_web.js';
import { numbered, ruleAt, type Block, type Keymap } from '../../src/model/keymap.ts';
import { startsOf, type Entry } from '../../src/typing/log.ts';
import { isModifier } from '../../src/model/keys.ts';
import { reasonText } from '../../src/ui/Reason.tsx';
import { createWords, type Language, type Words } from '../../src/words/words.ts';
import { engineFromDisk } from './engine.ts';
import { reasonParts } from './journal-text.ts';
import { random } from './random.ts';

beforeAll(engineFromDisk);

const on = [{ is: 'layer' as const, layer: 'md_00', on: true }];
const KEYMAP: Keymap = {
  keyboards: [{ match: '*', rules: [
    { key: 'Space', with: [], when: [], action: { do: 'tap_hold', tap: ['Space'], hold: { layer: 'md_00' }, after: 200, typing: 'decides', pause: 0 }, line: 0 },
    { key: 'H', with: [], when: on, action: { do: 'keys', keys: ['Left'] }, line: 0 },
    { key: 'F12', with: [], when: [], action: { do: 'toggle', layer: 'numbers' }, line: 0 },
    { key: 'U', with: [], when: [{ is: 'layer', layer: 'numbers', on: false }], action: { do: 'type', keys: ['A', 'B'] }, line: 0 },
    { key: 'RShift', with: [], when: [], action: { do: 'once', modifier: 'LShift', within: 500, after: 200 }, line: 0 },
    { key: 'J', with: ['K'], when: [], action: { do: 'keys', keys: ['Escape'] }, line: 0 },
    { key: 'D', with: [], when: [{ is: 'app', apps: ['code*'], on: true }], action: { do: 'keys', keys: ['E'] }, line: 0 },
  ], chord_within: 50, exact_modifiers: false, hands: [] }],
};

type Typing = [number, string, boolean][];

/** Some stop while keys still wait. */
const endOf = (keys: Typing) => (keys.at(-1)?.[0] ?? 0) * 1000 + (keys.length % 2 ? 1000 : 9_000_000);

function play(keymap: Keymap, keys: Typing): Typed {
  const engine = typeWith(keymap, 'k');
  for (const [at, key, press] of keys) engine.key(at * 1000, key, press);
  engine.advance(endOf(keys));
  return engine;
}

const entriesOf = (cards: Card[], keymap: Keymap): Entry[] => {
  const starts = startsOf(cards);
  return cards.map((card, id) => ({ id, card, now: card, keymap, start: starts[id] ?? 0, setting: { profile: 'p', match: '*', split: false, changed: false } }));
};

/** Types and gives all reasons and steps, as the screen would say them. */
function typed(language: Language, keys: Typing): string[] {
  const words = createWords(language, 'jis');
  return entriesOf(play(KEYMAP, keys).cards(), KEYMAP).flatMap((entry) =>
    [entry.card.because, ...entry.card.steps.map((s) => [s.said])].map((said) => reasonText(said, entry, words)));
}

const EVERYTHING: Typing = [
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
});

/** The text of `next/journal`, with keys, layers and rules said as here. */
function journalText(text: string, entry: Entry, words: Words): string {
  const { why } = words.t;
  const lines = numbered(entry.keymap);
  return reasonParts(text, (name) => names.has(name)).map((part) => {
    if ('text' in part) return part.text;
    if ('key' in part) return words.spokenKey(part.key);
    if ('chords' in part) return part.chords.map((keys) => words.chord(keys)).join(why.between);
    if ('here' in part) return why.here(null);
    if ('rule' in part) {
      const at = lines[part.rule - 1];
      const rule = at && ruleAt(entry.keymap, at);
      return at && rule ? words.t.view.quote(words.rule(entry.keymap, at, rule.action)) : '?';
    }
    const set = words.set(entry.keymap, [{ is: 'layer', layer: part.layer, on: true }]);
    if (part.state === 'wasSwitched' || part.state === 'notSwitched') return why.layer(set, part.state === 'wasSwitched');
    const said = { switchedOn: why.said.layer_on, switchedOff: why.said.layer_off, staysOn: words.language === 'ja' ? '{layer}のまま' : '{layer} stays on: something else keeps it on' }[part.state];
    return said.replace('{layer}', why.set(set)).replace(/[。.]$/, '');
    // It has other quotation marks, and a space between two sentences.
  }).join('').replace(/"(.+?)"/g, '“$1”').replaceAll('。 ', '。');
}

let names: Set<string>;
beforeAll(() => { names = new Set(allKeyNames()); });

/** Random typing with every kind of rule, close to every limit. */
function randomTyping(seed: number): Typing {
  const next = random(seed);
  const down = new Set<string>();
  const all = ['Space', 'H', 'F12', 'U', 'RShift', 'J', 'K', 'L', 'D', 'F', 'S', 'A', 'G', 'F11', 'LShift', 'V', 'B', 'N', 'M'];
  // Few keys, so that the same ones meet again and again.
  const keys = Array.from({ length: 4 + Math.floor(next() * 5) }, () => all[Math.floor(next() * all.length)] ?? 'A');
  let at = 1;
  return Array.from({ length: 24 + (seed % 2) }, (): Typing[number] => {
    at += [3, 20, 45, 70, 150, 260, 600][Math.floor(next() * 7)] ?? 0;
    const key = keys[Math.floor(next() * keys.length)] ?? 'A';
    const press = !down.has(key);
    if (press) down.add(key);
    else down.delete(key);
    return [at, key, press];
  });
}

const SEEDS = 2000;

const MIXED: Keymap = { keyboards: [{ ...(KEYMAP.keyboards[0] as Block), rules: [
  ...(KEYMAP.keyboards[0]?.rules ?? []),
  { key: 'F', with: [], when: [], action: { do: 'tap_hold', tap: ['F'], hold: { key: 'LCtrl' }, after: 200, typing: 'other_hand', pause: 120 }, line: 0 },
  { key: 'S', with: [], when: [], action: { do: 'tap_hold', tap: [], hold: { key: 'LShift' }, after: 150, typing: 'ignored', pause: 0 }, line: 0 },
  { key: 'G', with: [], when: [], action: { do: 'tap_hold', tap: [], hold: { layer: 'md_00' }, after: 200, typing: 'other_hand', pause: 120 }, line: 0 },
  { key: 'K', with: ['L'], when: [], action: { do: 'layer', layer: 'md_00' }, line: 0 },
  { key: 'J', with: ['L'], when: [{ is: 'layer', layer: 'numbers', on: true }], action: { do: 'keys', keys: ['F'] }, line: 0 },
  { key: 'F11', with: [], when: [], action: { do: 'layer', layer: 'md_00' }, line: 0 },
  // No time makes these a hold; two of the layer keys can roll over each other.
  { key: 'V', with: [], when: [], action: { do: 'tap_hold', tap: ['LCtrl', 'M'], hold: { layer: 'md_00' }, after: null, typing: 'at_once', pause: 0 }, line: 0 },
  { key: 'B', with: [], when: [], action: { do: 'tap_hold', tap: ['B'], hold: { layer: 'md_00' }, after: null, typing: 'at_once', pause: 0 }, line: 0 },
  { key: 'N', with: [], when: [], action: { do: 'tap_hold', tap: [], hold: { key: 'LAlt' }, after: null, typing: 'decides', pause: 0 }, line: 0 },
  { key: 'M', with: [], when: [], action: { do: 'unshifted', keys: ['Quote'] }, line: 0 },
] }] };

describe('what is made of the decisions of the engine', () => {
  it.each(['ja', 'en'] as Language[])('says the same as the engine in its own words, in %s', (language) => {
    const words = createWords(language, 'jis');
    const seen = new Set<string>();
    for (let seed = 1; seed <= SEEDS; seed += 1) {
      const typing = randomTyping(seed);
      const engine = play(MIXED, typing);
      const raw = Lab.of(JSON.stringify(MIXED), 'k', language === 'ja');
      for (const [at, key, press] of typing) raw.key(at * 1000, key, press);
      raw.advance(endOf(typing));
      const own = JSON.parse(raw.cards()) as { because: string; line: number | null; steps: { at: number; text: string }[] }[];
      raw.free();
      entriesOf(engine.cards(), MIXED).forEach((entry, i) => {
        const here = { because: reasonText(entry.card.because, entry, words), steps: entry.card.steps.map((s) => `${s.at} ${reasonText([s.said], entry, words)}`) };
        const there = { because: journalText(own[i]?.because ?? '', entry, words), steps: own[i]?.steps.map((s) => `${s.at} ${journalText(s.text, entry, words)}`) };
        expect(here, `seed ${seed}, key ${i}: ${typing.map(([at, k, p]) => `${at}${p ? '+' : '-'}${k}`).join(' ')}`).toEqual(there);
        expect(entry.card.rule && entry.card.rule.rule + 1).toBe(own[i]?.line);
        [...entry.card.because, ...entry.card.steps.map((s) => s.said)].forEach((s) => seen.add(s.say));
      });
      engine.free();
    }
    // Another keyboard, one that is unplugged, a key without a name, more than
    // 32 keys at once, another program in front, or too rare: the words of these
    // are compared in `reason-table.test.ts`. And other rules are not of the engine.
    const never = ['never_rules', 'rules_changed', 'hidden', 'unplugged', 'hold_many_never', 'waits_other', 'once_elsewhere', 'alone_elsewhere', 'repeat', 'hold_many', 'alone_many', 'latch_cancelled', 'still_chord', 'alone_taken', 'alone_unfit', 'was_tap_soon', 'was_tap_hand'];
    expect(Object.keys(words.t.why.said).filter((s) => !seen.has(s)).sort()).toEqual(never.sort());
  }, 60_000);

  it('knows the modifiers that were down as the engine sent them', () => {
    let some = 0;
    for (let seed = 1; seed <= SEEDS; seed += 1) {
      const typing = randomTyping(seed);
      const engine = play(MIXED, typing);
      const cards = engine.cards();
      engine.free();
      const sent = sentUnder(typing);
      // Where a card sent one key besides modifiers, the stream has that key with those down.
      for (const card of cards) {
        const keys = card.sent.filter((k) => !isModifier(k));
        if (keys.length !== 1) continue;
        const want = `${keys[0]} ${[...card.under].sort().join()}`;
        const at = sent.indexOf(want);
        expect(at, `seed ${seed}: ${want} not in ${sent.join(' | ')}`).toBeGreaterThanOrEqual(0);
        sent.splice(at, 1);
      }
      some += cards.filter((c) => c.under.length).length;
    }
    expect(some).toBeGreaterThan(500);
  }, 60_000);
});

/** Each key that went out, with the modifiers that were down, as the engine sent them. */
function sentUnder(typing: Typing): string[] {
  const raw = Lab.of(JSON.stringify(MIXED), 'k', false);
  for (const [at, key, press] of typing) raw.key(at * 1000, key, press);
  raw.advance(endOf(typing));
  const stream = JSON.parse(raw.sent()) as [string, boolean][];
  raw.free();
  const down = new Set<string>();
  return stream.flatMap(([key, press]) => {
    if (isModifier(key)) {
      if (press) down.add(key);
      else down.delete(key);
      return [];
    }
    return press ? [`${key} ${[...down].sort().join()}`] : [];
  });
}
