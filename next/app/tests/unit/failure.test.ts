// What did not work is told in the language of the window, with its reason, and
// only for as long as it matters.
import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import { failureText, refusedWriting } from '../../src/store/failure.ts';
import { createStore } from '../../src/store/store.ts';
import { en } from '../../src/words/en.ts';
import { ja } from '../../src/words/ja.ts';
import { screenOf } from './spoken.ts';
import { pass, prepare } from './worker.ts';
import { WORLDS, type World } from './world.ts';

beforeAll(prepare);
beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

async function service() {
  const world = (WORLDS['service'] as (stays: boolean) => World)(true);
  const store = createStore({ backend: world.backend, prefs: { language: 'ja', theme: 'auto', layout: 'jis' } });
  void store.start();
  await pass(100);
  store.select('A');
  store.kind('swap');
  store.fill('out', { keys: ['Escape'] });
  return { world, store, html: () => screenOf(store).html, at: world.service };
}

const SAID = 'keyrx 本体が答えなかったので';

it('a service that did not answer is told of until it does', async () => {
  const { store, html, at } = await service();
  at?.die();
  void store.apply();
  await pass(100);
  expect(html()).toContain(SAID);
  expect(html()).not.toContain('does not answer');
  expect(html()).toContain('data-notice="offline"');
  at?.live();
  await pass(3000);
  expect(store.get().status.mode).toBe('remapping');
  expect(html()).not.toContain(SAID);
  // Gone again, nobody asked it anything.
  at?.die();
  await pass(100);
  expect(html()).toContain('data-notice="offline"');
  expect(html()).not.toContain(SAID);
});

it('a refusal of the service is told by its kind, in Japanese, with the facts', async () => {
  const { store, html } = await service();
  const { BackendError } = await import('../../src/backend/types.ts');
  vi.spyOn(store.backend, 'apply').mockRejectedValueOnce(new BackendError('it took long', [], 'bad_profile', { kind: 'profile_slow', profile: 'x', limit_ms: 2500 }));
  void store.apply();
  await pass(60);
  expect(html()).toContain('設定「x」は、2.5秒たっても読み終わりませんでした。');
  expect(html()).not.toContain('it took long');
});

it('it does not hide how a trial ended', async () => {
  const { store, html, at } = await service();
  void store.apply();
  await pass(60);
  at?.die();
  void store.keep();
  await pass(100);
  at?.live();
  await pass(3000);
  expect(html()).not.toContain(SAID);
  expect(html()).toContain('class="note"');
});

it('a trial that another program ends is over in this window, too', async () => {
  const { store, html, at } = await service();
  void store.apply();
  await pass(60);
  expect(store.get().trial).not.toBeNull();
  at?.wire.runs('仕事', 'version = 1\n[[keyboard]]\n[keyboard.keys]\nS = "Tab"\n');
  await pass(60);
  expect(store.get().trial).toBeNull();
  expect(html()).not.toContain('class="trial');
});

it('a trial goes on when the next one is refused, and its end is told', async () => {
  const { store } = await service();
  const how = vi.fn();
  const text = 'version = 1\n[[keyboard]]\n[keyboard.keys]\nS = "Tab"\n';
  const { ended } = await store.backend.apply({ name: 'はじめて', form: 'toml' }, text, (await store.backend.load('はじめて') as { text: string }).text);
  void ended.then(how);
  await expect(store.backend.use('nothing like it')).rejects.toThrow();
  await pass(50);
  expect(how).not.toHaveBeenCalled();
  await pass(700);
  expect(how).toHaveBeenCalledWith('time');
});

it('how a trial ended is not told again after the trial of another window', async () => {
  const { store, html, at } = await service();
  void store.apply();
  await pass(700);
  void store.pause();
  await pass(60);
  expect(html()).toContain('時間が来たので、前の設定に戻しました');
  const text = 'version = 1\n[[keyboard]]\n[keyboard.keys]\nS = "Tab"\n';
  at?.wire.tries('はじめて', text);
  await pass(60);
  at?.wire.runs('はじめて', text.replace('Tab', 'End'));
  await pass(60);
  expect(store.get().status.trialLeft).toBeNull();
  expect(html()).not.toContain('時間が来たので');
});

it('anything else is told of until somebody goes on', async () => {
  const { store, html } = await service();
  vi.spyOn(store.backend, 'apply').mockRejectedValueOnce(new Error('the disk is full'));
  void store.apply();
  await pass(60);
  expect(html()).toContain('the disk is full');
  store.select('S');
  expect(html()).toContain('the disk is full');
  store.kind('swap');
  store.fill('out', { keys: ['Tab'] });
  expect(html()).not.toContain('the disk is full');
});

it.each(Object.keys(ja.failed.because))('the reason %s has its words, and those of whoever told it', async (kind) => {
  const { store } = await service();
  const { text } = refusedWriting(store.get(), { good: false, why: 'cannot_say', message: 'line 4' });
  for (const t of [ja, en]) {
    const said = failureText({ kind, text, reason: null, more: [] }, t, () => null);
    expect(said).toContain((t.failed.because as Record<string, string>)[kind]);
    if (kind !== 'no_service') expect(said).toContain('line 4');
  }
});
