// Sets of keys that lead to each other at random, switches taken away here while
// the file got new rules, and answers at random: no new rule goes without having
// been named in a question that somebody answered with "this window's".
import { beforeAll, expect, it } from 'vitest';
import { changesOf, spotOf } from '../../src/backend/changes.ts';
import { readFile } from '../../src/backend/engine.ts';
import type { GoodProfile } from '../../src/backend/types.ts';
import { effective, numbered, switches, type Keymap } from '../../src/model/keymap.ts';
import { chosen, newDoc, reread } from '../../src/store/doc.ts';
import { random } from './random.ts';
import { prepare } from './worker.ts';

beforeAll(prepare);

const LAYERS = ['a', 'b', 'c'];
const SWITCHES = ['Q', 'W', 'E'];
type Below = (most: number) => number;

const section = (layer: string, rows: string[]) => (rows.length ? `[[keyboard.when]]\nlayer = "${layer}"\n[keyboard.when.keys]\n${rows.join('\n')}\n` : '');

function twoFiles(below: Below): [string, string] {
  const line = (key: string) => (below(2) ? `${key} = { tap = "Escape", hold_layer = "${LAYERS[below(3)]}" }` : `${key} = { toggle = "${LAYERS[below(3)]}" }`);
  const root = SWITCHES.filter(() => below(3)).map(line);
  const old = LAYERS.map((_, i) => [...SWITCHES.filter(() => !below(3)).map(line), ...(below(2) ? [`${'HJK'[i]} = "Left"`] : [])]);
  const added = LAYERS.map((_, i) => (below(2) ? [`${'UIO'[i]} = "Down"`] : []));
  const head = `version = 1\n[[keyboard]]\n[keyboard.keys]\n${root.join('\n')}\nZ = "Y"\n`;
  return [head + LAYERS.map((l, i) => section(l, old[i]!)).join(''), head + LAYERS.map((l, i) => section(l, [...old[i]!, ...added[i]!])).join('')];
}

const isWhole = (keymap: Keymap) => numbered(effective(keymap)).length === numbered(keymap).length;

/** The new rules that went without a word; null: these files say nothing. */
function gone(seed: number): string[] | null {
  const next = random(seed);
  const below: Below = (most) => Math.floor(next() * most);
  const [was, now] = twoFiles(below);
  const [before, after] = [readFile(was), readFile(now)];
  if (!before.good || !after.good || !isWhole(before.keymap) || !isWhole(after.keymap)) return null;
  const loaded: GoodProfile = { name: 'x', form: 'toml', good: true, text: was, keymap: before.keymap, places: [], shared: [] } as unknown as GoodProfile;
  const draft = { keyboards: before.keymap.keyboards.map((b) => ({ ...b, rules: b.rules.filter((r) => !switches(r.action) || below(3) > 0) })) };
  let doc = reread({ ...newDoc(loaded), draft }, { ...loaded, text: now, keymap: after.keymap }, null, false);
  if (!doc.conflicts.length) return null;
  const named = new Set<string>();
  while (doc.conflicts.length) {
    const conflict = doc.conflicts[below(doc.conflicts.length)]!;
    const mine = below(2) === 0;
    if (mine && 'unknown' in conflict.there) conflict.there.unknown.forEach((c) => named.add(spotOf(c)));
    doc = chosen(doc, conflict, mine);
  }
  return changesOf(after.keymap, effective(doc.draft))
    .filter((c) => c.what === 'rule' && c.now === null && 'UIO'.includes(c.key) && !named.has(spotOf(c)))
    .map((c) => `${seed}: ${spotOf(c)}`);
}

it('no new rule goes without having been named', () => {
  const all = Array.from({ length: 8000 }, (_, n) => gone(n + 1));
  expect(all.filter((g) => g !== null).length).toBeGreaterThan(500);
  expect(all.flatMap((g) => g ?? [])).toEqual([]);
}, 60_000);
