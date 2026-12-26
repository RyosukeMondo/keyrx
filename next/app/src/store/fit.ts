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

/** The rules of `base` that `mine` would leave without a key that switches to
 * them, and that nobody was told of. */
function strays(base: Keymap, mine: EditChange[], told: Set<string>): Stray[] {
  const after = withChanges(base, mine);
  const live = effective(after);
  return after.keyboards.flatMap((block) => {
    const kept = new Set((live.keyboards.find((b) => b.match === block.match)?.rules ?? []).map((r) => JSON.stringify(r)));
    const change = (rule: Rule): Stray => ({ what: 'rule', ...addressIn(block.match, rule), was: rule.action, now: null });
    return block.rules.filter((r) => !kept.has(JSON.stringify(r))).map(change).filter((c) => !told.has(spotOf(c)));
  });
}

/** `layer` and every layer that a key in it leads to. */
function below(base: Keymap, layer: string): Set<string> {
  const rules = base.keyboards.flatMap((b) => b.rules);
  const all = new Set([layer]);
  // It grows while it is walked through.
  for (const at of all) {
    for (const rule of rules.filter((r) => r.when.some((t) => t.is === 'layer' && t.on && t.layer === at))) {
      const next = switches(rule.action)?.layer;
      if (next !== undefined) all.add(next);
    }
  }
  return all;
}

/** One question for each key that somebody took a switch from, if rules would
 * go with it that nobody was told of. It names them all, so that no answer
 * decides about something that it does not say. */
function questions(base: Keymap, mine: EditChange[], goes: EditChange[]): Conflict[] {
  const unknown = strays(base, mine, new Set(goes.map(spotOf)));
  if (!unknown.length) return [];
  return mine.flatMap((change) => {
    const layer = takenFrom(change);
    if (layer === null) return [];
    const all = below(base, layer);
    const inside = <T extends EditChange>(changes: T[]) => changes.filter((c) => c.what === 'rule' && layersOf(c).some((l) => all.has(l)));
    const lost = inside(unknown);
    return lost.length ? [{ change, there: { unknown: lost }, mine: change, goes: inside(goes) }] : [];
  });
}

export function fit({ own, goes }: Wish, base: Keymap): Fitted {
  const mine = rebaseOn(own, base);
  const going = rebaseOn(oncePerSpot([...goes, ...own]), base);
  const asked = questions(base, mine.applies, going.applies);
  const stays = new Set(asked.map((c) => spotOf(c.change)));
  return {
    draft: withChanges(base, mine.applies.filter((c) => !stays.has(spotOf(c)))),
    conflicts: [...mine.conflicts, ...asked],
    shared: mine.already_there,
    sharedGoes: going.already_there,
  };
}
