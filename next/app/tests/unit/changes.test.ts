// Changes against what they are counted from, in and out of a trial; and what
// may be done with a script.
import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { createLab, type LabBackend } from '../../src/backend/lab.ts';
import { sameKeymap, type Keymap } from '../../src/model/keymap.ts';
import { notesOf } from '../../src/store/notes.ts';
import { pendingBetween, pendingOf } from '../../src/store/pending.ts';
import { draftOf } from '../../src/store/state.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { engineFromDisk, runScript } from './engine.ts';

beforeAll(engineFromDisk);

let store: Store;
let lab: LabBackend;
const count = () => pendingOf(store.get()).count;
const note = () => notesOf(store.get(), store.words(), store.backend.keeps).map((n) => n.text).join(' / ');
const hear = (...keys: string[]) => keys.forEach((k) => store.hear(k, []));

beforeEach(async () => {
  lab = createLab({ runScript, trialSeconds: 1, confirm: { hold: 10, wait: 2000 } });
  store = createStore({ backend: lab, prefs: { language: 'ja', theme: 'auto', layout: 'jis' } });
  await store.start();
});

describe('the list of changes', () => {
  const block = (match: string, ...keys: string[]) => ({
    match, chord_within: 50, exact_modifiers: false, hands: [], rules: keys.map((key) => ({ key, with: [], when: [], line: 0, action: { do: 'keys' as const, keys: ['Escape'] } })),
  });
  const keymap = (...keyboards: Keymap['keyboards']): Keymap => ({ keyboards });
  const told = (was: Keymap, now: Keymap) => {
    const { changes, added, removed, count: all } = pendingBetween(was, now);
    return { rules: changes.map((c) => `${c.match} ${c.key}`), added, removed, all };
  };

  it('names the rules of a keyboard that gets its own, not only the keyboard', () => {
    expect(told(keymap(block('*')), keymap(block('Desk Keyboard', 'CapsLock'), block('*'))))
      .toEqual({ rules: ['Desk Keyboard CapsLock'], added: ['Desk Keyboard'], removed: [], all: 2 });
    // A copy of what it had already is no change of a rule.
    expect(told(keymap(block('*', 'A')), keymap(block('Desk Keyboard', 'A'), block('*', 'A'))))
      .toEqual({ rules: [], added: ['Desk Keyboard'], removed: [], all: 1 });
  });

  it('names what a keyboard loses with its own rules, and gives them back', () => {
    const [was, now] = [keymap(block('Desk Keyboard', 'CapsLock'), block('*')), keymap(block('*'))];
    expect(told(was, now)).toEqual({ rules: ['Desk Keyboard CapsLock'], added: [], removed: ['Desk Keyboard'], all: 2 });
  });

  it('puts the rules of a keyboard back as they were', async () => {
    store.ownKeyboard('Desk Keyboard');
    hear('CapsLock', 'Escape');
    const done = store.apply();
    await trialBegan();
    await store.keep();
    await done;
    const before = draftOf(store.get());
    store.dropKeyboard('Desk Keyboard');
    expect(count()).toBe(2);
    store.restoreKeyboard('Desk Keyboard');
    expect(count()).toBe(0);
    expect(sameKeymap(draftOf(store.get()), before)).toBe(true);
  });
});

const trialBegan = () => vi.waitFor(() => expect(store.get()).toMatchObject({ busy: false, trial: { profile: 'はじめて' } }));

describe('a step back during a trial', () => {
  it('to the rules before it ends the trial: nobody can keep what is not on the screen', async () => {
    hear('CapsLock', 'Escape');
    void store.apply();
    await trialBegan();
    expect(count()).toBe(0);
    await store.undo();
    await vi.waitFor(() => expect(note()).toContain('前の設定に戻しました'));
    expect(note()).toContain('やり直す');
    expect(store.get().status.trialLeft).toBeNull();
    expect(lab.truth().rules?.keyboards[0]?.rules).toEqual([]);
    expect(count()).toBe(0);
  });

  it('that only takes back what came after leaves the trial alone', async () => {
    hear('CapsLock', 'Escape');
    void store.apply();
    await trialBegan();
    store.unselect();
    hear('A', 'B');
    expect(count()).toBe(1);
    await store.undo();
    expect(count()).toBe(0);
    expect(store.get().status.trialLeft).not.toBeNull();
    expect(lab.truth().rules?.keyboards[0]?.rules).toHaveLength(1);
  });
});

describe('applying while it is paused', () => {
  it('ends the pause for the trial, and the pause comes back with the rules', async () => {
    hear('CapsLock', 'Escape');
    await store.pause();
    void store.apply();
    await trialBegan();
    expect(store.get().status.mode).toBe('remapping');
    await store.back();
    await vi.waitFor(() => expect(note()).toContain('一時停止も、前のとおりです'));
    expect(store.get().status.mode).toBe('paused');
    expect(lab.truth().rules).toBeNull();
  });

  it('ends it for good when the rules are kept', async () => {
    hear('CapsLock', 'Escape');
    await store.pause();
    void store.apply();
    await trialBegan();
    await store.keep();
    await vi.waitFor(() => expect(note()).toContain('使い続けます'));
    expect(store.get().status.mode).toBe('remapping');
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
    void store.undo();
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

describe('what is told ends with what it tells of', () => {
  const begin = () => {
    hear('CapsLock', 'Escape');
    return store.apply();
  };

  it('undo takes the rules on trial from the keyboard, too', async () => {
    const done = begin();
    await trialBegan();
    await store.undo();
    // Not only when the time is up.
    expect(lab.truth().until).toBeNull();
    await done;
    expect(lab.truth().rules?.keyboards[0]?.rules).toEqual([]);
  });

  it('"back to the settings before" goes when something else runs', async () => {
    const done = begin();
    await trialBegan();
    await store.back();
    await done;
    expect(note()).toContain('前の設定に戻しました');
    const { status } = store.get();
    const other = { ...store.get(), status: { ...status, profile: '仕事' } };
    expect(notesOf(other, store.words(), 'page')).toEqual([]);
  });

  it('nothing is said of how long rules stay that somebody else kept', async () => {
    const done = begin();
    await trialBegan();
    await lab.keep();
    await done;
    expect(note()).toBe('試していたルールを使い続けます');
  });

  it('the end of a recording erases the list of what was tried', async () => {
    await store.record(true);
    ['Enter', 'Space'].forEach((k) => lab.typed(k, true));
    await vi.waitFor(() => { if (store.get().status.recording === null) throw new Error('not yet'); }, 3000);
    store.tryKey('A', true);
    store.tryKey('A', false);
    expect(store.get().entries).toHaveLength(1);
    await store.record(false);
    await vi.waitFor(() => { expect(store.get().entries).toHaveLength(0); });
  });
});
