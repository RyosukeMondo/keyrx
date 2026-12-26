// The way from the window to the service: `next/host/src/protocol.rs`, carried
// by the commands of `src-tauri`. Only the shapes the app uses are here.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Place, RawCard, RecordEnd, RulesOff, ScriptResult } from './types.ts';
import type { Reason } from './reason.ts';
import type { Fact } from './facts.ts';

export interface HostProblem {
  place?: Place | null;
  line?: number;
  message: string;
}

export interface HostRunning {
  profile: string;
  on_trial: boolean;
  fingerprint: string;
}

/** What the service says of itself. The seconds count down without news. */
export interface HostStatus {
  /** Mostly a `Mode`; a newer service may know more. */
  mode: string;
  profile: string | null;
  /** The rules that keys go through now; null in every mode but `remapping`. */
  running: HostRunning | null;
  /** The rules that come back after plain keys. */
  returns: HostRunning | null;
  trial_seconds_left: number | null;
  recording: boolean;
  /** Seconds left to confirm a recording on the keyboard. */
  record_seconds_left: number | null;
  session: 'present' | 'away' | 'unknown';
  /** Everything that is plugged in. */
  keyboards: HostDevice[];
  /** The program that records, and the seconds until that ends. */
  recording_for: string | null;
  recording_seconds_left: number | null;
  /** These are left out when there is nothing to tell. */
  other_remappers?: string[];
  stuck_keys?: string[];
  rules_off?: RulesOff[];
  app_rules_off?: { rules: number; because: string; reason?: Reason };
  /** The program that tells which application is in front. */
  in_front_from?: string;
  notes?: string[];
  /** The same as `notes`, in the same order. */
  reasons?: Reason[];
  keys_hidden_by?: string;
}

export interface HostDevice {
  name: string;
  state: 'not_chosen' | 'untouched' | 'waiting_for_keys_up' | 'held' | 'failed';
  problem: string | null;
  reason?: Reason;
}

export type Ask =
  | { ask: 'news' | 'rules' | 'profiles' | 'keep' | 'back' | 'pause' | 'resume' }
  | { ask: 'rules_of'; fingerprint: string }
  | { ask: 'use'; profile: string }
  | { ask: 'record'; on: boolean; japanese: boolean }
  | { ask: 'why'; all_keys: boolean; japanese: boolean }
  | { ask: 'save'; all_keys: false; confirmed: boolean };

export type Answer =
  | { is: 'done' }
  | News
  | { is: 'rules'; fingerprint: string; text: string }
  | { is: 'confirm_on_keyboard'; keys: string[]; hold_seconds: number; seconds: number; notice: boolean }
  | { is: 'record_began'; seconds: number }
  | { is: 'profiles'; profiles: { name: string; form: string; in_use: boolean }[] }
  | { is: 'trial'; profile: string; seconds: number }
  /** `before`: what was typed under other rules, oldest first. */
  | ({ is: 'why'; before?: HostPart[] } & HostPart)
  | { is: 'saved'; before?: { recording: string }[]; recording: string; masked: boolean; readable: string[] }
  | { is: 'confirm'; readable: string[] };

/** Keys typed under one set of rules. */
export interface HostPart {
  /** Microseconds from the beginning of the oldest part. */
  begins: number;
  /** Null, and no fingerprint: there were no rules. */
  profile: string | null;
  fingerprint: string;
  cards: Omit<RawCard, 'facts'>[];
  facts: Fact[][];
  in_the_middle: boolean;
}

export interface News {
  is: 'news';
  status: HostStatus;
}

export interface TrialEnded {
  is: 'trial_ended';
  profile: string;
  kept: boolean;
  because: string;
}

/** What comes later than the answer, or without a question. */
export type Heard =
  | News
  | TrialEnded
  | { is: 'record_began'; seconds: number }
  | { is: 'record_refused' | 'record_ended'; because: RecordEnd }
  /** The connection is closed, and with it all that depends on it. The next
   * question makes a new one. */
  | { is: 'gone' };

/** What a command of the shell or the service refuses with. */
export interface Refusal {
  kind: string;
  message: string;
  problems?: HostProblem[];
  reason?: Reason | null;
}

/** The commands of the shell. It writes `.toml` files of the profile folder
 * and nothing else; there is no command that could write a script. The shell
 * keeps the old text of a file on trial, and puts it back itself when the
 * trial is not kept: also when this window is gone by then. */
export interface Wire {
  ask: (request: Ask) => Promise<Answer>;
  /** Plain keys for a field that listens. They end by themselves when this is
   * not asked for again within 6 seconds, or when the program is gone. */
  plainKeys: (on: boolean) => Promise<Answer>;
  onHeard: (tell: (heard: Heard) => void) => () => void;
  /** The text of a profile and the name of its file. */
  read: (profile: string) => Promise<{ form: string; file: string; text: string }>;
  /** Runs a script in a process of its own and says what came out. */
  readScript: (profile: string) => Promise<ScriptResult>;
  /** Writes a profile that exists and asks the service to try it. If the
   * service refuses, the old text is back before the answer. `was`: the text
   * that this one was made of; if the file has another, `changed` is refused. */
  tryText: (profile: string, text: string, was: string) => Promise<Answer>;
  create: (profile: string, text: string) => Promise<void>;
  /** `place` can be in another script that this one loads. */
  openEditor: (profile: string, place: Place | null) => Promise<void>;
  /** Writes a recording into the folder for downloads, and beside it what was
   * typed under other rules before; answers where the first one is. */
  saveRecording: (text: string, before: string[]) => Promise<string>;
  onFileChanged: (tell: (profile: string) => void) => () => void;
}

function events<T>(name: string, tell: (payload: T) => void): () => void {
  const stop = listen<T>(name, (event) => tell(event.payload));
  return () => void stop.then((off) => off());
}

export const tauriWire: Wire = {
  ask: (request) => invoke('ask', { request }),
  plainKeys: (on) => invoke('plain_keys', { on }),
  onHeard: (tell) => events('service', tell),
  read: (profile) => invoke('read_profile', { profile }),
  readScript: (profile) => invoke('read_script', { profile }),
  tryText: (profile, text, was) => invoke('try_text', { profile, text, was }),
  create: (profile, text) => invoke('create_profile', { profile, text }),
  openEditor: (profile, place) => invoke('open_in_editor', { profile, file: place?.file ?? null, line: place?.line ?? 0 }),
  saveRecording: (text, before) => invoke('save_recording', { text, before }),
  onFileChanged: (tell) => events('profile-changed', tell),
};

/** The window of the program, which closes only after a question while there
 * are changes in it. A page in a browser asks by itself. */
export interface Closing {
  hold: (on: boolean) => Promise<void>;
  onAsked: (tell: () => void) => () => void;
  leave: () => Promise<void>;
}

export const tauriWindow: Closing = {
  hold: (on) => invoke('hold_window', { on }),
  onAsked: (tell) => events('close-asked', tell),
  leave: () => invoke('leave'),
};
