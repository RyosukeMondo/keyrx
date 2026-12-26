// The backend of the program: the service that holds the keyboards. It tells
// what changed; only while a recording runs it is asked again and again.
import { emptyKeymap, type Keymap } from '../model/keymap.ts';
import { withUnder } from '../typing/under.ts';
import { laterBy, readFile, withWhy, writeFile } from './engine.ts';
import type { Sentence } from './reason.ts';
import {
  BackendError, goodName, MODES, mustBeEditable,
  type Backend, type EditableProfile, type Form, type GoodProfile, type LoadedProfile, type Mode, type Place, type Problem, type RecordEnd, type RecordedPart, type Refused, type Running, type Status, type Trial, type TrialEnd,
} from './types.ts';
import type { Answer, Ask, Heard, HostProblem, HostStatus, Refusal, TrialEnded, Wire } from './wire.ts';

export interface HostOptions {
  /** Milliseconds between two looks at a recording, and between two tries to
   * find a service that is gone. */
  every?: number;
  /** The language of what the service itself shows on the screen. */
  japanese?: () => boolean;
}

/** Milliseconds between two wishes for plain keys; the shell gives up after 6 s. */
const RENEW = 2000;
/** Milliseconds between two steps of a countdown on the screen. */
const TICK = 250;

const OFFLINE: Status = { mode: 'offline', full: false, profile: null, running: null, trialLeft: null, keyboards: null, recording: null, recordingLeft: null, recordingFor: null, ended: null, confirming: null, refused: null, refusedBecause: null, others: [], stuck: [], rulesOff: [], appRulesOff: null, frontFrom: null, notes: [], hiddenBy: null };

type Why = Extract<Answer, { is: 'why' }>;

const isRefusal = (error: unknown): error is Refusal => typeof error === 'object' && error !== null && 'message' in error && 'kind' in error;

function problem(file: string, from: HostProblem): Problem {
  const place = from.place ?? (from.line ? { file, line: from.line } : { file, line: 0 });
  return { place, message: from.message };
}

const isKind = (error: unknown, kind: string): boolean => isRefusal(error) && error.kind === kind;

const refusal = (error: Refusal) => new BackendError(error.message, (error.problems ?? []).map((p) => problem('', p)), error.kind, error.reason ?? null);

/** So many sets of rules are remembered: a recording can have nine. */
const KNOWN = 12;

const partsOf = (why: Why) => [...(why.before ?? []), why];

const sentences = ({ notes = [], reasons = [] }: HostStatus): Sentence[] => notes.map((text, i) => ({ text, reason: reasons[i] ?? null }));

const placesIn = (keymap: Keymap, file: string): Place[] => keymap.keyboards.flatMap((b) => b.rules.map((r) => ({ file, line: r.line })));

/** A rule for all applications but some is off, too, while none is known. */
const appsOff = ({ app_rules_off: off }: HostStatus): Status['appRulesOff'] =>
  off ? { rules: off.rules, because: off.because, ...(off.reason ? { reason: off.reason } : {}) } : null;

const formOf = (form: string): Form => (form === 'toml' ? 'toml' : 'script');

const trialEnd = ({ kept, because }: TrialEnded): TrialEnd => (kept ? 'kept' : because === 'time' || because === 'asked' ? because : 'other');

/** Why no recording can begin now, from a refusal at once. */
function cannotRecord(error: Refusal, status: HostStatus | null): Refused | null {
  if (error.kind === 'busy') return 'busy';
  if (error.kind !== 'not_recording') return null;
  return status?.session === 'away' || status?.session === 'unknown' ? status.session : 'no_keyboard';
}

