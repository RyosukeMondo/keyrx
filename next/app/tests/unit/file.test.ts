// The file of a profile, when others write it too: what the window says of it,
// and what becomes of the lines that nobody changed here.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { createLab, type Memory, type Remembered } from '../../src/backend/lab.ts';
import { draftOf } from '../../src/store/state.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { runScript } from './engine.ts';
import { screenOf } from './spoken.ts';
import { pass, prepare } from './worker.ts';
import { keymapIn, WORLDS, type World } from './world.ts';

beforeAll(prepare);
beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const FILE = `# my keyboard
version = 1

[[keyboard]]

[keyboard.keys]
CapsLock = "Escape" # for vim
S = "Tab"   # odd   spaces
`;

async function windowOn(name: 'demo' | 'service', text = FILE, language: 'ja' | 'en' = 'ja'): Promise<{ world: World; store: Store; file: () => string; html: () => string; pick: (key: string, out: string) => void }> {
  const world = (WORLDS[name] as (stays: boolean) => World)(true);
  world.editOutside('はじめて', text);
  await pass(50);
  const store = createStore({ backend: world.backend, prefs: { language, theme: 'auto', layout: 'jis' } });
  void store.start();
  await pass(100);
  return {
    world, store,
    file: () => world.file('はじめて')?.text ?? '',
    html: () => screenOf(store).html,
    pick: (key, out) => change(store, key, out),
  };
}

function change(store: Store, key: string, out: string) {
  store.select(key);
  store.kind('swap');
  store.fill('out', { keys: [out] });
}

const ruleOf = (store: Store, key: string) => draftOf(store.get()).keyboards[0]?.rules.find((r) => r.key === key)?.action;

/** Applies, and says that it is good. */
async function applied(store: Store) {
  void store.apply();
  await pass(60);
  void store.keep();
  await pass(60);
}

