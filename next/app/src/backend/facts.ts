// What the engine decided about a key, without words: `facts` in the answer to
// `why`, docs/rebuild/21-linux-host.md. The engine in the page says the same.
import type { KeyName } from '../model/keymap.ts';

/** The place of a rule in the rules that were running, counted from 0. */
export interface RuleRef {
  block: number;
  rule: number;
}

export type Outcome = 'tap' | 'hold' | 'nothing';
export type Because = 'released_early' | 'time_up' | 'other_key_typed' | 'other_key_pressed' | 'other_key_rolled' | 'same_hand' | 'just_typed' | 'too_many_waiting';

/** The key that would have switched the layer on, had it been a hold. */
export interface WasTap {
  key: KeyName;
  keyboard: number;
  why: Because;
  other: KeyName | null;
  rule: RuleRef;
  term: number;
}

type Of =
  | { what: 'input' | 'resumes' | 'sent' | 'shared' | 'repeat'; key: KeyName; press: boolean }
  | { what: 'chord' | 'again'; key: KeyName }
  | { what: 'passed_through'; key: KeyName; was_tap: WasTap | null }
  | { what: 'waits'; key: KeyName; press: boolean; behind: KeyName; keyboard: number; chord: boolean }
  | { what: 'still_counts'; key: KeyName; keyboard: number; chord_of: KeyName | null }
  | { what: 'in_time_for'; modifier: KeyName; keyboard: number }
  /** `unknown`: nobody knew whether the condition holds. */
  | { what: 'skipped'; rule: RuleRef; term: number; unknown: boolean }
  | { what: 'matched'; rule: RuleRef }
  | { what: 'released_as_pressed'; key: KeyName; rule: RuleRef | null }
  | { what: 'gathers'; key: KeyName; within: number }
  | { what: 'alone'; key: KeyName; why: 'time_up' | 'released' | 'other_key' | 'too_many_waiting'; other: KeyName | null; keyboard: number | null; with: KeyName[]; chords: RuleRef[]; taken: RuleRef[] }
  | { what: 'too_late'; key: KeyName; first: KeyName; rule: RuleRef; after: number; within: number }
  | { what: 'joins'; key: KeyName; rule: RuleRef; first: KeyName }
  | { what: 'decided'; key: KeyName; rule: RuleRef; outcome: Outcome; why: Because; other: KeyName | null; after: number; /** null: no time makes it a hold. */ limit: number | null; ago: number | null; pause: number | null }
  /** `key`, held until now, is tapped: it is released before `over`, pressed after it. */
  | { what: 'rolled'; key: KeyName; over: KeyName }
  | { what: 'layer'; layer: string; on: boolean }
  | { what: 'layer_shared'; layer: string }
  | { what: 'latched'; modifier: KeyName }
  | { what: 'not_latched'; modifier: KeyName; why: 'used' | 'used_elsewhere' | 'held' | 'pressed_again'; after: number | null; limit: number | null }
  | { what: 'outlasts'; modifier: KeyName; behind: KeyName; keyboard: number }
  | { what: 'unlatched'; modifier: KeyName; why: 'used' | 'cancelled' | 'pressed_again' | 'time_up' }
  | { what: 'unplugged' }
  /** Other rules came while it was down: from the service, not from the engine. */
  | { what: 'rules_changed' };

/** `at`: microseconds since the start, like `pressed` of a card; `n` counts
 * the facts of all keys in the order they happened (not `rules_changed`). */
export type Fact = Of & { at: number; n: number };
