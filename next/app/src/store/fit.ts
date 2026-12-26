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

/** Holds back the switches whose removal would take unnamed rules along. */
function held(base: Keymap, goes: EditChange[]): { switchers: EditChange[]; along: EditChange[]; unknown: Stray[] } {
  let left = goes;
  const switchers: EditChange[] = [];
  const along: EditChange[] = [];
  const unknown = new Map<string, Stray>();
  for (;;) {
    const lost = strays(base, left);
    const layers = new Set(lost.flatMap(layersOf));
    const now = left.filter((c) => layers.has(takenFrom(c) ?? ''));
    if (!now.length) return { switchers, along, unknown: [...unknown.values()] };
    lost.forEach((s) => unknown.set(spotOf(s), s));
    const under = left.filter((c) => c.what === 'rule' && c.now === null && layersOf(c).some((l) => layers.has(l)) && !now.includes(c));
    switchers.push(...now);
    along.push(...under);
    left = left.filter((c) => !now.includes(c) && !under.includes(c));
  }
}

/** One question for each key that switches, so that no answer decides about a key
 * that it does not name. A switch inside the keys of another goes with that. */
function questions({ switchers, along, unknown }: ReturnType<typeof held>): Conflict[] {
  const inside = (c: EditChange, layer: string | null) => c.what === 'rule' && layersOf(c).some((l) => l === layer);
  const under = (c: EditChange) => switchers.find((s) => s !== c && inside(c, takenFrom(s)));
  const outer = (c: EditChange, left = switchers.length): EditChange => {
    const next = left > 0 ? under(c) : undefined;
    return next ? outer(next, left - 1) : c;
  };
  return [...new Set(switchers.map((c) => outer(c)))].map((change) => {
    const others = switchers.filter((c) => c !== change && outer(c) === change);
    const layers = [change, ...others].map(takenFrom);
    const of = <T extends EditChange>(all: T[]) => all.filter((c) => layers.some((l) => inside(c, l)));
    const mine = of(unknown);
    return { change, there: { unknown: mine.length ? mine : unknown }, mine: change, along: others, goes: of(along) };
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
    conflicts: [...mine.conflicts.filter((c) => !stays.has(spotOf(c.change))), ...questions(asked)],
    shared: mine.already_there,
    sharedGoes: going.already_there,
  };
}
