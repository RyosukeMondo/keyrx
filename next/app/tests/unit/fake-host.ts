// The service and the shell as `protocol.rs` and `src-tauri` describe them,
// with files in memory. Answers are plain JSON, as they come over the socket.
import { demoFiles } from '../../src/backend/demo-files.ts';
import { keepTyping, readableKeys, readFile, type Kept } from '../../src/backend/engine.ts';
import { waitForKeys, type HeldKeys } from '../../src/backend/held-keys.ts';
import { Lab } from '../../src/engine/keyrx_web.js';
import type { Truth } from '../../src/backend/lab.ts';
import type { AppRulesOff, BackendError, RawCard } from '../../src/backend/types.ts';
import { runScript } from './engine.ts';
import type { Answer, Ask, Heard, HostStatus, Refusal, Wire } from '../../src/backend/wire.ts';

export interface FakeHost extends Wire {
  files: Map<string, { form: string; file: string; text: string }>;
  asked: Ask[];
  /** What the app asked the shell to write. */
  written: string[];
  /** The service is gone: nothing answers, and its connection is closed. */
  die: () => void;
  live: () => void;
  /** Too many programs are connected: this one loses its place. */
  fill: () => void;
  type: (key: string, press: boolean) => void;
  mode: () => HostStatus['mode'];
  session: HostStatus['session'];
  /** What is plugged in, and whether the service can use it. */
  desk: PlugState[];
  plug: (desk: PlugState[]) => void;
  /** Stopped by the emergency keys, or after too many crashes. */
  block: (how: 'emergency' | 'pass_through') => void;
  /** Another window has applied and kept these rules. */
  runs: (name: string, text: string) => void;
  /** Another window tries them; nobody keeps them there. */
  tries: (name: string, text: string) => void;
  /** How the last trial ended. */
  trialEnded: string | null;
  /** It began without a profile. */
  bare: () => void;
  lock: (away: boolean) => void;
  /** Rules for one keyboard only cannot work on this computer. */
  alike: (on: boolean) => void;
  offNow: () => string[];
  /** A mode of a newer service. */
  word: string | null;
  /** Another program wants plain keys. */
  other: (on: boolean) => void;
  /** Programs that change keys run, too. */
  remappers: (names: string[]) => void;
  /** Another program records: somebody has confirmed it. */
  theirs: (program: string | null) => void;
  /** Keys that Windows does not let go of. */
  stuck: (keys: string[]) => void;
  /** Another program waits for the keys that confirm a recording. */
  busy: boolean;
  /** Why it is not known which program is in front; null: it is. */
  front: string | null;
  /** How often plain keys were asked for. */
  wished: number;
  save: (name: string, text: string) => void;
  truth: () => Truth;
}

/** What some programs make of keys. Two in a row are one after the other. */
export const REMAPPERS: Record<string, Record<string, string>> = {
  PowerToys: { S: 'F20', Q: 'F20' },
  AutoHotkey: { CapsLock: 'F21', Q: 'F21' },
};

type Block = 'paused' | 'emergency' | 'pass_through' | null;

export interface PlugState {
  name: string;
  state: 'ok' | 'failed' | 'not_chosen';
}

export const DESK: PlugState[] = [{ name: 'Desk Keyboard', state: 'ok' }, { name: 'Travel Keyboard', state: 'ok' }, { name: 'Pad', state: 'not_chosen' }];
/** As the service says it. */
export const PROBLEM = 'another program holds it';

/** Two equal ones mean the same rules. */
const printOf = (text: string) => String([...text].reduce((sum, c) => (sum * 31 + (c.codePointAt(0) ?? 0)) >>> 0, 7));

/** The seconds to confirm a recording, and how long the keys are held. */
const CONFIRM = { keys: ['Enter', 'Space'], hold_seconds: 0.03, seconds: 2, notice: true };
/** The seconds that a recording lasts at most. */
const RECORD = 600;

