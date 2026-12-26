// The way of the changes onto the keyboards: into the file, only the lines
// concerned, then on trial, and afterwards the file as it really is.
import { BackendError, type Backend, type LoadedProfile, type Trial } from '../backend/types.ts';
import type { Comment } from '../backend/changes.ts';
import { effective, type Keymap } from '../model/keymap.ts';
import { unreturnedOf, writingOf, type Doc, type Wrote } from './doc.ts';
import { afterKeeping, both, lostFrom, remembered } from './returned.ts';
import { changesOf } from '../backend/changes.ts';
import { refusedWriting } from './failure.ts';
import { fileRuns } from './inforce.ts';
import { beforeOf } from './notes.ts';
import { pendingOf } from './pending.ts';
import { docOf, draftOf, isSafe, triedOf, type OnTrial, type State } from './state.ts';

/** So often is it tried anew, when somebody else saves the file just then. */
const TRIES = 3;

interface Parts {
  backend: Backend;
  get: () => State;
  put: (step: Partial<State>) => void;
  fail: (error: unknown) => void;
  take: (loaded: LoadedProfile, kept?: OnTrial | null, over?: boolean) => void;
}

const unlisted = (shown: Comment[], will: Comment[]): boolean => {
  const known = shown.map((c) => c.text);
  return will.some(({ text }) => {
    const at = known.indexOf(text);
    if (at >= 0) known.splice(at, 1);
    return at < 0;
  });
};

export function createApplying({ backend, get, put, fail, take }: Parts) {
  /** Whether the rules kept last are written down for the next start. */
  let written: Promise<boolean> | null = null;

  const refresh = async () => put({ profiles: await backend.profiles() });

  function keep(): Promise<boolean> {
    written = backend.keep().then(() => true, (error: unknown) => {
      fail(error);
      return false;
    });
    return written;
  }

  /** `wrote`: the file of the profile gets this text. */
  async function runTrial(begin: () => Promise<Trial>, name: string, keymap: Keymap, wrote: Wrote | null, removed: Comment[] = []) {
    const now = get().docs[name];
    const safe = now !== undefined && isSafe(now, keymap);
    const onTrial: OnTrial = { profile: name, keymap, before: get().trial?.before ?? beforeOf(get()), wrote, removed };
    put({ busy: true, note: null, failure: null, dialog: null, listed: false });
    written = null;
    const trial = await begin();
    put({ trial: onTrial });
    // While somebody wants plain keys, no news would say so.
    // Nobody is asked to keep what is known to be livable. Should that fail,
    // the question appears after all.
    if (safe) await keep();
    else put({ busy: false });
    await refresh();
    const how = await trial.ended;
    // Read while the trial is still this window's: it knows what it wrote.
    if (how !== 'kept' && wrote && get().trial === onTrial) await rereadBack(name, onTrial);
    put(get().trial === onTrial ? { busy: false, trial: null } : { busy: false });
    if (how === 'kept') {
      // Somebody else can keep it, too: then nobody here knows the rest.
      const lasts = await ((written as Promise<boolean> | null) ?? false);
      if (wrote) await rereadKept(name, onTrial);
      const doc = get().docs[name];
      const writes = doc && wrote ? remembered(doc.writes, wrote) : doc?.writes ?? [];
      if (doc) put({ docs: { ...get().docs, [name]: { ...doc, proven: [...doc.proven, keymap], writes, unreturned: afterKeeping(unreturnedOf(doc), changesOf(wrote?.wasKeymap ?? keymap, keymap)) } } });
      put({ note: { is: 'kept', profile: name, keymap, asked: !safe, lasts, removed } });
    } else if (get().trial === null) put({ note: { is: 'back', how, profile: name, before: onTrial.before } });
    await refresh();
  }

  /** After a trial that nobody kept: the file is what it is now, and what of
   * the trial is still in it is told. */
  async function rereadBack(name: string, onTrial: OnTrial) {
    const { wrote, removed } = onTrial;
    if (!wrote) return;
    put({ busy: true });
    try {
      take(await backend.load(name), null, true);
    } catch (error) {
      fail(error);
      return;
    }
    const doc = get().docs[name];
    if (!doc) return;
    const bad = Boolean(get().bad[name]);
    const own = { back: changesOf(wrote.keymap, wrote.wasKeymap), comments: lostFrom(wrote.was, removed) };
    const next = { ...doc, unreturned: both(bad ? doc.unreturned : unreturnedOf(doc), own) };
    // A file with mistakes was not put back either.
    const left = bad || unreturnedOf({ ...doc, unreturned: own }) !== null;
    put({ docs: { ...get().docs, [name]: left ? { ...next, writes: remembered(doc.writes, wrote) } : { ...next, unreturned: bad ? next.unreturned : unreturnedOf(next) } } });
  }

  /** The profile as it is on disk now, with its new lines. */
  async function rereadKept(name: string, kept: OnTrial) {
    const old = get().docs[name];
    if (!old) return;
    // Until it is read, what was kept is most likely what it says.
    const guess = { ...old, applied: kept.keymap };
    put({ docs: { ...get().docs, [name]: guess } });
    try {
      const loaded = await backend.load(name);
      unguess(name, old);
      take(loaded, kept);
    } catch (error) {
      unguess(name, old);
      throw error;
    }
  }

  function unguess(name: string, { loaded, applied }: Doc) {
    const now = get().docs[name];
    if (now?.loaded === loaded) put({ docs: { ...get().docs, [name]: { ...now, applied } } });
  }

  async function apply() {
    const doc = docOf(get());
    const name = get().open;
    if (!doc || name === null) return;
    // First somebody says which side counts.
    if (doc.conflicts.length) return;
    // While it is on trial, the file on disk says what is on trial.
    const asInFile = !pendingOf(get()).count && !triedOf(get(), name);
    if (doc.loaded.form !== 'toml' || asInFile) {
      if (!fileRuns(get())) await runTrial(() => backend.use(name), name, effective(doc.applied), null);
      return;
    }
    const will = writingOf(doc);
    const shown = will.good ? will.removed : [];
    put({ busy: true });
    try {
      for (let i = 0; i < TRIES; i += 1) if (await writeOver(name, shown)) return;
      put({ note: { is: 'overtaken', profile: name, draft: draftOf(get()) } });
    } finally {
      put({ busy: false });
    }
  }

  /** The changes in the file as it is at this moment. `false`: there is
   * something to choose now, or it was saved elsewhere just then. */
  async function writeOver(name: string, shown: Comment[]): Promise<boolean> {
    take(await backend.load(name));
    const doc = get().docs[name];
    if (!doc || get().bad[name]) return true;
    if (doc.conflicts.length) return false;
    const will = writingOf(doc);
    if (!will.good) {
      put({ failure: refusedWriting(get(), will) });
      return true;
    }
    const { text, keymap, removed } = will;
    // A comment that nobody was shown is not taken out: the list has it now.
    if (unlisted(shown, removed)) {
      put({ note: { is: 'overtaken', profile: name, draft: draftOf(get()) } });
      return true;
    }
    const { text: was, keymap: wasKeymap } = doc.loaded;
    try {
      await runTrial(() => backend.apply({ name, form: 'toml' }, text, was), name, keymap, { text, keymap, was, wasKeymap }, removed);
      return true;
    } catch (error) {
      if (error instanceof BackendError && error.kind === 'changed') return false;
      throw error;
    }
  }

  return { apply, keep, refresh };
}
