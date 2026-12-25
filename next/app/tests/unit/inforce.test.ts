// Random work with two keyboards. After every step, what the screen claims to
// be in force is compared with what the engine itself does: an engine of its
// own for each keyboard, fed with the files on disk and with the draft.
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { readFile, typeWith } from '../../src/backend/engine.ts';
import { createHost } from '../../src/backend/host.ts';
import { createLab } from '../../src/backend/lab.ts';
import type { Backend } from '../../src/backend/types.ts';
import { withRule, type Action, type Keymap, type KeyName } from '../../src/model/keymap.ts';
import { runningAction, standing, tryingOf } from '../../src/store/inforce.ts';
import { docOf, draftOf } from '../../src/store/state.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { engineFromDisk, runScript } from './engine.ts';
import { fakeHost } from './fake-host.ts';

beforeAll(engineFromDisk);
beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const KEYS = ['CapsLock', 'A', 'S'];
const OUTS = ['Escape', 'Delete', 'Tab'];
const KEYBOARDS = ['Desk Keyboard', 'Travel Keyboard'];
const PROFILES = ['はじめて', '仕事'];
/** Milliseconds on both sides of every limit used below. */
const PRESSES = [20, 150, 300];
const LIMITS = [100, 200];

const random = (seed: number) => {
  let a = seed;
  return () => {
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
};

/** What the engine sends for one press of `key` on this keyboard. */
function press(keymap: Keymap, keyboard: string, key: KeyName, ms: number): string {
  const typed = typeWith(keymap, keyboard, 'ja');
  typed.key(1000, key, true);
  typed.advance(1000 + ms * 1000);
  typed.key(1000 + ms * 1000, key, false);
  const sent = typed.cards()[0]?.sent.join('+') ?? '';
  typed.free();
  return sent;
}
const pressAll = (keymap: Keymap, keyboard: string) => KEYS.flatMap((key) => PRESSES.map((ms) => press(keymap, keyboard, key, ms))).join();

/** Asked of the engine: does a rule in the block of the picture reach it? */
const reaches = (draft: Keymap, match: string, keyboard: string) =>
  press(withRule(draft, { match, when: [], key: 'F13', with: [] }, { do: 'keys', keys: ['F14'] }), keyboard, 'F13', 20) === 'F14';

interface Desk {
  backend: Backend;
  /** The text of a file on disk now; a trial is on disk while it lasts. */
  text: (name: string) => string;
}

const DESKS: Record<string, () => Desk> = {
  demo: () => {
    const lab = createLab({ runScript, trialSeconds: 0.5 });
    return { backend: lab, text: (n) => lab.files.get(n)?.text ?? '' };
  },
  service: () => {
    const wire = fakeHost('はじめて', 0.5);
    return { backend: createHost(wire, { every: 20 }), text: (n) => wire.files.get(n)?.text ?? '' };
  },
};

const keymapIn = (text: string): Keymap => {
  const read = readFile(text);
  if (!read.good) throw new Error('a broken file was written');
  return read.keymap;
};

/** What a tap gives by this action, and by none. */
const tapOf = (action: Action | null, key: KeyName) => (action?.do === 'keys' ? action.keys.join('+') : action?.do === 'tap_hold' ? action.tap : key);

async function check({ backend, text }: Desk, store: Store) {
  const s = store.get();
  const how = standing(s);
  const using = (await settle(backend.profiles())).find((p) => p.inUse)?.name ?? '';
  const desk = keymapIn(text(using));
  const draft = draftOf(s);
  const users = KEYBOARDS.filter((k) => reaches(draft, s.match, k));
  if (s.status.mode === 'paused') return expect(how.is).toBe('nothing');
  if (using !== s.open) return expect(how).toEqual({ is: 'other', profile: using });
  if (!users.length) return expect(how.is).toBe('unused');
  if (!('who' in how)) throw new Error(`"${how.is}" while ${users.join()} use the picture`);
  const right = users.filter((k) => pressAll(desk, k) === pressAll(draft, k));
  const calm = how.is === 'same' || how.is === 'trial';
  expect(how.who).toEqual(calm ? users : users.filter((k) => !right.includes(k)));
  expect(calm).toBe(right.length === users.length);
  expect(how.is.startsWith('trial')).toBe(s.status.trialLeft !== null);
  for (const key of KEYS) {
    const runs = runningAction(s, key);
    if (calm) expect(runs).toBeNull();
    else if (runs) expect(tapOf(runs.action, key)).toBe(press(desk, how.who[0] ?? '', key, 20));
  }
}

/** Time goes on until the work is done. */
async function settle<T>(work: Promise<T>): Promise<T> {
  await vi.advanceTimersByTimeAsync(60);
  return work;
}

async function type(store: Store, key: KeyName, ms: number) {
  const s = store.get();
  const { keyboard, setting } = tryingOf(s);
  store.tryKey(key, true);
  await vi.advanceTimersByTimeAsync(ms);
  store.tryKey(key, false);
  await vi.advanceTimersByTimeAsync(300);
  const last = store.get().entries.at(-1);
  // The whole draft, on a keyboard of that name: nothing of the try-it field.
  expect(last?.card.sent.join('+')).toBe(press(draftOf(s), keyboard, key, ms));
  if (KEYBOARDS.some((k) => reaches(draftOf(s), s.match, k))) expect(reaches(draftOf(s), s.match, keyboard)).toBe(true);
  expect(last?.setting.match).toBe(s.match);
  const applied = docOf(s)?.applied;
  if (applied && !setting.changed) expect(pressAll(applied, keyboard)).toBe(pressAll(draftOf(s), keyboard));
}

async function work(desk: Desk, seed: number, steps: number, done: Map<string, number>) {
  const next = random(seed);
  const pick = <T>(all: readonly T[]): T => all[Math.floor(next() * all.length)] as T;
  const store = createStore({ backend: desk.backend, prefs: { language: 'ja', theme: 'auto', layout: 'jis' } });
  await settle(store.start());
  const edit = (key: KeyName) => {
    store.select(key);
    store.kind('swap');
    store.fill('out', { keys: [pick(OUTS)] });
  };
  const ACTS: Record<string, () => unknown> = {
    split: () => store.ownKeyboard(pick(KEYBOARDS)),
    drop: () => { const own = draftOf(store.get()).keyboards.filter((b) => b.match !== '*'); if (own.length) store.dropKeyboard(pick(own).match); },
    view: () => store.keyboard(pick(draftOf(store.get()).keyboards).match),
    edit: () => edit(pick(KEYS)),
    hold: () => { edit('A'); store.kind('tap_hold'); store.fill('hold', { keys: ['LCtrl'] }); store.fill('after', { ms: pick(LIMITS) }); },
    print: () => { store.select(pick(KEYS)); store.backToPrinted(); },
    undo: () => store.undo(),
    redo: () => store.redo(),
    start: () => void store.toStart(),
    apply: () => void store.apply(),
    keep: () => (store.get().status.trialLeft === null ? null : void store.keep()),
    back: () => (store.get().status.trialLeft === null ? null : void store.back()),
    over: () => vi.advanceTimersByTimeAsync(700),
    type: () => type(store, pick(KEYS), pick(PRESSES)),
    open: () => void store.open(pick(PROFILES)),
    pause: () => void store.pause(),
    resume: () => void store.resume(),
  };
  // Twice as often: what makes the others interesting.
  const names = [...Object.keys(ACTS), 'edit', 'apply', 'type', 'split', 'view', 'resume'];
  const story: string[] = [];
  for (let i = 0; i < steps; i += 1) {
    const name = pick(names);
    story.push(name);
    try {
      await ACTS[name]?.();
      await vi.advanceTimersByTimeAsync(60);
      expect(store.get().note?.bad ?? false).toBe(false);
      await check(desk, store);
    } catch (error) {
      throw new Error(`seed ${seed}: ${story.join(' ')}`, { cause: error });
    }
    const { is } = standing(store.get());
    done.set(is, (done.get(is) ?? 0) + 1);
  }
}

describe.each(Object.keys(DESKS))('what the screen says is in force: %s', (name) => {
  it('is what the engine does, after any work', async () => {
    const done = new Map<string, number>();
    for (let seed = 1; seed <= 40; seed += 1) await work((DESKS[name] as () => Desk)(), seed, 40, done);
    // The work leads everywhere, or it would prove little.
    for (const is of ['nothing', 'other', 'unused', 'same', 'trial', 'changes', 'trialOther']) expect(done.get(is) ?? 0, is).toBeGreaterThan(15);
  }, 240_000);
});
