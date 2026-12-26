// Somebody who works in front of the window, step by step, and a judge who
// reads every text on it after each step (`truth.test.ts`).
import { vi } from 'vitest';
import type { Reason } from '../../src/backend/reason.ts';
import type { Truth } from '../../src/backend/lab.ts';
import type { Keymap } from '../../src/model/keymap.ts';
import { draftOf, isScript } from '../../src/store/state.ts';
import { unreturnedOf } from '../../src/store/doc.ts';
import { wouldLose } from '../../src/store/leaving.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { chordActs } from './chord-work.ts';
import { CLAIMS, missing, type Case, type Log } from './claims.ts';
import { engineFromDisk, runScript } from './engine.ts';
import { FILE_ASIDE, fileActs } from './file-work.ts';
import { Ledger } from './ledger.ts';
import { listenToTexts, screenOf, type Screen, type Spoken } from './spoken.ts';
import { DESK as PLUGS } from './fake-host.ts';
import { asFile, KEYBOARDS, KEYS, keymapIn, OUTS, PRESSES, reaches, WORLDS, type World } from './world.ts';

const LIMITS = [100, 200];
const PROFILES = ['はじめて', '仕事', 'vim', '書きかけ'];
/** What is typed elsewhere: never into a field of the window. */
const DESK = ['D', 'G', 'Q'];

const scripts = new Map<string, Keymap>();
/** Once, before all tests. */
export async function prepare(): Promise<void> {
  engineFromDisk();
  const made = WORLDS['demo']?.(false);
  for (const name of ['vim']) {
    const file = made?.file(name);
    if (file) scripts.set(file.text, (await runScript(`${name}.rhai`, file.text, {})).keymap);
  }
  listenToTexts();
}

export const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);

/** Works like a person in front of the window, and keeps a log of it. */
export class Worker {
  readonly store: Store;
  readonly log: Log;
  screen: Screen = { html: '', texts: [] };
  readonly world: World;
  /** The files as they are when this window is gone: without its trial. */
  readonly calmFiles = new Map<string, string>();
  /** The same, but the last one without mistakes. */
  private readonly goodFiles = new Map<string, string>();
  /** What became of the files that others changed. */
  readonly files = new Map<string, 'changed' | 'broken' | 'repaired'>();
  wasGone = false;
  readonly ledger: Ledger;
  /** What the window had said before the last step. */
  told: Spoken[] = [];
  /** Drafts with changes, which only this person may take away. */
  private drafts = new Map<string, string>();
  readonly next: () => number;
  private last: Truth;

  constructor(world: World, next: () => number) {
    this.world = world;
    this.next = next;
    this.store = createStore({ backend: world.backend, prefs: { language: 'ja', theme: 'auto', layout: 'jis' } });
    this.last = world.truth();
    this.ledger = new Ledger(this);
    this.log = { ledger: this.ledger, calmText: (name) => this.calmFiles.get(name) ?? '', calm: this.last, tried: null, ended: null, kept: [], desk: [], saved: [], savedBefore: [], turned: null, recorded: null, tries: [], hits: [], away: false, everAway: false, unsaved: [], shown: false };
  }

  pick<T>(all: readonly T[]): T { return all[Math.floor(this.next() * all.length)] as T; }
  get s() { return this.store.get(); }

  /** Whether a button is there and can be pressed. */
  can(id: string): boolean {
    const tag = new RegExp(`<button[^>]* id="${id}"[^>]*>`).exec(this.screen.html)?.[0];
    return tag !== undefined && !tag.includes('disabled=""');
  }

  /** Work with the mouse: the field that listened does so no longer. */
  async leaveField() {
    if (this.s.listening) void this.store.listens(this.s.listening, false);
    await pass(20);
  }

  async type(key: string, ms: number) {
    const { rules, plain, recording } = this.world.truth();
    this.world.type(key, true);
    if (rules && !plain && recording !== null) this.log.desk.push({ at: performance.now(), key });
    await pass(ms);
    this.world.type(key, false);
    await pass(30);
  }

  async record() {
    this.store.dialog('record');
    void this.store.record(true);
    await pass(60);
  }