describe.each(['demo', 'service'] as const)('a file that is written by hand, too: %s', (name) => {
  it('keeps every byte of the lines that were not changed', async () => {
    const { store, file, pick } = await windowOn(name);
    pick('A', 'Delete');
    await applied(store);
    expect(file().split('\n').filter((line) => !line.startsWith('A ='))).toEqual(FILE.split('\n'));
    expect(file()).toContain('A = "Delete"');
  });

  it('says which comments go, before, during and after', async () => {
    const { store, file, html } = await windowOn(name);
    store.dialog('start');
    expect(html()).toContain('7行目 # for vim');
    // Printed keys are safe: nobody is asked to keep them.
    void store.toStart();
    await pass(120);
    expect(html()).toContain('ファイルから消えた注釈: 「# for vim」「# odd   spaces」');
    expect(file()).toContain('# my keyboard');
    expect(file()).not.toContain('# for vim');
  });

  it('says it of one rule, too, and going back brings the comment back', async () => {
    const { store, file, html } = await windowOn(name);
    store.select('CapsLock');
    store.backToPrinted();
    expect(html()).toContain('反映すると、ファイルの注釈が 1行消えます');
    void store.apply();
    await pass(60);
    expect(html()).toContain('使い続けると、ファイルの注釈も 1行消えます');
    void store.back();
    await pass(60);
    expect(file()).toBe(FILE);
  });

  it('a rule that was added outside stays when a change from here is applied', async () => {
    const { store, world, file, html, pick } = await windowOn(name);
    pick('A', 'Escape');
    world.editOutside('はじめて', `${FILE}B = "C"\n`);
    await pass(60);
    expect(html()).toContain('設定ファイルが、この画面の外で変わりました');
    expect(html()).toContain('この画面で変えた 1件は、残っています。');
    await applied(store);
    expect(file()).toContain('B = "C"');
    expect(file()).toContain('A = "Escape"');
  });

  it('a rule that was added during a trial is told at once, and stays', async () => {
    const { store, world, file, html, pick } = await windowOn(name);
    pick('A', 'Escape');
    void store.apply();
    await pass(60);
    world.editOutside('はじめて', `${file()}B = "C"\n`);
    await pass(60);
    expect(html()).toContain('いま試しているルールには、まだ入っていません。');
    void store.keep();
    await pass(60);
    expect(file()).toContain('B = "C"');
  });

  it('asks with both sides where both changed the same key', async () => {
    const { store, world, file, html, pick } = await windowOn(name);
    pick('S', 'Delete');
    world.editOutside('はじめて', FILE.replace('"Tab"', '"Home"'));
    await pass(60);
    expect(html()).toContain('data-conflict=');
    expect(html()).toMatch(/id="conflicts".*Delete.*Home/s);
    expect(html()).toContain('どちらにするか選ぶ所が 1か所');
    store.dialog('profiles');
    expect(html()).toContain('変更あり');
    store.dialog(null);
    // Nothing goes to the file before somebody chose.
    void store.apply();
    await pass(600);
    expect(file()).toContain('S = "Home"');
    expect(store.get().note).toBeNull();
    const [conflict] = store.get().docs['はじめて']?.conflicts ?? [];
    if (!conflict) throw new Error('no conflict');
    store.settle(conflict, true);
    await applied(store);
    expect(file()).toContain('S = "Delete"   # odd   spaces');
  });

  it.each([['is exact about modifiers now', true, '正確に付けて送る'], ['is not any more', false, '修飾キーは、ふつうどおりに送る']])('says that the file %s', async (_, now, said) => {
    const exact = FILE.replace('[[keyboard]]\n', '[[keyboard]]\nexact_modifiers = true\n');
    const { world, html } = await windowOn(name, now ? FILE : exact);
    world.editOutside('はじめて', now ? exact : FILE);
    await pass(60);
    expect(/id="news".*?<\/ul>/s.exec(html())?.[0]).toContain(said);
  });

  it('a change that others made as well is still wanted when they take it back', async () => {
    const { world, store, pick } = await windowOn(name);
    pick('A', 'Delete');
    for (const text of [`${FILE}A = "Delete"\n`, FILE]) {
      world.editOutside('はじめて', text);
      await pass(60);
      expect(ruleOf(store, 'A')).toEqual({ do: 'keys', keys: ['Delete'] });
    }
    await applied(store);
    expect(world.file('はじめて')?.text).toContain('A = "Delete"');
  });

  it('one step back keeps what others wrote meanwhile, and so does the way forth', async () => {
    const { world, store, pick } = await windowOn(name);
    pick('A', 'Delete');
    pick('Q', 'Home');
    void store.undo();
    world.editOutside('はじめて', `${FILE}D = "End"\n`);
    await pass(60);
    for (const step of [store.undo, store.redo, store.redo] as (() => void)[]) {
      step();
      expect(ruleOf(store, 'D')).toEqual({ do: 'keys', keys: ['End'] });
    }
    expect(ruleOf(store, 'Q')).toEqual({ do: 'keys', keys: ['Home'] });
  });

  it('rules that no key leads to any more go with their key', async () => {
    const { store, file, pick } = await windowOn(name, `${FILE}Space = { tap = "Space", hold_layer = "nav" }\n\n[[keyboard.when]]\nlayer = "nav"\n[keyboard.when.keys]\nH = "Left"\n`);
    expect(Object.keys(store.get().docs)).toContain('はじめて');
    pick('Space', 'Enter');
    await applied(store);
    expect(file()).toContain('Space = "Enter"');
    expect(file()).not.toContain('H = "Left"');
  });

  it('what others change in a trial is told against the trial, not against the file before', async () => {
    const { world, store, file, html, pick } = await windowOn(name);
    pick('A', 'Delete');
    void store.apply();
    await pass(60);
    world.editOutside('はじめて', `${file()}D = "End"\n`);
    await pass(60);
    const news = /id="news".*?<\/ul>/s.exec(html())?.[0] ?? '';
    expect(news.split('<li').length).toBe(2);
  });

  it('a change goes on over a file that was broken for a while', async () => {
    const { store, world, file, pick } = await windowOn(name);
    pick('A', 'Escape');
    world.editOutside('はじめて', `${FILE}B = \n`);
    await pass(60);
    world.editOutside('はじめて', `${FILE}B = "C"\n`);
    await pass(60);
    await applied(store);
    expect(keymapIn(file())?.keyboards[0]?.rules.map((r) => r.key).sort()).toEqual(['A', 'B', 'CapsLock', 'S']);
  });
});

