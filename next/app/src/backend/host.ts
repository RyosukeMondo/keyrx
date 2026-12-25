// The backend of the program: the service that holds the keyboards.
import { emptyKeymap, numbered, pressed, type Address, type Keymap } from '../model/keymap.ts';
import { readFile, writeFile } from './engine.ts';
import {
  BackendError, goodName, mustBeEditable,
  type Backend, type Card, type EditableProfile, type Form, type GoodProfile, type LoadedProfile, type Place, type Problem, type Status, type Trial, type TrialEnd,
} from './types.ts';
import type { Language } from '../words/words.ts';
import type { Answer, Ask, HostProblem, Refusal, Wire } from './wire.ts';

export interface HostOptions {
  /** Milliseconds between questions about the state. */
  every?: number;
}

/** Milliseconds between two wishes for plain keys; the shell gives up after 6 s. */
const RENEW = 2000;

/** The rules of the service, as far as this program can know them: what it
 * handed over itself, else the file. To be replaced by the answer to `rules`,
 * see docs/rebuild/21-linux-host.md. */
interface Known {
  profile: string;
  keymap: Keymap;
  places: (Place | null)[];
}

const OFFLINE: Status = { mode: 'offline', profile: null, running: null, trialLeft: null, keyboards: [], recording: null, confirming: null };

const isRefusal = (error: unknown): error is Refusal => typeof error === 'object' && error !== null && 'message' in error && 'kind' in error;

function problem(file: string, from: HostProblem): Problem {
  const place = from.place ?? (from.line ? { file, line: from.line } : { file, line: 0 });
  return { place, message: from.message };
}

const refused = (error: Refusal) => new BackendError(error.message, (error.problems ?? []).map((p) => problem('', p)));

const placesIn = (keymap: Keymap, file: string): Place[] => keymap.keyboards.flatMap((b) => b.rules.map((r) => ({ file, line: r.line })));

const formOf = (form: string): Form => (form === 'toml' ? 'toml' : 'script');

/**
 * The service names a rule by its line. A loop in a script makes many rules in
 * one line, so the key or chord decides, and without a sure answer there is none.
 */
function sureRule(card: Card, file: string | null, all: Address[], places: (Place | null)[]): Record<number, Address> {
  const { line, key } = card;
  if (line === null) return {};
  const same = (path: string) => file === null || path === file || file.endsWith(`/${path}`);
  const here = all.filter((_, i) => places[i]?.line === line && same(places[i]?.file ?? ''));
  const own = here.filter((at) => pressed(at).includes(key));
  const sure = own.length ? own : here;
  return sure.length === 1 && sure[0] ? { [line]: sure[0] } : {};
}

