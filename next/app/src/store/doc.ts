// A profile that is open: what its file says, and the changes over that. When
// somebody else saves the file, the base moves and the changes are made in the
// new one, so neither side loses anything; where both changed the same place,
// somebody is asked.
import type { GoodProfile } from '../backend/types.ts';
import { changesOf, forced, rebaseOn, spotOf, withChanges, write, type Conflict, type EditChange, type Written } from '../backend/changes.ts';
import { fit, oncePerSpot, wishOf, type Wish } from './fit.ts';
import { commentsOf, lacking, nothingLacks, withComments, type Unreturned, type Write } from './returned.ts';
import { addressId, addressIn, effective, numbered, sameKeymap, withoutRules, type Keymap } from '../model/keymap.ts';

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
  /** The same of what goes along with them. */
  sharedGoes: EditChange[];
  /** What this window wrote and was kept: comments come back from these. */
  writes: Write[];
  /** A trial that nobody kept could not be taken out of the file. */
  unreturned: Unreturned | null;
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
  wasKeymap: Keymap;
}

export const newDoc = (loaded: GoodProfile): Doc => ({ loaded, applied: loaded.keymap, draft: loaded.keymap, conflicts: [], shared: [], sharedGoes: [], writes: [], unreturned: null, news: null, proven: [], past: [], future: [] });

/** The changes of this window, wherever they stand now. */
function allOf(doc: Doc): Wish {
  const { own, goes } = wishOf(doc.applied, doc.draft);
  const asked = doc.conflicts.flatMap((c) => [c.change, ...(c.along ?? [])]);
  return {
    own: oncePerSpot([...own, ...asked, ...doc.shared]),
    goes: oncePerSpot([...goes, ...asked, ...doc.conflicts.flatMap((c) => c.goes ?? []), ...doc.shared, ...doc.sharedGoes]),
  };
}

/** Another picture; a place that somebody decided has no open question. */
export function drawn(doc: Doc, draft: Keymap): Doc {
  if (!doc.conflicts.length && !doc.shared.length && !doc.sharedGoes.length) return { ...doc, draft };
  const decided = new Set(changesOf(doc.draft, draft).map(spotOf));
  const open = (change: EditChange) => !decided.has(spotOf(change));
  return { ...doc, draft, conflicts: doc.conflicts.filter((c) => open(c.change)), shared: doc.shared.filter(open), sharedGoes: doc.sharedGoes.filter(open) };
}

/** Without any change of this window. */
export const undrawn = (doc: Doc, draft: Keymap): Doc => ({ ...doc, draft, conflicts: [], shared: [], sharedGoes: [] });

/** What others wrote is still to be seen after the changes of this window were
 * kept over it: what was before gets the same changes. */
function newsLeft({ news, applied }: Doc, kept: Keymap): Doc['news'] {
  // Without a rule left, on purpose, what others did to the rules does not matter.
  if (!news || kept.keyboards.every((b) => !b.rules.length)) return null;
  const keymap = withChanges(news.keymap, rebaseOn(changesOf(applied, kept), news.keymap).applies);
  // Nothing of theirs is left; if it was only comments, that is still so.
  return sameKeymap(keymap, kept) && !sameKeymap(news.keymap, applied) ? null : { ...news, keymap };
}

/** Entries that would change nothing are no step back or forth. */
function steps(entries: Keymap[], draft: Keymap): Keymap[] {
  const same = (a: Keymap, b: Keymap) => sameKeymap(effective(a), effective(b));
  const kept = entries.filter((entry, i) => !same(entry, entries[i + 1] ?? draft));
  return kept;
}

/** Without the rules that no key leads to and that went from the file: the list
 * of changes said so. */
function gone(draft: Keymap, before: Keymap, file: Keymap): Keymap {
  const among = (keymap: Keymap) => new Set(numbered(keymap).map(addressId));
  const [works, had, has] = [among(effective(draft)), among(before), among(file)];
  const stays = (id: string) => works.has(id) || !had.has(id) || has.has(id);
  return { keyboards: draft.keyboards.map((b) => ({ ...b, rules: b.rules.filter((r) => stays(addressId(addressIn(b.match, r)))) })) };
}

