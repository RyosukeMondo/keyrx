// What a row says about the other keys that were down with it.
import { beforeAll, beforeEach, describe, expect, it } from 'vitest';
import { createLab } from '../../src/backend/lab.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { modifiersWith } from '../../src/typing/together.ts';
import { handClock } from './clock.ts';
import { engineFromDisk, runScript } from './engine.ts';

beforeAll(engineFromDisk);

let store: Store;
let pass: (ms: number) => void;
/** `+J 120 +K`: J down, 120 ms, K down. */
const play = (text: string) => text.split(' ').forEach((step) => {
  if (/^\d/.test(step)) pass(Number(step));
  else store.tryKey(step.slice(1), step.startsWith('+'));
});
const late = () => store.get().entries.flatMap(({ card }) => card.because.flatMap(({ say, with: { late: last, first, after, short } }) =>
  (say === 'too_late' ? [`${card.key}: ${JSON.stringify([last, first, after, short])}`] : [])));
const under = () => {
  const { entries } = store.get();
  return entries.map((e) => [...modifiersWith(e), '>', ...e.card.sent].join(' '));
};

beforeEach(async () => {
  const hand = handClock();
  pass = hand.pass;
  store = createStore({ backend: createLab({ runScript }), prefs: { language: 'ja', theme: 'auto', layout: 'jis' }, clock: hand.clock });
  await store.start();
  await store.open('同時押し');
});

describe('a chord that came too late', () => {
  it('is known to both of its keys, with the time', () => {
    play('+J 120 +K 60 -J 60 -K 300');
    const said = JSON.stringify([{ key: 'K' }, { key: 'J' }, { ms: 120_000 }, { ms: 60_000 }]);
    expect(late()).toEqual([`J: ${said}`, `K: ${said}`]);
  });

  it.each([
    ['in time', '+J 50 +K 60 -J 10 -K 300'],
    ['one after the other', '+J 100 -J 20 +K 40 -K 300'],
    ['far apart', '+J 700 +K 60 -J 10 -K 300'],
    ['broken by another key', '+J 20 +L 20 +K 60 -J 10 -K 10 -L 300'],
    ['no chord', '+J 120 +L 60 -J 10 -L 300'],
  ])('is not claimed: %s', (_, keys) => {
    play(keys);
    expect(late()).toEqual([]);
  });
});

describe('a held modifier', () => {
  it('goes with the keys pressed under it, from a rule or as printed', async () => {
    await store.open('はじめて');
    store.hear('CapsLock', []);
    store.hear('LCtrl', []);
    play('+CapsLock 60 +C 40 -C 40 -CapsLock 40 +C 40 -C 40 +LShift 40 +A 40 -A 40 -LShift 300');
    expect(under()).toEqual(['> LCtrl', 'LCtrl > C', '> C', '> LShift', 'LShift > A']);
  });

  it('goes with nothing when the key was only tapped', () => {
    play('+F 60 +S 20 -F 20 -S 300');
    expect(under()).toEqual(['> F', '> S']);
  });

  it('counts for the one key after a one-shot', () => {
    play('+RShift 40 -RShift 60 +S 30 -S 60 +S 30 -S 300');
    expect(under().slice(1)).toEqual(['LShift > S', '> S']);
  });
});
