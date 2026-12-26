// What the screen says is true. The whole window is drawn after every step of
// random work, and each text that claims something about the state is judged by
// the world itself: the engine, the files, the recorder. The list of the claims
// is `claims.ts`; the document `docs/rebuild/26-app.md` has it for readers.
import { appendFileSync, readFileSync } from 'node:fs';
import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from 'vitest';
import { CLAIMS } from './claims.ts';
import { ELSEWHERE, kindsOf } from './texts.ts';
import { random } from './random.ts';
import { allPaths } from './spoken.ts';
import { stateOf, Together } from './states.ts';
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
  ['recording', 'desk', 'near', 'renewLate', 'renewAsk', 'near', 'renew', 'near', 'desk', 'renew'],
  ['recording', 'desk', 'away'],
  ['onlyDesk', 'view', 'apply', 'keep', 'deskFails'],
  ['edit', 'apply', 'keep', 'outside', 'outside', 'pause'],
  ['stop', 'theirs', 'theirs', 'theirs', 'stopTheirs'],
  ['layer', 'pad', 'pad', 'pad', 'pad', 'pause', 'pad', 'ask'],
  ['work', 'pause', 'edit', 'apply'],
  ['onlyDesk', 'keyboards', 'apply', 'keep', 'keyboards', 'alikeOn'],
  ['pair', 'pairOpen', 'within', 'list', 'apply', 'keep', 'pairMove', 'undo', 'pairOff', 'list'],
  ['pairLate', 'hit', 'pairAll', 'pairOpen', 'gather', 'apply'],
  ['pairRolled', 'hit', 'pairAll', 'hit', 'pairOpen', 'gather', 'gather', 'gather'],
  ['edit', 'noneWorks', 'spoil', 'profiles', 'whole', 'outside', 'noneIn', 'keyboards'],
  ['pause', 'edit', 'remapper', 'keyboards', 'apply', 'keyboards', 'stuck'],
  // Others at the same file.
  ['here', 'seen', 'takeOut', 'apply', 'keep', 'edit', 'remark', 'seen'],
  ['here', 'here', 'takeOut', 'list', 'apply', 'here', 'keep'],
  ['edit', 'here', 'apply', 'remark', 'here', 'back', 'apply', 'keep'],
  ['clash', 'takeHere', 'apply', 'keep', 'clash', 'takeFile', 'seen'],
  ['edit', 'secondTries', 'here', 'apply', 'over', 'apply', 'keep'],
  ['edit', 'second', 'apply', 'second', 'keep', 'second', 'secondTries', 'over'],
  ['remapper', 'anyway', 'choose', 'pause', 'resume', 'here'],
  ['work', 'edit', 'ask', 'start', 'back', 'undo'],
  ['choose', 'pad', 'second', 'second', 'unselect', 'goes', 'edit', 'live'],
];

/** Never on the screen in this world. */
const NOT_IN: Record<string, string[]> = {
  demo: ['running.also', 'running.unknown', 'notices.offline', 'trial.ended.other', 'top.failed', 'top.notCounted', 'top.keysLost', 'notices.service', 'top.leftAlone', 'running.noKeyboard', 'running.failing', 'keyboards.unknown', 'problems.noKeyboard', 'notices.failed', 'top.plainKeys', 'top.noKeyboard', 'top.emergency', 'top.crashed', 'top.unused', 'keyboards.none', 'keyboards.notTaken', 'notices.off', 'record.because.away', 'record.refused.away', 'top.offline', 'top.full', 'notices.full', 'running.offline', 'record.others', 'record.stopOther', 'record.holdNotice', 'trial.lasts.service', 'script.opened', 'record.refused.stopped',
    'top.standingBy', 'top.anyway', 'top.resumeWith', 'running.standingBy', 'bar.useEnds', 'bar.useWaits', 'keyboards.nowStandingBy', 'problems.standingBy', 'notices.stuck'],
  service: ['trial.lasts.page', 'trial.lasts.nothing', 'demo.keeps', 'demo.keepsNot', 'script.shown'],
};
/** A dialog that cannot be opened without rules: tested below. */
const SELDOM = ['start.leadNone'];

/** Where to write all that is found, instead of failing at the first. */
const REPORT = process.env['KEYRX_REPORT'];
const FIRST = Number(process.env['KEYRX_FIRST'] ?? 1);
const SOME = Number(process.env['KEYRX_SEEDS'] ?? 0);
const SEEDS: Record<string, number> = { demo: SOME || 40, service: SOME || 60 };

describe.each(Object.keys(WORLDS))('what the window says is true: %s', (name) => {
  it('after every step of any work, and no step loses a change', async () => {
    const count = new Map<string, number>();
    const together = new Together();
    /** Only with `KEYRX_REPORT`: each kind of mistake, how often, and the first story. */
    const found = new Map<string, { times: number; first: string }>();
    const make = WORLDS[name];
    if (!make) throw new Error(name);
    for (let seed = FIRST; seed <= (SEEDS[name] ?? 0); seed += 1) {
      const next = random(seed);
      const worker = new Worker(make(seed % 3 > 0), next);
      void worker.store.start();
      await pass(100);
      worker.see('begin', worker.world.truth());
      worker.lost('begin');
      const names = [...Object.keys(worker.acts), 'edit', 'edit', 'apply', 'apply', 'keep', 'resume', 'record', 'desk', 'open', 'live', 'live', 'whole', 'whole', 'keyboards', 'pad'];
      const story: string[] = [];
      for (let i = 0; i < 48; i += 1) {
        const act = OPENINGS[seed % OPENINGS.length]?.[i] ?? worker.pick(names);
        story.push(act);
        await worker.step(act);
        const lost = worker.lost(act);
        const lies = [...worker.lies(count), ...lost];
        if (worker.s.open !== null) together.add(stateOf(worker));
        if (lies.length > 0 && REPORT === undefined) throw new Error(`seed ${seed}: ${story.join(' ')}\n${JSON.stringify(stateOf(worker))}\n${lies.join('\n')}`);
        for (const lie of lies) {
          const kind = lie.replace(/:.*/s, '');
          const old = found.get(kind);
          found.set(kind, { times: (old?.times ?? 0) + 1, first: old?.first ?? `${lie} | seed ${seed}: ${story.join(' ')} | ${JSON.stringify(stateOf(worker))}` });
        }
      }
    }
    const { pairs, missed, impossible } = together.report();
    if (REPORT !== undefined) {
      const lines = [`${name}: ${pairs - missed.length} of ${pairs} pairs of states; never: ${missed.join(', ')}; impossible: ${impossible.join(', ')}`, `${name}: ${JSON.stringify(Object.fromEntries([...count].sort()))}`];
      appendFileSync(REPORT, [...lines, ...[...found].map(([kind, { times, first }]) => `FOUND ${name} ${times}x ${kind}\n   ${first}`)].join('\n') + '\n');
      return;
    }
    // The work leads to every claim, or it would prove little; not if somebody
    // asked for fewer seeds.
    if (!SOME) expect(Object.keys(CLAIMS).filter((path) => !count.has(path) && !NOT_IN[name]?.includes(path) && !SELDOM.includes(path)), `not seen: ${name}`).toEqual([]);
    expect(impossible, 'said to be impossible').toEqual([]);
  }, 1_200_000);
});
