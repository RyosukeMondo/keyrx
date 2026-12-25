import { beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { readFile } from '../../src/backend/engine.ts';
import { createLab, type LabBackend } from '../../src/backend/lab.ts';
import { addressAt, ruleAt, sameKeymap, type Term } from '../../src/model/keymap.ts';
import { actionAt, docOf, draftOf, inUse, pendingIn } from '../../src/store/state.ts';
import { standing } from '../../src/store/inforce.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { handClock } from './clock.ts';
import { engineFromDisk, runScript } from './engine.ts';

beforeAll(engineFromDisk);

let store: Store;
let lab: LabBackend;
let pass: (ms: number) => void;
const held: Term[] = [{ is: 'layer', layer: 'hold_Space', on: true }];
const standingIs = (...[s]: Parameters<typeof standing>) => standing(s).is;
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
    expect(actionAt(store.get(), 'F3')).toEqual({ do: 'once', modifier: 'LShift', within: 0, after: 200 });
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

  it('can be taken back and done again, until something else is changed', () => {
    hear('CapsLock', 'Escape');
    const done = draftOf(store.get());
    store.undo();
    store.redo();
    expect(draftOf(store.get())).toBe(done);
    store.undo();
    store.unselect();
    hear('A', 'B');
    store.redo();
    expect([actionAt(store.get(), 'CapsLock'), count()]).toEqual([null, 1]);
  });

  it('of a new keyboard begin with what it uses, not with what is on view', () => {
    store.ownKeyboard('Desk Keyboard');
    hear('CapsLock', 'Escape');
    store.ownKeyboard('Travel Keyboard');
    expect(store.get().match).toBe('Travel Keyboard');
    expect(actionAt(store.get(), 'CapsLock')).toBeNull();
  });

  it('go back to the start in one step, which can be undone', async () => {
    hear('CapsLock', 'Escape');
    const first = store.apply();
    await vi.waitFor(() => expect(store.get().status.trialLeft).not.toBeNull());
    await store.keep();
    await first;
    // Nobody has to press "keep": printed keys lock nobody out.
    await store.toStart();
    expect(store.get()).toMatchObject({ status: { trialLeft: null }, busy: false });
    expect(store.get().note?.text).toBe('どのキーも刻印どおりに戻しました');
    expect(lab.files.get('はじめて')?.text).not.toContain('Escape');
    expect(standingIs(store.get())).toBe('same');
    store.undo();
    expect(actionAt(store.get(), 'CapsLock')).toEqual({ do: 'keys', keys: ['Escape'] });
    expect(standingIs(store.get())).toBe('changes');
    // Nor for rules that were kept before.
    await store.apply();
    expect(lab.files.get('はじめて')?.text).toContain('Escape');
    expect(standingIs(store.get())).toBe('same');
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

describe('what works on the keyboard', () => {
  it('is told for changes, a trial, another profile and a pause', async () => {
    const now = () => standingIs(store.get());
    expect(now()).toBe('same');
    hear('CapsLock', 'Escape');
    expect(now()).toBe('changes');
    const trial = store.apply();
    await vi.waitFor(() => expect(now()).toBe('trial'));
    await trial;
    // Nobody kept it: the picture has the change, the keyboard has not.
    expect(now()).toBe('changes');
    await store.open('仕事');
    expect(now()).toBe('other');
    await store.open('はじめて');
    await store.pause();
    expect(now()).toBe('nothing');
  });

  it('is the old text of a file that was saved elsewhere, until it is applied', async () => {
    lab.editOutside('はじめて', 'version = 1\n[[keyboard]]\n[keyboard.keys]\nA = "B"\n');
    await vi.waitFor(() => expect(actionAt(store.get(), 'A')).not.toBeNull());
    expect(standingIs(store.get())).toBe('file');
    const trial = store.apply();
    await vi.waitFor(() => expect(store.get().status.trialLeft).not.toBeNull());
    await vi.waitFor(() => expect(store.get().busy).toBe(false));
    await store.keep();
    await trial;
    expect(standingIs(store.get())).toBe('same');
  });
});

describe('what the sentence does not show', () => {
  const SEVERAL = { do: 'tap_hold', tap: 'A', hold: { key: 'LShift' }, after: 200, typing: 'other_hand', pause: 0 };
  const saved = () => {
    const read = readFile(lab.files.get('同時押し')?.text ?? '');
    if (!read.good) throw new Error('the file is wrong');
    return read.keymap;
  };
  const save = async () => {
    const done = store.apply();
    await vi.waitFor(() => expect(store.get().status.trialLeft).not.toBeNull());
    await vi.waitFor(() => expect(store.get().busy).toBe(false));
    await store.keep();
    await done;
  };
  beforeEach(() => store.open('同時押し'));

  it('is still in the file after one blank was changed: pause, after, hands, chords', async () => {
    const before = saved();
    store.select('F');
    store.fill('hold', { keys: ['LAlt'] });
    store.select('RShift');
    store.fill('within', { ms: 900 });
    await save();
    const after = saved();
    expect(ruleAt(after, { match: '*', when: [], key: 'F', with: [] })?.action)
      .toEqual({ do: 'tap_hold', tap: 'F', hold: { key: 'LAlt' }, after: 220, typing: 'decides', pause: 150 });
    expect(ruleAt(after, { match: '*', when: [], key: 'RShift', with: [] })?.action)
      .toEqual({ do: 'once', modifier: 'LShift', within: 900, after: 400 });
    // Put back by hand, everything else is as it was.
    store.select('F');
    store.fill('hold', { keys: ['LCtrl'] });
    store.select('RShift');
    store.fill('within', { ms: 0 });
    expect(sameKeymap(draftOf(store.get()), before)).toBe(true);
    expect(after.keyboards[0]).toMatchObject({ chord_within: 60, hands: before.keyboards[0]?.hands });
  });

  it('is not a rule of the first key of a chord', async () => {
    const chord = { match: '*', when: [], key: 'J', with: ['K'] };
    const escape = { do: 'keys', keys: ['Escape'] };
    expect(actionAt(store.get(), 'J')).toBeNull();
    hear('J', 'B');
    expect(count()).toBe(1);
    expect(ruleAt(draftOf(store.get()), chord)?.action).toEqual(escape);
    expect(ruleAt(draftOf(store.get()), { ...chord, key: 'K', with: ['J'] })?.action).toEqual(escape);
    await save();
    expect(ruleAt(saved(), chord)?.action).toEqual(escape);
    expect(ruleAt(saved(), { ...chord, with: [] })?.action).toEqual({ do: 'keys', keys: ['B'] });
    store.select('J');
    store.backToPrinted();
    expect(ruleAt(draftOf(store.get()), chord)?.action).toEqual(escape);
    expect(store.get().docs['同時押し']?.draft.keyboards[0]?.rules.some((r) => r.key === 'J' && !r.with.length)).toBe(false);
  });

  it('goes along when a keyboard gets rules of its own, and hands stay when all rules go', () => {
    const [every] = draftOf(store.get()).keyboards;
    store.ownKeyboard('Travel Keyboard');
    expect(draftOf(store.get()).keyboards[0]).toEqual({ ...every, match: 'Travel Keyboard' });
    store.undo();
    void store.toStart();
    expect(draftOf(store.get()).keyboards).toEqual([{ ...every, rules: [] }]);
  });

  it('can be changed: the other hand and the pause', () => {
    store.select('A');
    expect(actionAt(store.get(), 'A')).toEqual(SEVERAL);
    store.fill('pause', { ms: 120 }, true);
    store.fill('typing', { typing: 'ignored' });
    expect(actionAt(store.get(), 'A')).toEqual({ ...SEVERAL, typing: 'ignored', pause: 120 });
  });

  it('leads from a reason to the chord, and begins to change nothing there', () => {
    store.look([]);
    store.tryKey('J', true); pass(10);
    store.tryKey('K', true); pass(30);
    store.tryKey('J', false); store.tryKey('K', false); pass(300);
    const [j, k] = store.get().entries;
    expect([j?.card.sent, k?.card.sent]).toEqual([['Escape'], []]);
    const at = k && addressAt(k.keymap, k.card.rule);
    expect(at).toMatchObject({ key: 'J', with: ['K'] });
    if (at) store.lookAt(at);
    expect(store.get()).toMatchObject({ selected: 'J', lit: ['J', 'K'], editing: { slot: null } });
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
    expect(offer).toMatchObject({ key: 'Space', held: 155, to: 130, want: 'hold', tap: 'Space', effect: { was: ['Space', 'H'], then: ['Left'] }, others: [] });
    if (offer) store.acceptOffer(offer);
    expect(actionAt(store.get(), 'Space', [])).toMatchObject({ after: 130 });
    expect(store.get().entries.map((e) => e.card.sent)).toEqual([['Space'], ['H']]);
    expect(store.get().entries.map((e) => e.now.sent)).toEqual([[], ['Left']]);
  });

  it('says which other tries an offer would change, and to what', () => {
    spaceAndH();
    roll(155);
    const first = store.get().offer;
    if (first) store.acceptOffer(first);
    store.tryKey('Space', true); pass(150);
    store.tryKey('Space', false); pass(300);
    expect(store.get().offer).toMatchObject({
      want: 'tap', held: 150,
      effect: { was: [], then: ['Space'] },
      others: [{ held: 155, was: ['Left'], then: ['Space', 'H'] }],
    });
  });

  it('would rather leave little room than change another try', () => {
    spaceAndH();
    store.tryKey('Space', true); pass(142);
    store.tryKey('Space', false); pass(300);
    roll(155);
    // 130 would take away the space that was typed with 142 ms.
    expect(store.get().offer).toMatchObject({ want: 'hold', to: 150, others: [] });
  });

  it('names the setting of each verdict, and offers nothing for the typing of another', async () => {
    spaceAndH();
    roll(155);
    expect(store.get().entries.map((e) => e.setting)).toMatchObject([{ profile: 'はじめて', changed: true }, { profile: 'はじめて', changed: true }]);
    await store.open('vim');
    await store.copyScript('vim', 'vim-copy');
    expect(store.get().entries[0]?.setting.profile).toBe('はじめて');
    expect(store.get().offer).toBeNull();
    roll(155);
    expect(store.get().entries.map((e) => e.setting.profile)).toEqual(['はじめて', 'はじめて', 'vim-copy', 'vim-copy']);
    expect(store.get().offer).toMatchObject({ id: 2, others: [] });
  });

  it('leads from a reason to its rule', () => {
    spaceAndH();
    roll(300);
    const h = store.get().entries[1];
    const at = h && addressAt(h.keymap, h.card.rule);
    expect(at).toEqual({ match: '*', when: held, key: 'H', with: [] });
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