  async holdBoth() {
    for (const key of ['Enter', 'Space']) this.world.type(key, true);
    await pass(80);
    for (const key of ['Enter', 'Space']) this.world.type(key, false);
    await pass(40);
  }

  change(key = this.pick(KEYS), out = this.pick(OUTS)) {
    this.store.select(key);
    this.store.kind('swap');
    this.store.fill('out', { keys: [out] });
  }

  saveOutside(name: string, text: string) {
    this.saved(name, text);
    this.world.editOutside(name, text);
  }

  saved(name: string, text: string) {
    const before = this.files.get(name);
    this.files.set(name, !keymapIn(text) ? 'broken' : before === 'broken' ? 'repaired' : 'changed');
    this.ledger.wrote(name, text);
  }

  turn(what: string, work: () => unknown) {
    void work();
    this.log.turned = what;
  }

  readonly acts: Record<string, () => unknown> = {
    ...chordActs(this),
    ...fileActs(this),
    split: () => this.store.ownKeyboard(this.pick(KEYBOARDS)),
    drop: () => {
      const own = draftOf(this.s).keyboards.filter((b) => b.match !== '*');
      if (own.length) { this.store.dropKeyboard(this.pick(own).match); this.ledger.cleared(this.s.open); }
    },
    view: () => { const all = draftOf(this.s).keyboards; if (all.length) this.store.keyboard(this.pick(all).match); },
    edit: () => this.change(),
    choose: () => { this.store.select(this.pick(KEYS)); this.store.slot('out'); },
    hold: () => {
      this.change('A');
      this.store.kind('tap_hold');
      this.store.fill('hold', { keys: ['LCtrl'] });
      this.store.fill('after', { ms: this.pick(LIMITS) });
    },
    /** Every key switches to other rules while it is held. */
    layer: () => {
      for (const key of KEYS) {
        this.store.look([]);
        this.change(key);
        this.store.kind('tap_hold');
        this.store.switchTo();
      }
      this.store.look([]);
    },
    /** The same keys at another time: the caps look alike. */
    limit: () => { this.store.select('A'); this.store.fill('after', { ms: this.pick(LIMITS) }); },
    print: () => { this.store.select(this.pick(KEYS)); this.store.backToPrinted(); },
    unselect: () => this.store.unselect(),
    list: () => (this.can('list') ? this.store.list(!this.s.listed) : null),
    undo: () => (this.can('undo') ? this.turn('undo', this.store.undo) : null),
    redo: () => (this.can('redo') ? this.turn('redo', this.store.redo) : null),
    more: async () => {
      if (!this.can('apply') || this.s.dialog) return;
      void this.store.apply();
      await pass(60);
      this.change();
      this.store.list(true);
    },
    dropAll: () => (this.s.listed && this.can('list') ? this.turn('drop', this.store.dropChanges) : null),
    ask: () => (this.can('start') ? this.store.dialog('start') : null),
    start: () => { if (this.can('start')) { this.ledger.cleared(this.s.open); this.store.dialog('start'); this.told = screenOf(this.store).texts; void this.store.toStart(); } },
    apply: () => (this.can('apply') ? void this.store.apply() : null),
    keep: () => (this.s.status.trialLeft === null ? null : void this.store.keep()),
    back: () => (this.s.status.trialLeft === null ? null : void this.store.back()),
    over: () => pass(700),
    open: () => void this.store.open(this.pick(PROFILES)),
    work: () => void this.store.open('仕事'),
    vim: () => void this.store.open('vim'),
    pause: () => (this.can('pause') ? void this.store.pause() : null),
    resume: () => (this.can('resume') ? void this.store.resume() : null),
    profiles: () => this.store.dialog('profiles'),
    keyboards: () => (this.can('keyboard') && this.s.open && this.s.docs[this.s.open] ? this.store.dialog('keyboards') : null),
    demo: () => (this.world.service ? null : this.store.dialog('demo')),
    copyAsk: () => (isScript(this.s) ? this.store.dialog('copy') : null),
    copy: () => (isScript(this.s) ? void this.store.copyScript('vim', `vim-${this.s.profiles.length}`) : null),
    file: () => { if (isScript(this.s)) { this.log.shown = true; void this.store.openInEditor('vim', null); } },
    outside: () => {
      const name = this.pick(['はじめて', 'はじめて', '仕事']);
      const text = this.pick([
        `version = 1\n# mine\n[[keyboard]]\n[keyboard.keys]\nS = "${this.pick(OUTS)}"\n`,
        'version = 1\n[[keyboard]]\n[keyboard.keys]\nS = "Nothing"\n',
      ]);
      this.saveOutside(name, text);
    },
    onlyDesk: () => this.saveOutside('はじめて', 'version = 1\n[[keyboard]]\nmatch = "Desk Keyboard"\n[keyboard.keys]\nS = "Tab"\n'),
    record: async () => {
      if (!this.can('record')) return;
      await this.record();
      if (this.next() < 0.8) await this.holdBoth();
    },
    /** Another remapper starts while the two keys are waited for. */
    between: async () => { if (this.can('record')) { await this.record(); this.world.service?.remappers(['PowerToys']); } },
    late: async () => { if (this.can('record')) { await this.record(); await pass(2100); } },
    stop: () => (this.can('stop') ? void this.store.record(false) : null),
    save: async () => {
      if (!this.can('save')) return;
      this.store.dialog('save');
      await pass(40);
      if (this.s.status.recording) void this.store.saveRecording();
    },
    pauseKey: () => this.world.type('Pause', true),
    desk: async () => { for (let i = 0; i < 3; i += 1) await this.type(this.pick(DESK), 20); },
    long: async () => { await this.type(this.pick(DESK), 20); await pass(this.pick([50_000, 125_000])); },
    ear: () => void this.store.listens('ear', true),
    pad: async () => {
      if (!screenOf(this.store).html.includes('id="pad"')) return;
      void this.store.listens('pad', true);
      await pass(40);
      const [key, ms] = [this.pick(KEYS), this.pick(PRESSES)];
      // The page and the service both get to see it.
      this.log.tries.push(this.judgedBy());
      this.world.type(key, true);
      this.store.tryKey(key, true);
      await pass(ms);
      this.world.type(key, false);
      this.store.tryKey(key, false);
      await pass(300);
    },
    // While a field listens, the service does not tell who else wants plain keys.
    others: () => (this.s.listening ? null : this.world.service?.others(this.next() < 0.3)),
    remapper: () => this.world.service?.remappers(this.pick([[], [], [], ['PowerToys'], ['PowerToys', 'AutoHotkey']])),
    anyway: () => (this.can('anyway') ? void this.store.resume() : null),
    theirs: () => this.world.service?.theirs(this.pick([null, '/usr/bin/python3 (4711)'])),
    stopTheirs: () => (this.can('stop-other') ? void this.store.record(false) : null),
    near: () => pass(Math.max(0, (this.world.truth().recordUntil ?? 0) - performance.now() - this.pick([170_000, 40_000]))),
    recording: async () => { if (this.can('record')) { await this.record(); await this.holdBoth(); } },
    renewAsk: async () => { if (this.can('renew')) { this.store.renew(); await pass(60); } },
    renewLate: async () => { if (this.can('renew')) { this.store.renew(); await pass(2100); } },
    renew: async () => {
      if (!this.can('renew')) return;
      this.store.renew();
      await pass(60);
      if (this.next() < 0.6) await this.holdBoth();
      else if (this.next() < 0.5) await pass(2100);
    },
    // What can happen to a computer at any time.
    plug: () => this.world.service?.wire.plug(this.pick([PLUGS, PLUGS, [], PLUGS.slice(2), PLUGS.slice(0, 1), PLUGS.map((k) => (k.state === 'ok' ? { ...k, state: 'failed' } : k)), PLUGS.map((k, i) => (i === 1 ? { ...k, state: 'failed' } : k))])),
    whole: () => this.world.service?.wire.plug(PLUGS),
    trouble: () => (this.next() < 0.5 ? this.world.service?.wire.block(this.pick(['emergency', 'pass_through'])) : null),
    /** What the service wants its user to know. */
    note: () => { if (this.world.service) this.world.service.wire.note(this.pick<Reason[]>([[], [{ kind: 'kept_changed', profile: '仕事' }], [{ kind: 'kept_damaged' }], [{ kind: 'kept_unusable', profile: '仕事', because: { kind: 'profile_has_problems', profile: '仕事' } }]])); },
    /** It cannot count how often it crashed, and touches nothing. */
    keysLost: () => { if (this.next() < 0.5) this.world.service?.wire.lost(); },
    uncounted: () => { if (this.next() < 0.5) this.world.service?.wire.uncounted(); },
    bare: () => (this.next() < 0.5 ? this.world.service?.wire.bare() : null),
    lock: () => this.world.service?.wire.lock(this.next() < 0.4),
    deskFails: () => this.world.service?.wire.plug(PLUGS.map((k, i) => (i === 0 ? { ...k, state: 'failed' } : k))),
    alikeOn: () => this.world.service?.wire.alike(true),
    noneIn: () => this.world.service?.wire.plug([]),
    noneWorks: () => this.world.service?.wire.plug(PLUGS.map((k) => (k.state === 'ok' ? { ...k, state: 'failed' } : k))),
    spoil: () => this.saveOutside(this.s.open ?? 'はじめて', 'version = 1\n[[keyboard]]\n[keyboard.keys]\nS = "Nothing"\n'),
    away: () => this.world.service?.wire.lock(true),
    alike: () => this.world.service?.wire.alike(this.next() < 0.5),
    ten: () => pass(605_000),
    stuck: () => this.world.service?.stuck(this.pick([[], ['LCtrl'], ['LCtrl', 'LShift']])),
    die: () => (this.next() < 0.3 ? this.world.service?.die() : null),
    fill: () => (this.next() < 0.4 ? this.world.service?.fill() : null),
    live: () => this.world.service?.live(),
  };

