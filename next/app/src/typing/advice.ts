// "You nearly had it": other settings that would have read a recent press the
// other way, with everything else they would change. The same typing is judged
// with each of them by the engine, so nothing here is a guess.
import type { Card } from '../backend/types.ts';
import type { Action, KeyName, Typing } from '../model/keymap.ts';

export const SHORTEST = 80;
export const LONGEST = 500;
const MARGIN = 80;
/** So many presses back an offer is still about "just now". */
export const RECENT = 12;
/** Milliseconds after another key in which a press belongs to typed text. */
export const FLOW = 300;
/** Not more ways than can be read. */
const MOST = 3;

export type TapHold = Extract<Action, { do: 'tap_hold' }>;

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

/** One setting that would do. */
export type Setting = { is: 'after'; ms: number } | { is: 'pause'; ms: number } | { is: 'typing'; typing: Typing };

export interface Way {
  set: Setting;
  /** The try it is about. */
  effect: Effect;
  /** Other tries that would come out differently, too. */
  others: Effect[];
}

export interface Offer {
  id: number;
  key: KeyName;
  want: 'tap' | 'hold';
  held: number;
  /** The rule as it is: what the prices are about. */
  action: TapHold;
  /** Never empty; the one that changes the fewest other tries is first. */
  ways: Way[];
}

const ms = (micros: number) => Math.round(micros / 1000);

const heldOf = ({ pressed, released }: Card): number => ms((released ?? pressed) - pressed);

export function withSetting(action: TapHold, set: Setting): TapHold {
  switch (set.is) {
    case 'after': return { ...action, after: set.ms };
    case 'pause': return { ...action, pause: set.ms };
    case 'typing': return { ...action, typing: set.typing };
  }
}

/** Milliseconds since the key before went down; null: there was none. */
export function sinceLast(presses: Press[], { card }: Press): number | null {
  const before = presses.filter((o) => o.card.pressed < card.pressed).map((o) => o.card.pressed);
  return before.length ? ms(card.pressed - Math.max(...before)) : null;
}

interface Slip {
  want: 'tap' | 'hold';
  /** In the middle of text: milliseconds since the key before. */
  flow: number | null;
}

/** What was perhaps meant otherwise. A tap in the middle of text is what one
 * expects, whatever is pressed next; a hold there is not. */
function slipOf(presses: Press[], press: Press, action: TapHold): Slip | null {
  const { card } = press;
  if (card.released === null) return null;
  const { pressed, released } = card;
  const within = presses.filter((o) => o.card.pressed > pressed && o.card.pressed < released);
  // null: no time makes it a hold, so its time says nothing about a slip.
  const off = action.after === null ? null : heldOf(card) - action.after;
  const since = sinceLast(presses, press);
  const flow = since !== null && since < FLOW ? since : null;
  // Alone, a quick press with another key can be meant either way; one that is
  // much shorter than the limit is how letters roll into each other.
  // Without a time, a hold with a key outside of text is what was asked for.
  const rolled = off === null ? flow !== null : flow === null ? heldOf(card) * 2 < heldOf(card) - off : off < 2 * MARGIN;
  if (card.kind === 'hold' && (within.length ? rolled : off !== null && off < MARGIN)) return { want: 'tap', flow };
  // It was held on purpose, but soon after another key: the price of a pause.
  if (card.kind === 'tap' && action.pause > 0 && since !== null && since < action.pause && (within.length || (off !== null && off >= 0))) return { want: 'hold', flow: since };
  // Another key was typed whole meanwhile: the time need not be near.
  const whole = within.some((o) => o.card.released !== null && o.card.released < released);
  return card.kind === 'tap' && within.length && flow === null && (whole || off === null || -off < MARGIN) ? { want: 'hold', flow } : null;
}

/** With some room for the next time, and with hardly any. */
function limitsFor(want: 'tap' | 'hold', held: number): Setting[] {
  const round = (room: number) => (want === 'hold' ? Math.floor((held - room) / 10) : Math.ceil((held + room) / 10)) * 10;
  return [round(20), round(5)].filter((to) => to >= SHORTEST && to <= LONGEST).map((to) => ({ is: 'after', ms: to }));
}

/** All that is worth asking the engine: of each group at most one is offered. */
function settingsFor({ want, flow }: Slip, held: number, action: TapHold): Setting[][] {
  // Without a time, "only the time decides" is never a hold; and only there is
  // "at once" offered, since no shorter time can help with a key rolled over.
  const all: Typing[] = action.after === null ? ['decides', 'other_hand', 'at_once'] : ['decides', 'other_hand', 'ignored'];
  const typing = all.filter((one) => one !== action.typing).map((one): Setting[] => [{ is: 'typing', typing: one }]);
  // Somebody who chose no time is not given one. Far below what was typed, a
  // limit would be no more than another word for "at once".
  const limits = action.after === null || (want === 'hold' && action.after - held >= MARGIN) ? [] : limitsFor(want, held);
  if (flow === null) return want === 'tap' ? [...typing, limits] : [limits, ...typing];
  // Shorter, and none at all.
  if (want === 'hold') return [Math.floor((flow - 10) / 10) * 10, 0].map((ms): Setting[] => (ms === 0 || ms >= 50 ? [{ is: 'pause', ms }] : []));
  // Room for the next time, as with the limit.
  const pause = Math.max(150, Math.ceil((flow + 20) / 10) * 10);
  return [[{ is: 'pause', ms: pause }], ...typing, limits];
}

export const differs = (a: Card, b: Card | undefined) => b !== undefined && (a.kind !== b.kind || a.sent.join() !== b.sent.join());

export function effectOn(presses: Press[], then: Card[], start: number, key: KeyName | null): Effect {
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
  action: TapHold;
  /** All presses under other settings of the rule, by their id. */
  judge: (action: TapHold) => Card[];
}

const fewest = (a: Way, b: Way) => a.others.length - b.others.length;

export function adviceFor(presses: Press[], { key, action, judge }: Asked): Offer | null {
  for (const press of presses.slice(-RECENT).reverse()) {
    const slip = press.card.key === key ? slipOf(presses, press, action) : null;
    if (!slip) continue;
    const held = heldOf(press.card);
    const wayOf = (set: Setting): Way[] => {
      const then = judge(withSetting(action, set));
      if (then[press.id]?.kind !== slip.want) return [];
      const starts = new Set(presses.filter((p) => p.start !== press.start && differs(p.card, then[p.id])).map((p) => p.start));
      return [{ set, effect: effectOn(presses, then, press.start, key), others: [...starts].map((start) => effectOn(presses, then, start, key)) }];
    };
    const ways = settingsFor(slip, held, action).flatMap((group) => group.flatMap(wayOf).sort(fewest).slice(0, 1));
    if (ways.length) return { id: press.id, key, want: slip.want, held, action, ways: ways.sort(fewest).slice(0, MOST) };
  }
  return null;
}
