// The service and the shell as `protocol.rs` and `src-tauri` describe them,
// with files in memory. Answers are plain JSON, as they come over the socket.
import { demoFiles } from '../../src/backend/demo-files.ts';
import { readableKeys, readFile } from '../../src/backend/engine.ts';
import { Lab } from '../../src/engine/keyrx_web.js';
import type { BackendError, Card } from '../../src/backend/types.ts';
import { runScript } from './engine.ts';
import type { Answer, Ask, Refusal, TrialEnded, Wire } from '../../src/backend/wire.ts';

export interface FakeHost extends Wire {
  files: Map<string, { form: string; file: string; text: string }>;
  asked: Ask[];
  /** What the app asked the shell to write. */
  written: string[];
  /** The service is gone. */
  dead: boolean;
  type: (key: string, press: boolean) => void;
  mode: () => string;
  /** How often plain keys were asked for. */
  wished: number;
  save: (name: string, text: string) => void;
}

export function fakeHost(active = 'はじめて', seconds = 0.4): FakeHost {
  const files = new Map([...demoFiles()].map(([name, f]) => [name, { form: f.form === 'script' ? 'rhai' : 'toml', file: f.file, text: f.text }]));
  let inUse: string | null = active;
  let paused = false;
  /** Plain keys for a field; a pause of its own kind. */
  let plain = false;
  const mode = () => (paused || plain ? 'paused' : 'remapping');
  let trial: { profile: string; before: string | null; until: number; timer: ReturnType<typeof setTimeout> } | null = null;
  let kept: { name: string; text: string } | null = null;
  let recorder: Lab | null = null;
  const ends = new Set<(e: TrialEnded) => void>();
  const changes = new Set<(name: string) => void>();
  const refuse = (kind: string, message: string, problems: Refusal['problems'] = []): never => {
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- Tauri rejects with the plain value
    throw { kind, message, problems } satisfies Refusal;
  };
  const fileOf = (name: string) => files.get(name) ?? refuse('no_such_profile', `there is no profile "${name}"`);
  const keymapOf = (name: string | null) => {
    const read = readFile(name === null ? '' : fileOf(name).text);
    return read.good ? read.keymap : { keyboards: [] };
  };

  /** The shell does this when it hears the end of a trial. */
  function settle(keep: boolean) {
    if (!keep && kept) files.set(kept.name, { ...fileOf(kept.name), text: kept.text });
    kept = null;
  }

  function end(profileKept: boolean, because: string) {
    if (!trial) return refuse('no_trial', 'nothing is on trial');
    clearTimeout(trial.timer);
    const { profile, before } = trial;
    trial = null;
    if (!profileKept) inUse = before;
    settle(profileKept);
    ends.forEach((tell) => tell({ is: 'trial_ended', profile, kept: profileKept, because }));
  }

  function answer(ask: Ask): Answer {
    switch (ask.ask) {
      case 'status':
        return { is: 'status', mode: mode(), profile: inUse, trial_seconds_left: trial ? (trial.until - performance.now()) / 1000 : null, recording: recorder !== null };
      case 'devices':
        return { is: 'devices', devices: [{ name: 'Desk Keyboard', state: 'held', problem: null }, { name: 'Travel Keyboard', state: 'held', problem: null }, { name: 'Pad', state: 'not_chosen', problem: null }] };
      case 'profiles':
        return { is: 'profiles', profiles: [...files].map(([name, f]) => ({ name, form: f.form, in_use: name === inUse })) };
      case 'use': {
        const { form, text } = fileOf(ask.profile);
        const read = form === 'toml' ? readFile(text) : null;
        if (read && !read.good) return refuse('bad_profile', 'the profile has mistakes', read.problems);
        if (trial) end(false, 'replaced');
        trial = { profile: ask.profile, before: inUse, until: performance.now() + seconds * 1000, timer: setTimeout(() => end(false, 'time'), seconds * 1000) };
        inUse = ask.profile;
        paused = plain = false;
        return { is: 'trial', profile: ask.profile, seconds };
      }
      case 'keep': end(true, 'kept'); return { is: 'done' };
      case 'back': end(false, 'asked'); return { is: 'done' };
      case 'pause': paused = true; recorder = null; return { is: 'done' };
      case 'resume': paused = plain = false; return { is: 'done' };
      case 'record':
        // The service explains with the file, so its lines are lines of the file.
        recorder = ask.on ? new Lab(fileOf(inUse ?? '').text, 'Desk Keyboard', true) : null;
        return { is: 'done' };
      case 'why':
        return recorder ? { is: 'why', cards: JSON.parse(recorder.cards()) as Card[], places: [], in_the_middle: false } : refuse('not_recording', 'nothing is recorded');
      case 'save': {
        if (!recorder) return refuse('not_recording', 'nothing is recorded');
        const readable = readableKeys(keymapOf(inUse));
        return readable.length && !ask.confirmed ? { is: 'confirm', readable } : { is: 'saved', recording: recorder.recording(true), masked: true, readable };
      }
    }
  }

  const host: FakeHost = {
    files, asked: [], written: [], dead: false, wished: 0,
    ask: (request) => Promise.resolve().then(() => {
      host.asked.push(request);
      return host.dead ? refuse('offline', 'the service does not answer') : (JSON.parse(JSON.stringify(answer(request))) as Answer);
    }),
    plainKeys: (on) => Promise.resolve().then(() => {
      if (host.dead) return refuse('offline', 'the service does not answer');
      if (on && !plain) recorder = null;
      plain = on;
      host.wished += on ? 1 : 0;
      return { is: 'done' as const };
    }),
    onTrialEnded: (tell) => { ends.add(tell); return () => ends.delete(tell); },
    read: (name) => Promise.resolve().then(() => fileOf(name)),
    readScript: async (name) => {
      const { file, text } = fileOf(name);
      try {
        return await runScript(file, text, {});
      } catch (error) {
        return refuse('bad_profile', 'the script has mistakes', (error as BackendError).problems);
      }
    },
    tryText: (name, text) => Promise.resolve().then(() => {
      if (trial) end(false, 'replaced');
      const file = fileOf(name);
      if (file.form !== 'toml') refuse('files', 'not a file the app may write');
      kept = { name, text: file.text };
      files.set(name, { ...file, text });
      host.written.push(name);
      try {
        return answer({ ask: 'use', profile: name });
      } catch (error) {
        settle(false);
        throw error;
      }
    }),
    create: (name, text) => Promise.resolve().then(() => {
      if (files.has(name)) refuse('files', 'there is one already');
      files.set(name, { form: 'toml', file: `${name}.toml`, text });
    }),
    openEditor: (name) => Promise.resolve().then(() => void fileOf(name)),
    saveRecording: () => Promise.resolve('/downloads/keyrx-recording.jsonl'),
    onFileChanged: (tell) => { changes.add(tell); return () => changes.delete(tell); },
    type: (key, press) => {
      if (key === 'Pause' && press) recorder = null;
      recorder?.key(performance.now() * 1000, key, press);
    },
    mode,
    save: (name, text) => { files.set(name, { ...fileOf(name), text }); changes.forEach((tell) => tell(name)); },
  };
  return host;
}
