import type { Clock } from '../../src/typing/session.ts';

/** A clock that is moved by hand, so that 155 ms are 155 ms. */
export function handClock() {
  let now = 1000;
  let waiting: { at: number; work: () => void }[] = [];
  const clock: Clock = {
    now: () => now,
    after: (ms, work) => {
      const item = { at: now + ms, work };
      waiting.push(item);
      return () => { waiting = waiting.filter((w) => w !== item); };
    },
  };
  const pass = (ms: number) => {
    const until = now + ms;
    for (;;) {
      const next = waiting.filter((w) => w.at <= until).sort((a, b) => a.at - b.at)[0];
      if (!next) break;
      waiting = waiting.filter((w) => w !== next);
      now = next.at;
      next.work();
    }
    now = until;
  };
  return { clock, pass };
}
