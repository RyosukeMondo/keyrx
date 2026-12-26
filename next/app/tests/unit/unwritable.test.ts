// A change that cannot be written into the file as it is: that is said with
// the reason, the draft stays, and nothing is written.
import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import { draftOf } from '../../src/store/state.ts';
import { createStore } from '../../src/store/store.ts';
import { screenOf } from './spoken.ts';
import { pass, prepare } from './worker.ts';
import { WORLDS, type World } from './world.ts';

vi.mock('../../src/backend/changes.ts', async (original) => ({
  ...(await original<Record<string, unknown>>()),
  write: () => ({ good: false, why: 'not_in_place', message: 'line 4' }),
}));

beforeAll(prepare);
beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

it.each(['demo', 'service'] as const)('nothing is written, the draft stays, and the reason is told: %s', async (name) => {
  const { backend, file } = (WORLDS[name] as (stays: boolean) => World)(true);
  const store = createStore({ backend, prefs: { language: 'ja', theme: 'auto', layout: 'jis' } });
  void store.start();
  await pass(100);
  store.select('A');
  store.kind('swap');
  store.fill('out', { keys: ['Delete'] });
  const [before, draft] = [file('はじめて')?.text, draftOf(store.get())];
  void store.apply();
  await pass(600);
  expect(store.get().failure?.text).toContain('line 4');
  expect(screenOf(store).html).toContain('line 4');
  expect(file('はじめて')?.text).toBe(before);
  expect(draftOf(store.get())).toEqual(draft);
  expect(store.get().status.trialLeft).toBeNull();
});