export function fakeHost(active = 'はじめて', seconds = 0.4): FakeHost {
  const files = new Map([...demoFiles()].map(([name, f]) => [name, { form: f.form === 'script' ? 'rhai' : 'toml', file: f.file, text: f.text }]));
  let inUse: string | null = active;
  let blocked: Block = null;
  let alike = false;
  let plain = false;
  let others = false;
  let dead = false;
  let full = false;
  let remappers: string[] = [];
  let allowed: string[] = [];
  let stuck: string[] = [];
  const standsBy = () => remappers.some((name) => !allowed.includes(name));
  const mode = (): string => host.word ?? (blocked ?? (inUse === null ? 'no_profile' : standsBy() ? 'standing_by' : plain || others ? 'plain_keys' : 'remapping'));
  /** The rules in force, as a settings file. */
  let rules = files.get(active)?.text ?? '';
  let trial: { profile: string; theirs?: { old: string; wrote: string }; before: { inUse: string | null; rules: string; blocked: Block }; until: number; timer: ReturnType<typeof setTimeout> } | null = null;
  let kept: { name: string; text: string; wrote: string } | null = null;
  const saved = (name: string, text: string) => { files.set(name, { ...fileOf(name), text }); changes.forEach((tell) => tell(name)); };
  let recorder: Kept | null = null;
  let recordUntil = 0;
  let ending: ReturnType<typeof setTimeout> | undefined;
  let theirs: string | null = null;
  /** The file with the rules that were kept: a start begins with them. */
  let next = { active: inUse as string | null, rules };
  let confirming: HeldKeys | null = null;
  let listens = false;
  let news = '';
  const listeners = new Set<(heard: Heard) => void>();
  const changes = new Set<(name: string) => void>();
  const say = (heard: Heard) => listeners.forEach((tell) => tell(JSON.parse(JSON.stringify(heard)) as Heard));
  const refuse = (kind: string, message: string, problems: Refusal['problems'] = []): never => {
    // eslint-disable-next-line @typescript-eslint/only-throw-error -- Tauri rejects with the plain value
    throw { kind, message, problems } satisfies Refusal;
  };
  const fileOf = (name: string) => files.get(name) ?? refuse('no_such_profile', `there is no profile "${name}"`);
  const keymapOf = (text: string) => {
    const read = readFile(text);
    return read.good ? read.keymap : { keyboards: [] };
  };

  const rulesNow = () => (inUse === null ? null : { profile: inUse, on_trial: trial !== null, fingerprint: printOf(rules) });
  const status = (): HostStatus => ({
    mode: mode(), profile: inUse, running: mode() === 'remapping' ? rulesNow() : null, returns: mode() === 'plain_keys' ? rulesNow() : null,
    keyboards: host.desk.map(({ name, state }) => ({ name, state: state === 'ok' ? (mode() === 'remapping' ? 'held' : 'untouched') : state, problem: state === 'failed' ? PROBLEM : null })),
    trial_seconds_left: trial ? (trial.until - performance.now()) / 1000 : null,
    recording: recorder !== null || theirs !== null, recording_for: recorder ? '/usr/bin/keyrx-app (1)' : theirs,
    recording_seconds_left: recorder ? (recordUntil - performance.now()) / 1000 : theirs === null ? null : 60, record_seconds_left: confirming?.left() ?? null, session: host.session,
    ...(remappers.length ? { other_remappers: remappers } : {}), ...(stuck.length ? { stuck_keys: stuck } : {}),
    ...appsOff(),
    ...(host.offNow().length ? { rules_off: offRules() } : {}),
  });

  function appsOff(): { app_rules_off?: AppRulesOff } {
    if (host.front === null || inUse === null) return {};
    const asks = keymapOf(rules).keyboards.flatMap((b) => b.rules).map((r) => r.when.filter((t) => t.is === 'app')).filter((t) => t.length);
    const off = asks.filter((t) => t.some((one) => one.on)).length;
    return asks.length ? { app_rules_off: { rules: off, everywhere: asks.length - off, because: host.front } } : {};
  }

  const offRules = () => keymapOf(rules).keyboards.flatMap((b) => (host.offNow().includes(b.match) ? [{ match: b.match, rules: b.rules.length, places: b.rules.map((r) => ({ file: `${inUse ?? ''}.toml`, line: r.line, column: 1 })), because: 'two keyboards have the same number' }] : []));

  /** After every turn of the loop: only what does not count by itself. */
  function tellNews() {
    const now = status();
    const lasting = JSON.stringify({ ...now, trial_seconds_left: now.trial_seconds_left !== null, record_seconds_left: now.record_seconds_left !== null, recording_seconds_left: null });
    if (listens && !dead && !full && lasting !== news) say({ is: 'news', status: now });
    news = lasting;
  }

  function refuseRecord(because: 'time' | 'asked' | 'away' | 'stopped') {
    if (!confirming) return;
    confirming.stop();
    confirming = null;
    say({ is: 'record_refused', because });
  }

  function forget(because: 'time' | 'asked' | 'away' | 'stopped' = 'stopped') {
    clearTimeout(ending);
    if (recorder) say({ is: 'record_ended', because });
    recorder = theirs = null;
    refuseRecord(because);
  }

  const now = () => performance.now() * 1000;
  let since = 0;
  const startRecorder = () => {
    since = performance.now();
    return keepTyping(keymapOf(rules), 'Desk Keyboard', now());
  };
  /** On every turn of the loop of the service. */
  const recording = () => {
    recorder?.passes(now());
    return recorder?.recording(false) ?? '';
  };

  /** A recording goes on, with new rules and without the keys before. */
  function otherRules() {
    refuseRecord('stopped');
    if (recorder) recorder = startRecorder();
  }

  function record(): Answer {
    if (mode() !== 'remapping' || host.session !== 'present' || !host.desk.some((k) => k.state === 'ok')) return refuse('not_recording', 'nothing can be recorded');
    if (host.busy || theirs !== null || confirming) return refuse('busy', 'another program waits for the keys');
    confirming = waitForKeys({ keys: CONFIRM.keys, hold: CONFIRM.hold_seconds * 1000, wait: CONFIRM.seconds * 1000 }, [], () => {}, (held) => {
      if (!held) return tellAfter(() => refuseRecord('time'));
      confirming = null;
      // One that runs goes on, with all it has.
      recorder ??= startRecorder();
      clearTimeout(ending);
      recordUntil = performance.now() + RECORD * 1000;
      ending = setTimeout(() => tellAfter(() => forget('time')), RECORD * 1000);
      say({ is: 'record_began', seconds: RECORD });
      tellNews();
    });
    return { is: 'confirm_on_keyboard', ...CONFIRM };
  }

  const tellAfter = <T>(work: () => T): T => {
    try {
      return work();
    } finally {
      tellNews();
    }
  };

  /** The shell does this when it hears the end of a trial. */
  function settle(keep: boolean) {
    if (!keep && kept && fileOf(kept.name).text === kept.wrote) files.set(kept.name, { ...fileOf(kept.name), text: kept.text });
    kept = null;
  }

  function end(profileKept: boolean, because: string) {
    if (!trial) return refuse('no_trial', 'nothing is on trial');
    clearTimeout(trial.timer);
    host.trialEnded = profileKept ? 'kept' : because;
    const { profile, before, theirs: other } = trial;
    trial = null;
    if (!profileKept) {
      ({ inUse, rules } = before);
      blocked ??= before.blocked;
      otherRules();
    }
    else next = { active: inUse, rules };
    if (other) {
      // The shell of the other window puts its text back.
      if (!profileKept && fileOf(profile).text === other.wrote) saved(profile, other.old);
      return;
    }
    settle(profileKept);
    say({ is: 'trial_ended', profile, kept: profileKept, because });
  }

  function answer(ask: Ask): Answer {
    switch (ask.ask) {
      case 'news': listens = true; return { is: 'news', status: status() };
      case 'rules': return mode() === 'remapping' ? { is: 'rules', fingerprint: printOf(rules), text: rules } : refuse('no_profile', 'no rules are running');
      case 'profiles':
        return { is: 'profiles', profiles: [...files].map(([name, f]) => ({ name, form: f.form, in_use: name === inUse })) };
      case 'use': {
        const { form, text } = fileOf(ask.profile);
        const read = form === 'toml' ? readFile(text) : null;
        if (read && !read.good) return refuse('bad_profile', 'the profile has mistakes', read.problems);
        if (trial) end(false, 'replaced');
        trial = { profile: ask.profile, before: { inUse, rules, blocked }, until: performance.now() + seconds * 1000, timer: setTimeout(() => tellAfter(() => end(false, 'time')), seconds * 1000) };
        inUse = ask.profile;
        rules = scripts.get(ask.profile) ?? text;
        blocked = null;
        otherRules();
        return { is: 'trial', profile: ask.profile, seconds };
      }
      case 'keep': end(true, 'kept'); return { is: 'done' };
      case 'back': end(false, 'asked'); return { is: 'done' };
      case 'pause': blocked = 'paused'; forget(); return { is: 'done' };
      case 'resume': blocked = null; allowed = [...new Set([...allowed, ...remappers])]; return { is: 'done' };
      case 'record':
        if (ask.on) return record();
        forget('asked');
        return { is: 'done' };
      case 'why': {
        if (!recorder) return refuse('not_recording', 'nothing is recorded');
        const text = recording();
        const lab = new Lab(rules, 'Desk Keyboard', true);
        lab.load(text, now());
        const cards = JSON.parse(lab.cards()) as RawCard[];
        lab.free();
        return { is: 'why', fingerprint: printOf(rules), cards, facts: cards.map((c) => c.facts), in_the_middle: recorder.inTheMiddle() };
      }
      case 'save': {
        if (!recorder) return refuse('not_recording', 'nothing is recorded');
        const readable = readableKeys(keymapOf(rules));
        return readable.length && !ask.confirmed ? { is: 'confirm', readable } : { is: 'saved', recording: recorder.recording(true), masked: true, readable };
      }
    }
  }

  /** What the scripts result in, for the service to use. */
  const scripts = new Map<string, string>();
  const readScripts = async (name: string) => {
    const { form, file, text } = fileOf(name);
    if (form !== 'toml') scripts.set(name, (await runScript(file, text, {})).copy);
  };
  const alive = (ask?: Ask) => {
    if (dead) refuse('no_service', 'the service does not answer');
    const always = ask?.ask === 'pause' || ask?.ask === 'resume' || ask?.ask === 'back' || (ask?.ask === 'record' && !ask.on);
    if (full && !always) refuse('busy', 'too many programs are connected');
  };
  /** The connection is closed: what belonged to it ends. */
  const leave = () => {
    if (trial) { if (trial.theirs) end(false, 'time'); else end(false, 'no_service'); }
    listens = plain = false;
    if (recorder || confirming) forget('asked');
    say({ is: 'gone' });
  };

  const host: FakeHost = {
    files, asked: [], written: [], wished: 0, word: null, session: 'present', busy: false, trialEnded: null, front: '`keyrx apps` does not run in your desktop session', desk: DESK,
    plug: (desk) => tellAfter(() => {
      host.desk = desk;
    }),
    block: (how) => tellAfter(() => { blocked = how; forget(); }),
    runs: (name, text) => tellAfter(() => {
      if (trial) end(false, 'replaced');
      saved(name, text);
      [inUse, rules] = [name, text];
      next = { active: name, rules };
      otherRules();
    }),
    tries: (name, text) => tellAfter(() => {
      if (dead) return;
      if (trial) end(false, 'replaced');
      const old = fileOf(name).text;
      saved(name, text);
      trial = { profile: name, theirs: { old, wrote: text }, before: { inUse, rules, blocked }, until: performance.now() + seconds * 1000, timer: setTimeout(() => tellAfter(() => end(false, 'time')), seconds * 1000) };
      [inUse, rules, blocked] = [name, text, null];
      otherRules();
    }),
    bare: () => tellAfter(() => {
      if (trial) return;
      forget();
      [inUse, rules] = [null, ''];
      next = { active: null, rules };
    }),
    lock: (away) => tellAfter(() => {
      host.session = away ? 'away' : 'present';
      if (away) forget('away');
    }),
    alike: (on) => tellAfter(() => { alike = on; }),
    offNow: () => (alike && mode() === 'remapping' ? keymapOf(rules).keyboards.map((b) => b.match).filter((m) => m !== '*') : []),
    die: () => {
      dead = true;
      leave();
    },
    live: () => { dead = full = false; },
    fill: () => {
      full = true;
      leave();
    },
    other: (on) => tellAfter(() => { others = on; }),
    remappers: (names) => tellAfter(() => {
      const before = mode();
      remappers = names;
      if (mode() === 'standing_by' && before !== 'standing_by') forget();
    }),
    theirs: (program) => tellAfter(() => { if (!recorder && !confirming && mode() === 'remapping') theirs = program; }),
    stuck: (keys) => tellAfter(() => { stuck = keys; }),
    ask: async (request) => {
      host.asked.push(request);
      if (request.ask === 'use') await readScripts(request.profile);
      await Promise.resolve();
      alive(request);
      return tellAfter(() => JSON.parse(JSON.stringify(answer(request))) as Answer);
    },
    plainKeys: (on) => Promise.resolve().then(() => {
      alive();
      host.wished += on ? 1 : 0;
      return tellAfter(() => { plain = on; return { is: 'done' as const }; });
    }),
    onHeard: (tell) => { listeners.add(tell); return () => listeners.delete(tell); },
    read: (name) => Promise.resolve().then(() => fileOf(name)),
    readScript: async (name) => {
      const { file, text } = fileOf(name);
      try {
        return await runScript(file, text, {});
      } catch (error) {
        return refuse('bad_profile', 'the script has mistakes', (error as BackendError).problems);
      }
    },
    tryText: (name, text, was) => Promise.resolve().then(() => tellAfter(() => {
      const file = fileOf(name);
      const here = trial && !trial.theirs && trial.profile === name && kept?.wrote === file.text ? kept.text : file.text;
      if (here !== was) refuse('changed', 'the file says something else by now');
      if (trial && !trial.theirs) end(false, 'replaced');
      if (file.form !== 'toml') refuse('files', 'not a file the app may write');
      kept = { name, text: here, wrote: text };
      files.set(name, { ...file, text });
      host.written.push(name);
      try {
        alive();
        return answer({ ask: 'use', profile: name });
      } catch (error) {
        settle(false);
        throw error;
      }
    })),
    create: (name, text) => Promise.resolve().then(() => {
      if (files.has(name)) refuse('files', 'there is one already');
      files.set(name, { form: 'toml', file: `${name}.toml`, text });
    }),
    openEditor: (name) => Promise.resolve().then(() => void fileOf(name)),
    saveRecording: () => Promise.resolve('/downloads/keyrx-recording.jsonl'),
    onFileChanged: (tell) => { changes.add(tell); return () => changes.delete(tell); },
    type: (key, press) => {
      if (confirming) {
        confirming.key(key, press);
        // Other keys are typed as usual meanwhile.
        if (CONFIRM.keys.includes(key)) return;
      }
      if (mode() !== 'remapping') return;
      if (key === 'Pause' && press) return tellAfter(forget);
      recorder?.key(now(), key, press);
    },
    mode,
    truth: () => ({
      rules: blocked === null && !standsBy() && !others && inUse !== null ? keymapOf(rules) : null, set: keymapOf(rules), active: inUse, paused: blocked !== null, standsBy: blocked === null && inUse !== null && standsBy(), until: trial?.until ?? null,
      recording: recorder && recording(), since: recorder && since, recordUntil: recorder && recordUntil, recordingFor: theirs, waits: confirming !== null, plain, others: (sent) => remappers.reduce((key, name) => REMAPPERS[name]?.[key] ?? key, sent), next: { active: next.active, rules: keymapOf(next.rules) },
    }),
    save: saved,
  };
  return host;
}