  /** These go on whatever is on the screen, and move no focus. */
  static readonly ASIDE = [...FILE_ASIDE, 'desk', 'long', 'over', 'outside', 'pauseKey', 'others', 'remapper', 'stuck', 'theirs', 'ten', 'near', 'fill', 'die', 'live', 'plug', 'whole', 'trouble', 'note', 'uncounted', 'keysLost', 'bare', 'lock', 'alike', 'onlyDesk', 'deskFails', 'away', 'noneWorks', 'noneIn', 'alikeOn', 'spoil'];

  /** What the next key in the try-it field is judged by. */
  judgedBy(): { name: string; changed: boolean } {
    const { s, world } = this;
    const { until, active, set } = world.truth();
    const from = until !== null && active === s.open ? set : this.onDisk(s.open ?? '');
    const draft = draftOf(s);
    const keyboard = KEYBOARDS.find((k) => reaches(draft, s.match, k));
    // The rules that this keyboard gets, in whichever block they are.
    const gets = (keymap: Keymap | null) => {
      const block = keymap?.keyboards.find((b) => (keyboard === undefined ? b.match === s.match : reaches(keymap, b.match, keyboard)));
      // The time for a chord is nothing without one.
      const chord_within = block?.rules.some((r) => r.with.length) ? block.chord_within : 50;
      return block?.rules.length ? asFile({ keyboards: [{ ...block, match: '*', chord_within }] }) : '';
    };
    return { name: s.open ?? '', changed: gets(from) !== gets(draft) };
  }

