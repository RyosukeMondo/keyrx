// What the screens need from outside. Two things implement it: `lab.ts` (files
// in memory, for development, tests and the demo page) and `host.ts` (the
// service, through the shell). `tests/unit/backend.contract.ts` runs the same
// expectations against both.
import type { Keymap, KeyName } from '../model/keymap.ts';
import type { Why } from '../typing/why.ts';
import type { Fact } from './facts.ts';
import type { Reason, Sentence } from './reason.ts';

export type Form = 'toml' | 'script';

/** A profile the app may write. There is no way to make one of a script. */
export interface EditableProfile {
  readonly name: string;
  readonly form: 'toml';
}

export interface ProfileInfo {
  name: string;
  form: Form;
  inUse: boolean;
}

/** `line` is 0 when only the file is known. */
export interface Place {
  file: string;
  line: number;
}

export interface Problem {
  place: Place | null;
  message: string;
}

export interface GoodProfile {
  good: true;
  name: string;
  form: Form;
  file: string;
  keymap: Keymap;
  /** Where each rule is written, in the order of `numbered(keymap)`. */
  places: (Place | null)[];
  notes: Problem[];
  /** For a script: the text of a settings file that does the same. */
  copy: string | null;
  /** What is in the file. */
  text: string;
}

/** What came out of a script: `shown` in `next/web/src/script.rs`. */
export interface ScriptResult {
  keymap: Keymap;
  places: Place[];
  notes: Problem[];
  copy: string;
}

export interface BadProfile {
  good: false;
  name: string;
  form: Form;
  file: string;
  problems: Problem[];
}

export type LoadedProfile = GoodProfile | BadProfile;

/** `plain_keys`: another program wants to see the keys as they are printed.
 * `standing_by`: another program changes keys, so keyrx leaves them alone.
 * `unknown`: the service said a word that this page does not know. */
export const MODES = ['remapping', 'no_profile', 'paused', 'emergency', 'pass_through', 'plain_keys', 'standing_by', 'offline', 'unknown'] as const;
export type Mode = (typeof MODES)[number];

/** Rules for one keyboard that cannot work on this computer. */
export interface RulesOff {
  match: string;
  rules: number;
  places: Place[];
  /** In English, as the service says it, and as a kind. */
  because: string;
  reason?: Reason;
}

/** Rules for one application while nobody knows which one is in front. */
export interface AppRulesOff {
  /** So many are off: those for some applications, and those for all but some. */
  rules: number;
  /** In English, as the service says it, and as a kind. */
  because: string;
  reason?: Reason;
}

export interface Keyboard {
  name: string;
  /** `used`: keyrx has it, or would if it were not paused. `failed`: it should,
   * and cannot. `left`: it was not told to use it. */
  is: 'used' | 'failed' | 'left';
  problem: string | null;
  reason?: Reason;
}

/** The rules that every key goes through now. */
export interface Running {
  profile: string;
  keymap: Keymap;
  /** They go away again unless somebody keeps them. */
  trial: boolean;
}

export interface Status {
  mode: Mode;
  /** Only while `offline`: the service is there, but too many programs are
   * connected, so it does not talk to this window. */
  full: boolean;
  profile: string | null;
  /** Null while every key is as printed, and until it is known. */
  running: Running | null;
  /** Seconds until the profile on trial is dropped; told several times a second. */
  trialLeft: number | null;
  /** All that are plugged in; null: nobody knows. */
  keyboards: Keyboard[] | null;
  /** How many keys are recorded for this window; null when nothing is. */
  recording: number | null;
  /** Seconds until that ends by itself. */
  recordingLeft: number | null;
  /** Another program that records what is typed. */
  recordingFor: string | null;
  /** Why the last recording of this window ended. */
  ended: RecordEnd | null;
  /** A recording was asked for, or more time for the one that runs: it is
   * granted when these keys are held together. */
  confirming: Confirming | null;
  /** Why the last wish for a recording came to nothing. */
  refused: Refused | null;
  /** The same as the service says it. */
  refusedBecause: Sentence | null;
  /** Other programs that change keys and run now. */
  others: string[];
  /** Keys that the system does not let keyrx release. */
  stuck: KeyName[];
  rulesOff: RulesOff[];
  /** Only if the rules that run ask for an application; null: it is known, or
   * nobody asks. */
  appRulesOff: AppRulesOff | null;
  /** The program that tells which application is in front; null: none does. */
  frontFrom: string | null;
  /** What else the service wants its user to know. */
  notes: Sentence[];
  /** The program for which the system hides all keys from keyrx; '' if nobody
   * knows which, null if it hides none. */
  hiddenBy: string | null;
}

/** Nobody held the keys in time; the screen is locked; the keyboards were let
 * go meanwhile; another program waits for the keys; nothing tells whether the
 * screen is locked; there is no keyboard to record. */
export type Refused = 'time' | 'away' | 'stopped' | 'busy' | 'unknown' | 'no_keyboard';

/** After its time; the screen was locked; keyrx let the keyboards go; somebody
 * wanted it. */
