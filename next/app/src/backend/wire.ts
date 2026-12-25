// The way from the window to the service: `next/host/src/protocol.rs`, carried
// by the commands of `src-tauri`. Only the shapes the app uses are here.
import { invoke } from '@tauri-apps/api/core';
import { listen } from '@tauri-apps/api/event';
import type { Card, Mode, Place, ScriptResult } from './types.ts';

export interface HostProblem {
  place?: Place | null;
  line?: number;
  message: string;
}

export interface HostStatus {
  is: 'status';
  mode: Exclude<Mode, 'offline'>;
  profile: string | null;
  trial_seconds_left: number | null;
  recording: boolean;
}

export interface HostDevice {
  name: string;
  state: 'not_chosen' | 'untouched' | 'waiting_for_keys_up' | 'held' | 'failed';
  problem: string | null;
}

export type Ask =
  | { ask: 'status' | 'devices' | 'profiles' | 'keep' | 'back' | 'pause' | 'resume' }
  | { ask: 'use'; profile: string }
  | { ask: 'record'; on: boolean }
  | { ask: 'why'; all_keys: boolean; japanese: boolean }
  | { ask: 'save'; all_keys: false; confirmed: boolean };

export type Answer =
  | { is: 'done' }
  | HostStatus
  | { is: 'devices'; devices: HostDevice[] }
  | { is: 'profiles'; profiles: { name: string; form: string; in_use: boolean }[] }
  | { is: 'trial'; profile: string; seconds: number }
  | { is: 'why'; cards: Card[]; places: (Place | null)[]; in_the_middle: boolean }
  | { is: 'saved'; recording: string; masked: boolean; readable: string[] }
  | { is: 'confirm'; readable: string[] };

export interface TrialEnded {
  is: 'trial_ended';
  profile: string;
  kept: boolean;
  because: string;
}

/** What a command of the shell or the service refuses with. */
export interface Refusal {
  kind: string;
  message: string;
  problems?: HostProblem[];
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
  onTrialEnded: (tell: (end: TrialEnded) => void) => () => void;
  /** The text of a profile and the name of its file. */
  read: (profile: string) => Promise<{ form: string; file: string; text: string }>;
  /** Runs a script in a process of its own and says what came out. */
  readScript: (profile: string) => Promise<ScriptResult>;
  /** Writes a profile that exists and asks the service to try it. If the
   * service refuses, the old text is back before the answer. */
  tryText: (profile: string, text: string) => Promise<Answer>;
  create: (profile: string, text: string) => Promise<void>;
  /** `place` can be in another script that this one loads. */
  openEditor: (profile: string, place: Place | null) => Promise<void>;
  /** Writes a recording into the folder for downloads; answers where. */
  saveRecording: (text: string) => Promise<string>;
  onFileChanged: (tell: (profile: string) => void) => () => void;
}

function events<T>(name: string, tell: (payload: T) => void): () => void {
  const stop = listen<T>(name, (event) => tell(event.payload));
  return () => void stop.then((off) => off());
}

export const tauriWire: Wire = {
  ask: (request) => invoke('ask', { request }),
  plainKeys: (on) => invoke('plain_keys', { on }),
  onTrialEnded: (tell) => events('trial-ended', tell),
  read: (profile) => invoke('read_profile', { profile }),
  readScript: (profile) => invoke('read_script', { profile }),
  tryText: (profile, text) => invoke('try_text', { profile, text }),
  create: (profile, text) => invoke('create_profile', { profile, text }),
  openEditor: (profile, place) => invoke('open_in_editor', { profile, file: place?.file ?? null, line: place?.line ?? 0 }),
  saveRecording: (text) => invoke('save_recording', { text }),
  onFileChanged: (tell) => events('profile-changed', tell),
};
