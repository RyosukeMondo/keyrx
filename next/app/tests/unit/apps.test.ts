// Rules for one application: known, not known with the reason, or not in use.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import type { Sentence } from '../../src/backend/reason.ts';
import { typeWith } from '../../src/backend/engine.ts';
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

const REASON: Sentence = { text: 'some reason', reason: { kind: 'other', detail: 'some reason' } };

async function windowOn(world: 'demo' | 'service', front: Sentence | null, language: 'ja' | 'en' = 'ja', text = TEXT) {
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
    expect(note()?.[2]).toContain('/usr/bin/keyrx (77)');
  });
  it('not known: which rules it touches, and why', async () => {
    const { note, store } = await windowOn('service', REASON);
    expect(note()?.[1]).toBe('unknown');
    expect(note()?.[2]).toContain('<q lang="en">some reason</q>');
    expect(note()?.[2]).not.toContain('知らせているのは');
    expect(note()?.[2]).toContain('アプリを指定したルール 2個は、いま働きません（「…以外のアプリ」のルールも）');
    // Those for all but some are off as well, and it says so beside them.
    for (const [apps, on] of [[['code*'], true], [['chromium'], false]] as const) {
      store.look([{ is: 'app', apps: [...apps], on }]);
      const { html } = screenOf(store);
      expect(html).toContain('前面のアプリが分からないので、この割り当てはいま働きません。');
      expect(html).toContain('<span class="tag">いまは働きません</span>');
    }
  });
  it('the reason in Japanese, by its kind', async () => {
    const { note } = await windowOn('service', { text: 'whatever it says', reason: { kind: 'gnome_wayland' } });
    expect(note()?.[2]).toContain('GNOME（Wayland）は、拡張機能なしでは');
    expect(note()?.[2]).not.toContain('whatever');
  });
  it('the try-it field judges as it says: no rule that asks for an application applies', () => {
    const rule = (on: boolean) => ({ keyboards: [{ match: '*', chord_within: 50, exact_modifiers: false, hands: [], rules: [{ key: 'A', with: [], line: 0, when: [{ is: 'app' as const, apps: ['x'], on }], action: { do: 'keys' as const, keys: ['B'] } }] }] });
    for (const on of [true, false]) {
      const typed = typeWith(rule(on), 'Desk Keyboard');
      typed.key(1000, 'A', true);
      typed.key(2000, 'A', false);
      const [card] = typed.cards();
      typed.free();
      expect(card?.sent).toEqual(['A']);
      expect(card?.because[0]).toMatchObject({ say: 'unchanged', with: { but: { not: { block: 0, rule: 0 }, term: 0, unknown: true } } });
    }
  });
  it('in English, too', async () => {
    const { note } = await windowOn('service', REASON, 'en');
    expect(note()?.[2]).toContain('So 2 rules that name an application do not work now');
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
