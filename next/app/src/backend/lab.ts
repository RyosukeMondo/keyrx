// The backend of the demo page: the real engine, files in memory, two made-up
// keyboards. "Recording" sees only what is typed into this page, but not into a
// field that listens: like the service, it gets no keys then.
import type { Keymap, KeyName } from '../model/keymap.ts';
import { emptyKeymap } from '../model/keymap.ts';
import { shownLeft } from '../model/time.ts';
import { keyFromCode, type Layout } from '../model/keys.ts';
import { demoFiles, type DemoFile } from './demo-files.ts';
import type { RunScript } from './scripts.ts';
import { waitForKeys, type HeldKeys } from './held-keys.ts';
import { cardsIn, readableKeys, readFile, writeFile } from './engine.ts';
import { takenBack } from './changes.ts';
import { hasKeys, keepParts, type Parts } from './parts.ts';
import {
  BackendError, goodName, mustBeEditable,
  type AppRulesOff, type Backend, type EditableProfile, type LoadedProfile, type RecordEnd, type Refused, type Status, type Trial, type TrialEnd,
} from './types.ts';

export interface LabOptions {
  files?: Map<string, DemoFile>;
  active?: string;
  trialSeconds?: number;
  /** Milliseconds: how long to hold the two keys, and how long to wait for it. */
  confirm?: { hold: number; wait: number };
  layout?: () => Layout;
  runScript: RunScript;
  /** Shows a file at a line, as an editor would. */
  show?: (file: DemoFile, line: number) => void;
  /** Where kept rules stay until the page is read again. */
  memory?: Memory;
  /** Hands a file to the user; the demo page downloads it. */
  give?: (name: string, text: string) => void;
}

/** All that outlasts a new look at the page. */
export interface Remembered {
  files: [string, DemoFile][];
  active: string | null;
  /** What keys go through; the file can say something else by now. */
  rules: Keymap | null;
  paused: boolean;
  /** Was on trial then: it is not in the files above. */
  tried?: { name: string; keymap: Keymap; from: Keymap } | null;
}

export interface Memory {
  read: () => Remembered | null;
  /** `false`: it cannot be written. */
  write: (now: Remembered) => boolean;
}

/** For the judge of the tests: what really happens. */
export interface Truth {
  /** What every key goes through, but for a field that listens; null: it is
   * as printed. */
  rules: Keymap | null;
  /** What it would be but for a pause. */
  set: Keymap;
  active: string | null;
  paused: boolean;
  /** Another program changes the keys, and nobody said that keyrx may, too. */
  standsBy: boolean;
  /** When the trial ends, by `performance.now()`. */
  until: number | null;
  /** A part for each set of rules, oldest first. */
  recording: { text: string; rules: Keymap; profile: string | null }[] | null;
  /** When it began to keep them. */
  since: number | null;
  /** When it ends by itself, and who else records. */
  recordUntil: number | null;
  recordingFor: string | null;
  /** Keys are waited for, to begin a recording. */
  waits: boolean;
  /** A field of the window has the keys. */
  plain: boolean;
  /** What a key gives at last with every program that changes keys: `sent` is
   * what keyrx makes of it, or the key itself. */
  others: (sent: KeyName) => KeyName;
  /** What a new start begins with; null: nothing is written down. */
  next: { active: string | null; rules: Keymap | null } | null;
}

/** What only tests and the demo page may do. */
export interface LabBackend extends Backend {
  readonly files: ReadonlyMap<string, DemoFile>;
  /** The keyboard was used, as the service would see it. */
  typed: (code: string, press: boolean) => void;
  /** Somebody saved the file in an editor. */
  editOutside: (name: string, text: string) => void;
  truth: () => Truth;
}

interface OnTrial {
  before: { active: string | null; name: string; text: string | undefined; rules: Keymap | null; paused: boolean };
  /** What was written for the trial. */
  wrote: string | undefined;
  until: number;
  timer: ReturnType<typeof setTimeout>;
  ticking: ReturnType<typeof setInterval>;
  end: (how: TrialEnd) => void;
}

/** Milliseconds between two looks for what is too old in a recording. */
const FORGET = 500;
/** The service asks for the same two. */
const CONFIRM = ['Enter', 'Space'];
/** And ends a recording after so many seconds. */
const RECORD = 600;

