// The world behind the screen, for the judge: the files on disk, the keyboards,
// the recorder. It asks the backend itself, never the state of the app.
import { createLab, type Memory, type Remembered, type Truth } from '../../src/backend/lab.ts';
import { createHost } from '../../src/backend/host.ts';
import { readFile, typeWith, writeFile } from '../../src/backend/engine.ts';
import type { Backend } from '../../src/backend/types.ts';
import { addressId, withRule, type Keymap, type KeyName } from '../../src/model/keymap.ts';
import { runScript } from './engine.ts';
import { DESK, fakeHost } from './fake-host.ts';
import type { FakeHost, PlugState } from './fake-host-types.ts';

export const KEYBOARDS = ['Desk Keyboard', 'Travel Keyboard'];
/** Only these are changed, and only these are typed into "try". */
export const KEYS = ['CapsLock', 'A', 'S'];
export const OUTS = ['Escape', 'Delete', 'Tab'];
/** Milliseconds on both sides of every limit used in the tests. */
export const PRESSES = [20, 150, 300];

export interface World {
  backend: Backend;
  truth: () => Truth;
  file: (name: string) => { form: string; text: string } | undefined;
  /** On the desk: into another program, or into the window. */
  type: (key: KeyName, press: boolean) => void;
  editOutside: (name: string, text: string) => void;
  /** What is plugged in, and which of it can be used. */
  desk: () => PlugState[];
  /** The word of the service for what it does; the demo has a few of them. */
  mode: () => string;
  /** Blocks of rules that cannot work here. */
  off: () => string[];
  /** Recordings that were written: where, and how many files beside it. */
  recordings: string[];
  /** Only of the service: it dies and lives, others want plain keys. */
  service: { die: () => void; live: () => void; others: (on: boolean) => void; remappers: (names: string[]) => void; stuck: (keys: string[]) => void; theirs: (program: string | null) => void; wire: FakeHost;
    /** It does not talk to this window, dead or not. */
    dead: () => boolean; fill: () => void; full: () => boolean;
    /** What was set last. */
    runs: () => string[]; held: () => string[] } | null;
}

export const savedAs = (where: string, before: number) => `${where} +${before}`;

const CODES: Record<string, string> = { Enter: 'Enter', Space: 'Space', Pause: 'Pause', CapsLock: 'CapsLock' };

export const WORLDS: Record<string, (stays: boolean) => World> = {
  demo: (stays) => {
    let text: string | null = null;
    const memory: Memory = {
      read: () => (text === null ? null : (JSON.parse(text) as Remembered)),
      write: (now) => {
        text = JSON.stringify(now);
        return true;
      },
    };
    const recordings: string[] = [];
    let beside = 0;
    const give = (name: string) => {
      if (name.includes('before')) beside += 1;
      else [beside] = [0, recordings.push(savedAs(name, beside))];
    };
    const lab = createLab({ runScript, trialSeconds: 0.5, confirm: { hold: 30, wait: 2000 }, give, ...(stays ? { memory } : {}) });
    return {
      backend: lab, truth: lab.truth, recordings, service: null,
      file: (name) => lab.files.get(name),
      type: (key, press) => lab.typed(CODES[key] ?? `Key${key}`, press),
      desk: () => DESK.slice(0, 2), off: () => [],
      mode: () => (lab.truth().paused ? 'paused' : 'remapping'),
      editOutside: lab.editOutside,
    };
  },
  service: () => {
    const wire = fakeHost('はじめて', 0.5);
    const recordings: string[] = [];
    let dead = false;
    let full = false;
    let running: string[] = [];
    let held: string[] = [];
    const save = wire.saveRecording;
    wire.saveRecording = async (recording, before) => {
      const where = await save(recording, before);
      recordings.push(savedAs(where, before.length));
      return where;
    };
    return {
      backend: createHost(wire, { every: 50 }), truth: wire.truth, recordings,
      file: (name) => wire.files.get(name),
      type: wire.type,
      desk: () => wire.desk, off: wire.offNow, mode: wire.mode,
      editOutside: wire.save,
      service: {
        die: () => { dead = true; wire.die(); },
        live: () => { dead = full = false; wire.live(); },
        fill: () => { full = true; wire.fill(); },
        full: () => full && !dead,
        wire,
        others: wire.other,
        remappers: (names) => { running = names; wire.remappers(names); },
        stuck: (keys) => { held = keys; wire.stuck(keys); },
        theirs: wire.theirs,
        runs: () => running,
        held: () => held,
        dead: () => dead || full,
      },
    };
  },
};

