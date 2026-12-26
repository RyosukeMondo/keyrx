// A profile that is open: what its file says, and the changes over that. When
// somebody else saves the file, the base moves and the changes are made in the
// new one, so neither side loses anything; where both changed the same place,
// somebody is asked.
import type { GoodProfile } from '../backend/types.ts';
import { changesOf, forced, rebaseOn, spotOf, withChanges, write, type Conflict, type EditChange, type Written } from '../backend/changes.ts';
import { effective, sameKeymap, withoutRules, type Keymap } from '../model/keymap.ts';

export interface Doc {
  loaded: GoodProfile;
  /** What the file says: the changes are those from here to `draft`. */
  applied: Keymap;
  draft: Keymap;
  /** Changed here and in the file, not to the same. The file's side is in the
   * draft until somebody chooses. */
  conflicts: Conflict[];
  /** Changes that somebody made in the file as well. They are still those of
   * this window: a trial elsewhere takes its own back. */
  shared: EditChange[];
  /** The file was saved elsewhere, and nobody said "seen" yet: what it, or the
   * trial in it, said before. */
  news: { text: string; keymap: Keymap } | null;
  /** Settings that somebody kept since the program began: known to be livable. */
  proven: Keymap[];
  past: Keymap[];
  /** What was taken back, the latest last. */
  future: Keymap[];
}

/** What this window wrote into the file for a trial. */
export interface Wrote {
  text: string;
  keymap: Keymap;
  /** The text of before. */
  was: string;
}

export const newDoc = (loaded: GoodProfile): Doc => ({ loaded, applied: loaded.keymap, draft: loaded.keymap, conflicts: [], shared: [], news: null, proven: [], past: [], future: [] });

/** The first change for each place. */
function oncePerSpot(changes: EditChange[]): EditChange[] {
  const seen = new Set<string>();
  return changes.filter((c) => !seen.has(spotOf(c)) && seen.add(spotOf(c)));
}

/** The changes of this window, wherever they stand now. */
const allOf = (doc: Doc): EditChange[] => oncePerSpot([...changesOf(doc.applied, doc.draft), ...doc.conflicts.map((c) => c.change), ...doc.shared]);

/** Another picture; a place that somebody decided has no open question. */
export function drawn(doc: Doc, draft: Keymap): Doc {
  if (!doc.conflicts.length && !doc.shared.length) return { ...doc, draft };
  const decided = new Set(changesOf(doc.draft, draft).map(spotOf));
  const open = (change: EditChange) => !decided.has(spotOf(change));
  return { ...doc, draft, conflicts: doc.conflicts.filter((c) => open(c.change)), shared: doc.shared.filter(open) };
}

/** Without any change of this window. */
export const undrawn = (doc: Doc, draft: Keymap): Doc => ({ ...doc, draft, conflicts: [], shared: [] });

/** What others wrote is still to be seen after the changes of this window were
 * kept over it: what was before gets the same changes. */
function newsLeft({ news, applied }: Doc, kept: Keymap): Doc['news'] {
  // Without a rule left, on purpose, what others did to the rules does not matter.
  if (!news || kept.keyboards.every((b) => !b.rules.length)) return null;
  const keymap = withChanges(news.keymap, rebaseOn(changesOf(applied, kept), news.keymap).applies);
  // Nothing of theirs is left; if it was only comments, that is still so.
  return sameKeymap(keymap, kept) && !sameKeymap(news.keymap, applied) ? null : { ...news, keymap };
}

/** The profile as it was just read. `wrote`: the text that this window has on
 * trial, or had; `kept`: it stays. */
export function reread(doc: Doc, loaded: GoodProfile, wrote: Wrote | null, kept: boolean): Doc {
  if (loaded.form !== 'toml') return { ...newDoc(loaded), proven: doc.proven };
  if (wrote?.text === loaded.text) {
    // Its own work is no news; and while it is only tried, the file of before is what counts.
    if (!kept) return doc;
    if (wrote.was === doc.loaded.text) return { ...doc, loaded, applied: loaded.keymap, conflicts: [], shared: [], news: newsLeft(doc, loaded.keymap) };
  }
  if (loaded.text === doc.loaded.text) return { ...doc, loaded };
  // What others changed on trial, they changed in the text of the trial.
  const since = wrote?.was === doc.loaded.text ? wrote : { text: doc.loaded.text, keymap: doc.applied };
  const from = doc.news ?? { text: since.text, keymap: since.keymap };
  const { applies, already_there: shared, conflicts } = rebaseOn(allOf(doc), loaded.keymap);
  const same = sameKeymap(doc.applied, loaded.keymap);
  const move = (keymap: Keymap) => (same ? keymap : withChanges(loaded.keymap, rebaseOn(changesOf(doc.applied, keymap), loaded.keymap).applies));
  return {
    ...doc, loaded, applied: loaded.keymap, draft: withChanges(loaded.keymap, applies), conflicts, shared,
    // Changed and changed back: nothing happened.
    news: from.text === loaded.text ? null : from,
    past: doc.past.map(move), future: doc.future.map(move),
  };
}

/** `mine`: the change of this window is made after all. */
export function chosen(doc: Doc, conflict: Conflict, mine: boolean): Doc {
  const conflicts = doc.conflicts.filter((c) => c !== conflict);
  const change = mine ? conflict.mine : null;
  return change ? { ...doc, conflicts, draft: forced([change], doc.draft), past: [...doc.past, doc.draft], future: [] } : { ...doc, conflicts };
}

const results = new WeakMap<Doc, Written>();

/** The file as it will be: only the lines of the changes differ. Rules that no
 * key leads to any more go; a file with them cannot be read. */
export function writingOf(doc: Doc): Written {
  const known = results.get(doc);
  if (known) return known;
  const result = write(doc.loaded.text, changesOf(doc.applied, effective(doc.draft)));
  results.set(doc, result);
  return result;
}

const bare = new WeakMap<Doc, Doc>();

/** The profile with no rule left, before anybody decides so. */
export function bareOf(doc: Doc): Doc {
  const known = bare.get(doc) ?? undrawn(doc, withoutRules(doc.draft));
  bare.set(doc, known);
  return known;
}