/** A page sees no other application. */
function withoutApps(keymap: Keymap): AppRulesOff | null {
  const rules = keymap.keyboards.flatMap((b) => b.rules).filter((r) => r.when.some((term) => term.is === 'app')).length;
  return rules ? { rules, because: 'a page sees no other application' } : null;
}

const micros = () => Math.round(performance.now() * 1000);

export function createLab(options: LabOptions): LabBackend {
  const remembered = options.memory?.read() ?? null;
  const files = options.files ?? (remembered ? new Map(remembered.files) : demoFiles());
  const seconds = options.trialSeconds ?? 15;
  const watchers = new Set<(status: Status) => void>();
  const fileWatchers = new Set<(name: string) => void>();
  let active: string | null = options.active ?? (remembered ? remembered.active : files.keys().next().value ?? null);
  let paused = remembered?.paused ?? false;
  /** What every key goes through, whatever the file says by now. */
  let rules: Keymap | null = null;
  let trial: OnTrial | null = null;
  let recorder: Parts<string | null> | null = null;
  let forgetting: ReturnType<typeof setInterval> | undefined;
  let count = 0;
  let since = 0;
  /** When the recording ends, by `performance.now()`. */
  let recordUntil = 0;
  let ended: RecordEnd | null = null;
  /** A field of the page listens: the keyboards are given back meanwhile. */
  let plain = false;
  /** What stays was written down. */
  let lasts = false;
  const { hold, wait } = options.confirm ?? { hold: 1000, wait: 15_000 };
  let confirming: HeldKeys | null = null;
  let refused: Refused | null = null;
  const down = new Set<string>();

  const fileOf = (name: string): DemoFile => {
    const file = files.get(name);
    if (!file) throw new BackendError(`there is no profile "${name}"`);
    return file;
  };

  async function load(name: string): Promise<LoadedProfile> {
    const { form, file, text } = fileOf(name);
    if (form === 'script') {
      const others = [...files.values()].filter((f) => f.form === 'script').map((f) => [f.file, f.text]);
      try {
        const result = await options.runScript(file, text, Object.fromEntries(others) as Record<string, string>);
        return { good: true, name, form, file, text, ...result };
      } catch (error) {
        if (!(error instanceof BackendError)) throw error;
        return { good: false, name, form, file, problems: error.problems };
      }
    }
    const read = readFile(text);
    const placed = (list: { line: number; message: string }[]) =>
      list.map((p) => ({ place: { file, line: p.line }, message: p.message }));
    if (!read.good) return { good: false, name, form, file, problems: placed(read.problems) };
    const places = read.keymap.keyboards.flatMap((b) => b.rules.map((r) => ({ file, line: r.line })));
    return { good: true, name, form, file, text, keymap: read.keymap, places, notes: placed(read.notes), copy: null };
  }

  const status = (): Status => ({
    full: false,
    mode: paused ? 'paused' : active ? 'remapping' : 'no_profile',
    profile: active,
    running: active !== null && rules && !paused ? { profile: active, keymap: rules, trial: trial !== null } : null,
    trialLeft: trial ? Math.max(0, (trial.until - performance.now()) / 1000) : null,
    keyboards: [
      { name: 'Desk Keyboard', is: 'used', problem: null },
      { name: 'Travel Keyboard', is: 'used', problem: null },
    ],
    recording: recorder ? count : null, recordingFor: null, ended,
    recordingLeft: recorder && Math.max(0, (recordUntil - performance.now()) / 1000),
    confirming: confirming && { keys: CONFIRM, holdSeconds: hold / 1000, left: confirming.left(), notice: false },
    refused, refusedBecause: null, others: [], stuck: [], rulesOff: [], notes: [], hiddenBy: null, frontFrom: null, appRulesOff: rules && withoutApps(rules),
  });
  const tell = () => watchers.forEach((w) => w(status()));

  /** What stays: a trial does not. */
  function remember() {
    const text = trial?.before.text;
    const now = trial ? trial.before : { active, rules, paused };
    const wrote = trial?.wrote;
    const old = [...files].map(([name, f]): [string, DemoFile] => [name, text !== undefined && wrote !== undefined && name === trial?.before.name ? { ...f, text: takenBack(f.text, wrote, text) ?? f.text } : f]);
    const before = text === undefined ? null : readFile(text);
    lasts = options.memory?.write({ files: old, active: now.active, rules: now.rules, paused: now.paused, tried: trial && rules && before?.good ? { name: trial.before.name, keymap: rules, from: before.keymap } : null }) ?? false;
  }
  const ready = (async () => {
    if (options.active === undefined) rules = remembered?.rules ?? null;
    const first = !rules && active !== null && files.has(active) ? await load(active) : null;
    rules ??= first?.good ? first.keymap : emptyKeymap();
    remember();
    tell();
  })();

  /** Like the service: also on a pause and at the Pause key. */
  function erase(how: RecordEnd = 'stopped') {
    if (recorder) ended = how;
    if (confirming) refused = 'stopped';
    confirming?.stop();
    confirming = null;
    clearInterval(forgetting);
    recorder?.free();
    recorder = null;
    count = 0;
  }

  function startRecorder() {
    since = performance.now();
    recorder = keepParts('Desk Keyboard', micros(), rules ?? emptyKeymap(), active);
    count = 0;
    clearInterval(forgetting);
    // The screen says how long it still goes on: the last minute in seconds.
    const left = () => (recordUntil - performance.now()) / 1000;
    let shown = shownLeft(left());
    forgetting = setInterval(() => {
      if (performance.now() >= recordUntil) erase('time');
      else if (!counted() && shownLeft(left()) === shown) return;
      shown = shownLeft(left());
      tell();
    }, FORGET);
  }

  /** Whether there are more or fewer keys than before. */
  function counted(): boolean {
    recorder?.passes(micros());
    const was = count;
    count = recorder?.count() ?? 0;
    return count !== was;
  }

  function askForKeys() {
    [refused, ended] = [null, null];
    confirming?.stop();
    if (paused) {
      confirming = null;
      refused = 'no_keyboard';
      return;
    }
    const over = (held: boolean) => {
      confirming = null;
      refused = held ? null : 'time';
      if (held) recordUntil = performance.now() + RECORD * 1000;
      // One that runs goes on, with all it has.
      if (held && !recorder) startRecorder();
      tell();
    };
    confirming = waitForKeys({ keys: CONFIRM, hold, wait }, [...down], tell, over);
  }

  function endTrial(how: TrialEnd) {
    if (!trial) return;
    const { before, wrote, timer, ticking, end } = trial;
    let merged: string | null = null;
    clearTimeout(timer);
    clearInterval(ticking);
    trial = null;
    if (how !== 'kept') {
      const file = files.get(before.name);
      // What somebody else saved meanwhile stays, as the shell does it.
      const back = file && before.text !== undefined && wrote !== undefined ? takenBack(file.text, wrote, before.text) : null;
      if (file && back !== null) files.set(before.name, { ...file, text: back });
      merged = back !== null && file?.text !== wrote ? before.name : null;
      active = before.active;
      rules = before.rules;
      paused ||= before.paused;
      recorder?.rulesChanged(micros(), rules ?? emptyKeymap(), active);
    }
    remember();
    end(how);
    tell();
    if (merged !== null) fileWatchers.forEach((w) => w(merged ?? ''));
  }

  async function beginTrial(name: string, text?: string, was = text): Promise<Trial> {
    await ready;
    if (text !== undefined) {
      mustBeEditable({ name, form: fileOf(name).form });
      const { text: here } = fileOf(name);
      // The text of a trial goes away with it.
      const stays = trial?.before.name === name && trial.wrote === here ? trial.before.text : here;
      if (stays !== was) throw new BackendError('the file says something else by now', [], 'changed');
    }
    // First: it puts the old text of the file back.
    endTrial('other');
    const file = fileOf(name);
    const before = { active, name, text: text === undefined ? undefined : file.text, rules, paused };
    if (text !== undefined) files.set(name, { ...file, text });
    const found = await load(name);
    if (!found.good) {
      files.set(name, file);
      throw new BackendError('the profile has mistakes', found.problems);
    }
    active = name;
    rules = found.keymap;
    paused = false;
    recorder?.rulesChanged(micros(), rules, active);
    const ended = new Promise<TrialEnd>((end) => {
      const length = seconds * 1000;
      trial = { before, wrote: text, until: performance.now() + length, timer: setTimeout(() => endTrial('time'), length), ticking: setInterval(tell, 200), end };
    });
    remember();
    tell();
    return { seconds, ended };
  }

  function make(name: string, text: string): EditableProfile {
    if (!goodName(name) || files.has(name)) throw new BackendError(`"${name}" cannot be the name of a new profile`);
    files.set(name, { form: 'toml', file: `${name}.toml`, text });
    remember();
    return { name, form: 'toml' };
  }

  /** The promise is rejected, never thrown, like the one of a real service. */
  const later = <T>(work: () => T | Promise<T>): Promise<T> => Promise.resolve().then(work);

  return {
    kind: 'lab',
    hasEditor: false,
    leftover: remembered?.tried ?? null,
    get keeps() { return lasts ? 'page' as const : 'nothing' as const; },
    files,
    watch: (w) => {
      watchers.add(w);
      w(status());
      return () => watchers.delete(w);
    },
    watchFiles: (w) => {
      fileWatchers.add(w);
      return () => fileWatchers.delete(w);
    },
    profiles: () => later(() => [...files].map(([name, { form }]) => ({ name, form, inUse: name === active }))),
    load: (name) => later(() => load(name)),
    apply: (profile, text, was) =>
      later(() => {
        mustBeEditable(profile);
        return beginTrial(profile.name, text, was);
      }),
    use: (name) => later(() => beginTrial(name)),
    keep: () => later(() => endTrial('kept')),
    back: () => later(() => endTrial('asked')),
    create: (name) => later(() => make(name, writeFile(emptyKeymap()))),
    copyOfScript: (name, copy) =>
      later(async () => {
        const found = await load(name);
        if (!found.good) throw new BackendError('the script has mistakes', found.problems);
        return make(copy, found.copy ?? writeFile(found.keymap));
      }),
    openInEditor: (name, place) => later(() => options.show?.(fileOf(name), place?.line ?? 0)),
    pause: () => later(() => { erase(); paused = true; remember(); tell(); }),
    resume: () => later(() => { paused = false; remember(); tell(); }),
    plainKeys: (wanted) => later(() => { plain = wanted; }),
    record: (on) =>
      later(() => {
        if (on) askForKeys();
        else {
          erase('asked');
          refused = null;
        }
        tell();
      }),
    recorded: () =>
      later(() => {
        counted();
        const parts = recorder?.parts() ?? [];
        return parts.map((part) => ({ cards: cardsIn(part, 'Desk Keyboard', parts[0]?.began ?? 0), keymap: part.keymap, profile: part.of, inTheMiddle: part.inTheMiddle }));
      }),
    readable: () => later(() => [...new Set(recorder?.parts().flatMap((part) => readableKeys(part.keymap)))]),
    saveRecording: () =>
      later(() => {
        if (!recorder) throw new BackendError('nothing is recorded');
        const name = 'keyrx-recording.jsonl';
        // The last one has the plain name, as the service and the shell do it.
        const parts = recorder.parts().map((part) => part.recording(true));
        while (parts.length > 1 && !hasKeys(parts.at(-1) ?? '')) parts.pop();
        const before = parts.length - 1;
        parts.forEach((text, i) => options.give?.(i === before ? name : `keyrx-recording.before-${i + 1}.jsonl`, text));
        return { where: name, before };
      }),
    typed: (code, press) => {
      if (press) down.add(code);
      else down.delete(code);
      if (confirming) {
        confirming.key(code, press);
        // Other keys are typed as usual meanwhile.
        if (CONFIRM.includes(code)) return;
      }
      const key = keyFromCode(code, options.layout?.() ?? 'jis');
      if (plain) return;
      if (code === 'Pause' && press && recorder) {
        erase();
        return tell();
      }
      if (!recorder || !key || paused) return;
      recorder.key(micros(), key, press);
      counted();
      tell();
    },
    editOutside: (name, text) => {
      files.set(name, { ...fileOf(name), text });
      remember();
      fileWatchers.forEach((w) => w(name));
    },
    truth: () => ({
      rules: active !== null && !paused ? rules : null, set: rules ?? emptyKeymap(), active, paused, standsBy: false, until: trial?.until ?? null,
      recording: recorder?.parts().map(({ recording, keymap, of }) => ({ text: recording(false), rules: keymap, profile: of })) ?? null, since: recorder && since, recordUntil: recorder && recordUntil, recordingFor: null, waits: confirming !== null, plain, others: (sent) => sent, next: options.memory?.read() ?? null,
    }),
  };
}
