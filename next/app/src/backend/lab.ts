// The backend of the demo page: the real engine, files in memory, two made-up
// keyboards. "Recording" sees only what is typed into this page.
import type { Keymap } from '../model/keymap.ts';
import { emptyKeymap } from '../model/keymap.ts';
import { keyFromCode, type Layout } from '../model/keys.ts';
import { demoFiles, type DemoFile } from './demo-files.ts';
import type { RunScript } from './scripts.ts';
import { waitForKeys, type HeldKeys } from './held-keys.ts';
import { readableKeys, readFile, typeWith, writeFile, type Typed } from './engine.ts';
import {
  BackendError, goodName, mustBeEditable,
  type Backend, type EditableProfile, type LoadedProfile, type Refused, type Status, type Trial, type TrialEnd,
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
  /** Hands a file to the user; the demo page downloads it. */
  give?: (name: string, text: string) => void;
}

/** What only tests and the demo page may do. */
export interface LabBackend extends Backend {
  readonly files: ReadonlyMap<string, DemoFile>;
  /** The keyboard was used, as the service would see it. */
  typed: (code: string, press: boolean) => void;
  /** Somebody saved the file in an editor. */
  editOutside: (name: string, text: string) => void;
}

interface OnTrial {
  before: { active: string | null; name: string; text: string | undefined; rules: Keymap | null };
  until: number;
  timer: ReturnType<typeof setTimeout>;
  ticking: ReturnType<typeof setInterval>;
  end: (how: TrialEnd) => void;
}

/** The service asks for the same two. */
const CONFIRM = ['Enter', 'Space'];

const micros = () => Math.round(performance.now() * 1000);

