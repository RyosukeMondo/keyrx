// What the made-up service of the tests can be told to do (`fake-host.ts`).
import type { Truth } from '../../src/backend/lab.ts';
import type { Reason, Sentence } from '../../src/backend/reason.ts';
import type { Ask, HostStatus, Wire } from '../../src/backend/wire.ts';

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
  note: (notes: Reason[]) => void;
  /** It cannot count its crashes, so it touches nothing. */
  uncounted: () => void;
  /** Stopped by the emergency keys, or after too many crashes. */
  block: (how: 'emergency' | 'pass_through') => void;
  /** It hung, and more was typed than the computer keeps. */
  lost: () => void;
  /** All that it says now: its notes, and why it stopped. */
  said: () => Reason[];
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
  front: Sentence | null;
  /** What it wants its user to know; the page has other words for the rest. */
  notes: Reason[];
  /** How often plain keys were asked for. */
  wished: number;
  save: (name: string, text: string) => void;
  truth: () => Truth;
}

export interface PlugState {
  name: string;
  state: 'ok' | 'failed' | 'not_chosen';
}
