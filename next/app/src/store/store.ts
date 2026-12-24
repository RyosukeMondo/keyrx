// The one store: the state, and everything that can be done to it.
import { BackendError, type Backend, type Card, type LoadedProfile, type Place, type Status, type Trial } from '../backend/types.ts';
import { effective, numbered, addressId, ruleAt, withRule, type Address, type Change, type Keymap, type KeyName, type Term } from '../model/keymap.ts';
import { createAdvisor, type Offer } from '../typing/advice.ts';
import { createLog, startsOf, type Entry } from '../typing/log.ts';
import { startSession, type Clock, type Session, realClock } from '../typing/session.ts';
import { createWords, type Words } from '../words/words.ts';
import type { Kind, SlotName, Value } from '../words/sentence.ts';
import * as edit from './edit.ts';
import { canEdit, docOf, draftOf, firstState, inUse, pendingIn, type DialogName, type Doc, type Prefs, type State } from './state.ts';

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
  const advisor = createAdvisor();
  let session: Session | null = null;
  let trying: { keymap: Keymap; match: string } | null = null;

  const words = (): Words => createWords(state.prefs.language, state.prefs.layout);

  function put(step: Partial<State>) {
    const before = state;
    state = { ...state, ...step };
    if (before.docs !== state.docs || before.match !== state.match || before.open !== state.open || before.prefs.language !== state.prefs.language) follow();
    listeners.forEach((l) => l());
  }

  /** Gives the try-it field the rules on the screen, applied or not. */
  function follow() {
    const next = { keymap: effective(draftOf(state)), match: state.match };
    const start = { keymap: next.keymap, keyboard: next.match, language: state.prefs.language };
    if (!docOf(state)) return;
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
    const entries = log.see(cards, trying?.keymap ?? draftOf(state));
    state = { ...state, entries, down, offer: offerFor(entries) };
    listeners.forEach((l) => l());
  }

  /** Help for the latest tap-hold key, if a little more time changes it. */
  function offerFor(entries: Entry[]): Offer | null {
    if (!canEdit(state) || !session || !trying) return null;
    const { keymap } = trying;
    const last = entries.findLast((e) => e.now.kind === 'tap' || e.now.kind === 'hold');
    const at = last?.now.line ? numbered(keymap)[last.now.line - 1] : undefined;
    const rule = at && ruleAt(keymap, at);
    if (!last || !at || rule?.action.do !== 'tap_hold') return null;
    const { action } = rule;
    const judge = (after: number) => session?.compare(withRule(keymap, at, { ...action, after })) ?? [];
    return advisor.offer(entries.map((e) => e.now), at.key, action.after, judge);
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
    const doc: Doc = changed
      ? { ...old, loaded, applied: loaded.keymap }
      : { loaded, applied: loaded.keymap, draft: loaded.keymap, past: old?.past ?? [] };
    docs[loaded.name] = doc;
    put({ docs, bad });
  }

  async function open(name: string) {
    if (!state.docs[name]) take(await backend.load(name));
    const first = state.docs[name]?.draft.keyboards;
    const match = first?.some((b) => b.match === '*') ? '*' : first?.[0]?.match ?? '*';
    put({ open: name, match, ...edit.look([]), openRow: null });
  }

  const refresh = async () => put({ profiles: await backend.profiles() });

  async function runTrial(begin: () => Promise<Trial>, name: string, applied: Keymap | null) {
    put({ busy: true, note: null, dialog: null });
    const trial = await begin();
    put({ busy: false });
    await refresh();
    const how = await trial.ended;
    const { t } = words();
    if (how === 'kept') {
      if (applied) take(await reloaded(name, applied));
      put({ note: { text: t.trial.kept, bad: false } });
    } else {
      put({ note: { text: how === 'time' || how === 'asked' ? t.trial.ended[how] : t.trial.ended.other, bad: false } });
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
    if (doc.loaded.form !== 'toml' || !pendingIn(doc).count) {
      if (!inUse(state)) await runTrial(() => backend.use(name), name, null);
      return;
    }
    const keymap = effective(doc.draft);
    await runTrial(() => backend.apply({ name, form: 'toml' }, keymap), name, keymap);
  }

  async function lookBack() {
    const { cards, rules, keymap, inTheMiddle } = await backend.recorded(state.prefs.language);
    const starts = startsOf(cards);
    const recorded = cards.map((card, id) => ({ id, card, now: card, keymap, rules: rules[id] ?? {}, start: starts[id] ?? 0 }));
    put({ recorded, inTheMiddle });
  }

  function onStatus(status: Status) {
    put({ status });
    // Also without a new key: the last one may have been released.
    if (status.recording !== null) void doing(lookBack);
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
    dropChanges: () => change((s) => ({ ...edit.dropChanges(s), note: { text: words().t.bar.dropped, bad: false } })),
    revert: (c: Change) => change((s) => edit.revertChange(s, c)),
    ownKeyboard: (name: string) => change((s) => ({ ...edit.ownKeyboard(s, name), dialog: null })),
    dropKeyboard: (match: string) => change((s) => edit.dropKeyboard(s, match)),
    acceptOffer: (offer: Offer) => {
      const at = trying && offerAddress(offer);
      const rule = at && ruleAt(draftOf(state), at);
      if (!at || rule?.action.do !== 'tap_hold') return;
      const { action } = rule;
      advisor.accept(offer);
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
        put({ note: { text: words().t.script.opened, bad: false } });
      }),

    // Typing
    tryKey: (key: KeyName, press: boolean) => session?.key(key, press),
    releaseAll: () => session?.releaseAll(),
    plainKeys: (wanted: boolean) => doing(async () => put({ plain: await backend.plainKeys(wanted) })),
    forget: () => {
      log.clear();
      advisor.clear();
      put({ openRow: null, lit: null });
      session?.forget();
    },
    toggleRow: (id: number) => {
      const row = (state.source === 'try' ? state.entries : state.recorded).find((e) => e.id === id);
      const closing = state.openRow === id;
      put({ openRow: closing ? null : id, lit: closing ? null : row?.card.key ?? null });
    },
    source: (source: State['source']) => put({ source, openRow: null, lit: null }),
    record: (on: boolean) =>
      doing(async () => {
        await backend.record(on);
        put({ dialog: null, recorded: [], openRow: null, source: on ? 'record' : 'try' });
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