export function createLab(options: LabOptions): LabBackend {
  const files = options.files ?? demoFiles();
  const seconds = options.trialSeconds ?? 15;
  const watchers = new Set<(status: Status) => void>();
  const fileWatchers = new Set<(name: string) => void>();
  let active: string | null = options.active ?? files.keys().next().value ?? null;
  let paused = false;
  /** What every key goes through, whatever the file says by now. */
  let rules: Keymap | null = null;
  let trial: OnTrial | null = null;
  let recorder: Typed | null = null;
  let count = 0;
  const { hold, wait } = options.confirm ?? { hold: 1000, wait: 15_000 };
  let confirming: HeldKeys | null = null;
  let refused: Refused | null = null;
  const down = new Set<string>();
  let recordedWith: Keymap = emptyKeymap();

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
        return { good: true, name, form, file, ...result, handWritten: true };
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
    return { good: true, name, form, file, keymap: read.keymap, places, notes: placed(read.notes), handWritten: read.handWritten, copy: null };
  }

  const status = (): Status => ({
    mode: paused ? 'paused' : active ? 'remapping' : 'no_profile',
    profile: active,
    running: active !== null && rules && !paused ? { profile: active, keymap: rules, trial: trial !== null } : null,
    trialLeft: trial ? Math.max(0, (trial.until - performance.now()) / 1000) : null,
    keyboards: [
      { name: 'Desk Keyboard', taken: true, problem: null },
      { name: 'Travel Keyboard', taken: true, problem: null },
    ],
    recording: recorder ? count : null,
    confirming: confirming && { keys: CONFIRM, holdSeconds: hold / 1000, left: confirming.left() },
    refused,
  });
  const tell = () => watchers.forEach((w) => w(status()));

  const ready = (async () => {
    const first = active !== null && files.has(active) ? await load(active) : null;
    rules = first?.good ? first.keymap : emptyKeymap();
    tell();
  })();

  /** Like the service: also on a pause and at the Pause key. */
  function erase() {
    if (confirming) refused = 'stopped';
    confirming?.stop();
    confirming = null;
    recorder?.free();
    recorder = null;
    count = 0;
  }

  function startRecorder(keymap: Keymap) {
    recorder?.free();
    recordedWith = keymap;
    recorder = typeWith(recordedWith, 'Desk Keyboard');
    count = 0;
  }

  function askForKeys() {
    refused = null;
    confirming?.stop();
    const over = (held: boolean) => {
      confirming = null;
      refused = held ? null : 'time';
      if (held) startRecorder(rules ?? emptyKeymap());
      tell();
    };
    confirming = waitForKeys({ keys: CONFIRM, hold, wait }, [...down], tell, over);
  }

  function endTrial(how: TrialEnd) {
    if (!trial) return;
    const { before, timer, ticking, end } = trial;
    clearTimeout(timer);
    clearInterval(ticking);
    trial = null;
    if (how !== 'kept') {
      const file = files.get(before.name);
      if (file && before.text !== undefined) files.set(before.name, { ...file, text: before.text });
      active = before.active;
      rules = before.rules;
      if (recorder) startRecorder(rules ?? emptyKeymap());
    }
    end(how);
    tell();
  }

  async function beginTrial(name: string, text?: string): Promise<Trial> {
    await ready;
    // First: it puts the old text of the file back.
    endTrial('other');
    const file = fileOf(name);
    const before = { active, name, text: text === undefined ? undefined : file.text, rules };
    if (text !== undefined) {
      mustBeEditable({ name, form: file.form });
      files.set(name, { ...file, text });
    }
    const found = await load(name);
    if (!found.good) {
      files.set(name, file);
      throw new BackendError('the profile has mistakes', found.problems);
    }
    active = name;
    rules = found.keymap;
    paused = false;
    if (recorder) startRecorder(found.keymap);
    const ended = new Promise<TrialEnd>((end) => {
      const length = seconds * 1000;
      trial = { before, until: performance.now() + length, timer: setTimeout(() => endTrial('time'), length), ticking: setInterval(tell, 200), end };
    });
    tell();
    return { seconds, ended };
  }

  function make(name: string, text: string): EditableProfile {
    if (!goodName(name) || files.has(name)) throw new BackendError(`"${name}" cannot be the name of a new profile`);
    files.set(name, { form: 'toml', file: `${name}.toml`, text });
    return { name, form: 'toml' };
  }

  /** The promise is rejected, never thrown, like the one of a real service. */
  const later = <T>(work: () => T | Promise<T>): Promise<T> => Promise.resolve().then(work);

  return {
    kind: 'lab',
    hasEditor: false,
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
    apply: (profile, keymap) =>
      later(() => {
        mustBeEditable(profile);
        return beginTrial(profile.name, writeFile(keymap));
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
    pause: () => later(() => { erase(); paused = true; tell(); }),
    resume: () => later(() => { paused = false; tell(); }),
    plainKeys: () => later(() => undefined),
    record: (on) =>
      later(() => {
        if (on) askForKeys();
        else {
          erase();
          refused = null;
        }
        tell();
      }),
    recorded: () =>
      later(() => {
        if (!recorder) return { cards: [], keymap: emptyKeymap(), inTheMiddle: false };
        recorder.advance(micros());
        const copy = typeWith(recordedWith, 'Desk Keyboard');
        copy.load(recorder.recording(false), micros());
        const cards = copy.cards();
        copy.free();
        return { cards, keymap: recordedWith, inTheMiddle: false };
      }),
    readable: () => later(() => readableKeys(recordedWith)),
    saveRecording: () =>
      later(() => {
        if (!recorder) throw new BackendError('nothing is recorded');
        const name = 'keyrx-recording.jsonl';
        options.give?.(name, recorder.recording(true));
        return name;
      }),
    typed: (code, press) => {
      if (press) down.add(code);
      else down.delete(code);
      if (confirming) return confirming.key(code, press);
      const key = keyFromCode(code, options.layout?.() ?? 'jis');
      if (code === 'Pause' && press && recorder) {
        erase();
        return tell();
      }
      if (!recorder || !key || paused) return;
      recorder.key(micros(), key, press);
      if (press) count += 1;
      tell();
    },
    editOutside: (name, text) => {
      files.set(name, { ...fileOf(name), text });
      fileWatchers.forEach((w) => w(name));
    },
  };
}