export function createHost(wire: Wire, options: HostOptions = {}): Backend {
  const every = options.every ?? 1000;
  const watchers = new Set<(status: Status) => void>();
  const fileWatchers = new Set<(name: string) => void>();
  let last: Status = OFFLINE;
  /** What the service said last, and when. */
  let told: { status: HostStatus; at: number } | null = null;
  /** By fingerprint. The service refuses to tell them while a field listens, and
   * a trial can end meanwhile: then those of before run again. */
  const rules = new Map<string, Keymap>();
  /** This window asked for a recording, and these keys start it. */
  let asked: { keys: string[]; holdSeconds: number; notice: boolean } | null = null;
  /** The recording that runs is that of this window. */
  let ours = false;
  /** The service answers, but has no place for this window. */
  let full = false;
  let ended: RecordEnd | null = null;
  let refused: Refused | null = null;
  let refusedBecause: Sentence | null = null;
  /** The recording as it was just looked at, for whoever is told of it. */
  let looked: Why | null = null;
  let recorded: number | null = null;
  /** A field of this window has plain keys; asked for again and again. */
  let plain: ReturnType<typeof setInterval> | null = null;
  /** The plain keys of now are those of this window. */
  let mine = false;
  type Ends = (how: TrialEnd) => void;
  let ending: Ends | null = null;
  /** The trial before a new one that was asked for: it ends as "replaced", and
   * goes on if the new one is refused. */
  let older: Ends | null = null;
  let ticking: ReturnType<typeof setInterval> | null = null;
  let looking: ReturnType<typeof setInterval> | null = null;
  let again: ReturnType<typeof setTimeout> | null = null;

  async function answered<I extends Answer['is']>(waiting: Promise<Answer>, is: I): Promise<Extract<Answer, { is: I }>> {
    const answer = await shell(waiting);
    if (answer.is === is) return answer as Extract<Answer, { is: I }>;
    throw new BackendError(`the service answered "${answer.is}" instead of "${is}"`);
  }

  const ask = <I extends Answer['is']>(request: Ask, is: I) => answered(wire.ask(request), is);

  async function shell<T>(work: Promise<T>): Promise<T> {
    try {
      return await work;
    } catch (error) {
      throw isRefusal(error) ? refusal(error) : error;
    }
  }

  /** Null: it ended while it was asked for; that is told by the news. */
  async function whyIfAny(): Promise<Why | null> {
    try {
      const answer = await wire.ask({ ask: 'why', all_keys: true, japanese: false });
      return answer.is === 'why' ? answer : null;
    } catch (error) {
      if (isKind(error, 'not_recording')) return null;
      throw isRefusal(error) ? refusal(error) : error;
    }
  }

  /** The rules with this fingerprint, ids and all, if they are running or were
   * in this recording. */
  async function rulesOf(fingerprint: string): Promise<Keymap | null> {
    if (!rules.has(fingerprint)) {
      const now = await ask({ ask: 'rules_of', fingerprint }, 'rules').catch(() => null);
      const read = now && readFile(now.text);
      if (now && read?.good) rules.set(now.fingerprint, read.keymap);
      const [oldest] = rules.keys();
      if (rules.size > KNOWN && oldest !== undefined) rules.delete(oldest);
    }
    return rules.get(fingerprint) ?? null;
  }

  async function runningNow({ mode, running, returns }: HostStatus): Promise<Running | null> {
    // While a field of this window listens, the rules that come back count.
    const of = mode === 'plain_keys' && mine ? returns : running;
    const keymap = of && (await rulesOf(of.fingerprint));
    return of && keymap && { profile: of.profile, keymap, trial: of.on_trial };
  }

  const left = (seconds: number | null) => (told && seconds !== null ? Math.max(0, seconds - (performance.now() - told.at) / 1000) : null);

  function counted(): Pick<Status, 'trialLeft' | 'confirming' | 'recording' | 'recordingLeft' | 'refused' | 'refusedBecause' | 'ended'> {
    const waits = left(told?.status.record_seconds_left ?? null);
    return {
      trialLeft: left(told?.status.trial_seconds_left ?? null), recording: recorded, refused, refusedBecause, ended,
      recordingLeft: recorded === null ? null : left(told?.status.recording_seconds_left ?? null),
      confirming: asked && waits !== null ? { ...asked, left: waits } : null,
    };
  }

  function tell(step: Partial<Status> = {}) {
    last = told ? { ...last, full: false, ...step, ...counted() } : { ...OFFLINE, full };
    const counts = last.trialLeft !== null || last.confirming !== null;
    if (counts && !ticking) ticking = setInterval(() => tell(), TICK);
    if (!counts) ticking = stop(ticking);
    watchers.forEach((w) => w(last));
    looked = null;
  }

  function stop(timer: ReturnType<typeof setInterval> | null): null {
    if (timer) clearInterval(timer);
    return null;
  }

  // One after the other: older news never come after newer ones.
  let turn = Promise.resolve();
  const heard = (status: HostStatus, at = performance.now()) => {
    told = { status, at };
    turn = turn.then(() => take(status)).catch(lost);
    return turn;
  };

  async function take(status: HostStatus) {
    const running = await runningNow(status);
    if (told?.status !== status) return;
    // Its first news can come before `record_began`; nobody else can begin
    // one while this window is asked for the keys.
    const own = status.recording && (ours || asked !== null);
    if (!own) [recorded, looking] = [null, stop(looking)];
    else if (!looking) {
      looking = setInterval(() => void look().then(() => tell()), every);
      await look();
    }
    if (status.mode !== 'plain_keys' && !plain) mine = false;
    // A field of this window that listens is no news for the user.
    const mode: Mode = mine && status.mode === 'plain_keys' ? 'remapping' : MODES.find((m) => m === status.mode) ?? 'unknown';
    tell({
      mode, profile: status.profile, running, others: status.other_remappers ?? [], stuck: status.stuck_keys ?? [], rulesOff: status.rules_off ?? [], appRulesOff: appsOff(status), frontFrom: status.in_front_from ?? null, notes: sentences(status), hiddenBy: status.keys_hidden_by ?? null,
      recordingFor: status.recording && !own ? status.recording_for ?? '' : null,
      keyboards: status.keyboards.map((d) => ({ name: d.name, is: d.state === 'not_chosen' ? 'left' : d.state === 'failed' ? 'failed' : 'used', problem: d.problem, ...(d.reason ? { reason: d.reason } : {}) })),
    });
  }

  /** There are no news of each key, so a recording is looked at. */
  async function look() {
    const now = await whyIfAny().catch(() => null);
    // It can end while the answer is on its way: the news say so.
    if (!now || !told?.status.recording || (!ours && !asked)) return;
    [looked, recorded] = [now, partsOf(now).reduce((sum, part) => sum + part.cards.length, 0)];
  }

  async function listen() {
    if (again) clearTimeout(again);
    again = null;
    const before = told;
    try {
      const answer = await wire.ask({ ask: 'news' });
      if (answer.is !== 'news') throw new BackendError(`the service answered "${answer.is}" instead of "news"`);
      const { status } = answer;
      if (told === before) await heard(status);
      // The field that listened all the while is new to this connection.
      if (before === null && plain) await wire.plainKeys(true);
    } catch (error) {
      // Nothing else is a reason to refuse news.
      full = isKind(error, 'busy');
      lost();
    }
  }

  function lost() {
    [told, asked, ours, recorded, looking] = [null, null, false, null, stop(looking)];
    tell();
    if (watchers.size && !again) again = setTimeout(() => void listen(), every);
  }

  function hear(event: Heard) {
    if (event.is === 'news') return void heard(event.status);
    // Without news nothing depended on it: `listen` knows why.
    if (event.is === 'gone') return told ? lost() : undefined;
    if (event.is === 'trial_ended') {
      const ends = older ?? ending;
      if (older) older = null;
      else ending = null;
      // Begun by this page before it was read anew: the file is another one now.
      if (!ends) fileWatchers.forEach((tell) => tell(event.profile));
      ends?.(trialEnd(event));
      return;
    }
    asked = null;
    if (event.is === 'record_refused') [refused, refusedBecause] = [event.because === 'asked' ? null : event.because, null];
    // Refused more time, the recording of before goes on.
    else ours = event.is === 'record_began';
    if (event.is === 'record_ended') [ended, recorded, looking] = [event.because, null, stop(looking)];
    // What follows from it is said by the news, which may have come before.
    if (event.is === 'record_began' && told) void heard(told.status, told.at);
    tell();
  }
  wire.onHeard(hear);

  async function begin(asking: () => Promise<Answer>): Promise<Trial> {
    // The answer to `use` and the end of the trial come on the same line, so
    // whoever waits for the end is there before the question is asked.
    const before = ending;
    older = before;
    let mine: Ends = () => undefined;
    const ended = new Promise<TrialEnd>((resolve) => {
      mine = resolve;
      ending = resolve;
    });
    try {
      const { seconds } = await answered(asking(), 'trial');
      return { seconds, ended };
    } catch (error) {
      if (ending === mine) ending = older;
      older = null;
      throw error;
    }
  }

  async function load(name: string): Promise<LoadedProfile> {
    const { form: written, file, text } = await shell(wire.read(name));
    const form = formOf(written);
    if (form === 'script') {
      try {
        return { good: true, name, form, file, text, ...(await shell(wire.readScript(name))) };
      } catch (error) {
        if (!(error instanceof BackendError) || !error.problems.length) throw error;
        return { good: false, name, form, file, problems: error.problems };
      }
    }
    const read = readFile(text);
    if (!read.good) return { good: false, name, form, file, problems: read.problems.map((p) => problem(file, p)) };
    return { good: true, name, form, file, text, keymap: read.keymap, places: placesIn(read.keymap, file), notes: read.notes.map((p) => problem(file, p)), copy: null };
  }

  async function goodProfile(name: string): Promise<GoodProfile> {
    const found = await load(name);
    if (!found.good) throw new BackendError(`"${name}" has mistakes`, found.problems);
    return found;
  }

  async function make(name: string, text: string): Promise<EditableProfile> {
    if (!goodName(name)) throw new BackendError(`"${name}" cannot be the name of a profile`);
    await shell(wire.create(name, text));
    return { name, form: 'toml' };
  }

  async function startRecording() {
    [refused, refusedBecause, ended] = [null, null, null];
    try {
      const answer = await wire.ask({ ask: 'record', on: true, japanese: options.japanese?.() ?? false });
      if (answer.is === 'confirm_on_keyboard') asked = { keys: answer.keys, holdSeconds: answer.hold_seconds, notice: answer.notice };
    } catch (error) {
      if (!isRefusal(error)) throw error;
      refused = cannotRecord(error, told?.status ?? null);
      if (!refused) throw refusal(error);
      refusedBecause = { text: error.message, reason: error.reason ?? null };
    }
    tell();
  }

  return {
    kind: 'host',
    hasEditor: true,
    // The shell goes on with a trial while the page is read again.
    leftover: null,
    keeps: 'service',
    watch: (w) => {
      watchers.add(w);
      w(last);
      if (watchers.size === 1) void listen();
      return () => {
        watchers.delete(w);
        if (watchers.size) return;
        if (again) clearTimeout(again);
        [ticking, looking, again] = [stop(ticking), stop(looking), null];
      };
    },
    watchFiles: (w) => {
      fileWatchers.add(w);
      const stop = wire.onFileChanged(w);
      return () => { fileWatchers.delete(w); stop(); };
    },
    profiles: async () => {
      const { profiles } = await ask({ ask: 'profiles' }, 'profiles');
      return profiles.map((p) => ({ name: p.name, form: formOf(p.form), inUse: p.in_use }));
    },
    load,
    apply: async (profile, text, was) => {
      mustBeEditable(profile);
      return begin(() => wire.tryText(profile.name, text, was));
    },
    use: (profile) => begin(() => wire.ask({ ask: 'use', profile })),
    keep: async () => void (await ask({ ask: 'keep' }, 'done')),
    back: async () => void (await ask({ ask: 'back' }, 'done')),
    create: (name) => make(name, writeFile(emptyKeymap())),
    copyOfScript: async (name, copy) => {
      const script = await goodProfile(name);
      return make(copy, script.copy ?? writeFile(script.keymap));
    },
    openInEditor: (name, place) => shell(wire.openEditor(name, place)),
    pause: async () => void (await ask({ ask: 'pause' }, 'done')),
    resume: async () => void (await ask({ ask: 'resume' }, 'done')),
    plainKeys: async (wanted) => {
      const had = plain !== null;
      plain = stop(plain);
      if (wanted) {
        // Another program had them before: then every key is as printed anyway.
        mine = last.mode !== 'plain_keys';
        // Again after a loss, too: a new connection has to be told.
        plain = setInterval(() => void wire.plainKeys(true).catch(() => undefined), RENEW);
        if (last.mode !== 'offline') await answered(wire.plainKeys(true), 'done');
      } else if (had) {
        // Gone: then they have ended, too.
        await wire.plainKeys(false).catch(() => undefined);
        mine = false;
        // Somebody else may want them since: that alone is no news.
        if (told?.status.mode === 'plain_keys') await listen();
      }
    },
    record: async (on) => {
      if (on) return startRecording();
      [asked, refused, refusedBecause] = [null, null, null];
      await ask({ ask: 'record', on, japanese: false }, 'done');
    },
    recorded: async () => {
      const now = looked ?? (await whyIfAny());
      const parts: RecordedPart[] = [];
      for (const { fingerprint, profile, begins, cards, facts, in_the_middle: inTheMiddle } of now ? partsOf(now) : []) {
        const keymap = fingerprint === '' ? emptyKeymap() : await rulesOf(fingerprint);
        // Gone just now, and its rules with it: the next look has neither.
        if (!keymap) continue;
        const shifted = cards.map((card, i) => laterBy({ ...card, facts: facts[i] ?? [] }, begins));
        parts.push({ cards: withWhy(withUnder(shifted), keymap), keymap, profile, inTheMiddle });
      }
      return parts;
    },
    readable: async () => {
      const answer = await wire.ask({ ask: 'save', all_keys: false, confirmed: false });
      return answer.is === 'confirm' || answer.is === 'saved' ? answer.readable : [];
    },
    saveRecording: async () => {
      const { recording, before = [] } = await ask({ ask: 'save', all_keys: false, confirmed: true }, 'saved');
      return { where: await shell(wire.saveRecording(recording, before.map((part) => part.recording))), before: before.length };
    },
  };
}
