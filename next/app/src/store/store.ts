// The one store: the state, and everything that can be done to it.
import { BackendError, type Backend, type Card, type LoadedProfile, type Place, type Status, type Trial } from '../backend/types.ts';
import { effective, emptyKeymap, numbered, addressId, ruleAt, withRule, type Address, type Change, type Keymap, type KeyName, type Term } from '../model/keymap.ts';
import { adviceFor, type Offer } from '../typing/advice.ts';
import { createLog, startsOf, type Entry } from '../typing/log.ts';
import { startSession, type Clock, type Session, realClock } from '../typing/session.ts';
import { createWords, type Words } from '../words/words.ts';
import type { Kind, SlotName, Value } from '../words/sentence.ts';
import * as edit from './edit.ts';
import { fileRuns, tryingOf, type Trying } from './inforce.ts';
import { canEdit, docOf, draftOf, firstState, isSafe, pendingIn, type DialogName, type Doc, type Prefs, type State } from './state.ts';

export interface StoreParts {
  backend: Backend;
  prefs: Prefs;
  savePrefs?: (prefs: Prefs) => void;
  clock?: Clock;
}

export type Store = ReturnType<typeof createStore>;

export function createStore({ backend, prefs, savePrefs, clock = realClock }: StoreParts) {
  let state = firstState(prefs);
  const listeners = new Set<() => void>();
  const log = createLog();
  let session: Session | null = null;
  let trying: Trying | null = null;

  const words = (): Words => createWords(state.prefs.language, state.prefs.layout);

  function put(step: Partial<State>) {
    const before = state;
    state = { ...state, ...step };
    if (before.docs !== state.docs || before.match !== state.match || before.open !== state.open || before.prefs.language !== state.prefs.language) follow();
    listeners.forEach((l) => l());
  }

  /** Gives the try-it field the rules on the screen, applied or not. */
  function follow() {
    if (!docOf(state)) return;
    const next = tryingOf(state);
    const start = { keymap: next.keymap, keyboard: next.keyboard, language: state.prefs.language };
    if (!session) {
      trying = next;
      session = startSession(start, ({ cards, down }) => heard(cards, down), clock);
      return;
    }
    // Keys that are still down are released under the old rules first.
    session.releaseAll();
    trying = next;
    session.use(start.keymap, start.keyboard, start.language);
  }

  function heard(cards: Card[], down: KeyName[]) {
    const entries = trying ? log.see(cards, trying.keymap, trying.setting) : [];
    state = { ...state, entries, down, offer: offerFor(entries) };
    listeners.forEach((l) => l());
  }

  /** Help for the latest tap-hold key, if a little more time changes it. */
  function offerFor(entries: Entry[]): Offer | null {
    if (!canEdit(state) || !session || !trying) return null;
    const { keymap, setting } = trying;
    // What was typed under another profile or for another keyboard says nothing about this one, and an
    // old verdict that has changed since is no news.
    const mine = entries.filter((e) => e.setting.profile === setting.profile && e.setting.match === setting.match);
    const last = mine.findLast((e) => e.now.kind === 'tap' || e.now.kind === 'hold');
    const at = last?.now.line ? numbered(keymap)[last.now.line - 1] : undefined;
    const rule = at && ruleAt(keymap, at);
    if (!last || !at || rule?.action.do !== 'tap_hold') return null;
    const { action } = rule;
    const judge = (after: number) => session?.compare(withRule(keymap, at, { ...action, after })) ?? [];
    const presses = mine.map((e) => ({ id: e.id, card: e.now, start: e.start }));
    const offer = adviceFor(presses, { key: at.key, tap: action.tap, after: action.after, judge });
    const about = mine.find((e) => e.id === offer?.id);
    return about?.card.kind === about?.now.kind ? offer : null;
  }

  function fail(error: unknown) {
    const text = error instanceof Error ? error.message : typeof error === 'string' ? error : JSON.stringify(error);
    const more = error instanceof BackendError ? error.problems.map((p) => p.message) : [];
    put({ note: { text: [`${words().t.problems.failed}: ${text}`, ...more].join(' / '), bad: true }, busy: false });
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
      delete docs[loaded.name];
      put({ docs, bad: { ...bad, [loaded.name]: loaded } });
      return;
    }
    delete bad[loaded.name];
    const old = docs[loaded.name];
    const changed = old && pendingIn(old).count > 0 && loaded.form === 'toml';
    const { proven, past, future } = old ?? { proven: [], past: [], future: [] };
    const doc: Doc = { loaded, applied: loaded.keymap, draft: changed ? old.draft : loaded.keymap, proven, past, future };
    docs[loaded.name] = doc;
    put({ docs, bad });
  }

  async function open(name: string) {
    if (!state.docs[name]) take(await backend.load(name));
    put({ open: name, match: edit.firstMatch(state.docs[name]?.draft ?? emptyKeymap()), ...edit.look([]), openRow: null });
  }

  const refresh = async () => put({ profiles: await backend.profiles() });

  /** `written`: the file of the profile gets this text. */
  async function runTrial(begin: () => Promise<Trial>, name: string, keymap: Keymap, written: boolean) {
    const before = state.docs[name];
    const safe = before !== undefined && isSafe(before, keymap);
    put({ busy: true, note: null, dialog: null });
    const trial = await begin();
    // Nobody is asked to keep what is known to be livable. Should that fail,
    // the question appears after all.
    if (safe) await doing(() => backend.keep());
    else put({ busy: false });
    await refresh();
    const how = await trial.ended;
    put({ busy: false });
    const { t } = words();
    if (how === 'kept') {
      if (written) take(await reloaded(name, keymap));
      const doc = state.docs[name];
      if (doc) put({ docs: { ...state.docs, [name]: { ...doc, proven: [...doc.proven, keymap] } } });
      const text = !safe ? t.trial.kept : numbered(keymap).length ? t.trial.safeAgain : t.trial.safePlain;
      put({ note: { text, bad: false } });
    } else {
      put({ note: { text: how === 'time' || how === 'asked' ? t.trial.ended[how] : t.trial.ended.other, bad: false, about: name } });
    }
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
    const { running } = state.status;
    const asInFile = !pendingIn(doc).count && !(running?.trial && running.profile === name);
    if (doc.loaded.form !== 'toml' || asInFile) {
      if (!fileRuns(state)) await runTrial(() => backend.use(name), name, effective(doc.applied), false);
      return;
    }
    const keymap = effective(doc.draft);
    await runTrial(() => backend.apply({ name, form: 'toml' }, keymap), name, keymap, true);
  }

  async function lookBack() {
    const { cards, rules, keymap, inTheMiddle } = await backend.recorded(state.prefs.language);
    const starts = startsOf(cards);
    const setting = { profile: state.status.profile ?? '', match: null, split: false, changed: false };
    const recorded = cards.map((card, id) => ({ id, setting, card, now: card, keymap, rules: rules[id] ?? {}, start: starts[id] ?? 0 }));
    if (state.status.recording !== null) put({ recorded, inTheMiddle });
  }

  function onStatus(status: Status) {
    const before = state.status;
    put({ status });
    if (state.dialog === 'record' && status.recording !== null) put({ dialog: null, recorded: [], openRow: null, source: 'record' });
    else if (state.dialog === 'record' && before.confirming !== null && status.confirming === null) put({ unconfirmed: true });
    // It can end without this window: at the Pause key, or with a pause.
    if (before.recording !== null && status.recording === null) put({ recorded: [], openRow: null, source: 'try', dialog: state.dialog === 'save' ? null : state.dialog });
    // Also without a new key: the last one may have been released.
    if (status.recording !== null) void doing(lookBack);
    if (before.keyboards.map((k) => k.name).join() !== status.keyboards.map((k) => k.name).join()) follow();
  }

  const change = (step: (s: State) => edit.Step) => put(step(state));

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
        backend.watch(onStatus);
        backend.watchFiles((name) => {
          if (state.docs[name] || state.bad[name]) void doing(async () => take(await backend.load(name)));
        });
        await refresh();
        const first = state.profiles.find((p) => p.inUse) ?? state.profiles[0];
        if (first) await open(first.name);
        put({ ready: true });
      }),

    // Looking
    open: (name: string) => doing(async () => { await open(name); put({ dialog: null }); }),
    select: (key: KeyName) => change((s) => edit.select(s, key)),
    unselect: () => put(edit.unselect()),
    look: (when: Term[]) => put(edit.look(when)),
    lookAt: (at: Address) => change((s) => ({ ...edit.lookAt(s, at), dialog: null })),
    keyboard: (match: string) => put({ match, ...edit.look([]), dialog: null }),
    dialog: (dialog: DialogName | null) => {
      put({ dialog });
      if (dialog === 'save') void doing(async () => put({ readable: await backend.readable() }));
    },
    prefs: (step: Partial<Prefs>) => {
      const next = { ...state.prefs, ...step };
      savePrefs?.(next);
      put({ prefs: next });
      if (step.language && session && trying) {
        log.retell(session.compare);
        heard(session.compare(trying.keymap), state.down);
      }
      if (step.language && state.status.recording !== null) void doing(lookBack);
    },

    // Changing
    hear: (key: KeyName, modifiers: KeyName[]) => change((s) => edit.hear(s, key, modifiers)),
    kind: (kind: Kind) => change((s) => edit.chooseKind(s, kind)),
    slot: (slot: SlotName | null) => change((s) => edit.chooseSlot(s, slot)),
    fill: (slot: SlotName, value: Value, stay = false) => change((s) => edit.fillSlot(s, slot, value, stay)),
    switchTo: (layer?: string) => change((s) => edit.switchTo(s, layer)),
    backToPrinted: () => change(edit.backToPrinted),
    undo: () => change((s) => ({ ...edit.undo(s), note: { text: words().t.bar.undone, bad: false } })),
    redo: () => change((s) => ({ ...edit.redo(s), note: { text: words().t.bar.redone, bad: false } })),
    dropChanges: () => change((s) => ({ ...edit.dropChanges(s), note: { text: words().t.bar.dropped, bad: false } })),
    revert: (c: Change) => change((s) => edit.revertChange(s, c)),
    ownKeyboard: (name: string) => change((s) => ({ ...edit.ownKeyboard(s, name), dialog: null })),
    dropKeyboard: (match: string) => change((s) => edit.dropKeyboard(s, match)),
    acceptOffer: (offer: Offer) => {
      const at = trying && offerAddress(offer);
      const rule = at && ruleAt(draftOf(state), at);
      if (!at || rule?.action.do !== 'tap_hold') return;
      const { action } = rule;
      change((s) => {
        const step = edit.withDraft(s, withRule(draftOf(s), at, { ...action, after: offer.to }));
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
    keep: () => doing(() => backend.keep()),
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
        put({ dialog: null, note: { text: words().t.script.copied(made.name), bad: false } });
      }),
    openInEditor: (name: string, place: Place | null) =>
      doing(async () => {
        await backend.openInEditor(name, place);
        put({ note: { text: backend.hasEditor ? words().t.script.opened : words().t.script.shown, bad: false } });
      }),

    // Typing
    tryKey: (key: KeyName, press: boolean) => session?.key(key, press),
    releaseAll: () => session?.releaseAll(),
    plainKeys: (wanted: boolean) => doing(async () => put({ plain: await backend.plainKeys(wanted) })),
    forget: () => {
      log.clear();
      put({ openRow: null, lit: [] });
      session?.forget();
    },
    toggleRow: (id: number) => {
      const row = (state.source === 'try' ? state.entries : state.recorded).find((e) => e.id === id);
      const closing = state.openRow === id;
      put({ openRow: closing ? null : id, lit: closing || !row ? [] : [row.card.key] });
    },
    source: (source: State['source']) => put({ source, openRow: null, lit: [] }),
    record: (on: boolean) =>
      doing(async () => {
        put({ unconfirmed: false });
        // `onStatus` closes the dialog when the recording really runs.
        if (on) return backend.record(true);
        put({ dialog: null });
        await backend.record(false);
      }),
    saveRecording: () =>
      doing(async () => {
        const where = await backend.saveRecording();
        put({ dialog: null, note: { text: words().t.record.saved(where), bad: false } });
      }),
  };

  function offerAddress(offer: Offer): Address | undefined {
    const entry = state.entries.find((e) => e.id === offer.id);
    const at = entry?.now.line && trying ? numbered(trying.keymap)[entry.now.line - 1] : undefined;
    return at && numbered(draftOf(state)).find((a) => addressId(a) === addressId(at));
  }
}