export type RecordEnd = 'time' | 'away' | 'stopped' | 'asked';

export interface Confirming {
  keys: KeyName[];
  /** How long to hold them. */
  holdSeconds: number;
  /** Seconds until it is given up. */
  left: number;
  /** The service itself shows on the screen who asks, and what for. */
  notice: boolean;
}

/** One key, from press to release: `Card` in `next/journal/src/explain.rs`. */
export interface RawCard {
  key: KeyName;
  keyboard: number;
  pressed: number;
  released: number | null;
  waited: number;
  kind: 'undecided' | 'tap' | 'hold' | 'nothing' | 'rule' | 'unchanged' | 'hidden';
  limit: number | null;
  sent: KeyName[];
  /** What the engine decided, in order. */
  facts: Fact[];
}

/** With what can be worked out from the facts. */
export interface Card extends RawCard, Why {
  /** Modifiers that were down when it was sent. */
  under: KeyName[];
}

/** Keys typed under one set of rules. */
export interface RecordedPart {
  /** Times count from the beginning of the oldest part. */
  cards: Card[];
  /** What the keys were judged by, and whose rules that were; null: there was
   * no profile, so every key was as printed. */
  keymap: Keymap;
  profile: string | null;
  /** A key was down when it began, so reasons can be wrong until its release. */
  inTheMiddle: boolean;
}

export interface SavedRecording {
  where: string;
  /** So many files beside it have what was typed under other rules before. */
  before: number;
}

export type TrialEnd = 'kept' | 'time' | 'asked' | 'other';

/** The new settings work already; they go away unless somebody keeps them. */
export interface Trial {
  seconds: number;
  ended: Promise<TrialEnd>;
}

export interface Backend {
  readonly kind: 'lab' | 'host';
  /** Tells the state now and whenever it changes. Returns how to stop. */
  watch: (tell: (status: Status) => void) => () => void;
  profiles: () => Promise<ProfileInfo[]>;
  load: (name: string) => Promise<LoadedProfile>;
  /** Tells the name of a profile whose file changed outside the app. */
  watchFiles: (tell: (name: string) => void) => () => void;

  /** Writes `text` into the file of the profile and puts it on trial. `was` is
   * the text that it was made of: if the file says something else by now, that
   * is refused as `changed`, and nothing is written. */
  apply: (profile: EditableProfile, text: string, was: string) => Promise<Trial>;
  /** Puts a profile on trial as it is. */
  use: (name: string) => Promise<Trial>;
  keep: () => Promise<void>;
  back: () => Promise<void>;

  create: (name: string) => Promise<EditableProfile>;
  /** Writes what a script results in as a new profile beside it. */
  copyOfScript: (name: string, copy: string) => Promise<EditableProfile>;
  openInEditor: (name: string, place: Place | null) => Promise<void>;
  /** Whether that is an editor; the demo page only shows the file. */
  readonly hasEditor: boolean;
  /** What was on trial when this page was read again: it is on no keyboard and
   * in no file any more. */
  readonly leftover: { name: string; keymap: Keymap; from: Keymap } | null;
  /** How long rules stay that were kept: the service writes them down for its
   * next start, the demo for the next look at this page, if it can. */
  readonly keeps: 'service' | 'page' | 'nothing';

  pause: () => Promise<void>;
  resume: () => Promise<void>;
  /** A field of this window wants the keys as they are printed, or no longer.
   * A trial and a recording go on meanwhile. */
  plainKeys: (wanted: boolean) => Promise<void>;

  /** Asks to start, or stops and forgets. It starts only after two keys were
   * held on the keyboard: `Status` says when it runs, or why it does not.
   * Asked again while it runs, its time begins anew and nothing is forgotten;
   * if nobody holds the keys, it runs to its end. */
  record: (on: boolean) => Promise<void>;
  /** A part for each set of rules, oldest first. */
  recorded: () => Promise<RecordedPart[]>;
  /** Keys that would stay readable in a saved recording. */
  readable: () => Promise<KeyName[]>;
  /** Saves with the other keys hidden. */
  saveRecording: () => Promise<SavedRecording>;
}

export class BackendError extends Error {
  readonly problems: Problem[];
  /** As the service and the shell call it: `no_service`, `files`, `changed` ... */
  readonly kind: string;
  /** The message as a kind with facts, if the service says it. */
  readonly reason: Reason | null;
  constructor(message: string, problems: Problem[] = [], kind = 'other', reason: Reason | null = null) {
    super(message);
    this.name = 'BackendError';
    this.problems = problems;
    this.kind = kind;
    this.reason = reason;
  }
}

/** The last guard before a file is written, whatever the types said. */
export function mustBeEditable(profile: { name: string; form: Form }): asserts profile is EditableProfile {
  if (profile.form !== 'toml') throw new BackendError(`"${profile.name}" is a script; the app never writes one`);
}

export const goodName = (name: string): boolean => /^[\p{L}\p{N}][\p{L}\p{N} _-]{0,63}$/u.test(name);
