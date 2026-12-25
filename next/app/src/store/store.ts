// The one store: the state, and everything that can be done to it.
import type { Closing } from '../backend/wire.ts';
import { BackendError, type Backend, type Card, type LoadedProfile, type Place, type Status, type Trial } from '../backend/types.ts';
import { effective, emptyKeymap, ruleAt, sameKeymap, withRule, type Address, type Change, type Keymap, type KeyName, type Term } from '../model/keymap.ts';
import { withSetting, type Setting } from '../typing/advice.ts';
import { createLog, startsOf } from '../typing/log.ts';
import { startSession, type Clock, type Session, realClock } from '../typing/session.ts';
import { createWords, type Words } from '../words/words.ts';
import type { Kind, SlotName, Value } from '../words/sentence.ts';
import * as edit from './edit.ts';
import { fileRuns, tryingOf, type Trying } from './inforce.ts';
import { wouldLose } from './leaving.ts';
import { beforeOf } from './notes.ts';
import * as chords from './chord-edit.ts';
import { offerForRecorded, offerForTry, type OfferAt } from './offers.ts';
import { pendingBetween, pendingOf } from './pending.ts';
import { canEdit, docOf, draftOf, firstState, isSafe, triedOf, type DialogName, type Doc, type Prefs, type State } from './state.ts';

export interface StoreParts {
  backend: Backend;
  prefs: Prefs;
  savePrefs?: (prefs: Prefs) => void;
  clock?: Clock;
  /** Asks before the window of the program closes. */
  closing?: Closing;
}

export type Store = ReturnType<typeof createStore>;

