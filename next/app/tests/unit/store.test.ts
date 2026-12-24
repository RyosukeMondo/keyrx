import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { createLab, type LabBackend } from '../../src/backend/lab.ts';
import type { Term } from '../../src/model/keymap.ts';
import { actionAt, docOf, draftOf, inUse, pendingIn } from '../../src/store/state.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import type { Clock } from '../../src/typing/session.ts';
import { engineFromDisk, runScript } from './engine.ts';

beforeAll(engineFromDisk);

/** A clock that is moved by hand, so that 155 ms are 155 ms. */
function handClock() {
  let now = 1000;
  let waiting: { at: number; work: () => void }[] = [];
  const clock: Clock = {
    now: () => now,
    after: (ms, work) => {
      const item = { at: now + ms, work };
      waiting.push(item);
      return () => { waiting = waiting.filter((w) => w !== item); };
    },
  };
  const pass = (ms: number) => {
    const until = now + ms;
    for (;;) {
      const next = waiting.filter((w) => w.at <= until).sort((a, b) => a.at - b.at)[0];
      if (!next) break;
      waiting = waiting.filter((w) => w !== next);
      now = next.at;
      next.work();
    }
    now = until;
  };
  return { clock, pass };
}

let store: Store;
let lab: LabBackend;
let pass: (ms: number) => void;
const held: Term[] = [{ is: 'layer', layer: 'hold_Space', on: true }];
const count = () => pendingIn(docOf(store.get())).count;
const hear = (...keys: string[]) => keys.forEach((k) => store.hear(k, []));

beforeEach(async () => {
  const hand = handClock();
  pass = hand.pass;
  lab = createLab({ runScript, trialSeconds: 0.3 });
  store = createStore({ backend: lab, prefs: { language: 'ja', theme: 'auto', layout: 'jis' }, clock: hand.clock });
  await store.start();
});

/** Space: tap = space, hold = its own keys, with H = Left. */
function spaceAndH() {
  hear('Space');
  store.kind('tap_hold');
  store.switchTo();
  hear('H', 'Left');
}

/** Space down, H down, Space up before the limit, H up. */
function roll(ms: number) {
  store.tryKey('Space', true); pass(50);
  store.tryKey('H', true); pass(ms - 50);
  store.tryKey('Space', false); pass(10);
  store.tryKey('H', false); pass(300);
}

describe('choosing with real keys', () => {
  it('takes two keys for "CapsLock is Escape"', () => {
    hear('CapsLock', 'Escape');
    expect(actionAt(store.get(), 'CapsLock')).toEqual({ do: 'keys', keys: ['Escape'] });
    expect(count()).toBe(1);
  });

  it('only looks at a key that has a rule already', () => {
    hear('CapsLock', 'Escape', 'A', 'B', 'CapsLock', 'C');
    expect(actionAt(store.get(), 'CapsLock')).toEqual({ do: 'keys', keys: ['Escape'] });
    expect(store.get().selected).toBe('C');
  });

  it('leaves a key as it is when it is pressed twice', () => {
    hear('CapsLock', 'CapsLock');
    expect(count()).toBe(0);
    expect(store.get().editing?.slot).toBeNull();
  });

  it('makes shortcuts, lists of keys and one-shot modifiers', () => {
    hear('F1');
    store.kind('shortcut');
    store.hear('LCtrl', []);
    store.hear('C', ['LCtrl']);
    expect(actionAt(store.get(), 'F1')).toEqual({ do: 'keys', keys: ['LCtrl', 'C'] });
    hear('F2');
    store.kind('type');
    hear('A', 'A', 'B');
    expect(actionAt(store.get(), 'F2')).toEqual({ do: 'type', keys: ['A', 'A', 'B'] });
    store.unselect();
    hear('F3');
    store.kind('once');
    hear('Q');
    expect(actionAt(store.get(), 'F3')).toBeNull();
    hear('LShift');
    expect(actionAt(store.get(), 'F3')).toEqual({ do: 'once', modifier: 'LShift', within: 0 });
  });

  it('goes on to the keys of a new set, named after its key', () => {
    spaceAndH();
    expect(store.get().when).toEqual(held);
    expect(actionAt(store.get(), 'H')).toEqual({ do: 'keys', keys: ['Left'] });
    expect(store.words().set(draftOf(store.get()), held)).toBe('Space を押している間の割り当て');
  });

  it('keeps what a key gives now as its tap', () => {
    hear('CapsLock', 'Escape');
    store.kind('tap_hold');
    store.fill('hold', { keys: ['LCtrl'] });
    expect(actionAt(store.get(), 'CapsLock')).toMatchObject({ do: 'tap_hold', tap: 'Escape', hold: { key: 'LCtrl' } });
  });
});

