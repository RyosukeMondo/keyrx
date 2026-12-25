// Somebody who works in front of the window, step by step, and a judge who
// reads every text on it after each step (`truth.test.ts`).
import { vi } from 'vitest';
import type { Truth } from '../../src/backend/lab.ts';
import type { Keymap } from '../../src/model/keymap.ts';
import { draftOf, isScript } from '../../src/store/state.ts';
import { createStore, type Store } from '../../src/store/store.ts';
import { CLAIMS, type Case, type Log } from './claims.ts';
import { engineFromDisk, runScript } from './engine.ts';
import { listenToTexts, screenOf, type Screen } from './spoken.ts';
import { asFile, KEYBOARDS, KEYS, keymapIn, PRESSES, WORLDS, type World } from './world.ts';

const OUTS = ['Escape', 'Delete', 'Tab'];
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
  private readonly next: () => number;
  private last: Truth;

  constructor(world: World, next: () => number) {
    this.world = world;
    this.next = next;
    this.store = createStore({ backend: world.backend, prefs: { language: 'ja', theme: 'auto', layout: 'jis' } });
    this.last = world.truth();
    this.log = { calm: this.last, tried: null, ended: null, kept: [], desk: [], saved: [], savedBefore: [], turned: null, recorded: null, shown: false };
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

  change(key = this.pick(KEYS)) {
    this.store.select(key);
    this.store.kind('swap');
    this.store.fill('out', { keys: [this.pick(OUTS)] });
  }

  turn(what: string, work: () => unknown) {
    void work();
    this.log.turned = what;
  }

  readonly acts: Record<string, () => unknown> = {
    split: () => this.store.ownKeyboard(this.pick(KEYBOARDS)),
    drop: () => {
      const own = draftOf(this.s).keyboards.filter((b) => b.match !== '*');
      if (own.length) this.store.dropKeyboard(this.pick(own).match);
    },
    view: () => this.store.keyboard(this.pick(draftOf(this.s).keyboards).match),
    edit: () => this.change(),
    choose: () => { this.store.select(this.pick(KEYS)); this.store.slot('out'); },
    hold: () => {
      this.change('A');
      this.store.kind('tap_hold');
      this.store.fill('hold', { keys: ['LCtrl'] });
      this.store.fill('after', { ms: this.pick(LIMITS) });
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
    start: () => (this.can('start') ? void this.store.toStart() : null),
    apply: () => (this.can('apply') ? void this.store.apply() : null),
    keep: () => (this.s.status.trialLeft === null ? null : void this.store.keep()),
    back: () => (this.s.status.trialLeft === null ? null : void this.store.back()),
    over: () => pass(700),
    open: () => void this.store.open(this.pick(PROFILES)),
    vim: () => void this.store.open('vim'),
    pause: () => (this.can('pause') ? void this.store.pause() : null),
    resume: () => (this.can('resume') ? void this.store.resume() : null),
    profiles: () => this.store.dialog('profiles'),
    keyboards: () => (this.can('keyboard') && this.s.open && this.s.docs[this.s.open] ? this.store.dialog('keyboards') : null),
    demo: () => (this.world.service ? null : this.store.dialog('demo')),
    copyAsk: () => (isScript(this.s) ? this.store.dialog('copy') : null),
    copy: () => (isScript(this.s) ? void this.store.copyScript('vim', `vim-${this.s.profiles.length}`) : null),
    file: () => { if (isScript(this.s)) { this.log.shown = true; void this.store.openInEditor('vim', null); } },
    outside: () => this.world.editOutside('はじめて', this.pick([
      `version = 1\n# mine\n[[keyboard]]\n[keyboard.keys]\nS = "${this.pick(OUTS)}"\n`,
      'version = 1\n[[keyboard]]\n[keyboard.keys]\nS = "Nothing"\n',
    ])),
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
      void this.store.listens('pad', true);
      await pass(40);
      const [key, ms] = [this.pick(KEYS), this.pick(PRESSES)];
      // The page and the service both get to see it.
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
    renew: async () => {
      if (!this.can('renew')) return;
      this.store.renew();
      await pass(60);
      if (this.next() < 0.6) await this.holdBoth();
      else if (this.next() < 0.5) await pass(2100);
    },
    ten: () => pass(605_000),
    stuck: () => this.world.service?.stuck(this.pick([[], ['LCtrl'], ['LCtrl', 'LShift']])),
    // During a trial the shell sees to the file: a test of `src-tauri/core` has that.
    die: () => (this.next() < 0.3 && this.world.truth().until === null ? this.world.service?.die() : null),
    fill: () => (this.next() < 0.5 && this.world.truth().until === null ? this.world.service?.fill() : null),
    live: () => this.world.service?.live(),
  };

  /** These go on whatever is on the screen, and move no focus. */
  static readonly ASIDE = ['desk', 'long', 'over', 'outside', 'pauseKey', 'others', 'remapper', 'stuck', 'theirs', 'ten', 'near', 'fill', 'die', 'live'];

  async step(name: string) {
    if (!Worker.ASIDE.includes(name)) {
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
    const before = { ...this.last };
    await this.acts[name]?.();
    await pass(80);
    this.see(name, before);
  }

  /** What became of the trial and of the recording, by the world. */
  see(name: string, before: Truth) {
    const { log, world } = this;
    const now = world.truth();
    this.last = now;
    if (now.until !== null) {
      log.tried = now.set;
      log.ended = null;
    } else {
      if (before.until !== null) {
        log.ended = name === 'keep' ? 'kept' : name === 'back' || name === 'undo' ? 'asked' : 'time';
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
    const onDisk = (name: string) => {
      const file = world.file(name);
      return !file ? null : file.form === 'toml' ? keymapIn(file.text) : scripts.get(file.text) ?? null;
    };
    const now: Case = { s, world, truth: world.truth(), onDisk, html: this.screen.html, log };
    return this.screen.texts.flatMap(({ path, args, text }) => {
      const judge = CLAIMS[path];
      if (!judge) return [];
      count.set(path, (count.get(path) ?? 0) + 1);
      return judge(now, args, text) ? [] : [`${path}: ${text}`];
    });
  }
}
