// Rules for keys pressed together: made, changed and taken away in the window,
// with what the file says then, and the advice about their time.
import { beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { readFile, writeFile } from '../../src/backend/engine.ts';
import { createLab, type LabBackend } from '../../src/backend/lab.ts';
import { sameBlock, type Block, emptyKeymap, MOST_TOGETHER, ruleAt, withRule, withWithin, type Action } from '../../src/model/keymap.ts';
import { pendingOf } from '../../src/store/pending.ts';
import { draftOf } from '../../src/store/state.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { handClock } from './clock.ts';
import { engineFromDisk, runScript } from './engine.ts';
import { screenOf } from './spoken.ts';

beforeAll(engineFromDisk);

let lab: LabBackend;
let store: Store;
let pass: (ms: number) => void;

beforeEach(async () => {
  const hand = handClock();
  pass = hand.pass;
  lab = createLab({ runScript });
  store = createStore({ backend: lab, prefs: { language: 'ja', theme: 'auto', layout: 'jis' }, clock: hand.clock });
  await store.start();
});

const now = () => store.get();
const html = () => screenOf(store).html;
const at = (...[key = '', ...others]: string[]) => ({ match: '*', when: [], key, with: others });
const does = (...keys: string[]) => ruleAt(draftOf(now()), at(...keys))?.action;
const within = () => draftOf(now()).keyboards[0]?.chord_within;
const file = () => writeFile(draftOf(now()));

/** With real keys: J, "together", K, and what comes of it. */
function make(first: string, second: string, out: string) {
  store.hear(first, []);
  store.gather(true);
  store.hear(second, []);
  store.gathered();
  store.hear(out, []);
}

/** `[key, wait]`: down after so many milliseconds; all up in the end. */
function press(...keys: [string, number][]) {
  for (const [key, wait] of keys) { pass(wait); store.tryKey(key, true); }
  pass(20);
  for (const [key] of keys) store.tryKey(key, false);
  pass(600);
}
const letter = (key: string) => { store.tryKey(key, true); pass(20); store.tryKey(key, false); pass(80); };
const sent = () => now().entries.flatMap((e) => e.now.sent);

describe('a rule for keys pressed together', () => {
  it('is made with real keys, and the file is good', () => {
    make('J', 'K', 'Escape');
    expect(does('K', 'J')).toEqual({ do: 'keys', keys: ['Escape'] });
    expect([does('J'), does('K')]).toEqual([undefined, undefined]);
    expect(file()).toContain('"J+K" = "Escape"');
    expect(readFile(file()).good).toBe(true);
    press(['J', 0], ['K', 20]);
    expect(sent()).toEqual(['Escape']);
  });

  it('begins from the list, with a modifier that is held, and no key twice', () => {
    store.gather(true);
    expect(html()).toMatch(/<button[^>]*data-gathered="true"[^>]*disabled/);
    store.hear('J', ['LShift']);
    store.hear('J', []);
    expect(now().gathering).toEqual(['LShift', 'J']);
    store.gathered();
    expect(now()).toMatchObject({ selected: 'LShift', mates: ['J'], gathering: null, editing: { kind: 'swap', slot: 'out' } });
  });

  it('gets other keys in one step, and what it does stays', () => {
    make('J', 'K', 'Escape');
    store.gather(true);
    store.pick('K');
    store.pick('L');
    store.gathered();
    expect([does('J', 'K'), does('J', 'L')]).toEqual([undefined, { do: 'keys', keys: ['Escape'] }]);
    expect(now().mates).toEqual(['L']);
    void store.undo();
    expect([does('J', 'K'), does('J', 'L')]).toEqual([{ do: 'keys', keys: ['Escape'] }, undefined]);
    // The panel does not go on about a rule that is no more.
    expect(now()).toMatchObject({ selected: 'J', mates: [], editing: { slot: null } });
  });

  it('never takes the place of another: that one is opened', () => {
    make('J', 'K', 'Escape');
    make('J', 'L', 'Tab');
    store.gather(true);
    store.pick('L');
    store.pick('K');
    expect(html()).toContain('J + K には、もうルールがあります');
    store.gathered();
    expect([does('J', 'K'), does('J', 'L')]).toEqual([{ do: 'keys', keys: ['Escape'] }, { do: 'keys', keys: ['Tab'] }]);
    expect(now().mates).toEqual(['K']);
  });

  it('can switch to a set of its own, and is taken away without its first key', () => {
    make('J', 'Q', 'Escape');
    store.hear('J', []);
    store.kind('swap');
    store.fill('out', { keys: ['B'] });
    store.lookAt(at('J', 'Q'));
    store.kind('layer');
    store.switchTo();
    expect(does('J', 'Q')).toEqual({ do: 'layer', layer: 'hold_J_Q' });
    store.hear('H', []);
    store.hear('Left', []);
    expect(readFile(file()).good).toBe(true);
    store.lookAt(at('J', 'Q'));
    store.backToPrinted();
    expect([does('J', 'Q'), does('J')]).toEqual([undefined, { do: 'keys', keys: ['B'] }]);
    expect(now()).toMatchObject({ selected: 'J', mates: [], editing: { values: { out: { keys: ['B'] } } } });
  });

  it('has as many keys as the lead says, and the file takes no more', () => {
    const letters = [...'ABCDEFGHIJK'];
    store.gather(true);
    letters.forEach((key) => store.pick(key));
    expect(now().gathering).toHaveLength(MOST_TOGETHER);
    expect(html()).toContain(`2個から ${MOST_TOGETHER}個まで`);
    const good = (n: number) => readFile(writeFile(withRule(emptyKeymap(), at(...letters.slice(0, n)), { do: 'keys', keys: ['Tab'] }))).good;
    expect([good(MOST_TOGETHER), good(MOST_TOGETHER + 1)]).toEqual([true, false]);
  });

  it('cannot tell a tap from a hold, nor be for the next key: the file would be wrong', () => {
    make('J', 'K', 'Escape');
    const text = html();
    expect(text).toContain('1つのキーだけのルールで使えます');
    expect(text).not.toMatch(/data-kind="(tap_hold|once)"/);
    const good = (action: Action) => readFile(writeFile(withRule(emptyKeymap(), at('J', 'K'), action))).good;
    expect(good({ do: 'tap_hold', tap: ['A'], hold: { key: 'LCtrl' }, after: 200, typing: 'decides', pause: 0 })).toBe(false);
    expect(good({ do: 'once', modifier: 'LShift', within: 0, after: 200 })).toBe(false);
    expect(good({ do: 'type', keys: ['A', 'B'] })).toBe(true);
  });
});

describe('the time for all keys', () => {
  it('is a change like any other: counted, shown, applied and taken back', () => {
    make('J', 'K', 'Escape');
    expect(pendingOf(now()).count).toBe(1);
    store.within('*', 90);
    // The same once more is no step to go back.
    store.within('*', 90);
    expect(pendingOf(now())).toMatchObject({ count: 2, within: [{ match: '*', was: 50, now: 90 }] });
    store.list(true);
    expect(html()).toMatch(/data-within="90".*90 ミリ秒<small>← 50 ミリ秒/s);
    expect(file()).toContain('chord_within = 90');
    // The panel still says what it was about.
    expect(now().mates).toEqual(['K']);
    void store.undo();
    expect(within()).toBe(50);
  });

  it('makes two keyboards differ only where there are such rules', () => {
    const block = (key: string[], ms: number) => ({ ...withRule(emptyKeymap(), at(...key), { do: 'keys', keys: ['Escape'] }).keyboards[0], chord_within: ms }) as Block;
    expect(sameBlock(block(['J', 'K'], 50), block(['J', 'K'], 80))).toBe(false);
    expect(sameBlock(block(['J'], 50), block(['J'], 80))).toBe(true);
  });

  it('is never none where there are such rules', () => {
    const none = withWithin(emptyKeymap(), '*', 0);
    const made = withRule(none, at('J', 'K'), { do: 'keys', keys: ['Escape'] });
    expect(made.keyboards[0]?.chord_within).toBe(50);
    expect(readFile(writeFile(made)).good).toBe(true);
  });
});

describe('advice', () => {
  beforeEach(() => make('J', 'K', 'Escape'));

  it('a key too late: a longer time, and what it costs', () => {
    press(['J', 0], ['K', 64]);
    expect(sent()).toEqual(['J', 'K']);
    expect(now().offer).toMatchObject({ want: 'together', gap: 64, within: 50, to: 80, effect: { was: ['J', 'K'], then: ['Escape'] }, others: [] });
    expect(html()).toContain('最大 80 ミリ秒待ってから届きます');
    store.within('*', 80);
    expect(sent()).toEqual(['Escape']);
    expect(now().offer).toBeNull();
  });

  it('two letters of a text that became one: a shorter time, unless other tries need it', () => {
    letter('A');
    press(['J', 0], ['K', 45]);
    expect(sent()).toEqual(['A', 'Escape']);
    expect(now().offer).toMatchObject({ want: 'apart', gap: 45, to: 40, effect: { then: ['J', 'K'] }, others: [] });
    store.forget();
    press(['J', 1000], ['K', 48]);
    letter('A');
    press(['J', 0], ['K', 45]);
    expect(now().offer).toMatchObject({ want: 'apart', others: [{ was: ['Escape'], then: ['J', 'K'] }] });
    expect(html()).toContain('それでも、押し終えるまでの時間を 40 ミリ秒にする');
  });

  it('nothing after keys that did what they should', () => {
    press(['J', 0], ['K', 45]);
    expect([sent(), now().offer]).toEqual([['Escape'], null]);
    store.forget();
    // In text, one letter after the other; and quickly together.
    letter('A');
    press(['J', 0], ['K', 64]);
    expect([sent(), now().offer]).toEqual([['A', 'J', 'K'], null]);
    store.forget();
    letter('A');
    press(['J', 0], ['K', 10]);
    expect([sent(), now().offer]).toEqual([['A', 'Escape'], null]);
  });

  it('nothing if they were quicker than half the time, though a shorter one would part them', () => {
    store.within('*', 80);
    letter('A');
    press(['J', 0], ['K', 30]);
    expect([sent(), now().offer]).toEqual([['A', 'Escape'], null]);
  });

  it('nothing if another time would not bring them together either', () => {
    store.hear('Q', []);
    store.gather(true);
    store.hear('W', []);
    store.hear('E', []);
    store.gathered();
    store.hear('Delete', []);
    press(['Q', 0], ['W', 64], ['E', 130]);
    expect([sent(), now().offer]).toEqual([['Q', 'W', 'E'], null]);
  });

  it('nothing for keys that nobody presses at once', () => {
    press(['J', 0], ['K', 240]);
    expect(now().offer).toBeNull();
  });
});