describe('changes', () => {
  it('can be undone one by one, and the set comes back with its keys', () => {
    spaceAndH();
    store.look([]);
    store.select('Space');
    store.backToPrinted();
    expect(count()).toBe(0);
    store.undo();
    expect(count()).toBe(2);
    store.undo();
    store.undo();
    expect(count()).toBe(0);
    expect(docOf(store.get())?.past).toHaveLength(0);
  });

  it('never leaves the picture in a set that is gone', () => {
    spaceAndH();
    store.undo();
    store.undo();
    expect(store.get().when).toEqual([]);
  });

  it('are applied by one call and kept', async () => {
    spaceAndH();
    const done = store.apply();
    await vi.waitFor(() => expect(store.get().status.trialLeft).not.toBeNull());
    await store.keep();
    await done;
    expect(count()).toBe(0);
    expect(lab.files.get('はじめて')?.text).toContain('hold_layer = "hold_Space"');
  });

  it('stay on the screen when nobody keeps them', async () => {
    hear('CapsLock', 'Escape');
    await store.apply();
    expect(count()).toBe(1);
    expect(store.get().note?.text).toContain('前の設定に戻しました');
    expect(lab.files.get('はじめて')?.text).not.toContain('Escape');
  });

  it('go back to the start in one step, which can be undone', async () => {
    hear('CapsLock', 'Escape');
    const first = store.apply();
    await vi.waitFor(() => expect(store.get().status.trialLeft).not.toBeNull());
    await store.keep();
    await first;
    const start = store.toStart();
    await vi.waitFor(() => expect(store.get().status.trialLeft).not.toBeNull());
    await store.keep();
    await start;
    expect(lab.files.get('はじめて')?.text).not.toContain('Escape');
    store.undo();
    expect(actionAt(store.get(), 'CapsLock')).toEqual({ do: 'keys', keys: ['Escape'] });
  });

  it('of one profile wait while another is looked at', async () => {
    hear('CapsLock', 'Escape');
    await store.open('仕事');
    expect(inUse(store.get())).toBe(false);
    expect(count()).toBe(0);
    await store.open('はじめて');
    expect(count()).toBe(1);
  });

  it('can be for one keyboard only', () => {
    hear('CapsLock', 'Escape');
    store.ownKeyboard('Travel Keyboard');
    expect(draftOf(store.get()).keyboards.map((b) => b.match)).toEqual(['Travel Keyboard', '*']);
    store.hear('A', []);
    store.hear('B', []);
    expect(draftOf(store.get()).keyboards.map((b) => b.rules.length)).toEqual([2, 1]);
  });
});

describe('trying and why', () => {
  it('uses changes that are not applied yet', () => {
    hear('CapsLock', 'Escape');
    store.tryKey('CapsLock', true);
    store.tryKey('CapsLock', false);
    expect(store.get().entries.map((e) => e.card.sent)).toEqual([['Escape']]);
  });

  it('offers a limit that turns a quick roll into a hold, and keeps what happened', () => {
    spaceAndH();
    roll(155);
    expect(store.get().entries.map((e) => e.card.sent)).toEqual([['Space'], ['H']]);
    const { offer } = store.get();
    expect(offer).toMatchObject({ key: 'Space', held: 155, to: 130, want: 'hold', blocked: false });
    if (offer) store.acceptOffer(offer);
    expect(actionAt(store.get(), 'Space', [])).toMatchObject({ after: 130 });
    expect(store.get().entries.map((e) => e.card.sent)).toEqual([['Space'], ['H']]);
    expect(store.get().entries.map((e) => e.now.sent)).toEqual([[], ['Left']]);
  });

  it('does not offer to break what an offer mended', () => {
    spaceAndH();
    roll(155);
    const first = store.get().offer;
    if (first) store.acceptOffer(first);
    store.tryKey('Space', true); pass(150);
    store.tryKey('Space', false); pass(300);
    expect(store.get().offer).toMatchObject({ want: 'tap', blocked: true });
  });

  it('leads from a reason to its rule', () => {
    spaceAndH();
    roll(300);
    const h = store.get().entries[1];
    const at = h?.rules[h.card.line ?? 0];
    expect(at).toEqual({ match: '*', when: held, key: 'H' });
    store.look([]);
    if (at) store.lookAt(at);
    expect(store.get()).toMatchObject({ selected: 'H', when: held });
  });
});

describe('a script', () => {
  beforeEach(() => store.open('vim'));

  it('is shown like any profile and changed by nothing', () => {
    const before = lab.files.get('vim');
    const draft = draftOf(store.get());
    store.select('CapsLock');
    expect(store.get().editing).toBeNull();
    store.kind('swap');
    store.fill('out', { keys: ['A'] });
    hear('B');
    store.backToPrinted();
    store.undo();
    store.dropChanges();
    store.ownKeyboard('Travel Keyboard');
    expect(draftOf(store.get())).toBe(draft);
    expect(lab.files.get('vim')).toBe(before);
  });

  it('is not emptied by "back to the start"', async () => {
    const before = lab.files.get('vim')?.text;
    await store.toStart();
    expect(draftOf(store.get()).keyboards[0]?.rules).toHaveLength(8);
    expect(lab.files.get('vim')?.text).toBe(before);
  });

  it('is copied to a profile that can be changed, and stays in use', async () => {
    const using = store.apply();
    await vi.waitFor(() => expect(store.get().status.trialLeft).not.toBeNull());
    await store.keep();
    await using;
    await store.copyScript('vim', 'vim-copy');
    expect(store.get()).toMatchObject({ open: 'vim-copy', status: { profile: 'vim' } });
    hear('A', 'B');
    expect(count()).toBe(1);
  });
});
