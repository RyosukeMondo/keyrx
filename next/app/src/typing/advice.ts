// "You nearly had it": a limit that would have read a recent press the other
// way, with everything else it would change. The same typing is judged with the
// new limit, so nothing here is a guess.
import type { Card } from '../backend/types.ts';
import type { KeyName } from '../model/keymap.ts';

export const SHORTEST = 80;
export const LONGEST = 500;
const MARGIN = 80;
/** So many presses back an offer is still about "just now". */
const RECENT = 12;

/** A press as it is judged now. `start` is the same for keys of one try. */
export interface Press {
  id: number;
  card: Card;
  start: number;
}

/** What one try gave and would give. */
export interface Effect {
  /** The tap-hold key in it, if there is one, and how long it was held. */
  held: number | null;
  was: KeyName[];
  then: KeyName[];
}

export interface Offer {
  id: number;
  key: KeyName;
  want: 'tap' | 'hold';
  held: number;
  to: number;
  /** What a tap of the key types, if anything. */
  tap: KeyName | null;
  /** The try it is about. */
  effect: Effect;
  /** Other tries that would come out differently, too. */
  others: Effect[];
}

const ms = (micros: number) => Math.round(micros / 1000);

const heldOf = ({ pressed, released }: Card): number => ms((released ?? pressed) - pressed);

/** A hold that was only just too long, or a quick roll that only just missed. */
function near(presses: Press[], { card }: Press, after: number): 'tap' | 'hold' | null {
  if (card.released === null) return null;
  const { pressed, released } = card;
  const alone = !presses.some((o) => o.card.pressed > pressed && o.card.pressed < released);
  const off = heldOf(card) - after;
  if (card.kind === 'hold' && alone && off < MARGIN) return 'tap';
  return card.kind === 'tap' && !alone && -off < MARGIN ? 'hold' : null;
}

/** With some room for the next time, and with hardly any. */
function limitsFor(want: 'tap' | 'hold', held: number): number[] {
  const round = (room: number) => (want === 'hold' ? Math.floor((held - room) / 10) : Math.ceil((held + room) / 10)) * 10;
  return [round(20), round(5)].filter((to) => to >= SHORTEST && to <= LONGEST);
}

const differs = (a: Card, b: Card | undefined) => b !== undefined && (a.kind !== b.kind || a.sent.join() !== b.sent.join());

function effectOn(presses: Press[], then: Card[], start: number, key: KeyName): Effect {
  const tried = presses.filter((p) => p.start === start);
  const own = tried.find((p) => p.card.key === key);
  return {
    held: own ? heldOf(own.card) : null,
    was: tried.flatMap((p) => p.card.sent),
    then: tried.flatMap((p) => then[p.id]?.sent ?? []),
  };
}

export interface Asked {
  key: KeyName;
  tap: KeyName | null;
  /** The limit now. */
  after: number;
  /** All presses under another limit, by their id. */
  judge: (after: number) => Card[];
}

export function adviceFor(presses: Press[], { key, tap, after, judge }: Asked): Offer | null {
  for (const press of presses.slice(-RECENT).reverse()) {
    const want = press.card.key === key ? near(presses, press, after) : null;
    if (!want) continue;
    const held = heldOf(press.card);
    const offers = limitsFor(want, held).flatMap((to): Offer[] => {
      const then = judge(to);
      if (then[press.id]?.kind !== want) return [];
      const starts = new Set(presses.filter((p) => p.start !== press.start && differs(p.card, then[p.id])).map((p) => p.start));
      const others = [...starts].map((start) => effectOn(presses, then, start, key));
      return [{ id: press.id, key, want, held, to, tap, effect: effectOn(presses, then, press.start, key), others }];
    });
    // The limit that changes the fewest other tries; with room if that is equal.
    const best = offers.sort((a, b) => a.others.length - b.others.length)[0];
    if (best) return best;
  }
  return null;
}