  private onDisk(name: string): Keymap | null {
    const file = this.world.file(name);
    return !file ? null : file.form === 'toml' ? keymapIn(file.text) : scripts.get(file.text) ?? null;
  }

  /** Changes that are nowhere but in this window. */
  private unsaved(): Map<string, string> {
    return new Map(Object.entries(this.s.docs).flatMap(([name, doc]): [string, string][] => {
      const text = this.calmFiles.get(name) ?? '';
      if (keymapIn(text)) this.goodFiles.set(name, text);
      // One with mistakes says nothing: the changes are those since it had none.
      const calm = keymapIn(this.goodFiles.get(name) ?? '');
      const draft = asFile(doc.draft);
      if (doc.conflicts.length) return [[name, draft]];
      return doc.loaded.form === 'toml' && (!calm || asFile(calm) !== draft) ? [[name, draft]] : [];
    }));
  }

  get hasDraft() { return this.drafts.size > 0; }

  /** What this step took away without a question, and whether closing the
   * window would. */
  lost(name: string, aside = Worker.ASIDE.includes(name)): string[] {
    const { until } = this.world.truth();
    for (const { name: file } of this.s.profiles) if (until === null || !this.calmFiles.has(file)) this.calmFiles.set(file, this.world.file(file)?.text ?? '');
    const now = this.unsaved();
    const gone = this.ledger.gone(aside);
    this.ledger.settle();
    this.drafts = now;
    this.log.unsaved = [...now.keys()];
    const warns = wouldLose(this.s);
    // What a trial left behind is only in the list of it (`left-behind.test.ts`).
    const needs = now.size > 0 || Object.values(this.s.docs).some((doc) => unreturnedOf(doc) !== null);
    return [
      ...gone,
      ...(warns === needs ? [] : [`${warns ? 'NEEDLESS QUESTION' : 'NO QUESTION'} before the window closes: ${[...now.keys()].join()}`]),
    ];
  }

