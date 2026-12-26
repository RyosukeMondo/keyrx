// What a trial that nobody kept, or a switch that is gone, leaves behind stays in
// sight: rules, comments, and questions that name all that they decide.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { readFile } from '../../src/backend/engine.ts';
import { newDoc, reread } from '../../src/store/doc.ts';
import { wouldLose } from '../../src/store/leaving.ts';
import { pendingOf } from '../../src/store/pending.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { screenOf } from './spoken.ts';
import { pass, prepare } from './worker.ts';
import { WORLDS, type World } from './world.ts';

beforeAll(prepare);
beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const NAME = 'はじめて';
const LAYERS = `version = 1
[[keyboard]]
match = "*"

[keyboard.keys]
CapsLock = { tap = "Escape", hold_layer = "nav" }
A = "B"

# my arrows
[[keyboard.when]]
layer = "nav"
[keyboard.when.keys]
H = "Left" # vim
`;
const PLAIN = `version = 1
[[keyboard]]
[keyboard.keys]
# why A
A = "B" # mine
C = "D"
`;

async function windowOn(name: 'demo' | 'service', text: string) {
  const world = (WORLDS[name] as (stays: boolean) => World)(true);
  world.editOutside(NAME, text);
  await pass(50);
  const store = createStore({ backend: world.backend, prefs: { language: 'en', theme: 'auto', layout: 'jis' } });
  void store.start();
  await pass(100);
  const file = () => world.file(NAME)?.text ?? '';
  const outside = async (now: string, seen = true) => {
    // Unseen: written, and the window has not looked yet.
    if (seen) { world.editOutside(NAME, now); await pass(60); } else quietly(world, now);
  };
  return { world, store, file, outside, html: () => screenOf(store).html };
}

/** Saved, but the news of it has not arrived. */
function quietly(world: World, now: string) {
  if (world.service) world.service.wire.files.set(NAME, { ...world.service.wire.files.get(NAME)!, text: now });
  else (world.backend as unknown as { files: Map<string, { text: string }> }).files.get(NAME)!.text = now;
}

const remove = (store: Store, key: string) => { store.select(key); store.backToPrinted(); };
const set = (store: Store, key: string, out: string) => { store.select(key); store.kind('swap'); store.fill('out', { keys: [out] }); };
const listed = (store: Store) => pendingOf(store.get()).changes.map((c) => `${c.key}:${c.was?.do ?? '-'}>${c.now?.do ?? '-'}`);
const conflicts = (store: Store) => store.get().docs[NAME]?.conflicts ?? [];

async function apply(store: Store, then: 'keep' | 'back' | 'time', during?: () => Promise<void>) {
  void store.apply();
  await pass(100);
  await during?.();
  if (then === 'keep') void store.keep();
  if (then === 'back') void store.back();
  await pass(then === 'time' ? 900 : 100);
}

async function notBack(name: 'demo' | 'service') {
  const all = await windowOn(name, PLAIN);
  set(all.store, 'C', 'E');
  remove(all.store, 'A');
  let tried = '';
  await apply(all.store, 'back', () => {
    tried = all.file();
    return all.outside(tried.replace('C = "E"', 'C = "F"'));
  });
  expect(all.html()).toContain('id="unreturned"');
  return { ...all, tried };
}

