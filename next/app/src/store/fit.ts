// The changes of a window in a file that is another one by now. A change can
// drag others along: the rules of a set of keys that no key switches to any
// more go with the switch. The window says so with the rules it knows. If the
// file has one there that it did not know, the switch is not taken away before
// somebody says so.
import { changesOf, rebaseOn, spotOf, withChanges, type Conflict, type EditChange } from '../backend/changes.ts';
import { addressIn, effective, switches, type Keymap, type Rule } from '../model/keymap.ts';

/** `own`: what was done in the window. `goes`: all that writing it takes away
 * or changes, as far as the window knew when it was done. */
export interface Wish {
  own: EditChange[];
  goes: EditChange[];
}

/** The first change for each place. */
export function oncePerSpot(changes: EditChange[]): EditChange[] {
  const seen = new Set<string>();
  return changes.filter((c) => !seen.has(spotOf(c)) && seen.add(spotOf(c)));
}

export const wishOf = (from: Keymap, to: Keymap): Wish => ({ own: changesOf(from, to), goes: changesOf(from, effective(to)) });

export interface Fitted {
  draft: Keymap;
  conflicts: Conflict[];
  /** What the file has already: the window's own, and what goes with it. */
  shared: EditChange[];
  sharedGoes: EditChange[];
}

type RuleChange = EditChange & { what: 'rule' };
type Stray = RuleChange;

const layersOf = (change: RuleChange): string[] => change.when.flatMap((t) => (t.is === 'layer' && t.on ? [t.layer] : []));

/** The layer that this change no longer lets its key switch to. */
function takenFrom(change: EditChange): string | null {
  if (change.what !== 'rule' || !change.was) return null;
  const was = switches(change.was)?.layer;
  return was !== undefined && (change.now ? switches(change.now)?.layer : undefined) !== was ? was : null;
}

/** The rules of `base` that `goes` would leave without a key that switches to
 * them, and takes along without having named them. */
function strays(base: Keymap, goes: EditChange[]): Stray[] {
  const after = withChanges(base, goes);
  const live = effective(after);
  const named = new Set(goes.map(spotOf));
  return after.keyboards.flatMap((block) => {
    const kept = new Set((live.keyboards.find((b) => b.match === block.match)?.rules ?? []).map((r) => JSON.stringify(r)));
    const change = (rule: Rule): Stray => ({ what: 'rule', ...addressIn(block.match, rule), was: rule.action, now: null });
    return block.rules.filter((r) => !kept.has(JSON.stringify(r))).map(change).filter((c) => !named.has(spotOf(c)));
  });
}

interface Held { switchers: EditChange[]; along: EditChange[]; unknown: Stray[] }

/** Holds back the switches whose removal would take unnamed rules along. */
function held(base: Keymap, goes: EditChange[]): Held {
  const named = new Set(goes.map(spotOf));
  let left = goes;
  const switchers: EditChange[] = [];
  const along: EditChange[] = [];
  const unknown = new Map<string, Stray>();
  for (;;) {
    const lost = strays(base, left);
    const layers = new Set(lost.flatMap(layersOf));
    const now = left.filter((c) => layers.has(takenFrom(c) ?? ''));
    if (!now.length) return { switchers, along, unknown: [...unknown.values()] };
    lost.filter((s) => !named.has(spotOf(s))).forEach((s) => unknown.set(spotOf(s), s));
    const under = left.filter((c) => c.what === 'rule' && c.now === null && layersOf(c).some((l) => layers.has(l)) && !now.includes(c));
    switchers.push(...now);
    along.push(...under);
    left = left.filter((c) => !now.includes(c) && !under.includes(c));
  }
}

const inside = (c: EditChange, layer: string | null): boolean => c.what === 'rule' && layersOf(c).some((l) => l === layer);

/** `change` and the switches that go with it, because it leads to them. */
function chain(change: EditChange, switchers: EditChange[]): EditChange[] {
  const all = [change];
  // It grows while it is walked through.
  for (const outer of all) all.push(...switchers.filter((c) => !all.includes(c) && inside(c, takenFrom(outer))));
  return all;
}

/** One question for each key that somebody took a switch from, so that no
 * answer decides about a key that it does not name. */
function questions({ switchers, along, unknown }: Held, own: EditChange[]): Conflict[] {
  const mine = new Set(own.map(spotOf));
  const asked = switchers.filter((c) => mine.has(spotOf(c)));
  const reached = new Set(asked.flatMap((c) => chain(c, switchers)));
  return [...asked, ...switchers.filter((c) => !reached.has(c))].map((change) => {
    const all = chain(change, switchers);
    const goes = <T extends EditChange>(from: T[]) => from.filter((c) => all.some((s) => inside(c, takenFrom(s))));
    return { change, there: { unknown: goes(unknown) }, mine: change, along: all.filter((c) => c !== change && !mine.has(spotOf(c))), goes: goes(along) };
  });
}

export function fit({ own, goes }: Wish, base: Keymap): Fitted {
  const mine = rebaseOn(own, base);
  const going = rebaseOn(oncePerSpot([...goes, ...own.filter((c) => takenFrom(c) !== null)]), base);
  const asked = held(base, going.applies);
  const { switchers } = asked;
  const stays = new Set(switchers.map(spotOf));
  const draft = withChanges(base, mine.applies.filter((c) => !stays.has(spotOf(c))));
  return {
    draft,
    conflicts: [...mine.conflicts.filter((c) => !stays.has(spotOf(c.change))), ...questions(asked, own)],
    shared: mine.already_there,
    sharedGoes: going.already_there,
  };
}