export function createStore({ backend, prefs, savePrefs, clock = realClock, closing }: StoreParts) {
  let state = firstState(prefs);
  const listeners = new Set<() => void>();
  const log = createLog();
  let session: Session | null = null;
  let trying: Trying | null = null;
  /** Whether the rules kept last are written down for the next start. */
  let written: Promise<boolean> | null = null;

  const words = (): Words => createWords(state.prefs.language, state.prefs.layout);

  function put(step: Partial<State>) {
    const before = state;
    state = { ...state, ...step };
    if (before.docs !== state.docs || before.bad !== state.bad || before.match !== state.match || before.open !== state.open || before.status !== state.status || before.trial !== state.trial) follow();
    if (before.docs !== state.docs && state.recorded.length) state = { ...state, recordedOffer: offerForRecorded(state) };
    if (closing && before.docs !== state.docs) void doing(() => closing.hold(wouldLose(state)));
    listeners.forEach((l) => l());
  }

  /** Gives the try-it field the rules on the screen, applied or not. */
  function follow() {
    if (!docOf(state)) return;
    const next = tryingOf(state);
    const start = { keymap: next.keymap, keyboard: next.keyboard };
    if (!session) {
      trying = next;
      session = startSession(start, ({ cards, down }) => heard(cards, down), clock);
      return;
    }
    // What is on trial, or no longer, changes only what the rules are called.
    // Word for word: verdicts name a rule by its place among the others.
    if (trying && next.keyboard === trying.keyboard && JSON.stringify(next.keymap) === JSON.stringify(trying.keymap)) {
      trying = next;
      return;
    }
    // Keys that are still down are released under the old rules first.
    session.releaseAll();
    trying = next;
    session.use(start.keymap, start.keyboard);
  }

  function heard(cards: Card[], down: KeyName[]) {
    const entries = trying ? log.see(cards, trying.keymap, trying.setting) : [];
    state = { ...state, entries, down, offer: session && trying ? offerForTry(entries, trying, (other) => session?.compare(other) ?? []) : null };
    listeners.forEach((l) => l());
  }

  function fail(error: unknown) {
    const text = error instanceof Error ? error.message : typeof error === 'string' ? error : JSON.stringify(error);
    const more = error instanceof BackendError ? error.problems.map((p) => p.message) : [];
    put({ note: { is: 'failed', text: [text, ...more].join(' / ') }, busy: false });
  }

  async function doing(work: () => Promise<void>) {
    try {
      await work();
    } catch (error) {
      fail(error);
    }
  }

  function take(loaded: LoadedProfile) {
    const docs = { ...state.docs };
    const bad = { ...state.bad };
    if (!loaded.good) {
      // What was changed here waits until the file is mended.
      put({ bad: { ...bad, [loaded.name]: loaded } });
      return;
    }
    delete bad[loaded.name];
    const old = docs[loaded.name];
    const changed = old && pendingBetween(old.applied, old.draft).count > 0 && loaded.form === 'toml';
    const { proven, past, future } = old ?? { proven: [], past: [], future: [] };
    const doc: Doc = { loaded, applied: loaded.keymap, draft: changed ? old.draft : loaded.keymap, proven, past, future };
    docs[loaded.name] = doc;
    put({ docs, bad });
    // The rules on view can be gone with the file of before.
    if (loaded.name === state.open) put(edit.settled(state));
  }

  async function open(name: string) {
    if (!state.docs[name] || state.bad[name]) take(await backend.load(name));
    put({ open: name, match: edit.firstMatch(state.docs[name]?.draft ?? emptyKeymap()), ...edit.look([]), openRow: null });
  }

  const refresh = async () => put({ profiles: await backend.profiles() });

  function keep(): Promise<boolean> {
    written = backend.keep().then(() => true, (error: unknown) => {
      fail(error);
      return false;
    });
    return written;
  }

  /** `inFile`: the file of the profile gets this text. */
  async function runTrial(begin: () => Promise<Trial>, name: string, keymap: Keymap, inFile: boolean) {
    const now = state.docs[name];
    const safe = now !== undefined && isSafe(now, keymap);
    const onTrial = { profile: name, keymap, before: state.trial?.before ?? beforeOf(state) };
    put({ busy: true, note: null, dialog: null, listed: false });
    written = null;
    const trial = await begin();
    put({ trial: onTrial });
    // While somebody wants plain keys, no news would say so.
    if (state.status.recording !== null) recorderBeganAnew();
    // Nobody is asked to keep what is known to be livable. Should that fail,
    // the question appears after all.
    if (safe) await keep();
    else put({ busy: false });
    await refresh();
    const how = await trial.ended;
    if (how !== 'kept' && state.status.recording !== null) recorderBeganAnew();
    put(state.trial === onTrial ? { busy: false, trial: null } : { busy: false });
    if (how === 'kept') {
      // Somebody else can keep it, too: then nobody here knows the rest.
      const lasts = await ((written as Promise<boolean> | null) ?? false);
      if (inFile) take(await reloaded(name, keymap));
      const doc = state.docs[name];
      if (doc) put({ docs: { ...state.docs, [name]: { ...doc, proven: [...doc.proven, keymap] } } });
      if (state.note?.is !== 'failed') put({ note: { is: 'kept', profile: name, keymap, asked: !safe, lasts } });
    } else if (state.trial === null) put({ note: { is: 'back', how, profile: name, before: onTrial.before } });
    await refresh();
  }

  /** The profile as it is on disk now, with its new lines. */
  async function reloaded(name: string, applied: Keymap): Promise<LoadedProfile> {
    const doc = state.docs[name];
    if (doc) put({ docs: { ...state.docs, [name]: { ...doc, applied } } });
    return backend.load(name);
  }

  async function apply() {
    const doc = docOf(state);
    const name = state.open;
    if (!doc || name === null) return;
    // While it is on trial, the file on disk says what is on trial.
    const asInFile = !pendingOf(state).count && !triedOf(state, name);
    if (doc.loaded.form !== 'toml' || asInFile) {
      if (!fileRuns(state)) await runTrial(() => backend.use(name), name, effective(doc.applied), false);
      return;
    }
    const keymap = effective(doc.draft);
    await runTrial(() => backend.apply({ name, form: 'toml' }, keymap), name, keymap, true);
  }

  async function lookBack() {
    const { cards, keymap, inTheMiddle } = await backend.recorded();
    const starts = startsOf(cards);
    const setting = { profile: state.status.profile ?? '', match: null, split: false, changed: false };
    const recorded = cards.map((card, id) => ({ id, setting, card, now: card, keymap, start: starts[id] ?? 0 }));
    if (state.status.recording === null) return;
    put({ recorded, inTheMiddle });
    put({ recordedOffer: offerForRecorded(state) });
  }

  let recordedUnder: Keymap | null = null;
  const recorderBeganAnew = () => put({ recorded: [], recordedOffer: null, openRow: null, restarted: true });

  function onStatus(status: Status) {
    const before = state.status;
    put({ status });
    // This window began while the service was not there.
    if (before.mode === 'offline' && status.mode !== 'offline' && beginning !== 'no' && !state.ready) void doing(begin);
    // Without an answer nobody knows whether it goes on, and what was saved of it.
    if (before.recording === null && status.recording !== null) put({ asked: false, note: null });
    if (status.recording === null && status.mode !== 'offline' && state.saved !== null && before.recording === null) put({ saved: null });
    // More time was granted: there is nothing left to ask.
    if (state.dialog === 'renew' && before.confirming && !status.confirming && status.refused === null && status.recording !== null) put({ dialog: null, asked: false });
    if (state.dialog === 'record' && status.recording !== null) put({ dialog: null, recorded: [], openRow: null, source: 'record' });
    // The recorder begins anew with other rules, as the service does it.
    const under = status.running?.keymap ?? recordedUnder;
    if (before.recording === null) put({ restarted: false });
    else if (status.recording !== null && under !== recordedUnder) recorderBeganAnew();
    recordedUnder = under;
    // It can end without this window: at the Pause key, or with a pause.
    if (before.recording !== null && status.recording === null) {
      put({ recorded: [], recordedOffer: null, openRow: null, source: 'try', dialog: state.dialog === 'save' || state.dialog === 'renew' ? null : state.dialog });
      if (status.mode !== 'offline') put({ saved: null, note: { is: 'erased', saved: state.saved } });
      // Who erases what was typed means this list, too.
      forget();
    }
    // Also without a new key: the last one may have been released.
    if (status.recording !== null) void doing(lookBack);
  }

  /** `missed`: the service came while the first look at it was under way. */
  let beginning: 'no' | 'now' | 'missed' | 'over' = 'no';
  async function begin(): Promise<void> {
    if (beginning === 'now' || beginning === 'missed') {
      beginning = 'missed';
      return;
    }
    beginning = 'now';
    try {
      await refresh();
      const first = state.profiles.find((p) => p.inUse) ?? state.profiles[0];
      if (first) await open(first.name);
      put({ ready: true });
      beginning = 'over';
    } catch (error) {
      const again = (beginning as string) === 'missed';
      beginning = 'over';
      if (again) return begin();
      // Else the top says so, and it goes on when somebody answers.
      if (state.status.mode !== 'offline') throw error;
    }
  }

  const change = (step: (s: State) => edit.Step) => put(step(state));

  function forget() {
    log.clear();
    put({ openRow: null, lit: [] });
    session?.forget();
  }

  /** To another picture of the same rules, and what is told of it. */
  function turn(is: 'undone' | 'redone' | 'dropped', step: (s: State) => edit.Step) {
    change(step);
    put({ note: { is, profile: state.open, draft: draftOf(state) } });
  }

  /** Back from the rules on trial means back on the keyboard, too: nobody is
   * asked to keep what they just took back. */
  async function undo() {
    const tried = triedOf(state, state.open);
    const leaves = tried !== null && sameKeymap(effective(tried), effective(draftOf(state)));
    turn('undone', edit.undo);
    // It can end by itself in this moment; then there is nothing left to do.
    if (leaves) await backend.back().catch(() => undefined);
  }

  return {
    get: () => state,
    subscribe: (listener: () => void) => {
      listeners.add(listener);
      return () => void listeners.delete(listener);
    },
    words,
    backend,

    start: () =>
      doing(async () => {
        closing?.onAsked(() => put({ dialog: 'leave' }));
        backend.watch(onStatus);
        backend.watchFiles((name) => {
          if (state.docs[name] || state.bad[name]) void doing(async () => take(await backend.load(name)));
        });
        await begin();
      }),

    leave: () => doing(async () => closing?.leave()),

    // Looking
    open: (name: string) => doing(async () => { await open(name); put({ dialog: null }); }),
    select: (key: KeyName) => change((s) => edit.select(s, key)),
    unselect: () => put(edit.unselect()),
    look: (when: Term[]) => put(edit.look(when)),
    lookAt: (at: Address) => change((s) => ({ ...edit.lookAt(s, at), dialog: null })),
    keyboard: (match: string) => put({ match, ...edit.look([]), dialog: null }),
    dialog: (dialog: DialogName | null) => {
      put({ dialog, asked: false, listed: false });
      if (dialog === 'save') void doing(async () => put({ readable: await backend.readable() }));
    },
    prefs: (step: Partial<Prefs>) => {
      const next = { ...state.prefs, ...step };
      savePrefs?.(next);
      put({ prefs: next });
    },

    // Changing
    hear: (key: KeyName, modifiers: KeyName[]) => change((s) => (s.gathering ? chords.gatherAll(s, [...modifiers, key]) : edit.hear(s, key, modifiers))),
    /** A key of the picture. */
    pick: (key: KeyName) => change((s) => (s.gathering ? chords.gatherKey(s, key) : edit.select(s, key))),
    /** Chooses the keys of a chord, or gives up doing so. */
    gather: (on: boolean) => change((s) => (on ? chords.gather(s) : { gathering: null })),
    gathered: () => change(chords.gathered),
    within: (match: string, ms: number) => change((s) => chords.setWithin(s, match, ms)),
    kind: (kind: Kind) => change((s) => edit.chooseKind(s, kind)),
    slot: (slot: SlotName | null) => change((s) => edit.chooseSlot(s, slot)),
    fill: (slot: SlotName, value: Value, stay = false) => change((s) => edit.fillSlot(s, slot, value, stay)),
    switchTo: (layer?: string) => change((s) => edit.switchTo(s, layer)),
    backToPrinted: () => change(edit.backToPrinted),
    undo,
    redo: () => turn('redone', edit.redo),
    dropChanges: () => turn('dropped', edit.dropChanges),
    list: (listed: boolean) => put({ listed }),
    revert: (c: Change) => change((s) => edit.revertChange(s, c)),
    ownKeyboard: (name: string) => change((s) => ({ ...edit.ownKeyboard(s, name), dialog: null })),
    dropKeyboard: (match: string) => change((s) => edit.dropKeyboard(s, match)),
    restoreKeyboard: (match: string) => change((s) => edit.restoreKeyboard(s, match)),
    acceptOffer: (offer: OfferAt, set: Setting) => {
      const rule = ruleAt(draftOf(state), offer.at);
      if (rule?.action.do !== 'tap_hold' || !canEdit(state)) return;
      const { action } = rule;
      change((s) => {
        const step = edit.withDraft(s, withRule(draftOf(s), offer.at, withSetting(action, set)));
        return { ...step, ...edit.settled({ ...s, ...step }) };
      });
    },

    // Applying
    apply: () => doing(apply),
    toStart: async () => {
      if (!canEdit(state)) return;
      change((s) => ({ ...edit.toStart(s), dialog: null }));
      await doing(apply);
    },
    keep: async () => void (await keep()),
    back: () => doing(() => backend.back()),
    pause: () => doing(() => backend.pause()),
    resume: () => doing(() => backend.resume()),
    create: (name: string) =>
      doing(async () => {
        const made = await backend.create(name);
        await refresh();
        await open(made.name);
        put({ dialog: null });
      }),
    copyScript: (name: string, copy: string) =>
      doing(async () => {
        const made = await backend.copyOfScript(name, copy);
        await refresh();
        await open(made.name);
        put({ dialog: null, note: { is: 'copied', name: made.name, using: state.status.profile } });
      }),
    openInEditor: (name: string, place: Place | null) =>
      doing(async () => {
        await backend.openInEditor(name, place);
        put({ note: { is: 'opened', profile: state.open, editor: backend.hasEditor } });
      }),

    // Typing
    tryKey: (key: KeyName, press: boolean) => session?.key(key, press),
    releaseAll: () => session?.releaseAll(),
    /** A field of the window gets the real keys, or no longer. */
    listens: async (where: 'ear' | 'pad', on: boolean) => {
      if (!on && state.listening !== where) return;
      put({ listening: on ? where : null });
      await doing(() => backend.plainKeys(on));
    },
    forget,
    toggleRow: (id: number) => {
      const row = (state.source === 'try' ? state.entries : state.recorded).find((e) => e.id === id);
      const closing = state.openRow === id;
      put({ openRow: closing ? null : id, lit: closing || !row ? [] : [row.card.key] });
    },
    source: (source: State['source']) => put({ source, openRow: null, lit: [] }),
    record: (on: boolean) =>
      doing(async () => {
        put({ asked: on });
        // `onStatus` closes the dialog when the recording really runs.
        if (on) return backend.record(true);
        put({ dialog: null });
        await backend.record(false);
      }),
    /** Asks for ten more minutes, in a window that says what for. */
    renew: () => {
      put({ dialog: 'renew' });
      if (!state.status.confirming) void doing(async () => { put({ asked: true }); await backend.record(true); });
    },
    saveRecording: () =>
      doing(async () => {
        const where = await backend.saveRecording();
        put({ dialog: null, saved: where, note: { is: 'saved', where } });
      }),
  };
}
