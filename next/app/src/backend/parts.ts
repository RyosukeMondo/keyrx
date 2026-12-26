// A recording that goes on when the rules change: a part for each set of rules,
// as `next/host/src/memory.rs` keeps it for the service.
import type { Keymap, KeyName } from '../model/keymap.ts';
import { keepTyping, type Kept } from './engine.ts';

/** Microseconds; both as in `memory.rs`. */
const AGE = 120_000_000;
const CHANGES = 8;

/** Times are microseconds: of the page, or in the part from its own beginning. */
export interface Part<T> {
  keymap: Keymap;
  /** What else is known of those rules. */
  of: T;
  recording: (masked: boolean) => string;
  inTheMiddle: boolean;
  /** Its first key, of the page. */
  began: number;
  /** Until when it is known what happened, of the page. */
  until: number;
  /** Other rules came after it. */
  over: boolean;
}

export interface Parts<T> {
  key: (at: number, key: KeyName, press: boolean) => void;
  rulesChanged: (at: number, keymap: Keymap, of: T) => void;
  /** Forgets what is too old by now. */
  passes: (at: number) => void;
  count: () => number;
  /** Oldest first; the last one is of the rules that run. */
  parts: () => Part<T>[];
  free: () => void;
}

interface Own<T> {
  keeper: Kept;
  keymap: Keymap;
  of: T;
  last: number | null;
  until: number;
}

/** From the first event to the last one, as they are written. */
function lengthOf(recording: string): number {
  const last = recording.split('\n').filter(Boolean).slice(1).at(-1);
  return last === undefined ? 0 : (JSON.parse(last) as [number])[0];
}

/** For a keyboard called `name`, with these rules. */
export function keepParts<T>(name: string, at: number, keymap: Keymap, of: T): Parts<T> {
  const own = (time: number, rules: Keymap, about: T): Own<T> => ({ keeper: keepTyping(rules, name, time), keymap: rules, of: about, last: null, until: time });
  let now = own(at, keymap, of);
  let before: Own<T>[] = [];
  const all = () => [...before, now];
  const drop = (gone: Own<T>[]) => {
    gone.forEach((part) => part.keeper.free());
    before = before.filter((part) => !gone.includes(part));
  };

  return {
    key: (time, key, press) => {
      now.keeper.key(time, key, press);
      [now.last, now.until] = [time, time];
    },
    rulesChanged: (time, rules, about) => {
      now.until = time;
      if (now.last === null) now.keeper.free();
      else before.push(now);
      now = own(time, rules, about);
      drop(before.slice(0, -CHANGES));
    },
    passes: (time) => {
      now.until = Math.max(now.until, time);
      drop(before.filter((part) => (part.last ?? 0) + AGE < time));
      all().forEach((part) => part.keeper.passes(time));
    },
    count: () => all().reduce((sum, part) => sum + part.keeper.count(), 0),
    parts: () => all().map((part) => {
      const last = part.last ?? part.until;
      return { keymap: part.keymap, of: part.of, recording: part.keeper.recording, inTheMiddle: part.keeper.inTheMiddle(), began: last - lengthOf(part.keeper.recording(false)), until: part.until, over: part !== now };
    }),
    free: () => all().forEach((part) => part.keeper.free()),
  };
}

/** Whether a recording has a key: its first line is none. */
export const hasKeys = (recording: string): boolean => recording.split('\n').filter(Boolean).length > 1;