describe.each(['demo', 'service'] as const)('what is left stays in sight: %s', (name) => {
  it('the comment of a removed rule does not come back to a rule that does something else', async () => {
    const { store, file } = await windowOn(name, PLAIN);
    remove(store, 'A');
    await apply(store, 'keep');
    set(store, 'A', 'Z');
    await apply(store, 'keep');
    expect(file()).toContain('A = "Z"');
    expect(file()).not.toContain('why A');
  });

  describe('after a trial that could not be put back', () => {
    it('says so, but not while the next trial asks', async () => {
      const { store, html } = await notBack(name);
      store.settle(conflicts(store)[0]!, false);
      set(store, 'G', 'I');
      await apply(store, 'back', async () => {
        expect(store.get().status.trialLeft).not.toBeNull();
        expect(html()).not.toContain('id="unreturned"');
        await pass(1);
      });
    });

    it('its comments come back with their rules, once the lines are free again', async () => {
      const { store, file, outside, tried } = await notBack(name);
      await outside(tried);
      store.putBack();
      await apply(store, 'keep');
      expect(file()).toBe(PLAIN);
    });

    it('the file counts, also when it says just what was tried', async () => {
      const { store, tried } = await notBack(name);
      const doc = store.get().docs[NAME]!;
      const [was, now] = [readFile(PLAIN), readFile(tried)];
      if (!was.good || !now.good || doc.loaded.form !== 'toml') throw new Error('not read');
      const before = { ...newDoc({ ...doc.loaded, text: PLAIN, keymap: was.keymap }) };
      const wrote = { text: tried, keymap: now.keymap, was: PLAIN, wasKeymap: was.keymap };
      const loaded = { ...doc.loaded, text: tried, keymap: now.keymap };
      expect(reread(before, loaded, wrote, false).applied).toEqual(was.keymap);
      expect(reread(before, loaded, wrote, false, true).applied).toEqual(now.keymap);
    });

    it.each(['back', 'time'] as const)('its comments stay in sight after the next trial that nobody keeps, %s', async (then) => {
      const { store, html } = await notBack(name);
      store.putBack();
      expect(wouldLose(store.get())).toBe(true);
      await apply(store, then);
      expect(html()).toContain('# why A');
      store.dropChanges();
      set(store, 'S', 'Tab');
      await apply(store, then);
      expect(html()).toContain('# why A');
      store.leaveFile();
      expect(html()).not.toContain('# why A');
    });
  });

  it('the same comment above another rule does not count as back', async () => {
    const twice = `${PLAIN.replace('why A', 'keep')}# keep\nE = "F"\n`;
    const { store, file, outside, html } = await windowOn(name, twice);
    set(store, 'C', 'E');
    remove(store, 'A');
    await apply(store, 'back', () => outside(file().replace('C = "E"', 'C = "F"')));
    expect(html().match(/# keep/g)).toHaveLength(1);
  });

  it('a rule whose key goes during a trial of something else comes back with its key', async () => {
    const { store, file } = await windowOn(name, LAYERS);
    set(store, 'A', 'C');
    await apply(store, 'keep', () => { remove(store, 'CapsLock'); return Promise.resolve(); });
    store.revert(pendingOf(store.get()).changes.find((c) => c.key === 'CapsLock')!);
    expect(listed(store)).toEqual([]);
    expect(file()).toContain('H = "Left" # vim');
  });

  it('what the file still does is not called useless', async () => {
    const { store, html } = await windowOn(name, LAYERS);
    remove(store, 'CapsLock');
    store.look([{ is: 'layer', layer: 'nav', on: true }]);
    expect(html()).not.toContain('these rules do nothing');
  });

  describe('a switch inside the keys of another', () => {
    const NESTED = LAYERS.replace('H = "Left" # vim\n', 'H = "Left"\nJ = { tap = "J", hold_layer = "num" }\n\n[[keyboard.when]]\nlayer = "num"\n[keyboard.when.keys]\nU = "Num7"\n');
    const ask = async (both: boolean) => {
      const all = await windowOn(name, NESTED);
      if (both) {
        all.store.look([{ is: 'layer', layer: 'nav', on: true }]);
        remove(all.store, 'J');
        all.store.look([]);
      }
      remove(all.store, 'CapsLock');
      await all.outside(`${NESTED}I = "Num8"\n`);
      return all;
    };
    const about = (store: Store, key: string) => conflicts(store).find((c) => 'key' in c.change && c.change.key === key)!;

    it('the question names only what is new', async () => {
      const { store } = await ask(false);
      expect(conflicts(store)).toHaveLength(1);
      expect(about(store, 'CapsLock').there).toMatchObject({ unknown: [{ key: 'I' }] });
      expect(JSON.stringify(about(store, 'CapsLock').there)).not.toContain('"U"');
      store.settle(about(store, 'CapsLock'), true);
      expect(listed(store).sort()).toEqual(['CapsLock:tap_hold>-', 'H:keys>-', 'I:keys>-', 'J:tap_hold>-', 'U:keys>-']);
    });

    it('an answer about the outer one does not take back what was done to the inner one', async () => {
      const { store } = await ask(true);
      expect(conflicts(store)).toHaveLength(2);
      store.settle(about(store, 'CapsLock'), false);
      expect(conflicts(store)).toHaveLength(1);
      store.settle(about(store, 'J'), true);
      expect(listed(store).sort()).toEqual(['I:keys>-', 'J:tap_hold>-', 'U:keys>-']);
    });
  });

  describe('rules that are not back', () => {
    async function ruleNotBack() {
      const all = await windowOn(name, PLAIN);
      set(all.store, 'C', 'E');
      await apply(all.store, 'back', () => all.outside(all.file().replace('C = "E"', 'C = "F"')));
      all.store.settle(conflicts(all.store)[0]!, false);
      expect(all.html()).toContain('Pressing C gives D');
      return all;
    }

    it('closing asks, until somebody leaves the file as it is', async () => {
      const { store } = await ruleNotBack();
      expect(wouldLose(store.get())).toBe(true);
      store.leaveFile();
      expect(wouldLose(store.get())).toBe(false);
    });

    it('they stay in sight when something else is kept, and go when their own key is', async () => {
      const { store, html } = await ruleNotBack();
      set(store, 'G', 'I');
      await apply(store, 'keep');
      expect(html()).toContain('id="put-back"');
      set(store, 'C', 'H');
      await apply(store, 'keep');
      expect(html()).not.toContain('id="unreturned"');
    });
  });

  it('comments are still told of when the file could not be read in between', async () => {
    const { store, file, outside, html, tried } = await notBack(name);
    [...conflicts(store)].forEach((c) => { store.settle(c, false); });
    await outside(tried);
    store.putBack();
    await apply(store, 'back', async () => {
      await outside(`${file()}H = "I"\n`);
      await outside('nonsense [');
    });
    await outside(tried);
    expect(html()).toContain('# why A');
  });

  it('a comment with more in front is another one', async () => {
    const { store, file, outside, html } = await notBack(name);
    await outside(`${file()}## why A\nH = "I"\n`);
    expect(html()).toContain('line 4 # why A');
    store.leaveFile();
  });

  it('three switches in each other: the one that was taken away names all that is new', async () => {
    const layer = (at: string, rules: string) => `\n[[keyboard.when]]\nlayer = "${at}"\n[keyboard.when.keys]\n${rules}`;
    const deep = (nav: string, num: string) => `version = 1\n[[keyboard]]\nmatch = "*"\n\n[keyboard.keys]\nCapsLock = { tap = "Escape", hold_layer = "nav" }\n${layer('nav', `W = { toggle = "sym" }\nH = "Left"\n${nav}`)}${layer('sym', 'W = { toggle = "num" }\nK = "Up"\n')}${layer('num', `N = "Num1"\n${num}`)}`;
    const { store, outside } = await windowOn(name, deep('', ''));
    remove(store, 'CapsLock');
    await outside(deep('I = "Num8"\n', 'U = "Num7"\n'));
    expect(conflicts(store)).toHaveLength(1);
    expect(conflicts(store)[0]?.there).toMatchObject({ unknown: [{ key: 'I' }, { key: 'U' }] });
    store.settle(conflicts(store)[0]!, false);
    expect(listed(store)).toEqual([]);
  });
});
