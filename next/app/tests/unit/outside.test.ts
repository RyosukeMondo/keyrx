// What others write into the file is never taken away without a word: neither
// by what a change of this window drags along, nor by the end of a trial. And
// "undo" does what it says, comments included.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { readFile } from '../../src/backend/engine.ts';
import { newDoc, reread } from '../../src/store/doc.ts';
import { wouldLose } from '../../src/store/leaving.ts';
import { draftOf } from '../../src/store/state.ts';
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
const ADDED = `${LAYERS}J = "Down" # by hand\n`;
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
const rules = (store: Store) => draftOf(store.get()).keyboards[0]?.rules.map((r) => r.key) ?? [];

async function apply(store: Store, then: 'keep' | 'back' | 'time', during?: () => Promise<void>) {
  void store.apply();
  await pass(100);
  await during?.();
  if (then === 'keep') void store.keep();
  if (then === 'back') void store.back();
  await pass(then === 'time' ? 900 : 100);
}

describe.each(['demo', 'service'] as const)('what others wrote stays: %s', (name) => {
  describe.each([['seen', true], ['not yet seen', false]] as const)('a rule added to a set of keys whose switch goes here, %s', (_, seen) => {
    it.each([['removed', (s: Store) => remove(s, 'CapsLock')], ['made plain', (s: Store) => set(s, 'CapsLock', 'Escape')]] as const)('asks, when the switch is %s', async (__, change) => {
      const { store, file, outside, html } = await windowOn(name, LAYERS);
      change(store);
      await outside(ADDED, seen);
      await apply(store, 'keep');
      expect(file()).toBe(ADDED);
      expect(conflicts(store)).toHaveLength(1);
      expect(html()).toContain('pressing J gives ↓');
      // The file's side: the key keeps switching, and nothing is lost.
      store.settle(conflicts(store)[0]!, false);
      expect(listed(store)).toEqual([]);
      expect(file()).toBe(ADDED);
    });

    it('takes them all out when somebody says so, and the list says which', async () => {
      const { store, file, outside } = await windowOn(name, LAYERS);
      remove(store, 'CapsLock');
      await outside(ADDED, seen);
      await apply(store, 'keep');
      store.settle(conflicts(store)[0]!, true);
      expect(listed(store).sort()).toEqual(['CapsLock:tap_hold>-', 'H:keys>-', 'J:keys>-']);
      await apply(store, 'keep');
      expect(file()).not.toContain('J = ');
      expect(file()).not.toContain('CapsLock');
    });
  });

  it('asks, too, when a rule that goes along was changed', async () => {
    const { store, file, outside } = await windowOn(name, LAYERS);
    remove(store, 'CapsLock');
    const theirs = LAYERS.replace('"Left"', '"Home"');
    await outside(theirs);
    expect(conflicts(store)).toHaveLength(1);
    await apply(store, 'keep');
    expect(file()).toBe(theirs);
  });

  it('keeps asking when the file is saved again', async () => {
    const { store, outside } = await windowOn(name, LAYERS);
    remove(store, 'CapsLock');
    await outside(ADDED);
    await outside(ADDED.replace('A = "B"', 'A = "C"'));
    expect(conflicts(store)).toHaveLength(1);
  });

  it('does not remove a comment that was not in the list', async () => {
    const { store, file, outside, html } = await windowOn(name, PLAIN);
    remove(store, 'A');
    const theirs = PLAIN.replace('# why A', '# do not remove: the foot pedal');
    await outside(theirs, false);
    await apply(store, 'keep');
    expect(file()).toBe(theirs);
    expect(html()).toContain('changed elsewhere just before');
    store.list(true);
    expect(html()).toContain('# do not remove: the foot pedal');
    await apply(store, 'keep');
    expect(file()).not.toContain('foot pedal');
  });

  describe.each(['back', 'time'] as const)('a file saved during a trial that ends by %s', (how) => {
    it.each([['seen', true], ['not yet seen', false]] as const)('has the rule, its comments and what was saved, %s', async (_, seen) => {
      const { store, file, outside } = await windowOn(name, PLAIN);
      remove(store, 'A');
      await apply(store, how, () => outside(`${file()}H = "I"\n`, seen));
      expect(file()).toBe(`${PLAIN}H = "I"\n`);
      // The change stays on the screen, not applied, and can be undone.
      expect(listed(store)).toEqual(['A:keys>-']);
      expect(store.get().docs[NAME]?.news?.keymap.keyboards[0]?.rules.map((r) => r.key)).toEqual(['A', 'C']);
      await store.undo();
      expect(listed(store)).toEqual([]);
      expect(rules(store)).toEqual(['A', 'C', 'H']);
    });
  });

  it('says what is not back when the same line was written, and offers it', async () => {
    const { store, file, outside, html } = await windowOn(name, PLAIN);
    set(store, 'C', 'E');
    remove(store, 'A');
    let theirs = '';
    await apply(store, 'back', () => { theirs = file().replace('C = "E"', 'C = "F"'); return outside(theirs); });
    expect(file()).toBe(theirs);
    expect(html()).toContain('not put back');
    expect(html()).toContain('# why A');
    // Nothing is claimed that undo cannot do.
    const before = JSON.stringify(rules(store));
    if (store.get().docs[NAME]?.past.length) await store.undo();
    else expect(html()).toMatch(/id="undo"[^>]*disabled/);
    store.putBack();
    expect(listed(store).join()).toContain('A:->keys');
    expect(before).toBeDefined();
    await apply(store, 'keep');
    expect(file()).toContain('A = "B"');
  });

  it('has no step to undo once the file says the same as the window', async () => {
    const { store, outside, html } = await windowOn(name, PLAIN);
    set(store, 'C', 'E');
    await outside(PLAIN.replace('C = "D"', 'C = "E"'));
    expect(listed(store)).toEqual([]);
    expect(html()).toMatch(/id="undo"[^>]*disabled/);
  });

  it('brings the comments back when an applied removal is undone', async () => {
    const { store, file } = await windowOn(name, PLAIN);
    remove(store, 'A');
    await apply(store, 'keep');
    expect(file()).not.toContain('why A');
    await store.undo();
    await apply(store, 'keep');
    expect(file()).toBe(PLAIN);
  });

  it('brings back those of a whole set of keys', async () => {
    const { store, file } = await windowOn(name, LAYERS);
    remove(store, 'CapsLock');
    await apply(store, 'keep');
    await store.undo();
    await apply(store, 'keep');
    expect(file()).toBe(LAYERS);
  });

  it('brings back one of two removals, with its comments only', async () => {
    const two = `${PLAIN}# why E\nE = "F"\n`;
    const { store, file, outside } = await windowOn(name, two);
    remove(store, 'A');
    remove(store, 'E');
    await apply(store, 'keep');
    await outside(`${file()}H = "I"\n`);
    await store.undo();
    await apply(store, 'keep');
    expect(file()).toContain('# why E\nE = "F"');
    expect(file()).toContain('H = "I"');
    expect(file()).not.toContain('why A');
  });

  it('comments survive "Put the old ones into this window"', async () => {
    const { store, file, outside, html } = await windowOn(name, PLAIN);
    set(store, 'C', 'E');
    remove(store, 'A');
    await apply(store, 'back', () => outside(file().replace('C = "E"', 'C = "F"')));
    expect(html()).toContain('# why A');
    store.putBack();
    await apply(store, 'keep');
    expect(file()).toContain('A = "B"');
    expect(file() + html()).toContain('# why A');
    // The rules are there: only the comments are told of, until they are read.
    expect(html()).toContain('Comments are still gone from the file');
    expect(html()).not.toContain('id="put-back"');
    store.leaveFile();
    expect(html()).not.toContain('# why A');
  });

  it('two switches: the question names both, the file side drops nothing unnamed', async () => {
    const TWO = 'version = 1\n[[keyboard]]\nmatch = "*"\n\n[keyboard.keys]\nCapsLock = { tap = "Escape", hold_layer = "nav" }\nTab = { tap = "Tab", hold_layer = "num" }\n\n[[keyboard.when]]\nlayer = "nav"\n[keyboard.when.keys]\nH = "Left"\n\n[[keyboard.when]]\nlayer = "num"\n[keyboard.when.keys]\nU = "Num7"\n';
    const { store, outside, html } = await windowOn(name, TWO);
    remove(store, 'CapsLock');
    remove(store, 'Tab');
    await outside(TWO.replace('H = "Left"\n', 'H = "Left"\nJ = "Down"\n').replace('U = "Num7"\n', 'U = "Num7"\nI = "Num8"\n'));
    const asked = /<div id="conflicts".*?<\/ul>/s.exec(html())?.[0] ?? '';
    expect.soft(asked).toContain('Caps is as printed');
    expect.soft(asked).toContain('Tab is as printed');
    // Each answer is about its own key.
    const [first] = conflicts(store);
    if (!first || !('key' in first.change)) throw new Error('nothing asked');
    const [gone, stays] = first.change.key === 'Tab' ? ['Tab', 'CapsLock'] : ['CapsLock', 'Tab'];
    store.settle(first, true);
    expect(conflicts(store)).toHaveLength(1);
    expect(rules(store)).not.toContain(gone);
    expect(rules(store)).toContain(stays);
  });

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
    async function notBack() {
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

    it('says so, but not while the next trial asks', async () => {
      const { store, html } = await notBack();
      store.settle(conflicts(store)[0]!, false);
      set(store, 'G', 'I');
      await apply(store, 'back', async () => {
        expect(store.get().status.trialLeft).not.toBeNull();
        expect(html()).not.toContain('id="unreturned"');
        await pass(1);
      });
    });

    it('its comments come back with their rules, once the lines are free again', async () => {
      const { store, file, outside, tried } = await notBack();
      await outside(tried);
      store.putBack();
      await apply(store, 'keep');
      expect(file()).toBe(PLAIN);
    });

    it('the file counts, also when it says just what was tried', async () => {
      const { store, tried } = await notBack();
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
      const { store, html } = await notBack();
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
});
