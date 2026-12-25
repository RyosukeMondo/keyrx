// What the screen says is true. The whole window is drawn after every step of
// random work, and each text that claims something about the state is judged by
// the world itself: the engine, the files, the recorder. The list of the claims
// is `claims.ts`; the document `docs/rebuild/26-app.md` has it for readers.
import { readFileSync } from 'node:fs';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { CLAIMS, ELSEWHERE, kindsOf } from './claims.ts';
import { random } from './random.ts';
import { allPaths } from './spoken.ts';
import { pass, prepare, Worker } from './worker.ts';
import { WORLDS } from './world.ts';

beforeAll(prepare);
beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

it('every text is a claim with a judge, a label, or tested by name elsewhere', () => {
  const wrong = allPaths().map((path) => [path, ...kindsOf(path)]).filter((kinds) => kinds.length !== 2);
  expect(wrong).toEqual([]);
  for (const file of new Set(Object.values(ELSEWHERE))) expect(readFileSync(new URL(`../${file}`, import.meta.url), 'utf8').length).toBeGreaterThan(0);
});

it('the document names every claim', () => {
  const doc = readFileSync(new URL('../../../../docs/rebuild/26-app.md', import.meta.url), 'utf8');
  expect(Object.keys(CLAIMS).filter((path) => !doc.includes(`\`${path}\``))).toEqual([]);
});

/** What random work comes to too seldom. */
const OPENINGS = [
  ['edit', 'apply', 'keep', 'start', 'undo', 'apply'],
  ['edit', 'pause', 'apply', 'back', 'list', 'dropAll'],
  ['edit', 'pause', 'apply', 'over'],
  ['record', 'desk', 'save', 'desk', 'long', 'stop'],
  ['edit', 'undo', 'redo', 'split', 'list', 'apply', 'pause'],
  ['open', 'record', 'save', 'pauseKey'],
  ['edit', 'apply', 'undo', 'redo', 'choose', 'ear'],
  ['split', 'split', 'split', 'view', 'apply', 'view', 'remapper', 'list', 'anyway', 'view'],
  ['hold', 'apply', 'keep', 'limit', 'limit'],
  ['split', 'edit', 'apply', 'keep', 'drop', 'list', 'between'],
  ['vim', 'apply', 'keep', 'copyAsk', 'copy', 'resume', 'vim', 'file'],
  ['record', 'desk', 'ten', 'record', 'save', 'ten'],
  ['record', 'desk', 'near', 'renew', 'near', 'desk', 'renew', 'near', 'renew'],
  ['edit', 'apply', 'keep', 'outside', 'outside', 'pause'],
  ['stop', 'theirs', 'theirs', 'theirs', 'stopTheirs'],
  ['pause', 'edit', 'remapper', 'keyboards', 'apply', 'keyboards', 'stuck'],
];

/** Never on the screen in this world. */
const NOT_IN: Record<string, string[]> = {
  demo: ['top.plainKeys', 'top.offline', 'top.full', 'notices.full', 'running.offline', 'record.others', 'record.stopOther', 'record.holdNotice', 'trial.lasts.service', 'script.opened', 'trial.titleStopped', 'record.refused.stopped',
    'top.standingBy', 'top.anyway', 'top.resumeWith', 'running.standingBy', 'bar.useEnds', 'bar.useWaits', 'keyboards.nowStandingBy', 'problems.standingBy', 'notices.stuck'],
  service: ['trial.lasts.page', 'trial.lasts.nothing', 'demo.keeps', 'demo.keepsNot', 'script.shown'],
};
/** A dialog that cannot be opened without rules, and keys together, which this
 * work does not have: tested below. */
const SELDOM = ['start.leadNone', 'chords.within'];

describe.each(Object.keys(WORLDS))('what the window says is true: %s', (name) => {
  it('after every step of any work', async () => {
    const count = new Map<string, number>();
    const make = WORLDS[name];
    if (!make) throw new Error(name);
    for (let seed = 1; seed <= 54; seed += 1) {
      const next = random(seed);
      const worker = new Worker(make(seed % 3 > 0), next);
      void worker.store.start();
      await pass(100);
      worker.see('begin', worker.world.truth());
      const names = [...Object.keys(worker.acts), 'edit', 'edit', 'apply', 'apply', 'keep', 'resume', 'record', 'desk', 'open', 'live', 'keyboards'];
      const story: string[] = [];
      for (let i = 0; i < 48; i += 1) {
        const act = OPENINGS[seed % OPENINGS.length]?.[i] ?? worker.pick(names);
        story.push(act);
        await worker.step(act);
        const lies = worker.lies(count);
        if (lies.length > 0) throw new Error(`seed ${seed}: ${story.join(' ')}\n${lies.join('\n')}`);
      }
    }
    if (process.env['KEYRX_COUNT']) console.log(name, Object.fromEntries([...count].sort()));
    // The work leads to every claim, or it would prove little.
    expect(Object.keys(CLAIMS).filter((path) => !count.has(path) && !NOT_IN[name]?.includes(path) && !SELDOM.includes(path)), `not seen: ${name}`).toEqual([]);
  }, 600_000);
});
