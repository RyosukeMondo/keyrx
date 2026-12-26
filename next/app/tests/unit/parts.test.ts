// The parts of a recording in the page: what is dropped, and when.
import { beforeAll, expect, it } from 'vitest';
import { keepParts } from '../../src/backend/parts.ts';
import { emptyKeymap } from '../../src/model/keymap.ts';
import { prepare } from './worker.ts';

beforeAll(prepare);

const SECOND = 1_000_000;
const typing = () => {
  const kept = keepParts('Desk Keyboard', 0, emptyKeymap(), 'first');
  const tap = (at: number) => { kept.key(at, 'A', true); kept.key(at + 1000, 'A', false); };
  return { kept, tap, change: (at: number, of: string) => kept.rulesChanged(at, emptyKeymap(), of), names: () => kept.parts().map((part) => part.of) };
};

it('rules under which nothing was typed leave no part, and count for none', () => {
  const { tap, change, names, kept } = typing();
  tap(SECOND);
  for (let i = 0; i < 12; i += 1) change((i + 2) * SECOND, `empty ${i}`);
  expect(names()).toEqual(['first', 'empty 11']);
  kept.free();
});

it('a part goes when its last key is older than two minutes', () => {
  const { tap, change, names, kept } = typing();
  tap(SECOND);
  change(2 * SECOND, 'second');
  tap(3 * SECOND);
  kept.passes(120 * SECOND);
  expect(names()).toEqual(['first', 'second']);
  kept.passes(122 * SECOND);
  expect(names()).toEqual(['second']);
  kept.free();
});