  /** Told of each step when it is over. */
  afterStep: ((name: string) => void) | null = null;
  /** The last step was nothing that somebody did in this window. */
  aside = false;

  async step(name: string, work = this.acts[name], aside = Worker.ASIDE.includes(name)) {
    this.aside = aside;
    if (!aside) {
      await this.leaveField();
      const { dialog, status } = this.s;
      if (status.confirming && status.recording === null) void this.store.record(false);
      else if (dialog && name !== 'save') this.store.dialog(null);
      await pass(30);
      // Nobody is as quick as the last moment of a trial.
      const { until } = this.world.truth();
      if (until !== null && until - performance.now() < 250) await pass(300);
      this.screen = screenOf(this.store);
      this.see('wait', { ...this.last });
    }
    this.ledger.remember();
    this.told = screenOf(this.store).texts;
    const before = { ...this.last };
    await work?.();
    await pass(80);
    this.see(name, before);
    this.afterStep?.(name);
  }

  /** What became of the trial and of the recording, by the world. */
  see(name: string, before: Truth) {
    const { log, world } = this;
    const now = world.truth();
    this.last = now;
    log.everAway ||= world.service?.wire.session === 'away';
    // Another moment of beginning, although it went on all the while.
    if (now.recording === null && before.recording !== null) log.away = world.service?.wire.session === 'away';
    this.wasGone ||= world.service?.dead() === true;
    if (now.until !== null) {
      log.tried = now.set;
      log.ended = null;
    } else {
      if (before.until !== null) {
        const told = world.service?.wire.trialEnded;
        if (told !== undefined) log.ended = told === 'kept' || told === 'time' || told === 'asked' ? told : 'other';
        else log.ended = name === 'keep' ? 'kept' : name === 'back' || name === 'undo' ? 'asked' : 'time';
        if (name === 'keep' && log.tried) log.kept.push(asFile(log.tried));
      }
      log.calm = now;
    }
    if (now.recording === null && (before.recording !== null || name === 'record') && !world.service?.dead()) {
      if (before.recordUntil !== null) log.recorded = performance.now() - (before.recordUntil - 600_000);
      log.savedBefore = [...log.savedBefore, ...log.saved];
      log.saved = [];
    }
    log.saved.push(...world.recordings.slice(log.saved.length + log.savedBefore.length));
  }

  /** The texts that are not true now. */
  lies(count: Map<string, number>): string[] {
    this.screen = screenOf(this.store);
    const { world, log, s } = this;
    const onDisk = (name: string) => this.onDisk(name);
    const now: Case = { s, world, truth: world.truth(), onDisk, html: this.screen.html, log, said: (path) => this.screen.texts.some((t) => t.path === path) };
    return [...missing(now), ...this.screen.texts.flatMap(({ path, args, text }) => {
      const judge = CLAIMS[path];
      if (!judge) return [];
      count.set(path, (count.get(path) ?? 0) + 1);
      return judge(now, args, text) ? [] : [`${path}: ${text}`];
    })];
  }
}
