// The backend of the demo page: the real engine, files in memory, two made-up
// keyboards. "Recording" sees only what is typed into this page.
import type { Keymap } from '../model/keymap.ts';
import { emptyKeymap, numbered } from '../model/keymap.ts';
import { keyFromCode, type Layout } from '../model/keys.ts';
import { demoFiles, type DemoFile } from './demo-files.ts';
import { readableKeys, readFile, typeWith, writeFile, type Typed } from './engine.ts';
import {
  BackendError, goodName, mustBeEditable,
  type Backend, type EditableProfile, type LoadedProfile, type Status, type Trial, type TrialEnd,
} from './types.ts';

export interface LabOptions {
  files?: Map<string, DemoFile>;
  active?: string;
  trialSeconds?: number;
  layout?: () => Layout;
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
  before: { active: string | null; name: string; text: string | undefined };
  until: number;
  timer: ReturnType<typeof setTimeout>;
  ticking: ReturnType<typeof setInterval>;
  end: (how: TrialEnd) => void;
}

const micros = () => Math.round(performance.now() * 1000);

export function createLab(options: LabOptions = {}): LabBackend {
  const files = options.files ?? demoFiles();
  const seconds = options.trialSeconds ?? 15;
  const watchers = new Set<(status: Status) => void>();
  const fileWatchers = new Set<(name: string) => void>();
  let active: string | null = options.active ?? files.keys().next().value ?? null;
  let paused = false;
  let trial: OnTrial | null = null;
  let recorder: Typed | null = null;
  let count = 0;
  let recordedWith: Keymap = emptyKeymap();

  const fileOf = (name: string): DemoFile => {
    const file = files.get(name);
    if (!file) throw new BackendError(`there is no profile "${name}"`);
    return file;
  };

  function load(name: string): LoadedProfile {
    const { form, file, text, result } = fileOf(name);
    if (form === 'script') {
      const keymap = result ?? emptyKeymap();
      const lines = keymap.keyboards.flatMap((b) => b.rules.map((r) => ({ file, line: r.line })));
      return { good: true, name, form, file, keymap, places: lines, notes: [], handWritten: true, prepared: true };
    }
    const read = readFile(text);
    const placed = (list: { line: number; message: string }[]) =>
      list.map((p) => ({ place: { file, line: p.line }, message: p.message }));
    if (!read.good) return { good: false, name, form, file, problems: placed(read.problems) };
    const places = read.keymap.keyboards.flatMap((b) => b.rules.map((r) => ({ file, line: r.line })));
    return { good: true, name, form, file, keymap: read.keymap, places, notes: placed(read.notes), handWritten: read.handWritten, prepared: false };
  }

  const status = (): Status => ({
    mode: paused ? 'paused' : active ? 'remapping' : 'no_profile',
    profile: active,
    trialLeft: trial ? Math.max(0, (trial.until - performance.now()) / 1000) : null,
    keyboards: [
      { name: 'Desk Keyboard', taken: true, problem: null },
      { name: 'Travel Keyboard', taken: true, problem: null },
    ],
    recording: recorder ? count : null,
  });
  const tell = () => watchers.forEach((w) => w(status()));

  function startRecorder() {
    recorder?.free();
    const now = active ? load(active) : null;
    recordedWith = now?.good ? now.keymap : emptyKeymap();
    recorder = typeWith(recordedWith, 'Desk Keyboard', 'ja');
    count = 0;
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
      if (recorder) startRecorder();
    }
    end(how);
    tell();
  }

  function beginTrial(name: string, text?: string): Trial {
    const file = fileOf(name);
    endTrial('other');
    const before = { active, name, text: text === undefined ? undefined : file.text };
    if (text !== undefined) {
      mustBeEditable({ name, form: file.form });
      files.set(name, { ...file, text });
    }
    const found = load(name);
    if (!found.good) {
      files.set(name, file);
      throw new BackendError('the profile has mistakes', found.problems);
    }
    active = name;
    paused = false;
    if (recorder) startRecorder();
    const ended = new Promise<TrialEnd>((end) => {
      const length = seconds * 1000;
      trial = { before, until: performance.now() + length, timer: setTimeout(() => endTrial('time'), length), ticking: setInterval(tell, 200), end };
    });
    tell();
    return { seconds, ended };
  }

  function make(name: string, keymap: Keymap): EditableProfile {
    if (!goodName(name) || files.has(name)) throw new BackendError(`"${name}" cannot be the name of a new profile`);
    files.set(name, { form: 'toml', file: `${name}.toml`, text: writeFile(keymap) });
    return { name, form: 'toml' };
  }

  /** The promise is rejected, never thrown, like the one of a real service. */
  const later = <T>(work: () => T): Promise<T> => Promise.resolve().then(work);

  return {
    kind: 'lab',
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
    create: (name) => later(() => make(name, emptyKeymap())),
    copyOfScript: (name, copy) =>
      later(() => {
        const found = load(name);
        if (!found.good) throw new BackendError('the script has mistakes', found.problems);
        return make(copy, found.keymap);
      }),
    openInEditor: (name, place) => later(() => options.show?.(fileOf(name), place?.line ?? 0)),
    pause: () => later(() => { paused = true; tell(); }),
    resume: () => later(() => { paused = false; tell(); }),
    plainKeys: () => later(() => 'plain' as const),
    record: (on) =>
      later(() => {
        if (on) startRecorder();
        else {
          recorder?.free();
          recorder = null;
          count = 0;
        }
        tell();
      }),
    recorded: (language) =>
      later(() => {
        if (!recorder) return { cards: [], rules: {}, keymap: emptyKeymap(), inTheMiddle: false };
        recorder.advance(micros());
        const copy = typeWith(recordedWith, 'Desk Keyboard', language);
        copy.load(recorder.recording(false), micros());
        const cards = copy.cards();
        copy.free();
        const rules = Object.fromEntries(numbered(recordedWith).map((at, i) => [i + 1, at]));
        return { cards, rules, keymap: recordedWith, inTheMiddle: false };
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
      const key = keyFromCode(code, options.layout?.() ?? 'jis');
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
