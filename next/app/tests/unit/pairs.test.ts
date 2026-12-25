// Every two kinds of state together, whichever came first, and what the window
// says of them (`claims.ts`). `truth.test.ts` has more of them at a time.
import { appendFileSync } from 'node:fs';
import { afterEach, beforeAll, beforeEach, expect, it, vi } from 'vitest';
import { LOOKS, pairs, WAYS } from './pairs.ts';
import { random } from './random.ts';
import { stateOf, Together } from './states.ts';
import { pass, prepare, Worker } from './worker.ts';
import { WORLDS, type World } from './world.ts';

beforeAll(prepare);
beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

const REPORT = process.env['KEYRX_REPORT'];

it('every two states can meet, and all that is said of them is true', async () => {
  const together = new Together();
  const found = new Map<string, { times: number; first: string }>();
  for (const [first, then] of pairs()) {
    const worker = new Worker((WORLDS['service'] as (stays: boolean) => World)(true), random(7));
    void worker.store.start();
    await pass(100);
    worker.see('begin', worker.world.truth());
    worker.lost('begin', false);
    const look = (what: string) => {
      together.add(stateOf(worker));
      const lost = worker.lost(what, worker.aside);
      for (const lie of [...worker.lies(new Map()), ...lost]) {
        const story = `${lie} | ${first}, then ${then}, at "${what}" | ${JSON.stringify(stateOf(worker))}`;
        if (REPORT === undefined) throw new Error(story);
        const kind = lie.replace(/:.*/s, '');
        found.set(kind, { times: (found.get(kind)?.times ?? 0) + 1, first: found.get(kind)?.first ?? story });
      }
    };
    worker.afterStep = look;
    await WAYS[first]?.(worker);
    await WAYS[then]?.(worker);
    for (const way of LOOKS) await way(worker);
  }
  const { pairs: count, missed, impossible } = together.report();
  if (REPORT !== undefined) {
    appendFileSync(REPORT, [`pairs: ${count - missed.length} of ${count}; never: ${missed.join(', ')}; impossible: ${impossible.join(', ')}`, ...[...found].map(([kind, { times, first }]) => `FOUND pairs ${times}x ${kind}\n   ${first}`)].join('\n') + '\n');
    return;
  }
  expect(impossible, 'said to be impossible').toEqual([]);
  expect(missed, 'never came together').toEqual([]);
}, 600_000);