export function createHost(wire: Wire, options: HostOptions = {}): Backend {
  const every = options.every ?? 1000;
  let last: Status = OFFLINE;
  /** A field of this window has plain keys; asked for again and again. */
  let plain: ReturnType<typeof setInterval> | null = null;
  let ending: ((how: TrialEnd) => void) | null = null;
  let kept: Known | null = null;
  let onTrial: Known | null = null;
  const watchers = new Set<(status: Status) => void>();
  let timer: ReturnType<typeof setTimeout> | null = null;

  async function answered<I extends Answer['is']>(waiting: Promise<Answer>, is: I): Promise<Extract<Answer, { is: I }>> {
    try {
      const answer = await waiting;
      if (answer.is === is) return answer as Extract<Answer, { is: I }>;
      throw new BackendError(`the service answered "${answer.is}" instead of "${is}"`);
    } catch (error) {
      if (!isRefusal(error)) throw error;
      throw refused(error);
    }
  }

  const ask = <I extends Answer['is']>(request: Ask, is: I) => answered(wire.ask(request), is);

  async function shell<T>(work: Promise<T>): Promise<T> {
    try {
      return await work;
    } catch (error) {
      throw isRefusal(error) ? refused(error) : error;
    }
  }

  const why = (language: Language) => ask({ ask: 'why', all_keys: true, japanese: language === 'ja' }, 'why');

  /** What runs under this name; the file of a profile that this window did not
   * put to use. Null if that cannot be read. */
  async function known(profile: string, trial: boolean): Promise<Known | null> {
    if (trial && onTrial?.profile === profile) return onTrial;
    if (kept?.profile !== profile) kept = await readKnown(profile).catch(() => null);
    return kept;
  }

  async function readKnown(profile: string): Promise<Known | null> {
    const found = await load(profile);
    return found.good ? { profile, keymap: found.keymap, places: found.places } : null;
  }

  // One after the other: an older answer never comes after a newer one.
  let looking = Promise.resolve();
  const look = () => (looking = looking.then(lookNow));

  async function lookNow() {
    try {
      const [status, { devices }] = await Promise.all([ask({ ask: 'status' }, 'status'), ask({ ask: 'devices' }, 'devices')]);
      const count = status.recording ? (await why('en')).cards.length : null;
      const mode = plain && status.mode === 'paused' ? 'remapping' : status.mode;
      const trial = status.trial_seconds_left !== null;
      const running = mode === 'remapping' && status.profile !== null ? await known(status.profile, trial) : null;
      last = {
        mode,
        profile: status.profile,
        running: running && { profile: running.profile, keymap: running.keymap, trial },
        trialLeft: status.trial_seconds_left,
        keyboards: devices.map((d) => ({ name: d.name, taken: d.state !== 'not_chosen' && d.state !== 'failed', problem: d.problem })),
        recording: count,
        // The service of today starts at once; it is to tell this later.
        confirming: null,
      };
    } catch {
      last = OFFLINE;
    }
    watchers.forEach((w) => w(last));
  }

  function stopRenewing() {
    if (plain) clearInterval(plain);
    plain = null;
  }

  async function poll() {
    await look();
    if (watchers.size) timer = setTimeout(() => void poll(), last.trialLeft === null ? every : Math.min(every, 250));
  }

  wire.onTrialEnded((end) => {
    // `begin` has already told whoever waited for the trial before this one.
    if (end.because === 'replaced') return;
    if (end.kept) kept = onTrial;
    onTrial = null;
    const how: TrialEnd = end.kept ? 'kept' : end.because === 'time' ? 'time' : end.because === 'asked' ? 'asked' : 'other';
    ending?.(how);
    ending = null;
    void look();
  });

  async function begin(next: Known | null, asking: () => Promise<Answer>): Promise<Trial> {
    // The answer to `use` and the end of the trial come on the same line, so
    // whoever waits for the end is there before the question is asked.
    ending?.('other');
    const ended = new Promise<TrialEnd>((resolve) => {
      ending = resolve;
    });
    // Known before the first answer about the state that already has it.
    const before = onTrial;
    onTrial = next;
    const { seconds } = await answered(asking(), 'trial').catch((error: unknown) => {
      onTrial = before;
      throw error;
    });
    void look();
    return { seconds, ended };
  }

  async function load(name: string): Promise<LoadedProfile> {
    const { form: written, file, text } = await shell(wire.read(name));
    const form = formOf(written);
    if (form === 'script') {
      try {
        return { good: true, name, form, file, ...(await shell(wire.readScript(name))), handWritten: true };
      } catch (error) {
        if (!(error instanceof BackendError) || !error.problems.length) throw error;
        return { good: false, name, form, file, problems: error.problems };
      }
    }
    const read = readFile(text);
    if (!read.good) return { good: false, name, form, file, problems: read.problems.map((p) => problem(file, p)) };
    return { good: true, name, form, file, keymap: read.keymap, places: placesIn(read.keymap, file), notes: read.notes.map((p) => problem(file, p)), handWritten: read.handWritten, copy: null };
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

  return {
    kind: 'host',
    confirmsRecording: false,
    hasEditor: true,
    watch: (w) => {
      watchers.add(w);
      w(last);
      if (watchers.size === 1) void poll();
      return () => {
        watchers.delete(w);
        if (!watchers.size && timer) clearTimeout(timer);
      };
    },
    watchFiles: (tell) => wire.onFileChanged(tell),
    profiles: async () => {
      const { profiles } = await ask({ ask: 'profiles' }, 'profiles');
      return profiles.map((p) => ({ name: p.name, form: formOf(p.form), inUse: p.in_use }));
    },
    load,
    apply: async (profile, keymap) => {
      mustBeEditable(profile);
      const text = writeFile(keymap);
      const read = readFile(text);
      const { file } = await shell(wire.read(profile.name));
      const ran = read.good ? read.keymap : keymap;
      return begin({ profile: profile.name, keymap: ran, places: placesIn(ran, file) }, () => wire.tryText(profile.name, text));
    },
    use: async (profile) => begin(await readKnown(profile), () => wire.ask({ ask: 'use', profile })),
    keep: async () => void (await ask({ ask: 'keep' }, 'done')),
    back: async () => void (await ask({ ask: 'back' }, 'done')),
    create: (name) => make(name, writeFile(emptyKeymap())),
    copyOfScript: async (name, copy) => {
      const script = await goodProfile(name);
      return make(copy, script.copy ?? writeFile(script.keymap));
    },
    openInEditor: (name, place) => shell(wire.openEditor(name, place)),
    pause: async () => {
      await ask({ ask: 'pause' }, 'done');
      await look();
    },
    resume: async () => {
      await ask({ ask: 'resume' }, 'done');
      await look();
    },
    plainKeys: async (wanted) => {
      if (!wanted) {
        if (!plain) return 'plain';
        stopRenewing();
        await answered(wire.plainKeys(false), 'done');
        return 'plain';
      }
      // Plain keys make the recorder forget, and hide what is on trial.
      if (last.recording !== null) return 'recording';
      if (last.trialLeft !== null) return 'trial';
      if (last.mode === 'remapping') {
        stopRenewing();
        plain = setInterval(() => void wire.plainKeys(true).catch(stopRenewing), RENEW);
        await answered(wire.plainKeys(true), 'done');
      }
      return 'plain';
    },
    record: async (on) => {
      await ask({ ask: 'record', on }, 'done');
      await look();
    },
    recorded: async (language) => {
      const told = await why(language);
      const status = await ask({ ask: 'status' }, 'status');
      const used = status.profile === null ? null : await known(status.profile, status.trial_seconds_left !== null);
      const { keymap, places } = used ?? { keymap: emptyKeymap(), places: [] };
      const rules = told.cards.map((card, i) => sureRule(card, told.places[i]?.file ?? null, numbered(keymap), places));
      return { cards: told.cards, rules, keymap, inTheMiddle: told.in_the_middle };
    },
    readable: async () => {
      const answer = await wire.ask({ ask: 'save', all_keys: false, confirmed: false });
      return answer.is === 'confirm' || answer.is === 'saved' ? answer.readable : [];
    },
    saveRecording: async () => {
      const { recording } = await ask({ ask: 'save', all_keys: false, confirmed: true }, 'saved');
      return shell(wire.saveRecording(recording));
    },
  };
}
