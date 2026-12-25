// Rules for one application: known, not known with the reason, or not in use.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { createStore } from '../../src/store/store.ts';
import { screenOf } from './spoken.ts';
import { pass, prepare } from './worker.ts';
import { WORLDS, type World } from './world.ts';

beforeAll(prepare);
beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const TEXT = `version = 1
[[keyboard]]
[keyboard.keys]
A = "B"
[[keyboard.when]]
app = ["code*"]
[keyboard.when.keys]
S = "Escape"
[[keyboard.when]]
app = "!chromium"
[keyboard.when.keys]
CapsLock = "Delete"
`;

async function windowOn(world: 'demo' | 'service', front: string | null, language: 'ja' | 'en' = 'ja', text = TEXT) {
  const made = (WORLDS[world] as (stays: boolean) => World)(true);
  if (made.service) {
    made.service.wire.front = front;
    made.service.wire.runs('はじめて', text);
  } else made.editOutside('はじめて', text);
  await pass(50);
  const store = createStore({ backend: made.backend, prefs: { language, theme: 'auto', layout: 'jis' } });
  void store.start();
  await pass(100);
  store.look([{ is: 'app', apps: ['code*'], on: true }]);
  return { store, made, note: () => /data-app-note="(\w+)">(.*?)<\/p>/s.exec(screenOf(store).html) };
}

describe('rules for one application', () => {
  it('known: no word of a doubt', async () => {
    const { note } = await windowOn('service', null);
    expect(note()?.[1]).toBe('known');
    expect(note()?.[2]).not.toContain('働きません');
  });
  it('not known: which rules it touches, and why', async () => {
    const { note } = await windowOn('service', 'some reason');
    expect(note()?.[1]).toBe('unknown');
    expect(note()?.[2]).toContain('some reason');
    expect(note()?.[2]).toMatch(/1個.*1個/s);
  });
  it('in English, too', async () => {
    const { note } = await windowOn('service', 'some reason', 'en');
    expect(note()?.[2]).toContain('1 rule for “while you use …” does not work, and 1 rule for “any application but …” works in every one');
  });
  it('a profile that is not in use: it depends', async () => {
    const { store, note } = await windowOn('service', null);
    store.look([]);
    void store.open('仕事');
    await pass(60);
    store.look([{ is: 'app', apps: ['code*'], on: true }]);
    expect(note()?.[1]).toBe('depends');
  });
  it('the demo: a page sees no other application', async () => {
    const { store, made, note } = await windowOn('demo', null);
    expect(made.service).toBeNull();
    void store.apply();
    await pass(60);
    void store.keep();
    await pass(60);
    expect(note()?.[2]).toContain('お試し版のページからは');
  });
});