/** Whether the file still says something of what a trial changed. */
const stillTried = (wrote: Wrote, file: Keymap): boolean =>
  rebaseOn(changesOf(wrote.keymap, wrote.wasKeymap), file).already_there.length < changesOf(wrote.keymap, wrote.wasKeymap).length;

/** The profile as it was just read. `wrote`: the text that this window has on
 * trial, or had; `kept`: it stays; `over`: the trial has ended. */
export function reread(doc: Doc, loaded: GoodProfile, wrote: Wrote | null, kept: boolean, over = false): Doc {
  if (loaded.form !== 'toml') return { ...newDoc(loaded), proven: doc.proven };
  if (wrote?.text === loaded.text && !over) {
    // Its own work is no news; and while it is only tried, the file of before is what counts.
    if (!kept) return doc;
    if (wrote.was === doc.loaded.text) return { ...doc, loaded, applied: loaded.keymap, draft: gone(doc.draft, doc.applied, loaded.keymap), conflicts: [], shared: [], sharedGoes: [], news: newsLeft(doc, loaded.keymap) };
  }
  if (loaded.text === doc.loaded.text) return { ...doc, loaded };
  const tried = wrote !== null && stillTried(wrote, loaded.keymap);
  // What others changed on trial, they changed in the text of the trial.
  const onTrial = tried && wrote.was === doc.loaded.text;
  const since = onTrial ? wrote : { text: doc.loaded.text, keymap: doc.applied };
  // The trial is out of the file again: news is told against what was before it.
  const undone = !tried && wrote !== null && doc.news?.text === wrote.text;
  const from = undone ? { text: wrote.was, keymap: wrote.wasKeymap } : doc.news ?? { text: since.text, keymap: since.keymap };
  const { draft, conflicts, shared, sharedGoes } = fit(allOf(doc), loaded.keymap);
  const basis = onTrial ? wrote.keymap : doc.applied;
  const same = sameKeymap(basis, loaded.keymap);
  const move = (keymap: Keymap) => (same ? keymap : fit(wishOf(basis, keymap), loaded.keymap).draft);
  return {
    ...doc, loaded, applied: loaded.keymap, draft, conflicts, shared, sharedGoes,
    // Changed and changed back: nothing happened.
    news: from.text === loaded.text ? null : from,
    past: steps(doc.past.map(move), draft), future: steps(doc.future.map(move), draft),
  };
}

/** `mine`: the change of this window is made after all. */
export function chosen(doc: Doc, conflict: Conflict, mine: boolean): Doc {
  const conflicts = doc.conflicts.filter((c) => c !== conflict);
  const change = mine ? conflict.mine : null;
  return change ? { ...doc, conflicts, draft: forced([change, ...(conflict.along ?? [])], doc.draft), past: [...doc.past, doc.draft], future: [] } : { ...doc, conflicts };
}

const results = new WeakMap<Doc, Written>();

/** The file as it will be: only the lines of the changes differ. Rules that no
 * key leads to any more go; a file with them cannot be read. */
export function writingOf(doc: Doc): Written {
  const known = results.get(doc);
  if (known) return known;
  const goal = effective(doc.draft);
  const plain = write(doc.loaded.text, changesOf(doc.applied, goal));
  const result = plain.good ? withComments(doc.loaded.text, doc.writes, goal, plain) : plain;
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

/** What a trial that nobody kept left in the file, as far as it still does. */
export function unreturnedOf(doc: Doc | null): Unreturned | null {
  if (!doc?.unreturned) return null;
  const left = lacking(doc.unreturned, doc.applied, doc.loaded.text);
  return nothingLacks(left) ? null : left;
}

/** Puts it into the picture, to be applied like any change. Comments cannot be:
 * they stay in sight until the file has them or somebody has read them. */
export function putBack(doc: Doc): Doc {
  const left = unreturnedOf(doc);
  if (!left) return doc;
  const draft = forced(left.back, doc.draft);
  return { ...drawn(doc, draft), unreturned: commentsOf(left), past: [...doc.past, doc.draft], future: [] };
}
