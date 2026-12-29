import { beforeAll, describe, expect, it } from 'vitest';
import { demoFiles } from '../../src/backend/demo-files.ts';
import { readFile, writeFile } from '../../src/backend/engine.ts';
import { blocksChanged, changesBetween, effective, layerNameFor, ruleAt, sameKeymap, viewOf, viewsOf, withOwnBlock, withRule, emptyKeymap, type Keymap, type Term } from '../../src/model/keymap.ts';
import { keyFromCode, LAYOUTS, neighbour, OUTPUTS, outputsFor, placeOf } from '../../src/model/keys.ts';
import { allKeyNames } from '../../src/backend/engine.ts';
import { engineFromDisk } from './engine.ts';

beforeAll(engineFromDisk);

const held: Term[] = [{ is: 'layer', layer: 'hold_Space', on: true }];
const withLayer = (): Keymap => {
  const space = withRule(emptyKeymap(), { match: '*', when: [], key: 'Space', with: [] }, { do: 'tap_hold', tap: ['Space'], hold: { layer: 'hold_Space' }, after: 200, typing: 'decides', pause: 0 });
  return withRule(space, { match: '*', when: held, key: 'H', with: [] }, { do: 'keys', keys: ['Left'] });
};

describe('the keymap on the screen', () => {
  it('becomes a file that reads back the same', () => {
    const text = demoFiles().get('仕事')?.text ?? '';
    const read = readFile(text);
    if (!read.good) throw new Error('the demo file is wrong');
    const again = readFile(writeFile(read.keymap));
    if (!again.good) throw new Error('what was written is wrong');
    expect(changesBetween(read.keymap, again.keymap)).toEqual([]);
  });

  it('leaves out the rules of a layer that nothing switches on, and the file is good', () => {
    const lost = withRule(withLayer(), { match: '*', when: [], key: 'Space', with: [] }, null);
    expect(ruleAt(lost, { match: '*', when: held, key: 'H', with: [] })).toBeDefined();
    expect(readFile(writeFile(lost)).good).toBe(false);
    expect(readFile(writeFile(effective(lost))).good).toBe(true);
    expect(changesBetween(withLayer(), lost).map((c) => c.key)).toEqual(['Space', 'H']);
  });

  it('knows conditions in any order and property order', () => {
    const [layer, ime] = [{ is: 'layer', layer: 'x', on: true }, { is: 'ime', on: true }] as Term[];
    expect(viewOf([layer as Term, ime as Term])).toBe(viewOf([{ on: true, is: 'ime' }, layer as Term]));
    expect(viewsOf(withLayer(), '*').map(viewOf)).toEqual(['', viewOf(held)]);
  });

  it('gives a layer a name of its own for each key', () => {
    expect(layerNameFor(withLayer(), { key: 'Space', with: [] })).toBe('hold_Space');
    const stolen = withRule(withLayer(), { match: '*', when: [], key: 'F12', with: [] }, { do: 'toggle', layer: 'hold_CapsLock' });
    expect(layerNameFor(stolen, { key: 'CapsLock', with: [] })).toBe('hold_CapsLock_2');
    const chord = { match: '*', when: [], key: 'J', with: ['K'] };
    const both = withRule(withLayer(), chord, { do: 'layer', layer: layerNameFor(withLayer(), chord) });
    expect(layerNameFor(both, { key: 'K', with: ['J'] })).toBe('hold_K_J');
    expect(layerNameFor(both, chord)).toBe('hold_J_K');
    // The same name for J alone would be another set than that of both.
    expect(layerNameFor(withRule(both, { ...chord, key: 'J', with: [] }, { do: 'layer', layer: 'hold_J_K' }), chord)).toBe('hold_J_K_2');
  });

  it('puts a keyboard with its own rules before "all keyboards", which would take it', () => {
    const own = withOwnBlock(withLayer(), 'Travel Keyboard', '*');
    expect(own.keyboards.map((b) => b.match)).toEqual(['Travel Keyboard', '*']);
    expect(readFile(writeFile(own)).good).toBe(true);
    expect(blocksChanged(withLayer(), own)).toEqual({ added: ['Travel Keyboard'], removed: [] });
  });
});

describe('the drawn keys', () => {
  it('are all known to the engine, and so is every key on offer', () => {
    const names = new Set(allKeyNames());
    const used = [...Object.values(LAYOUTS).flat(2).flatMap((c) => c.key ?? []), ...Object.values(OUTPUTS).flat(), ...Object.values(outputsFor('mac')).flat()];
    expect(used.filter((k) => !names.has(k))).toEqual([]);
  });
  it.each(['jis', 'us', 'mac', 'macus'] as const)('make rows of the same width: %s', (layout) => {
    for (const row of LAYOUTS[layout]) expect(row.reduce((w, c) => w + c.width, 0)).toBeCloseTo(15, 5);
  });
  it.each(['jis', 'us', 'mac', 'macus'] as const)('can all be reached with the arrow keys: %s', (layout) => {
    const seen = new Set(['Escape']);
    for (const key of seen) for (const way of ['Left', 'Right', 'Up', 'Down'] as const) seen.add(neighbour(layout, key, way));
    const all = LAYOUTS[layout].flat().flatMap((c) => c.key ?? []);
    expect(all.filter((k) => !seen.has(k))).toEqual([]);
    expect(placeOf(layout, 'Space')?.row).toBe(5);
  });
  it('tell what a browser means by a key', () => {
    expect(keyFromCode('Backquote', 'jis')).toBe('Zenkaku');
    expect(keyFromCode('Backquote', 'us')).toBe('Grave');
    expect(keyFromCode('Backquote', 'macus')).toBe('Grave');
    expect([keyFromCode('Lang2', 'mac'), keyFromCode('KanaMode', 'mac')]).toEqual(['Hanja', 'Hangeul']);
    expect(keyFromCode('Digit7', 'jis')).toBe('Num7');
    expect(keyFromCode('LaunchApp1', 'jis')).toBeNull();
  });
});

describe('the same rules in another order', () => {
  const when = [{ is: 'layer' as const, layer: 'nav', on: true }];
  const other = [{ is: 'ime' as const, on: true }];
  const rule = (terms: Term[], out: string) => ({ key: 'J', with: [], when: terms, line: 0, action: { do: 'keys' as const, keys: [out] } });
  const of = (...rules: ReturnType<typeof rule>[]) => ({ keyboards: [{ match: '*', chord_within: 50, exact_modifiers: false, hands: [], rules }] });

  it('are the same where the engine tries the one for a layer first anyway', () => {
    expect(sameKeymap(of(rule([], 'A'), rule(when, 'B')), of(rule(when, 'B'), rule([], 'A')))).toBe(true);
  });
  it('are not where the first one written wins', () => {
    expect(sameKeymap(of(rule(other, 'A'), rule(when, 'B')), of(rule(when, 'B'), rule(other, 'A')))).toBe(false);
  });
});
