// What the person in front of the window does with keys pressed together.
import { draftOf } from '../../src/store/state.ts';
import { screenOf } from './spoken.ts';
import { pass, type Worker } from './worker.ts';
import { KEYS, OUTS } from './world.ts';

/** With 50 when nobody says anything. */
const WITHINS = [30, 90];
const GAPS = [20, 40, 70, 100];

/** Chooses these keys: for a new rule, or for the one on view. */
function gather({ store }: Worker, keys: readonly string[], anew = true) {
  if (anew) store.unselect();
  store.gather(true);
  for (const key of store.get().gathering ?? []) if (!keys.includes(key)) store.pick(key);
  for (const key of keys) if (!store.get().gathering?.includes(key)) store.pick(key);
}

export function pair(w: Worker, keys: readonly string[], out = w.pick(OUTS)) {
  gather(w, keys);
  w.store.gathered();
  w.store.kind('swap');
  w.store.fill('out', { keys: [out] });
}

const two = (w: Worker): string[] => { const out = w.pick(KEYS); return KEYS.filter((k) => k !== out); };

/** One that is there already. */
function openPair(w: Worker): boolean {
  const { match } = w.s;
  const rules = draftOf(w.s).keyboards.find((b) => b.match === match)?.rules.filter((r) => r.with.length) ?? [];
  if (rules.length) w.store.lookAt({ match, ...w.pick(rules) });
  return rules.length > 0;
}

/** Pressed in the try-it field one after the other, all down in the end. */
async function hit(w: Worker, keys: string[], gap: number, inText: boolean) {
  if (!screenOf(w.store).html.includes('id="pad"')) return;
  void w.store.listens('pad', true);
  await pass(1040);
  const down = (key: string, press: boolean) => {
    // The page and the service both get to see it.
    if (press) w.log.tries.push(w.judgedBy());
    w.world.type(key, press);
    w.store.tryKey(key, press);
  };
  const before = KEYS.find((k) => !keys.includes(k));
  if (inText && before) { down(before, true); await pass(20); down(before, false); await pass(120); }
  w.log.hits.push({ keys, step: gap });
  for (const [i, key] of keys.entries()) { if (i) await pass(gap); down(key, true); }
  await pass(20);
  for (const key of keys) down(key, false);
  await pass(600);
}

async function nearly(w: Worker, within: number, inText: boolean) {
  pair(w, ['A', 'S']);
  w.store.within(w.s.match, within);
  await pass(20);
  await hit(w, ['A', 'S'], 70, inText);
}

export const chordActs = (w: Worker): Record<string, () => unknown> => ({
  pair: () => pair(w, two(w)),
  pairAll: () => pair(w, KEYS),
  pairOpen: () => openPair(w),
  pairOff: () => { if (openPair(w)) w.store.backToPrinted(); },
  pairMove: () => { if (openPair(w)) { gather(w, two(w), false); w.store.gathered(); } },
  /** Left open, with keys that have a rule or not, or too few. */
  gather: () => gather(w, w.pick([two(w), two(w), KEYS, KEYS.slice(0, 1)])),
  within: () => w.store.within(w.s.match, w.pick(WITHINS)),
  hit: () => hit(w, w.pick([two(w), two(w), [...KEYS]]), w.pick(GAPS), w.next() < 0.5),
  pairLate: () => nearly(w, 30, false),
  pairRolled: () => nearly(w, 90, true),
});
