// Before a recording the user holds two keys on the keyboard: a program can ask
// for a recording, but it cannot press a real key. The demo looks at that here;
// in the program the service does (docs/rebuild/21-linux-host.md).

export interface HeldKeys {
  /** Seconds until it is given up. */
  left: () => number;
  key: (code: string, press: boolean) => void;
  stop: () => void;
}

export interface Holding {
  keys: string[];
  /** Milliseconds: how long to hold them, and how long to wait for that. */
  hold: number;
  wait: number;
}

/** `over` is called once, unless stopped before: were the keys held in time? */
export function waitForKeys({ keys, hold, wait }: Holding, before: string[], tell: () => void, over: (held: boolean) => void): HeldKeys {
  const until = performance.now() + wait;
  // The key that pressed the button on the screen does not count.
  const down = new Map(before.map((code) => [code, false]));
  let holding: ReturnType<typeof setTimeout> | undefined;
  const ticking = setInterval(tell, 250);
  const giveUp = setTimeout(() => end(false), wait);

  function stop() {
    clearTimeout(holding);
    clearTimeout(giveUp);
    clearInterval(ticking);
  }

  function end(held: boolean) {
    stop();
    over(held);
  }

  return {
    left: () => Math.max(0, (until - performance.now()) / 1000),
    key: (code, press) => {
      clearTimeout(holding);
      if (press) down.set(code, true);
      else down.delete(code);
      if (down.size === keys.length && keys.every((k) => down.get(k))) holding = setTimeout(() => end(true), hold);
    },
    stop,
  };
}
