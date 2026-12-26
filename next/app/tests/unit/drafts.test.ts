// What somebody changed is gone only when they say so, and advice is there for
// everything that was typed: also for what was recorded, and for a script.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { createLab, type LabBackend } from '../../src/backend/lab.ts';
import { actionAt, docOf, idleOf } from '../../src/store/state.ts';
import { keyOffer } from '../../src/store/offers.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import type { TapHold } from '../../src/typing/advice.ts';
import { handClock } from './clock.ts';
import { engineFromDisk, runScript } from './engine.ts';
import { screenOf } from './spoken.ts';

beforeAll(engineFromDisk);
beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

let lab: LabBackend;
let store: Store;
let pass: (ms: number) => void;
const window = { held: [] as boolean[], ask: () => {}, left: 0 };
const now = () => store.get();
const wait = (ms = 20) => vi.advanceTimersByTimeAsync(ms);
const html = () => screenOf(store).html;

beforeEach(async () => {
  const hand = handClock();
  pass = hand.pass;
  lab = createLab({ runScript, confirm: { hold: 30, wait: 2000 } });
  Object.assign(window, { held: [], left: 0 });
  const closing = {
    hold: (on: boolean) => { window.held.push(on); return Promise.resolve(); },
    onAsked: (tell: () => void) => { window.ask = tell; return () => {}; },
    leave: () => { window.left += 1; return Promise.resolve(); },
  };
  store = createStore({ backend: lab, prefs: { language: 'ja', theme: 'auto', layout: 'jis' }, clock: hand.clock, closing });
  void store.start();
  await wait();
});

const escape = () => { store.select('CapsLock'); store.kind('swap'); store.fill('out', { keys: ['Escape'] }); };
const caps = () => actionAt(now(), 'CapsLock', []);
const ESCAPE = { do: 'keys', keys: ['Escape'] };

/** Space held, then H: left. */
const layer = () => {
  store.select('Space');
  store.kind('tap_hold');
  store.switchTo();
  store.hear('H', []);
  store.hear('Left', []);
  store.look([]);
};
const spaceBack = () => { store.select('Space'); store.backToPrinted(); };
const list = () => html().split('id="changes"')[1] ?? '';

describe('a rule that no key leads to', () => {
  it('is listed, and the window does not close without a question', async () => {
    layer();
    spaceBack();
    await wait();
    // Nothing else is changed: before, the button said so and could not be pressed.
    expect(html()).toContain('使えないルール 1個');
    store.list(true);
    expect(list()).toContain('data-idle');
    expect(list()).toContain('ここに入るキーがないので働かず、反映もされません');
    expect(window.held.at(-1)).toBe(true);
    window.ask();
    expect(window.left).toBe(0);
    const [at] = idleOf(docOf(now()));
    if (!at) throw new Error('no such rule');
    store.revert({ ...at, was: null, now: null });
    await wait();
    expect(html()).toContain('変更はありません');
    expect(window.held.at(-1)).toBe(false);
  });

  it('is no picture of what the keyboard does', () => {
    layer();
    spaceBack();
    expect(html()).toContain('data-running="same"');
    store.look([{ is: 'layer', layer: 'hold_Space', on: true }]);
    expect(html()).toContain('data-running="idle"');
    expect(html()).toContain('この割り当てに入るキーがないので、ここのルールは働きません');
  });

  it('goes with its key when that was listed, applied and kept, and comes back by undo', async () => {
    layer();
    void store.apply();
    await wait();
    await store.keep();
    await wait();
    spaceBack();
    expect(html()).toContain('未反映の変更 2件');
    void store.apply();
    await wait();
    if (now().status.trialLeft !== null) await store.keep();
    await wait();
    expect(html()).toContain('変更はありません');
    expect(html()).not.toContain('どのキーでも入らない割り当て');
    expect(window.held.at(-1)).toBe(false);
    await store.undo();
    await wait();
    expect(actionAt(now(), 'H', [{ is: 'layer', layer: 'hold_Space', on: true }])).toEqual({ do: 'keys', keys: ['Left'] });
  });
});

describe('a change that is not applied', () => {
  it('waits while the file has mistakes, and is there with its way back when they are mended', async () => {
    const [name, text] = [now().open ?? '', lab.files.get(now().open ?? '')?.text ?? ''];
    escape();
    lab.editOutside(name, 'version = 1\n[[keyboard]]\n[keyboard.keys]\nS = "Nothing"\n');
    await wait();
    expect(html()).toContain('この画面で変えて、まだ反映していない所 1件は、残っています');
    lab.editOutside(name, text);
    await wait();
    expect(caps()).toEqual(ESCAPE);
    await store.undo();
    expect(caps()).toBeNull();
  });

  it('holds the window of the program, until it is applied and kept', async () => {
    expect(window.held.at(-1)).toBe(false);
    escape();
    await wait();
    expect(window.held.at(-1)).toBe(true);
    void store.apply();
    await wait();
    expect([now().status.trialLeft !== null, window.held.at(-1)]).toEqual([true, true]);
    await store.keep();
    await wait();
    expect(window.held.at(-1)).toBe(false);
  });

  it('who closes the window is asked, and nothing closes before the answer', async () => {
    escape();
    window.ask();
    expect(html()).toContain('この画面を閉じると、設定「はじめて」の変更はなくなります。');
    expect(window.left).toBe(0);
    await store.leave();
    expect(window.left).toBe(1);
  });
});

/** Tap: a space; hold: H is Left. */
function spaceLayer() {
  store.select('Space');
  store.kind('tap_hold');
  store.fill('tap', { keys: ['Space'] });
  store.switchTo();
  store.look([]);
}