describe('a file that is saved elsewhere just when it is applied', () => {
  const MORE = `${FILE}B = "C"\n`;
  type Wire = NonNullable<World['service']>['wire'];
  /** Without a word to the window: the news is slower than the hand. */
  const quietly = (wire: Wire, text: string) => wire.files.set('はじめて', { ...(wire.files.get('はじめて') as NonNullable<ReturnType<Wire['files']['get']>>), text });
  /** Saves `texts` one after the other, each between the reading and the writing. */
  const between = (world: World, ...texts: string[]) => {
    const { apply } = world.backend;
    world.backend.apply = (...all) => {
      const text = texts.shift();
      if (text !== undefined && world.service) quietly(world.service.wire, text);
      return apply(...all);
    };
  };

  it('is read again first, so both are in it', async () => {
    const { store, world, file, html, pick } = await windowOn('service');
    pick('A', 'Escape');
    if (world.service) quietly(world.service.wire, MORE);
    await applied(store);
    expect(file()).toBe(`${MORE}A = "Escape"\n`);
    expect(html()).toContain('data-news="B"');
  });

  it('also between the reading and the writing', async () => {
    const { store, world, file, pick } = await windowOn('service');
    pick('A', 'Escape');
    between(world, MORE);
    await applied(store);
    expect(file()).toBe(`${MORE}A = "Escape"\n`);
  });

  it('is asked about if it is the same key, and nothing is written', async () => {
    const { store, world, file, html, pick } = await windowOn('service');
    pick('A', 'Escape');
    between(world, `${FILE}A = "Delete"\n`);
    void store.apply();
    await pass(100);
    expect(file()).toBe(`${FILE}A = "Delete"\n`);
    expect(html()).toContain('data-conflict=');
    expect(html()).toContain('まだ反映していません');
    expect(store.get().busy).toBe(false);
  });

  it('gives up when that goes on, and says so', async () => {
    const { store, world, file, html, pick } = await windowOn('service');
    pick('A', 'Escape');
    between(world, ...[1, 2, 3].map((n) => `${MORE}# ${n}\n`));
    void store.apply();
    await pass(100);
    expect(file()).toBe(`${MORE}# 3\n`);
    expect(html()).toContain('反映する直前に、ファイルがほかで変わったので');
    await applied(store);
    expect(file()).toContain('A = "Escape"');
  });
});

it('after the page was loaded anew in a trial, the change is there again, and that is said', async () => {
  let kept: string | null = null;
  const memory: Memory = { read: () => (kept === null ? null : (JSON.parse(kept) as Remembered)), write: (now) => { kept = JSON.stringify(now); return true; } };
  const page = async () => {
    const lab = createLab({ runScript, trialSeconds: 5, memory });
    const store = createStore({ backend: lab, prefs: { language: 'ja', theme: 'auto', layout: 'jis' } });
    void store.start();
    await pass(100);
    return { lab, store };
  };
  const { store: first } = await page();
  change(first, 'S', 'Escape');
  void first.apply();
  await pass(60);
  const { store, lab } = await page();
  expect(ruleOf(store, 'S')).toMatchObject({ do: 'keys', keys: ['Escape'] });
  expect(lab.files.get('はじめて')?.text).not.toContain('S = "Escape"');
  expect(screenOf(store).html).toContain('読み込み直したので、試していたルールは終わり、前の設定に戻っています。試していた変更 1件は');
  // Said until somebody goes on.
  change(store, 'S', 'Delete');
  expect(screenOf(store).html).not.toContain('読み込み直したので');
});

it.each<['ja' | 'en', string, string]>([
  ['ja', '「Desk Keyboard」だけの割り当てができた', '「Desk Keyboard」だけの割り当てがなくなった'],
  ['en', 'Rules of its own for “Desk Keyboard”', 'No more rules of its own for “Desk Keyboard”'],
])('names every kind of change in a file: %s', async (language, added, removed) => {
  const { store, world, html } = await windowOn('demo', FILE, language);
  const desk = `${FILE.replace('[[keyboard]]', '[[keyboard]]\nmatch = "Desk Keyboard"\n[keyboard.keys]\nA = "B"\n\n[[keyboard]]')}`;
  world.editOutside('はじめて', desk);
  await pass(60);
  expect(html()).toContain(added);
  store.seen();
  expect(html()).not.toContain('id="news"');
  world.editOutside('はじめて', FILE);
  await pass(60);
  expect(html()).toContain(removed);
  world.editOutside('はじめて', desk);
  await pass(60);
  // There and back: nothing happened.
  expect(html()).not.toContain('id="news"');
});
