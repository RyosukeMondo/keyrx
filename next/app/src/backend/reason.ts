// The sentences of the service as kinds with facts: `Reason` in
// `next/host/src/protocol/reason.rs`, "Sentences" in docs/rebuild/21-linux-host.md.
import type { Place } from './types.ts';

type Plain =
  // A keyboard could not be taken.
  | 'another_keyrx' | 'held_by_another' | 'gone'
  // What the user should know.
  | 'emergency_keys' | 'keys_lost' | 'kept_damaged'
  // The program in front is not known.
  | 'apps_not_running' | 'apps_ended' | 'apps_silent' | 'not_asked_yet' | 'gnome_wayland' | 'kde_desktop_file' | 'kde_switched_off'
  | 'desktop_tells_nobody' | 'desktop_silent' | 'no_window_manager' | 'window_manager_silent' | 'program_without_name'
  // A request failed.
  | 'service_ends' | 'keys_do_not_answer' | 'record_taken' | 'record_asked' | 'no_keyboard' | 'session_away' | 'session_unknown'
  | 'records_nothing' | 'no_rules' | 'rules_unknown' | 'no_trial' | 'profile_reading';

export type Known =
  | { kind: Plain }
  | { kind: 'no_right'; path: string }
  | { kind: 'cannot_read'; path: string; detail: string }
  | { kind: 'cannot_lock' | 'crashes_not_counted' | 'kept_unreadable' | 'cannot_keep'; detail: string }
  | { kind: 'crashed'; times: number }
  | { kind: 'stands_by' | 'beside'; programs: string[] }
  | { kind: 'kept_changed' | 'profile_has_problems'; profile: string }
  | { kind: 'kept_unusable'; profile: string; because: Reason }
  | { kind: 'rules_off'; match: string; rules: number; places: Place[]; because: Reason }
  | { kind: 'program_unknown'; rules: number; places: Place[]; because: Reason }
  | { kind: 'apps_taken'; program: string }
  | { kind: 'keys_stay_down'; keys: string[] }
  | { kind: 'ask_again_later'; seconds: number }
  | { kind: 'no_such_profile'; profile: string; folder: string }
  | { kind: 'profile_slow'; profile: string; limit_ms: number }
  | { kind: 'too_many_programs'; most: number };

/** `other`: in the words of the system or of another program. Any other word
 * is that of a newer service. */
export type Reason = Known | { kind: 'other'; detail: string } | { kind: 'unknown' };

/** One of them as text, in English, and as a kind if the service says it. */
export interface Sentence {
  text: string;
  reason: Reason | null;
}
