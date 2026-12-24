// The try-it field: real keys through the real engine, with the changes that
// are not applied yet. What was typed stays when the rules change.
import type { Card } from '../backend/types.ts';
import { typeWith, type Typed } from '../backend/engine.ts';
import type { Keymap, KeyName } from '../model/keymap.ts';
import type { Language } from '../words/words.ts';

export interface Session {
  key: (key: KeyName, press: boolean) => void;
  releaseAll: () => void;
  /** Other rules, another keyboard or another language; typing is kept. */
  use: (keymap: Keymap, keyboard: string, language: Language) => void;
  /** The same typing under other rules. */
  compare: (keymap: Keymap) => Card[];
  forget: () => void;
}

export interface Heard {
  cards: Card[];
  down: KeyName[];
}

export interface Clock {
  /** Milliseconds. */
  now: () => number;
  after: (ms: number, work: () => void) => () => void;
}

export const realClock: Clock = {
  now: () => performance.now(),
  after: (ms, work) => {
    const timer = setTimeout(work, ms);
    return () => clearTimeout(timer);
  },
};

export function startSession(start: { keymap: Keymap; keyboard: string; language: Language }, heard: (h: Heard) => void, clock = realClock): Session {
  let typed: Typed = typeWith(start.keymap, start.keyboard, start.language);
  let stop: (() => void) | null = null;
  const down = new Set<KeyName>();
  // Whole microseconds that never go back.
  let last = 0;
  const now = () => (last = Math.max(last, Math.round(clock.now() * 1000)));

  function changed() {
    stop?.();
    stop = null;
    const due = typed.due();
    if (due !== undefined) {
      stop = clock.after(Math.max(0, due / 1000 - clock.now()) + 1, () => {
        typed.advance(now());
        changed();
      });
    }
    heard({ cards: typed.cards(), down: [...down] });
  }

  const session: Session = {
    key(key, press) {
      if (press === down.has(key)) return;
      if (press) down.add(key);
      else down.delete(key);
      typed.key(now(), key, press);
      changed();
    },
    releaseAll: () => [...down].forEach((key) => session.key(key, false)),
    use(keymap, keyboard, language) {
      session.releaseAll();
      const recording = typed.recording(false);
      const next = typeWith(keymap, keyboard, language);
      next.load(recording, now());
      typed.free();
      typed = next;
      changed();
    },
    compare: (keymap) => typed.cardsWith(keymap),
    forget() {
      session.releaseAll();
      typed.forget();
      changed();
    },
  };
  return session;
}