const both = async () => { for (const press of [true, false]) { lab.typed('Enter', press); lab.typed('Space', press); await wait(60); } };
async function record() {
  store.dialog('record');
  void store.record(true);
  await wait();
  await both();
}
/** Space with H in it, on the desk. */
async function rollOnDesk(ms: number) {
  await wait(1000);
  lab.typed('Space', true); await wait(50);
  lab.typed('KeyH', true); await wait(ms - 50);
  lab.typed('Space', false); await wait(10);
  lab.typed('KeyH', false); await wait(600);
}

describe('advice', () => {
  beforeEach(async () => {
    spaceLayer();
    void store.apply();
    await wait();
    await store.keep();
    await record();
  });

  it('is there for what was recorded, and changes the rule it was typed with', async () => {
    await rollOnDesk(155);
    const offer = keyOffer(now().recordedOffer);
    expect(offer).toMatchObject({ key: 'Space', want: 'hold', held: 155 });
    expect(html()).toContain('data-offer');
    const way = offer?.ways.find(({ set }) => set.is === 'after');
    if (!offer || !way) throw new Error('nothing offered');
    store.acceptOffer(offer, way.set);
    expect(actionAt(now(), 'Space', [])).toMatchObject({ after: way.set.is === 'after' ? way.set.ms : 0 });
    // The rule is another one now: what was typed says nothing about it.
    expect(now().recordedOffer).toBeNull();
  });

  it('is not there for a picture with other rules than those', async () => {
    // Even with the same rule: it is not the one that was typed with.
    lab.editOutside('仕事', lab.files.get('はじめて')?.text ?? '');
    await store.open('仕事');
    await rollOnDesk(155);
    expect(actionAt(now(), 'Space', [])).toMatchObject({ do: 'tap_hold' });
    expect(now().recorded).toHaveLength(2);
    expect(now().recordedOffer).toBeNull();
  });

  it('is about what was typed since the rules changed, and the rest is still there', async () => {
    await rollOnDesk(155);
    expect(now().recordedOffer).not.toBeNull();
    const { recorded } = now();
    escape();
    void store.apply();
    await wait();
    expect(now().recorded.map((e) => e.card.key)).toEqual(['Space', 'H']);
    expect(now().recorded[0]?.keymap).toEqual(recorded[0]?.keymap);
    expect(html()).not.toContain('ここでルールが変わりました');
    await rollOnDesk(300);
    const at = now().recorded.map((e) => e.card.pressed);
    expect(at).toEqual([...at].sort((a, b) => a - b));
    expect(at).toHaveLength(4);
    expect(html()).toContain('ここでルールが変わりました。ここから「はじめて」のルールで判定');
    // Back to those from before: a third part, and nothing is gone.
    await store.back();
    await rollOnDesk(155);
    expect(now().recorded).toHaveLength(6);
    expect(html().split('ここでルールが変わりました')).toHaveLength(3);
    expect(now().recorded.map((e) => e.card.kind).filter((k) => k !== 'unchanged' && k !== 'rule')).toHaveLength(3);
  });

  it('a key that was down when the rules changed: it says so, and waits for nothing', async () => {
    lab.typed('Space', true);
    await wait(50);
    escape();
    void store.apply();
    await wait();
    expect(html()).toContain('（決まらなかった）');
    expect(html()).toContain('決まらないまま、ルールが変わりました。');
    expect(html()).toContain('ルールが変わるまで');
    expect(html()).not.toContain('判定中');
    lab.typed('Space', false);
  });

  it('after eight changes the oldest keys go, as in the service', async () => {
    for (let i = 0; i < 10; i += 1) {
      await rollOnDesk(155);
      store.select('CapsLock');
      store.kind('swap');
      store.fill('out', { keys: [i % 2 ? 'Escape' : 'Tab'] });
      void store.apply();
      await wait();
      void store.keep();
      await wait();
    }
    expect(now().recorded).toHaveLength(16);
  });
});

/** Another key, and Space 60 ms after it, with H in it. */
function inText(ms: number) {
  store.tryKey('G', true); pass(40); store.tryKey('G', false); pass(60);
  store.tryKey('Space', true); pass(50); store.tryKey('H', true); pass(20); store.tryKey('H', false); pass(ms - 70); store.tryKey('Space', false);
  pass(600);
}

it('a pause that was accepted has a way back: a hold on purpose offers a shorter one, and none', () => {
  spaceLayer();
  store.select('Space');
  store.fill('pause', { ms: 150 });
  inText(400);
  const offer = keyOffer(now().offer);
  expect(offer).toMatchObject({ key: 'Space', want: 'hold', ways: [{ set: { is: 'pause' } }, { set: { is: 'pause' } }] });
  const none = offer?.ways.find(({ set }) => set.is === 'pause' && set.ms === 0);
  if (!offer || !none) throw new Error('no way back');
  expect(html()).toContain('文章の途中でも同じように決める');
  store.acceptOffer(offer, none.set);
  expect((actionAt(now(), 'Space', []) as TapHold).pause).toBe(0);
});

it('a script: what would help, and the line to change, but no button that cannot work', async () => {
  await store.open('vim');
  await wait();
  store.tryKey('Space', true); pass(50); store.tryKey('H', true); pass(105); store.tryKey('Space', false); pass(10); store.tryKey('H', false); pass(600);
  const offer = html().split('class="offer"')[1] ?? '';
  expect(offer).toContain('data-way');
  expect(offer).not.toContain('data-offer');
  expect(offer).toMatch(/この設定はスクリプトが作っている.*\d+行目/s);
});