/** What the engine sends for one press of `key` on this keyboard. */
export function press(keymap: Keymap, keyboard: string, key: KeyName, ms: number): string {
  const typed = typeWith(keymap, keyboard);
  typed.key(1000, key, true);
  typed.advance(1000 + ms * 1000);
  typed.key(1000 + ms * 1000, key, false);
  const sent = typed.cards()[0]?.sent.join('+') ?? '';
  typed.free();
  return sent;
}

/** Every way to press some of the keys at once: with these milliseconds between
 * them, on both sides of each time for a chord that is used here. */
const TOGETHER: [KeyName[], number[]][] = [
  [['CapsLock', 'A'], [20, 40, 70]], [['A', 'S'], [20, 40, 70]], [['CapsLock', 'S'], [20, 40, 70]], [KEYS, [10, 20, 40]],
];

/** The keys go down one after the other and are held on for a moment. */
export function hit(keymap: Keymap, keyboard: string, keys: KeyName[], gaps: number[], hold = 20) {
  const typed = typeWith(keymap, keyboard);
  let at = 1000;
  keys.forEach((key, i) => {
    at += i ? (gaps[i - 1] ?? 0) * 1000 : 0;
    typed.key(at, key, true);
  });
  typed.advance(at + hold * 1000);
  const held = typed.cards();
  keys.forEach((key) => typed.key(at + hold * 1000, key, false));
  typed.advance(at + hold * 1000 + 9_000_000);
  const cards = typed.cards();
  typed.free();
  return { held, cards };
}

/** What comes of these keys when they are pressed at once; `about`: only of
 * those with this key. */
export const together = (keymap: Keymap, keyboard: string, about?: KeyName): string =>
  TOGETHER.filter(([keys]) => about === undefined || keys.includes(about))
    .flatMap(([keys, all]) => all.map((gap) => hit(keymap, keyboard, keys, keys.slice(1).map(() => gap)).cards.map((c) => `${c.kind} ${c.sent.join('+')}`).join('/'))).join();

const answers = new Map<string, string>();

/** All that these keys can give on this keyboard. */
export function pressAll(keymap: Keymap, keyboard: string): string {
  const id = `${keyboard} ${JSON.stringify(keymap)}`;
  const known = answers.get(id);
  if (known !== undefined) return known;
  // Those that others add are on no picture.
  const added = new Set(keymap.keyboards.flatMap((b) => b.rules).map((r) => r.key).filter((key) => /^F(1[3-9]|2\d)$/.test(key)));
  const others = [...added].sort().map((key) => [key, press(keymap, keyboard, key, 20)].join(' ')).filter((said) => !/^(\S+) \1$/.test(said));
  // One in another set of keys is not pressed: that it is there will do.
  const block = added.size ? keymap.keyboards.find((b) => reaches(keymap, b.match, keyboard)) : undefined;
  others.push(...(block?.rules ?? []).filter((r) => added.has(r.key) && r.when.length).map((r) => JSON.stringify([r.key, r.when, r.action])).sort());
  const all = KEYS.flatMap((key) => PRESSES.map((ms) => press(keymap, keyboard, key, ms))).join() + others.join() + together(keymap, keyboard);
  answers.set(id, all);
  return all;
}

/** Asked of the engine: does a rule in this block reach the keyboard? */
export const reaches = (keymap: Keymap, match: string, keyboard: string) =>
  press(withRule(keymap, { match, when: [], key: 'F13', with: [] }, { do: 'keys', keys: ['F14'] }), keyboard, 'F13', 20) === 'F14';

export const keymapIn = (text: string): Keymap | null => {
  const read = readFile(text);
  return read.good ? read.keymap : null;
};

/** Word for word what a file would say, whichever rule comes first in it. */
export const asFile = (keymap: Keymap): string =>
  writeFile({ keyboards: keymap.keyboards.map((b) => ({ ...b, rules: [...b.rules].sort((a, c) => (addressId({ match: b.match, ...a }) < addressId({ match: b.match, ...c }) ? -1 : 1)) })) });

/** The keys that went down in a recording, and when, by the clock of the page. */
export const pressesIn = (recording: string): { at: number; key: KeyName }[] =>
  recording.split('\n').slice(1).filter(Boolean)
    .map((line) => JSON.parse(line) as [number, number, KeyName, number])
    .flatMap(([at, , key, down]) => (down === 1 ? [{ at, key }] : []));
